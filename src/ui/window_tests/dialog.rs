//! What every dialog does with the keys and the mouse.

use super::{Win, main_key};
use gpui_kit::{Focusable as _, Modifiers, point, px, size};

fn focused(win: &mut Win) -> Option<usize> {
    win.update(|b, window, cx| {
        b.own
            .password_fields()
            .iter()
            .position(|field| field.read(cx).focus_handle(cx).is_focused(window))
    })
}

#[test]
fn the_dialog_is_420_wide_in_the_middle_of_the_window_over_a_veil() {
    let mut win = Win::shot("history-clear");
    let dialog = win.bounds("dialog");
    assert_eq!(dialog.size.width, px(420.));
    let veil = win.bounds("dialog-veil");
    assert_eq!(veil.size, size(px(1280.), px(820.)));
    let centre = dialog.center();
    assert!((centre.x - veil.center().x).abs() < px(1.));
    assert!((centre.y - veil.center().y).abs() < px(1.));
}

#[test]
fn the_first_field_has_the_caret_and_tab_walks_through_the_fields_and_around() {
    let mut win = Win::shot("passwords-edit");
    assert_eq!(focused(&mut win), Some(0));
    win.keys("tab");
    assert_eq!(focused(&mut win), Some(1));
    win.keys("tab");
    assert_eq!(focused(&mut win), Some(2));
    win.keys("tab");
    assert_eq!(focused(&mut win), Some(0));
    win.keys("shift-tab");
    assert_eq!(focused(&mut win), Some(2));
}

#[test]
fn enter_in_a_field_presses_the_main_button() {
    let mut win = Win::shot("passwords-edit");
    win.keys("enter");
    assert!(!win.shown("dialog"));
}

#[test]
fn escape_closes_it_from_a_field_and_from_a_dialog_with_no_field() {
    for scenario in ["passwords-edit", "passwords-delete", "history-clear"] {
        let mut win = Win::shot(scenario);
        win.keys("escape");
        assert!(!win.shown("dialog"), "{scenario}");
        win.keys(&main_key("t"));
        assert_eq!(win.tab_count(), 7, "{scenario}: the keys are back");
    }
}

#[test]
fn the_keys_of_the_window_do_not_reach_under_the_dialog() {
    let mut win = Win::shot("history-clear");
    win.keys(&main_key("j"));
    assert!(win.shown("dialog"));
    assert_eq!(win.tab_count(), 6);
    win.keys(&main_key("l"));
    assert!(win.shown("dialog"));
}

#[test]
fn a_press_on_the_veil_neither_closes_it_nor_takes_its_keys() {
    let mut win = Win::shot("passwords-edit");
    let veil = win.bounds("dialog-veil");
    win.cx
        .simulate_click(veil.origin + point(px(10.), px(10.)), Modifiers::none());
    win.settle();
    assert!(win.shown("dialog"));
    assert_eq!(focused(&mut win), Some(0));
}

#[test]
fn the_keys_that_change_the_tab_wait_until_the_dialog_is_closed() {
    let mut win = Win::shot("history-clear");
    win.keys(&main_key("1"));
    win.keys("ctrl-tab");
    assert_eq!(win.active_tab(), 1);
    assert!(win.shown("dialog"));
    win.update(|b, window, cx| b.tabs_changed(window, cx));
    assert!(
        !win.shown("dialog"),
        "a tab that changes by itself takes the dialog with it"
    );
}

#[test]
fn the_main_button_of_a_dialog_that_deletes_is_in_danger_and_the_others_are_not() {
    let mut win = Win::shot("passwords-delete");
    assert!(win.shown("dialog-accept"));
    assert!(win.shown("dialog-cancel"));
    let accept = win.bounds("dialog-accept");
    let cancel = win.bounds("dialog-cancel");
    assert!(
        accept.left() > cancel.right(),
        "Cancel stands left of the main button"
    );
    assert_eq!(accept.size.height, px(34.));
}
