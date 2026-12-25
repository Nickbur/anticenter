//! The window of the bookmarks: folders, search, opening, dragging, renaming,
//! removing and undoing, editing.

use super::{Marks, Win, main_key};
use crate::demo::NIGHT_SKY;
use gpui_kit::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, px};

pub(super) fn open() -> (Win, Marks) {
    let mut win = Win::scenario("browsing");
    let marks = win.bookmarks();
    (win, marks)
}

pub(super) fn address_at(win: &Win, folder: usize, position: usize) -> String {
    win.shared(|s| {
        s.bookmarks.folders()[folder].entries[position]
            .entry
            .address
            .clone()
    })
}

/// Holds the middle of `from` down, drags it to the middle of `to` in steps
/// and lets go there.
pub(super) fn drag(marks: &mut Marks, from: &'static str, to: &'static str) {
    let start = marks.bounds(from).center();
    let end = marks.bounds(to).center();
    marks.cx.simulate_event(MouseDownEvent {
        position: start,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    for step in 1..=6 {
        let at = start + (end - start) * (step as f32 / 6.);
        marks
            .cx
            .simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    }
    marks.cx.simulate_event(MouseUpEvent {
        position: end,
        modifiers: Modifiers::none(),
        button: MouseButton::Left,
        click_count: 1,
    });
    marks.settle();
}

#[test]
fn the_window_opens_once_and_a_second_call_brings_it_to_the_front() {
    let (mut win, marks) = open();
    assert_eq!(win.window_count(), 2);
    let first = marks.view.entity_id();
    win.keys(&main_key("shift-o"));
    assert_eq!(win.window_count(), 2, "no second window");
    let again = win.bookmarks();
    assert_eq!(again.view.entity_id(), first);
    assert_eq!(win.window_count(), 2);
}

#[test]
fn the_window_is_laid_out_as_the_brief_draws_it() {
    let (_, mut marks) = open();
    let folders = marks.bounds("bookmarks-folders");
    assert_eq!(folders.size.width, px(220.));
    let all = marks.bounds("folder-all");
    let sky = marks.bounds("folder-0");
    assert_eq!(all.size.height, px(34.));
    assert!(all.top() < sky.top(), "All bookmarks is first");
    assert_eq!(marks.bounds("bookmark-0").size.height, px(44.));
    // The title row is 48 high and its search field is 34.
    let search = marks.bounds("bookmarks-search");
    assert_eq!(search.size.height, px(34.));
    assert!(search.top() >= px(0.) && search.bottom() <= px(48.));
    assert!(marks.bounds("bookmarks-sheet").top() >= px(48.));
    assert!(marks.shown("bookmarks-add-folder"));
}

#[test]
fn the_date_of_a_bookmark_keeps_off_its_host() {
    let (_, mut marks) = open();
    let mut seen = 0;
    for at in 0..31 {
        let date = Box::leak(format!("bookmark-date-{at}").into_boxed_str());
        let host = Box::leak(format!("bookmark-host-{at}").into_boxed_str());
        // Rows under the end of the sheet are not drawn.
        let Some(date) = marks.cx.debug_bounds(date) else {
            continue;
        };
        let host = marks.bounds(host);
        assert!(
            date.left() >= host.right(),
            "row {at}: the date from {:?} runs into the host that ends at {:?}",
            date.left(),
            host.right()
        );
        seen += 1;
    }
    assert!(seen >= 10, "{seen} rows");
}

#[test]
fn the_demo_has_five_folders_thirty_one_pages_one_long_name_and_one_empty_folder() {
    let win = Win::scenario("browsing");
    let counts = win.shared(|s| {
        s.bookmarks
            .folders()
            .iter()
            .map(|folder| folder.entries.len())
            .collect::<Vec<_>>()
    });
    assert_eq!(counts.len(), 5);
    assert_eq!(counts.iter().sum::<usize>(), 31);
    assert_eq!(counts.iter().filter(|count| **count == 0).count(), 1);
    let longest = win.shared(|s| s.bookmarks.entries().map(|e| e.title.len()).max());
    assert!(longest.unwrap() > 120);
}

#[test]
fn a_folder_shows_its_pages_and_the_empty_one_says_so() {
    let (_, mut marks) = open();
    assert!(marks.shown("bookmark-30") && !marks.shown("bookmark-31"));
    marks.press("folder-1");
    assert!(marks.shown("bookmark-5") && !marks.shown("bookmark-6"));
    assert!(!marks.shown("bookmarks-empty"));
    marks.press("folder-4");
    assert!(marks.shown("bookmarks-empty"));
    assert!(!marks.shown("bookmark-0"));
}

#[test]
fn the_search_looks_through_all_folders_and_a_press_on_a_folder_leaves_it() {
    let (_, mut marks) = open();
    marks.press("folder-4");
    marks.press("bookmarks-search");
    marks.type_text("notes");
    assert!(marks.shown("bookmark-12") && !marks.shown("bookmark-13"));
    assert!(
        !marks.shown("bookmarks-empty"),
        "the empty folder is not searched alone"
    );
    marks.press("folder-2");
    assert!(marks.read(|view| view.folder) == Some(2));
    assert_eq!(marks.query(), "");
    assert!(marks.shown("bookmark-7") && !marks.shown("bookmark-8"));
}

#[test]
fn nothing_found_says_so_and_a_button_clears_the_search() {
    let (_, mut marks) = open();
    marks.press("bookmarks-search");
    marks.type_text("tomato");
    assert!(marks.shown("bookmarks-nothing-found"));
    assert!(!marks.shown("bookmark-0"));
    marks.press("bookmarks-clear-search");
    assert!(!marks.shown("bookmarks-nothing-found"));
    assert!(marks.shown("bookmark-0"));
}

#[test]
fn enter_a_double_click_and_ctrl_enter_open_the_page_in_the_window_used_last() {
    let (win, mut marks) = open();
    let tabs = win.tab_count();
    let page = address_at(&win, 0, 3);
    marks.press("bookmark-3");
    marks.keys("enter");
    assert_eq!(win.address().as_deref(), Some(page.as_str()));
    assert_eq!(win.tab_count(), tabs, "the same tab");
    let page = address_at(&win, 0, 4);
    marks.double_click("bookmark-4");
    assert_eq!(win.address().as_deref(), Some(page.as_str()));
    let page = address_at(&win, 0, 5);
    marks.press("bookmark-5");
    marks.keys(&main_key("enter"));
    assert_eq!(win.tab_count(), tabs + 1, "a tab of its own");
    assert_eq!(win.address().as_deref(), Some(page.as_str()));
}

#[test]
fn a_page_opens_in_the_browser_window_that_had_the_keys_last() {
    let mut win = Win::scenario("browsing");
    let mut other = win.other(false);
    let mut marks = win.bookmarks();
    // The new window is the last one used, until the first has the keys again.
    marks.press("bookmark-0");
    marks.keys("enter");
    assert_eq!(
        other.read(|b| b.tabs.active().address.clone()).as_deref(),
        Some(NIGHT_SKY)
    );
    assert!(
        win.address().as_deref() == Some(NIGHT_SKY),
        "it showed it already"
    );
    let page = address_at(&win, 0, 1);
    win.cx.update(|window, _| window.activate_window());
    win.settle();
    marks.press("bookmark-1");
    marks.keys("enter");
    assert_eq!(win.address().as_deref(), Some(page.as_str()));
    other.settle();
}

#[test]
fn with_no_browser_window_left_the_page_opens_in_a_new_one() {
    let (mut win, mut marks) = open();
    win.update(|_, window, _| window.remove_window());
    win.settle();
    marks.settle();
    marks.press("bookmark-2");
    marks.keys("enter");
    marks.settle();
    assert!(
        marks
            .cx
            .update(|_, cx| crate::ui::windows::browsers(cx).len())
            >= 1
    );
}
