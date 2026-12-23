//! Light from above (passport, "Light and relief"): icons with no state are
//! cut into what they stand on, and what is live or alarming stays flat.

use super::Win;
use crate::ui::relief::EDGE;

/// The lip of a carved icon lies one edge under its glyph, as wide and as high.
fn carved(win: &mut Win, name: &'static str, lip: &'static str) {
    let glyph = win.bounds(name);
    let lip = win.bounds(lip);
    assert_eq!(lip.origin.x, glyph.origin.x, "{name}");
    assert_eq!(lip.origin.y, glyph.origin.y + EDGE, "{name}");
    assert_eq!(lip.size, glyph.size, "{name}");
}

#[test]
fn the_icons_of_the_toolbar_and_the_column_are_cut_in() {
    let mut win = Win::scenario("browsing");
    carved(&mut win, "glyph-back", "lip-back");
    carved(&mut win, "glyph-forward", "lip-forward");
    carved(&mut win, "glyph-reload", "lip-reload");
    carved(&mut win, "glyph-download", "lip-download");
    carved(&mut win, "glyph-recent", "lip-recent");
    carved(&mut win, "glyph-menu", "lip-menu");
    carved(&mut win, "glyph-plus", "lip-plus");
    carved(&mut win, "glyph-lock", "lip-lock");
    carved(&mut win, "glyph-shield", "lip-shield");
    carved(&mut win, "glyph-panel", "lip-panel");
}

#[test]
fn a_dimmed_button_is_still_cut_in() {
    // The first tab of the demo has nowhere to go forward.
    let mut win = Win::scenario("browsing");
    assert!(!win.read(|b| b.tabs.active().can_go_forward()));
    carved(&mut win, "glyph-forward", "lip-forward");
}

#[test]
fn what_is_live_gives_light_and_stays_flat() {
    // The loading ring of a tab and the stop button while it loads.
    let mut win = Win::scenario("loading");
    assert!(!win.shown("lip-ring-arc"));
    assert!(!win.shown("lip-ring"));
    carved(&mut win, "glyph-stop", "lip-stop");
}

#[test]
fn an_alarm_stays_flat() {
    // The warning in the field of a page that is not encrypted.
    let mut win = Win::scenario("not-encrypted");
    assert!(!win.shown("lip-warning"));
    assert!(!win.shown("lip-lock"));
}
