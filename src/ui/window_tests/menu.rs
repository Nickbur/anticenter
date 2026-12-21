//! The menu, its keys and the commands it shares with the keyboard.

use super::{Win, main_key};
use crate::ui::command::Command;
use crate::ui::over::Over;

#[test]
fn the_rows_are_32_high_and_in_the_order_of_the_spec() {
    let mut win = Win::scenario("menu");
    let ids = [
        "new-tab",
        "new-window",
        "new-private-window",
        "history",
        "bookmarks",
        "downloads",
        "passwords",
        "find",
        "print",
        "settings",
        "about",
        "quit",
    ];
    let mut last = gpui_kit::px(0.);
    for id in ids {
        let row = win.bounds(match id {
            "new-tab" => "menu-new-tab",
            "new-window" => "menu-new-window",
            "new-private-window" => "menu-new-private-window",
            "history" => "menu-history",
            "bookmarks" => "menu-bookmarks",
            "downloads" => "menu-downloads",
            "passwords" => "menu-passwords",
            "find" => "menu-find",
            "print" => "menu-print",
            "settings" => "menu-settings",
            "about" => "menu-about",
            _ => "menu-quit",
        });
        assert_eq!(row.size.height, gpui_kit::px(32.), "{id}");
        assert!(row.top() > last, "{id}");
        last = row.top();
    }
    let zoom = win.bounds("zoom-level");
    assert!(zoom.top() > win.bounds("menu-find").top());
    assert!(zoom.top() < win.bounds("menu-print").top());
}

#[test]
fn up_and_down_choose_a_row_and_wrap_around_and_enter_runs_it() {
    let mut win = Win::scenario("menu");
    assert_eq!(win.read(|b| b.menu_row), None);
    win.keys("down");
    assert_eq!(win.read(|b| b.menu_row), Some(0));
    win.keys("up");
    assert_eq!(win.read(|b| b.menu_row), Some(11));
    win.keys("down");
    assert_eq!(win.read(|b| b.menu_row), Some(0));
    for _ in 0..7 {
        win.keys("down");
    }
    win.keys("enter");
    assert_eq!(win.read(|b| b.over), None);
    assert!(win.shown("find-bar"));
}

#[test]
fn up_from_nothing_chosen_starts_at_the_last_row() {
    let mut win = Win::scenario("menu");
    win.keys("up");
    assert_eq!(win.read(|b| b.menu_row), Some(11));
}

#[test]
fn enter_with_nothing_chosen_does_nothing() {
    let mut win = Win::scenario("menu");
    win.keys("enter");
    assert_eq!(win.read(|b| b.over), Some(Over::Menu));
}

#[test]
fn a_row_runs_its_command_and_closes_the_menu() {
    let mut win = Win::scenario("menu");
    win.press("menu-new-tab");
    assert_eq!(win.tab_count(), 6);
    assert!(!win.shown("menu-popover"));
    win.press("menu");
    win.press("menu-find");
    assert!(win.shown("find-bar"));
    assert!(!win.shown("menu-popover"));
}

#[test]
fn the_private_window_and_the_bookmarks_open_windows_of_their_own() {
    for id in ["menu-new-private-window", "menu-bookmarks"] {
        let mut win = Win::scenario("menu");
        win.press(id);
        assert!(!win.shown("menu-popover"), "{id}");
        assert_eq!(win.tab_count(), 5, "{id}: the first window keeps its tabs");
        assert_eq!(win.window_count(), 2, "{id}");
        assert!(!win.shown("find-bar"), "{id}");
    }
}

#[test]
fn print_says_the_picture_has_no_pages_and_closes() {
    let mut win = Win::scenario("menu");
    win.press("menu-print");
    assert!(!win.shown("menu-popover"));
    assert!(win.shown("dialog") && win.shown("dialog-accept"));
    assert!(!win.shown("dialog-cancel"), "there is nothing to cancel");
    assert_eq!(win.window_count(), 1);
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    win.keys(&main_key("p"));
    assert!(win.shown("dialog"));
    win.keys("escape");
    assert!(!win.shown("dialog"));
    win.keys(&main_key("p"));
    win.keys("enter");
    assert!(!win.shown("dialog"));
}

#[test]
fn new_window_opens_a_window_with_one_new_tab() {
    let mut win = Win::scenario("menu");
    assert_eq!(win.window_count(), 1);
    win.press("menu-new-window");
    win.wait(100);
    assert_eq!(win.window_count(), 2);
    assert_eq!(win.tab_count(), 5, "the first window keeps its tabs");
}

#[test]
fn the_zoom_row_changes_the_zoom_and_leaves_the_menu_open() {
    let mut win = Win::scenario("menu");
    win.press("zoom-in");
    assert_eq!(win.read(|b| b.tabs.active().zoom), 110);
    assert!(win.shown("menu-popover"));
    win.press("zoom-out");
    win.press("zoom-out");
    assert_eq!(win.read(|b| b.tabs.active().zoom), 90);
    assert!(win.shown("menu-popover"));
}

#[test]
fn the_keys_of_the_menu_are_the_keys_of_the_window() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("f"));
    assert!(win.shown("find-bar"));
    win.keys("escape");
    win.keys(&main_key("d"));
    assert!(win.shown("star-editor"));
    win.keys("escape");
    for (command, windows) in [
        (Command::NewPrivateWindow, 2),
        (Command::Bookmarks, 3),
        (Command::Print, 3),
    ] {
        let chord = command.chord().expect("a command with a key");
        win.press("menu");
        win.keys(chord.keystroke);
        win.wait(100);
        assert!(!win.shown("menu-popover"), "{}", command.label());
        assert_eq!(win.tab_count(), 5, "{}", command.label());
        assert_eq!(win.window_count(), windows, "{}", command.label());
    }
    assert!(win.shown("dialog"), "Print asks nothing but to be closed");
    win.keys("escape");
    win.keys(&main_key("n"));
    win.wait(100);
    assert_eq!(win.window_count(), 4);
}
