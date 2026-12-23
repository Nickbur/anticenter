//! The question over the window: one box in the middle, the window under it
//! veiled. Escape and "Cancel" close it, Enter presses the main button, and
//! the keys stay inside it until it is closed.

use super::motion::{From, appear};
use super::own::{ClearChoice, PasswordForm, Secret};
use super::relief::{Lift, Relief};
use super::theme::{CORNER, hsla, palette};
use super::{Answers, Browser, Cut};
use crate::model::history::Span;
use crate::model::report;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const WIDTH: f32 = 420.;
const PADDING: f32 = 20.;
/// The box keeps this far from the edges of the window.
const EDGE: f32 = 16.;

/// The dialog that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Dialog {
    ClearHistory(Span),
    /// "Clear browsing data" of the settings: what and how far back.
    ClearData(ClearChoice),
    DeletePassword(u64),
    /// A login being added (`None`) or changed. The errors under the fields
    /// show once Save was pressed.
    Password {
        id: Option<u64>,
        pressed_save: bool,
    },
    /// The sign-in to sync; its step is in `Browser::sign_in`.
    SignIn,
    SignOut,
    /// The system asks who is at the computer before a password is shown.
    ConfirmPassword(Secret),
    /// Several tabs, by their ids.
    CloseTabs(Vec<u64>),
    /// The window with all its tabs.
    CloseWindow,
    ForgetSite(String),
    /// The browser starts again as its newer version.
    Restart,
    /// "Print": the prototype has no pages to print.
    Print,
    /// "Report a broken page", for the page in front (AC47).
    Report,
}

/// What a dialog says: its heading, its body and the label of its main button.
pub(super) struct Content {
    pub heading: SharedString,
    pub body: AnyElement,
    pub accept: &'static str,
    pub danger: bool,
    /// The main button does nothing while this is false, and is dimmed.
    pub enabled: bool,
}

impl Browser {
    pub(super) fn show_dialog(
        &mut self,
        dialog: Dialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.over = None;
        self.find = None;
        self.list = None;
        self.dialog = Some(dialog);
        match self.first_field() {
            Some(field) => field.update(cx, |input, cx| input.focus(window, cx)),
            None => window.focus(&self.dialog_focus, cx),
        }
        cx.notify();
    }

