//! The star in the address field and the editor of a bookmark.

use super::{Win, main_key};
use crate::demo::NIGHT_SKY;
use crate::ui::over::Over;

const BALCONY: &str = "https://fix-it-yourself.example/balcony-door";

#[test]
fn the_star_is_filled_when_the_page_is_bookmarked_and_hidden_while_typing() {
    let mut win = Win::scenario("browsing");
    assert!(win.shown("star"));
    assert!(win.shared(|s| s.bookmarks.contains(NIGHT_SKY)));
    win.press("tab-3");
    assert!(!win.shared(|s| s.bookmarks.contains(BALCONY)));
    assert!(win.shown("star"));
    win.keys(&main_key("l"));
    assert!(!win.shown("star"));
}

#[test]
fn a_press_adds_the_page_and_opens_the_editor_with_its_name() {
    let mut win = Win::scenario("browsing");
    win.press("tab-3");
    win.press("star");
    assert!(win.shared(|s| s.bookmarks.contains(BALCONY)));
    assert_eq!(win.read(|b| b.over), Some(Over::Star));
    assert!(win.read(|b| b.star.fresh));
    assert_eq!(win.read(|b| b.star.folder), 0);
    let name = win.browser.read_with(&win.cx, |b, cx| {
        b.bookmark_name.read(cx).value().to_string()
    });
    assert!(name.starts_with("Balcony door"), "{name}");
}

#[test]
fn a_bookmarked_page_opens_the_editor_to_edit() {
    let mut win = Win::scenario("browsing");
    win.press("star");
    assert!(!win.read(|b| b.star.fresh));
    assert_eq!(win.read(|b| b.star.folder), 0);
    assert_eq!(win.shared(|s| s.bookmarks.total()), 31);
}

#[test]
fn ctrl_d_does_the_same_as_the_star_and_a_second_one_closes_the_editor() {
    let mut win = Win::scenario("browsing");
    win.press("tab-3");
    win.keys(&main_key("d"));
    assert!(win.shown("star-editor"));
    assert!(win.shared(|s| s.bookmarks.contains(BALCONY)));
    win.keys(&main_key("d"));
    assert!(!win.shown("star-editor"));
    assert!(win.shared(|s| s.bookmarks.contains(BALCONY)));
}

#[test]
fn save_renames_and_moves_the_bookmark() {
    let mut win = Win::scenario("browsing");
    win.press("star");
    win.type_text("Elnath and the anticenter");
    win.press("star-folder-2");
    assert_eq!(win.read(|b| b.star.folder), 2);
    win.press("star-save");
    assert!(!win.shown("star-editor"));
    win.shared(|s| {
        assert_eq!(
            s.bookmarks.title_of(NIGHT_SKY),
            Some("Elnath and the anticenter")
        );
        assert_eq!(s.bookmarks.folder_of(NIGHT_SKY), Some(2));
    });
}

#[test]
fn enter_in_the_name_field_saves() {
    let mut win = Win::scenario("browsing");
    win.press("star");
    win.type_text("Sky notes");
    win.keys("enter");
    assert!(!win.shown("star-editor"));
    assert_eq!(
        win.shared(|s| s.bookmarks.title_of(NIGHT_SKY).map(String::from)),
        Some("Sky notes".to_string())
    );
}

#[test]
fn an_empty_name_falls_back_to_the_host() {
    let mut win = Win::scenario("browsing");
    win.press("star");
    win.keys("backspace");
    win.press("star-save");
    assert_eq!(
        win.shared(|s| s.bookmarks.title_of(NIGHT_SKY).map(String::from)),
        Some("night-sky.example".to_string())
    );
}

#[test]
fn remove_deletes_the_bookmark_and_empties_the_star() {
    let mut win = Win::scenario("browsing");
    win.press("star");
    win.press("star-remove");
    assert!(!win.shown("star-editor"));
    assert!(!win.shared(|s| s.bookmarks.contains(NIGHT_SKY)));
    assert_eq!(win.shared(|s| s.bookmarks.total()), 30);
}

#[test]
fn a_page_goes_to_the_folder_used_last() {
    let mut win = Win::scenario("browsing");
    win.press("star");
    win.press("star-folder-2");
    win.press("star-save");
    win.press("tab-3");
    win.press("star");
    assert!(win.read(|b| b.star.fresh));
    assert_eq!(win.read(|b| b.star.folder), 2);
    assert_eq!(win.shared(|s| s.bookmarks.folder_of(BALCONY)), Some(2));
}

#[test]
fn the_editor_lists_the_folders_and_marks_the_chosen_one() {
    let mut win = Win::scenario("star");
    for folder in ["star-folder-0", "star-folder-1", "star-folder-2"] {
        assert!(win.shown(folder), "{folder}");
    }
    assert!(win.shown("star-remove") && win.shown("star-save"));
    assert_eq!(win.read(|b| b.star.folder), 0);
    win.press("star-folder-1");
    assert_eq!(win.read(|b| b.star.folder), 1);
}

#[test]
fn leaving_the_editor_without_saving_keeps_the_page_bookmarked_as_it_was_added() {
    let mut win = Win::scenario("star");
    win.keys("escape");
    assert!(win.shared(|s| s.bookmarks.contains(BALCONY)));
    assert_eq!(win.read(|b| b.over), None);
}
