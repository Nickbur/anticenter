//! The tab column.

use super::{HEIGHT, WIDTH, Win, main_key};
use crate::ui::{GAP, status_bar, tab_column};
use gpui_kit::{px, size};

#[test]
fn tabs_open_show_and_close_from_the_column() {
    let mut win = Win::fresh();
    assert_eq!(win.tab_count(), 1);
    win.press("new-tab");
    assert_eq!(win.tab_count(), 2);
    let (first, second) = win.read(|b| (b.tabs.list()[0].id, b.tabs.active().id));
    win.press("tab-0");
    assert!(win.read(|b| b.tabs.is_active(first)));
    win.update(|b, window, cx| b.close_tab(second, window, cx));
    win.settle();
    assert_eq!(win.tab_count(), 1);
    assert!(win.shown("new-tab-search"));
}

#[test]
fn a_tab_closes_from_its_own_button() {
    let mut win = Win::scenario("browsing");
    win.press("close-tab-0");
    assert_eq!(win.tab_count(), 4);
    assert_eq!(
        win.address().as_deref(),
        Some("https://docs.harbor.example/first-ledger")
    );
}

#[test]
fn the_page_keeps_a_gap_to_the_window() {
    let mut win = Win::fresh();
    let sheet = win.bounds("sheet");
    assert_eq!(sheet.right(), px(WIDTH) - GAP);
    assert_eq!(sheet.bottom(), px(HEIGHT) - status_bar::HEIGHT);
    assert_eq!(sheet.left(), px(tab_column::WIDTH));
}

#[test]
fn a_loading_tab_shows_a_ring_in_place_of_its_letter() {
    let mut win = Win::scenario("loading");
    assert!(win.shown("tab-ring-2"));
    assert!(!win.shown("tab-ring-0"));
    win.press("stop");
    assert!(!win.shown("tab-ring-2"));
}

#[test]
fn many_tabs_scroll_and_the_active_one_is_in_view() {
    let mut win = Win::scenario("many-tabs");
    let tabs = win.bounds("tabs");
    let active = win.bounds("tab-27");
    assert!(tabs.contains(&active.center()), "{tabs:?} {active:?}");
    assert!(!win.shown("tab-0") || !tabs.contains(&win.bounds("tab-0").center()));
    win.keys(&main_key("9"));
    let last = win.bounds("tab-33");
    assert!(tabs.contains(&last.center()), "{tabs:?} {last:?}");
}

#[test]
fn a_page_without_a_title_names_its_tab_and_the_window_by_its_address() {
    let mut win = Win::scenario("edge-tabs");
    win.press("tab-2");
    assert_eq!(
        win.title(),
        "https://kitchen-notes.example/sourdough-week - Anticenter"
    );
}

#[test]
fn a_title_that_does_not_fit_keeps_the_row_at_its_height() {
    let mut win = Win::scenario("long-titles");
    for (at, selector) in [(3, "tab-3"), (5, "tab-5"), (6, "tab-6"), (7, "tab-7")] {
        let row = win.bounds(selector);
        assert_eq!(row.size.height, px(34.), "tab {at}");
        assert!(row.size.width <= px(tab_column::WIDTH), "tab {at}");
    }
}

#[test]
fn the_row_for_a_new_tab_stands_under_the_tabs_and_the_new_one_over_it() {
    let mut win = Win::scenario("browsing");
    assert_eq!(
        win.bounds("new-tab").top(),
        win.bounds("tab-4").bottom() + px(3.)
    );
    win.press("new-tab");
    assert_eq!(win.active_tab(), 5);
    assert_eq!(
        win.bounds("new-tab").top(),
        win.bounds("tab-5").bottom() + px(3.)
    );
}

#[test]
fn the_row_for_a_new_tab_stays_in_view_under_many_tabs() {
    let mut win = Win::scenario("many-tabs");
    let row = win.bounds("new-tab");
    assert_eq!(row.top(), win.bounds("tabs").bottom() + px(3.));
    assert!(row.bottom() <= px(HEIGHT), "{row:?}");
}

#[test]
fn the_window_is_dragged_between_the_menu_and_the_arrows() {
    let mut win = Win::scenario("browsing");
    let (menu, back) = (win.bounds("menu"), win.bounds("back"));
    let drag = win.bounds("drag-column");
    assert_eq!(drag.left(), menu.right());
    assert!(drag.right() <= back.left());
    assert!(
        back.left() - drag.right() < px(16.),
        "nothing else is there"
    );
    assert_eq!(drag.top(), px(0.));
    assert!(menu.bottom() <= win.bounds("tab-0").top());
}

#[test]
fn the_fold_button_stands_in_the_bottom_left_corner() {
    for name in ["browsing", "many-tabs"] {
        let mut win = Win::scenario(name);
        for folded in [false, true] {
            let fold = win.bounds("fold-column");
            assert_eq!(fold.center().x, px(30.), "{name} {folded}");
            let bar = win.bounds("status-bar");
            assert_eq!(fold.center().y, bar.center().y, "{name} {folded}");
            assert_eq!(bar.bottom(), px(HEIGHT));
            assert_eq!(bar.top(), win.bounds("sheet").bottom());
            assert!(fold.top() - win.bounds("new-tab").bottom() >= px(8.));
            win.press("fold-column");
        }
    }
}

#[test]
fn the_fold_button_folds_the_column_to_discs_and_back() {
    let mut win = Win::scenario("browsing");
    let disc = win.bounds("tab-0").left();
    let button = win.bounds("fold-column").center();
    win.press("fold-column");
    assert!(win.read(|b| b.folded));
    assert_eq!(win.bounds("sheet").left(), px(60.));
    assert!(!win.shown("close-tab-0") && !win.shown("column-edge"));
    assert_eq!(win.bounds("fold-column").center(), button, "it stays put");
    let (width, folded) = win._app.update(|cx| {
        let places = crate::ui::frame::places(cx);
        (places.column, places.folded)
    });
    assert!(folded, "the next window opens folded");
    assert_eq!(width, tab_column::WIDTH, "its own width is kept");
    win.press("fold-column");
    assert_eq!(win.bounds("sheet").left(), px(tab_column::WIDTH));
    assert_eq!(win.bounds("tab-0").left(), disc);
}

#[test]
fn in_a_narrow_window_the_column_opens_over_the_page() {
    let mut win = Win::scenario("browsing");
    win.cx.simulate_resize(size(px(700.), px(480.)));
    win.settle();
    let sheet = win.bounds("sheet");
    win.press("fold-column");
    assert_eq!(win.bounds("sheet"), sheet, "the page stays where it was");
    assert_eq!(win.bounds("column-over").size.width, px(tab_column::WIDTH));
    assert!(win.shown("close-tab-0"));
    assert!(!win.read(|b| b.folded), "that is not kept");
    win.press("tab-1");
    assert_eq!(win.active_tab(), 1);
    assert!(!win.shown("column-over"), "a chosen tab closes it");
    win.press("fold-column");
    win.press_at_end_of_sheet();
    assert!(!win.shown("column-over"), "so does a press on the page");
    win.press("fold-column");
    win.press("fold-column");
    assert!(!win.shown("column-over"), "and its own button");
    win.press("fold-column");
    win.cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    win.settle();
    assert!(!win.shown("column-over"));
    assert_eq!(win.bounds("sheet").left(), px(tab_column::WIDTH));
}
