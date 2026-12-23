//! The popover of the arrow: the five newest downloads.

use super::frame;
use crate::model::downloads::{Download, State};
use crate::ui::command::Command;
use crate::ui::relief::Relief;
use crate::ui::store::Store;
use crate::ui::theme::{CORNER, hsla, palette};
use crate::ui::{Browser, hint, icon_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// How many downloads the popover lists.
const LISTED: usize = 5;
/// The most characters of a name the row shows: a name is cut in its middle,
/// so that its ending, the extension, stays.
const NAME_CHARS: usize = 34;

impl Browser {
    pub(in crate::ui) fn downloads_popover(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let list = self.data(cx).downloads.newest(LISTED).to_vec();
        let body = if list.is_empty() {
            div()
                .debug_selector(|| "downloads-empty".into())
                .h(px(48.))
                .flex()
                .items_center()
                .text_color(hsla(p.muted))
                .child("Nothing downloaded yet")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .children(list.iter().map(|download| self.download_row(download, cx)))
                .into_any_element()
        };
        frame("downloads-popover", 360., 12., window, cx)
            .gap(px(8.))
            .child(body)
            .child(div().h(px(1.)).cut_line(p))
            .child(
                div()
                    .id("downloads-show-all")
                    .debug_selector(|| "downloads-show-all".into())
                    .h(px(32.))
                    .px(px(6.))
                    // The row stands as far from the bottom edge as from the sides.
                    .mx(px(-6.))
                    .mb(px(-6.))
                    .flex()
                    .items_center()
                    .rounded(CORNER)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hsla(p.hover)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run(Command::Downloads, window, cx);
                    }))
                    .child("Show all downloads"),
            )
    }

    fn download_row(&self, download: &Download, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let id = download.id;
        let tone = match download.state {
            State::Failed(_) => p.danger,
            _ => p.muted,
        };
        let text = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(div().child(shortened(&download.name, NAME_CHARS)))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(hsla(tone))
                    .child(download.status(self.data(cx).clock.today())),
            )
            .when_some(self.running_share(download), |text, share| {
                text.child(bar(format!("download-bar-{id}"), share, cx))
            });
        div()
            .debug_selector(move || format!("download-{id}"))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(text)
            .child(self.download_button(download, cx))
    }

    /// Runs the clock of the downloads while one is running.
    pub(in crate::ui) fn sync_download_clock(&mut self, cx: &mut Context<Self>) {
        self.store.update(cx, Store::sync_downloads);
    }

    pub(in crate::ui) fn running_share(&self, download: &Download) -> Option<f32> {
        match download.state {
            State::Running { received, .. } => Some(received as f32 / download.size as f32),
            _ => None,
        }
    }

    /// Cancel while it runs, retry when it ended badly, the folder when done.
    pub(in crate::ui) fn download_button(
        &self,
        download: &Download,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = download.id;
        match download.state {
            State::Running { .. } => {
                icon_button(format!("download-cancel-{id}"), "close", true, cx)
                    .tooltip(hint("Cancel download"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(cx, |store| store.downloads.cancel(id));
                        this.sync_download_clock(cx);
                    }))
            }
            State::Failed(_) | State::Cancelled => {
                icon_button(format!("download-retry-{id}"), "reload", true, cx)
                    .tooltip(hint("Try again"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.edit(cx, |store| store.downloads.retry(id));
                        this.sync_download_clock(cx);
                    }))
            }
            // The file manager is not wired in the prototype.
            State::Done { .. } => icon_button(format!("download-show-{id}"), "folder", true, cx)
                .tooltip(hint("Show in folder")),
        }
    }
}

/// The 3 px bar of something that is on its way, in `accent`.
pub(in crate::ui) fn bar(name: String, share: f32, cx: &App) -> Div {
    let p = palette(cx);
    // The groove is cut in; what has come lies in it as light, flat.
    div()
        .debug_selector(move || name)
        .h(px(3.))
        .w_full()
        .rounded(CORNER)
        .overflow_hidden()
        .recessed(p.line, p)
        .child(
            div()
                .h_full()
                .w(relative(share.clamp(0., 1.)))
                .rounded(CORNER)
                .bg(hsla(p.accent)),
        )
}

/// `name` cut in its middle with "..." when it has more than `max` characters;
/// the last characters, with the extension, stay.
pub(in crate::ui) fn shortened(name: &str, max: usize) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= max {
        return name.to_string();
    }
    let tail = max * 2 / 5;
    let head = max - tail - 3;
    let start: String = chars[..head].iter().collect();
    let end: String = chars[chars.len() - tail..].iter().collect();
    format!("{start}...{end}")
}

#[cfg(test)]
mod tests {
    use super::shortened;

    #[test]
    fn a_short_name_stays_and_a_long_one_keeps_its_ending() {
        assert_eq!(shortened("sourdough-week.epub", 34), "sourdough-week.epub");
        let cut = shortened("telescope-manual-newtonian-150-750-edition-3.pdf", 34);
        assert_eq!(cut.chars().count(), 34);
        assert!(cut.starts_with("telescope-manual-"), "{cut}");
        assert!(cut.ends_with("on-3.pdf"), "{cut}");
        assert!(cut.contains("..."));
    }
}
