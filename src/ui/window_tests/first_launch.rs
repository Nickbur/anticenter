//! The first launch: the choice of the search engine, the import, and the
//! window that turns into the usual one.

use super::Win;
use crate::model::settings::SearchEngine;
use crate::ui::first_launch::Step;
use gpui_kit::{Focusable as _, px};

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn engine_row(engine: SearchEngine) -> &'static str {
    named(format!("first-engine-{}", engine.id()))
}

fn step(win: &Win) -> Option<Step> {
    win.read(|b| b.first.as_ref().map(|first| first.step))
}

fn chosen(win: &Win) -> Option<SearchEngine> {
    win.read(|b| b.first.as_ref().and_then(|first| first.chosen))
}

#[test]
fn an_empty_profile_has_no_engine_and_starts_the_first_launch() {
    assert_eq!(
        crate::model::profile::Profile::empty().settings.engine,
        None
    );
    let win = Win::shot("first-launch");
    assert_eq!(step(&win), Some(Step::Engine));
    assert_eq!(win.shared(|s| s.settings.engine), None);
}

#[test]
fn the_sheet_covers_the_window_and_leaves_the_window_buttons() {
    let mut win = Win::shot("first-launch");
    assert!(win.shown("first-launch"));
    for gone in ["new-tab", "tabs", "back", "address", "sheet", "menu"] {
        assert!(!win.shown(gone), "{gone}");
    }
    if !cfg!(target_os = "macos") {
        for button in ["window-minimize", "window-maximize", "window-close"] {
            assert!(win.shown(button), "{button}");
        }
        let sheet = win.bounds("first-launch");
        let close = win.bounds("window-close");
        assert!(
            sheet.top() >= close.bottom(),
            "the sheet stands under the buttons"
        );
    }
}

#[test]
fn five_rows_of_48_none_chosen_and_continue_waits() {
    let mut win = Win::shot("first-launch");
    assert_eq!(chosen(&win), None);
    for engine in SearchEngine::ALL {
        assert_eq!(
            win.bounds(engine_row(engine)).size.height,
            px(48.),
            "{engine:?}"
        );
    }
    assert!(win.shown("first-hint"));
    win.press("first-continue");
    assert_eq!(step(&win), Some(Step::Engine), "nothing is chosen yet");
    assert_eq!(win.shared(|s| s.settings.engine), None);
}

#[test]
fn the_order_is_random_per_launch_and_stays_through_it() {
    let mut win = Win::shot("first-launch");
    let order = win.read(|b| b.first.as_ref().unwrap().order());
    assert_eq!(
        order,
        SearchEngine::shuffled(11),
        "the pictures show a fixed order"
    );
    let mut sorted = order.map(SearchEngine::id);
    sorted.sort_unstable();
    assert_eq!(sorted.len(), 5);
    let tops = |win: &mut Win| order.map(|engine| win.bounds(engine_row(engine)).top());
    let before = tops(&mut win);
    assert!(
        before.windows(2).all(|pair| pair[0] < pair[1]),
        "listed in that order"
    );
    win.press(engine_row(order[2]));
    win.wait(500);
    assert_eq!(tops(&mut win), before);
    assert_eq!(win.read(|b| b.first.as_ref().unwrap().order()), order);
}

#[test]
fn the_pointer_chooses_one_and_continue_keeps_it() {
    let mut win = Win::shot("first-launch");
    win.press(engine_row(SearchEngine::BraveSearch));
    assert_eq!(chosen(&win), Some(SearchEngine::BraveSearch));
    assert!(!win.shown("first-hint"));
    win.press(engine_row(SearchEngine::Bing));
    assert_eq!(chosen(&win), Some(SearchEngine::Bing), "one at a time");
    win.press("first-continue");
    assert_eq!(step(&win), Some(Step::Import));
    assert_eq!(win.shared(|s| s.settings.engine), Some(SearchEngine::Bing));
    assert!(win.shown("first-skip") && win.shown("import-none"));
}

