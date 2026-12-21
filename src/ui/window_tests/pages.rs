//! What the sheet shows for each page, and the scenarios that open them.

use super::Win;
use crate::model::page::Page;
use crate::scenario;
use gpui_kit::px;

#[test]
fn a_picture_is_as_wide_as_the_sheet() {
    let mut win = Win::scenario("browsing");
    let sheet = win.bounds("sheet");
    let image = win.bounds("picture-image");
    assert_eq!(image.size.width, sheet.size.width);
    // The test platform has no asset source, so the picture itself stays
    // unloaded here; its height follows its aspect ratio in the real window.
    assert!(win.shown("picture"));
}

#[test]
fn the_sheet_of_a_page_without_a_picture_says_so() {
    let mut win = Win::scenario("no-picture");
    assert_eq!(win.page(), Page::NoPicture);
    assert!(!win.shown("picture"));
    assert!(!win.shown("trouble"));
}

#[test]
fn a_page_of_trouble_is_a_column_of_at_most_520() {
    for (name, buttons) in [
        ("not-found", ["trouble-try-again"].as_slice()),
        ("offline", &["trouble-try-again"]),
        ("not-encrypted", &["trouble-go-back", "trouble-open-anyway"]),
        ("certificate", &["trouble-go-back", "trouble-open-anyway"]),
    ] {
        let mut win = Win::scenario(name);
        let column = win.bounds("trouble");
        assert!(column.size.width <= px(520.), "{name}");
        for button in buttons {
            let bounds = win.bounds(button);
            assert_eq!(bounds.size.height, px(34.), "{name} {button}");
        }
    }
}

#[test]
fn every_scenario_opens_with_the_page_it_is_named_for() {
    for name in scenario::names() {
        let mut win = Win::scenario(name);
        // The first launch has a sheet of its own and no page.
        if name.starts_with("first-launch") {
            assert!(win.shown("first-launch"), "{name}");
            continue;
        }
        assert!(win.shown("sheet"), "{name}");
        let expected = match name {
            "new-tab" | "fresh" => "new-tab-search",
            "typing" => "suggestions",
            "loading" => "stop",
            "not-found" | "offline" | "not-encrypted" | "certificate" => "trouble",
            "browsing" => "picture",
            _ => "sheet",
        };
        assert!(win.shown(expected), "{name}: {expected}");
    }
}

#[test]
fn a_dark_and_a_light_window_both_open() {
    for theme in ["dark", "light"] {
        let args = ["--scenario", "browsing", "--theme", theme].map(String::from);
        let mut win = Win::open(scenario::from_args(args).unwrap());
        assert!(win.shown("picture"), "{theme}");
    }
}

#[test]
fn the_round_corners_of_the_page_do_not_reach_the_buttons_of_the_window() {
    let mut win = Win::scenario("browsing");
    let sheet = win.bounds("sheet");
    assert_eq!(win.bounds("sheet-corners"), sheet);
    if !cfg!(target_os = "macos") {
        assert!(win.bounds("window-close").bottom() <= sheet.top());
    }
}
