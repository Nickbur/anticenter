//! Sound in a tab (AC48): a tab that plays shows it, a press silences it and
//! lets it be heard again, and a tab that plays does not go to sleep.

use super::Win;
use crate::model::tabs::Sound;

fn sound_of(win: &Win, at: usize) -> Sound {
    win.read(|b| b.tabs.list()[at].sound())
}

#[test]
fn a_press_on_the_mark_silences_the_tab_and_a_second_lets_it_be_heard() {
    let mut win = Win::scenario("sound");
    let front = win.read(|b| b.tabs.active().id);
    assert_eq!(sound_of(&win, 0), Sound::Playing);
    assert!(win.shown("tab-sound-0"));
    assert!(!win.shown("tab-sound-1"), "a silent tab has no mark");
    win.press("tab-sound-0");
    assert_eq!(sound_of(&win, 0), Sound::Muted);
    win.press("tab-sound-0");
    assert_eq!(sound_of(&win, 0), Sound::Playing);
    // A silenced tab in the background: its mark does not bring it forward.
    assert_eq!(sound_of(&win, 4), Sound::Muted);
    win.press("tab-sound-4");
    assert_eq!(sound_of(&win, 4), Sound::Playing);
    assert_eq!(win.read(|b| b.tabs.active().id), front);
}

#[test]
fn the_menu_of_a_tab_mutes_it_and_has_nothing_for_a_silent_one() {
    let mut win = Win::scenario("sound");
    let id = win.read(|b| b.tabs.list()[0].id);
    win.update(|b, _, cx| {
        b.over_at = gpui_kit::point(gpui_kit::px(40.), gpui_kit::px(80.));
        b.over = Some(crate::ui::over::Over::Tab(id));
        cx.notify();
    });
    win.settle();
    win.press("tab-mute");
    assert_eq!(sound_of(&win, 0), Sound::Muted);
    win.update(|b, _, cx| {
        b.over = Some(crate::ui::over::Over::Tab(id));
        cx.notify();
    });
    win.settle();
    assert!(win.shown("tab-unmute"));
    let silent = win.read(|b| b.tabs.list()[1].id);
    win.update(|b, _, cx| {
        b.over = Some(crate::ui::over::Over::Tab(silent));
        cx.notify();
    });
    win.settle();
    assert!(!win.shown("tab-mute") && !win.shown("tab-unmute"));
}

#[test]
fn a_tab_that_plays_stays_awake() {
    let mut win = Win::scenario("browsing");
    let ledger = win.read(|b| b.tabs.list()[1].id);
    assert_ne!(win.read(|b| b.tabs.active().id), ledger);
    assert!(win.read(|b| b.can_be_put_to_sleep(ledger)));
    win.update(|b, _, _| {
        if let Some(tab) = b.tabs.get_mut(ledger) {
            tab.audible = true;
        }
    });
    assert!(!win.read(|b| b.can_be_put_to_sleep(ledger)));
}
