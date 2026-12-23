//! The fields of text cut into the surface: their line stands where the eye
//! finds the middle of the cut, one edge under the middle of the box, on a
//! screen of one pixel to a point as on one of two.

use super::{Win, main_key};
use crate::ui::Browser;
use crate::ui::relief::EDGE;
use gpui_kit::component::input::InputState;
use gpui_kit::{Bounds, Entity, Pixels};

const SCALES: [f32; 2] = [1., 2.];

fn at_scale(scenario: &str, scale: f32) -> Win {
    let mut win = Win::scenario(scenario);
    win.cx.simulate_scale_factor_change(scale);
    win.settle();
    win
}

/// The line of an input as it was drawn last.
fn line(win: &Win, input: fn(&Browser) -> &Entity<InputState>) -> Bounds<Pixels> {
    win.browser.read_with(&win.cx, |b, cx| {
        input(b).read(cx).text_bounds().expect("the field is drawn")
    })
}

fn assert_on_the_middle(field: Bounds<Pixels>, part: Bounds<Pixels>, at: &str) {
    assert_eq!(part.center().y, field.center().y + EDGE, "{at}");
}

#[test]
fn the_line_of_a_text_field_stands_one_edge_under_its_middle() {
    for scale in SCALES {
        let mut win = at_scale("browsing", scale);
        win.keys(&main_key("f"));
        let field = win.bounds("find-field");
        let found = line(&win, |b| &b.find_input);
        assert_on_the_middle(field, found, &format!("find at {scale}x"));
    }
}

#[test]
fn the_line_and_the_magnifier_of_a_search_field_stand_one_edge_under_its_middle() {
    for scale in SCALES {
        let mut win = at_scale("history", scale);
        let field = win.bounds("history-search");
        let at = format!("history at {scale}x");
        assert_on_the_middle(field, line(&win, |b| &b.own.history_search), &at);
        assert_on_the_middle(field, win.bounds("glyph-search"), &at);
    }
}

#[test]
fn the_search_of_a_new_tab_stands_one_edge_under_its_middle() {
    for scale in SCALES {
        let mut win = at_scale("new-tab", scale);
        let field = win.bounds("new-tab-search");
        let found = line(&win, |b| &b.new_tab_search);
        assert_on_the_middle(field, found, &format!("new tab at {scale}x"));
    }
}
