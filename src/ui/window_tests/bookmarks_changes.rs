//! The window of the bookmarks: removing and undoing, dragging, renaming,
//! folders that come and go, and the dialog that edits a page.

use super::bookmarks::{address_at, drag, open};
use super::{Marks, Win, main_key};
use gpui_kit::{px, size};

#[test]
fn the_arrows_move_the_chosen_page_and_delete_removes_it_with_an_undo() {
    let (win, mut marks) = open();
    marks.press("bookmark-1");
    marks.keys("down");
    let chosen = marks.read(|view| view.chosen.clone());
    assert_eq!(chosen, Some(address_at(&win, 0, 2)));
    marks.keys("up up up");
    assert_eq!(
        marks.read(|view| view.chosen.clone()),
        Some(address_at(&win, 0, 0))
    );
    let before = win.shared(|s| s.bookmarks.total());
    marks.keys("down delete");
    assert_eq!(win.shared(|s| s.bookmarks.total()), before - 1);
    assert!(marks.shown("bookmarks-undo"));
}

#[test]
fn undo_puts_the_page_back_where_it_stood_and_goes_away_after_six_seconds() {
    let (win, mut marks) = open();
    let page = address_at(&win, 1, 2);
    marks.press("folder-1");
    marks.press("bookmark-2");
    marks.keys("delete");
    assert!(!win.shared(|s| s.bookmarks.contains(&page)));
    marks.press("bookmarks-undo-button");
    assert_eq!(address_at(&win, 1, 2), page);
    assert!(!marks.shown("bookmarks-undo"));
    marks.press("bookmark-2");
    marks.keys("delete");
    marks.wait(5000);
    assert!(
        marks.shown("bookmarks-undo"),
        "still there after five seconds"
    );
    marks.wait(1500);
    assert!(!marks.shown("bookmarks-undo"));
    assert!(
        !win.shared(|s| s.bookmarks.contains(&page)),
        "and the page stays removed"
    );
}

#[test]
fn a_picture_keeps_the_undo_on_show() {
    let mut win = Win::shot("bookmarks-undo");
    let mut marks = win.bookmarks_window();
    marks.wait(10_000);
    assert!(marks.shown("bookmarks-undo"));
}

#[test]
fn the_buttons_of_a_row_remove_and_edit() {
    let (win, mut marks) = open();
    let before = win.shared(|s| s.bookmarks.total());
    marks.hover("bookmark-0");
    marks.press("bookmark-remove-0");
    assert_eq!(win.shared(|s| s.bookmarks.total()), before - 1);
    marks.hover("bookmark-0");
    marks.hover("bookmark-0");
    marks.press("bookmark-edit-0");
    assert!(marks.shown("dialog"));
}

#[test]
fn a_bookmark_dragged_to_a_folder_moves_into_it() {
    let (win, mut marks) = open();
    let page = address_at(&win, 0, 0);
    drag(&mut marks, "bookmark-0", "folder-4");
    assert_eq!(win.shared(|s| s.bookmarks.folder_of(&page)), Some(4));
    assert!(
        !marks.shown("bookmarks-empty"),
        "the list is of all bookmarks"
    );
    marks.press("folder-4");
    assert!(marks.shown("bookmark-0") && !marks.shown("bookmarks-empty"));
}

#[test]
fn a_folder_is_renamed_in_place_by_a_double_click() {
    let (win, mut marks) = open();
    marks.double_click("folder-1");
    assert_eq!(marks.read(|view| view.renaming), Some(1));
    marks.type_text("Kitchen");
    marks.keys("enter");
    assert_eq!(
        win.shared(|s| s.bookmarks.folders()[1].name.clone()),
        "Kitchen"
    );
    assert_eq!(marks.read(|view| view.renaming), None);
    marks.double_click("folder-1");
    marks.type_text("Dropped");
    marks.keys("escape");
    assert_eq!(
        win.shared(|s| s.bookmarks.folders()[1].name.clone()),
        "Kitchen"
    );
    assert_eq!(marks.read(|view| view.renaming), None);
    marks.double_click("folder-0");
    marks.keys("backspace enter");
    assert_eq!(
        win.shared(|s| s.bookmarks.folders()[0].name.clone()),
        "Sky",
        "an empty name keeps the old"
    );
}

