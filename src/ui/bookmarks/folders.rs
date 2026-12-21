//! The column of folders: "All bookmarks" first, each folder a row with its
//! count, renamed in place by a double click.

use super::BookmarksWindow;
use super::dialogs::BookmarkDialog;
use super::list::Dragged;
use crate::ui::theme::{CORNER, hsla, palette, tabular_numbers};
use crate::ui::{Cut, hint, own, small_icon_button};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const WIDTH: Pixels = px(220.);
const NARROW_WIDTH: Pixels = px(180.);
const ROW: Pixels = px(34.);
/// The group the button of a folder row that shows under the pointer is in.
const GROUP: &str = "folder-row";

impl BookmarksWindow {
    pub(super) fn folder_column(&self, narrow: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let data = self.data(cx);
        let total = data.bookmarks.total();
        let counts: Vec<(String, usize)> = data
            .bookmarks
            .folders()
            .iter()
            .map(|folder| (folder.name.clone(), folder.entries.len()))
            .collect();
        let all = self.folder_pill(None, "All bookmarks".into(), total, cx);
        let rows = counts
            .into_iter()
            .enumerate()
            .map(|(at, (name, count))| self.folder_pill(Some(at), name, count, cx));
        div()
            .id("bookmarks-folders")
            .debug_selector(|| "bookmarks-folders".into())
            .w(if narrow { NARROW_WIDTH } else { WIDTH })
            .h_full()
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(3.))
            .pl(px(10.))
            .pr(px(8.))
            .pb(px(10.))
            .overflow_y_scroll()
            .child(all)
            .children(rows)
    }

    /// One row: the name, or the field the name is typed in, and the count.
    fn folder_pill(
        &self,
        at: Option<usize>,
        name: String,
        count: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        // A search looks through all folders, so none but the whole is on show.
        let chosen = if self.searching(cx) {
            at.is_none()
        } else {
            self.folder == at
        };
        let renaming = at.is_some() && self.renaming == at;
        let key = at.map_or("all".to_string(), |at| at.to_string());
        let selector = format!("folder-{key}");
        let label = if renaming {
            div()
                .flex_1()
                .min_w_0()
                .key_context("Editor")
                .child(
                    Input::new(&self.rename)
                        .appearance(false)
                        .bordered(false)
                        .focus_bordered(false)
                        .px_0()
                        .text_size(px(13.)),
                )
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_w_0()
                .cut()
                .child(name)
                .into_any_element()
        };
        let remove = at.map(|at| {
            small_icon_button(format!("folder-remove-{at}"), "close", cx)
                .tooltip(hint("Remove folder"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.ask_to_remove_folder(at, window, cx);
                }))
        });
        div()
            .id(("bookmarks-folder", at.unwrap_or(usize::MAX)))
            .debug_selector(move || selector)
            .group(GROUP)
            .h(ROW)
            .pl(px(14.))
            .pr(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .rounded(CORNER)
            .cursor_pointer()
            .when(chosen, |row| row.bg(hsla(p.select)))
            .when(!chosen, |row| {
                row.hover(move |style| style.bg(hsla(p.hover)))
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    if let Some(at) = at {
                        this.start_rename(at, window, cx);
                    }
                } else {
                    this.show_folder(at, window, cx);
                }
            }))
            // A page dropped on a folder moves into it.
            .when_some(at, |row, at| {
                row.drag_over::<Dragged>(move |style, _, _, _| style.bg(hsla(p.select)))
                    .on_drop(cx.listener(move |this, dragged: &Dragged, _, cx| {
                        this.move_into(&dragged.address, at, cx);
                    }))
            })
            .child(label)
            .child(
                div()
                    .debug_selector(move || format!("folder-count-{key}"))
                    .flex_none()
                    .font_features(tabular_numbers())
                    .text_color(hsla(p.muted))
                    .child(count.to_string()),
            )
            // "All bookmarks" has no button, but keeps its room: the counts stand
            // in one column.
            .child(match remove {
                Some(button) => own::on_hover_in(GROUP, button),
                None => div().size(px(28.)).flex_none(),
            })
    }

    /// A press on a folder: its pages show, and the search is left.
    pub(super) fn show_folder(
        &mut self,
        folder: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.folder = folder;
        self.chosen = None;
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// "Add folder": a folder with a name of its own, ready to be renamed.
    pub(super) fn add_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self.edit(cx, |store| store.bookmarks.add_folder());
        self.show_folder(Some(at), window, cx);
        self.start_rename(at, window, cx);
    }

    pub(super) fn start_rename(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(name) = self
            .data(cx)
            .bookmarks
            .folders()
            .get(at)
            .map(|folder| folder.name.clone())
        else {
            return;
        };
        self.renaming = Some(at);
        self.rename.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
        cx.notify();
    }

    /// Enter, or the field losing the keys: the typed name is kept.
    pub(super) fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.renaming.take() else {
            return;
        };
        let name = self.rename.read(cx).value().to_string();
        self.edit(cx, |store| store.bookmarks.rename_folder(at, &name));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// A page dragged to a folder.
    fn move_into(&mut self, address: &str, folder: usize, cx: &mut Context<Self>) {
        let address = address.to_string();
        self.edit(cx, |store| store.bookmarks.move_to(&address, folder));
    }

    /// An empty folder goes at once; one with pages asks first.
    fn ask_to_remove_folder(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self
            .data(cx)
            .bookmarks
            .folders()
            .get(at)
            .map(|folder| folder.entries.len());
        match count {
            Some(0) => self.remove_folder(at, cx),
            Some(_) => self.show_dialog(BookmarkDialog::RemoveFolder(at), window, cx),
            None => {}
        }
    }

    pub(super) fn remove_folder(&mut self, at: usize, cx: &mut Context<Self>) {
        self.edit(cx, |store| store.bookmarks.remove_folder(at));
        self.folder = match self.folder {
            Some(shown) if shown == at => None,
            Some(shown) if shown > at => Some(shown - 1),
            other => other,
        };
        self.chosen = None;
        cx.notify();
    }
}
