//! The bar under the page: links, the load, the weight and the zoom (AC37).

use super::{HEIGHT, Win, main_key};
use crate::model::page::Page;
use crate::ui::over::Over;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, point, px};

fn zoom(win: &Win) -> u16 {
    win.read(|b| b.tabs.active().zoom)
}

#[test]
fn the_bar_stands_under_the_page_with_the_size_before_the_zoom() {
    let mut win = Win::scenario("browsing");
    let (bar, sheet) = (win.bounds("status-bar"), win.bounds("sheet"));
    assert_eq!((bar.top(), bar.bottom()), (sheet.bottom(), px(HEIGHT)));
    assert_eq!(bar.left(), sheet.left());
    let (size, slider) = (win.bounds("page-size"), win.bounds("zoom-slider"));
    assert!(size.right() < slider.left());
    assert!(slider.right() < win.bounds("zoom-percent").left());
    assert!(win.bounds("zoom-percent").right() <= sheet.right());
}

#[test]
fn the_pointer_over_a_link_shows_where_it_leads() {
    let mut win = Win::scenario("browsing");
    assert!(!win.shown("link-target"));
    win.hover("link-1");
    let link = win.read(|b| b.link.clone());
    assert_eq!(link.as_deref(), Some("https://night-sky.example/december"));
    assert!(win.shown("link-target"));
    win.hover("link-2");
    let link = win.read(|b| b.link.clone());
    assert_eq!(
        link.as_deref(),
        Some("https://astro-club.example/lists/taurus")
    );
    win.hover("address");
    assert!(!win.shown("link-target"));
}

#[test]
fn a_link_opens_here_or_with_the_main_key_in_a_new_tab() {
    let mut win = Win::scenario("browsing");
    win.hover("link-1");
    win.press("link-1");
    assert_eq!(
        win.address().as_deref(),
        Some("https://night-sky.example/december")
    );
    assert!(!win.shown("link-target"), "the page it was on is gone");
    let mut win = Win::scenario("browsing");
    let at = win.bounds("link-2").center();
    let held = if cfg!(target_os = "macos") {
        Modifiers::command()
    } else {
        Modifiers::control()
    };
    win.cx.simulate_click(at, held);
    win.settle();
    assert_eq!(win.tab_count(), 6);
    win.press("tab-0");
    let at = win.bounds("link-2").center();
    win.cx
        .simulate_mouse_down(at, MouseButton::Middle, Modifiers::none());
    win.cx
        .simulate_mouse_up(at, MouseButton::Middle, Modifiers::none());
    win.settle();
    assert_eq!(win.tab_count(), 7);
}

#[test]
fn the_links_grow_with_the_page() {
    let mut win = Win::scenario("browsing");
    let before = win.bounds("link-1");
    win.update(|b, _, _| b.tabs.active_mut().zoom = 200);
    win.settle();
    let after = win.bounds("link-1");
    assert!((after.size.width - before.size.width * 2.).abs() < px(0.5));
}

#[test]
fn a_row_of_the_history_is_a_link_too() {
    let mut win = Win::scenario("history");
    win.hover("history-row-0");
    let link = win.read(|b| b.link.clone());
    assert_eq!(link.as_deref(), Some(crate::demo::NIGHT_SKY));
}

#[test]
fn a_page_that_loads_fills_the_bar_and_its_size_stays_in_place() {
    let mut win = Win::scenario("browsing");
    let size = win.bounds("page-size");
    let share = |win: &Win| {
        win.browser
            .read_with(&win.cx, |b, cx| b.load_share(b.tabs.active().id, cx))
    };
    win.keys(&main_key("r"));
    assert!(win.shown("load-progress"));
    let (progress, bar) = (win.bounds("load-progress"), win.bounds("load-bar"));
    assert_eq!(bar.left(), progress.left());
    assert!(bar.size.width > px(400.), "all the free room: {bar:?}");
    assert_eq!(win.bounds("page-size"), size);
    let start = share(&win);
    win.wait(300);
    let quarter = share(&win);
    win.wait(300);
    let half = share(&win);
    assert!(start < quarter && quarter < half && half < 1.);
    assert!(quarter - start > half - quarter, "fast at first");
    assert_eq!(win.bounds("load-bar"), bar, "the text does not push it");
    assert_eq!(win.bounds("page-size"), size);
    win.wait(600);
    assert!(!win.shown("load-progress"));
    assert_eq!(win.bounds("page-size"), size);
}

