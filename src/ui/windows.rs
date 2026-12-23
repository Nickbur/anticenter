//! The windows of the program: which browser windows are open and which was
//! used last, the one window of the bookmarks, and how each is opened.

use super::Browser;
use super::bookmarks::BookmarksWindow;
use super::command::Command;
use super::frame::{self, Place};
use super::store::Store;
use crate::launch::{Launch, Show};
use crate::model::tabs::{Tab, Tabs};
use crate::window_frame::Opening;
use gpui_kit::*;

/// The size of a browser window that has no place yet.
const STANDARD: Size<Pixels> = size(px(1280.), px(820.));
const BROWSER_MINIMUM: Size<Pixels> = size(px(640.), px(420.));
pub const BOOKMARKS: Size<Pixels> = size(px(900.), px(620.));
const BOOKMARKS_MINIMUM: Size<Pixels> = size(px(640.), px(420.));

struct Open {
    number: u64,
    handle: AnyWindowHandle,
    view: WeakEntity<Browser>,
}

/// The windows that are open now.
#[derive(Default)]
struct Windows {
    /// The number the next browser window gets.
    serial: u64,
    browsers: Vec<Open>,
    /// The browser window that had the keys last.
    last: Option<u64>,
    bookmarks: Option<(AnyWindowHandle, WeakEntity<BookmarksWindow>)>,
}

impl Global for Windows {}

/// What a browser window is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Usual,
    Private,
}

/// Opens the first window, with the profile it starts from.
pub fn open_first(launch: Launch, cx: &mut App) {
    let Launch {
        profile,
        after,
        frozen,
        ..
    } = launch;
    let (tabs, shared) = profile.split();
    let store = Store::install(shared, frozen, cx);
    super::menus::follow_updates(&store, cx);
    // A picture of a scenario must not change by an answer from GitHub.
    if !frozen {
        Store::watch_updates(store.clone(), cx);
    }
    open_browser(tabs, store, Kind::Usual, after, cx);
}

/// Opens a window with one new tab over the data the program has. `after` is
/// what a scenario asks the new window to show.
pub fn open_another(kind: Kind, after: Option<Show>, cx: &mut App) {
    let Some(store) = Store::current(cx) else {
        return;
    };
    open_browser(Tabs::default(), store, kind, after, cx);
}

/// Opens a window that shows `address` in its only tab.
fn open_at(address: &str, cx: &mut App) {
    let Some(store) = Store::current(cx) else {
        return;
    };
    let mut tabs = Tabs::default();
    tabs.open(Some(address));
    open_browser(tabs, store, Kind::Usual, None, cx);
}

/// Opens a window with a tab that was in another one.
pub(super) fn open_with(tab: Tab, kind: Kind, cx: &mut App) {
    if let Some(store) = Store::current(cx) {
        open_browser(Tabs::with(tab), store, kind, None, cx);
    }
}

fn open_browser(tabs: Tabs, store: Entity<Store>, kind: Kind, after: Option<Show>, cx: &mut App) {
    let count = cx.default_global::<Windows>().browsers.len();
    let opening = Opening::new(frame::next(count, cx), STANDARD, cx);
    let options = WindowOptions {
        window_bounds: Some(opening.bounds),
        display_id: opening.display,
        window_min_size: Some(BROWSER_MINIMUM),
        // The window draws its own buttons in the toolbar; the title still
        // names it to the taskbar.
        titlebar: Some(TitlebarOptions {
            title: Some(crate::config::PRODUCT_NAME.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(16.))),
        }),
        app_owns_titlebar_drag: true,
        ..Default::default()
    };
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        let browser = build_browser(tabs, store, kind == Kind::Private, window, cx);
        browser.update(cx, |browser, cx| browser.begin(after, window, cx));
        browser
    });
    keep_open(task, cx);
}