#[test]
fn the_keys_choose_and_enter_continues() {
    let mut win = Win::shot("first-launch");
    let order = win.read(|b| b.first.as_ref().unwrap().order());
    win.keys("enter");
    assert_eq!(
        step(&win),
        Some(Step::Engine),
        "enter with nothing chosen does nothing"
    );
    win.keys("down");
    assert_eq!(chosen(&win), Some(order[0]));
    win.keys("down down");
    assert_eq!(chosen(&win), Some(order[2]));
    win.keys("up");
    assert_eq!(chosen(&win), Some(order[1]));
    win.keys("up up up");
    assert_eq!(chosen(&win), Some(order[0]), "the first is the end");
    win.keys("enter");
    assert_eq!(step(&win), Some(Step::Import));
    assert_eq!(win.shared(|s| s.settings.engine), Some(order[0]));
}

#[test]
fn skipping_turns_the_window_into_the_usual_one_with_a_new_tab() {
    let mut win = Win::shot("first-launch");
    win.press(engine_row(SearchEngine::Google));
    win.press("first-continue");
    win.press("first-skip");
    assert_eq!(step(&win), None);
    assert!(win.shown("new-tab") && win.shown("sheet") && win.shown("new-tab-search"));
    assert_eq!(win.tab_count(), 1);
    assert!(win.read(|b| b.tabs.active().address.is_none()));
    assert!(win.update(|b, window, cx| b.address.read(cx).focus_handle(cx).is_focused(window)));
    // The engine chosen is the one the address field searches with.
    win.type_text("rust lifetimes");
    win.keys("enter");
    assert_eq!(
        win.address().as_deref(),
        Some("https://www.google.com/search?q=rust%20lifetimes")
    );
}

#[test]
fn escape_skips_the_import() {
    let mut win = Win::shot("first-launch");
    win.keys("escape");
    assert_eq!(
        step(&win),
        Some(Step::Engine),
        "there is nothing to skip yet"
    );
    win.keys("down enter escape");
    assert_eq!(step(&win), None);
    assert!(win.shown("new-tab-search"));
}

#[test]
fn the_import_runs_and_continue_ends_the_first_launch() {
    let mut win = Win::scenario("first-launch-import");
    assert_eq!(step(&win), Some(Step::Import));
    assert_eq!(
        win.shared(|s| s.settings.engine),
        Some(SearchEngine::BraveSearch)
    );
    for shown in [
        "import-source-0",
        "import-check-bookmarks",
        "first-skip",
        "import-start",
    ] {
        assert!(win.shown(shown), "{shown}");
    }
    win.press("import-start");
    assert!(win.shown("import-progress"));
    assert!(!win.shown("first-skip"), "the bar is shown while it runs");
    win.wait(30_000);
    assert!(win.shown("import-result"));
    assert!(win.shown("first-continue") && !win.shown("import-start"));
    win.press("first-continue");
    assert_eq!(step(&win), None);
    assert!(win.shown("new-tab-search"));
}

#[test]
fn enter_on_the_second_step_starts_the_import() {
    let mut win = Win::scenario("first-launch-import");
    win.keys("enter");
    assert!(win.shown("import-progress"));
    win.wait(30_000);
    win.keys("enter");
    assert_eq!(step(&win), None);
}

#[test]
fn the_keys_of_a_usual_window_do_nothing_during_the_first_launch() {
    let mut win = Win::shot("first-launch");
    win.keys(&super::main_key("t"));
    win.keys(&super::main_key("n"));
    win.wait(100);
    assert_eq!(win.tab_count(), 1);
    assert_eq!(win.window_count(), 1);
    assert_eq!(step(&win), Some(Step::Engine));
}

#[test]
fn a_private_window_never_starts_the_first_launch() {
    let mut win = Win::shot("browsing");
    let private = win.other(true);
    assert!(private.read(|b| b.first.is_none()));
}
