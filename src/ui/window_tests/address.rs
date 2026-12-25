//! The address field and the list under it.

use super::{Win, main_key};
use crate::model::page::Page;
use crate::model::suggest::Kind;
use crate::ui::address::connection;
use crate::ui::relief::EDGE;
use gpui_kit::Focusable as _;

fn rows(win: &Win) -> Vec<(Kind, String)> {
    win.read(|b| {
        b.list
            .as_ref()
            .map(|list| {
                list.rows
                    .iter()
                    .map(|r| (r.kind, r.title.clone()))
                    .collect()
            })
            .unwrap_or_default()
    })
}

fn chosen(win: &Win) -> Option<usize> {
    win.read(|b| b.list.as_ref().map(|list| list.chosen))
}

fn field_text(win: &Win) -> String {
    win.browser
        .read_with(&win.cx, |b, cx| b.address.read(cx).value().to_string())
}

#[test]
fn the_scenario_types_into_the_field_and_the_list_opens_under_it() {
    let mut win = Win::scenario("typing");
    assert!(win.shown("suggestions"));
    let found = rows(&win);
    assert_eq!(found[0], (Kind::Search, "har".to_string()));
    assert!(found.iter().any(|(_, title)| title.contains("Harbor")));
    assert!(found.len() <= 7);
    let field = win.bounds("address");
    let list = win.bounds("suggestions");
    assert_eq!(list.left(), field.left());
    assert_eq!(list.size.width, field.size.width);
    assert!(list.top() >= field.bottom());
}

#[test]
fn typing_opens_the_list_and_enter_opens_the_chosen_row() {
    let mut win = Win::scenario("browsing");
    let tabs = win.tab_count();
    win.keys(&main_key("l"));
    assert!(!win.shown("suggestions"));
    win.type_text("ledger");
    let found = rows(&win);
    assert_eq!(found[0].0, Kind::Search);
    // The ledger is open in a tab already: the list offers that tab.
    assert!(matches!(found[1].0, Kind::Tab(_)));
    assert!(win.shown("suggestion-switch-1"));
    assert_eq!(chosen(&win), Some(0));
    win.keys("down");
    assert_eq!(chosen(&win), Some(1));
    win.keys("enter");
    assert!(!win.shown("suggestions"));
    assert_eq!(
        win.address().as_deref(),
        Some("https://docs.harbor.example/first-ledger")
    );
    assert_eq!(win.page(), Page::Picture("demo/harbor-docs.png"));
    assert_eq!(win.tab_count(), tabs);
    // A page that is only remembered loads in the tab in front.
    win.keys(&main_key("l"));
    win.type_text("sourdough");
    let remembered = win.read(|b| b.list.as_ref().map(|list| list.rows[1].clone()));
    let remembered = remembered.expect("a list");
    assert!(matches!(remembered.kind, Kind::Bookmark | Kind::Visited));
    win.keys("down");
    win.keys("enter");
    assert_eq!(win.address(), Some(remembered.address));
    assert_eq!(win.page(), Page::Loading);
}

#[test]
fn a_press_on_an_open_tab_in_the_list_switches_to_it() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("l"));
    win.type_text("telescope");
    let found = rows(&win);
    let at = found
        .iter()
        .position(|(kind, _)| matches!(kind, Kind::Tab(_)))
        .expect("the old forum is open in a tab");
    let wanted = match found[at].0 {
        Kind::Tab(id) => id,
        _ => unreachable!(),
    };
    win.press_named(&format!("suggestion-{at}"));
    assert_eq!(win.read(|b| b.tabs.active().id), wanted);
    assert!(!win.shown("suggestions"));
}

#[test]
fn the_tab_in_front_is_not_offered_and_matches_can_be_turned_off() {
    let mut win = Win::scenario("browsing");
    let front = win.read(|b| b.tabs.active().id);
    win.keys(&main_key("l"));
    win.type_text("night-sky");
    assert!(!rows(&win).iter().any(|(kind, _)| *kind == Kind::Tab(front)));
    win.change(|store| store.settings.show_matches = false);
    win.keys(&main_key("l"));
    win.type_text("ledger");
    assert_eq!(rows(&win).len(), 1, "the first row alone");
}

#[test]
fn enter_on_the_first_row_searches_or_goes_to_the_address() {
    let mut win = Win::scenario("fresh");
    assert!(win.shown("new-tab-search"));
    win.keys(&main_key("l"));
    win.type_text("rust lifetimes");
    win.keys("enter");
    assert_eq!(
        win.address().as_deref(),
        Some("https://duckduckgo.com/?q=rust%20lifetimes")
    );
    win.wait(1200);
    assert_eq!(win.page(), Page::NoPicture);
    win.keys(&main_key("l"));
    win.type_text("balcony.example");
    win.keys("enter");
    assert_eq!(win.address().as_deref(), Some("https://balcony.example"));
}

#[test]
fn up_and_down_wrap_around_the_rows() {
    let mut win = Win::scenario("typing");
    let count = rows(&win).len();
    win.keys("up");
    assert_eq!(chosen(&win), Some(count - 1));
    win.keys("down");
    assert_eq!(chosen(&win), Some(0));
}

