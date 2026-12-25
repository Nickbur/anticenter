//! The browser window (spec 4): the tabs on the left, the toolbar over the
//! page, the page as a sheet of its own.

mod address;
mod begin;
mod bookmarks;
mod command;
mod controls;
mod dialog;
mod field_marks;
mod find_bar;
mod first_launch;
mod frame;
mod gestures;
mod keys;
mod menus;
mod motion;
mod navigation;
mod new_tab;
mod over;
mod own;
mod relief;
mod sheet;
mod sleep;
mod status_bar;
mod store;
mod tab_column;
mod tab_drag;
mod tab_rows;
pub mod theme;
mod toolbar;
mod trouble;
mod updates;
#[cfg(test)]
mod window_tests;
mod windows;

use crate::model::closed::ClosedTabs;
use crate::model::find::Find;
use crate::model::import::Import;
use crate::model::sync::SignIn;
use crate::model::tabs::{Tabs, host};
use crate::window_frame::Frame;
use address::Suggestions;
use controls::{
    Answers, Cut, DragPreview, LINE, Measure, carved, check_row, choice_row, disc, drag_area,
    drawing, field_input, has_traffic_lights, hint, icon_button, link, measured, popover_button,
    round_icon_button, small_icon_button, switch, text_button, text_field,
};
use dialog::Dialog;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use over::{Over, Star};
use own::Own;
use std::collections::HashMap;
use std::time::Instant;
use store::Store;
use theme::{hsla, palette};

pub use command::Command;
pub use frame::install as keep_places;
pub use keys::bind_keys;
pub use menus::install as install_menu_bar;
pub use motion::follow_system as follow_system_motion;
pub use windows::open_first;

/// The page keeps this much of the window's ground on its right and below it.
const GAP: Pixels = px(10.);

pub struct Browser {
    tabs: Tabs,
    /// What all windows share: the history, the bookmarks, the settings.
    store: Entity<Store>,
    /// A private window keeps no history.
    private: bool,
    /// The number of the window; the downloads of a private window carry it.
    number: u64,
    import: Import,
    /// Moves the import on; dropped when none runs.
    import_clock: Option<Task<()>>,
    /// The sign-in to sync, while its dialog is open.
    sign_in: SignIn,
    /// Counts the seconds before a new code can be asked for.
    code_clock: Option<Task<()>>,
    /// The window's own focus: keys work and fields let go when it holds it.
    focus: FocusHandle,
    address: Entity<InputState>,
    /// Where the address field stood when it was drawn last.
    address_bounds: Measure,
    new_tab_search: Entity<InputState>,
    /// The list under the address field, while it is open.
    list: Option<Suggestions>,
    /// The timers of the tabs that load; dropping one stops its load.
    loads: HashMap<u64, navigation::Load>,
    /// When each tab was in front last, for those that go to sleep.
    seen: HashMap<u64, Instant>,
    _sleep_clock: Task<()>,
    /// The tabs closed in this window, when it is private.
    private_closed: ClosedTabs,
    /// Where the link under the pointer leads.
    link: Option<String>,
    /// The knob of the zoom is held.
    sliding: bool,
    /// Where the slider of the zoom stood when it was drawn last.
    zoom_bounds: Measure,
    /// The width of the tab column, between `tab_column::NARROWEST` and
    /// `tab_column::WIDEST`.
    column: f32,
    /// The user folded the column to the discs of the tabs.
    folded: bool,
    /// The whole column lies over the page: a narrow window has no room for it
    /// beside the page.
    unfolded_over: bool,
    /// The column is being dragged: where the press was and how wide the
    /// column was then.
    dragging: Option<tab_column::Drag>,
    /// A tab or a group is being dragged through the column.
    moving: Option<tab_drag::Moving>,
    /// The right button is held over the page and draws a gesture (AC43).
    gesture: Option<crate::model::gesture::Trail>,
    /// The first launch, until it is over; the window has no tabs meanwhile.
    first: Option<first_launch::FirstLaunch>,
    /// The popover that is open.
    over: Option<Over>,
    /// Where a popover that hangs from no button stands.
    over_at: Point<Pixels>,
    /// The popover that a press outside closed in this very press.
    press_closed: Option<Over>,
    /// The command of the menu that the keys have chosen.
    menu_row: Option<usize>,
    /// What the site info says after the site's data was cleared.
    cleared: Option<String>,
    star: Star,
    /// The question over the window, while one is open.
    dialog: Option<Dialog>,
    dialog_focus: FocusHandle,
    own: Own,
    bookmark_name: Entity<InputState>,
    group_name: Entity<InputState>,
    /// The find bar, while it is open.
    find: Option<Find>,
    find_input: Entity<InputState>,
    tab_scroll: ScrollHandle,
    /// The size the window had when it was last moved or resized.
    viewport: Size<Pixels>,
    _subscriptions: Vec<Subscription>,
}

