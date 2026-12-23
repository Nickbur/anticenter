//! The window of the bookmarks (spec 4): the folders on the left, the pages
//! of the folder on a sheet, a search field over all of them. One window in
//! the program.

mod dialogs;
mod folders;
mod list;

use super::frame;
use super::keys::{
    BookmarkNext, BookmarkOpen, BookmarkOpenInTab, BookmarkPrevious, BookmarkRemove,
    DialogNextField, DialogPreviousField, Dismiss,
};
use super::sheet::corners;
use super::store::Store;
use super::theme::{self, hsla, palette};
use super::toolbar::window_buttons;
use super::windows;
use super::{GAP, drag_area, own, text_button};
use crate::launch::Show;
use crate::model::bookmarks::Removed;
use crate::window_frame::Frame;
use dialogs::BookmarkDialog;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const TITLE_ROW: Pixels = px(48.);
/// Under this width of the window the folders and the rows give room to the
/// names of the pages.
const NARROW_BELOW: f32 = 760.;
/// How long "Undo" stays under the list.
const UNDO_FOR: Duration = Duration::from_secs(6);

/// A removed bookmark that can still come back.
struct Undo {
    removed: Removed,
    /// Takes "Undo" away after `UNDO_FOR`; dropped with it.
    _timer: Option<Task<()>>,
}

