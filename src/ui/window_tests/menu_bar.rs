//! The commands in the menu bar, as on macOS (AC42): the window has no menu
//! button, a newer version shows in the toolbar, and a command of the menu bar
//! reaches a browser window from wherever it comes.

use super::{Win, screens::open_window};
use crate::model::own::OwnPage;
use crate::model::page::Page;
use crate::model::sections::Section;
use crate::model::updates::Updates;
use crate::ui::command::{Command, Run};
use crate::ui::dialog::Dialog;
use crate::ui::store::Store;
use crate::ui::{bind_keys, menus, tab_column, theme, toolbar, windows};
use gpui_kit::{TestAppContext, px};
use std::cell::Cell;
use std::rc::Rc;

#[test]
fn the_corner_holds_only_the_buttons_of_the_window() {
    let mut win = Win::with_menu_bar("browsing");
    assert!(!win.shown("menu"));
    assert!(win.shown("drag-column"));
    win.press("fold-column");
    assert!(!win.shown("menu"));
    // The toolbar of a folded column begins after the buttons of the window.
    let left = win.update(|_, window, _| toolbar::controls_left(window));
    let back = win.bounds("back").left();
    assert!(back >= px(left.max(tab_column::DISCS)), "{back:?}");
}

#[test]
fn the_window_has_no_menu_to_open() {
    let mut win = Win::with_menu_bar("menu");
    assert!(win.read(|b| b.over.is_none()));
    assert!(!win.shown("menu-popover"));
}

#[test]
fn a_version_that_is_here_restarts_the_browser_from_the_toolbar() {
    let mut win = Win::with_menu_bar("browsing");
    assert!(!win.shown("update-button"));
    win.change(|store| store.updates = Updates::Ready("0.2.0".into()));
    win.settle();
    assert!(!win.shown("update-mark"), "no menu button to carry the dot");
    win.press("update-button");
    assert!(win.read(|b| matches!(b.dialog, Some(Dialog::Restart))));
}

#[test]
fn a_version_that_is_out_leads_to_about() {
    let mut win = Win::with_menu_bar("browsing");
    win.change(|store| store.updates = Updates::Found("0.2.0".into()));
    win.settle();
    win.press("update-button");
    assert_eq!(win.page(), Page::Own(OwnPage::Settings(Section::About)));
    assert!(win.shown("about-version"));
    // While it is on its way there is nothing to press.
    win.change(|store| store.updates = Updates::Loading("0.2.0".into(), 40));
    win.settle();
    assert!(!win.shown("update-button"));
}

#[test]
fn with_the_menu_in_the_window_the_dot_stays_on_its_button() {
    let mut win = Win::scenario("browsing");
    win.change(|store| store.updates = Updates::Ready("0.2.0".into()));
    win.settle();
    assert!(win.shown("update-mark"));
    assert!(!win.shown("update-button"));
}

#[test]
fn a_command_from_the_bookmarks_window_reaches_the_browser_used_last() {
    let mut win = Win::with_menu_bar("browsing");
    win.update(|browser, _, cx| windows::used(browser.number, cx));
    let mut marks = win.bookmarks();
    let windows_before = win.window_count();
    marks.cx.dispatch_action(Run(Command::History));
    win.settle();
    assert_eq!(win.page(), Page::Own(OwnPage::History));
    assert_eq!(win.window_count(), windows_before);
}

/// A program with the menu bar and no browser window, as after the last one
/// closed while the bookmarks stay open.
fn without_a_browser() -> TestAppContext {
    let app = TestAppContext::single();
    app.update(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx, Some(true));
        bind_keys(cx);
        menus::install(cx);
        Store::install(crate::demo::profile().split().1, true, cx);
    });
    app
}

fn pages(app: &TestAppContext) -> Vec<Page> {
    app.update(|cx| {
        windows::browsers(cx)
            .iter()
            .map(|(_, browser)| browser.read(cx).tabs.active().page)
            .collect()
    })
}

#[test]
fn with_no_browser_window_a_command_opens_one_and_runs_in_it() {
    let app = without_a_browser();
    app.update(|cx| windows::run_elsewhere(Command::NewTab, cx));
    app.run_until_parked();
    assert_eq!(pages(&app).len(), 1);
    let app = without_a_browser();
    app.update(|cx| windows::run_elsewhere(Command::Downloads, cx));
    app.run_until_parked();
    assert_eq!(pages(&app), [Page::Own(OwnPage::Downloads)]);
}

#[test]
fn windows_and_quitting_need_no_browser_window() {
    let app = without_a_browser();
    app.update(|cx| {
        windows::run_elsewhere(Command::NewWindow, cx);
        windows::run_elsewhere(Command::NewPrivateWindow, cx);
    });
    app.run_until_parked();
    let private = app.update(|cx| {
        windows::browsers(cx)
            .iter()
            .map(|(_, browser)| browser.read(cx).private)
            .collect::<Vec<_>>()
    });
    assert_eq!(private, [false, true]);
    app.update(|cx| windows::run_elsewhere(Command::Bookmarks, cx));
    app.run_until_parked();
    assert!(app.update(|cx| windows::bookmarks_view(cx).is_some()));
    // The test platform ends nothing: what is left to see is that the place
    // of the windows was written on the way out.
    app.update(|cx| windows::run_elsewhere(Command::Quit, cx));
}

#[test]
fn the_menu_bar_acts_on_the_window_in_front_from_inside_its_update() {
    let app = without_a_browser();
    let store = app.update(|cx| Store::current(cx).expect("a store"));
    let (_, mut cx) = open_window(&app, crate::demo::profile().split().0, store, false);
    cx.update(|window, _| window.activate_window());
    // A command of the menu bar comes while the window in front is being
    // updated; Minimize once did nothing there.
    let seen = Rc::new(Cell::new(None));
    let into = seen.clone();
    cx.update(|_, cx| {
        menus::in_front(cx, move |window| into.set(Some(window.viewport_size())));
    });
    cx.run_until_parked();
    assert!(seen.get().is_some());
}
