//! Back, forward, loading and stopping.

use super::Win;
use crate::model::page::{Page, Trouble};

const NIGHT_SKY: &str = "https://night-sky.example/anticenter";
const HARBOR: &str = "https://docs.harbor.example/first-ledger";

#[test]
fn back_and_forward_are_dimmed_when_there_is_nowhere_to_go() {
    let mut win = Win::scenario("browsing");
    win.press("back");
    win.press("forward");
    assert_eq!(win.address().as_deref(), Some(NIGHT_SKY));
    assert_eq!(win.page(), Page::Picture("demo/night-sky.png"));
}

#[test]
fn back_and_forward_walk_the_pages_of_the_tab() {
    let mut win = Win::scenario("browsing");
    win.open_address(HARBOR);
    win.wait(1200);
    win.press("back");
    assert_eq!(win.address().as_deref(), Some(NIGHT_SKY));
    assert_eq!(win.page(), Page::Loading);
    win.wait(1200);
    assert_eq!(win.page(), Page::Picture("demo/night-sky.png"));
    win.press("forward");
    win.wait(1200);
    assert_eq!(win.address().as_deref(), Some(HARBOR));
    assert_eq!(win.page(), Page::Picture("demo/harbor-docs.png"));
}

#[test]
fn a_page_arrives_after_the_clock_moves() {
    let mut win = Win::scenario("browsing");
    win.open_address(HARBOR);
    assert_eq!(win.page(), Page::Loading);
    assert!(win.shown("tab-ring-0"));
    assert!(win.shown("stop"));
    assert!(!win.shown("reload"));
    assert!(!win.shown("picture"));
    win.wait(1199);
    assert_eq!(win.page(), Page::Loading);
    win.wait(1);
    assert_eq!(win.page(), Page::Picture("demo/harbor-docs.png"));
    assert!(win.shown("picture"));
    assert!(win.shown("reload"));
    assert!(!win.shown("tab-ring-0"));
}

#[test]
fn a_loaded_page_names_its_tab_and_goes_to_the_top_of_the_history() {
    let mut win = Win::scenario("browsing");
    win.open_address(HARBOR);
    win.wait(1200);
    let title = win.read(|b| b.tabs.active().title.clone());
    let newest = win.shared(|s| s.history.visits()[0].entry.address.clone());
    assert_eq!(title, "Your first ledger - Harbor docs");
    assert_eq!(newest, HARBOR);
    win.open_address("https://unknown.example/page");
    win.wait(1200);
    assert_eq!(
        win.read(|b| b.tabs.active().title.clone()),
        "unknown.example"
    );
    assert_eq!(win.shared(|s| s.history.visits().len()), 42);
}

#[test]
fn an_unknown_address_ends_in_a_sheet_that_says_it_has_no_picture() {
    let mut win = Win::scenario("browsing");
    win.open_address("https://unknown.example/page");
    win.wait(1200);
    assert_eq!(win.page(), Page::NoPicture);
    assert!(!win.shown("picture"));
}

#[test]
fn stop_ends_the_loading_and_shows_the_page() {
    let mut win = Win::scenario("browsing");
    win.open_address(HARBOR);
    win.press("stop");
    assert_eq!(win.page(), Page::Picture("demo/harbor-docs.png"));
    // The timer of the stopped load must not fire a second time.
    win.wait(1200);
    assert_eq!(win.page(), Page::Picture("demo/harbor-docs.png"));
}

#[test]
fn reload_loads_the_page_again() {
    let mut win = Win::scenario("browsing");
    win.press("reload");
    assert_eq!(win.page(), Page::Loading);
    win.wait(1200);
    assert_eq!(win.page(), Page::Picture("demo/night-sky.png"));
}

#[test]
fn a_new_tab_has_nothing_to_reload() {
    let mut win = Win::scenario("new-tab");
    win.press("reload");
    assert_eq!(win.page(), Page::NewTab);
}

#[test]
fn a_page_that_never_arrives_stays_empty_until_stopped() {
    let mut win = Win::scenario("loading");
    win.wait(5000);
    assert_eq!(win.page(), Page::Loading);
    assert!(win.shown("stop"));
    win.press("stop");
    assert_eq!(win.page(), Page::NoPicture);
}

#[test]
fn closing_a_loading_tab_drops_its_timer() {
    let mut win = Win::scenario("browsing");
    win.open_address(HARBOR);
    win.press("close-tab-0");
    win.wait(1200);
    assert_eq!(win.tab_count(), 4);
    assert_eq!(win.read(|b| b.loads.len()), 0);
}

#[test]
fn the_buttons_of_trouble_try_again_go_back_and_open_anyway() {
    let mut win = Win::scenario("not-found");
    assert_eq!(win.page(), Page::Trouble(Trouble::NotFound));
    win.press("trouble-try-again");
    assert_eq!(win.page(), Page::Loading);
    win.wait(1200);
    assert_eq!(win.page(), Page::Trouble(Trouble::NotFound));
    assert!(!win.shown("trouble-go-back"));

    let mut win = Win::scenario("certificate");
    win.press("trouble-open-anyway");
    assert_eq!(win.page(), Page::NoPicture);
    assert!(!win.shown("trouble"));
}

#[test]
fn go_back_returns_to_the_page_before_or_opens_a_new_tab() {
    let mut win = Win::scenario("browsing");
    win.open_address("http://old-forum.example/swap");
    win.wait(1200);
    assert_eq!(win.page(), Page::Trouble(Trouble::NotEncrypted));
    win.press("trouble-go-back");
    assert_eq!(win.address().as_deref(), Some(NIGHT_SKY));

    let mut win = Win::scenario("not-encrypted");
    win.press("trouble-go-back");
    assert_eq!(win.page(), Page::NewTab);
    assert_eq!(win.address(), None);
    assert!(win.shown("new-tab-search"));
}
