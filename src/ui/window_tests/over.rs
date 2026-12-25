//! What hangs under the toolbar: how a popover opens and closes, the site
//! info and the blocking popover.

use super::{Win, main_key};
use crate::launch::Show;
use crate::ui::over::Over;
use crate::ui::relief::EDGE;
use crate::ui::{tab_column, toolbar};

/// Each button of the toolbar or the address field and the popover it opens.
const POPOVERS: [(&str, &str); 5] = [
    ("connection", "site-info"),
    ("blocking", "blocking-popover"),
    ("downloads", "downloads-popover"),
    ("menu", "menu-popover"),
    ("star", "star-editor"),
];

#[test]
fn a_popover_opens_from_its_button_and_a_second_press_closes_it() {
    for (button, popover) in POPOVERS {
        let mut win = Win::scenario("browsing");
        assert!(!win.shown(popover), "{popover}");
        win.press(button);
        assert!(win.shown(popover), "{popover}");
        win.press(button);
        assert!(!win.shown(popover), "{popover} second press");
        win.press(button);
        assert!(win.shown(popover), "{popover} again");
    }
}

#[test]
fn escape_closes_a_popover_and_gives_the_keys_back_to_the_window() {
    for (button, popover) in POPOVERS {
        let mut win = Win::scenario("browsing");
        win.press(button);
        win.keys("escape");
        assert!(!win.shown(popover), "{popover}");
        win.keys(&main_key("t"));
        assert_eq!(win.tab_count(), 6, "{popover}");
    }
}

#[test]
fn a_press_outside_closes_a_popover() {
    for (button, popover) in POPOVERS {
        let mut win = Win::scenario("browsing");
        win.press(button);
        win.press_outside();
        assert!(!win.shown(popover), "{popover}");
        assert_eq!(win.read(|b| b.over), None);
    }
}

#[test]
fn a_change_of_tab_or_page_closes_a_popover() {
    for (button, popover) in POPOVERS {
        let mut win = Win::scenario("browsing");
        win.press(button);
        win.keys("ctrl-tab");
        assert!(!win.shown(popover), "{popover} tab");
        win.keys("ctrl-shift-tab");
        win.press(button);
        win.press("tab-1");
        assert!(!win.shown(popover), "{popover} click on a tab");
        win.press("tab-0");
        win.press(button);
        win.open_address("https://docs.harbor.example/first-ledger");
        assert!(!win.shown(popover), "{popover} page");
    }
}

#[test]
fn only_one_popover_is_open_at_a_time() {
    let mut win = Win::scenario("menu");
    assert_eq!(win.read(|b| b.over), Some(Over::Menu));
    win.press("blocking");
    assert_eq!(win.read(|b| b.over), Some(Over::Blocking));
    assert!(!win.shown("menu-popover"));
    win.press("downloads");
    assert_eq!(win.read(|b| b.over), Some(Over::Downloads));
    win.press("connection");
    assert_eq!(win.read(|b| b.over), Some(Over::SiteInfo));
    assert!(win.shown("site-info") && !win.shown("downloads-popover"));
}

#[test]
fn a_popover_hangs_under_its_button_and_the_site_info_under_the_field() {
    let mut win = Win::scenario("browsing");
    let field = win.bounds("address");
    let top = field.bottom() + gpui_kit::px(6.);
    for (button, popover) in [
        ("blocking", "blocking-popover"),
        ("star", "star-editor"),
        ("downloads", "downloads-popover"),
    ] {
        win.press(button);
        let (under, over) = (win.bounds(button), win.bounds(popover));
        assert_eq!(over.right(), under.right(), "{popover}");
        assert_eq!(over.top(), top, "{popover}");
    }
    win.press("menu");
    let (button, menu) = (win.bounds("menu"), win.bounds("menu-popover"));
    assert_eq!(menu.left(), button.left(), "the menu opens to the right");
    assert_eq!(menu.top(), top);
    win.press("connection");
    let info = win.bounds("site-info");
    assert_eq!(info.left(), field.left());
    assert_eq!(info.size.width, gpui_kit::px(320.));
    assert_eq!(info.top(), top);
}

#[test]
fn the_shield_is_the_last_in_the_address_field_right_after_the_star() {
    let mut win = Win::scenario("browsing");
    let (field, star, shield) = (
        win.bounds("address"),
        win.bounds("star"),
        win.bounds("blocking"),
    );
    assert_eq!(shield.left() - star.right(), gpui_kit::px(2.));
    assert_eq!(field.right() - shield.right(), gpui_kit::px(4.));
    assert_eq!(shield.center().y, field.center().y + EDGE);
    win.press("blocking");
    assert!(win.shown("star"), "the press does not start typing");
    win.press("tab-1");
    let shield = win.bounds("blocking");
    assert_eq!(
        shield.size.width, shield.size.height,
        "round without a count"
    );
}