    pub(super) fn close_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.take().is_some() {
            self.end_sign_in();
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// The fields the keys walk through, top to bottom.
    fn dialog_fields(&self) -> Vec<Entity<InputState>> {
        match self.dialog {
            Some(Dialog::Password { .. }) => self.own.password_fields(),
            Some(Dialog::SignIn) => self.sign_in_fields(),
            _ => Vec::new(),
        }
    }

    fn first_field(&self) -> Option<Entity<InputState>> {
        self.dialog_fields().into_iter().next()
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

    /// The main button, and Enter.
    pub(super) fn accept_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.clone() else {
            return;
        };
        match dialog {
            Dialog::ClearHistory(span) => {
                let now = self.data(cx).clock.now();
                self.edit(cx, |store| store.forget_visits(span, now));
                self.close_dialog(window, cx);
            }
            Dialog::ClearData(choice) => {
                if choice.any() {
                    self.clear_browsing_data(choice, cx);
                    self.close_dialog(window, cx);
                }
            }
            Dialog::DeletePassword(id) => {
                self.delete_password(id, cx);
                self.close_dialog(window, cx);
            }
            Dialog::Password { id, .. } => self.save_password(id, window, cx),
            Dialog::SignIn => self.sign_in_continue(window, cx),
            Dialog::SignOut => {
                self.sign_out(cx);
                self.close_dialog(window, cx);
            }
            Dialog::ConfirmPassword(secret) => {
                self.close_dialog(window, cx);
                self.confirmed(secret, window, cx);
            }
            Dialog::CloseTabs(ids) => {
                self.close_dialog(window, cx);
                self.close_tabs(&ids, window, cx);
            }
            Dialog::CloseWindow => window.remove_window(),
            Dialog::ForgetSite(site) => {
                self.own.settings.open_site = None;
                self.edit(cx, |store| store.forget_site(&site));
                self.close_dialog(window, cx);
            }
            Dialog::Print => self.close_dialog(window, cx),
            Dialog::Restart => {
                self.close_dialog(window, cx);
                self.store
                    .update(cx, |store, cx| store.restart_into_update(cx));
            }
            Dialog::Report => {
                let page = self.tabs.active().site_address().map(String::from);
                self.close_dialog(window, cx);
                if let Some(page) = page {
                    self.open_address_in_new_tab(&report::issue_address(&page), window, cx);
                }
            }
        }
        cx.notify();
    }

    /// The box, its content and the veil, while a dialog is open.
    pub(super) fn dialog_view(&self, window: &Window, cx: &mut Context<Self>) -> Option<Deferred> {
        let dialog = self.dialog.clone()?;
        let content = self.dialog_content(&dialog, window, cx);
        // A dialog that only tells something has nothing to cancel.
        let cancel = match dialog {
            Dialog::Print => false,
            Dialog::Report => self.tabs.active().site_address().is_some(),
            _ => true,
        };
        Some(dialog_box(
            content,
            &self.dialog_focus,
            cancel,
            Browser::accept_dialog,
            Browser::close_dialog,
            window,
            cx,
        ))
    }

    fn close_tabs_content(&self, count: usize, cx: &App) -> Content {
        let text = if self.private {
            "This is a private window: they can be opened again only while it is open."
        } else {
            "You can open them again for 24 hours, from the recently closed tabs."
        };
        Content {
            heading: format!("Close {count} tabs?").into(),
            body: note(text, cx).into_any_element(),
            accept: "Close tabs",
            danger: false,
            enabled: true,
        }
    }

    /// Closes several tabs, after a question when the settings ask for one.
    pub(super) fn ask_to_close_tabs(
        &mut self,
        ids: Vec<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ids.len() > 1 && self.data(cx).settings.ask_close {
            self.show_dialog(Dialog::CloseTabs(ids), window, cx);
        } else {
            self.close_tabs(&ids, window, cx);
        }
    }

    /// Whether the window can be closed at once; the question opens when not.
    pub(super) fn may_close(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let asks = self.data(cx).settings.ask_close && self.tabs.list().len() > 1;
        if asks && self.dialog != Some(Dialog::CloseWindow) {
            self.show_dialog(Dialog::CloseWindow, window, cx);
        }
        !asks
    }

    fn dialog_content(&self, dialog: &Dialog, window: &Window, cx: &mut Context<Self>) -> Content {
        match dialog {
            Dialog::ClearHistory(span) => self.clear_history_content(*span, cx),
            Dialog::ClearData(choice) => self.clear_data_content(*choice, cx),
            Dialog::SignIn => self.sign_in_content(window, cx),
            Dialog::SignOut => self.sign_out_content(cx),
            Dialog::ConfirmPassword(_) => confirm_content(cx),
            Dialog::CloseTabs(ids) => self.close_tabs_content(ids.len(), cx),
            Dialog::CloseWindow => self.close_tabs_content(self.tabs.list().len(), cx),
            Dialog::ForgetSite(site) => self.forget_site_content(site, cx),
            Dialog::Restart => restart_content(cx),
            Dialog::Print => print_content(cx),
            Dialog::Report => report_content(self.tabs.active().site_address(), cx),
            Dialog::DeletePassword(id) => self.delete_password_content(*id, cx),
            Dialog::Password { id, pressed_save } => {
                let form = PasswordForm {
                    adding: id.is_none(),
                    show_errors: *pressed_save,
                };
                self.password_content(form, window, cx)
            }
        }
    }
}

/// The prototype stands where the system's own check comes.
fn confirm_content(cx: &App) -> Content {
    let system = if cfg!(target_os = "macos") {
        "macOS asks for Touch ID or your password here."
    } else {
        "Windows asks for your face, finger or PIN here."
    };
    let text =
        format!("{system} The prototype has only this question. The answer holds for 5 minutes.");
    Content {
        heading: "Confirm it's you".into(),
        body: note(text, cx).into_any_element(),
        accept: "Confirm",
        danger: false,
        enabled: true,
    }
}

/// "Restart now" for a version that is downloaded and checked (AC40).
fn restart_content(cx: &App) -> Content {
    let text = "Anticenter quits, the new version takes its place, and it opens again.";
    Content {
        heading: "Restart".into(),
        body: note(text, cx).into_any_element(),
        accept: "Restart now",
        danger: false,
        enabled: true,
    }
}

/// "Report a broken page" shows what would leave the computer, and leaves the
/// sending to the person. A tab without a site has nothing to report.
fn report_content(page: Option<&str>, cx: &App) -> Content {
    let Some(page) = page else {
        return Content {
            heading: "Report a broken page".into(),
            body: note(
                "This tab shows no site. Open the page that looks wrong, then report it.",
                cx,
            )
            .into_any_element(),
            accept: "Close dialog",
            danger: false,
            enabled: true,
        };
    };
    let body = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(note(
            "Anticenter opens a new issue on GitHub with the address of this page. Nothing leaves \
             your computer until you send the issue there yourself.",
            cx,
        ))
        .child(
            div()
                .debug_selector(|| "report-address".into())
                .min_w_0()
                .cut()
                .child(page.to_string()),
        );
    Content {
        heading: "Report a broken page".into(),
        body: body.into_any_element(),
        accept: "Open GitHub",
        danger: false,
        enabled: true,
    }
}

/// "Print": a picture has no pages to print, so the only way out is to close.
fn print_content(cx: &App) -> Content {
    Content {
        heading: "Print".into(),
        body: note(
            "Printing comes with the engine: a picture has no pages to print.",
            cx,
        )
        .into_any_element(),
        accept: "Close dialog",
        danger: false,
        enabled: true,
    }
}

/// A line of `muted` text in a dialog.
pub(super) fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_color(hsla(palette(cx).muted)).child(text.into())
}

