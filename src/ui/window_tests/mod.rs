//! The window off screen: GPUI's test platform opens the real one, the tests
//! press its buttons where they are drawn and look at what it shows.

mod address;
mod blocking_week;
mod bookmarks;
mod bookmarks_changes;
mod closed_tabs;
mod dialog;
mod downloads;
mod fields;
mod find;
mod first_launch;
mod gestures;
mod groups;
mod history;
mod keys;
mod menu;
mod menu_bar;
mod motion;
mod navigation;
mod over;
mod own;
mod pages;
mod passwords;
mod relief;
mod report;
mod screens;
mod settings;
mod settings_import;
mod settings_more;
mod settings_privacy;
mod settings_sync;
mod several;
mod sites;
mod sizes;
mod sound;
mod star;
mod status_bar;
mod tabs;
mod updates;

use super::command::Command;
use super::store::Store;
use super::windows;
use super::{Browser, bind_keys, menus, theme};
use crate::launch::Launch;
use crate::model::page::Page;
use crate::model::profile::Profile;
use crate::model::tabs::Tabs;
use crate::scenario;
use gpui_kit::{
    Bounds, ClipboardItem, Context, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, TestAppContext, VisualTestContext, point, px, size,
};
pub(super) use screens::{Marks, Other, open_window};
use std::time::Duration;

/// The size of every test window.
const WIDTH: f32 = 1280.;
const HEIGHT: f32 = 820.;

/// A window with its context; the app is kept alive beside them.
pub(super) struct Win {
    pub browser: Entity<Browser>,
    pub cx: VisualTestContext,
    _app: TestAppContext,
}

impl Win {
    /// The window with the menu at its top left, as on Windows.
    pub fn open(launch: Launch) -> Win {
        Win::open_with(launch, false)
    }

    /// A scenario with the commands in the menu bar, as on macOS (AC42).
    pub fn with_menu_bar(name: &str) -> Win {
        let args = ["--scenario", name].map(String::from);
        let mut launch = scenario::from_args(args).expect("a scenario that exists");
        launch.frozen = false;
        Win::open_with(launch, true)
    }

    fn open_with(launch: Launch, menu_bar: bool) -> Win {
        let app = TestAppContext::single();
        app.update(|cx| {
            gpui_kit::init(cx);
            theme::apply(cx, launch.dark);
            bind_keys(cx);
            if menu_bar {
                menus::install(cx);
            }
            // The tests look at where things end up; panels coming in are
            // tested on their own, with the clock moved by hand.
            cx.set_reduce_motion(true);
        });
        let Launch {
            profile,
            after,
            frozen,
            ..
        } = launch;
        let (tabs, shared) = profile.split();
        let store = app.update(|cx| {
            let store = Store::install(shared, frozen, cx);
            menus::follow_updates(&store, cx);
            store
        });
        let (browser, cx) = open_window(&app, tabs, store, false);
        let mut win = Win {
            browser,
            cx,
            _app: app,
        };
        // The first frame was drawn at the size the test platform starts with.
        win.update(|browser, window, cx| browser.reveal_active_tab(window, cx));
        win.settle();
        win.update(|browser, window, cx| browser.begin(after, window, cx));
        win.settle();
        win
    }

    /// What all windows share, as it is now.
    pub fn shared<R>(&self, read: impl FnOnce(&Store) -> R) -> R {
        let store = self.read(|browser| browser.store.clone());
        store.read_with(&self.cx, |store, _| read(store))
    }

    /// Changes what all windows share, as another window would.
    pub fn change<R>(&mut self, change: impl FnOnce(&mut Store) -> R) -> R {
        let store = self.read(|browser| browser.store.clone());
        let result = store.update(&mut self.cx, |store, cx| {
            let result = change(store);
            cx.notify();
            result
        });
        self.settle();
        result
    }

    /// The window of the bookmarks, opened as the menu opens it.
    pub fn bookmarks(&mut self) -> Marks {
        self.update(|browser, window, cx| browser.run(Command::Bookmarks, window, cx));
        self.settle();
        self.bookmarks_window()
    }