#[test]
fn the_menu_stays_in_the_top_left_corner_folded_or_not() {
    let mut win = Win::scenario("browsing");
    let menu = win.bounds("menu");
    // Over the discs of the tabs, or after the buttons that macOS draws there.
    let left = win.update(|_, window, _| toolbar::controls_left(window));
    let corner = if cfg!(target_os = "macos") {
        left > tab_column::DISC_LEFT
    } else {
        left == tab_column::DISC_LEFT
    };
    assert!(corner, "the menu starts at {left}");
    assert_eq!(menu.left(), gpui_kit::px(left));
    assert_eq!(menu.center().y, win.bounds("back").center().y);
    win.press("fold-column");
    assert_eq!(win.bounds("menu"), menu, "it stays put");
    assert!(win.bounds("back").left() > menu.right());
    win.press("menu");
    assert!(win.shown("menu-popover"), "it works over the folded column");
}

#[test]
fn the_menu_takes_the_place_of_a_column_that_lies_over_the_page() {
    let mut win = Win::scenario("browsing");
    win.cx
        .simulate_resize(gpui_kit::size(gpui_kit::px(700.), gpui_kit::px(480.)));
    win.settle();
    let menu = win.bounds("menu");
    win.press("fold-column");
    assert!(win.shown("column-over"));
    assert_eq!(win.bounds("menu"), menu);
    win.press("menu");
    assert!(win.shown("menu-popover") && !win.shown("column-over"));
    win.press("menu-settings");
    assert!(!win.shown("menu-popover"));
}

#[test]
fn the_popovers_have_the_widths_of_the_spec() {
    let mut win = Win::scenario("browsing");
    for (button, popover, width) in [
        ("blocking", "blocking-popover", 340.),
        ("downloads", "downloads-popover", 360.),
        ("menu", "menu-popover", 270.),
        ("star", "star-editor", 300.),
    ] {
        win.press(button);
        assert_eq!(
            win.bounds(popover).size.width,
            gpui_kit::px(width),
            "{popover}"
        );
    }
}

#[test]
fn a_new_tab_has_no_lock_to_press_no_star_and_no_shield() {
    let mut win = Win::fresh();
    win.press("connection");
    assert_eq!(win.read(|b| b.over), None);
    assert!(!win.shown("star") && !win.shown("blocking"));
    win.keys(&main_key("d"));
    assert_eq!(win.read(|b| b.over), None);
}

#[test]
fn the_row_of_blocked_requests_in_the_site_info_leads_to_the_blocking_popover() {
    let mut win = Win::scenario("site-info");
    win.press("site-info-blocked");
    assert_eq!(win.read(|b| b.over), Some(Over::Blocking));
    assert!(win.shown("blocking-popover"));
}

#[test]
fn clearing_the_site_data_says_what_was_cleared_once() {
    let mut win = Win::scenario("site-info");
    assert!(win.shown("site-clear"));
    win.press("site-clear");
    assert!(!win.shown("site-clear"));
    assert!(win.shown("site-cleared"));
    assert_eq!(
        win.read(|b| b.cleared.clone()).as_deref(),
        Some("Cleared 3 cookies and 412 KB of data")
    );
    win.press("connection");
    win.press("connection");
    assert!(
        win.shown("site-clear"),
        "a new opening has the button again"
    );
}

#[test]
fn a_site_that_stored_nothing_has_nothing_to_clear() {
    let mut win = Win::scenario("site-info");
    win.press("tab-3");
    win.press("connection");
    win.press("site-clear");
    assert_eq!(
        win.read(|b| b.cleared.clone()).as_deref(),
        Some("This site has stored nothing")
    );
}

#[test]
fn the_count_stands_next_to_the_shield_and_is_missing_at_zero() {
    let mut win = Win::scenario("browsing");
    assert!(win.shown("blocking-count"));
    win.press("tab-1");
    assert!(!win.shown("blocking-count"));
    win.press("tab-4");
    assert!(win.shown("blocking-count"));
    let (shield, count) = (win.bounds("blocking"), win.bounds("blocking-count"));
    assert!(count.left() > shield.left() && count.right() <= shield.right());
}

