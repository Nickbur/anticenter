//! Newer versions (AC40): the question to GitHub, the download checked against
//! our key, the version that waits for the next start, and "Restart now". The
//! answers come from a test server; nothing is put in place or started.

use super::Win;
use crate::model::updates::Updates;
use crate::ui::dialog::Dialog;
use crate::ui::store::Store;
use crate::update::{SAMPLE, Staged, serve};
use jiff::ToSpan as _;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether a test version was asked to take over and open.
static REOPENED: AtomicBool = AtomicBool::new(false);

fn finish_nothing(_staged: &Staged, reopen: bool) -> Result<(), String> {
    if reopen {
        REOPENED.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Settings at About, with the answers of a test server that names `version`,
/// as a copy the installer put here and with "Update automatically" `auto`.
fn served(version: &str, package: Option<&'static [u8]>, auto: bool) -> Win {
    let mut win = Win::scenario("settings-about");
    win.change(|store| {
        store.feed = serve(version, package);
        store.installs = true;
        store.stage = |_, _| Ok(Staged::nowhere());
        store.finish = finish_nothing;
        store.settings.auto_update = auto;
    });
    win
}

fn updates(win: &Win) -> Updates {
    win.shared(|s| s.updates.clone())
}

#[test]
fn a_newer_version_comes_by_itself_and_waits_for_the_restart() {
    let mut win = served("99.0.0", Some(SAMPLE), true);
    assert!(!win.shown("update-mark"));
    win.press("check-updates");
    assert_eq!(updates(&win), Updates::Ready("99.0.0".into()));
    assert!(win.shared(|s| s.staged.is_some()));
    win.press("tab-0");
    assert!(win.shown("update-mark"));
    win.press("menu");
    win.keys("down enter");
    assert!(win.shown("update-restart"), "the first row leads here");
    win.press("update-restart");
    assert_eq!(win.read(|b| b.dialog.clone()), Some(Dialog::Restart));
    win.press("dialog-accept");
    assert!(REOPENED.load(Ordering::Relaxed), "the new version opens");
    assert!(win.shared(|s| s.staged.is_none()), "it took over once");
}

#[test]
fn by_hand_a_version_waits_until_it_is_installed_or_the_switch_is_on() {
    let mut win = served("99.0.0", Some(SAMPLE), false);
    win.press("check-updates");
    assert_eq!(updates(&win), Updates::Found("99.0.0".into()));
    assert!(win.shown("update-mark"));
    win.press("update-install");
    assert_eq!(updates(&win), Updates::Ready("99.0.0".into()));
    let mut win = served("99.0.0", Some(SAMPLE), false);
    win.press("check-updates");
    win.press("switch-auto-update");
    assert!(win.shared(|s| s.settings.auto_update));
    assert_eq!(updates(&win), Updates::Ready("99.0.0".into()));
    win.press("switch-auto-update");
    assert!(!win.shared(|s| s.settings.auto_update));
}

#[test]
fn a_copy_from_a_package_manager_only_says_that_a_version_is_out() {
    let mut win = served("99.0.0", Some(SAMPLE), true);
    win.change(|store| store.installs = false);
    win.press("check-updates");
    assert_eq!(updates(&win), Updates::Found("99.0.0".into()));
    assert!(win.shown("update-news") && !win.shown("update-install"));
}

#[test]
fn a_download_that_our_key_did_not_sign_is_not_put_in_place() {
    let mut win = served("99.0.0", Some(b"not what was signed"), true);
    win.press("check-updates");
    let Updates::Failed(why) = updates(&win) else {
        panic!("the download was changed on its way")
    };
    assert!(why.contains("isn't signed with our key"), "{why}");
    assert!(win.shared(|s| s.staged.is_none()));
}

#[test]
fn a_failed_question_can_be_asked_again_and_a_version_has_its_news() {
    let mut win = served("99.0.0", None, true);
    win.press("check-updates");
    assert_eq!(
        updates(&win),
        Updates::Failed("GitHub has no release to compare with".into())
    );
    assert!(win.shown("check-updates"));
    let mut win = Win::scenario("update-ready");
    win.press("update-news");
    let address = win.address().unwrap();
    assert!(address.ends_with("/releases/tag/v0.2.0"), "{address}");
}

#[test]
fn the_question_comes_once_a_day_while_the_switch_is_on() {
    let mut win = Win::scenario("settings-about");
    let now = win.shared(|s| s.clock.now());
    assert!(win.shared(Store::is_due), "nobody has asked yet");
    let hours = |n: i64| now.checked_add(n.hours()).unwrap();
    for (asked, due) in [
        (now, false),
        (hours(-23), false),
        (hours(-24), true),
        (hours(1), true),
    ] {
        win.change(|store| store.asked = Some(asked));
        assert_eq!(win.shared(Store::is_due), due, "asked at {asked}");
    }
    win.change(|store| {
        store.asked = None;
        store.settings.auto_update = false;
    });
    assert!(!win.shared(Store::is_due));
}

#[test]
fn the_daily_question_says_nothing_when_github_does_not_answer() {
    let mut win = served("99.0.0", None, true);
    let before = updates(&win);
    win.update(|browser, _, cx| Store::watch_updates(browser.store.clone(), cx));
    win.settle();
    assert_eq!(updates(&win), before);
    assert!(win.shared(|s| s.asked.is_none()), "it asks again soon");
    let mut win = served("99.0.0", Some(SAMPLE), true);
    win.update(|browser, _, cx| Store::watch_updates(browser.store.clone(), cx));
    win.settle();
    assert_eq!(updates(&win), Updates::Ready("99.0.0".into()));
    assert!(win.shared(|s| s.asked.is_some()));
}
