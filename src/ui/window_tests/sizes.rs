//! Every scenario at the three sizes of a window: the parts of the toolbar do
//! not overlap, what opens over the page stays in the window, and the buttons
//! of the rows stay in the sheet.

use super::{Win, main_key};
use crate::scenario;
use crate::ui::{GAP, status_bar, windows};
use gpui_kit::{
    Bounds, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, ScrollDelta, ScrollEvent,
    TouchPhase, VisualTestContext, point, px, size,
};
use std::sync::OnceLock;

/// The sizes a window can have: the standard one, and the two small ones.
const SIZES: [(f32, f32); 3] = [(1280., 820.), (720., 480.), (640., 420.)];
/// A popover keeps this far from the edges of the window.
const MARGIN: f32 = 8.;
/// A dialog is at most as high as the window less this much.
const DIALOG_ROOM: f32 = 32.;

const TOOLBAR: [&str; 15] = [
    "closed-tabs",
    "page-size",
    "zoom-slider",
    "zoom-percent",
    "menu",
    "fold-column",
    "back",
    "forward",
    "reload",
    "stop",
    "address",
    "downloads",
    "window-minimize",
    "window-maximize",
    "window-close",
];
const POPOVERS: [&str; 10] = [
    "asks",
    "closed-tabs-popover",
    "page-size-popover",
    "menu-popover",
    "blocking-popover",
    "downloads-popover",
    "site-info",
    "star-editor",
    "tab-menu",
    "group-editor",
];
/// The buttons of the rows of the pages, which end in the id of the row.
const ROW_BUTTONS: [&str; 9] = [
    "password-eye-",
    "password-copy-",
    "password-edit-",
    "password-delete-",
    "passkey-delete-",
    "download-remove-",
    "download-cancel-",
    "download-retry-",
    "download-show-",
];
const BOOKMARK_BUTTONS: [&str; 2] = ["bookmark-edit-", "bookmark-remove-"];

/// The selectors `prefixes` make with the ids 0 to 120, made once.
fn numbered(prefixes: &[&str]) -> Vec<&'static str> {
    prefixes
        .iter()
        .flat_map(|prefix| (0..120).map(move |at| format!("{prefix}{at}")))
        .map(|name| &*Box::leak(name.into_boxed_str()))
        .collect()
}

fn row_buttons() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| numbered(&ROW_BUTTONS))
}

fn bookmark_buttons() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| numbered(&BOOKMARK_BUTTONS))
}

fn row_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| numbered(&["login-row-", "passkey-row-", "download-row-"]))
}

fn window_bounds(width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(0.), px(0.)), size(px(width), px(height)))
}

fn inside(outer: Bounds<Pixels>, inner: Bounds<Pixels>, margin: f32) -> bool {
    let room = Bounds::from_corners(
        outer.origin + point(px(margin), px(margin)),
        outer.bottom_right() - point(px(margin), px(margin)),
    );
    inner.left() >= room.left() - px(0.5)
        && inner.right() <= room.right() + px(0.5)
        && inner.top() >= room.top() - px(0.5)
        && inner.bottom() <= room.bottom() + px(0.5)
}