#[test]
fn a_site_never_reached_has_nothing_blocked_whatever_its_last_visit_left() {
    let mut win = Win::scenario("offline");
    assert!(win.shared(|s| s.blocking.total("weather.example")) > 0);
    assert!(
        win.shown("blocking"),
        "the site is in the field, so is its switch"
    );
    assert!(!win.shown("blocking-count"));
    win.press("blocking");
    assert!(win.shown("blocking-popover"));
    assert!(!win.shown("blocking-domains"));
}

#[test]
fn the_switch_turns_blocking_off_for_the_site_and_loads_the_page_again() {
    let mut win = Win::scenario("blocking");
    assert_eq!(win.shared(|s| s.blocking.total("night-sky.example")), 14);
    assert!(win.shown("blocking-domains"));
    win.press("blocking-switch");
    assert!(win.shared(|s| s.blocking.is_off("night-sky.example")));
    assert!(win.read(|b| b.tabs.active().is_loading()));
    assert!(!win.shown("blocking-count"));
    assert!(win.shown("blocking-popover"), "the popover stays");
    assert!(!win.shown("blocking-domains"));
    win.wait(1200);
    assert!(!win.read(|b| b.tabs.active().is_loading()));
    win.press("blocking-switch");
    assert!(!win.shared(|s| s.blocking.is_off("night-sky.example")));
    assert!(win.shown("blocking-count"));
    assert!(win.shown("blocking-domains"));
}

#[test]
fn the_list_of_domains_is_at_most_220_high_and_scrolls() {
    let mut win = Win::scenario("browsing");
    win.press("tab-4");
    win.press("blocking");
    let list = win.bounds("blocking-domains");
    assert_eq!(list.size.height, gpui_kit::px(220.));
    let mut win = Win::scenario("blocking");
    assert!(win.bounds("blocking-domains").size.height < gpui_kit::px(220.));
}

#[test]
fn the_blocking_popover_of_a_page_with_nothing_blocked_has_no_lists() {
    let mut win = Win::scenario("blocking-none");
    assert!(win.shown("blocking-switch"));
    assert!(!win.shown("blocking-domains"));
}

#[test]
fn a_scenario_can_open_every_popover_on_start() {
    let mut win = Win::scenario("browsing");
    win.update(|b, window, cx| b.begin(Some(Show::Menu), window, cx));
    assert_eq!(win.read(|b| b.over), Some(Over::Menu));
}

#[test]
fn every_scenario_of_stage_two_opens_what_it_is_named_for() {
    let named = [
        ("site-info", "site-info"),
        ("site-info-unsafe", "site-info"),
        ("blocking", "blocking-popover"),
        ("blocking-off", "blocking-popover"),
        ("blocking-none", "blocking-popover"),
        ("downloads-popover", "downloads-popover"),
        ("downloads-empty", "downloads-empty"),
        ("menu", "menu-popover"),
        ("star", "star-editor"),
        ("find", "find-bar"),
        ("find-none", "find-bar"),
        ("zoom", "zoom-chip"),
    ];
    for (name, shown) in named {
        let mut win = Win::shot(name);
        assert!(win.shown(shown), "{name}");
        assert!(win.shared(|s| s.frozen), "{name} is frozen for its picture");
    }
    let known: Vec<_> = crate::scenario::names().collect();
    for (name, _) in named {
        assert!(known.contains(&name), "{name}");
    }
}

#[test]
fn the_scenarios_show_the_states_their_names_promise() {
    let win = Win::shot("blocking-off");
    assert!(win.shared(|s| s.blocking.is_off("night-sky.example")));
    let win = Win::shot("blocking-none");
    let host = win.read(|b| b.active_host().unwrap_or("").to_string());
    assert_eq!(win.shared(|s| s.blocking.total(&host)), 0);
    let win = Win::shot("site-info-unsafe");
    assert_eq!(
        win.page(),
        crate::model::page::Page::Trouble(crate::model::page::Trouble::NotEncrypted)
    );
    let win = Win::shot("downloads-empty");
    assert!(win.shared(|s| s.downloads.list().is_empty()));
    let win = Win::shot("find-none");
    assert_eq!(
        win.read(|b| b.find.as_ref().map(|f| f.label())),
        Some("No matches".to_string())
    );
    let win = Win::shot("find");
    assert_eq!(
        win.read(|b| b.find.as_ref().map(|f| f.label())),
        Some("1 of 3".to_string())
    );
    let win = Win::shot("zoom");
    assert_eq!(win.read(|b| b.tabs.active().zoom), 125);
    let win = Win::shot("star");
    assert!(win.read(|b| b.star.fresh));
}