#[test]
fn a_page_that_was_stopped_weighs_what_has_come() {
    let mut win = Win::scenario("browsing");
    let total = |win: &Win| win.read(|b| b.tabs.active().weight.as_ref().unwrap().total());
    let whole = total(&win);
    win.keys(&main_key("r"));
    win.wait(200);
    win.press("stop");
    assert_ne!(win.page(), Page::Loading);
    let part = total(&win);
    assert!(part > 0 && part < whole / 2, "{part} of {whole}");
}

#[test]
fn the_size_opens_the_statistics_above_itself() {
    let mut win = Win::scenario("browsing");
    win.press("page-size");
    assert_eq!(win.read(|b| b.over), Some(Over::PageSize));
    let (button, panel) = (win.bounds("page-size"), win.bounds("page-size-popover"));
    let gap = button.top() - panel.bottom();
    assert!((gap - px(6.)).abs() < px(1.), "{gap:?}");
    assert_eq!(panel.right(), button.right());
    win.press("page-size");
    assert!(!win.shown("page-size-popover"));
}

#[test]
fn a_page_without_a_site_has_neither_a_size_nor_a_zoom() {
    for name in ["new-tab", "history", "settings"] {
        let mut win = Win::scenario(name);
        assert!(win.shown("status-bar"), "{name}");
        assert!(!win.shown("page-size") && !win.shown("zoom-slider"));
    }
    let mut win = Win::scenario("offline");
    assert!(!win.shown("page-size"), "nothing was loaded");
}

#[test]
fn the_knob_sets_the_zoom_and_two_presses_set_it_back() {
    let mut win = Win::scenario("browsing");
    let slider = win.bounds("zoom-slider");
    let knob = win.bounds("zoom-knob").center();
    let send = |win: &mut Win, x, pressed: bool| {
        let position = point(x, knob.y);
        let modifiers = Modifiers::none();
        let button = MouseButton::Left;
        if pressed {
            win.cx.simulate_event(MouseDownEvent {
                position,
                modifiers,
                button,
                click_count: 1,
                first_mouse: false,
            });
        } else {
            win.cx.simulate_event(MouseUpEvent {
                position,
                modifiers,
                button,
                click_count: 1,
            });
        }
        win.settle();
    };
    send(&mut win, knob.x, true);
    assert_eq!(zoom(&win), 100);
    for (x, expected) in [
        (slider.right() + px(40.), 500),
        (slider.left() - px(40.), 25),
        (knob.x + px(1.), 100),
        (knob.x + px(24.), 180),
    ] {
        let at = point(x, knob.y);
        win.cx
            .simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
        win.settle();
        assert_eq!(zoom(&win), expected);
    }
    assert_eq!(
        win.bounds("zoom-slider"),
        slider,
        "the page grows, it does not"
    );
    send(&mut win, knob.x + px(24.), false);
    win.cx
        .simulate_mouse_move(slider.origin, None, Modifiers::none());
    win.settle();
    assert_eq!(zoom(&win), 180, "let go, it stays");
    win.double_click("zoom-slider");
    assert_eq!(zoom(&win), 100);
    win.keys(&main_key("="));
    assert_eq!(zoom(&win), 110, "the keys go by their own steps");
    assert!(win.bounds("zoom-knob").center().x > knob.x);
    win.press("zoom-percent");
    assert_eq!(zoom(&win), 100);
}
