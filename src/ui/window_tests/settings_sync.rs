//! The sign-in to sync and what a signed-in account shows.

use super::{Win, main_key};
use crate::model::sync::{DEMO_CODE, DEMO_EMAIL, DEMO_PASSPHRASE, Step};
use crate::ui::dialog::Dialog;

fn step(win: &Win) -> Step {
    win.read(|b| b.sign_in.step())
}

fn open_dialog(win: &mut Win) {
    win.press("settings-section-sync");
    win.press("sync-sign-in");
    assert!(win.shown("dialog"));
}

fn at_code(email: &str) -> Win {
    let mut win = Win::scenario("settings-sync");
    open_dialog(&mut win);
    win.type_text(email);
    win.keys("enter");
    assert_eq!(step(&win), Step::Code);
    win
}

fn signed_in(win: &Win) -> bool {
    win.shared(|s| s.account.is_some())
}

fn code_boxes(win: &mut Win) -> String {
    win.update(|b, _, cx| b.own.settings.code.read(cx).value().to_string())
}

#[test]
fn the_sign_in_opens_at_the_email_with_the_caret_in_the_field() {
    let mut win = Win::scenario("settings-sync");
    assert!(!signed_in(&win));
    open_dialog(&mut win);
    assert_eq!(step(&win), Step::Email);
    assert!(win.shown("field-email"));
    win.type_text("olena");
    win.keys("enter");
    assert_eq!(step(&win), Step::Email, "that is not an address");
    assert!(win.shown("error-email"));
    assert!(win.shown("dialog"));
}

#[test]
fn the_time_of_the_new_code_runs_from_thirty_seconds_to_a_link() {
    let mut win = at_code(DEMO_EMAIL);
    assert_eq!(win.read(|b| b.sign_in.resend_in()), 30);
    assert!(win.shown("sync-resend-wait"));
    assert!(!win.shown("sync-resend"));
    for _ in 0..6 {
        win.wait(1000);
    }
    assert_eq!(win.read(|b| b.sign_in.resend_in()), 24);
    for _ in 0..24 {
        win.wait(1000);
    }
    assert_eq!(win.read(|b| b.sign_in.resend_in()), 0);
    assert!(win.shown("sync-resend"));
    assert!(!win.shown("sync-resend-wait"));
    win.press("sync-resend");
    assert_eq!(win.read(|b| b.sign_in.resend_in()), 30);
    assert!(win.shown("sync-resend-wait"));
}

#[test]
fn the_clock_stops_when_the_dialog_closes() {
    let mut win = at_code(DEMO_EMAIL);
    assert!(win.read(|b| b.code_clock.is_some()));
    win.keys("escape");
    assert!(!win.shown("dialog"));
    assert!(win.read(|b| b.code_clock.is_none()));
}

#[test]
fn a_wrong_code_is_said_and_the_boxes_start_again() {
    let mut win = at_code(DEMO_EMAIL);
    win.type_text("123456");
    assert!(win.shown("error-code"));
    assert_eq!(step(&win), Step::Code);
    assert_eq!(code_boxes(&mut win), "");
    win.type_text("40821");
    assert_eq!(
        code_boxes(&mut win),
        "40821",
        "the digits move on by themselves"
    );
    win.type_text("7");
    assert_eq!(step(&win), Step::Unlock);
}

#[test]
fn the_code_is_taken_from_a_paste_as_well() {
    let mut win = at_code(DEMO_EMAIL);
    win.copy_to_clipboard("408 217");
    win.keys(&main_key("v"));
    assert_eq!(step(&win), Step::Unlock);
    let mut win = at_code(DEMO_EMAIL);
    win.copy_to_clipboard("4082");
    win.keys(&main_key("v"));
    assert_eq!(code_boxes(&mut win), "4082");
    win.type_text("17");
    assert_eq!(step(&win), Step::Unlock);
}

#[test]
fn a_new_code_takes_the_error_away() {
    let mut win = at_code(DEMO_EMAIL);
    win.type_text("111111");
    assert!(win.shown("error-code"));
    for _ in 0..30 {
        win.wait(1000);
    }
    win.press("sync-resend");
    assert!(!win.shown("error-code"));
}

#[test]
fn the_first_computer_sets_a_passphrase_with_rules_then_saves_the_recovery_code() {
    let mut win = at_code("olena.m@example.com");
    win.type_text(DEMO_CODE);
    assert_eq!(step(&win), Step::SetPassphrase);
    win.type_text("short");
    win.keys("tab");
    win.type_text("short");
    win.keys("enter");
    assert_eq!(step(&win), Step::SetPassphrase);
    assert!(win.shown("error-passphrase"));
    assert!(!win.shown("error-repeat-it"));
    win.keys("shift-tab");
    win.keys(&main_key("a"));
    win.type_text("a longer passphrase");
    win.keys("enter");
    assert!(win.shown("error-repeat-it"), "the two don't match");
    assert!(!win.shown("error-passphrase"));
    win.keys("tab");
    win.keys(&main_key("a"));
    win.type_text("a longer passphrase");
    win.keys("enter");
    assert_eq!(step(&win), Step::Recovery);
    assert!(win.shown("recovery-code"));
    assert!(win.shown("recovery-hint"));
}

