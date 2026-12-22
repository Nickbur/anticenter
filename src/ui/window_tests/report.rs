//! "Report a broken page" (AC47): the dialog shows what would leave the
//! computer, and only the person sends it, from a new tab on GitHub.

use super::Win;
use crate::model::report::issue_address;
use crate::ui::command::Command;
use crate::ui::dialog::Dialog;

fn run(win: &mut Win, command: Command) {
    win.update(|browser, window, cx| browser.run(command, window, cx));
    win.settle();
}

#[test]
fn the_lock_leads_to_a_report_that_opens_an_issue_in_a_new_tab() {
    let mut win = Win::scenario("browsing");
    let page = win.address().expect("a site in front");
    let tabs = win.tab_count();
    win.press("connection");
    win.press("site-info-report");
    assert!(win.read(|b| matches!(b.dialog, Some(Dialog::Report))));
    assert!(win.shown("report-address"));
    assert!(win.shown("dialog-cancel"));
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert_eq!(win.tab_count(), tabs + 1);
    assert_eq!(win.address(), Some(issue_address(&page)));
}

#[test]
fn a_report_that_is_cancelled_sends_nothing_and_opens_nothing() {
    let mut win = Win::scenario("browsing");
    let tabs = win.tab_count();
    run(&mut win, Command::ReportPage);
    win.press("dialog-cancel");
    assert!(!win.shown("dialog"));
    assert_eq!(win.tab_count(), tabs);
}

#[test]
fn a_tab_without_a_site_has_nothing_to_report() {
    let mut win = Win::scenario("new-tab");
    let tabs = win.tab_count();
    run(&mut win, Command::ReportPage);
    assert!(win.shown("dialog"));
    assert!(!win.shown("report-address"));
    assert!(!win.shown("dialog-cancel"), "it only tells");
    win.press("dialog-accept");
    assert!(!win.shown("dialog"));
    assert_eq!(win.tab_count(), tabs);
}

#[test]
fn the_menu_of_the_window_has_the_report() {
    let mut win = Win::scenario("browsing");
    win.press("menu");
    win.press("menu-report-page");
    assert!(win.read(|b| matches!(b.dialog, Some(Dialog::Report))));
}