    /// The window of the bookmarks that is open already.
    pub fn bookmarks_window(&mut self) -> Marks {
        let found = self._app.update(|cx| windows::bookmarks_view(cx));
        let (handle, view) = found.expect("the bookmarks window opened");
        let cx = VisualTestContext::from_window(handle, &self._app);
        cx.simulate_resize(size(px(900.), px(620.)));
        let mut marks = Marks { view, cx };
        marks.settle();
        self.settle();
        marks
    }

    /// The window of the browser that was opened last, whoever opened it.
    pub fn newest(&mut self) -> Other {
        let (handle, browser) = self
            ._app
            .update(|cx| windows::browsers(cx))
            .pop()
            .expect("a window");
        let cx = VisualTestContext::from_window(handle, &self._app);
        cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
        let mut other = Other { browser, cx };
        other.settle();
        other
    }

    /// Another window of the program over the same data.
    pub fn other(&mut self, private: bool) -> Other {
        let store = self.read(|browser| browser.store.clone());
        let (browser, cx) = open_window(&self._app, Tabs::default(), store, private);
        let mut other = Other { browser, cx };
        other.update(|browser, window, cx| browser.begin(None, window, cx));
        other.settle();
        self.settle();
        other
    }

    /// A window on a scenario as `--scenario` opens it, with the clock of the
    /// downloads standing still as it does for a picture.
    pub fn shot(name: &str) -> Win {
        let args = ["--scenario", name].map(String::from);
        Win::open(scenario::from_args(args).expect("a scenario that exists"))
    }

    /// The same, with the clock of the downloads running: the tests move it.
    pub fn scenario(name: &str) -> Win {
        let args = ["--scenario", name].map(String::from);
        let mut launch = scenario::from_args(args).expect("a scenario that exists");
        launch.frozen = false;
        Win::open(launch)
    }

    /// A window with nothing remembered, as a release build shows it once the
    /// first launch has chosen an engine.
    pub fn fresh() -> Win {
        let mut profile = Profile::empty();
        profile.settings.engine = Some(crate::model::settings::SearchEngine::DuckDuckGo);
        Win::open(Launch {
            profile,
            dark: None,
            after: None,
            frozen: false,
        })
    }