fn at_recovery() -> Win {
    let mut win = at_code("olena.m@example.com");
    win.type_text(DEMO_CODE);
    win.type_text("twelve chars");
    win.keys("tab");
    win.type_text("twelve chars");
    win.keys("enter");
    assert_eq!(step(&win), Step::Recovery);
    win
}

#[test]
fn syncing_starts_only_after_the_code_is_ticked_as_saved() {
    let mut win = at_recovery();
    win.press("dialog-accept");
    assert!(win.shown("dialog"));
    assert!(!signed_in(&win));
    win.keys("enter");
    assert!(win.shown("dialog"));
    win.press("sync-saved");
    assert!(!win.shown("recovery-hint"));
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert!(signed_in(&win));
    assert_eq!(
        win.shared(|s| s.account.as_ref().map(|a| a.email.clone()))
            .as_deref(),
        Some("olena.m@example.com")
    );
    assert!(win.shown("sync-status"));
    assert!(!win.shown("computer-1"));
    assert!(win.shown("computer-0"));
}

#[test]
fn the_code_is_copied_to_the_clipboard() {
    let mut win = at_recovery();
    let code = win.read(|b| b.sign_in.recovery().map(|c| c.text().to_string()));
    win.press("sync-copy-code");
    assert_eq!(win.clipboard(), code);
    assert!(win.read(|b| b.sign_in.has_copied_code()));
    assert_eq!(code.map(|c| c.len()), Some(8 * 4 + 7));
}

#[test]
fn a_further_computer_enters_its_passphrase_and_may_use_the_recovery_code() {
    let mut win = at_code(DEMO_EMAIL);
    win.type_text(DEMO_CODE);
    assert_eq!(step(&win), Step::Unlock);
    win.type_text("some other passphrase");
    win.keys("enter");
    assert!(win.shown("error-passphrase"));
    assert!(!signed_in(&win));
    win.press("sync-use-recovery");
    assert_eq!(step(&win), Step::UnlockWithRecovery);
    win.type_text("AAAA-BBBB");
    win.keys("enter");
    assert!(win.shown("error-recovery-code"));
    assert!(win.shown("dialog"));
    win.keys(&main_key("a"));
    win.type_text("k7qm-2xpd-v9ht-rc4n-8wjl-zd3f-6bye-m5ga");
    win.keys("enter");
    assert!(!win.shown("dialog"));
    assert_eq!(
        win.shared(|s| s.account.as_ref().map_or(0, |a| a.computers.len())),
        2
    );
}

#[test]
fn the_right_passphrase_signs_in_with_the_other_computer_listed() {
    let mut win = at_code(DEMO_EMAIL);
    win.type_text(DEMO_CODE);
    win.type_text(DEMO_PASSPHRASE);
    win.keys("enter");
    assert!(!win.shown("dialog"));
    assert!(signed_in(&win));
    assert!(win.shown("computer-1"));
    assert!(win.shown("sync-email"));
}

#[test]
fn escape_and_cancel_end_the_sign_in_at_any_step() {
    let mut win = Win::scenario("settings-sync");
    open_dialog(&mut win);
    win.keys("escape");
    assert!(!win.shown("dialog"));
    let mut win = at_recovery();
    win.press("dialog-cancel");
    assert!(!win.shown("dialog"));
    assert!(!signed_in(&win));
    win.press("sync-sign-in");
    assert_eq!(step(&win), Step::Email, "it starts from the address again");
    assert_eq!(win.read(|b| b.dialog.clone()), Some(Dialog::SignIn));
}

#[test]
fn a_signed_in_account_shows_its_data_and_computers() {
    let mut win = Win::scenario("settings-synced");
    assert!(win.shown("sync-email"));
    assert_eq!(
        win.shared(|s| s
            .account
            .as_ref()
            .and_then(|a| a.synced)
            .map(|at| crate::model::clock::ago_text(at, s.clock.now()))),
        Some("2 minutes ago".into())
    );
    assert!(!win.shown("sync-failed"));
    for data in ["bookmarks", "passwords", "history", "tabs"] {
        assert!(
            win.shown(Box::leak(format!("switch-sync-{data}").into_boxed_str())),
            "{data}"
        );
    }
    win.press("switch-sync-passwords");
    assert!(!win.shared(|s| {
        s.account
            .as_ref()
            .is_some_and(|a| a.syncs(crate::model::sync::Data::Passwords))
    }));
    assert!(win.shown("computer-0"));
    assert!(win.shown("computer-1"));
    assert!(
        !win.shown("computer-remove-0"),
        "this computer cannot be removed"
    );
    win.press("computer-remove-1");
    assert!(!win.shown("computer-1"));
}

#[test]
fn sync_now_ends_a_failure_and_sets_the_time() {
    let mut win = Win::scenario("settings-sync-failed");
    assert!(win.shown("sync-failed"));
    win.press("sync-now");
    assert!(!win.shown("sync-failed"));
    assert_eq!(
        win.shared(|s| s.account.as_ref().and_then(|a| a.synced)),
        Some(crate::demo::NOW)
    );
}

#[test]
fn signing_out_asks_first_and_keeps_nothing_signed_in() {
    let mut win = Win::scenario("settings-synced");
    win.press("sync-sign-out");
    assert!(win.shown("dialog"));
    win.press("dialog-cancel");
    assert!(signed_in(&win));
    win.press("sync-sign-out");
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert!(!signed_in(&win));
    assert!(win.shown("sync-sign-in"));
    assert!(!win.shown("sync-email"));
}
