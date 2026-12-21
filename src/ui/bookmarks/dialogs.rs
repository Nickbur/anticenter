//! The questions over the bookmarks window: editing a page and removing a
//! folder that is not empty.

use super::BookmarksWindow;
use crate::model::bookmarks::Refused;
use crate::model::tabs::host;
use crate::model::text::counted;
use crate::ui::choice_row;
use crate::ui::dialog::{Content, dialog_box, note};
use crate::ui::own::labelled;
use crate::ui::theme::{hsla, palette};
use gpui_kit::component::input::InputState;
use gpui_kit::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BookmarkDialog {
    /// A page being changed, by the address it has now. The errors under the
    /// fields show once Save was pressed.
    Edit {
        address: String,
        folder: usize,
        pressed_save: bool,
    },
    RemoveFolder(usize),
}

impl BookmarksWindow {
    pub(super) fn show_dialog(
        &mut self,
        dialog: BookmarkDialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.renaming = None;
        self.dialog = Some(dialog);
        match self.dialog_fields().first() {
            Some(field) => field.update(cx, |input, cx| input.focus(window, cx)),
            None => window.focus(&self.dialog_focus, cx),
        }
        cx.notify();
    }

    pub(super) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// The fields the keys walk through, top to bottom.
    fn dialog_fields(&self) -> Vec<Entity<InputState>> {
        match self.dialog {
            Some(BookmarkDialog::Edit { .. }) => {
                vec![self.edit_name.clone(), self.edit_address.clone()]
            }
            _ => Vec::new(),
        }
    }

    /// Tab and Shift+Tab: the next field of the dialog, around its ends.
    pub(super) fn dialog_tab(
        &mut self,
        backwards: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fields = self.dialog_fields();
        if fields.is_empty() {
            return;
        }
        let now = fields
            .iter()
            .position(|field| field.read(cx).focus_handle(cx).is_focused(window));
        let count = fields.len();
        let at = match (now, backwards) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(at), false) => (at + 1) % count,
            (Some(at), true) => (at + count - 1) % count,
        };
        fields[at].update(cx, |input, cx| input.focus(window, cx));
    }

    /// The pencil of a row: the dialog with the page's name, address and
    /// folder.
    pub(super) fn edit_bookmark(
        &mut self,
        address: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let data = self.data(cx);
        let (Some(folder), Some(title)) = (
            data.bookmarks.folder_of(address),
            data.bookmarks.title_of(address).map(String::from),
        ) else {
            return;
        };
        self.edit_name
            .update(cx, |input, cx| input.set_value(title, window, cx));
        self.edit_address.update(cx, |input, cx| {
            input.set_value(address.to_string(), window, cx)
        });
        self.show_dialog(
            BookmarkDialog::Edit {
                address: address.to_string(),
                folder,
                pressed_save: false,
            },
            window,
            cx,
        );
    }

    /// The main button, and Enter.
    pub(super) fn accept_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.dialog.clone() {
            Some(BookmarkDialog::Edit {
                address, folder, ..
            }) => {
                self.save_edit(&address, folder, window, cx);
            }
            Some(BookmarkDialog::RemoveFolder(at)) => {
                self.remove_folder(at, cx);
                self.close_dialog(window, cx);
            }
            None => {}
        }
    }

    /// Save: an address that is missing or in use keeps the dialog open and
    /// says so.
    fn save_edit(
        &mut self,
        address: &str,
        folder: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typed = self.edit_address.read(cx).value().trim().to_string();
        let name = self.edit_name.read(cx).value().trim().to_string();
        let name = if name.is_empty() {
            host(&typed).to_string()
        } else {
            name
        };
        let from = address.to_string();
        let result = self.edit(cx, |store| {
            store.bookmarks.edit(&from, &name, &typed, folder)
        });
        match result {
            Ok(()) => {
                if self.chosen.as_deref() == Some(address) {
                    self.chosen = Some(typed);
                }
                self.close_dialog(window, cx);
            }
            Err(_) => {
                self.dialog = Some(BookmarkDialog::Edit {
                    address: from,
                    folder,
                    pressed_save: true,
                });
                self.edit_address
                    .update(cx, |input, cx| input.focus(window, cx));
                cx.notify();
            }
        }
    }

    /// The box over the sheet, while a question is open.
    pub(super) fn dialog_view(&self, window: &Window, cx: &mut Context<Self>) -> Option<Deferred> {
        let dialog = self.dialog.clone()?;
        let content = match &dialog {
            BookmarkDialog::Edit {
                address,
                folder,
                pressed_save,
            } => self.edit_content(address, *folder, *pressed_save, window, cx),
            BookmarkDialog::RemoveFolder(at) => self.remove_folder_content(*at, cx),
        };
        Some(dialog_box(
            content,
            &self.dialog_focus,
            true,
            BookmarksWindow::accept_dialog,
            BookmarksWindow::close_dialog,
            window,
            cx,
        ))
    }

    /// What is wrong with the address typed for the page `address`.
    fn problem(&self, address: &str, typed: &str, cx: &App) -> Option<Refused> {
        if typed.is_empty() {
            Some(Refused::NoAddress)
        } else if typed != address && self.data(cx).bookmarks.contains(typed) {
            Some(Refused::Taken)
        } else {
            None
        }
    }

    fn edit_content(
        &self,
        address: &str,
        folder: usize,
        pressed_save: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Content {
        let p = palette(cx);
        let typed = self.edit_address.read(cx).value().trim().to_string();
        let error = pressed_save
            .then(|| self.problem(address, &typed, cx))
            .flatten()
            .map(refusal);
        let names: Vec<String> = self
            .data(cx)
            .bookmarks
            .folders()
            .iter()
            .map(|folder| folder.name.clone())
            .collect();
        let choices = names.into_iter().enumerate().map(|(at, name)| {
            choice_row(format!("edit-folder-{at}"), name, at == folder, p).on_click(cx.listener(
                move |this, _, _, cx| {
                    if let Some(BookmarkDialog::Edit { folder, .. }) = &mut this.dialog {
                        *folder = at;
                    }
                    cx.notify();
                },
            ))
        });
        let body = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(labelled("Name", &self.edit_name, None, window, cx))
            .child(labelled("Address", &self.edit_address, error, window, cx))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(hsla(p.muted))
                    .child("Folder"),
            )
            .child(
                div()
                    .id("edit-folders")
                    .debug_selector(|| "edit-folders".into())
                    .flex()
                    .flex_col()
                    .overflow_y_scroll()
                    .children(choices),
            );
        Content {
            heading: "Edit bookmark".into(),
            body: body.into_any_element(),
            accept: "Save bookmark",
            danger: false,
            enabled: true,
        }
    }

    pub(in crate::ui) fn remove_folder_content(&self, at: usize, cx: &App) -> Content {
        let (name, count) = self
            .data(cx)
            .bookmarks
            .folders()
            .get(at)
            .map_or((String::new(), 0), |folder| {
                (folder.name.clone(), folder.entries.len())
            });
        Content {
            heading: format!(
                "Remove the folder \"{name}\" and its {}?",
                counted(count as u32, "bookmark", "bookmarks")
            )
            .into(),
            body: note("You won't be able to restore them.", cx).into_any_element(),
            accept: "Remove folder",
            danger: true,
            enabled: true,
        }
    }
}

/// Why an edit was refused, in words under the address.
fn refusal(why: Refused) -> &'static str {
    match why {
        Refused::NoAddress => "Enter an address",
        Refused::Taken => "Another bookmark has this address",
    }
}
