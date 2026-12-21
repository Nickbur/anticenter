//! The page of the passwords and passkeys, and the dialogs that go with it.

use super::{Head, action, empty, list, nothing_found, row};
use crate::model::clock::date_text;
use crate::model::passwords::{DOTS, Login, Passkey};
use crate::model::tabs::first_letter;
use crate::ui::dialog::Dialog;
use crate::ui::theme::{Palette, hsla, palette};
use crate::ui::{Browser, Cut, disc, hint, round_icon_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

/// How long a shown password stays shown.
const SHOWN_FOR: Duration = Duration::from_secs(30);
/// How long "Copied" stays where the icon was.
const COPIED_FOR: Duration = Duration::from_secs(2);
/// How long a copied password stays on the clipboard.
const CLIPBOARD_FOR: Duration = Duration::from_secs(60);

/// The site always keeps this much of a row.
const SITE_MIN: f32 = 120.;
/// A row that has the user name under the site.
const NARROW_ROW: f32 = 56.;
const USER_WIDTH: f32 = 190.;
const USER_LEAST: f32 = 90.;
/// What a wide row spends besides the site and the user name: the mark, the
/// dots, the buttons, the gaps and the sides.
const ROW_FIXED: f32 = 320.;
const PASSWORD_WIDTH: f32 = 128.;
const BUTTON: f32 = 28.;

/// What is done with a password that shows it, by its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Secret {
    Show(u64),
    Copy(u64),
    Edit(u64),
}

/// How long the system's confirmation holds.
const CONFIRMED_FOR: Duration = Duration::from_secs(5 * 60);

impl Browser {
    pub(super) fn passwords_page(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let narrow = self.list_narrow(window);
        let user_width = user_column(self.list_width(window).min(f32::from(super::COLUMN)));
        let query = self.own.passwords_search.read(cx).value().to_string();
        let data = self.data(cx);
        let logins = data.passwords.logins(&query);
        let passkeys = data.passwords.passkeys(&query);
        let body = if data.passwords.is_empty() {
            empty(
                "passwords-empty",
                "No passwords saved",
                "Anticenter offers to save a password when you sign in to a site. You can also import them in the settings.",
                None,
                cx,
            )
        } else if logins.is_empty() && passkeys.is_empty() {
            nothing_found(
                "passwords-nothing-found",
                "passwords-clear-search",
                &query,
                &self.own.passwords_search,
                cx,
            )
        } else {
            let mut column = div().flex().flex_col().gap(px(24.));
            if !logins.is_empty() {
                let rows = logins
                    .iter()
                    .map(|login| self.login_row(login, (narrow, user_width), cx))
                    .collect();
                column = column.child(section("passwords-list", "Passwords", list(rows, p)));
            }
            if !passkeys.is_empty() {
                let rows = passkeys
                    .iter()
                    .map(|passkey| self.passkey_row(passkey, (narrow, user_width), cx))
                    .collect();
                column = column.child(section("passkeys-list", "Passkeys", list(rows, p)));
            }
            column
        };
        let add = action("passwords-add", "Add password", true, cx)
            .on_click(cx.listener(|this, _, window, cx| this.add_password(window, cx)));
        self.frame(
            Head {
                id: "passwords-page",
                heading: "Passwords",
                search: ("passwords-search", &self.own.passwords_search),
                scroll: None,
            },
            vec![add.into_any_element()],
            body.into_any_element(),
            window,
            cx,
        )
    }