#[test]
fn the_name_of_a_folder_does_not_move_when_it_is_renamed() {
    // On a screen of one pixel to a point a line that starts between two
    // pixels is rounded to another place than the line of the input.
    for scale in [1., 2.] {
        let (_win, mut marks) = open();
        marks.cx.simulate_scale_factor_change(scale);
        marks.settle();
        let name = marks.bounds("folder-name-1");
        marks.double_click("folder-1");
        let line = marks.view.read_with(&marks.cx, |view, cx| {
            view.rename
                .read(cx)
                .text_bounds()
                .expect("the input is drawn")
        });
        assert_eq!(line.origin, name.origin, "at {scale}x");
        assert_eq!(line.size.height, name.size.height, "at {scale}x");
    }
}

#[test]
fn add_folder_makes_a_folder_ready_to_be_named() {
    let (win, mut marks) = open();
    marks.press("bookmarks-add-folder");
    assert_eq!(win.shared(|s| s.bookmarks.folders().len()), 6);
    assert_eq!(marks.read(|view| view.renaming), Some(5));
    marks.type_text("Gifts");
    marks.keys("enter");
    assert_eq!(
        win.shared(|s| s.bookmarks.folders()[5].name.clone()),
        "Gifts"
    );
    assert_eq!(marks.read(|view| view.folder), Some(5));
    assert!(marks.shown("bookmarks-empty"));
}

#[test]
fn an_empty_folder_goes_at_once_and_one_with_pages_asks_first() {
    let (win, mut marks) = open();
    marks.hover("folder-4");
    marks.press("folder-remove-4");
    assert_eq!(win.shared(|s| s.bookmarks.folders().len()), 4);
    assert!(!marks.shown("dialog"));
    marks.hover("folder-1");
    marks.press("folder-remove-1");
    assert!(marks.shown("dialog"));
    assert_eq!(win.shared(|s| s.bookmarks.folders().len()), 4);
    marks.press("dialog-cancel");
    assert!(!marks.shown("dialog"));
    assert_eq!(win.shared(|s| s.bookmarks.folders().len()), 4);
    marks.hover("folder-1");
    marks.press("folder-remove-1");
    marks.press("dialog-accept");
    assert_eq!(win.shared(|s| s.bookmarks.folders().len()), 3);
    assert_eq!(win.shared(|s| s.bookmarks.total()), 25);
}

#[test]
fn the_folder_on_show_follows_a_folder_that_goes() {
    let (_, mut marks) = open();
    marks.press("folder-3");
    marks.hover("folder-1");
    marks.press("folder-remove-1");
    marks.press("dialog-accept");
    assert_eq!(marks.read(|view| view.folder), Some(2));
    marks.hover("folder-2");
    marks.press("folder-remove-2");
    marks.press("dialog-accept");
    assert_eq!(marks.read(|view| view.folder), None);
}

#[test]
fn the_edit_dialog_changes_name_address_and_folder() {
    let (win, mut marks) = open();
    let page = address_at(&win, 0, 0);
    marks.hover("bookmark-0");
    marks.press("bookmark-edit-0");
    assert!(marks.shown("dialog") && marks.shown("edit-folders"));
    marks.keys(&main_key("a"));
    marks.type_text("Elnath and the anticenter");
    marks.keys(&format!("tab {}", main_key("a")));
    marks.type_text("https://night-sky.example/anticenter/2");
    marks.press("edit-folder-1");
    marks.press("dialog-accept");
    assert!(!marks.shown("dialog"));
    let (title, folder) = win.shared(|s| {
        let address = "https://night-sky.example/anticenter/2";
        (
            s.bookmarks.title_of(address).map(String::from),
            s.bookmarks.folder_of(address),
        )
    });
    assert_eq!(title.as_deref(), Some("Elnath and the anticenter"));
    assert_eq!(folder, Some(1));
    assert!(!win.shared(|s| s.bookmarks.contains(&page)));
}

