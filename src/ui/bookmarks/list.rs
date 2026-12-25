//! The pages on the sheet, the search results, the empty states and the
//! "Undo" that follows a removal.

use super::{BookmarksWindow, UNDO_FOR, Undo};
use crate::model::bookmarks::Hit;
use crate::model::clock::date_text;
use crate::model::tabs::{first_letter, host};
use crate::ui::theme::{CORNER, Palette, hsla, palette, tabular_numbers};
use crate::ui::windows;
use crate::ui::{Cut, DragPreview, disc, hint, own, small_icon_button, text_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const ROW: Pixels = px(44.);
const HOST_WIDTH: f32 = 140.;
/// In a narrow window the host is this wide and the name keeps at least
/// `TITLE_LEAST`.
const HOST_NARROW: f32 = 96.;
const TITLE_LEAST: f32 = 110.;
const FOLDER_WIDTH: f32 = 80.;
/// Holds "30 September 2026", the widest date, in the system font of macOS and
/// of Windows.
const DATE_WIDTH: f32 = 132.;
/// The group the buttons of a row that show under the pointer are in.
const GROUP: &str = "bookmark-row";

/// A page picked up to be dropped on a folder.
#[derive(Clone)]
pub(super) struct Dragged {
    pub address: String,
    title: String,
}

/// What a row shows of one bookmark.
struct Line {
    title: String,
    address: String,
    folder: String,
    added: String,
}

impl BookmarksWindow {
    /// The pages that are on show: those of the folder, or what the search
    /// found in every folder.
    fn shown(&self, cx: &App) -> Vec<Line> {
        let data = self.data(cx);
        let query = self.query(cx);
        let hits: Vec<Hit> = if query.is_empty() {
            data.bookmarks.search("", self.folder)
        } else {
            data.bookmarks.search(&query, None)
        };
        hits.into_iter()
            .map(|hit| Line {
                title: hit.bookmark.entry.title.clone(),
                address: hit.bookmark.entry.address.clone(),
                folder: data.bookmarks.folders()[hit.folder].name.clone(),
                added: date_text(hit.bookmark.added),
            })
            .collect()
    }

    pub(super) fn list_view(&mut self, narrow: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let query = self.query(cx);
        let lines = self.shown(cx);
        let with_folder = !query.is_empty();
        let body = if !lines.is_empty() {
            let rows = lines
                .iter()
                .enumerate()
                .map(|(at, line)| self.bookmark_row(at, line, with_folder && !narrow, narrow, cx));
            div()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(hsla(p.line))
                .children(rows)
                .into_any_element()
        } else if !query.is_empty() {
            own::nothing_found(
                "bookmarks-nothing-found",
                "bookmarks-clear-search",
                &query,
                &self.search,
                cx,
            )
            .into_any_element()
        } else if self.folder.is_some() {
            empty_folder("This folder is empty", cx)
        } else {
            empty_folder("No bookmarks yet", cx)
        };
        div()
            .id("bookmarks-list")
            .debug_selector(|| "bookmarks-list".into())
            .size_full()
            .overflow_y_scroll()
            .px(px(8.))
            .py(px(8.))
            .text_color(hsla(p.text))
            .child(body)
    }

    fn bookmark_row(
        &self,
        at: usize,
        line: &Line,
        with_folder: bool,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let chosen = self.chosen.as_deref() == Some(line.address.as_str());
        let address = line.address.clone();
        let title = line.title.clone();
        let edit = {
            let address = line.address.clone();
            small_icon_button(format!("bookmark-edit-{at}"), "pencil", cx)
                .tooltip(hint("Edit bookmark"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.edit_bookmark(&address, window, cx);
                }))
        };
        let remove = {
            let address = line.address.clone();
            small_icon_button(format!("bookmark-remove-{at}"), "trash", cx)
                .tooltip(hint("Remove bookmark"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.remove_bookmark(&address, cx);
                }))
        };
        let opened = address.clone();
        let picked = Dragged {
            address: address.clone(),
            title: title.clone(),
        };
        div()
            .id(("bookmark", at))
            .debug_selector(move || format!("bookmark-{at}"))
            .group(GROUP)
            .h(ROW)
            .px(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .border_b_1()
            .border_color(hsla(p.line))
            .cursor_pointer()
            .when(chosen, |row| row.bg(hsla(p.select)))
            .when(!chosen, |row| {
                row.hover(move |style| style.bg(hsla(p.hover)))
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.chosen = Some(address.clone());
                window.focus(&this.focus, cx);
                if event.click_count() == 2 {
                    this.open_page(&opened, event.modifiers().secondary(cx), cx);
                }
                cx.notify();
            }))
            .on_drag(picked, |dragged, taken_at, _, cx| {
                let title = dragged.title.clone();
                cx.new(|_| DragPreview { title, taken_at })
            })
            .child(disc(first_letter(host(&line.address)), cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(if narrow { TITLE_LEAST } else { 0. }))
                    .cut()
                    .child(line.title.clone()),
            )
            .map(|row| {
                // The text sits in a box of its own, as wide as it is, so a
                // test can hold it to its column.
                let date = div()
                    .w(px(DATE_WIDTH))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .font_features(tabular_numbers())
                    .text_color(hsla(p.muted))
                    .child(
                        div()
                            .debug_selector(move || format!("bookmark-date-{at}"))
                            .flex_none()
                            .whitespace_nowrap()
                            .child(line.added.clone()),
                    );
                let host_width = if narrow { HOST_NARROW } else { HOST_WIDTH };
                let host = muted(p, host_width, host(&line.address).to_string())
                    .debug_selector(move || format!("bookmark-host-{at}"));
                if narrow {
                    // The title keeps its room: the date, which never changes
                    // in width, goes first and the host gives way.
                    row.child(date).child(host)
                } else {
                    row.child(host)
                        .when(with_folder, |row| {
                            row.child(muted(p, FOLDER_WIDTH, line.folder.clone()))
                        })
                        .child(date)
                }
            })
            .child(own::on_hover_in(
                GROUP,
                div().flex().child(edit).child(remove),
            ))
    }

    /// Enter, or a double click: the page opens in the window used last, with
    /// the main key held in a tab of its own.
    pub(super) fn open_chosen(&mut self, in_tab: bool, cx: &mut Context<Self>) {
        if let Some(address) = self.chosen.clone() {
            self.open_page(&address, in_tab, cx);
        }
    }

    fn open_page(&mut self, address: &str, in_tab: bool, cx: &mut Context<Self>) {
        windows::show_page(address, in_tab, cx);
    }

    /// Up and Down: the chosen page moves, and the first is chosen when none was.
    pub(super) fn choose_next(&mut self, step: isize, cx: &mut Context<Self>) {
        let lines = self.shown(cx);
        if lines.is_empty() {
            return;
        }
        let now = self
            .chosen
            .as_deref()
            .and_then(|chosen| lines.iter().position(|line| line.address == chosen));
        let at = match now {
            None if step < 0 => lines.len() - 1,
            None => 0,
            Some(at) => (at as isize + step).clamp(0, lines.len() as isize - 1) as usize,
        };
        self.chosen = Some(lines[at].address.clone());
        cx.notify();
    }

    /// Delete, or the button of a row: the page goes, and "Undo" stays for a
    /// while.
    pub(super) fn remove_bookmark(&mut self, address: &str, cx: &mut Context<Self>) {
        let address = address.to_string();
        let Some(removed) = self.edit(cx, |store| store.bookmarks.take(&address)) else {
            return;
        };
        if self.chosen.as_deref() == Some(address.as_str()) {
            self.chosen = None;
        }
        // A window frozen for a picture keeps "Undo" on show.
        let timer = if self.data(cx).frozen {
            None
        } else {
            Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(UNDO_FOR).await;
                this.update(cx, |this, cx| {
                    this.undo = None;
                    cx.notify();
                })
                .ok();
            }))
        };
        self.undo = Some(Undo {
            removed,
            _timer: timer,
        });
        cx.notify();
    }

    pub(super) fn remove_chosen(&mut self, cx: &mut Context<Self>) {
        if let Some(address) = self.chosen.clone() {
            self.remove_bookmark(&address, cx);
        }
    }

    /// "Undo": the page comes back where it stood.
    fn undo_removal(&mut self, cx: &mut Context<Self>) {
        if let Some(undo) = self.undo.take() {
            self.edit(cx, |store| store.bookmarks.put_back(undo.removed));
        }
        cx.notify();
    }

    /// "Bookmark removed" with "Undo", at the bottom of the sheet.
    pub(super) fn undo_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.undo.as_ref()?;
        let p = palette(cx);
        Some(
            div()
                .debug_selector(|| "bookmarks-undo".into())
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(16.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .h(px(44.))
                        .pl(px(18.))
                        .pr(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .rounded(CORNER)
                        .bg(hsla(p.field))
                        .border_1()
                        .border_color(hsla(p.line))
                        .child("Bookmark removed")
                        .child(
                            text_button("bookmarks-undo-button", "Undo", cx)
                                .on_click(cx.listener(|this, _, _, cx| this.undo_removal(cx))),
                        ),
                ),
        )
    }
}

/// A line of `muted` text that gives way to the title.
fn muted(p: Palette, width: f32, text: String) -> Div {
    div()
        .w(px(width))
        .min_w_0()
        .flex_shrink(1.)
        .cut()
        .text_color(hsla(p.muted))
        .child(text)
}

fn empty_folder(heading: &'static str, cx: &App) -> AnyElement {
    own::empty(
        "bookmarks-empty",
        heading,
        "Press the star in the address field to keep a page here.",
        None,
        cx,
    )
    .into_any_element()
}
