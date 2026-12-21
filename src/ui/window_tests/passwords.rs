//! The page of the passwords and passkeys.

use super::{Win, main_key};
use crate::ui::Dialog;

const SHOP: &str = "telescope-shop.example";

fn id_of(win: &Win, site: &str) -> u64 {
    win.shared(|s| {
        let logins = s.passwords.logins(site);
        logins
            .iter()
            .find(|login| login.site == site)
            .expect("a login")
            .id
    })
}

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn shown(win: &Win, id: u64) -> bool {
    win.read(|b| b.own.shown.contains_key(&id))
}

/// The page of the passwords, with the question of the system turned off.
fn confirmed() -> Win {
    let mut win = Win::shot("passwords");
    win.change(|store| store.settings.confirm_passwords = false);
    win
}

#[test]
fn two_lists_under_their_own_headings_with_eleven_and_three_rows() {
    let mut win = confirmed();
    assert!(win.shown("passwords-list"));
    assert!(win.shown("passkeys-list"));
    let logins = win.shared(|s| s.passwords.logins("").len());
    let passkeys = win.shared(|s| s.passwords.passkeys("").len());
    assert_eq!((logins, passkeys), (11, 3));
    for id in 1..=11 {
        assert!(win.shown(named(format!("login-row-{id}"))), "{id}");
    }
    for id in 12..=14 {
        assert!(win.shown(named(format!("passkey-row-{id}"))), "{id}");
    }
    assert_eq!(win.bounds("login-row-1").size.height, gpui_kit::px(48.));
}

#[test]
fn a_hidden_password_is_ten_discs_and_not_characters() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    let dots = win.bounds(named(format!("password-dots-{id}")));
    assert!(dots.size.width > gpui_kit::px(90.));
    assert!(!win.shown(named(format!("password-text-{id}"))));
}

#[test]
fn the_eye_shows_and_hides_a_password() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-eye-{id}"));
    assert!(shown(&win, id));
    assert!(win.shown(named(format!("password-text-{id}"))));
    assert!(!win.shown(named(format!("password-dots-{id}"))));
    win.press_named(&format!("password-eye-{id}"));
    assert!(!shown(&win, id));
    assert!(win.shown(named(format!("password-dots-{id}"))));
}

#[test]
fn a_shown_password_hides_itself_after_30_seconds() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-eye-{id}"));
    win.wait(29_000);
    assert!(shown(&win, id));
    win.wait(1_500);
    assert!(!shown(&win, id));
}

#[test]
fn showing_again_starts_the_30_seconds_again_and_hiding_stops_the_old_timer() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-eye-{id}"));
    win.wait(20_000);
    win.press_named(&format!("password-eye-{id}"));
    win.press_named(&format!("password-eye-{id}"));
    win.wait(15_000);
    assert!(shown(&win, id), "the first timer is gone");
    win.wait(16_000);
    assert!(!shown(&win, id));
}

#[test]
fn a_shown_password_hides_when_the_tab_changes() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-eye-{id}"));
    win.keys(&main_key("1"));
    win.keys(&main_key("2"));
    assert!(win.shown("passwords-page"));
    assert!(!shown(&win, id));
}

#[test]
fn copy_puts_the_password_on_the_clipboard_and_says_copied_for_2_seconds() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    let password = win.shared(|s| s.passwords.login(id).unwrap().password.clone());
    win.press_named(&format!("password-copy-{id}"));
    assert_eq!(win.clipboard(), Some(password));
    assert_eq!(win.read(|b| b.own.copied.as_ref().map(|c| c.0)), Some(id));
    win.wait(1_900);
    assert!(win.read(|b| b.own.copied.is_some()));
    win.wait(300);
    assert!(win.read(|b| b.own.copied.is_none()));
}

#[test]
fn the_clipboard_is_emptied_after_a_minute_if_it_still_holds_the_password() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-copy-{id}"));
    win.wait(59_000);
    assert!(win.clipboard().is_some_and(|text| !text.is_empty()));
    win.wait(2_000);
    assert_eq!(win.clipboard().unwrap_or_default(), "");
}

#[test]
fn the_clipboard_is_left_alone_when_something_else_was_copied_since() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-copy-{id}"));
    win.copy_to_clipboard("a shopping list");
    win.wait(61_000);
    assert_eq!(win.clipboard().as_deref(), Some("a shopping list"));
}

