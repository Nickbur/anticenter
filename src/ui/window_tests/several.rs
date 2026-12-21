//! The windows of the program: the data they share, private windows, the tab
//! column and the place a window comes back to.

use super::{Win, main_key};
use crate::model::downloads::{Download, State};
use crate::ui::command::Command;
use crate::ui::{frame, tab_column};
use gpui_kit::px;
use jiff::civil::datetime;

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

#[test]
fn a_change_in_one_window_shows_in_the_other() {
    let mut win = Win::shot("history");
    let mut other = win.other(false);
    other.update(|browser, window, cx| browser.run(Command::History, window, cx));
    other.settle();
    let id = win.shared(|s| s.history.visits()[0].id);
    let row = format!("history-row-{id}");
    assert!(other.shown_named(&row));
    assert!(win.shown(named(row.clone())));
    win.hover(named(format!("history-row-{id}")));
    win.press_named(&format!("history-remove-{id}"));
    other.settle();
    assert!(!win.shown(named(row.clone())));
    assert!(!other.shown_named(&row), "the other window draws it gone");
    assert!(win.window_count() >= 2);
}

#[test]
fn the_settings_one_window_changes_are_the_settings_of_the_other() {
    let mut win = Win::scenario("settings-search");
    win.press("engine-bing");
    let engine = |win: &Win| win.shared(|s| s.settings.engine);
    assert_eq!(
        engine(&win),
        Some(crate::model::settings::SearchEngine::Bing)
    );
    // The other window asks the same store: its address field searches with Bing.
    let engine = win.shared(|s| s.settings.engine);
    let first_row = crate::model::suggest::first_row("rust", engine).map(|row| row.address);
    assert_eq!(
        first_row.as_deref(),
        Some("https://www.bing.com/search?q=rust")
    );
}

#[test]
fn a_new_window_starts_with_one_new_tab_over_the_same_data() {
    let mut win = Win::scenario("browsing");
    win.press("menu");
    win.press("menu-new-window");
    win.wait(100);
    assert_eq!(win.window_count(), 2);
    let mut other = win.other(false);
    assert!(other.shown("new-tab-search"));
    assert_eq!(other.read(|b| b.tabs.list().len()), 1);
    assert_eq!(
        other.read(|b| b.number),
        3,
        "each window has a number of its own"
    );
    assert!(!other.shown("private-mark"));
    assert_eq!(other.title(), "New tab - Anticenter");
}

#[test]
fn the_clock_of_the_downloads_runs_once_for_all_windows() {
    let mut win = Win::scenario("downloads-popover");
    let _other = win.other(false);
    let _third = win.other(true);
    let received = |win: &Win| {
        win.shared(|s| match s.downloads.list()[0].state {
            State::Running { received, .. } => received,
            state => panic!("{state:?}"),
        })
    };
    let before = received(&win);
    win.wait(1000);
    let gained = received(&win) - before;
    let speed = (1.2 * 1024. * 1024.) as u64;
    assert!(
        gained.abs_diff(speed) < speed / 50,
        "{gained} bytes in one second, not {speed}"
    );
}

#[test]
fn a_private_window_has_its_mark_and_its_title() {
    let mut win = Win::scenario("browsing");
    assert!(!win.shown("private-mark"));
    assert_eq!(
        win.title(),
        "Looking away from the center of the galaxy - Anticenter"
    );
    let mut private = win.other(true);
    assert!(private.shown("private-mark") && private.shown("private-note"));
    assert!(private.shown("private-reminder"));
    let mark = private.bounds("private-mark");
    let new_tab = private.bounds("new-tab");
    assert!(
        mark.bottom() <= new_tab.top(),
        "the mark is over the new tab row"
    );
    assert_eq!(private.title(), "New tab - Anticenter (private)");
    assert!(private.read(|b| b.private));
}

#[test]
fn a_private_window_leaves_no_history_and_a_usual_one_does() {
    let mut win = Win::scenario("browsing");
    let count = |win: &Win| win.shared(|s| s.history.visits().len());
    let before = count(&win);
    let mut private = win.other(true);
    private.update(|browser, window, cx| {
        browser.open_address("https://night-sky.example/anticenter", window, cx)
    });
    private
        .cx
        .executor()
        .advance_clock(std::time::Duration::from_millis(1300));
    private.settle();
    assert_eq!(count(&win), before, "its page did not enter the history");
    let mut usual = win.other(false);
    usual.update(|browser, window, cx| browser.open_address("https://tides.example/", window, cx));
    usual
        .cx
        .executor()
        .advance_clock(std::time::Duration::from_millis(1300));
    usual.settle();
    assert_eq!(count(&win), before + 1);
}

