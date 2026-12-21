//! The settings of the start, the languages, the tabs, the privacy, the
//! passwords and the text sizes, and what they change (AC38).

use super::{Win, main_key};
use crate::model::choices::{Dns, KeepHistory, SleepAfter};
use crate::model::settings::OnStart;
use crate::model::suggest::Kind;
use crate::model::updates::Updates;
use crate::ui::dialog::Dialog;
use crate::ui::own::Secret;
use gpui_kit::{px, size};

/// A section in a window tall enough to show all of it.
fn section(name: &str) -> Win {
    let mut win = Win::scenario(name);
    win.cx.simulate_resize(size(px(1280.), px(1500.)));
    win.settle();
    win
}

#[test]
fn the_start_can_open_pages_that_are_added_taken_and_removed() {
    let mut win = section("settings");
    assert!(!win.shown("start-page-0"));
    win.press("start-pages");
    assert_eq!(win.shared(|s| s.settings.on_start), OnStart::Pages);
    assert!(win.shown("start-page-1") && !win.shown("start-page-2"));
    win.press("start-page-field");
    win.type_text("two words");
    win.press("start-page-add");
    assert!(!win.shown("start-page-2"), "that is no address");
    assert!(win.shown("start-page-wrong"));
    win.press("start-page-field");
    win.keys(&main_key("a"));
    win.type_text("weather.example/lviv");
    win.keys("enter");
    let pages = win.shared(|s| s.settings.start_pages.clone());
    assert_eq!(pages[2], "https://weather.example/lviv");
    assert!(!win.shown("start-page-wrong"));
    win.press("start-page-remove-0");
    assert_eq!(win.shared(|s| s.settings.start_pages.len()), 2);
    win.press("start-page-tabs");
    let pages = win.shared(|s| s.settings.start_pages.clone());
    assert_eq!(pages.len(), 5, "the sites of the open tabs, not this page");
    assert!(pages.iter().all(|page| page.starts_with("http")));
}

#[test]
fn languages_are_ordered_added_and_checked_for_spelling() {
    let mut win = section("settings");
    let codes = |win: &Win| {
        win.shared(|s| {
            let own = s.settings.languages.list().iter();
            own.map(|own| own.language.code).collect::<Vec<_>>()
        })
    };
    assert_eq!(codes(&win), ["uk", "en", "pl"]);
    win.press("language-up-pl");
    win.press("language-remove-en");
    assert_eq!(codes(&win), ["uk", "pl"]);
    win.press("language-add");
    assert!(win.shown("languages-others"));
    assert!(!win.shown("language-other-uk"), "it is there already");
    win.press("language-other-cs");
    assert_eq!(codes(&win), ["uk", "pl", "cs"]);
    assert!(!win.shown("languages-others"));
    win.press("spelling-pl");
    let checked = win.shared(|s| s.settings.languages.list()[1].spelling);
    assert!(!checked);
    win.press("switch-spelling");
    assert!(!win.shown("spelling-pl"), "nothing to tick while it is off");
}

#[test]
fn a_tab_nobody_looks_at_falls_asleep_and_loads_when_it_is_shown() {
    let mut win = Win::scenario("browsing");
    let asleep = |win: &Win| {
        win.read(|b| {
            let tabs = b.tabs.list().iter();
            tabs.map(|tab| tab.asleep).collect::<Vec<_>>()
        })
    };
    assert_eq!(asleep(&win), [false, false, false, true, false]);
    assert!(win.shown("tab-moon-3"));
    win.change(|s| {
        s.settings.sleep_after = SleepAfter::HalfHour;
        s.sites.set_awake("wpt.fyi", true);
    });
    for _ in 0..32 {
        win.wait(60_000);
    }
    assert_eq!(asleep(&win), [false, true, false, true, true]);
    win.press("tab-1");
    assert!(win.read(|b| b.tabs.active().is_loading()));
    win.wait(1200);
    assert_eq!(asleep(&win), [false, false, false, true, true]);
}

