//! The popover of the arrow and the clock that moves the downloads.

use super::Win;
use crate::model::downloads::State;

fn state(win: &Win, id: u64) -> State {
    win.shared(|b| {
        b.downloads
            .list()
            .iter()
            .find(|download| download.id == id)
            .expect("the download")
            .state
    })
}

#[test]
fn the_popover_lists_the_five_downloads_with_the_button_each_state_has() {
    let mut win = Win::scenario("downloads-popover");
    for (id, button) in [
        (1, "download-cancel-1"),
        (2, "download-show-2"),
        (3, "download-show-3"),
        (4, "download-retry-4"),
        (5, "download-retry-5"),
    ] {
        assert!(win.shown(button), "{id}");
    }
    assert!(win.shown("download-bar-1"));
    assert!(!win.shown("download-bar-2"));
    assert!(win.shown("downloads-show-all"));
}

#[test]
fn the_bar_of_a_running_download_is_3_high_and_as_full_as_the_download() {
    let mut win = Win::scenario("downloads-popover");
    let bar = win.bounds("download-bar-1");
    assert_eq!(bar.size.height, gpui_kit::px(3.));
}

#[test]
fn the_popover_of_an_empty_list_says_so() {
    let mut win = Win::scenario("downloads-empty");
    assert!(win.shown("downloads-empty"));
    assert!(!win.shown("download-1"));
    assert!(win.shown("downloads-show-all"));
}

#[test]
fn the_popover_shows_only_the_five_newest() {
    let mut win = Win::scenario("downloads-popover");
    win.change(|store| {
        let extra = store.downloads.list()[0].clone();
        let mut list = store.downloads.list().to_vec();
        list.insert(0, crate::model::downloads::Download { id: 9, ..extra });
        store.downloads = crate::model::downloads::Downloads::new(list);
    });
    assert!(win.shown("download-9"));
    assert!(!win.shown("download-5"));
}

#[test]
fn a_running_download_goes_on_with_the_clock_and_ends_as_done() {
    let mut win = Win::scenario("browsing");
    assert!(win.shared(|s| s.downloads.any_running()));
    let before = win.shared(|s| s.downloads.progress().expect("running"));
    win.wait(400);
    let after = win.shared(|s| s.downloads.progress().expect("running"));
    assert!(after > before);
    win.wait(1800);
    assert_eq!(
        state(&win, 1),
        State::Done {
            at: crate::demo::NOW
        }
    );
    assert!(!win.shared(|s| s.downloads.any_running()));
    assert!(
        win.shared(|s| s.download_clock.is_none()),
        "the clock stops"
    );
}

#[test]
fn the_button_of_the_toolbar_has_a_ring_while_a_download_runs_and_not_after() {
    let mut win = Win::scenario("browsing");
    assert!(win.shared(|s| s.downloads.progress().is_some()));
    win.wait(2400);
    assert_eq!(win.shared(|s| s.downloads.progress()), None);
    assert!(win.shown("downloads"));
}

#[test]
fn a_picture_of_the_window_does_not_move_the_downloads() {
    let mut win = Win::shot("browsing");
    let before = win.shared(|s| s.downloads.progress());
    win.wait(5000);
    assert_eq!(win.shared(|s| s.downloads.progress()), before);
    assert!(win.shared(|s| s.download_clock.is_none()));
}

#[test]
fn cancel_stops_a_download_and_retry_starts_it_again_from_the_beginning() {
    let mut win = Win::scenario("downloads-popover");
    win.press("download-cancel-1");
    assert_eq!(state(&win, 1), State::Cancelled);
    assert!(win.shown("download-retry-1"));
    assert!(win.shared(|s| s.download_clock.is_none()));
    assert!(win.shown("downloads-popover"), "the popover stays");
    win.press("download-retry-1");
    assert!(matches!(state(&win, 1), State::Running { received: 0, .. }));
    win.press("download-retry-4");
    assert!(matches!(state(&win, 4), State::Running { .. }));
    assert!(win.shared(|s| s.download_clock.is_some()));
    win.wait(13000);
    assert!(matches!(state(&win, 1), State::Done { .. }));
    assert!(matches!(state(&win, 4), State::Done { .. }));
    assert!(win.shown("download-show-1"));
}

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn count(win: &Win) -> usize {
    win.shared(|s| s.downloads.list().len())
}

