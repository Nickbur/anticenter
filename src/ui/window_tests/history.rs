//! The page of the history: days, search, opening, removing, clearing.

use super::Win;
use crate::model::history::Span;
use crate::model::page::Page;

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn count(win: &Win) -> usize {
    win.shared(|s| s.history.visits().len())
}

fn first_visit(win: &Win) -> (u64, String) {
    win.shared(|b| {
        let visit = &b.history.visits()[0];
        (visit.id, visit.entry.address.clone())
    })
}

#[test]
fn the_visits_stand_under_the_names_of_their_days() {
    let mut win = Win::shot("history");
    for day in [
        "day-2026-12-21",
        "day-2026-12-20",
        "day-2026-12-19",
        "day-2026-12-18",
        "day-2026-12-17",
    ] {
        assert!(win.shown(day), "{day}");
    }
    let (id, _) = first_visit(&win);
    assert!(win.shown(Box::leak(format!("history-row-{id}").into_boxed_str())));
    let heading = win.bounds("day-2026-12-21");
    let row = win.bounds(Box::leak(format!("history-row-{id}").into_boxed_str()));
    assert!(row.top() > heading.bottom());
    assert_eq!(row.size.height, gpui_kit::px(48.));
}

#[test]
fn a_press_on_a_row_opens_the_page_in_the_same_tab() {
    let mut win = Win::shot("history");
    let (id, address) = first_visit(&win);
    win.press_named(&format!("history-row-{id}"));
    assert_eq!(win.tab_count(), 6);
    assert_eq!(win.address(), Some(address));
    assert_eq!(win.page(), Page::Loading);
    win.press("back");
    assert!(win.shown("history-page"), "back returns to the history");
}

#[test]
fn a_press_with_ctrl_opens_the_page_in_a_new_tab() {
    let mut win = Win::shot("history");
    let (id, address) = first_visit(&win);
    let row: &'static str = Box::leak(format!("history-row-{id}").into_boxed_str());
    win.press_with(row, super::main_modifiers());
    assert_eq!(win.tab_count(), 7);
    assert_eq!(win.address(), Some(address));
    win.keys(&super::main_key("2"));
    assert!(win.shown("history-page"), "the history stays where it was");
}

#[test]
fn the_button_under_the_pointer_removes_one_visit() {
    let mut win = Win::shot("history");
    let before = count(&win);
    let (id, _) = first_visit(&win);
    win.hover(named(format!("history-row-{id}")));
    win.press_named(&format!("history-remove-{id}"));
    assert_eq!(count(&win), before - 1);
    assert_eq!(win.tab_count(), 6, "the row is not pressed with it");
    assert!(win.shared(|s| s.history.visits().iter().all(|visit| visit.id != id)));
}

#[test]
fn the_search_filters_by_title_and_address_and_keeps_the_days() {
    let mut win = Win::shot("history");
    win.press("history-search");
    win.type_text("astro");
    assert!(win.shown("day-2026-12-20"));
    assert!(win.shown("day-2026-12-18"));
    assert!(!win.shown("day-2026-12-21"));
    assert!(!win.shown("day-2026-12-19"));
    let found = win.shared(|b| {
        b.history
            .days("astro")
            .iter()
            .map(|d| d.visits.len())
            .sum::<usize>()
    });
    assert_eq!(found, 5);
    win.type_text(" laser");
    let found = win.shared(|b| {
        b.history
            .days("astro laser")
            .iter()
            .map(|d| d.visits.len())
            .sum::<usize>()
    });
    assert_eq!(found, 2);
    assert!(win.shown("day-2026-12-20") && win.shown("day-2026-12-18"));
}

#[test]
fn a_search_that_finds_nothing_says_so_and_a_button_clears_it() {
    let mut win = Win::shot("history-nothing-found");
    assert!(win.shown("history-nothing-found"));
    assert!(!win.shown("day-2026-12-21"));
    win.press("history-clear-search");
    assert!(!win.shown("history-nothing-found"));
    assert!(win.shown("day-2026-12-21"));
    let typed = win.update(|b, _, cx| b.own.history_search.read(cx).value().to_string());
    assert_eq!(typed, "");
}

#[test]
fn a_profile_without_history_says_so_and_has_nothing_to_clear() {
    let mut win = Win::shot("history-empty");
    assert!(win.shown("history-empty"));
    assert!(!win.shown("day-2026-12-21"));
    win.press("history-clear");
    assert!(
        !win.shown("dialog"),
        "nothing to clear: the button does nothing"
    );
}

#[test]
fn a_page_visited_now_enters_the_list_under_today() {
    let mut win = Win::shot("browsing");
    win.open_address("https://new.example/page");
    win.wait(1200);
    win.keys(&super::main_key("h"));
    let (id, address) = first_visit(&win);
    assert_eq!(address, "https://new.example/page");
    assert!(win.shown(Box::leak(format!("history-row-{id}").into_boxed_str())));
}

#[test]
fn clear_history_asks_how_far_back_with_the_last_hour_chosen() {
    let mut win = Win::shot("history");
    win.press("history-clear");
    assert!(win.shown("dialog"));
    for span in Span::ALL {
        assert!(win.shown(Box::leak(
            format!("clear-span-{}", span.id()).into_boxed_str()
        )));
    }
    assert_eq!(
        win.read(|b| b.dialog.clone()),
        Some(crate::ui::Dialog::ClearHistory(Span::LastHour))
    );
}

#[test]
fn each_choice_clears_what_it_names_and_nothing_else() {
    for (span, cleared) in [
        (Span::LastHour, 4),
        (Span::Today, 9),
        (Span::LastWeek, 40),
        (Span::Everything, 40),
    ] {
        let mut win = Win::shot("history");
        let before = count(&win);
        win.press("history-clear");
        win.press_named(&format!("clear-span-{}", span.id()));
        assert_eq!(
            win.read(|b| b.dialog.clone()),
            Some(crate::ui::Dialog::ClearHistory(span))
        );
        win.press("dialog-accept");
        assert!(!win.shown("dialog"));
        assert_eq!(count(&win), before - cleared, "{span:?}");
    }
}

#[test]
fn cancel_and_escape_close_the_dialog_and_clear_nothing() {
    let mut win = Win::shot("history");
    let before = count(&win);
    win.press("history-clear");
    win.press("dialog-cancel");
    assert!(!win.shown("dialog"));
    win.press("history-clear");
    win.keys("escape");
    assert!(!win.shown("dialog"));
    assert_eq!(count(&win), before);
}

#[test]
fn enter_presses_the_main_button_of_the_dialog() {
    let mut win = Win::shot("history-clear");
    let before = count(&win);
    win.keys("enter");
    assert!(!win.shown("dialog"));
    assert!(count(&win) < before);
}

#[test]
fn every_day_but_the_first_has_24_px_above_its_name_and_the_first_8() {
    for scenario in ["history", "downloads"] {
        let mut win = Win::shot(scenario);
        let today = win.shared(|s| s.clock.today());
        let shown: Vec<&'static str> = (0..6)
            .map(|offset| today.checked_sub(jiff::ToSpan::days(offset)).unwrap())
            .map(|day| named(format!("day-{day}")))
            .filter(|day| win.shown(day))
            .collect();
        assert!(shown.len() >= 2, "{scenario}");
        let first = win.bounds(shown[0]);
        let second = win.bounds(shown[1]);
        assert_eq!(
            second.size.height - first.size.height,
            gpui_kit::px(16.),
            "{scenario}"
        );
    }
}
