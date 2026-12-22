//! Panels come in (passport "Motion"): over a short time, from a few pixels
//! nearer what opened them; under reduced motion they stand in place at once.

use super::Win;
use crate::ui::motion::APPEAR;
use gpui_kit::px;

/// Opens what `button` opens with motion on, and gives where `panel` stands
/// first and where it stands in the end, as reduced motion shows it at once.
fn coming_and_placed(win: &mut Win, button: &'static str, panel: &'static str) -> [f32; 4] {
    win.press(button);
    let placed = win.bounds(panel);
    win.press(button);
    assert!(!win.shown(panel));
    win.update(|_, _, cx| cx.set_reduce_motion(false));
    win.press(button);
    let coming = win.bounds(panel);
    win.wait(APPEAR.as_millis() as u64);
    let landed = win.bounds(panel);
    assert_eq!(landed, placed, "it ends where reduced motion puts it");
    [
        f32::from(coming.top() - placed.top()),
        f32::from(coming.left() - placed.left()),
        f32::from(landed.top() - placed.top()),
        f32::from(coming.size.height - placed.size.height),
    ]
}

#[test]
fn a_popover_comes_down_from_its_button() {
    let mut win = Win::scenario("browsing");
    let [down, aside, _, size] = coming_and_placed(&mut win, "menu", "menu-popover");
    assert!(down < 0., "it starts above its place: {down}");
    assert_eq!((aside, size), (0., 0.));
}

#[test]
fn a_popover_of_the_status_bar_comes_up_to_its_place() {
    let mut win = Win::scenario("browsing");
    let [up, _, _, _] = coming_and_placed(&mut win, "page-size", "page-size-popover");
    assert!(up > 0., "it starts below its place: {up}");
}

#[test]
fn under_reduced_motion_a_panel_is_in_place_at_once() {
    let mut win = Win::scenario("browsing");
    win.press("menu");
    let first = win.bounds("menu-popover");
    win.wait(APPEAR.as_millis() as u64);
    assert_eq!(win.bounds("menu-popover"), first);
    assert!(first.top() > px(0.));
}
