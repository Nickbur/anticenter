//! Every key of the window.

use super::{Win, main_key};
use crate::model::page::Page;

pub(super) const BACK: &str = if cfg!(target_os = "macos") {
    "cmd-["
} else {
    "alt-left"
};
const FORWARD: &str = if cfg!(target_os = "macos") {
    "cmd-]"
} else {
    "alt-right"
};

#[test]
fn t_opens_a_tab_and_puts_the_caret_in_the_address_field() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("t"));
    assert_eq!(win.tab_count(), 6);
    assert_eq!(win.active_tab(), 5, "an empty tab goes to the end");
    assert_eq!(win.page(), Page::NewTab);
    win.type_text("sky");
    assert!(win.shown("suggestions"));
}

#[test]
fn w_closes_the_active_tab() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("w"));
    assert_eq!(win.tab_count(), 4);
    assert_eq!(win.active_tab(), 0);
}

#[test]
fn tab_and_shift_tab_turn_through_the_tabs_and_wrap() {
    let mut win = Win::scenario("browsing");
    win.keys("ctrl-tab");
    assert_eq!(win.active_tab(), 1);
    win.keys("ctrl-shift-tab ctrl-shift-tab");
    assert_eq!(win.active_tab(), 4);
    win.keys("ctrl-tab");
    assert_eq!(win.active_tab(), 0);
}

#[test]
fn the_digits_show_a_tab_by_its_number_and_nine_the_last() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("3"));
    assert_eq!(win.active_tab(), 2);
    win.keys(&main_key("8"));
    assert_eq!(win.active_tab(), 2);
    win.keys(&main_key("9"));
    assert_eq!(win.active_tab(), 4);
    win.keys(&main_key("1"));
    assert_eq!(win.active_tab(), 0);
    for n in 1..=5 {
        win.keys(&main_key(&n.to_string()));
        assert_eq!(win.active_tab(), n - 1);
    }
}

#[test]
fn l_selects_the_whole_address() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("l"));
    win.type_text("x");
    let text = win
        .browser
        .read_with(&win.cx, |b, cx| b.address.read(cx).value().to_string());
    assert_eq!(text, "x");
}

#[test]
fn r_and_f5_reload() {
    for key in [main_key("r"), "f5".to_string()] {
        let mut win = Win::scenario("browsing");
        win.keys(&key);
        assert_eq!(win.page(), Page::Loading, "{key}");
        win.wait(1200);
        assert_eq!(win.page(), Page::Picture("demo/night-sky.png"), "{key}");
    }
}

#[test]
fn the_back_and_forward_keys_move_through_the_pages() {
    let mut win = Win::scenario("browsing");
    win.open_address("https://docs.harbor.example/first-ledger");
    win.wait(1200);
    win.keys(BACK);
    assert_eq!(
        win.address().as_deref(),
        Some("https://night-sky.example/anticenter")
    );
    win.wait(1200);
    win.keys(FORWARD);
    assert_eq!(
        win.address().as_deref(),
        Some("https://docs.harbor.example/first-ledger")
    );
    win.wait(1200);
    win.keys(FORWARD);
    assert_eq!(win.page(), Page::Picture("demo/harbor-docs.png"));
}

#[test]
fn the_keys_work_while_the_address_field_has_the_focus() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("l"));
    win.keys("ctrl-tab");
    assert_eq!(win.active_tab(), 1);
    win.keys(&main_key("l"));
    win.keys(&main_key("t"));
    assert_eq!(win.tab_count(), 6);
}