#[test]
fn delete_asks_first_and_the_password_goes_only_on_the_main_button() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.press_named(&format!("password-delete-{id}"));
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(Dialog::DeletePassword(id))
    );
    win.press("dialog-cancel");
    assert!(win.shared(|s| s.passwords.login(id).is_some()));
    win.press_named(&format!("password-delete-{id}"));
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert!(win.shared(|s| s.passwords.login(id).is_none()));
    assert!(!win.shown(named(format!("login-row-{id}"))));
}

#[test]
fn a_passkey_is_deleted_from_its_row() {
    let mut win = Win::shot("passwords-search");
    win.press("passkey-delete-12");
    assert!(!win.shown("passkey-row-12"));
    assert_eq!(win.shared(|s| s.passwords.passkeys("").len()), 2);
}

#[test]
fn one_search_filters_both_lists() {
    let mut win = Win::shot("passwords-search");
    assert!(win.shown("passwords-list") && win.shown("passkeys-list"));
    let (logins, passkeys) = win.shared(|s| {
        (
            s.passwords.logins("harbor").len(),
            s.passwords.passkeys("harbor").len(),
        )
    });
    assert_eq!((logins, passkeys), (2, 2));
    win.type_text(" photos");
    assert!(win.shown("passwords-list") && win.shown("passkeys-list"));
    win.press("passwords-search");
    win.type_text("trains");
    assert!(win.shared(|s| s.passwords.passkeys("harbor photos trains").is_empty()));
}

#[test]
fn a_search_with_nothing_found_says_so_and_clears() {
    let mut win = confirmed();
    win.press("passwords-search");
    win.type_text("tomato");
    assert!(win.shown("passwords-nothing-found"));
    assert!(!win.shown("passwords-list"));
    win.press("passwords-clear-search");
    assert!(win.shown("passwords-list"));
}

#[test]
fn nothing_saved_says_so() {
    let mut win = Win::shot("passwords-empty");
    assert!(win.shown("passwords-empty"));
    assert!(!win.shown("passwords-list"));
    assert!(win.shown("passwords-add"));
}

#[test]
fn double_click_and_the_pencil_open_the_dialog_with_the_login_in_it() {
    let mut win = confirmed();
    let id = id_of(&win, SHOP);
    win.double_click(named(format!("login-row-{id}")));
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(Dialog::Password {
            id: Some(id),
            pressed_save: false
        })
    );
    let site = win.update(|b, _, cx| b.own.site.read(cx).value().to_string());
    assert_eq!(site, SHOP);
    win.keys("escape");
    assert!(!win.shown("dialog"));
    win.press_named(&format!("password-edit-{id}"));
    assert!(win.shown("dialog"));
}

#[test]
fn save_changes_the_login_in_place() {
    let mut win = Win::shot("passwords-edit");
    let id = id_of(&win, SHOP);
    win.type_text("-2");
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert_eq!(
        win.shared(|s| s.passwords.login(id).unwrap().site.clone()),
        "telescope-shop.example-2"
    );
}

#[test]
fn add_password_opens_the_same_dialog_empty_and_saves_a_new_login() {
    let mut win = confirmed();
    win.press("passwords-add");
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(Dialog::Password {
            id: None,
            pressed_save: false
        })
    );
    assert_eq!(
        win.update(|b, _, cx| b.own.site.read(cx).value().to_string()),
        ""
    );
    win.type_text("https://Photo-Walks.example/login");
    win.keys("tab");
    win.type_text("olena_m");
    win.keys("tab");
    win.type_text("walk-4-sunsets");
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    let id = id_of(&win, "photo-walks.example");
    let login = win.shared(|s| s.passwords.login(id).cloned().unwrap());
    assert_eq!(
        (login.user.as_str(), login.password.as_str()),
        ("olena_m", "walk-4-sunsets")
    );
    assert_eq!(win.shared(|s| s.passwords.logins("").len()), 12);
    assert!(win.shown(named(format!("login-row-{id}"))));
}

#[test]
fn a_missing_field_is_named_only_after_save_was_pressed() {
    let mut win = confirmed();
    win.press("passwords-add");
    assert!(!win.shown("error-site") && !win.shown("error-user-name"));
    win.type_text("a.example");
    win.press("dialog-accept");
    assert!(win.shown("dialog"), "it stays open");
    assert!(!win.shown("error-site"));
    assert!(win.shown("error-user-name"));
    assert!(win.shown("error-password"));
    assert_eq!(win.shared(|s| s.passwords.logins("").len()), 11);
    // The caret went to the first field that was missing: the user name.
    win.keys("shift-tab");
    win.keys(&main_key("a"));
    win.keys("backspace");
    assert!(win.shown("error-site"));
}
