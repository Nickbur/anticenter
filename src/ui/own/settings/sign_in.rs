//! The sign-in to sync: the dialog, its steps and the clock of the code.

use crate::model::sync::{SignIn, Step};
use crate::model::text::counted;
use crate::ui::dialog::{Content, Dialog, note};
use crate::ui::theme::{hsla, palette, tabular_numbers};
use crate::ui::{Browser, check_row, link, text_button};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::Size;
use gpui_kit::component::input::{InputState, OtpInput};
use gpui_kit::*;
use std::time::Duration;

const SECOND: Duration = Duration::from_secs(1);

impl Browser {
    /// "Sign in with a burakov account": the dialog opens at the address.
    pub(in crate::ui) fn start_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sign_in = SignIn::default();
        let fields = &self.own.settings;
        for field in [
            &fields.email,
            &fields.passphrase,
            &fields.repeat,
            &fields.recovery,
        ] {
            field.update(cx, |input, cx| input.set_value("", window, cx));
        }
        fields
            .code
            .update(cx, |code, cx| code.set_value("", window, cx));
        self.show_dialog(Dialog::SignIn, window, cx);
    }

    /// The text fields of the step, top to bottom; the code has boxes of its
    /// own.
    pub(in crate::ui) fn sign_in_fields(&self) -> Vec<Entity<InputState>> {
        let fields = &self.own.settings;
        match self.sign_in.step() {
            Step::Email => vec![fields.email.clone()],
            Step::SetPassphrase => vec![fields.passphrase.clone(), fields.repeat.clone()],
            Step::Unlock => vec![fields.passphrase.clone()],
            Step::UnlockWithRecovery => vec![fields.recovery.clone()],
            Step::Code | Step::Recovery => Vec::new(),
        }
    }

    /// The main button and Enter, whatever the step.
    pub(in crate::ui) fn sign_in_continue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog != Some(Dialog::SignIn) {
            return;
        }
        let typed = |field: &Entity<InputState>, cx: &App| field.read(cx).value().to_string();
        let fields = &self.own.settings;
        match self.sign_in.step() {
            Step::Email => {
                let email = typed(&fields.email, cx);
                if self.sign_in.send_code(&email) {
                    self.enter_step(window, cx);
                }
            }
            Step::Code => {
                let code = fields.code.read(cx).value().to_string();
                if self.sign_in.submit_code(&code) {
                    self.enter_step(window, cx);
                } else {
                    // Wrong digits are not kept: the next try starts at the first box.
                    self.clear_code(window, cx);
                }
            }
            Step::SetPassphrase => {
                let passphrase = typed(&fields.passphrase, cx);
                let repeat = typed(&fields.repeat, cx);
                if self.sign_in.set_passphrase(&passphrase, &repeat) {
                    self.enter_step(window, cx);
                }
            }
            Step::Recovery => {
                if self.sign_in.finish_setup() {
                    self.finish_sign_in(window, cx);
                }
            }
            Step::Unlock => {
                let passphrase = typed(&fields.passphrase, cx);
                if self.sign_in.unlock(&passphrase) {
                    self.finish_sign_in(window, cx);
                }
            }
            Step::UnlockWithRecovery => {
                let code = typed(&fields.recovery, cx);
                if self.sign_in.unlock_with_recovery(&code) {
                    self.finish_sign_in(window, cx);
                }
            }
        }
        cx.notify();
    }

    fn clear_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.own.settings.code.update(cx, |code, cx| {
            code.set_value("", window, cx);
            code.focus(window, cx);
        });
    }

    /// The step the sign-in has just reached: its fields start empty and the
    /// first one has the caret.
    pub(in crate::ui) fn enter_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.sign_in.step() {
            Step::Code => {
                self.clear_code(window, cx);
                self.sync_code_clock(cx);
            }
            Step::SetPassphrase | Step::Unlock | Step::UnlockWithRecovery => {
                let fields = &self.own.settings;
                for field in [&fields.passphrase, &fields.repeat, &fields.recovery] {
                    field.update(cx, |input, cx| input.set_value("", window, cx));
                }
                if let Some(first) = self.sign_in_fields().first() {
                    first.update(cx, |input, cx| input.focus(window, cx));
                }
            }
            Step::Recovery => window.focus(&self.dialog_focus, cx),
            Step::Email => {}
        }
    }

    /// The keys are in: the account is signed in on this computer.
    fn finish_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.data(cx).clock.now();
        let account = self.sign_in.account(now);
        self.edit(cx, |store| store.account = Some(account));
        self.close_dialog(window, cx);
    }

    /// The dialog is over, finished or not.
    pub(in crate::ui) fn end_sign_in(&mut self) {
        self.code_clock = None;
    }

    /// "Send a new code" and "Use the recovery code".
    fn resend_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sign_in.resend() {
            self.clear_code(window, cx);
        }
        cx.notify();
    }

    fn use_recovery_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sign_in.use_recovery();
        self.enter_step(window, cx);
        cx.notify();
    }

    /// Counts the seconds of the wait for a new code while the code is
    /// awaited; a window frozen for a picture does not count.
    pub(in crate::ui) fn sync_code_clock(&mut self, cx: &mut Context<Self>) {
        if self.data(cx).frozen || self.sign_in.step() != Step::Code {
            self.code_clock = None;
        } else if self.code_clock.is_none() {
            self.code_clock = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(SECOND).await;
                    // The window can close during the wait.
                    let Ok(awaiting) = this.update(cx, |this, cx| {
                        let awaiting = this.dialog == Some(Dialog::SignIn)
                            && this.sign_in.step() == Step::Code;
                        if awaiting {
                            this.sign_in.tick(1);
                        } else {
                            this.code_clock = None;
                        }
                        cx.notify();
                        awaiting
                    }) else {
                        break;
                    };
                    if !awaiting {
                        break;
                    }
                }
            }));
        }
    }

    /// A pasted code: the digits of the clipboard fill the boxes.
    fn paste_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let digits: String = text.chars().filter(char::is_ascii_digit).take(6).collect();
        if digits.is_empty() {
            return;
        }
        let complete = digits.len() == 6;
        self.own
            .settings
            .code
            .update(cx, |code, cx| code.set_value(digits, window, cx));
        if complete {
            self.sign_in_continue(window, cx);
        }
        cx.notify();
    }

    pub(in crate::ui) fn sign_in_content(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Content {
        let p = palette(cx);
        let state = &self.sign_in;
        let fields = &self.own.settings;
        let (heading, body, accept, enabled) = match state.step() {
            Step::Email => (
                "Sign in with a burakov account",
                crate::ui::own::labelled(
                    "Email",
                    &fields.email,
                    state
                        .email_is_wrong()
                        .then_some("Enter an address like name@example.com"),
                    window,
                    cx,
                )
                .into_any_element(),
                "Send code",
                true,
            ),
            Step::Code => ("Check your email", self.code_body(cx), "Continue", true),
            Step::SetPassphrase => (
                "Set a passphrase",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(note(
                        "It encrypts your data before it leaves this computer. The server never gets it.",
                        cx,
                    ))
                    .child(div().h(px(8.)))
                    .child(crate::ui::own::labelled(
                        "Passphrase",
                        &fields.passphrase,
                        state
                            .problem()
                            .filter(|problem| {
                                *problem == crate::model::sync::PassphraseProblem::TooShort
                            })
                            .map(|problem| problem.text()),
                        window,
                        cx,
                    ))
                    .child(crate::ui::own::labelled(
                        "Repeat it",
                        &fields.repeat,
                        state
                            .problem()
                            .filter(|problem| {
                                *problem == crate::model::sync::PassphraseProblem::DoNotMatch
                            })
                            .map(|problem| problem.text()),
                        window,
                        cx,
                    ))
                    .into_any_element(),
                "Continue",
                true,
            ),
            Step::Recovery => (
                "Recovery code",
                self.recovery_body(cx),
                "Start syncing",
                state.has_saved_code(),
            ),
            Step::Unlock => (
                "Enter your passphrase",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(crate::ui::own::labelled(
                        "Passphrase",
                        &fields.passphrase,
                        state
                            .is_wrong()
                            .then_some("That passphrase doesn't open your data"),
                        window,
                        cx,
                    ))
                    .child(
                        link("sync-use-recovery", "Use the recovery code")
                            .text_color(hsla(p.muted))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.use_recovery_code(window, cx);
                            })),
                    )
                    .into_any_element(),
                "Continue",
                true,
            ),
            Step::UnlockWithRecovery => (
                "Enter the recovery code",
                crate::ui::own::labelled(
                    "Recovery code",
                    &fields.recovery,
                    state
                        .is_wrong()
                        .then_some("That recovery code doesn't open your data"),
                    window,
                    cx,
                )
                .into_any_element(),
                "Continue",
                true,
            ),
        };
        Content {
            heading: heading.into(),
            body,
            accept,
            danger: false,
            enabled,
        }
    }

    /// The six boxes, what is wrong with them and the way to a new code.
    fn code_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let state = &self.sign_in;
        let wait = state.resend_in();
        let resend = if wait == 0 {
            link("sync-resend", "Send a new code")
                .on_click(cx.listener(|this, _, window, cx| this.resend_code(window, cx)))
                .into_any_element()
        } else {
            div()
                .debug_selector(|| "sync-resend-wait".into())
                .font_features(tabular_numbers())
                .text_color(hsla(p.muted))
                .child(format!(
                    "Send a new code in {}",
                    counted(wait, "second", "seconds")
                ))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(note(
                format!("Enter the code from the email to {}", state.email()),
                cx,
            ))
            .child(
                div()
                    .debug_selector(|| "code-boxes".into())
                    .flex()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                        let paste =
                            event.keystroke.key == "v" && event.keystroke.modifiers.secondary(cx);
                        if paste {
                            this.paste_code(window, cx);
                        }
                    }))
                    .child(
                        OtpInput::new(&self.own.settings.code)
                            .groups(1)
                            .with_size(Size::Large),
                    ),
            )
            .child(
                div()
                    .h(px(16.))
                    .text_size(px(12.))
                    .text_color(hsla(p.danger))
                    .children(state.is_wrong().then(|| {
                        div()
                            .debug_selector(|| "error-code".into())
                            .child("That code isn't right. Check the email or send a new code.")
                    })),
            )
            .child(div().text_size(px(12.)).child(resend))
            .into_any_element()
    }

    /// The code in two rows of groups, how to keep it, and the box to tick.
    fn recovery_body(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let state = &self.sign_in;
        let groups: Vec<String> = state
            .recovery()
            .map(|code| code.groups().into_iter().map(String::from).collect())
            .unwrap_or_default();
        let rows = groups.chunks(4).map(|row| {
            div()
                .flex()
                .gap(px(16.))
                .children(row.iter().map(|group| div().child(group.clone())))
        });
        let copied = state.has_copied_code();
        let copy = text_button(
            "sync-copy-code",
            if copied { "Copied" } else { "Copy code" },
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(code) = this.sign_in.recovery() {
                cx.write_to_clipboard(ClipboardItem::new_string(code.text().to_string()));
            }
            this.sign_in.set_copied_code();
            cx.notify();
        }));
        let saved = check_row("sync-saved", "I saved the code", state.has_saved_code(), p)
            .on_click(cx.listener(|this, _, _, cx| {
                let saved = this.sign_in.has_saved_code();
                this.sign_in.set_saved_code(!saved);
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(note(
                "It opens your data if you forget the passphrase. It is shown only now.",
                cx,
            ))
            .child(
                div()
                    .debug_selector(|| "recovery-code".into())
                    .py(px(12.))
                    .px(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .rounded(crate::ui::theme::CORNER)
                    .bg(hsla(p.field))
                    .text_size(px(15.))
                    .font_features(tabular_numbers())
                    .children(rows),
            )
            .child(div().flex().child(copy))
            .child(div().mx(px(-6.)).flex().flex_col().child(saved))
            .child(
                div()
                    .h(px(16.))
                    .text_size(px(12.))
                    .text_color(hsla(p.muted))
                    .children((!state.has_saved_code()).then(|| {
                        div()
                            .debug_selector(|| "recovery-hint".into())
                            .child("Save the code to continue")
                    })),
            )
            .into_any_element()
    }
}
