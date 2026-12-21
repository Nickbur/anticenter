//! What sites ask for, what is set for each, and the section "Sites" (AC39).

use super::Win;
use crate::model::page::Page;
use crate::model::sections::Section;
use crate::model::site::{Answer, Permission};
use crate::ui::dialog::Dialog;
use crate::ui::over::Over;
use gpui_kit::{Modifiers, px, size};

const TIDES: &str = "https://docs.harbor.example/tides";
const HARBOR: &str = "docs.harbor.example";

fn answer(win: &Win, permission: Permission) -> Answer {
    win.shared(|s| s.sites.answer(HARBOR, permission))
}

/// The section "Sites" in a window tall enough to show all of it.
fn sites() -> Win {
    let mut win = Win::scenario("settings-sites");
    win.cx.simulate_resize(size(px(1280.), px(1900.)));
    win.settle();
    win
}

#[test]
fn a_page_asks_once_it_is_open_and_always_is_remembered() {
    let mut win = Win::scenario("browsing");
    win.open_address(TIDES);
    assert!(!win.shown("asks"));
    win.wait(1200);
    assert!(win.shown("asks"));
    let (field, asks) = (win.bounds("address"), win.bounds("asks"));
    assert_eq!(asks.left(), field.left());
    win.press("asks-always");
    assert!(!win.shown("asks"));
    assert_eq!(answer(&win, Permission::Location), Answer::Allow);
    win.press("reload");
    win.wait(1200);
    assert!(!win.shown("asks"), "it has its answer");
}

#[test]
fn block_is_remembered_and_once_or_no_answer_is_not() {
    let mut win = Win::scenario("asks");
    win.press("asks-once");
    assert_eq!(answer(&win, Permission::Location), Answer::Ask);
    win.press("reload");
    win.wait(1200);
    assert!(win.shown("asks"), "it asks again");
    win.keys("escape");
    assert!(!win.shown("asks"));
    win.press("tab-1");
    win.press("tab-0");
    assert!(!win.shown("asks"), "not now is an answer for this visit");
    win.press("reload");
    win.wait(1200);
    win.press("asks-block");
    assert_eq!(answer(&win, Permission::Location), Answer::Block);
}

#[test]
fn a_page_in_the_background_asks_when_its_tab_is_shown() {
    let mut win = Win::scenario("browsing");
    win.open_address(TIDES);
    win.press("tab-1");
    win.wait(1200);
    assert!(!win.shown("asks"));
    win.press("tab-0");
    assert!(win.shown("asks"));
    win.press("tab-1");
    win.press("tab-0");
    assert!(!win.shown("asks"), "seen and left, it means not now");
}

#[test]
fn a_private_window_has_no_answer_for_next_time() {
    let mut win = Win::scenario("browsing");
    let mut private = win.other(true);
    private.update(|b, window, cx| b.open_address(TIDES, window, cx));
    private
        .cx
        .executor()
        .advance_clock(std::time::Duration::from_millis(1300));
    private.settle();
    assert!(private.shown("asks") && !private.shown("asks-always"));
    let block = private.cx.debug_bounds("asks-block").unwrap().center();
    private.cx.simulate_click(block, Modifiers::none());
    private.settle();
    assert!(!private.shown("asks"));
    assert_eq!(answer(&win, Permission::Location), Answer::Ask);
}

#[test]
fn the_zoom_of_a_page_is_the_zoom_of_its_site() {
    let mut win = Win::scenario("browsing");
    let zoom = |win: &Win| win.read(|b| b.tabs.active().zoom);
    win.keys(&super::main_key("="));
    assert_eq!(win.shared(|s| s.sites.zoom("night-sky.example")), Some(110));
    win.open_address("https://docs.harbor.example/first-ledger");
    assert_eq!(zoom(&win), 100, "another site has its own");
    win.open_address("https://harbor-photos.example/");
    assert_eq!(zoom(&win), 125);
    win.open_address("https://night-sky.example/december");
    assert_eq!(zoom(&win), 110);
    win.keys(&super::main_key("0"));
    assert_eq!(win.shared(|s| s.sites.zoom("night-sky.example")), None);
    let mut private = win.other(true);
    private.update(|b, window, cx| {
        b.open_address("https://night-sky.example/", window, cx);
        b.run(crate::ui::command::Command::ZoomIn, window, cx);
    });
    assert_eq!(win.shared(|s| s.sites.zoom("night-sky.example")), None);
}

#[test]
fn the_answers_for_all_sites_are_set_side_by_side() {
    let mut win = sites();
    assert!(!win.shown("usual-pop-ups-ask"), "a site cannot ask for it");
    win.press("usual-camera-block");
    win.press("usual-pop-ups-allow");
    assert_eq!(answer(&win, Permission::Camera), Answer::Block);
    assert_eq!(answer(&win, Permission::PopUps), Answer::Allow);
    win.press("usual-camera-ask");
    assert_eq!(answer(&win, Permission::Camera), Answer::Ask);
}