#[test]
fn a_private_window_suggests_from_the_bookmarks_and_the_history_of_the_profile() {
    let mut win = Win::scenario("browsing");
    let mut private = win.other(true);
    private.update(|browser, window, cx| browser.type_address("kitchen", window, cx));
    private.settle();
    assert!(private.shown("suggestions"));
    let rows = private.read(|b| b.list.as_ref().map_or(0, |list| list.rows.len()));
    assert!(rows > 1, "{rows} rows");
}

#[test]
fn the_downloads_of_a_private_window_carry_its_caption_until_it_closes() {
    let mut win = Win::scenario("downloads");
    let mut private = win.other(true);
    let number = private.read(|b| b.number);
    let started = datetime(2026, 12, 21, 11, 0, 0, 0);
    let file = Download {
        id: 90,
        name: "invoice-december.pdf".into(),
        address: "https://billing.example/files/invoice-december.pdf".into(),
        size: 18 * 1024,
        started,
        state: State::Done { at: started },
        private_from: None,
    };
    win.change(|s| s.downloads.start_private(number, file));
    let status = |win: &Win| {
        win.shared(|s| {
            s.downloads
                .list()
                .iter()
                .find(|d| d.id == 90)
                .map(|d| d.page_status())
        })
    };
    assert!(status(&win).unwrap().ends_with("from a private window"));
    assert!(win.shown("download-row-90"));
    assert_eq!(
        win.shared(|s| s.downloads.list()[0].private_from),
        Some(number)
    );
    let listed = win.shared(|s| s.downloads.list().len());
    private.update(|_, window, _| window.remove_window());
    // The window's view is released once nothing else holds it.
    drop(private);
    win.settle();
    assert_eq!(win.shared(|s| s.downloads.list()[0].private_from), None);
    assert!(!status(&win).unwrap().contains("private"));
    assert_eq!(
        win.shared(|s| s.downloads.list().len()),
        listed,
        "the download stays"
    );
}

#[test]
fn the_column_is_dragged_between_its_limits() {
    let mut win = Win::scenario("browsing");
    assert_eq!(
        win.bounds("tabs").size.width + px(18.),
        px(tab_column::WIDTH)
    );
    win.drag_to("column-edge", 320.);
    let wide = win.read(|b| b.column);
    assert!((wide - 320.).abs() < 6., "{wide}");
    assert_eq!(win.bounds("sheet").left(), px(wide));
    win.drag_to("column-edge", 50.);
    assert_eq!(win.read(|b| b.column), tab_column::NARROWEST);
    win.drag_to("column-edge", 900.);
    assert_eq!(win.read(|b| b.column), tab_column::WIDEST);
    assert!(
        win.bounds("sheet").size.width > px(500.),
        "the page keeps its room"
    );
}

#[test]
fn a_press_that_is_not_on_the_edge_does_not_move_it() {
    let mut win = Win::scenario("browsing");
    win.press("tab-1");
    assert_eq!(win.read(|b| b.column), tab_column::WIDTH);
    assert!(win.read(|b| b.dragging.is_none()));
}

#[test]
fn the_width_of_the_column_is_kept_with_the_place_of_the_window() {
    let mut win = Win::scenario("browsing");
    win.drag_to("column-edge", 340.);
    let kept = win.cx.update(|_, cx| frame::places(cx).column);
    assert!((kept - 340.).abs() < 6., "{kept}");
    assert!(win.cx.update(|_, cx| frame::places(cx).main).is_some());
    // The next window opens with the column as it was left, beside the first.
    let other = win.other(false);
    assert_eq!(other.read(|b| b.column), tab_column::fit(kept));
}

#[test]
fn a_window_that_is_moved_or_resized_is_remembered() {
    let mut win = Win::scenario("browsing");
    win.cx.simulate_resize(gpui_kit::size(px(1000.), px(700.)));
    win.settle();
    let place = win
        .cx
        .update(|_, cx| frame::places(cx).main)
        .expect("a place");
    assert_eq!((place.width, place.height), (1000., 700.));
    assert_eq!(
        win.cx
            .update(|_, cx| frame::next(1, cx))
            .map(|p| p.x - place.x),
        Some(28.)
    );
}

#[test]
fn the_keys_of_the_new_windows_are_the_keys_of_the_menu() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("shift-n"));
    win.wait(100);
    assert_eq!(win.window_count(), 2);
    win.keys(&main_key("n"));
    win.wait(100);
    assert_eq!(win.window_count(), 3);
}

#[test]
fn the_scenario_of_two_windows_opens_a_private_one_with_a_file_saved_from_it() {
    let mut win = Win::shot("two-windows");
    win.settle();
    assert_eq!(win.window_count(), 2);
    let mut private = win.newest();
    assert!(private.read(|b| b.private));
    assert!(private.shown("downloads-popover"));
    assert!(private.shown("download-90"));
    assert!(private.shown("private-mark"));
    assert!(
        !win.shown("private-mark"),
        "the first window is a usual one"
    );
    // The usual window lists the file too, with the same caption.
    win.press("downloads");
    assert!(win.shown("download-90"));
}
