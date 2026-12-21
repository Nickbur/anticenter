//! The other windows of a test: a second browser window, the window of the
//! bookmarks and the way a window is opened in the test app.

use super::{HEIGHT, WIDTH};
use crate::model::tabs::Tabs;
use crate::ui::Browser;
use crate::ui::bookmarks::BookmarksWindow;
use crate::ui::store::Store;
use crate::ui::windows::build_browser;
use gpui_kit::base::Root;
use gpui_kit::{
    Bounds, Context, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels,
    TestAppContext, VisualTestContext, px, size,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Opens a window of the program in the test app.
pub(in crate::ui) fn open_window(
    app: &TestAppContext,
    tabs: Tabs,
    store: Entity<Store>,
    private: bool,
) -> (Entity<Browser>, VisualTestContext) {
    let built: Rc<RefCell<Option<Entity<Browser>>>> = Rc::default();
    let slot = built.clone();
    let mut app = app.clone();
    let handle = app.add_window(move |window, cx| {
        let browser = build_browser(tabs, store, private, window, cx);
        *slot.borrow_mut() = Some(browser.clone());
        Root::new(browser, window, cx)
    });
    let cx = VisualTestContext::from_window(*handle, &app);
    cx.simulate_resize(size(px(WIDTH), px(HEIGHT)));
    let browser = built.borrow_mut().take().expect("the window was built");
    (browser, cx)
}

/// The window of the bookmarks, driven as the browser window is.
pub(in crate::ui) struct Marks {
    pub view: Entity<BookmarksWindow>,
    pub cx: VisualTestContext,
}

impl Marks {
    /// What is typed into the search field.
    pub fn query(&self) -> String {
        self.view.read_with(&self.cx, |view, cx| {
            view.search.read(cx).value().to_string()
        })
    }

    pub fn settle(&mut self) {
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.view.update(&mut self.cx, |_, cx| cx.notify());
        }
        self.cx.run_until_parked();
    }

    pub fn read<R>(&self, read: impl FnOnce(&BookmarksWindow) -> R) -> R {
        self.view.read_with(&self.cx, |view, _| read(view))
    }

    pub fn shown(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    pub fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(selector).expect(selector)
    }

    pub fn press(&mut self, selector: &'static str) {
        let at = self.cx.debug_bounds(selector).expect(selector).center();
        self.cx.simulate_click(at, Modifiers::none());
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
        for count in 1..=2 {
            self.cx.simulate_event(MouseDownEvent {
                position,
                modifiers,
                button,
                click_count: count,
                first_mouse: false,
            });
            self.cx.simulate_event(MouseUpEvent {
                position,
                modifiers,
                button,
                click_count: count,
            });
        }
        self.settle();
    }

    pub fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    pub fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.settle();
    }

    /// Lets the clock of the window go on.
    pub fn wait(&mut self, milliseconds: u64) {
        self.cx
            .executor()
            .advance_clock(Duration::from_millis(milliseconds));
        self.settle();
    }
}

/// A second window of the same program, as the first one is driven.
pub(in crate::ui) struct Other {
    pub browser: Entity<Browser>,
    pub cx: VisualTestContext,
}

impl Other {
    pub fn settle(&mut self) {
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.browser.update(&mut self.cx, |_, cx| cx.notify());
        }
        self.cx.run_until_parked();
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

    pub fn shown(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    pub fn shown_named(&mut self, selector: &str) -> bool {
        self.shown(Box::leak(selector.to_string().into_boxed_str()))
    }

    pub fn bounds(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.cx.debug_bounds(selector).expect(selector)
    }

    /// The title the window has in the taskbar.
    pub fn title(&self) -> String {
        self.read(|b| b.window_title())
    }
}