#[test]
fn a_click_on_a_row_opens_it() {
    let mut win = Win::scenario("typing");
    win.press("suggestion-1");
    assert!(!win.shown("suggestions"));
    assert!(win.address().unwrap().contains("harbor"));
}

#[test]
fn escape_closes_the_list_and_then_restores_the_address() {
    let mut win = Win::scenario("browsing");
    win.keys(&main_key("l"));
    win.type_text("harbor");
    assert!(win.shown("suggestions"));
    win.keys("escape");
    assert!(!win.shown("suggestions"));
    assert_eq!(field_text(&win), "harbor");
    win.keys("escape");
    assert_eq!(field_text(&win), "https://night-sky.example/anticenter");
    assert!(!win.shown("suggestions"));
}

#[test]
fn losing_the_focus_closes_the_list() {
    let mut win = Win::scenario("typing");
    assert!(win.shown("suggestions"));
    win.press("sheet");
    assert!(!win.shown("suggestions"));
}

#[test]
fn a_new_tab_puts_the_caret_into_the_address_field() {
    let mut win = Win::scenario("browsing");
    win.press("new-tab");
    assert!(win.shown("address"));
    win.type_text("night");
    assert!(win.shown("suggestions"));
    assert_eq!(field_text(&win), "night");
}

#[test]
fn the_field_of_the_new_tab_page_searches_too() {
    let mut win = Win::scenario("new-tab");
    win.press("new-tab-search");
    win.type_text("telescope");
    win.keys("enter");
    assert_eq!(
        win.address().as_deref(),
        Some("https://duckduckgo.com/?q=telescope")
    );
}

#[test]
fn the_icon_tells_the_connection() {
    let mut win = Win::scenario("browsing");
    let icon = |win: &Win| win.read(|b| connection(b.tabs.active()));
    assert_eq!(icon(&win), ("lock", false));
    win.press("tab-4");
    assert_eq!(icon(&win), ("warning", true));
    win.press("new-tab");
    assert_eq!(icon(&win), ("search", false));
    let mut win = Win::scenario("certificate");
    assert_eq!(win.read(|b| connection(b.tabs.active())), ("warning", true));
    win.press("tab-0");
    assert_eq!(win.read(|b| connection(b.tabs.active())), ("lock", false));
    // A site never reached has no connection to show: the mark of its page.
    for (scenario, mark) in [("not-found", "search"), ("offline", "offline")] {
        let win = Win::scenario(scenario);
        assert_eq!(
            win.read(|b| connection(b.tabs.active())),
            (mark, false),
            "{scenario}"
        );
    }
}

#[test]
fn typed_text_shows_the_magnifier_and_the_focus_alone_keeps_the_lock() {
    let mut win = Win::scenario("browsing");
    assert!(win.shown("connection-lock"));
    win.press("address");
    assert!(
        win.shown("connection-lock"),
        "the address is still in the field"
    );
    win.type_text("har");
    assert!(win.shown("connection-search"));
    assert!(!win.shown("connection-lock"));
    win.press("connection");
    assert!(
        !win.shown("site-info"),
        "typed text has no site to tell about"
    );
}

#[test]
fn the_lock_the_address_and_the_marks_stand_one_edge_under_the_middle_of_the_field() {
    // The shade of the cut over the field moves its middle down for the eye.
    for scenario in ["zoom", "new-tab"] {
        let mut win = Win::scenario(scenario);
        let middle = win.bounds("address").center().y + EDGE;
        for part in [
            "connection",
            "address-text",
            "zoom-chip",
            "star",
            "blocking",
        ] {
            if win.shown(part) {
                assert_eq!(win.bounds(part).center().y, middle, "{scenario}: {part}");
            }
        }
    }
}

#[test]
fn the_address_does_not_move_when_the_field_takes_the_focus() {
    // On a screen of one pixel to a point the layout is rounded to whole
    // pixels, and a line that starts between two of them moves when rounded.
    for scale in [1., 2.] {
        let mut win = Win::scenario("browsing");
        win.cx.simulate_scale_factor_change(scale);
        win.settle();
        let before = win.bounds("address-text");
        win.press("address-text");
        assert!(!win.shown("address-text"), "the input took its place");
        let after = win.browser.read_with(&win.cx, |b, cx| {
            let line = b.address.read(cx).text_bounds();
            line.expect("the input is drawn")
        });
        assert_eq!(after.origin, before.origin, "at {scale}x");
        assert_eq!(after.size.height, before.size.height, "at {scale}x");
    }
}

#[test]
fn a_window_on_a_new_tab_starts_with_the_caret_in_the_address() {
    for (mut win, focused) in [(Win::fresh(), true), (Win::scenario("browsing"), false)] {
        let has_caret = win.update(|browser, window, cx| {
            browser.address.read(cx).focus_handle(cx).is_focused(window)
        });
        assert_eq!(has_caret, focused);
    }
}
