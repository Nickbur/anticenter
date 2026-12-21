//! Tabs dragged through the column, their groups and the menus of the right
//! button (AC34).

use super::{Win, main_key};
use crate::model::tabs::groups::GroupColour;
use crate::ui::over::Over;
use gpui_kit::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, point, px, size,
};

fn field_text(win: &Win) -> String {
    win.browser
        .read_with(&win.cx, |b, cx| b.group_name.read(cx).value().to_string())
}

/// The first letters of the tabs in their order, those of a group in brackets.
fn order(win: &Win) -> String {
    win.read(|b| {
        let mut text = String::new();
        let mut above = None;
        for tab in b.tabs.list() {
            if tab.group != above {
                text.extend(above.map(|_| ')'));
                text.extend(tab.group.map(|_| '('));
            }
            above = tab.group;
            text.push(tab.letter());
        }
        text.extend(above.map(|_| ')'));
        text
    })
}

/// A place in a row, `share` of its height from the top.
fn in_row(win: &mut Win, row: &'static str, share: f32) -> Point<Pixels> {
    let row = win.bounds(row);
    point(row.center().x, row.top() + row.size.height * share)
}

fn hold(win: &mut Win, from: Point<Pixels>, to: Point<Pixels>) {
    win.cx.simulate_event(MouseDownEvent {
        position: from,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    for step in 1..=6 {
        let at = from + (to - from) * (step as f32 / 6.);
        win.cx
            .simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    }
    win.settle();
}

fn let_go(win: &mut Win, at: Point<Pixels>) {
    win.cx.simulate_event(MouseUpEvent {
        position: at,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 1,
    });
    win.settle();
}

/// Drags the row `from` to a place in the row `to`.
fn drag(win: &mut Win, from: &'static str, to: &'static str, share: f32) {
    let start = win.bounds(from).center();
    let end = in_row(win, to, share);
    hold(win, start, end);
    let_go(win, end);
}

fn right_press(win: &mut Win, row: &'static str) {
    let position = win.bounds(row).center();
    win.cx
        .simulate_mouse_down(position, MouseButton::Right, Modifiers::none());
    win.cx
        .simulate_mouse_up(position, MouseButton::Right, Modifiers::none());
    win.settle();
}

/// Presses an item of the menu of a tab.
fn choose(win: &mut Win, tab: &'static str, item: &'static str) {
    right_press(win, tab);
    win.press(item);
    assert!(!win.shown("tab-menu"), "{item} closes the menu");
}

#[test]
fn a_tab_is_dragged_before_and_after_another() {
    let mut win = Win::scenario("browsing");
    assert_eq!(order(&win), "NDWFO");
    drag(&mut win, "tab-0", "tab-2", 0.9);
    assert_eq!(order(&win), "DWNFO");
    assert_eq!(win.active_tab(), 2, "the page in front stays");
    drag(&mut win, "tab-4", "tab-0", 0.1);
    assert_eq!(order(&win), "ODWNF");
    drag(&mut win, "tab-1", "new-tab", 0.5);
    assert_eq!(order(&win), "OWNFD", "under the last tab is the end");
}

#[test]
fn a_drag_shows_where_the_tab_goes_and_nothing_over_itself() {
    let mut win = Win::scenario("browsing");
    let from = win.bounds("tab-0").center();
    let row = win.bounds("tab-2");
    let end = in_row(&mut win, "tab-2", 0.9);
    hold(&mut win, from, end);
    let line = win.bounds("landing");
    assert_eq!(line.size.height, px(2.));
    assert_eq!(line.bottom(), row.bottom());
    let_go(&mut win, end);
    assert!(!win.shown("landing"), "it is gone with the drag");
    let from = win.bounds("tab-1").center();
    let end = in_row(&mut win, "tab-3", 0.5);
    hold(&mut win, from, end);
    assert_eq!(win.bounds("landing"), win.bounds("tab-3"));
    let back = in_row(&mut win, "tab-1", 0.4);
    hold(&mut win, end, back);
    assert!(!win.shown("landing"));
    let outside = win.bounds("sheet").center();
    hold(&mut win, back, outside);
    assert!(!win.shown("landing"));
    let before = order(&win);
    let_go(&mut win, outside);
    assert_eq!(order(&win), before, "let go outside, nothing moves");
}

#[test]
fn a_tab_on_a_tab_makes_a_group_that_waits_for_its_name() {
    let mut win = Win::scenario("browsing");
    drag(&mut win, "tab-0", "tab-3", 0.5);
    assert_eq!(order(&win), "DW(FN)O");
    assert!(win.shown("group-0") && win.shown("group-editor"));
    win.type_text("Balcony");
    let name = |win: &Win| win.read(|b| b.tabs.groups().next().map(|g| g.name.clone()));
    assert_eq!(name(&win).as_deref(), Some("Balcony"));
    win.press("group-colour-red");
    assert!(win.shown("group-editor"), "a colour does not close it");
    let colour = win.read(|b| b.tabs.groups().next().unwrap().colour);
    assert_eq!(colour, GroupColour::Red);
    win.keys("enter");
    assert!(!win.shown("group-editor"));
    assert_eq!(name(&win).as_deref(), Some("Balcony"));
    win.press("tab-3");
    drag(&mut win, "tab-0", "group-0", 0.6);
    assert_eq!(order(&win), "W(DFN)O", "its heading takes a tab in");
    drag(&mut win, "tab-3", "new-tab", 0.5);
    assert_eq!(order(&win), "W(DF)ON");
}

#[test]
fn a_group_is_dragged_by_its_heading_and_never_into_another() {
    let mut win = Win::scenario("groups");
    assert_eq!(order(&win), "(NO)(DW)F");
    drag(&mut win, "group-0", "group-1", 0.9);
    assert_eq!(order(&win), "(DW)(NO)F");
    drag(&mut win, "group-1", "tab-4", 0.9);
    assert_eq!(order(&win), "(DW)F(NO)");
    drag(&mut win, "group-0", "tab-3", 0.2);
    assert_eq!(
        order(&win),
        "F(NO)(DW)",
        "in the middle of a group is after it"
    );
    drag(&mut win, "group-1", "tab-0", 0.2);
    assert_eq!(order(&win), "(DW)F(NO)");
    let before = order(&win);
    drag(&mut win, "group-1", "tab-3", 0.9);
    assert_eq!(order(&win), before, "over its own tabs nothing moves");
}

#[test]
fn a_group_folds_to_its_heading_and_the_tab_in_front_stays_in_sight() {
    let mut win = Win::scenario("groups");
    assert!(!win.shown("tab-2") && !win.shown("tab-3"));
    win.press("group-1");
    assert!(win.shown("tab-2") && win.shown("tab-3"));
    win.press("group-0");
    assert!(win.shown("tab-0"), "the page in front");
    assert!(!win.shown("tab-1"));
    win.press("tab-4");
    assert!(!win.shown("tab-0"));
    win.keys("ctrl-tab");
    assert_eq!(win.active_tab(), 2, "the keys pass by what is folded");
}

#[test]
fn the_menu_of_a_tab_opens_at_the_pointer_and_closes_by_escape() {
    let mut win = Win::scenario("browsing");
    right_press(&mut win, "tab-1");
    let menu = win.bounds("tab-menu");
    assert_eq!(menu.origin, win.bounds("tab-1").center());
    assert_eq!(win.active_tab(), 0, "it does not show the tab");
    for absent in ["tab-leave", "tab-join-0"] {
        assert!(!win.shown(absent), "{absent}");
    }
    win.keys("escape");
    assert!(!win.shown("tab-menu"));
    right_press(&mut win, "tab-4");
    assert!(!win.shown("tab-close-below"), "nothing is below the last");
    right_press(&mut win, "tab-0");
    assert!(win.shown("tab-close-below"), "another one opens at once");
}

#[test]
fn the_keys_walk_through_the_menu_of_a_tab() {
    let mut win = Win::scenario("browsing");
    right_press(&mut win, "tab-1");
    win.keys("up up up enter");
    assert_eq!(order(&win), "ND", "Close tabs below");
    right_press(&mut win, "tab-1");
    win.keys("down down down enter");
    assert_eq!(order(&win), "NDD", "Duplicate");
    right_press(&mut win, "tab-1");
    win.keys("enter");
    assert!(win.shown("tab-menu"), "nothing is chosen yet");
}

#[test]
fn the_menu_groups_a_tab_moves_it_and_takes_it_out() {
    let mut win = Win::scenario("browsing");
    choose(&mut win, "tab-1", "tab-new-group");
    assert_eq!(order(&win), "N(D)WFO");
    assert!(win.shown("group-editor"));
    win.keys("escape");
    right_press(&mut win, "tab-1");
    assert!(!win.shown("tab-new-group"), "it is alone in one already");
    win.keys("escape");
    choose(&mut win, "tab-4", "tab-join-0");
    assert_eq!(order(&win), "N(DO)WF");
    choose(&mut win, "tab-1", "tab-leave");
    assert_eq!(order(&win), "N(O)DWF");
}

#[test]
fn the_menu_opens_copies_and_loads_a_tab_that_is_not_in_front() {
    let mut win = Win::scenario("browsing");
    choose(&mut win, "tab-3", "tab-reload");
    assert!(win.read(|b| b.tabs.list()[3].is_loading()));
    assert_eq!(win.active_tab(), 0);
    win.wait(1200);
    assert!(!win.read(|b| b.tabs.list()[3].is_loading()));
    choose(&mut win, "tab-1", "tab-duplicate");
    assert_eq!(order(&win), "NDDWFO");
    assert_eq!(win.active_tab(), 2);
    choose(&mut win, "tab-0", "tab-new-below");
    assert_eq!(win.tab_count(), 7);
    assert_eq!(win.active_tab(), 1);
    win.type_text("sky");
    assert!(win.shown("suggestions"), "the caret is in the address");
    right_press(&mut win, "tab-1");
    assert!(!win.shown("tab-reload") && !win.shown("tab-duplicate"));
}

#[test]
fn closed_tabs_come_back_by_the_menu_and_by_the_key() {
    let mut win = Win::scenario("browsing");
    choose(&mut win, "tab-1", "tab-close-others");
    assert_eq!(order(&win), "D");
    right_press(&mut win, "tab-0");
    assert!(!win.shown("tab-close-others") && !win.shown("tab-new-window"));
    win.press("tab-reopen");
    assert_eq!(order(&win), "ND");
    for _ in 0..3 {
        win.keys(&main_key("shift-t"));
    }
    assert_eq!(order(&win), "NDWFO");
    choose(&mut win, "tab-2", "tab-close");
    assert_eq!(order(&win), "NDFO");
}

#[test]
fn a_tab_moves_to_a_window_of_its_own() {
    let mut win = Win::scenario("browsing");
    choose(&mut win, "tab-3", "tab-new-window");
    assert_eq!(order(&win), "NDWO");
    assert_eq!(win.window_count(), 2);
    let mut other = win.newest();
    let letters = |browser: &crate::ui::Browser| {
        let tabs = browser.tabs.list().iter();
        tabs.map(|tab| tab.letter()).collect::<String>()
    };
    assert_eq!(other.update(|b, _, _| letters(b)), "F");
    assert!(!other.update(|b, _, _| b.private));
}

#[test]
fn the_editor_of_a_group_opens_fills_and_closes_it() {
    let mut win = Win::scenario("groups");
    right_press(&mut win, "group-1");
    assert!(win.shown("group-editor"));
    win.press("group-new-tab");
    assert_eq!(order(&win), "(NO)(DWN)F");
    assert_eq!(win.active_tab(), 4);
    assert!(win.shown("tab-2"), "the group unfolds");
    right_press(&mut win, "group-1");
    win.press("group-ungroup");
    assert_eq!(order(&win), "(NO)DWNF");
    right_press(&mut win, "group-0");
    win.press("group-close");
    assert_eq!(order(&win), "DWNF");
    win.keys(&main_key("shift-t"));
    win.keys(&main_key("shift-t"));
    assert_eq!(order(&win), "(NO)DWNF", "the group comes back too");
}

#[test]
fn an_empty_name_is_said_in_words() {
    let mut win = Win::scenario("groups");
    right_press(&mut win, "group-0");
    assert_eq!(field_text(&win), "Sky");
    win.keys("backspace");
    assert_eq!(
        win.read(|b| b.tabs.groups().next().unwrap().name.clone()),
        ""
    );
    right_press(&mut win, "tab-4");
    win.press("tab-join-0");
    assert_eq!(order(&win), "(NOF)(DW)");
}

#[test]
fn a_dragged_tab_scrolls_the_list_at_its_end() {
    let mut win = Win::scenario("many-tabs");
    win.keys(&main_key("1"));
    let top = win.read(|b| b.tab_scroll.offset().y);
    assert_eq!(top, px(0.));
    let dragged = win.read(|b| b.tabs.list()[1].id);
    let from = win.bounds("tab-1").center();
    let list = win.bounds("tabs");
    let end = point(from.x, list.bottom() - px(6.));
    hold(&mut win, from, end);
    for _ in 0..200 {
        win.cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    win.settle();
    let (offset, most) = win.read(|b| (b.tab_scroll.offset().y, b.tab_scroll.max_offset().y));
    assert_eq!(offset, -most, "to the very end");
    let_go(&mut win, end);
    assert_eq!(win.read(|b| b.tabs.position(dragged)), Some(33));
}

#[test]
fn a_folded_column_shows_the_groups_and_takes_a_drag() {
    let mut win = Win::scenario("groups-folded-column");
    let heading = win.bounds("group-0");
    assert_eq!(heading.center().x, px(30.));
    assert_eq!(heading.size.width, px(34.));
    drag(&mut win, "tab-4", "group-0", 0.7);
    assert_eq!(order(&win), "(FNO)(DW)");
}

#[test]
fn the_column_over_a_narrow_page_stays_under_the_menu_of_its_tab() {
    let mut win = Win::scenario("groups");
    win.cx.simulate_resize(size(px(700.), px(480.)));
    win.settle();
    win.press("fold-column");
    right_press(&mut win, "tab-4");
    assert!(win.shown("tab-menu") && win.shown("column-over"));
    assert!(matches!(win.read(|b| b.over), Some(Over::Tab(_))));
    win.press("tab-join-0");
    assert_eq!(order(&win), "(NOF)(DW)");
}