type Answer<V> = fn(&mut V, &mut Window, &mut Context<V>);

/// The box with `content` and the veil under it. `accept` answers the main
/// button and Enter, `close` the cancel button; a dialog that has nothing to
/// cancel has no such button. `focus` holds the keys while no field does.
pub(super) fn dialog_box<V: 'static>(
    content: Content,
    focus: &FocusHandle,
    cancel: bool,
    accept: Answer<V>,
    close: Answer<V>,
    window: &Window,
    cx: &mut Context<V>,
) -> Deferred {
    let p = palette(cx);
    let room = window.viewport_size().height - px(2. * EDGE);
    let accept_button = div()
        .id("dialog-accept")
        .debug_selector(|| "dialog-accept".into())
        .h(px(34.))
        .px(px(16.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(CORNER)
        .cursor_pointer()
        .border_1()
        .border_color(hsla(if content.danger { p.danger } else { p.text }))
        .text_color(hsla(if content.danger { p.danger } else { p.text }))
        // A plate like "Cancel" beside it, with the border that says what it does.
        .raised(p.field, p)
        .answers(p.line, false, p)
        .on_click(cx.listener(move |this, _, window, cx| accept(this, window, cx)))
        .when(!content.enabled, |button| {
            button.opacity(0.4).cursor_default()
        })
        .child(content.accept);
    let cancel_button = cancel.then(|| {
        super::text_button("dialog-cancel", "Cancel", cx)
            .on_click(cx.listener(move |this, _, window, cx| close(this, window, cx)))
    });
    let panel = div()
        .id("dialog")
        .debug_selector(|| "dialog".into())
        .w(px(WIDTH))
        .max_w_full()
        .max_h(room)
        .p(px(PADDING))
        .flex()
        .flex_col()
        .gap(px(16.))
        .occlude()
        .rounded(CORNER)
        .border_1()
        .border_color(hsla(p.line))
        .floating(p.surface, p, Lift::Dialog)
        .text_color(hsla(p.text))
        .text_size(px(13.))
        .child(
            div()
                .debug_selector(|| "dialog-heading".into())
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(content.heading),
        )
        .child(
            div()
                .id("dialog-body")
                .debug_selector(|| "dialog-body".into())
                .min_h_0()
                .overflow_y_scroll()
                .child(content.body),
        )
        .child(
            div()
                .flex()
                .flex_none()
                .justify_end()
                .gap(px(8.))
                .children(cancel_button)
                .child(accept_button),
        );
    let held = focus.clone();
    let veil = div()
        .id("dialog-veil")
        .debug_selector(|| "dialog-veil".into())
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .p(px(EDGE))
        .flex()
        .items_center()
        .justify_center()
        .occlude()
        .bg(hsla(p.ground).opacity(0.6))
        .track_focus(focus)
        // A press on the veil must not take the keys from the dialog.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            }),
        )
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            // With no field in it the dialog itself holds the keys.
            if event.keystroke.key == "enter" && held.is_focused(window) {
                accept(this, window, cx);
            }
        }))
        .child(panel);
    // The veil and the dialog on it come in together, where they stand.
    deferred(appear(veil, "appear-dialog", From::Here)).with_priority(2)
}
