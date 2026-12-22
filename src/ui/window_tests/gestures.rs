//! Mouse gestures (AC43): the right button held over the page draws, the
//! label names the action, and letting go does it.

use super::Win;
use crate::ui::navigation::LOAD_TIME;
use gpui_kit::{Modifiers, MouseButton, Pixels, Point, point, px};

/// A drawing from the middle of the page, through the moves given in pixels.
/// The button stays held.
fn draw(win: &mut Win, moves: &[(f32, f32)]) -> Point<Pixels> {
    let start = win.bounds("sheet").center();
    win.cx
        .simulate_mouse_down(start, MouseButton::Right, Modifiers::none());
    moves.iter().fold(start, |at, &by| draw_more(win, at, by))
}

/// Goes on with a drawing whose button is still held, 10 px a move, as a
/// mouse sends them.
fn draw_more(win: &mut Win, mut at: Point<Pixels>, (across, down): (f32, f32)) -> Point<Pixels> {
    let steps = (across.abs().max(down.abs()) / 10.).ceil();
    let step = point(px(across / steps), px(down / steps));
    for _ in 0..steps as u32 {
        at += step;
        win.cx
            .simulate_mouse_move(at, MouseButton::Right, Modifiers::none());
    }
    win.settle();
    at
}

fn let_go(win: &mut Win, at: Point<Pixels>) {
    win.cx
        .simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    win.settle();
}

fn gesture(win: &mut Win, moves: &[(f32, f32)]) {
    let at = draw(win, moves);
    let_go(win, at);
}

fn tab_count(win: &Win) -> usize {
    win.read(|b| b.tabs.list().len())
}

fn address(win: &Win) -> Option<String> {
    win.read(|b| b.tabs.active().address.clone())
}

fn wait_for_the_page(win: &mut Win) {
    win.wait(u64::try_from(LOAD_TIME.as_millis()).expect("a short load"));
}

#[test]
fn left_goes_back_and_right_goes_forward() {
    let mut win = Win::scenario("browsing");
    let first = address(&win);
    win.open_address("https://night-sky.example/anticenter");
    wait_for_the_page(&mut win);
    gesture(&mut win, &[(-120., 0.)]);
    assert_eq!(address(&win), first);
    wait_for_the_page(&mut win);
    gesture(&mut win, &[(120., 0.)]);
    assert_eq!(
        address(&win).as_deref(),
        Some("https://night-sky.example/anticenter")
    );
}

#[test]
fn down_opens_a_tab_and_down_then_right_closes_the_tab_in_front() {
    let mut win = Win::scenario("browsing");
    let tabs = tab_count(&win);
    gesture(&mut win, &[(0., 120.)]);
    assert_eq!(tab_count(&win), tabs + 1);
    assert_eq!(address(&win), None, "the new tab page is in front");
    gesture(&mut win, &[(0., 100.), (100., 0.)]);
    assert_eq!(tab_count(&win), tabs);
}

#[test]
fn up_then_down_reloads_the_page() {
    let mut win = Win::scenario("browsing");
    assert!(!win.read(|b| b.tabs.active().is_loading()));
    gesture(&mut win, &[(0., -100.), (0., 100.)]);
    assert!(win.read(|b| b.tabs.active().is_loading()));
}

#[test]
fn the_line_and_its_label_show_while_the_button_is_held() {
    let mut win = Win::scenario("browsing");
    let at = draw(&mut win, &[(0., 15.)]);
    assert!(!win.shown("gesture-trail"), "15 px is a trembling hand");
    let at = draw_more(&mut win, at, (0., 100.));
    assert!(win.shown("gesture-trail"));
    assert!(win.shown("gesture-label"));
    let_go(&mut win, at);
    assert!(!win.shown("gesture-trail"));
}

#[test]
fn a_drawing_with_no_meaning_shows_a_line_but_no_label_and_does_nothing() {
    let mut win = Win::scenario("browsing");
    let (tabs, page) = (tab_count(&win), address(&win));
    let at = draw(&mut win, &[(0., -100.)]);
    assert!(win.shown("gesture-trail"));
    assert!(!win.shown("gesture-label"));
    let_go(&mut win, at);
    assert_eq!((tab_count(&win), address(&win)), (tabs, page));
}

#[test]
fn a_plain_right_press_is_no_gesture() {
    let mut win = Win::scenario("browsing");
    let (tabs, page) = (tab_count(&win), address(&win));
    let at = draw(&mut win, &[(6., 4.)]);
    let_go(&mut win, at);
    assert_eq!((tab_count(&win), address(&win)), (tabs, page));
    assert!(!win.read(|b| b.tabs.active().is_loading()));
}

#[test]
fn a_button_let_go_outside_the_window_loses_the_drawing() {
    let mut win = Win::scenario("browsing");
    let tabs = tab_count(&win);
    let at = draw(&mut win, &[(0., 120.)]);
    // The next move comes with no button held: it was let go elsewhere.
    win.cx.simulate_mouse_move(at, None, Modifiers::none());
    win.settle();
    assert!(!win.shown("gesture-trail"));
    let_go(&mut win, at);
    assert_eq!(tab_count(&win), tabs);
}

#[test]
fn with_the_switch_off_the_right_button_draws_nothing() {
    let mut win = Win::shot("settings");
    assert!(win.shared(|store| store.settings.gestures));
    win.press("switch-gestures");
    assert!(!win.shared(|store| store.settings.gestures));
    let tabs = tab_count(&win);
    let at = draw(&mut win, &[(0., 120.)]);
    assert!(!win.shown("gesture-trail"));
    let_go(&mut win, at);
    assert_eq!(tab_count(&win), tabs);
}

#[test]
fn the_picture_of_a_gesture_shows_the_line_and_names_the_action() {
    let mut win = Win::scenario("gesture");
    assert!(win.shown("gesture-trail"));
    assert!(win.shown("gesture-label"));
    let label = win.bounds("gesture-label");
    assert!(win.bounds("sheet").contains(&label.origin));
}
