//! The pages of the browser in tabs: how they open, what the address field
//! says about them and how back and forward walk through them.

use super::{Win, history_key, main_key};
use crate::model::own::OwnPage;
use crate::model::page::Page;
use crate::ui::address::connection;

const PAGES: [(OwnPage, &str, &str); 3] = [
    (OwnPage::History, "menu-history", "history-page"),
    (OwnPage::Downloads, "menu-downloads", "downloads-page"),
    (OwnPage::Passwords, "menu-passwords", "passwords-page"),
];

#[test]
fn each_command_of_the_menu_opens_its_page_in_a_tab_of_its_own() {
    for (page, command, sheet) in PAGES {
        let mut win = Win::scenario("menu");
        win.press(command);
        assert!(!win.shown("menu-popover"), "{command}");
        assert_eq!(win.tab_count(), 6, "{command}");
        assert_eq!(win.active_tab(), 1, "{command}");
        assert_eq!(win.page(), Page::Own(page), "{command}");
        assert_eq!(win.address().as_deref(), Some(page.address()));
        assert!(win.shown(sheet), "{command}");
        assert_eq!(win.read(|b| b.tabs.active().title.clone()), page.title());
    }
}

#[test]
fn a_page_that_is_open_is_shown_again_instead_of_opened_twice() {
    for (page, command, _) in PAGES {
        let mut win = Win::scenario("browsing");
        win.press("menu");
        win.press(command);
        win.keys(&main_key("1"));
        assert_eq!(win.active_tab(), 0);
        win.press("menu");
        win.press(command);
        assert_eq!(win.tab_count(), 6, "{command}");
        assert_eq!(win.active_tab(), 1, "{command}");
        assert_eq!(win.page(), Page::Own(page));
    }
}

#[test]
fn the_keys_open_the_history_and_the_downloads() {
    let mut win = Win::scenario("browsing");
    win.keys(history_key());
    assert!(win.shown("history-page"));
    win.keys(&main_key("j"));
    assert!(win.shown("downloads-page"));
    assert_eq!(win.tab_count(), 7);
    win.keys(history_key());
    assert_eq!(win.tab_count(), 7);
    assert!(win.shown("history-page"));
}

#[test]
fn show_all_downloads_of_the_popover_opens_the_page_and_closes_the_popover() {
    let mut win = Win::scenario("downloads-popover");
    win.press("downloads-show-all");
    assert!(!win.shown("downloads-popover"));
    assert_eq!(win.page(), Page::Own(OwnPage::Downloads));
    assert!(win.shown("downloads-page"));
}

#[test]
fn a_tab_with_nothing_in_it_becomes_the_page() {
    let mut win = Win::scenario("new-tab");
    assert_eq!(win.tab_count(), 6);
    win.keys(history_key());
    assert_eq!(win.tab_count(), 6);
    assert_eq!(win.page(), Page::Own(OwnPage::History));
}

#[test]
fn the_address_of_a_page_typed_into_the_field_opens_it_at_once() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("l"));
    win.type_text("Anticenter://passwords");
    win.keys("enter");
    assert_eq!(win.page(), Page::Own(OwnPage::Passwords));
    assert_eq!(win.tab_count(), 5, "it replaces the page in this tab");
    assert!(win.shown("passwords-page"));
    win.press("back");
    assert_eq!(win.page(), Page::Loading);
    win.wait(1200);
    assert_eq!(win.page(), Page::Picture("demo/night-sky.png"));
    win.press("forward");
    assert_eq!(win.page(), Page::Own(OwnPage::Passwords));
}

#[test]
fn a_page_of_the_browser_is_not_a_site() {
    let mut win = Win::scenario("history");
    let tab = win.read(|b| b.tabs.active().clone());
    assert_eq!(connection(&tab), ("ring", false));
    assert_eq!(win.read(|b| b.active_host().map(String::from)), None);
    assert!(!win.shown("star"), "no star in the field");
    assert!(!win.shown("blocking"), "no shield in the field");
    win.press("connection");
    assert!(!win.shown("site-info"), "no site info");
}

#[test]
fn a_page_of_the_browser_does_not_enter_the_history_and_does_not_zoom() {
    let mut win = Win::scenario("browsing");
    let before = win.shared(|s| s.history.visits().len());
    win.keys(history_key());
    win.wait(1000);
    assert_eq!(win.shared(|s| s.history.visits().len()), before);
    win.keys(&main_key("="));
    assert_eq!(win.read(|b| b.tabs.active().zoom), 100);
    assert!(!win.shown("zoom-chip"));
}

#[test]
fn a_page_of_the_browser_at_a_loading_site_does_not_wait_for_a_timer() {
    let mut win = Win::scenario("browsing");
    win.open_address("anticenter://downloads");
    assert!(!win.read(|b| b.tabs.active().is_loading()));
    assert!(win.shown("downloads-page"));
}

#[test]
fn every_page_has_its_column_of_at_most_760_centered_and_40_from_the_top() {
    for (_, command, sheet) in PAGES {
        let mut win = Win::scenario("menu");
        win.press(command);
        let column = win.bounds(Box::leak(format!("{sheet}-column").into_boxed_str()));
        let page = win.bounds("sheet");
        assert!(column.size.width <= gpui_kit::px(760.), "{sheet}");
        assert_eq!(column.top(), page.top() + gpui_kit::px(40.), "{sheet}");
        let left = column.left() - page.left();
        let right = page.right() - column.right();
        assert!((left - right).abs() < gpui_kit::px(1.), "{sheet}");
    }
}

#[test]
fn the_scenarios_of_the_pages_open_them() {
    for (name, selector) in [
        ("history", "history-page"),
        ("history-search", "history-page"),
        ("history-nothing-found", "history-nothing-found"),
        ("history-clear", "dialog"),
        ("history-empty", "history-empty"),
        ("downloads", "downloads-page"),
        ("downloads-page-empty", "downloads-page-empty"),
        ("passwords", "passwords-page"),
        ("passwords-shown", "password-text-1"),
        ("passwords-edit", "dialog"),
        ("passwords-delete", "dialog"),
        ("passwords-search", "passkeys-list"),
        ("passwords-empty", "passwords-empty"),
    ] {
        let mut win = Win::shot(name);
        assert!(win.shown(selector), "{name}: {selector}");
    }
}