fn found(
    cx: &mut VisualTestContext,
    names: &[&'static str],
) -> Vec<(&'static str, Bounds<Pixels>)> {
    names
        .iter()
        .filter_map(|name| Some((*name, cx.debug_bounds(name)?)))
        .collect()
}

/// The parts of `names` that are shown lie in the window and do not overlap.
fn assert_apart(
    cx: &mut VisualTestContext,
    names: &[&'static str],
    window: Bounds<Pixels>,
    at: &str,
) {
    let parts = found(cx, names);
    for (name, bounds) in &parts {
        assert!(inside(window, *bounds, 0.), "{at}: {name} {bounds:?}");
    }
    for (first, (name, bounds)) in parts.iter().enumerate() {
        for (other, other_bounds) in &parts[first + 1..] {
            assert!(
                !bounds.intersects(other_bounds),
                "{at}: {name} {bounds:?} overlaps {other} {other_bounds:?}"
            );
        }
    }
}

/// What lies over the window or the page stays in the window.
fn assert_over_inside(cx: &mut VisualTestContext, window: Bounds<Pixels>, at: &str) {
    for (name, bounds) in found(cx, &POPOVERS) {
        assert!(inside(window, bounds, MARGIN), "{at}: {name} {bounds:?}");
    }
    if let Some(list) = cx.debug_bounds("suggestions") {
        assert!(inside(window, list, MARGIN), "{at}: suggestions {list:?}");
        assert!(list.size.width >= px(320.), "{at}: suggestions {list:?}");
    }
    if let Some(dialog) = cx.debug_bounds("dialog") {
        assert!(inside(window, dialog, 0.), "{at}: dialog {dialog:?}");
        assert!(
            dialog.size.height <= window.size.height - px(DIALOG_ROOM),
            "{at}: dialog {dialog:?}"
        );
        for button in ["dialog-accept", "dialog-cancel"] {
            if let Some(bounds) = cx.debug_bounds(button) {
                assert!(inside(window, bounds, 0.), "{at}: {button} {bounds:?}");
            }
        }
    }
}

fn assert_browser(cx: &mut VisualTestContext, width: f32, height: f32, at: &str) {
    let window = window_bounds(width, height);
    assert_apart(cx, &TOOLBAR, window, at);
    assert_over_inside(cx, window, at);
    let address = cx.debug_bounds("address").expect("the address field");
    assert!(address.size.width >= px(160.), "{at}: address {address:?}");
    if address.size.width < px(240.) {
        assert!(cx.debug_bounds("star").is_none(), "{at}: star");
        assert!(cx.debug_bounds("zoom-chip").is_none(), "{at}: zoom chip");
    }
    let Some(sheet) = cx.debug_bounds("sheet") else {
        return;
    };
    assert!(inside(window, sheet, 0.), "{at}: sheet {sheet:?}");
    for (name, bounds) in found(cx, row_buttons()) {
        assert!(within_sides(sheet, bounds), "{at}: {name} {bounds:?}");
    }
    for (name, bounds) in found(cx, row_names()) {
        assert!(bounds.size.height <= px(56.), "{at}: {name} {bounds:?}");
    }
}

fn assert_marks(cx: &mut VisualTestContext, width: f32, height: f32, at: &str) {
    let window = window_bounds(width, height);
    assert_apart(
        cx,
        &[
            "bookmarks-search",
            "bookmarks-add-folder",
            "window-minimize",
            "window-maximize",
            "window-close",
        ],
        window,
        at,
    );
    assert_over_inside(cx, window, at);
    let sheet = cx.debug_bounds("bookmarks-sheet").expect("the sheet");
    assert!(inside(window, sheet, 0.), "{at}: sheet {sheet:?}");
    for (name, bounds) in found(cx, bookmark_buttons()) {
        assert!(within_sides(sheet, bounds), "{at}: {name} {bounds:?}");
    }
}

fn assert_first_launch(win: &mut Win, width: f32, height: f32, at: &str) {
    let window = window_bounds(width, height);
    assert_apart(
        &mut win.cx,
        &["window-minimize", "window-maximize", "window-close"],
        window,
        at,
    );
    let Some(scroll) = win.cx.debug_bounds("first-launch") else {
        return;
    };
    // What does not fit is reached by scrolling the sheet.
    win.cx.simulate_event(ScrollEvent {
        position: scroll.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-2000.))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        ..ScrollEvent::default()
    });
    win.settle();
    for name in ["first-continue", "first-skip", "import-start"] {
        if let Some(bounds) = win.cx.debug_bounds(name) {
            assert!(inside(window, bounds, 0.), "{at}: {name} {bounds:?}");
        }
    }
}

fn at_size(win: &mut Win, width: f32, height: f32) {
    win.cx.simulate_resize(size(px(width), px(height)));
    win.settle();
}

/// The window of the bookmarks, if the scenario opened one.
fn marks_of(win: &Win) -> Option<VisualTestContext> {
    let (handle, _) = win._app.update(|cx| windows::bookmarks_view(cx))?;
    Some(VisualTestContext::from_window(handle, &win._app))
}

#[test]
fn every_scenario_fits_the_three_sizes() {
    for name in scenario::names() {
        let mut win = Win::shot(name);
        let mut marks = marks_of(&win);
        for (width, height) in SIZES {
            let at = format!("{name} at {width} x {height}");
            at_size(&mut win, width, height);
            if win.read(|b| b.first.is_some()) {
                assert_first_launch(&mut win, width, height, &at);
            } else {
                assert_browser(&mut win.cx, width, height, &at);
            }
            if let Some(cx) = marks.as_mut() {
                cx.simulate_resize(size(px(width), px(height)));
                cx.run_until_parked();
                let at = format!("{at} (bookmarks)");
                assert_marks(cx, width, height, &at);
            }
        }
    }
}

