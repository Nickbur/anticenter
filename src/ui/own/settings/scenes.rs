//! The states of the settings that the scenarios open as if the user had
//! got there by hand.

use super::ClearChoice;
use crate::launch::{Show, SyncShow};
use crate::model::sync::{DEMO_CODE, DEMO_EMAIL};
use crate::ui::Browser;
use crate::ui::dialog::Dialog;
use gpui_kit::*;

/// An address that is not the demo's: the first computer of its account.
const NEW_ACCOUNT: &str = "olena.m@example.com";
const NEW_PASSPHRASE: &str = "twelve chars";
/// Bookmarks and part of the passwords of the first browser are in.
const PARTWAY: u32 = 214 + 61;

impl Browser {
    pub(in crate::ui) fn show_settings_scene(
        &mut self,
        show: Show,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match show {
            Show::ClearData => {
                self.show_dialog(Dialog::ClearData(ClearChoice::default()), window, cx);
            }
            Show::Importing => {
                self.import.start(&self.store.read(cx).browsers);
                self.import.skip(PARTWAY);
            }
            Show::Imported => {
                self.import.start(&self.store.read(cx).browsers);
                self.import.skip(u32::MAX);
            }
            Show::Sync(stage) => self.show_sync(stage, window, cx),
            _ => {}
        }
        cx.notify();
    }

    /// The sign-in at `stage`, reached through its own steps.
    fn show_sync(&mut self, stage: SyncShow, window: &mut Window, cx: &mut Context<Self>) {
        self.start_sign_in(window, cx);
        if stage == SyncShow::Email {
            return;
        }
        let email = match stage {
            SyncShow::Passphrase | SyncShow::Recovery => NEW_ACCOUNT,
            _ => DEMO_EMAIL,
        };
        self.own
            .settings
            .email
            .update(cx, |input, cx| input.set_value(email, window, cx));
        self.sign_in_continue(window, cx);
        // Six seconds of the wait have gone, so the picture says 24.
        self.sign_in.tick(6);
        let code = if stage == SyncShow::WrongCode {
            "123456"
        } else {
            DEMO_CODE
        };
        if matches!(stage, SyncShow::Code) {
            return;
        }
        self.own
            .settings
            .code
            .update(cx, |input, cx| input.set_value(code, window, cx));
        self.sign_in_continue(window, cx);
        if stage == SyncShow::Recovery {
            for field in [&self.own.settings.passphrase, &self.own.settings.repeat] {
                field.update(cx, |input, cx| input.set_value(NEW_PASSPHRASE, window, cx));
            }
            self.sign_in_continue(window, cx);
        }
    }
}