impl Browser {
    pub fn new(
        tabs: Tabs,
        store: Entity<Store>,
        private: bool,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Browser {
        let address =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search or enter an address"));
        let new_tab_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search the web"));
        let typing = cx.subscribe_in(&address, window, |this, _, event, window, cx| match event {
            InputEvent::Change => this.changed(window, cx),
            InputEvent::PressEnter { .. } => this.open_chosen(window, cx),
            InputEvent::Blur => this.close_list(cx),
            InputEvent::Focus => cx.notify(),
        });
        let searching = cx.subscribe_in(&new_tab_search, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.search_from_new_tab(window, cx);
            }
        });
        let appearance = cx.observe_window_appearance(window, |_, _, cx| {
            theme::follow(cx);
            cx.notify();
        });
        let bookmark_name = cx.new(|cx| InputState::new(window, cx));
        let naming = cx.subscribe_in(&bookmark_name, window, |this, _, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                this.save_bookmark(window, cx);
            }
        });
        let group_name = cx.new(|cx| InputState::new(window, cx).placeholder("Name of the group"));
        let grouping = cx.subscribe_in(
            &group_name,
            window,
            |this, _, event, window, cx| match event {
                InputEvent::Change => this.name_group(cx),
                InputEvent::PressEnter { .. } => this.close_over(window, cx),
                InputEvent::Blur | InputEvent::Focus => cx.notify(),
            },
        );
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in page"));
        let finding = cx.subscribe_in(&find_input, window, |this, _, event, _, cx| match event {
            InputEvent::Change => this.search_page(cx),
            InputEvent::PressEnter { shift, .. } => this.find_step(if *shift { -1 } else { 1 }, cx),
            InputEvent::Blur | InputEvent::Focus => cx.notify(),
        });
        let own = Own::new(window, cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut tabs = tabs;
        tabs.set_new_zoom(store.read(cx).settings.zoom);
        // A change in any window shows in all; the zoom of new tabs is the
        // shared setting.
        let shared = cx.observe(&store, |this, store, cx| {
            let zoom = store.read(cx).settings.zoom;
            this.tabs.set_new_zoom(zoom);
            cx.notify();
        });
        let activation = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                windows::used(this.number, cx);
                motion::follow(cx);
            }
        });
        let moved = cx.observe_window_bounds(window, |this, window, cx| {
            this.window_moved(window, cx);
        });
        let closing = cx.on_release(|this, cx| {
            let last = windows::closed(this.number, cx);
            // The last window may be the end of the program: its place is
            // written now, not after the pause.
            frame::write(cx);
            let number = this.number;
            let left = if this.private {
                Vec::new()
            } else {
                this.tabs.closings()
            };
            this.store.update(cx, |store, cx| {
                store.downloads.end_private(number);
                let now = store.clock.now();
                store.closed.add(left, number, now);
                if last {
                    store.clear_on_close();
                }
                cx.notify();
            });
        });
        let browser = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            let close = browser.update(cx, |this, cx| this.may_close(window, cx));
            close.unwrap_or(true)
        });
        let places = frame::places(cx);
        let first = {
            let store = store.read(cx);
            (store.settings.engine.is_none() && !private)
                .then(|| first_launch::FirstLaunch::new(store.frozen))
        };
        let browser = Browser {
            tabs,
            store,
            private,
            number,
            import: Import::default(),
            import_clock: None,
            sign_in: SignIn::default(),
            code_clock: None,
            focus,
            address,
            address_bounds: Measure::default(),
            new_tab_search,
            list: None,
            loads: HashMap::new(),
            seen: HashMap::new(),
            _sleep_clock: Browser::sleep_clock(cx),
            private_closed: ClosedTabs::default(),
            link: None,
            sliding: false,
            zoom_bounds: Measure::default(),
            column: tab_column::fit(places.column),
            folded: places.folded,
            unfolded_over: false,
            dragging: None,
            moving: None,
            gesture: None,
            first,
            over: None,
            over_at: Point::default(),
            press_closed: None,
            menu_row: None,
            cleared: None,
            star: Star::default(),
            dialog: None,
            dialog_focus: cx.focus_handle(),
            own,
            bookmark_name,
            group_name,
            find: None,
            find_input,
            tab_scroll: ScrollHandle::new(),
            viewport: Size::default(),
            _subscriptions: vec![
                typing, searching, appearance, naming, grouping, finding, shared, activation,
                moved, closing,
            ],
        };
        browser.reveal_active_tab(window, cx);
        browser
    }

    /// The window has another place, size, state or monitor.
    fn window_moved(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A smaller window may push the active tab out of view.
        let viewport = window.viewport_size();
        if viewport != self.viewport {
            self.viewport = viewport;
            self.unfolded_over &= Self::narrow(window);
            self.reveal_active_tab(window, cx);
        }
        frame::used(
            frame::Place::Main,
            Frame::of(window, cx),
            Some(frame::Column {
                width: self.column,
                folded: self.folded,
            }),
            cx,
        );
    }

    /// The contexts the keys know the window by: what is open decides which
    /// keys act.
    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        if self.first.is_some() {
            context.add("FirstLaunch");
            return context;
        }
        context.add("Browser");
        if self.over.is_some() || self.find.is_some() || self.dialog.is_some() {
            context.add("Dismissable");
        }
        if self.dialog.is_some() {
            context.add("Dialog");
        }
        if matches!(self.over, Some(Over::Menu | Over::Tab(_))) {
            context.add("Menu");
        }
        context
    }

    /// The title in the taskbar: the page, then the program; a private
    /// window says so.
    fn window_title(&self) -> String {
        let mark = if self.private { " (private)" } else { "" };
        format!(
            "{} - {}{mark}",
            self.tabs.active().name(),
            crate::config::PRODUCT_NAME
        )
    }

    /// What all windows share, as it is now.
    fn data<'a>(&self, cx: &'a App) -> &'a Store {
        self.store.read(cx)
    }

    /// Changes what all windows share; every window draws again.
    fn edit<R>(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Store) -> R) -> R {
        self.store.update(cx, |store, cx| {
            let result = change(store);
            cx.notify();
            result
        })
    }

    /// The host of the site in the active tab; a page of the browser has none.
    fn active_host(&self) -> Option<&str> {
        self.tabs.active().site_address().map(host)
    }
}

impl Render for Browser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        window.set_window_title(&self.window_title());
        // A press that closed a popover has been handled by now.
        self.press_closed = None;
        let body = div()
            .id("browser")
            .relative()
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .bg(hsla(p.ground))
            .text_color(hsla(p.text))
            .text_size(px(13.))
            // The edge of the tab column and the knob of the zoom follow the
            // pointer until they are let go.
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.drag_column(event.position.x, cx);
                this.slide_zoom(event.position.x, cx);
                this.draw_gesture(event, cx);
            }))
            // A gesture ends wherever the button is let go, over the page or not.
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| this.end_gesture(window, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.end_drag(window, cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.end_drag(window, cx)),
            )
            .children(self.first.is_none().then(|| self.tab_column(window, cx)))
            .children(self.first.is_none().then(|| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(self.toolbar(window, cx))
                    .child(self.sheet(window, cx))
                    .child(self.status_bar(window, cx))
            }))
            .children(
                self.first
                    .is_some()
                    .then(|| self.first_launch_view(window, cx).flex_1().min_w_0()),
            )
            .children(self.column_popover(window, cx))
            .children(self.gesture_trail(cx))
            .children(self.dialog_view(window, cx));
        self.handle_keys(body, cx)
    }
}
