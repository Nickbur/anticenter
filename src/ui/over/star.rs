//! The star at the end of the address field and the editor of a bookmark.

use super::{Over, frame, heading};
use crate::model::tabs::host;
use crate::ui::command::Command;
use crate::ui::theme::{CORNER, hsla, palette};
use crate::ui::{Browser, Cut, carved, hint, text_button, text_field};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The folders list scrolls past this height.
const FOLDERS_HEIGHT: Pixels = px(160.);

/// The state of the editor that is not in the bookmarks themselves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Star {
    /// The page was bookmarked by this press, not before it.
    pub fresh: bool,
    /// The folder that is chosen; the bookmark moves there on Save.
    pub folder: usize,
}

impl Browser {
    /// The star and the editor under it. The field has no star on a page
    /// without an address.
    pub(in crate::ui) fn star(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let p = palette(cx);
        let address = self.tabs.active().site_address()?;
        let marked = self.data(cx).bookmarks.contains(address);
        let icon = if marked { "star-filled" } else { "star" };
        let colour = if marked { p.text } else { p.muted };
        let button = self
            .field_button("star", Over::Star, cx)
            .when(!self.is_open(Over::Star), |button| {
                button.tooltip(hint(Command::Bookmark.hint()))
            })
            .child(carved(icon, 16., hsla(colour), p));
        Some(self.hung_in_field(Over::Star, button, || self.editor(window, cx)))
    }

    /// Adds the page to the folder used last, unless it is in one already,
    /// and opens the editor.
    pub(in crate::ui) fn bookmark_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.tabs.active();
        let Some(address) = tab.site_address().map(String::from) else {
            return;
        };
        let title = tab.name().to_string();
        let fresh = !self.data(cx).bookmarks.contains(&address);
        let today = self.data(cx).clock.today();
        let folder = self.edit(cx, |store| store.bookmarks.add(&title, &address, today));
        let name = self
            .data(cx)
            .bookmarks
            .title_of(&address)
            .unwrap_or(&title)
            .to_string();
        self.open_over(Over::Star, window, cx);
        self.star = Star { fresh, folder };
        self.bookmark_name.update(cx, |input, cx| {
            input.set_value(name, window, cx);
            input.select_all(window, cx);
            input.focus(window, cx);
        });
    }

    fn editor(&self, window: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let title = if self.star.fresh {
            "Bookmark saved"
        } else {
            "Edit bookmark"
        };
        let names: Vec<String> = self
            .data(cx)
            .bookmarks
            .folders()
            .iter()
            .map(|folder| folder.name.clone())
            .collect();
        let folders = names
            .iter()
            .enumerate()
            .map(|(at, name)| self.folder_row(at, name, cx))
            .collect::<Vec<_>>();
        frame("star-editor", 300., 12., window, cx)
            .key_context("Editor")
            .gap(px(12.))
            .child(heading(title))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(hsla(p.muted))
                            .child("Name"),
                    )
                    .child(text_field(&self.bookmark_name, window, cx)),
            )
            .child(
                div()
                    .id("star-folders")
                    .debug_selector(|| "star-folders".into())
                    .max_h(FOLDERS_HEIGHT)
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(folders),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        text_button("star-remove", "Remove bookmark", cx)
                            .text_color(hsla(p.danger))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.remove_bookmark(window, cx);
                            })),
                    )
                    .child(text_button("star-save", "Save", cx).on_click(
                        cx.listener(|this, _, window, cx| this.save_bookmark(window, cx)),
                    )),
            )
    }

    fn folder_row(&self, at: usize, name: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let chosen = self.star.folder == at;
        div()
            .id(("star-folder", at))
            .debug_selector(move || format!("star-folder-{at}"))
            .h(px(32.))
            .px(px(10.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .rounded(CORNER)
            .cursor_pointer()
            .when(chosen, |row| row.bg(hsla(p.select)))
            .when(!chosen, |row| {
                row.hover(move |style| style.bg(hsla(p.hover)))
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                this.star.folder = at;
                cx.notify();
            }))
            .child(div().size(px(16.)).flex_none().when(chosen, |slot| {
                slot.child(carved("check", 16., hsla(p.text), p))
            }))
            .child(div().min_w_0().cut().child(name.to_string()))
    }

    /// Keeps the name and the folder the editor shows.
    pub(in crate::ui) fn save_bookmark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(address) = self.tabs.active().address.clone() {
            let typed = self.bookmark_name.read(cx).value().trim().to_string();
            let name = if typed.is_empty() {
                host(&address).to_string()
            } else {
                typed
            };
            let folder = self.star.folder;
            self.edit(cx, |store| {
                store.bookmarks.rename(&address, &name);
                store.bookmarks.move_to(&address, folder);
            });
        }
        self.close_over(window, cx);
    }

    fn remove_bookmark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(address) = self.tabs.active().address.clone() {
            self.edit(cx, |store| store.bookmarks.remove(&address));
        }
        self.close_over(window, cx);
    }
}