#[test]
fn no_tab_sleeps_when_the_setting_is_off() {
    let mut win = section("settings-tabs");
    assert!(win.shown("sleep-after-half-hour"));
    win.press("sleep-after-half-hour");
    win.press("switch-sleep");
    assert!(!win.shown("sleep-after-half-hour"));
    for _ in 0..32 {
        win.wait(60_000);
    }
    let sleeping = win.read(|b| b.tabs.list().iter().filter(|tab| tab.asleep).count());
    assert_eq!(sleeping, 1, "the one that slept from the start");
}

#[test]
fn the_menu_of_a_tab_puts_it_to_sleep() {
    let mut win = Win::scenario("browsing");
    let id = win.read(|b| b.tabs.list()[2].id);
    assert!(win.read(|b| b.can_be_put_to_sleep(id)));
    win.update(|b, _, cx| b.put_to_sleep(id, cx));
    win.settle();
    assert!(win.shown("tab-moon-2"));
    assert!(!win.read(|b| b.can_be_put_to_sleep(id)));
    let front = win.read(|b| b.tabs.active().id);
    assert!(!win.read(|b| b.can_be_put_to_sleep(front)));
}

#[test]
fn several_tabs_close_after_a_question_when_the_setting_asks() {
    let mut win = section("settings-tabs");
    let others = |win: &Win| win.read(|b| b.tabs.others(b.tabs.active().id));
    win.press("switch-ask-close");
    let ids = others(&win);
    win.update(|b, window, cx| b.ask_to_close_tabs(ids.clone(), window, cx));
    win.settle();
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(Dialog::CloseTabs(ids.clone()))
    );
    win.press("dialog-cancel");
    assert_eq!(win.tab_count(), 6);
    let one = vec![ids[0]];
    win.update(|b, window, cx| b.ask_to_close_tabs(one, window, cx));
    win.settle();
    assert_eq!(win.tab_count(), 5, "one tab closes at once");
    let ids = others(&win);
    win.update(|b, window, cx| b.ask_to_close_tabs(ids, window, cx));
    win.settle();
    win.press("dialog-accept");
    assert_eq!(win.tab_count(), 1);
}

#[test]
fn the_window_closes_after_the_same_question() {
    let mut win = Win::scenario("browsing");
    assert!(win.update(|b, window, cx| b.may_close(window, cx)));
    win.change(|s| s.settings.ask_close = true);
    assert!(!win.update(|b, window, cx| b.may_close(window, cx)));
    win.settle();
    assert_eq!(win.read(|b| b.dialog.clone()), Some(Dialog::CloseWindow));
    win.press("dialog-cancel");
    let ids = win.read(|b| b.tabs.others(b.tabs.active().id));
    win.update(|b, window, cx| b.close_tabs(&ids, window, cx));
    assert!(win.update(|b, window, cx| b.may_close(window, cx)));
}

#[test]
fn the_engine_suggests_only_when_it_may_and_never_for_an_address() {
    let mut win = Win::scenario("browsing");
    let suggested = |win: &Win| {
        win.read(|b| {
            let rows = b.list.as_ref().map_or(&[][..], |list| &list.rows);
            rows.iter()
                .filter(|row| row.kind == Kind::Suggested)
                .count()
        })
    };
    win.keys(&main_key("l"));
    win.type_text("har");
    assert_eq!(suggested(&win), 0);
    win.change(|s| s.settings.suggestions = true);
    win.keys(&main_key("a"));
    win.type_text("har");
    assert_eq!(suggested(&win), 4);
    let second = win.read(|b| b.list.as_ref().unwrap().rows[1].clone());
    assert_eq!(
        second.address,
        "https://duckduckgo.com/?q=harbor%20tides%20today"
    );
    win.type_text("bor.example");
    assert_eq!(suggested(&win), 0);
}

#[test]
fn the_history_is_kept_as_long_as_the_setting_says() {
    let mut win = section("settings-privacy");
    let count = |win: &Win| win.shared(|s| s.history.visits().len());
    win.change(|s| {
        let old = jiff::civil::datetime(2026, 11, 2, 10, 0, 0, 0);
        s.history.visit("Old", "https://old.example/", old);
    });
    assert_eq!(count(&win), 41);
    win.press("keep-three-months");
    assert_eq!(count(&win), 41);
    win.press("keep-month");
    assert_eq!(count(&win), 40);
    assert_eq!(win.shared(|s| s.settings.keep_history), KeepHistory::Month);
    win.press("dns-quad9");
    assert_eq!(win.shared(|s| s.settings.dns), Dns::Quad9);
}