pub struct BookmarksWindow {
    store: Entity<Store>,
    /// The folder on show; `None` is "All bookmarks".
    pub(in crate::ui) folder: Option<usize>,
    pub(in crate::ui) search: Entity<InputState>,
    /// The page the keys act on, by its address.
    pub(in crate::ui) chosen: Option<String>,
    /// The folder whose name is being typed in place.
    pub(in crate::ui) renaming: Option<usize>,
    pub(in crate::ui) rename: Entity<InputState>,
    undo: Option<Undo>,
    dialog: Option<BookmarkDialog>,
    focus: FocusHandle,
    dialog_focus: FocusHandle,
    edit_name: Entity<InputState>,
    edit_address: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl BookmarksWindow {
    pub fn new(store: Entity<Store>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search bookmarks"));
        let rename = cx.new(|cx| InputState::new(window, cx));
        let edit_name = cx.new(|cx| InputState::new(window, cx));
        let edit_address = cx.new(|cx| InputState::new(window, cx));
        let searching = cx.subscribe(&search, |this, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                this.chosen = None;
                cx.notify();
            }
        });
        let renaming = cx.subscribe_in(&rename, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } | InputEvent::Blur => {
                this.finish_rename(window, cx);
            }
            _ => {}
        });
        let editing = [&edit_name, &edit_address].map(|field| {
            cx.subscribe_in(field, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.accept_dialog(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            })
        });
        let shared = cx.observe(&store, |this, _, cx| {
            this.keep_valid(cx);
            cx.notify();
        });
        let moved = cx.observe_window_bounds(window, |_, window, cx| {
            windows::bookmarks_moved(Frame::of(window, cx), cx);
        });
        let closing = cx.on_release(|_, cx| frame::write(cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut subscriptions = vec![searching, renaming, shared, moved, closing];
        subscriptions.extend(editing);
        BookmarksWindow {
            store,
            folder: None,
            search,
            chosen: None,
            renaming: None,
            rename,
            undo: None,
            dialog: None,
            focus,
            dialog_focus: cx.focus_handle(),
            edit_name,
            edit_address,
            _subscriptions: subscriptions,
        }
    }

    /// A state a scenario asks for, reached as the user would reach it.
    pub fn show_scene(&mut self, show: Show, window: &mut Window, cx: &mut Context<Self>) {
        let address_in = |this: &Self, folder: usize, cx: &App| {
            this.data(cx)
                .bookmarks
                .folders()
                .get(folder)
                .and_then(|folder| folder.entries.first())
                .map(|bookmark| bookmark.entry.address.clone())
        };
        match show {
            Show::BookmarksSearch(text) => {
                self.search
                    .update(cx, |input, cx| input.set_value(text, window, cx));
            }
            Show::BookmarksEmptyFolder => {
                let empty = self
                    .data(cx)
                    .bookmarks
                    .folders()
                    .iter()
                    .position(|folder| folder.entries.is_empty());
                self.show_folder(empty, window, cx);
            }
            Show::BookmarksEdit => {
                if let Some(address) = address_in(self, 0, cx) {
                    self.edit_bookmark(&address, window, cx);
                }
            }
            Show::BookmarksUndo => {
                if let Some(address) = address_in(self, 1, cx) {
                    self.remove_bookmark(&address, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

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

    fn searching(&self, cx: &App) -> bool {
        !self.query(cx).is_empty()
    }

    fn query(&self, cx: &App) -> String {
        self.search.read(cx).value().trim().to_string()
    }

    /// A folder or a page that another window removed is not on show.
    fn keep_valid(&mut self, cx: &App) {
        let data = self.data(cx);
        if self
            .folder
            .is_some_and(|at| at >= data.bookmarks.folders().len())
        {
            self.folder = None;
        }
        if self
            .chosen
            .as_deref()
            .is_some_and(|a| !data.bookmarks.contains(a))
        {
            self.chosen = None;
        }
    }

    /// The key context: what is open decides which keys act.
    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        context.add("Bookmarks");
        if self.dialog.is_some() {
            context.add("Dialog");
            context.add("Dismissable");
        }
        if self.renaming.is_some() {
            context.add("Renaming");
        }
        context
    }

    /// Escape: the question closes first, then the rename.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.is_some() {
            self.close_dialog(window, cx);
        } else if self.renaming.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// The title row: the name, the search over all folders, "Add folder"
    /// and the buttons of the window.
    fn title_row(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        div()
            .h(TITLE_ROW)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            // The three buttons of a macOS window stand over the title.
            .pl(px(if cfg!(target_os = "macos") { 78. } else { 18. }))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Bookmarks"),
            )
            .child(
                own::search_field("bookmarks-search", &self.search, window, cx)
                    .h(px(34.))
                    .text_size(px(13.)),
            )
            .child(
                text_button("bookmarks-add-folder", "Add folder", cx)
                    .on_click(cx.listener(|this, _, window, cx| this.add_folder(window, cx))),
            )
            .child(drag_area("drag-bookmarks").flex_none().w(px(12.)).h_full())
            .when(!cfg!(target_os = "macos"), |bar| {
                bar.child(window_buttons(window, cx))
            })
    }
}

impl Render for BookmarksWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        window.set_window_title(&format!("Bookmarks - {}", crate::config::PRODUCT_NAME));
        let narrow = f32::from(window.viewport_size().width) < NARROW_BELOW;
        let sheet = div()
            .id("bookmarks-sheet")
            .debug_selector(|| "bookmarks-sheet".into())
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .mr(GAP)
            .mb(GAP)
            .child(
                div()
                    .size_full()
                    .rounded(theme::CORNER)
                    .overflow_hidden()
                    .bg(hsla(p.surface))
                    .child(self.list_view(narrow, cx)),
            )
            .child(corners(p.ground))
            .children(self.undo_bar(cx));
        let dialog = self.dialog_view(window, cx);
        div()
            .id("bookmarks")
            .debug_selector(|| "bookmarks".into())
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(hsla(p.ground))
            .text_color(hsla(p.text))
            .text_size(px(13.))
            .on_action(cx.listener(|this, _: &BookmarkOpen, _, cx| this.open_chosen(false, cx)))
            .on_action(cx.listener(|this, _: &BookmarkOpenInTab, _, cx| {
                this.open_chosen(true, cx);
            }))
            .on_action(cx.listener(|this, _: &BookmarkRemove, _, cx| this.remove_chosen(cx)))
            .on_action(cx.listener(|this, _: &BookmarkNext, _, cx| this.choose_next(1, cx)))
            .on_action(cx.listener(|this, _: &BookmarkPrevious, _, cx| this.choose_next(-1, cx)))
            .on_action(cx.listener(|this, _: &Dismiss, window, cx| this.dismiss(window, cx)))
            .on_action(cx.listener(|this, _: &DialogNextField, window, cx| {
                this.dialog_tab(false, window, cx);
            }))
            .on_action(cx.listener(|this, _: &DialogPreviousField, window, cx| {
                this.dialog_tab(true, window, cx);
            }))
            .child(self.title_row(window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.folder_column(narrow, cx))
                    .child(sheet),
            )
            .children(dialog)
    }
}
