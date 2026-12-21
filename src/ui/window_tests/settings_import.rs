//! The import section: the choice, the run and what it reports.

use super::Win;
use crate::demo;
use crate::launch::Launch;
use crate::model::import::Stage;
use crate::model::own::OwnPage;
use crate::model::sections::Section;

fn named(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn run_to_the_end(win: &mut Win) -> usize {
    let mut ticks = 0;
    while win.read(|b| b.import.is_running()) {
        win.wait(50);
        ticks += 1;
        assert!(ticks < 200, "the import never ends");
    }
    ticks
}

#[test]
fn the_import_runs_to_its_end_with_a_bar_and_then_says_what_it_took() {
    let mut win = Win::scenario("settings-import");
    assert!(!win.shown("import-progress"));
    win.press("import-start");
    assert!(win.shown("import-progress"));
    assert!(!win.shown("import-start"));
    win.wait(50);
    let bar = win.bounds("import-bar");
    assert!(bar.size.width > gpui_kit::px(0.));
    let ticks = run_to_the_end(&mut win);
    assert!(ticks >= 30);
    assert!(!win.shown("import-progress"));
    assert!(win.shown("import-summary"));
    assert!(win.shown("import-problem-0"));
    assert!(!win.shown("import-problem-1"));
    assert!(win.read(|b| b.import_clock.is_none()));
    let Stage::Done(report) = win.read(|b| b.import.stage.clone()) else {
        panic!("it is done");
    };
    assert_eq!(
        report.summary(),
        "Imported 214 bookmarks, 95 passwords and 12,480 pages of history"
    );
}

#[test]
fn the_picture_of_the_import_stands_at_61_of_96() {
    let mut win = Win::shot("settings-importing");
    let text = win.read(|b| match &b.import.stage {
        Stage::Running(run) => run.text(),
        other => panic!("{other:?}"),
    });
    assert_eq!(text, "Importing passwords: 61 of 96");
    win.wait(500);
    let again = win.read(|b| match &b.import.stage {
        Stage::Running(run) => run.text(),
        other => panic!("{other:?}"),
    });
    assert_eq!(again, text, "a picture does not move");
}

#[test]
fn one_browser_is_chosen_and_the_kinds_are_ticked() {
    let mut win = Win::scenario("settings-import");
    for at in 0..4 {
        assert!(win.shown(named(format!("import-source-{at}"))));
    }
    win.press("import-source-2");
    win.press("import-check-passwords");
    win.press("import-start");
    run_to_the_end(&mut win);
    let Stage::Done(report) = win.read(|b| b.import.stage.clone()) else {
        panic!("it is done");
    };
    assert_eq!(
        report.summary(),
        "Imported 27 bookmarks and 3,904 pages of history"
    );
    assert!(!win.shown("import-problem-0"));
}

#[test]
fn nothing_ticked_leaves_the_button_dimmed_and_dead() {
    let mut win = Win::scenario("settings-import");
    for kind in ["bookmarks", "passwords", "history"] {
        win.press_named(&format!("import-check-{kind}"));
    }
    win.press("import-start");
    assert!(!win.read(|b| b.import.is_running()));
    assert!(!win.shown("import-progress"));
}

#[test]
fn a_computer_with_no_other_browser_says_so_and_still_has_the_files() {
    let mut profile = demo::profile();
    profile.browsers.clear();
    profile
        .tabs
        .open(Some(OwnPage::Settings(Section::Import).address()));
    let mut win = Win::open(Launch {
        profile,
        dark: None,
        after: None,
        frozen: false,
    });
    assert!(win.shown("import-none"));
    assert!(!win.shown("import-start"));
    assert!(win.shown("import-bookmarks-file"));
    assert!(win.shown("import-passwords-file"));
}

#[test]
fn leaving_the_page_does_not_stop_the_import() {
    let mut win = Win::scenario("settings-import");
    win.press("import-start");
    win.press("settings-section-about");
    run_to_the_end(&mut win);
    win.press("settings-section-import");
    assert!(win.shown("import-summary"));
}