#[test]
fn what_is_ticked_goes_when_the_last_window_closes() {
    let mut win = section("settings-privacy");
    win.press("close-history");
    win.press("close-cookies");
    win.press("close-cache");
    win.press("close-cache");
    let clear = win.shared(|s| s.settings.clear_on_close);
    assert!(clear.history && clear.cookies && !clear.cache);
    let other = win.other(false);
    drop(other);
    win.change(|s| s.clear_on_close());
    assert!(win.shared(|s| s.history.is_empty()));
    assert!(win.shared(|s| s.sites.data("night-sky.example")).is_none());
}

#[test]
fn passwords_are_shown_after_a_confirmation_that_holds_five_minutes() {
    let mut win = Win::scenario("passwords");
    let id = win.browser.read_with(&win.cx, |b, cx| {
        b.login_of("telescope-shop.example", cx).unwrap()
    });
    let shown = |win: &Win| win.read(|b| b.own.shown.contains_key(&id));
    let eye: &'static str = Box::leak(format!("password-eye-{id}").into_boxed_str());
    win.press(eye);
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(Dialog::ConfirmPassword(Secret::Show(id)))
    );
    win.press("dialog-cancel");
    assert!(!shown(&win));
    win.press(eye);
    win.press("dialog-accept");
    assert!(shown(&win));
    win.press(eye);
    win.press(eye);
    assert!(shown(&win), "the answer holds");
    win.press(eye);
    win.wait(5 * 60 * 1000);
    win.press(eye);
    assert!(win.shown("dialog") && !shown(&win));
}

#[test]
fn the_text_sizes_go_step_by_step() {
    let mut win = section("settings-appearance");
    let before = win.bounds("size-sample");
    for _ in 0..3 {
        win.press("font-size-plus");
    }
    assert_eq!(win.shared(|s| s.settings.font_size), 22);
    assert!(win.bounds("size-sample").size.height >= before.size.height);
    win.press("least-size-plus");
    assert_eq!(win.shared(|s| s.settings.least_size), 9);
    win.press("least-size-minus");
    assert_eq!(win.shared(|s| s.settings.least_size), 0);
}

fn updates(win: &Win) -> Updates {
    win.shared(|s| s.updates.clone())
}

/// Lets a download run to its end.
fn download(win: &mut Win) {
    assert!(win.shown("update-bar") && !win.shown("update-mark"));
    for _ in 0..100 {
        win.wait(30);
    }
    assert_eq!(updates(win), Updates::Ready("0.2.0".into()));
    assert!(win.shown("update-mark"));
}

#[test]
fn a_newer_version_comes_by_itself_and_waits_for_the_restart() {
    let mut win = Win::scenario("settings-about");
    assert!(!win.shown("update-mark"));
    win.press("check-updates");
    assert_eq!(updates(&win), Updates::Asking);
    assert!(!win.shown("check-updates"), "it asks already");
    win.wait(900);
    download(&mut win);
    win.press("tab-0");
    win.press("menu");
    win.keys("down enter");
    assert!(win.shown("update-restart"), "the first row leads here");
    win.press("update-restart");
    assert_eq!(win.read(|b| b.dialog.clone()), Some(Dialog::Restart));
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
}

#[test]
fn by_hand_a_version_waits_until_it_is_installed_or_the_switch_is_on() {
    let mut win = Win::scenario("update-found");
    win.wait(60_000);
    assert_eq!(updates(&win), Updates::Found("0.2.0".into()));
    win.press("update-install");
    download(&mut win);
    let mut win = Win::scenario("update-found");
    win.press("switch-auto-update");
    assert!(win.shared(|s| s.settings.auto_update));
    download(&mut win);
    win.press("switch-auto-update");
    assert!(!win.shared(|s| s.settings.auto_update));
}

#[test]
fn a_failed_question_can_be_asked_again_and_a_version_has_its_news() {
    let mut win = Win::scenario("update-failed");
    assert!(win.shown("check-updates"));
    let mut win = Win::scenario("update-ready");
    win.press("update-news");
    let address = win.address().unwrap();
    assert!(address.ends_with("/releases/tag/v0.2.0"), "{address}");
}
