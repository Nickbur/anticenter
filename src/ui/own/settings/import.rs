//! The import section: the browsers found here, what to take from one, the
//! progress and what came of it.

use super::{setting_row, stacked_row};
use crate::model::import::{Kind, Stage};
use crate::model::sections::Item;
use crate::ui::relief::Relief;
use crate::ui::theme::{CORNER, hsla, palette};
use crate::ui::{Browser, check_row, choice_row, text_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::time::Duration;

const TICK: Duration = Duration::from_millis(50);

impl Browser {
    pub(super) fn import_browser_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let body = self.import_body(false, cx);
        stacked_row(Item::ImportBrowser, None, body, cx).into_any_element()
    }

    /// The browsers to take from, what to take, the button and the result.
    /// The first launch (`first`) adds "Skip" beside "Import".
    pub(in crate::ui) fn import_body(&self, first: bool, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        let browsers = &self.data(cx).browsers;
        if browsers.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .debug_selector(|| "import-none".into())
                        .px(px(6.))
                        .text_color(hsla(p.muted))
                        .child("No other browser was found on this computer"),
                )
                .when(first, |body| {
                    body.child(div().px(px(6.)).child(self.import_action(first, cx)))
                })
                .into_any_element();
        }
        let chosen = self.import.chosen;
        let choices = browsers.iter().enumerate().map(|(at, source)| {
            choice_row(
                format!("import-source-{at}"),
                source.name.clone(),
                at == chosen,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.import.choose(at);
                cx.notify();
            }))
        });
        let source = browsers.get(chosen);
        let kinds = Kind::ALL.map(|kind| {
            let label = source.map_or_else(String::new, |source| kind.row_label(source));
            check_row(
                format!("import-check-{}", kind.id()),
                label,
                self.import.wanted.has(kind),
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.import.toggle(kind);
                cx.notify();
            }))
        });
        let body = div()
            .flex()
            .flex_col()
            .children(choices)
            .child(div().h(px(10.)))
            .children(kinds)
            .child(
                div()
                    .pt(px(10.))
                    .px(px(6.))
                    .child(self.import_action(first, cx)),
            )
            .children(self.import_result(cx));
        body.into_any_element()
    }

    /// "Import", or the bar while it runs.
    fn import_action(&self, first: bool, cx: &Context<Self>) -> AnyElement {
        let p = palette(cx);
        if let Stage::Running(run) = &self.import.stage {
            return div()
                .debug_selector(|| "import-progress".into())
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .debug_selector(|| "import-progress-text".into())
                        .child(run.text()),
                )
                .child(
                    div()
                        .h(px(3.))
                        .w_full()
                        .rounded(CORNER)
                        .overflow_hidden()
                        .recessed(p.line, p)
                        .child(
                            div()
                                .debug_selector(|| "import-bar".into())
                                .h_full()
                                .w(relative(run.share().clamp(0., 1.)))
                                .rounded(CORNER)
                                .bg(hsla(p.accent)),
                        ),
                )
                .into_any_element();
        }
        if first && matches!(self.import.stage, Stage::Done(_)) {
            let next = text_button("first-continue", "Continue", cx)
                .on_click(cx.listener(|this, _, window, cx| this.finish_first_launch(window, cx)));
            return div().flex().child(next).into_any_element();
        }
        let button = text_button("import-start", "Import", cx);
        let button = if self.import.can_start(&self.data(cx).browsers) {
            button.on_click(cx.listener(|this, _, _, cx| this.start_import(cx)))
        } else {
            button.opacity(0.4).cursor_default()
        };
        let skip = text_button("first-skip", "Skip", cx)
            .on_click(cx.listener(|this, _, window, cx| this.finish_first_launch(window, cx)));
        div()
            .flex()
            .gap(px(8.))
            .when(first, |row| row.child(skip))
            .child(button)
            .into_any_element()
    }

    /// What the last import took, and what it could not.
    fn import_result(&self, cx: &Context<Self>) -> Option<Div> {
        let p = palette(cx);
        let Stage::Done(report) = &self.import.stage else {
            return None;
        };
        let problems = report.problems();
        Some(
            div()
                .debug_selector(|| "import-result".into())
                .pt(px(12.))
                .pl(px(6.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .debug_selector(|| "import-summary".into())
                        .child(report.summary()),
                )
                .children(problems.into_iter().enumerate().map(|(at, line)| {
                    div()
                        .debug_selector(move || format!("import-problem-{at}"))
                        .text_color(hsla(p.danger))
                        .child(line)
                })),
        )
    }

    pub(super) fn import_file_row(&self, cx: &mut Context<Self>) -> AnyElement {
        // The system's file picker is out of reach of the prototype.
        let buttons = div()
            .flex()
            .gap(px(8.))
            .child(text_button("import-bookmarks-file", "Bookmarks (HTML)", cx))
            .child(text_button("import-passwords-file", "Passwords (CSV)", cx))
            .into_any_element();
        setting_row(Item::ImportFile, None, Some(buttons), cx).into_any_element()
    }

    /// "Import": starts the run and its clock.
    pub(in crate::ui) fn start_import(&mut self, cx: &mut Context<Self>) {
        if self.import.start(&self.store.read(cx).browsers) {
            self.sync_import_clock(cx);
        }
        cx.notify();
    }

    /// Runs the clock of the import while it runs; a window frozen for a
    /// picture does not run it.
    pub(in crate::ui) fn sync_import_clock(&mut self, cx: &mut Context<Self>) {
        if self.data(cx).frozen || !self.import.is_running() {
            self.import_clock = None;
        } else if self.import_clock.is_none() {
            self.import_clock = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    // The window can close during the wait.
                    let Ok(running) = this.update(cx, |this, cx| {
                        let running = this.import.tick();
                        if !running {
                            this.import_clock = None;
                        }
                        cx.notify();
                        running
                    }) else {
                        break;
                    };
                    if !running {
                        break;
                    }
                }
            }));
        }
    }
}
