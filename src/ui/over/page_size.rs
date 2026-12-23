//! What opens over the size of the page in the status bar (AC37).

use super::{frame, heading};
use crate::model::downloads::{size_text, speed_text};
use crate::model::text::counted;
use crate::model::weight::{Weight, time_text};
use crate::ui::Browser;
use crate::ui::relief::Relief;
use crate::ui::theme::{Palette, hsla, palette, tabular_numbers};
use gpui_kit::*;

impl Browser {
    pub(in crate::ui) fn page_size_popover(
        &self,
        weight: &Weight,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let host = self.active_host().unwrap_or_default();
        let blocked = self.data(cx).blocking.total(host);
        let kinds = weight.parts.iter().map(|part| {
            row(
                part.kind.label(),
                Some(counted(part.requests, "file", "files")),
                size_text(part.total()),
                p,
            )
        });
        let cache = format!("{}%", weight.cached());
        let speed = (weight.network() > 0).then(|| {
            let speed = speed_text(weight.speed());
            row("Speed", None, speed, p)
        });
        let shown = format!("first shown after {}", time_text(weight.first_shown));
        let servers = format!("from {}", counted(weight.servers, "server", "servers"));
        frame("page-size-popover", 320., 12., window, cx)
            .gap(px(10.))
            .child(heading(format!(
                "{} loaded for this page",
                size_text(weight.total())
            )))
            .child(
                rows()
                    .child(row(
                        "From the network",
                        None,
                        size_text(weight.network()),
                        p,
                    ))
                    .child(row(
                        "From the cache",
                        Some(cache),
                        size_text(weight.cache()),
                        p,
                    ))
                    .child(row("After unpacking", None, size_text(weight.unpacked), p)),
            )
            .child(line(p))
            .child(rows().children(kinds))
            .child(line(p))
            .child(
                rows()
                    .child(row(
                        "Load time",
                        Some(shown),
                        time_text(weight.loaded_in),
                        p,
                    ))
                    .children(speed)
                    .child(row(
                        "Requests",
                        Some(servers),
                        weight.requests().to_string(),
                        p,
                    ))
                    .child(row("Blocked", None, blocked.to_string(), p))
                    .child(row("Memory in use", None, size_text(weight.memory), p)),
            )
    }
}

fn rows() -> Div {
    div().flex().flex_col().gap(px(4.))
}

fn line(p: Palette) -> Div {
    div().h(px(1.)).flex_none().cut_line(p)
}

/// A name, what stands after it in `muted`, and the number at the right.
fn row(name: &'static str, note: Option<String>, value: String, p: Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(name)
        .children(note.map(|note| {
            div()
                .text_size(px(12.))
                .text_color(hsla(p.muted))
                .child(note)
        }))
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .font_features(tabular_numbers())
                .child(value),
        )
}