#[test]
fn a_window_resized_with_something_open_keeps_it_inside() {
    for open in ["menu", "blocking", "downloads-popover", "site-info", "star"] {
        let mut win = Win::shot(open);
        for (width, height) in [(1280., 820.), (640., 420.), (1280., 820.), (700., 440.)] {
            at_size(&mut win, width, height);
            assert_browser(&mut win.cx, width, height, &format!("{open} at {width}"));
        }
    }
    let mut win = Win::shot("typing");
    for (width, height) in [(1280., 820.), (640., 420.), (1280., 820.)] {
        at_size(&mut win, width, height);
        assert!(win.shown("suggestions"));
        assert_browser(&mut win.cx, width, height, &format!("typing at {width}"));
    }
}

#[test]
fn the_column_shows_only_discs_under_860_and_comes_back_wider() {
    let mut win = Win::scenario("browsing");
    win.drag_to("column-edge", 340.);
    let own = win.read(|b| b.column);
    for (width, narrow) in [(1280., false), (859., true), (860., false), (700., true)] {
        at_size(&mut win, width, 700.);
        let sheet = win.bounds("sheet");
        if narrow {
            assert_eq!(sheet.left(), px(60.), "{width}");
            assert!(!win.shown("close-tab-0"), "{width}");
            assert!(!win.shown("column-edge"), "{width}");
            assert!(win.bounds("tab-0").size.width <= px(42.), "{width}");
            assert!(win.bounds("new-tab").size.width <= px(42.), "{width}");
        } else {
            assert_eq!(sheet.left(), px(own), "{width}");
            assert!(win.shown("close-tab-0"), "{width}");
            assert!(win.shown("column-edge"), "{width}");
        }
    }
    assert_eq!(win.read(|b| b.column), own);
}

#[test]
fn the_private_mark_shrinks_to_its_mask_in_the_narrow_column() {
    let mut win = Win::shot("two-windows");
    let mut private = win.newest();
    assert!(private.shown("private-note"));
    private.cx.simulate_resize(size(px(700.), px(480.)));
    private.settle();
    assert!(!private.shown("private-note"));
    assert!(private.bounds("private-mark").size.width <= px(60.));
}

#[test]
fn the_picture_starts_at_the_top_of_the_sheet_at_every_size() {
    for name in ["browsing", "zoom"] {
        let mut win = Win::shot(name);
        for (width, height) in SIZES {
            at_size(&mut win, width, height);
            let sheet = win.bounds("sheet");
            let image = win.bounds("picture-image");
            assert_eq!(image.top(), sheet.top(), "{name} at {width}");
            let page = win.bounds("picture");
            assert_eq!(page.size.width, sheet.size.width, "{name} at {width}");
        }
    }
}

#[test]
fn a_middle_press_closes_a_tab_at_every_width() {
    for width in [1280., 700.] {
        let mut win = Win::scenario("browsing");
        at_size(&mut win, width, 700.);
        let at = win.bounds("tab-1").center();
        win.cx.simulate_event(MouseDownEvent {
            position: at,
            modifiers: Modifiers::none(),
            button: MouseButton::Middle,
            click_count: 1,
            first_mouse: false,
        });
        win.cx.simulate_event(MouseUpEvent {
            position: at,
            modifiers: Modifiers::none(),
            button: MouseButton::Middle,
            click_count: 1,
        });
        win.settle();
        assert_eq!(win.tab_count(), 4, "{width}");
    }
}

#[test]
fn the_keys_still_close_the_tab_in_the_narrow_column() {
    let mut win = Win::scenario("browsing");
    at_size(&mut win, 700., 480.);
    win.keys(&main_key("w"));
    assert_eq!(win.tab_count(), 4);
}

#[test]
fn the_sheet_keeps_its_gap_at_every_size() {
    let mut win = Win::scenario("browsing");
    for (width, height) in SIZES {
        at_size(&mut win, width, height);
        let sheet = win.bounds("sheet");
        assert_eq!(sheet.right(), px(width) - GAP);
        assert_eq!(sheet.bottom(), px(height) - status_bar::HEIGHT);
    }
}

/// A row of a long list may stand below the sheet until it is scrolled to;
/// its buttons never stand beside it.
fn within_sides(sheet: Bounds<Pixels>, bounds: Bounds<Pixels>) -> bool {
    bounds.left() >= sheet.left() && bounds.right() <= sheet.right()
}

