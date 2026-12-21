//! The button of the recently closed tabs and its list (AC36).

use super::{Win, main_key};
use crate::model::page::Page;

/// The titles of the list, from the top.
fn listed(win: &Win) -> Vec<String> {
    win.browser.read_with(&win.cx, |b, cx| {
        let now = b.data(cx).clock.now();
        let tabs = b.closed(cx).recent(now).into_iter();
        tabs.map(|tab| tab.closing.tab.title.clone()).collect()
    })
}

#[test]
fn the_button_stands_after_the_downloads_and_lists_the_last_closed_first() {
    let mut win = Win::scenario("browsing");
    let (downloads, button) = (win.bounds("downloads"), win.bounds("closed-tabs"));
    assert!(button.left() > downloads.right());
    assert!(button.right() < win.bounds("drag-toolbar").right());
    win.press("closed-tabs");
    assert!(win.shown("closed-tabs-popover"));
    assert!(win.shown("closed-tab-5") && !win.shown("closed-tab-6"));
    win.press("closed-tabs");
    win.press("tab-1");
    win.keys(&main_key("w"));
    assert_eq!(listed(&win)[0], "Your first ledger - Harbor docs");
    assert_eq!(listed(&win).len(), 7);
}

#[test]
fn a_press_opens_the_page_again_in_a_tab_and_takes_it_off_the_list() {
    let mut win = Win::scenario("closed-tabs");
    assert_eq!(listed(&win)[1], "Elnath - Wikipedia");
    win.press("closed-tab-1");
    assert!(!win.shown("closed-tabs-popover"));
    assert_eq!(win.tab_count(), 6);
    assert_eq!(win.active_tab(), 1, "next to the tab that was in front");
    assert_eq!(
        win.address().as_deref(),
        Some("https://en.wikipedia.org/wiki/Elnath")
    );
    assert_eq!(win.page(), Page::Loading);
    win.wait(1200);
    assert_eq!(win.page(), Page::NoPicture);
    assert_eq!(listed(&win).len(), 5);
    assert!(!listed(&win).contains(&"Elnath - Wikipedia".to_string()));
}

#[test]
fn without_closed_tabs_the_list_says_so_and_the_key_does_nothing() {
    let mut win = Win::scenario("closed-tabs-empty");
    assert!(win.shown("closed-tabs-empty") && !win.shown("closed-tab-0"));
    win.keys("escape");
    win.keys(&main_key("shift-t"));
    assert_eq!(win.tab_count(), 5);
}

#[test]
fn the_pointer_over_a_row_shows_its_address() {
    let mut win = Win::scenario("closed-tabs");
    win.hover("closed-tab-0");
    let link = win.read(|b| b.link.clone());
    assert_eq!(
        link.as_deref(),
        Some("https://kitchen-notes.example/borscht-smoked-pears")
    );
    assert!(win.shown("link-target"));
}

#[test]
fn windows_share_the_list_and_a_private_one_keeps_its_own() {
    let mut win = Win::scenario("browsing");
    let mut other = win.other(false);
    other.update(|b, window, cx| b.open_address("https://one.example/", window, cx));
    other.update(|b, window, cx| b.close_active_tab(window, cx));
    assert_eq!(listed(&win)[0], "one.example");
    let before = listed(&win);
    let mut private = win.other(true);
    private.update(|b, window, cx| b.open_address("https://secret.example/", window, cx));
    private.update(|b, window, cx| b.close_active_tab(window, cx));
    let own = private.update(|b, _, cx| b.closed(cx).recent(b.data(cx).clock.now()).len());
    assert_eq!(own, 1, "not those of the other windows");
    assert_eq!(listed(&win), before, "it leaves no trace");
    private.update(|b, window, cx| b.reopen_tab(None, window, cx));
    let address = private.update(|b, _, _| b.tabs.active().address.clone());
    assert_eq!(address.as_deref(), Some("https://secret.example/"));
}

#[test]
fn clearing_the_history_clears_the_list() {
    let mut win = Win::scenario("browsing");
    win.change(|store| {
        let now = store.clock.now();
        store.forget_visits(crate::model::history::Span::Today, now);
    });
    assert_eq!(listed(&win).len(), 3, "those of yesterday stay");
}

#[test]
fn a_closed_window_leaves_its_tabs_in_the_list_and_a_private_one_nothing() {
    let mut win = Win::scenario("closed-tabs-empty");
    for (private, left) in [(false, 1), (true, 1)] {
        let mut other = win.other(private);
        other.update(|b, window, cx| b.open_address("https://one.example/", window, cx));
        other.update(|_, window, _| window.remove_window());
        drop(other);
        win.settle();
        assert_eq!(listed(&win).len(), left, "private: {private}");
    }
    win.press("closed-tabs");
    win.press("closed-tabs");
    win.press("closed-tab-0");
    assert_eq!(win.address().as_deref(), Some("https://one.example/"));
}
