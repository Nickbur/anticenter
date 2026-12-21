//! The dialogs of the passwords: add, change, delete.

use crate::model::passwords::{Draft, Missing};
use crate::ui::dialog::{Content, Dialog, note};
use crate::ui::theme::{hsla, palette};
use crate::ui::{Browser, text_field};
use gpui_kit::component::input::InputState;
use gpui_kit::*;

/// What the dialog of a password shows besides the fields.
#[derive(Clone, Copy)]
pub(in crate::ui) struct PasswordForm {
    pub adding: bool,
    /// Save was pressed: what is missing is said.
    pub show_errors: bool,
}

impl Browser {
    pub(in crate::ui) fn add_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fill_password_fields(&Draft::default(), window, cx);
        self.show_dialog(
            Dialog::Password {
                id: None,
                pressed_save: false,
            },
            window,
            cx,
        );
    }

    pub(in crate::ui) fn edit_password(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(draft) = self.data(cx).passwords.login(id).map(Draft::of) else {
            return;
        };
        self.fill_password_fields(&draft, window, cx);
        self.show_dialog(
            Dialog::Password {
                id: Some(id),
                pressed_save: false,
            },
            window,
            cx,
        );
    }

    fn fill_password_fields(&mut self, draft: &Draft, window: &mut Window, cx: &mut Context<Self>) {
        let values = [&draft.site, &draft.user, &draft.password];
        for (field, value) in self.own.password_fields().iter().zip(values) {
            field.update(cx, |input, cx| input.set_value(value.clone(), window, cx));
        }
    }

    fn typed_draft(&self, cx: &App) -> Draft {
        let [site, user, password] = [&self.own.site, &self.own.user, &self.own.password]
            .map(|field| field.read(cx).value().to_string());
        Draft {
            site,
            user,
            password,
        }
    }

    /// Save: a login with a field missing stays open and says which.
    pub(in crate::ui) fn save_password(
        &mut self,
        id: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = self.typed_draft(cx);
        let missing = draft.missing();
        if !missing.none() {
            self.dialog = Some(Dialog::Password {
                id,
                pressed_save: true,
            });
            let first = [
                (missing.site, &self.own.site),
                (missing.user, &self.own.user),
                (missing.password, &self.own.password),
            ]
            .into_iter()
            .find_map(|(error, field)| error.map(|_| field.clone()));
            if let Some(field) = first {
                field.update(cx, |input, cx| input.focus(window, cx));
            }
            return;
        }
        self.edit(cx, |store| match id {
            Some(id) => {
                store.passwords.update(id, draft);
            }
            None => {
                store.passwords.add(draft);
            }
        });
        self.close_dialog(window, cx);
    }

    pub(in crate::ui) fn delete_password(&mut self, id: u64, cx: &mut Context<Self>) {
        self.own.shown.remove(&id);
        self.edit(cx, |store| store.passwords.remove(id));
    }

    pub(in crate::ui) fn delete_password_content(&self, id: u64, cx: &App) -> Content {
        let site = self
            .data(cx)
            .passwords
            .login(id)
            .map_or_else(String::new, |login| login.site.clone());
        Content {
            heading: format!("Delete the password for {site}?").into(),
            body: note("You won't be able to restore it.", cx).into_any_element(),
            accept: "Delete password",
            danger: true,
            enabled: true,
        }
    }

    pub(in crate::ui) fn password_content(
        &self,
        form: PasswordForm,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Content {
        let missing = if form.show_errors {
            self.typed_draft(cx).missing()
        } else {
            Missing::default()
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(labelled("Site", &self.own.site, missing.site, window, cx))
            .child(labelled(
                "User name",
                &self.own.user,
                missing.user,
                window,
                cx,
            ))
            .child(labelled(
                "Password",
                &self.own.password,
                missing.password,
                window,
                cx,
            ));
        Content {
            heading: if form.adding {
                "Add password".into()
            } else {
                "Edit password".into()
            },
            body: body.into_any_element(),
            accept: "Save password",
            danger: false,
            enabled: true,
        }
    }
}

/// A field with its name over it and, when it is empty, what to do under
/// it. The line under it is kept free, so the dialog does not jump.
pub(in crate::ui) fn labelled(
    label: &'static str,
    input: &Entity<InputState>,
    error: Option<&'static str>,
    window: &Window,
    cx: &App,
) -> Div {
    let p = palette(cx);
    div()
        .debug_selector(move || format!("field-{}", slug(label)))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(hsla(p.muted))
                .child(label),
        )
        .child(text_field(input, window, cx))
        .child(
            div()
                .h(px(16.))
                .text_size(px(12.))
                .text_color(hsla(p.danger))
                .children(error.map(|words| {
                    div()
                        .debug_selector(move || format!("error-{}", slug(label)))
                        .child(words)
                })),
        )
}

/// "User name" is "user-name" in a selector.
fn slug(label: &str) -> String {
    label.to_lowercase().replace(' ', "-")
}