    /// Runs what is waiting and draws twice: the test platform draws a window
    /// only when something in it changed.
    pub fn settle(&mut self) {
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.browser.update(&mut self.cx, |_, cx| cx.notify());
        }
        self.cx.run_until_parked();
    }

    /// Lets the clock of the window go on.
    pub fn wait(&mut self, milliseconds: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(milliseconds));
        self.settle();
    }

    pub fn press(&mut self, selector: &'static str) {
        let at = self.cx.debug_bounds(selector).expect(selector).center();
        self.cx.simulate_click(at, Modifiers::none());
        self.settle();
    }

    /// Scrolls the sheet down by `pixels`, as a wheel over its middle does.
    pub fn scroll_sheet(&mut self, pixels: f32) {
        let at = self.bounds("sheet").center();
        self.cx.simulate_event(gpui_kit::ScrollEvent {
            position: at,
            delta: gpui_kit::ScrollDelta::Pixels(point(px(0.), px(-pixels))),
            touch_phase: gpui_kit::TouchPhase::Moved,
            ..gpui_kit::ScrollEvent::default()
        });
        self.settle();
    }

    /// The same for a selector that is built from an id.
    pub fn press_named(&mut self, selector: &str) {
        self.press(Box::leak(selector.to_string().into_boxed_str()));
    }

    /// A press with `modifiers` held, such as Ctrl.
    pub fn press_with(&mut self, selector: &'static str, modifiers: Modifiers) {
        let at = self.cx.debug_bounds(selector).expect(selector).center();
        self.cx.simulate_click(at, modifiers);
        self.settle();
    }

    /// The pointer over a thing, which shows what shows only under it.
    pub fn hover(&mut self, selector: &'static str) {
        let at = self.cx.debug_bounds(selector).expect(selector).center();
        self.cx.simulate_mouse_move(at, None, Modifiers::none());
        self.settle();
    }

    pub fn double_click(&mut self, selector: &'static str) {
        let position = self.cx.debug_bounds(selector).expect(selector).center();
        let modifiers = Modifiers::none();
        let button = MouseButton::Left;
        self.cx.simulate_event(MouseDownEvent {
            position,
            modifiers,
            button,
            click_count: 2,
            first_mouse: false,
        });
        self.cx.simulate_event(MouseUpEvent {
            position,
            modifiers,
            button,
            click_count: 2,
        });
        self.settle();
    }

    /// The title the window has in the taskbar.
    pub fn title(&self) -> String {
        self.read(|b| b.window_title())
    }

    /// Holds the middle of `selector` down, moves the pointer to `x` and lets
    /// go there.
    pub fn drag_to(&mut self, selector: &'static str, x: f32) {
        let from = self.cx.debug_bounds(selector).expect(selector).center();
        let to = point(px(x), from.y);
        self.cx.simulate_event(MouseDownEvent {
            position: from,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        });
        self.cx
            .simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        self.cx.simulate_event(MouseUpEvent {
            position: to,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 1,
        });
        self.settle();
    }

    pub fn clipboard(&mut self) -> Option<String> {
        self.cx.read_from_clipboard().and_then(|item| item.text())
    }

    pub fn copy_to_clipboard(&mut self, text: &str) {
        self.cx
            .write_to_clipboard(ClipboardItem::new_string(text.into()));
    }

    /// A press on a place of the window where nothing is: the bottom of the
    /// sheet, far from everything that hangs under the toolbar.
    /// A press at the right end of the page, far from what lies over its left.
    pub fn press_at_end_of_sheet(&mut self) {
        let sheet = self.cx.debug_bounds("sheet").expect("sheet");
        let at = sheet.bottom_right() - point(px(20.), px(20.));
        self.cx.simulate_click(at, Modifiers::none());
        self.settle();
    }

    pub fn press_outside(&mut self) {
        let sheet = self.cx.debug_bounds("sheet").expect("sheet");
        let at = sheet.bottom_left() + point(px(20.), px(-20.));
        self.cx.simulate_click(at, Modifiers::none());
        self.settle();
    }

    /// How many windows the app has open.
    pub fn window_count(&self) -> usize {
        self._app.windows().len()
    }

    pub fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(selector).expect(selector)
    }

    pub fn shown(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    /// Presses keys, such as "ctrl-t", the way the system reports them.
    pub fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    pub fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.settle();
    }

    pub fn read<R>(&self, read: impl FnOnce(&Browser) -> R) -> R {
        self.browser.read_with(&self.cx, |browser, _| read(browser))
    }

    pub fn update<R>(
        &mut self,
        update: impl FnOnce(&mut Browser, &mut gpui_kit::Window, &mut Context<Browser>) -> R,
    ) -> R {
        self.browser.update_in(&mut self.cx, update)
    }

    pub fn address(&self) -> Option<String> {
        self.read(|browser| browser.tabs.active().address.clone())
    }

    pub fn page(&self) -> Page {
        self.read(|browser| browser.tabs.active().page)
    }

    pub fn tab_count(&self) -> usize {
        self.read(|browser| browser.tabs.list().len())
    }

    pub fn active_tab(&self) -> usize {
        self.read(|browser| browser.tabs.active_position())
    }

    pub fn open_address(&mut self, address: &'static str) {
        self.update(|browser, window, cx| browser.open_address(address, window, cx));
        self.settle();
    }
}

/// The modifier that does on this system what Ctrl does on Windows.
pub(super) fn main_modifiers() -> Modifiers {
    Modifiers {
        control: !cfg!(target_os = "macos"),
        platform: cfg!(target_os = "macos"),
        ..Modifiers::none()
    }
}

/// The key of the history, which differs by system (Cmd+Y on macOS).
pub(super) fn history_key() -> &'static str {
    Command::History.chord().expect("a key").keystroke
}

/// The key that does on this system what `ctrl-<key>` does on Windows.
pub(super) fn main_key(key: &str) -> String {
    let main = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    format!("{main}-{key}")
}