    fn login_row(
        &self,
        login: &Login,
        (narrow, user_width): (bool, f32),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let id = login.id;
        let shown = self.own.shown.contains_key(&id);
        let copied = self
            .own
            .copied
            .as_ref()
            .is_some_and(|(copied, _)| *copied == id);
        let password = if shown {
            div()
                .debug_selector(move || format!("password-text-{id}"))
                .w(px(PASSWORD_WIDTH))
                .flex_none()
                .cut()
                .child(login.password.clone())
        } else {
            dots(id, p)
        };
        let eye = round_icon_button(
            format!("password-eye-{id}"),
            if shown { "eye-off" } else { "eye" },
            true,
            BUTTON,
            cx,
        )
        .tooltip(hint(if shown {
            "Hide password"
        } else {
            "Show password"
        }))
        .on_click(cx.listener(move |this, _, window, cx| {
            if shown {
                this.toggle_password(id, cx);
            } else {
                this.with_secret(Secret::Show(id), window, cx);
            }
        }));
        let copy = if copied {
            div()
                .id(("password-copy", id))
                .debug_selector(move || format!("password-copy-{id}"))
                .h(px(BUTTON))
                .px(px(8.))
                .flex()
                .flex_none()
                .items_center()
                .text_size(px(12.))
                .text_color(hsla(p.muted))
                .child("Copied")
        } else {
            round_icon_button(format!("password-copy-{id}"), "copy", true, BUTTON, cx)
                .tooltip(hint("Copy password"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.with_secret(Secret::Copy(id), window, cx);
                }))
        };
        let edit = round_icon_button(format!("password-edit-{id}"), "pencil", true, BUTTON, cx)
            .tooltip(hint("Edit password"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.with_secret(Secret::Edit(id), window, cx);
            }));
        let delete = round_icon_button(format!("password-delete-{id}"), "trash", true, BUTTON, cx)
            .tooltip(hint("Delete password"))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.show_dialog(Dialog::DeletePassword(id), window, cx);
            }));
        let actions = div()
            .flex()
            .flex_none()
            .justify_end()
            .child(eye)
            .child(copy)
            .child(edit)
            .child(delete);
        let site = div()
            .flex_1()
            .min_w(px(SITE_MIN))
            .cut()
            .child(login.site.clone());
        let user = div()
            .min_w_0()
            .cut()
            .text_color(hsla(p.muted))
            .child(login.user.clone());
        row(("login-row", id), format!("login-row-{id}"), cx)
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() == 2 {
                    this.with_secret(Secret::Edit(id), window, cx);
                }
            }))
            .child(disc(first_letter(&login.site), cx))
            .map(|row| {
                if narrow {
                    // The user name stands under the site, so the site keeps its room.
                    row.h(px(NARROW_ROW)).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(site.flex_none().w_full())
                            .child(user.text_size(px(12.))),
                    )
                } else {
                    row.child(site).child(user.w(px(user_width)).flex_none())
                }
            })
            .child(password)
            .child(actions)
    }

    fn passkey_row(
        &self,
        passkey: &Passkey,
        (narrow, user_width): (bool, f32),
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let id = passkey.id;
        let delete = round_icon_button(format!("passkey-delete-{id}"), "trash", true, BUTTON, cx)
            .tooltip(hint("Delete passkey"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.own.hide_all();
                this.edit(cx, |store| store.passwords.remove_passkey(id));
            }));
        let site = div()
            .flex_1()
            .min_w(px(SITE_MIN))
            .cut()
            .child(passkey.site.clone());
        let user = div()
            .min_w_0()
            .cut()
            .text_color(hsla(p.muted))
            .child(passkey.user.clone());
        let created = div()
            .flex_none()
            .flex()
            .justify_end()
            .text_color(hsla(p.muted))
            .child(format!("Created {}", date_text(passkey.created)));
        row(("passkey-row", id), format!("passkey-row-{id}"), cx)
            .child(disc(first_letter(&passkey.site), cx))
            .map(|row| {
                if narrow {
                    row.h(px(NARROW_ROW))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(site.flex_none().w_full())
                                .child(user.text_size(px(12.))),
                        )
                        .child(created)
                } else {
                    row.child(site)
                        .child(user.w(px(user_width)).flex_none())
                        // As wide as the password and its buttons, so that the
                        // user names of both lists stand in one column.
                        .child(created.w(px(PASSWORD_WIDTH + 3. * BUTTON)))
                }
            })
            .child(delete)
    }

    /// The login of the site `site`, if she has one.
    pub(in crate::ui) fn login_of(&self, site: &str, cx: &App) -> Option<u64> {
        self.data(cx)
            .passwords
            .logins(site)
            .into_iter()
            .find(|login| login.site == site)
            .map(|login| login.id)
    }

    pub(in crate::ui) fn show_password_of(&mut self, site: &str, cx: &mut Context<Self>) {
        if let Some(id) = self.login_of(site, cx) {
            self.toggle_password(id, cx);
        }
    }

    pub(in crate::ui) fn edit_password_of(
        &mut self,
        site: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(id) = self.login_of(site, cx) {
            self.edit_password(id, window, cx);
        }
    }

    /// Does what shows a password: at once, or after the system has confirmed
    /// who is at the computer, if the settings want it.
    fn with_secret(&mut self, secret: Secret, window: &mut Window, cx: &mut Context<Self>) {
        if self.data(cx).settings.confirm_passwords && self.own.confirmed.is_none() {
            self.show_dialog(Dialog::ConfirmPassword(secret), window, cx);
        } else {
            self.reveal(secret, window, cx);
        }
    }

    pub(in crate::ui) fn confirmed(
        &mut self,
        secret: Secret,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.own.confirmed = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CONFIRMED_FOR).await;
            this.update(cx, |this, _| this.own.confirmed = None).ok();
        }));
        self.reveal(secret, window, cx);
    }

    fn reveal(&mut self, secret: Secret, window: &mut Window, cx: &mut Context<Self>) {
        match secret {
            Secret::Show(id) => self.toggle_password(id, cx),
            Secret::Copy(id) => self.copy_password(id, cx),
            Secret::Edit(id) => self.edit_password(id, window, cx),
        }
    }

    pub(in crate::ui) fn toggle_password(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.own.shown.remove(&id).is_none() {
            let hide = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SHOWN_FOR).await;
                this.update(cx, |this, cx| {
                    this.own.shown.remove(&id);
                    cx.notify();
                })
                .ok();
            });
            self.own.shown.insert(id, hide);
        }
        cx.notify();
    }

    /// Puts the password on the clipboard, says so for 2 seconds and takes it
    /// off again after a minute, if nothing else was copied in between.
    pub(in crate::ui) fn copy_password(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(password) = self
            .data(cx)
            .passwords
            .login(id)
            .map(|login| login.password.clone())
        else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(password.clone()));
        let forget = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COPIED_FOR).await;
            this.update(cx, |this, cx| {
                this.own.copied = None;
                cx.notify();
            })
            .ok();
        });
        self.own.copied = Some((id, forget));
        self.own.clipboard = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(CLIPBOARD_FOR).await;
            this.update(cx, |this, cx| {
                this.own.clipboard = None;
                let holds = cx
                    .read_from_clipboard()
                    .and_then(|item| item.text())
                    .is_some_and(|text| text == password);
                if holds {
                    cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                }
            })
            .ok();
        }));
        cx.notify();
    }
}

/// A heading of 15 over its list.
fn section(selector: &'static str, heading: &'static str, rows: Div) -> Div {
    div()
        .debug_selector(move || selector.to_string())
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .child(rows)
}

/// A hidden password: ten small discs, so its length is not told.
fn dots(id: u64, p: Palette) -> Div {
    div()
        .debug_selector(move || format!("password-dots-{id}"))
        .w(px(PASSWORD_WIDTH))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .children((0..DOTS).map(|_| {
            div()
                .size(px(6.))
                .flex_none()
                .rounded_full()
                .bg(hsla(p.muted))
        }))
}

/// The user name gets half of what the row has left beside the site, at most
/// `USER_WIDTH` and at least `USER_LEAST`: the site keeps the other half.
fn user_column(list: f32) -> f32 {
    ((list - ROW_FIXED) / 2.).clamp(USER_LEAST, USER_WIDTH)
}