#[test]
fn a_site_opens_to_everything_that_is_set_for_it() {
    let mut win = sites();
    assert!(!win.shown("site-rules"));
    win.press("site-docs.harbor.example");
    assert!(win.shown("site-rules"));
    win.press("site-notifications-allow");
    assert_eq!(answer(&win, Permission::Notifications), Answer::Allow);
    win.press("site-blocking");
    assert!(win.shared(|s| s.blocking.is_off(HARBOR)));
    win.press("site-awake");
    assert!(win.shared(|s| s.sites.is_awake(HARBOR)));
    assert!(!win.shown("site-zoom-reset"), "it has the usual zoom");
    win.press("site-data-clear");
    assert_eq!(win.shared(|s| s.sites.data(HARBOR)), None);
    assert!(!win.shown("site-data-clear"));
    win.press("site-harbor-photos.example");
    win.press("site-zoom-reset");
    assert_eq!(win.shared(|s| s.sites.zoom("harbor-photos.example")), None);
}

#[test]
fn the_search_narrows_the_sites() {
    let mut win = sites();
    assert!(win.shown("site-trains.example"));
    win.press("site-search");
    win.type_text("Harbor");
    assert!(win.shown("site-docs.harbor.example"));
    assert!(!win.shown("site-trains.example"));
    win.type_text("zzz");
    assert!(win.shown("sites-none"));
}

#[test]
fn a_forgotten_site_leaves_no_visit_and_keeps_its_bookmarks() {
    let mut win = sites();
    let visits = |win: &Win| {
        win.shared(|s| {
            let entries = s.history.entries();
            entries.filter(|e| e.address.contains(HARBOR)).count()
        })
    };
    let bookmarks = win.shared(|s| s.bookmarks.total());
    assert!(visits(&win) > 0);
    win.press("site-docs.harbor.example");
    win.press("site-forget");
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(Dialog::ForgetSite(HARBOR.into()))
    );
    win.press("dialog-accept");
    assert_eq!(visits(&win), 0);
    assert!(
        !win.shared(|s| s.known_sites())
            .contains(&HARBOR.to_string())
    );
    let closed = win.shared(|s| {
        let now = s.clock.now();
        let tabs = s.closed.recent(now).into_iter();
        tabs.filter(|t| t.closing.tab.address.as_deref().unwrap().contains(HARBOR))
            .count()
    });
    assert_eq!(closed, 0);
    assert_eq!(win.shared(|s| s.bookmarks.total()), bookmarks);
}

#[test]
fn the_site_info_leads_to_the_rules_of_the_site() {
    let mut win = Win::scenario("browsing");
    win.press("tab-1");
    win.press("connection");
    assert!(win.shown("site-info-rules"));
    win.press("site-info-settings");
    let page = win.page();
    let sites = crate::model::own::OwnPage::Settings(Section::Sites);
    assert_eq!(page, Page::Own(sites));
    assert_eq!(
        win.read(|b| b.own.settings.open_site.clone()).as_deref(),
        Some(HARBOR)
    );
    assert!(!win.shown("site-trains.example"), "only this one is listed");
}

#[test]
fn a_dangerous_site_is_stopped_until_the_setting_is_off() {
    let mut win = Win::scenario("browsing");
    let dangerous = crate::demo::DANGEROUS;
    win.open_address(dangerous);
    win.wait(1200);
    let trouble = crate::model::page::Trouble::Dangerous;
    assert_eq!(win.page(), Page::Trouble(trouble));
    assert!(win.shown("trouble-go-back") && win.shown("trouble-open-anyway"));
    win.change(|s| s.settings.block_dangerous = false);
    win.press("reload");
    win.wait(1200);
    assert_eq!(win.page(), Page::NoPicture);
}

#[test]
fn an_unencrypted_site_opens_at_once_when_the_question_is_off() {
    let mut win = Win::scenario("browsing");
    win.change(|s| s.settings.ask_unencrypted = false);
    win.press("tab-4");
    win.press("reload");
    win.wait(1200);
    assert_eq!(win.page(), Page::NoPicture);
}

#[test]
fn the_question_does_not_come_over_what_is_open() {
    let mut win = Win::scenario("browsing");
    win.open_address(TIDES);
    win.press("menu");
    win.wait(1200);
    assert_eq!(win.read(|b| b.over), Some(Over::Menu));
    win.keys("escape");
    win.press("tab-1");
    win.press("tab-0");
    assert!(win.shown("asks"), "it waits for the tab to be shown again");
}
