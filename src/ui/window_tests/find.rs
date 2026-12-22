//! Find in page and zoom.

use super::keys::BACK;
use super::{Win, main_key};
use gpui_kit::px;

fn label(win: &Win) -> String {
    win.read(|b| b.find.as_ref().map(|find| find.label()).unwrap_or_default())
}

#[test]
fn the_bar_opens_with_the_caret_in_its_field_and_counts_what_is_typed() {
    let mut win = Win::scenario("browsing");
    assert!(!win.shown("find-bar"));
    win.keys(&main_key("f"));
    assert!(win.shown("find-bar"));
    assert_eq!(label(&win), "");
    win.type_text("elnath");
    assert_eq!(label(&win), "1 of 3");
    win.type_text("x");
    assert_eq!(label(&win), "No matches");
}

#[test]
fn the_bar_stands_12_from_the_top_right_corner_of_the_sheet() {
    let mut win = Win::scenario("find");
    let (sheet, bar) = (win.bounds("sheet"), win.bounds("find-bar"));
    assert_eq!(bar.top() - sheet.top(), px(12.));
    assert_eq!(sheet.right() - bar.right(), px(12.));
    assert_eq!(win.bounds("find-field").size.width, px(200.));
}

#[test]
fn enter_and_f3_go_on_shift_enter_and_shift_f3_go_back_and_both_wrap() {
    let mut win = Win::scenario("find");
    assert_eq!(label(&win), "1 of 3");
    win.keys("enter");
    assert_eq!(label(&win), "2 of 3");
    win.keys("f3");
    assert_eq!(label(&win), "3 of 3");
    win.keys("enter");
    assert_eq!(label(&win), "1 of 3");
    win.keys("shift-enter");
    assert_eq!(label(&win), "3 of 3");
    win.keys("shift-f3");
    assert_eq!(label(&win), "2 of 3");
    win.keys("shift-f3 shift-f3");
    assert_eq!(label(&win), "3 of 3");
}

#[test]
fn the_buttons_go_through_the_matches_and_close_the_bar() {
    let mut win = Win::scenario("find");
    win.press("find-next");
    assert_eq!(label(&win), "2 of 3");
    win.press("find-previous");
    win.press("find-previous");
    assert_eq!(label(&win), "3 of 3");
    win.press("find-close");
    assert!(!win.shown("find-bar"));
}

#[test]
fn escape_closes_the_bar_and_the_keys_work_again() {
    let mut win = Win::scenario("find");
    win.keys("escape");
    assert!(!win.shown("find-bar"));
    win.keys(&main_key("t"));
    assert_eq!(win.tab_count(), 6);
}

#[test]
fn the_bar_closes_when_the_page_changes() {
    for change in ["ctrl-tab", BACK, "f5"] {
        let mut win = Win::scenario("browsing");
        win.open_address("https://docs.harbor.example/first-ledger");
        win.wait(1200);
        win.keys(&main_key("f"));
        win.keys(change);
        let open = win.shown("find-bar");
        // A reload is the same page and keeps the bar; the others close it.
        assert_eq!(open, change == "f5", "{change}");
    }
}

#[test]
fn the_other_picture_has_its_own_words() {
    let mut win = Win::scenario("browsing");
    win.press("tab-1");
    win.keys(&main_key("f"));
    win.type_text("berth");
    let harbor = label(&win);
    assert!(harbor.starts_with("1 of "), "{harbor}");
    win.press("tab-2");
    win.keys(&main_key("f"));
    win.type_text("berth");
    assert_eq!(label(&win), "No matches");
}

#[test]
fn a_press_in_the_find_bar_does_not_close_it_and_f3_with_no_bar_does_nothing() {
    let mut win = Win::scenario("browsing");
    win.keys("f3");
    assert!(!win.shown("find-bar"));
    win.keys(&main_key("f"));
    win.press_outside();
    assert!(win.shown("find-bar"), "only Escape and the page close it");
}

#[test]
fn ctrl_f_again_takes_the_caret_back_and_selects_the_text() {
    let mut win = Win::scenario("find");
    win.press("find-next");
    win.keys(&main_key("f"));
    win.type_text("star");
    assert!(label(&win).starts_with("1 of "));
    assert_eq!(
        win.read(|b| b.find.as_ref().map(|f| f.query().to_string())),
        Some("star".to_string())
    );
}

#[test]
fn the_bar_and_a_popover_can_be_open_together_and_escape_closes_the_popover_first() {
    let mut win = Win::scenario("find");
    win.press("menu");
    assert!(win.shown("menu-popover") && win.shown("find-bar"));
    win.keys("escape");
    assert!(!win.shown("menu-popover") && win.shown("find-bar"));
    win.keys("escape");
    assert!(!win.shown("find-bar"));
}

#[test]
fn zoom_steps_with_the_keys_and_the_picture_grows_with_it() {
    let mut win = Win::scenario("browsing");
    let at_100 = win.bounds("picture-image").size.width;
    win.keys(&main_key("+"));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 110);
    win.keys(&main_key("="));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 125);
    let at_125 = win.bounds("picture-image").size.width;
    assert!(at_125 > at_100 * 1.24 && at_125 < at_100 * 1.26);
    win.keys(&main_key("-"));
    win.keys(&main_key("-"));
    win.keys(&main_key("-"));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 90);
    win.keys(&main_key("0"));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 100);
    assert_eq!(win.bounds("picture-image").size.width, at_100);
}

#[test]
fn zoom_stays_with_its_tab() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("+"));
    win.press("tab-1");
    assert_eq!(win.read(|b| b.tabs.active().zoom), 100);
    assert!(!win.shown("zoom-chip"));
    win.press("tab-0");
    assert_eq!(win.read(|b| b.tabs.active().zoom), 110);
}

#[test]
fn the_chip_shows_the_zoom_left_of_the_star_and_a_press_resets_it() {
    let mut win = Win::scenario("zoom");
    assert!(win.shown("zoom-chip"));
    let (chip, star) = (win.bounds("zoom-chip"), win.bounds("star"));
    assert!(chip.right() <= star.left());
    win.press("zoom-chip");
    assert_eq!(win.read(|b| b.tabs.active().zoom), 100);
    assert!(!win.shown("zoom-chip"));
}

#[test]
fn a_tab_without_a_page_has_no_zoom() {
    let mut win = Win::fresh();
    win.keys(&main_key("+"));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 100);
    assert!(!win.shown("zoom-chip"));
}

#[test]
fn the_chip_is_hidden_while_the_address_is_typed() {
    let mut win = Win::scenario("zoom");
    win.keys(&main_key("l"));
    assert!(!win.shown("zoom-chip"));
}