/// A frame of the longest list stays under a tenth of a second, in a debug
/// build, whether the page is opened or its search typed into.
#[test]
fn a_history_of_five_thousand_draws_each_frame_under_a_tenth_of_a_second() {
    let limit = std::time::Duration::from_millis(100);
    let mut win = Win::shot("history-5000");
    let started = std::time::Instant::now();
    win.cx.update(|window, _| window.refresh());
    win.cx.run_until_parked();
    let frame = started.elapsed();
    eprintln!("history frame {frame:?}");
    assert!(frame < limit, "an open page: {frame:?}");
    win.press("history-search");
    for letter in ["t", "h", "r", "e"] {
        let started = std::time::Instant::now();
        win.cx.simulate_input(letter);
        win.cx.run_until_parked();
        let frame = started.elapsed();
        eprintln!("typed {letter}: {frame:?}");
        assert!(frame < limit, "after typing {letter}: {frame:?}");
    }
}

#[test]
fn a_long_history_keeps_its_height_and_draws_the_rows_it_is_scrolled_to() {
    let mut win = Win::shot("history-5000");
    let height = win.bounds("history-page-column").size.height;
    assert!(!win.shown("history-row-4000"));
    let page = win.bounds("history-page");
    win.cx.simulate_event(ScrollEvent {
        position: page.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-120_000.))),
        touch_phase: TouchPhase::Moved,
        ..ScrollEvent::default()
    });
    win.settle();
    assert_eq!(win.bounds("history-page-column").size.height, height);
    let drawn: Vec<usize> = (0..5000)
        .filter(|at| {
            let name: &'static str = Box::leak(format!("history-row-{at}").into_boxed_str());
            win.cx.debug_bounds(name).is_some()
        })
        .collect();
    assert!(!drawn.is_empty() && drawn.len() < 200, "{}", drawn.len());
    assert!(drawn[0] > 2000, "{drawn:?}");
}

#[test]
fn many_tabs_scroll_in_the_narrow_column_with_the_active_one_in_view() {
    let mut win = Win::shot("many-tabs");
    at_size(&mut win, 720., 480.);
    let tabs = win.bounds("tabs");
    let active = win.bounds("tab-27");
    assert!(tabs.contains(&active.center()), "{tabs:?} {active:?}");
    assert_eq!(active.size.width, px(34.));
    win.keys(&main_key("9"));
    let last = win.bounds("tab-33");
    assert!(tabs.contains(&last.center()), "{tabs:?} {last:?}");
}

#[test]
fn titles_and_addresses_far_beyond_their_rows_change_no_size() {
    let mut win = Win::shot("edge-tabs");
    for (width, height) in SIZES {
        at_size(&mut win, width, height);
        let at = format!("edge-tabs at {width}");
        for tab in 0..win.tab_count() {
            let name: &'static str = Box::leak(format!("tab-{tab}").into_boxed_str());
            let row = win.bounds(name);
            assert_eq!(row.size.height, px(34.), "{at}: {name}");
            assert!(row.size.width <= px(252.), "{at}: {name}");
        }
        let address = win.bounds("address");
        assert_eq!(address.size.height, px(34.), "{at}");
        assert!(address.size.width >= px(160.), "{at}");
    }
}

#[test]
fn a_row_with_a_long_name_stays_in_one_line() {
    for (name, rows, height) in [
        ("names-history", "history-row-", 48.),
        ("names-passwords", "login-row-", 48.),
    ] {
        let mut win = Win::shot(name);
        for (width, window_height) in SIZES {
            at_size(&mut win, width, window_height);
            let narrow_passwords = name == "names-passwords" && width < 700.;
            let expected = if narrow_passwords { 56. } else { height };
            let found: Vec<_> = (0..200)
                .filter_map(|id| {
                    let selector: &'static str = Box::leak(format!("{rows}{id}").into_boxed_str());
                    win.cx.debug_bounds(selector)
                })
                .collect();
            assert!(!found.is_empty(), "{name} at {width}");
            for bounds in found {
                assert_eq!(bounds.size.height, px(expected), "{name} at {width}");
            }
        }
    }
}

#[test]
fn a_dialog_stays_in_the_window_when_the_window_shrinks_and_grows() {
    for name in ["passwords-edit", "sync-recovery", "settings-privacy-dialog"] {
        let mut win = Win::shot(name);
        for (width, height) in [(1280., 820.), (640., 420.), (1280., 820.), (700., 440.)] {
            at_size(&mut win, width, height);
            assert_browser(&mut win.cx, width, height, &format!("{name} at {width}"));
            assert!(win.shown("dialog"), "{name} at {width}");
            assert!(win.shown("dialog-accept"), "{name} at {width}");
        }
    }
}
