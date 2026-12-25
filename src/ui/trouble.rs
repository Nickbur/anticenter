//! The pages the browser shows instead of a site that cannot be shown.

use super::theme::{hsla, palette};
use super::{Browser, text_button};
use crate::model::page::Trouble;
use gpui_kit::*;

#[derive(Clone, Copy)]
enum Button {
    TryAgain,
    GoBack,
    OpenAnyway,
}

impl Button {
    fn label(self) -> &'static str {
        match self {
            Button::TryAgain => "Try again",
            Button::GoBack => "Go back",
            Button::OpenAnyway => "Open anyway",
        }
    }

    fn selector(self) -> &'static str {
        match self {
            Button::TryAgain => "trouble-try-again",
            Button::GoBack => "trouble-go-back",
            Button::OpenAnyway => "trouble-open-anyway",
        }
    }
}

/// When the certificate of the demo's expired site ran out.
pub(super) const EXPIRED_ON: &str = "3 December 2026";

struct Words {
    heading: String,
    text: String,
    buttons: &'static [Button],
}

fn words(trouble: Trouble, host: &str) -> Words {
    match trouble {
        Trouble::NotFound => Words {
            heading: format!("{host} can't be found"),
            text: "Check the address for a typing mistake. If it's right, the site may be down or gone.".into(),
            buttons: &[Button::TryAgain],
        },
        Trouble::Offline => Words {
            heading: "You're offline".into(),
            text: "Connect to the internet and try again.".into(),
            buttons: &[Button::TryAgain],
        },
        Trouble::NotEncrypted => Words {
            heading: format!("The connection to {host} isn't encrypted"),
            text: "Anyone between you and the site can read and change what you send: passwords, messages, card numbers.".into(),
            buttons: &[Button::GoBack, Button::OpenAnyway],
        },
        Trouble::Certificate => Words {
            heading: format!("{host} uses an expired certificate"),
            text: format!(
                "It ran out on {EXPIRED_ON}, so Anticenter can't check that this is the real site."
            ),
            buttons: &[Button::GoBack, Button::OpenAnyway],
        },
        Trouble::Dangerous => Words {
            heading: format!("{host} is dangerous"),
            text: "It is on the lists of sites that steal passwords and card numbers or spread harmful programs.".into(),
            buttons: &[Button::GoBack, Button::OpenAnyway],
        },
    }
}

/// The mark of the page, which the address field shows too for a site it
/// never reached (AC50).
pub(super) fn icon(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::NotFound => "search",
        Trouble::Offline => "offline",
        Trouble::NotEncrypted | Trouble::Certificate | Trouble::Dangerous => "warning",
    }
}

impl Browser {
    pub(super) fn trouble_page(&self, trouble: Trouble, host: &str, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let words = words(trouble, host);
        let tone = if trouble.is_unsafe() {
            p.danger
        } else {
            p.muted
        };
        let buttons = words
            .buttons
            .iter()
            .map(|button| self.trouble_button(*button, cx))
            .collect::<Vec<_>>();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("trouble")
                    .debug_selector(|| "trouble".into())
                    .w_full()
                    .max_w(px(520.))
                    .px(px(24.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .text_center()
                    .gap(px(12.))
                    .child(if trouble.is_unsafe() {
                        // A danger gives light; a page that could not come is
                        // only a mark, cut in.
                        super::drawing(icon(trouble), 32., hsla(tone)).into_any_element()
                    } else {
                        super::carved(icon(trouble), 32., hsla(tone), p).into_any_element()
                    })
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(words.heading),
                    )
                    .child(
                        div()
                            .text_size(px(15.))
                            .text_color(hsla(p.muted))
                            .child(words.text),
                    )
                    .child(div().flex().gap(px(8.)).pt(px(8.)).children(buttons)),
            )
    }

    fn trouble_button(&self, button: Button, cx: &mut Context<Self>) -> Stateful<Div> {
        text_button(button.selector(), button.label(), cx).on_click(cx.listener(
            move |this, _, window, cx| match button {
                Button::TryAgain => this.reload(cx),
                Button::GoBack => this.go_back_or_new_tab(window, cx),
                Button::OpenAnyway => this.open_anyway(cx),
            },
        ))
    }
}
