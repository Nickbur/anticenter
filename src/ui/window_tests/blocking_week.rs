//! The count of the week (AC46): what the blocker stopped in the last 7 days,
//! shown under the shield and in the settings, counted from the pages that
//! arrive and never from a private window.

use super::Win;
use crate::ui::navigation::LOAD_TIME;

/// What the blocker stops on the page of the night sky.
const NIGHT_SKY: u32 = 14;

fn week(win: &Win) -> u32 {
    win.shared(|store| store.blocking.week(store.clock.today()))
}

fn load_time() -> u64 {
    u64::try_from(LOAD_TIME.as_millis()).expect("a short load")
}

#[test]
fn the_shield_shows_the_week_and_a_page_that_arrives_adds_to_it() {
    let mut win = Win::scenario("browsing");
    let before = week(&win);
    win.open_address("https://night-sky.example/anticenter");
    win.wait(load_time());
    assert_eq!(week(&win), before + NIGHT_SKY);
    win.press("blocking");
    assert!(win.shown("blocking-week"));
}

#[test]
fn a_private_window_adds_nothing() {
    let mut win = Win::scenario("browsing");
    let before = week(&win);
    let mut private = win.other(true);
    private.update(|browser, window, cx| {
        browser.open_address("https://night-sky.example/anticenter", window, cx);
    });
    win.wait(load_time());
    private.settle();
    assert!(private.read(|browser| !browser.tabs.active().is_loading()));
    assert_eq!(week(&win), before);
}

#[test]
fn the_settings_of_blocking_begin_with_the_week() {
    let mut win = Win::shot("settings-blocking");
    assert!(win.shown("blocked-week-count"));
    let week_row = win.bounds("blocked-week-count");
    assert!(week_row.top() < win.bounds("switch-ads").top());
}