#[test]
fn an_address_that_is_missing_or_taken_keeps_the_dialog_open_and_says_why() {
    let (win, mut marks) = open();
    let page = address_at(&win, 0, 0);
    let other = address_at(&win, 0, 1);
    marks.hover("bookmark-0");
    marks.press("bookmark-edit-0");
    marks.keys(&format!("tab {} backspace", main_key("a")));
    marks.press("dialog-accept");
    assert!(marks.shown("dialog") && marks.shown("error-address"));
    marks.type_text(&other);
    marks.press("dialog-accept");
    assert!(marks.shown("dialog") && marks.shown("error-address"));
    assert!(
        win.shared(|s| s.bookmarks.contains(&page)),
        "nothing changed"
    );
    marks.keys(&main_key("a"));
    marks.type_text(&page);
    marks.press("dialog-accept");
    assert!(!marks.shown("dialog"));
}

#[test]
fn escape_closes_the_dialog_and_the_keys_stay_in_it() {
    let (win, mut marks) = open();
    marks.press("bookmark-1");
    marks.hover("bookmark-1");
    marks.press("bookmark-edit-1");
    let before = win.shared(|s| s.bookmarks.total());
    marks.keys("delete");
    assert_eq!(
        win.shared(|s| s.bookmarks.total()),
        before,
        "the dialog holds the keys"
    );
    marks.keys("escape");
    assert!(!marks.shown("dialog"));
}

#[test]
fn what_another_window_changes_shows_in_the_bookmarks() {
    let (mut win, mut marks) = open();
    assert!(!marks.shown("bookmark-31"));
    win.change(|s| {
        let today = s.clock.today();
        s.bookmarks
            .add("Tide tables", "https://tides.example/", today);
    });
    marks.settle();
    assert!(marks.shown("bookmark-31"));
    win.change(|s| s.bookmarks.remove_folder(0));
    marks.settle();
    assert!(!marks.shown("bookmark-31"));
}

#[test]
fn the_window_has_a_place_of_its_own() {
    let (mut win, mut marks) = open();
    marks.cx.simulate_resize(size(px(760.), px(500.)));
    marks.settle();
    let places = win.cx.update(|_, cx| crate::ui::frame::places(cx));
    let marks_place = places
        .bookmarks
        .expect("the bookmarks window is remembered");
    assert_eq!((marks_place.width, marks_place.height), (760., 500.));
    assert_ne!(places.main.map(|main| main.width), Some(760.));
}

#[test]
fn the_question_about_a_folder_names_it_and_counts_its_pages() {
    let (_, marks) = open();
    let heading = |marks: &Marks, at: usize| {
        marks
            .view
            .read_with(&marks.cx, |view, cx| view.remove_folder_content(at, cx))
            .heading
    };
    assert_eq!(
        heading(&marks, 1).as_ref(),
        "Remove the folder \"Cooking\" and its 6 bookmarks?"
    );
    assert_eq!(
        heading(&marks, 2).as_ref(),
        "Remove the folder \"Work\" and its 8 bookmarks?"
    );
}

#[test]
fn a_folder_of_one_page_says_one_bookmark() {
    let (mut win, marks) = open();
    win.change(|s| {
        s.bookmarks.add_folder();
        let at = s.bookmarks.folders().len() - 1;
        s.bookmarks
            .move_to("https://sky-notes.example/moon-phases", at);
    });
    let at = win.shared(|s| s.bookmarks.folders().len() - 1);
    let heading = marks
        .view
        .read_with(&marks.cx, |view, cx| view.remove_folder_content(at, cx))
        .heading;
    assert_eq!(
        heading.as_ref(),
        "Remove the folder \"New folder\" and its 1 bookmark?"
    );
}