/// A browser, registered with the windows of the program.
pub(super) fn build_browser(
    tabs: Tabs,
    store: Entity<Store>,
    private: bool,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Browser> {
    let windows = cx.default_global::<Windows>();
    windows.serial += 1;
    let number = windows.serial;
    let browser = cx.new(|cx| Browser::new(tabs, store, private, number, window, cx));
    let open = Open {
        number,
        handle: window.window_handle(),
        view: browser.downgrade(),
    };
    let windows = cx.default_global::<Windows>();
    windows.browsers.push(open);
    windows.last = Some(number);
    browser
}

/// A task that opens a window must run to its end; a window that cannot open
/// is the end of the program, as it has no other way to be seen.
fn keep_open<V: 'static>(task: Task<anyhow::Result<(AnyWindowHandle, Entity<V>)>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        if let Err(e) = task.await {
            log::error!("cannot open the window: {e}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
}

/// The window `number` has the keys now.
pub(super) fn used(number: u64, cx: &mut App) {
    cx.default_global::<Windows>().last = Some(number);
}

/// The window `number` is closed. Says whether it was the last.
pub(super) fn closed(number: u64, cx: &mut App) -> bool {
    let windows = cx.default_global::<Windows>();
    windows.browsers.retain(|open| open.number != number);
    if windows.last == Some(number) {
        windows.last = windows.browsers.last().map(|open| open.number);
    }
    windows.browsers.is_empty()
}

/// Shows `address` in the browser window used last, in a tab of its own when
/// `new_tab`; a window of its own opens when no browser window is left.
pub fn show_page(address: &str, new_tab: bool, cx: &mut App) {
    let Some((handle, browser)) = last_browser(cx) else {
        open_at(address, cx);
        return;
    };
    let address = address.to_string();
    handle
        .update(cx, |_, window, cx| {
            window.activate_window();
            browser.update(cx, |browser, cx| {
                if new_tab {
                    browser.open_address_in_new_tab(&address, window, cx);
                } else {
                    browser.open_address(&address, window, cx);
                }
            });
        })
        .ok();
}

/// The browser window used last, if one is open.
fn last_browser(cx: &mut App) -> Option<(AnyWindowHandle, Entity<Browser>)> {
    let windows = cx.default_global::<Windows>();
    let last = windows.last?;
    windows
        .browsers
        .iter()
        .find(|open| open.number == last)
        .and_then(|open| Some((open.handle, open.view.upgrade()?)))
}

/// A command of the menu bar that no browser window took, because another
/// window is in front (the bookmarks): the browser window used last does it,
/// and when none is open, a new one. What needs no browser window is done
/// here.
pub(super) fn run_elsewhere(command: Command, cx: &mut App) {
    match command {
        Command::Quit => {
            // The place of the windows is written before the program ends.
            frame::write(cx);
            cx.quit();
        }
        Command::NewWindow => open_another(Kind::Usual, None, cx),
        Command::NewPrivateWindow => open_another(Kind::Private, None, cx),
        Command::Bookmarks => open_bookmarks(cx, |_, _, _| {}),
        _ => match last_browser(cx) {
            Some((handle, browser)) => {
                handle
                    .update(cx, |_, window, cx| {
                        window.activate_window();
                        browser.update(cx, |browser, cx| browser.run(command, window, cx));
                    })
                    .ok();
            }
            // A new window has a new tab already.
            None if command == Command::NewTab => open_another(Kind::Usual, None, cx),
            None => open_another(Kind::Usual, Some(Show::Run(command)), cx),
        },
    }
}

/// Opens the window of the bookmarks, or brings the one that is open to the
/// front: there is one in the program.
pub fn open_bookmarks(
    cx: &mut App,
    begin: impl FnOnce(&mut BookmarksWindow, &mut Window, &mut Context<BookmarksWindow>) + 'static,
) {
    let Some(store) = Store::current(cx) else {
        return;
    };
    let open = cx.default_global::<Windows>().bookmarks.clone();
    if let Some((handle, view)) = open.filter(|(_, view)| view.upgrade().is_some()) {
        handle
            .update(cx, |_, window, cx| {
                window.activate_window();
                if let Some(view) = view.upgrade() {
                    view.update(cx, |view, cx| begin(view, window, cx));
                }
            })
            .ok();
        return;
    }
    let opening = Opening::new(frame::places(cx).bookmarks, BOOKMARKS, cx);
    let options = WindowOptions {
        window_bounds: Some(opening.bounds),
        display_id: opening.display,
        window_min_size: Some(BOOKMARKS_MINIMUM),
        titlebar: Some(TitlebarOptions {
            title: Some("Bookmarks".into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(16.))),
        }),
        app_owns_titlebar_drag: true,
        ..Default::default()
    };
    let task = gpui_kit::open_window(options, cx, move |window, cx| {
        let view = cx.new(|cx| BookmarksWindow::new(store, window, cx));
        view.update(cx, |view, cx| begin(view, window, cx));
        let windows = cx.default_global::<Windows>();
        windows.bookmarks = Some((window.window_handle(), view.downgrade()));
        view
    });
    keep_open(task, cx);
}

/// The place the bookmarks window was left at.
pub(super) fn bookmarks_moved(frame: Option<crate::window_frame::Frame>, cx: &mut App) {
    frame::used(Place::Bookmarks, frame, None, cx);
}

/// The window of the bookmarks, if it is open.
#[cfg(test)]
pub(super) fn bookmarks_view(cx: &App) -> Option<(AnyWindowHandle, Entity<BookmarksWindow>)> {
    let (handle, view) = cx.try_global::<Windows>()?.bookmarks.clone()?;
    Some((handle, view.upgrade()?))
}

/// The windows of the browser that are open, newest last.
#[cfg(test)]
pub(super) fn browsers(cx: &App) -> Vec<(AnyWindowHandle, Entity<Browser>)> {
    cx.try_global::<Windows>().map_or_else(Vec::new, |windows| {
        windows
            .browsers
            .iter()
            .filter_map(|open| Some((open.handle, open.view.upgrade()?)))
            .collect()
    })
}
