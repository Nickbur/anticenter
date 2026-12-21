//! "Clear browsing data" of the privacy section.

use super::Win;

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn night_sky_data(win: &mut Win) -> bool {
    win.change(|store| store.sites.clear("night-sky.example").is_some())
}

#[test]
fn the_dialog_lists_what_it_clears_and_how_far_back() {
    let mut win = Win::scenario("settings");
    win.press("settings-section-privacy");
    win.press("clear-data");
    assert!(win.shown("dialog"));
    for id in ["clear-history", "clear-cookies", "clear-cache"] {
        assert!(win.shown(id), "{id}");
    }
    for span in ["last-hour", "today", "last-week", "everything"] {
        assert!(win.shown(named(format!("clear-span-{span}"))), "{span}");
    }
    win.press("dialog-cancel");
    assert!(!win.shown("dialog"));
}

#[test]
fn clearing_everything_empties_the_history_and_the_data_of_sites() {
    let mut win = Win::shot("settings-privacy-dialog");
    win.press("clear-span-everything");
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert!(win.shared(|s| s.history.is_empty()));
    assert!(!night_sky_data(&mut win));
}

#[test]
fn what_is_not_ticked_stays() {
    let mut win = Win::shot("settings-privacy-dialog");
    let before = win.shared(|s| s.history.visits().len());
    win.press("clear-span-everything");
    win.press("clear-history");
    win.press("dialog-accept");
    assert_eq!(win.shared(|s| s.history.visits().len()), before);
    assert!(!night_sky_data(&mut win), "the cookies were ticked");
    let mut win = Win::shot("settings-privacy-dialog");
    win.press("clear-span-everything");
    win.press("clear-cookies");
    win.press("dialog-accept");
    assert!(win.shared(|s| s.history.is_empty()));
    assert!(night_sky_data(&mut win), "the data of sites stayed");
}

#[test]
fn the_span_reaches_the_history() {
    let mut win = Win::shot("settings-privacy-dialog");
    let before = win.shared(|s| s.history.visits().len());
    win.press("dialog-accept");
    let after = win.shared(|s| s.history.visits().len());
    assert!(after < before && after > 0, "only the last hour went");
}

#[test]
fn with_nothing_ticked_the_button_does_nothing() {
    let mut win = Win::shot("settings-privacy-dialog");
    for id in ["clear-history", "clear-cookies", "clear-cache"] {
        win.press(id);
    }
    let before = win.shared(|s| s.history.visits().len());
    win.press("dialog-accept");
    assert!(win.shown("dialog"));
    assert_eq!(win.shared(|s| s.history.visits().len()), before);
    win.press("clear-cache");
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
}

#[test]
fn the_private_window_line_says_what_it_keeps() {
    let mut win = Win::shot("settings");
    win.press("settings-section-privacy");
    assert!(win.shown("caption-private-window"));
}