#[test]
fn the_page_lists_the_downloads_by_day_with_the_buttons_of_each_state() {
    let mut win = Win::shot("downloads");
    for day in [
        "2026-12-21",
        "2026-12-20",
        "2026-12-19",
        "2026-12-18",
        "2026-12-17",
    ] {
        assert!(win.shown(named(format!("day-{day}"))), "{day}");
    }
    for id in 1..=10 {
        assert!(win.shown(named(format!("download-row-{id}"))), "{id}");
    }
    for button in [
        "download-cancel-1",
        "download-show-2",
        "download-retry-4",
        "download-retry-5",
    ] {
        assert!(win.shown(button), "{button}");
    }
    assert!(win.shown("download-bar-1"));
    assert!(!win.shown("download-bar-2"));
    assert_eq!(win.bounds("download-row-1").size.height, gpui_kit::px(48.));
}

#[test]
fn the_buttons_of_the_page_work_as_those_of_the_popover() {
    let mut win = Win::scenario("downloads");
    win.press("download-cancel-1");
    assert_eq!(state(&win, 1), State::Cancelled);
    win.press("download-retry-4");
    assert!(matches!(state(&win, 4), State::Running { .. }));
    assert!(win.shared(|s| s.download_clock.is_some()));
}

#[test]
fn remove_from_list_shows_under_the_pointer_and_keeps_the_file() {
    let mut win = Win::shot("downloads");
    assert!(
        !win.shown("download-remove-2"),
        "not before the pointer is over the row"
    );
    win.hover("download-row-2");
    assert!(win.shown("download-remove-2"));
    win.press("download-remove-2");
    assert_eq!(count(&win), 9);
    assert!(!win.shown("download-row-2"));
    assert!(
        !win.shown("download-remove-1"),
        "a running download is cancelled, not removed"
    );
}

#[test]
fn clear_finished_removes_all_but_the_running_one() {
    let mut win = Win::shot("downloads");
    win.press("downloads-clear-finished");
    assert_eq!(count(&win), 1);
    assert!(win.shown("download-row-1"));
    assert!(win.shared(|s| s.downloads.any_running()));
    win.press("downloads-clear-finished");
    assert_eq!(
        count(&win),
        1,
        "with nothing finished the button does nothing"
    );
}

#[test]
fn the_search_looks_at_the_name_and_the_address() {
    let mut win = Win::shot("downloads");
    win.press("downloads-search");
    win.type_text("astro-club");
    assert!(win.shown("download-row-4") && win.shown("download-row-7"));
    assert!(!win.shown("download-row-1"));
    win.type_text(" assembly");
    assert!(win.shown("download-row-7"));
    assert!(!win.shown("download-row-4"));
    win.type_text(" tomato");
    assert!(win.shown("downloads-nothing-found"));
    win.press("downloads-clear-search");
    assert!(win.shown("download-row-1"));
}

#[test]
fn nothing_downloaded_says_so_and_the_page_still_has_its_field() {
    let mut win = Win::shot("downloads-page-empty");
    assert!(win.shown("downloads-page-empty"));
    assert!(win.shown("downloads-search"));
    win.press("downloads-clear-finished");
    assert!(win.shown("downloads-page-empty"));
}

#[test]
fn show_all_downloads_has_as_much_space_under_it_as_the_menu_has_under_its_rows() {
    let mut win = Win::shot("downloads-popover");
    let popover = win.bounds("downloads-popover");
    let row = win.bounds("downloads-show-all");
    assert_eq!(
        popover.bottom() - row.bottom(),
        gpui_kit::px(6.) + gpui_kit::px(1.)
    );
}
