//! The first launch (spec 9.1): a sheet over the whole window, no tabs and no
//! toolbar. The search engine is chosen first, none beforehand; then the
//! import is offered; then the window turns into the usual one.

use super::relief::Relief;
use super::theme::{self, CORNER, hsla, palette};
use super::toolbar::window_buttons;
use super::{Answers, Browser, GAP, drag_area, text_button};
use crate::assets::LOGO;
use crate::model::settings::SearchEngine;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const COLUMN: Pixels = px(440.);
const ROW: Pixels = px(48.);
const TOP: Pixels = px(48.);
/// The order of the engines in the pictures and the tests.
const DEMO_SEED: u64 = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    Engine,
    Import,
}

/// Where the first launch is.
pub(super) struct FirstLaunch {
    pub step: Step,
    pub chosen: Option<SearchEngine>,
    /// The engines in the order this launch lists them, the same all through.
    order: [SearchEngine; 5],
}

impl FirstLaunch {
    /// `fixed` lists the engines in the order the pictures show.
    pub fn new(fixed: bool) -> FirstLaunch {
        let seed = if fixed {
            DEMO_SEED
        } else {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(DEMO_SEED, |since| u64::from(since.subsec_nanos()))
        };
        FirstLaunch {
            step: Step::Engine,
            chosen: None,
            order: SearchEngine::shuffled(seed),
        }
    }

    pub fn order(&self) -> [SearchEngine; 5] {
        self.order
    }
}

impl Browser {
    /// The whole window of the first launch.
    pub(super) fn first_launch_view(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let Some(first) = &self.first else {
            return div();
        };
        let content = match first.step {
            Step::Engine => self.engine_step(first, cx),
            Step::Import => self.import_step(cx),
        };
        let top = div()
            .h(TOP)
            .flex()
            .flex_none()
            .child(drag_area("drag-first-launch").flex_1().h_full())
            .when(!cfg!(target_os = "macos"), |bar| {
                bar.child(window_buttons(window, cx))
            });
        let sheet = div()
            .id("first-launch")
            .debug_selector(|| "first-launch".into())
            .relative()
            .flex_1()
            .min_h_0()
            .mx(GAP)
            .mb(GAP)
            .child(
                div()
                    .id("first-launch-scroll")
                    .size_full()
                    .rounded(theme::CORNER)
                    .overflow_y_scroll()
                    .bg(hsla(p.surface))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w(COLUMN)
                            .max_w_full()
                            .mx_auto()
                            .my_auto()
                            .py(px(32.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .child(content),
                    ),
            )
            .child(super::sheet::corners(p.ground));
        div().size_full().flex().flex_col().child(top).child(sheet)
    }

    /// Step 1: the logo, the heading and the five engines, none chosen.
    fn engine_step(&self, first: &FirstLaunch, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let chosen = first.chosen;
        let rows = first
            .order()
            .map(|engine| self.first_engine_row(engine, chosen == Some(engine), cx));
        let ready = chosen.is_some();
        let button = text_button("first-continue", "Continue", cx);
        let button = if ready {
            button.on_click(cx.listener(|this, _, window, cx| this.first_continue(window, cx)))
        } else {
            button.opacity(0.4).cursor_default()
        };
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .child(img(LOGO).size(px(64.)))
            .child(
                div()
                    .pt(px(16.))
                    .text_size(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Choose a search engine"),
            )
            .child(
                div()
                    .pb(px(16.))
                    .text_color(hsla(p.muted))
                    .child("You can change it in the settings at any time."),
            )
            .child(
                div()
                    .debug_selector(|| "first-engines".into())
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(rows),
            )
            .child(
                div()
                    .pt(px(16.))
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(button)
                    .when(!ready, |row| {
                        row.child(
                            div()
                                .debug_selector(|| "first-hint".into())
                                .text_color(hsla(p.muted))
                                .child("Choose one to continue"),
                        )
                    }),
            )
    }

    /// One engine as a row of 48: a mark and the name.
    fn first_engine_row(
        &self,
        engine: SearchEngine,
        chosen: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let id = engine.id();
        let mark = div()
            .size(px(16.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded_full()
            .border_1()
            .border_color(hsla(if chosen { p.text } else { p.input }))
            .when(chosen, |mark| {
                mark.child(div().size(px(8.)).rounded_full().bg(hsla(p.text)))
            });
        div()
            .id((
                "first-engine",
                SearchEngine::ALL
                    .iter()
                    .position(|e| *e == engine)
                    .unwrap_or(0),
            ))
            .debug_selector(move || format!("first-engine-{id}"))
            .h(ROW)
            .px(px(18.))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(14.))
            .rounded(CORNER)
            .cursor_pointer()
            .border_1()
            .text_color(hsla(p.text))
            .border_color(hsla(if chosen { p.text } else { p.input }))
            // The engines stand as plates; the chosen one is pressed in.
            .when(chosen, |row| row.answers(p.select, true, p))
            .when(!chosen, |row| {
                row.raised(p.field, p).answers(p.hover, false, p)
            })
            .on_click(cx.listener(move |this, _, _, cx| this.choose_engine(engine, cx)))
            .child(mark)
            .child(engine.name())
    }

    /// Step 2: the import of the settings, with "Skip" beside "Import".
    fn import_step(&self, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_center()
                    .text_size(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Bring your data along"),
            )
            .child(
                div()
                    .pb(px(12.))
                    .text_center()
                    .text_color(hsla(p.muted))
                    .child("Bookmarks, passwords and history from the browsers on this computer."),
            )
            .child(self.import_body(true, cx))
    }

    pub(super) fn choose_engine(&mut self, engine: SearchEngine, cx: &mut Context<Self>) {
        if let Some(first) = self
            .first
            .as_mut()
            .filter(|first| first.step == Step::Engine)
        {
            first.chosen = Some(engine);
            cx.notify();
        }
    }

    /// Up and Down: the engine next to the chosen one; the first, with none.
    pub(super) fn first_move(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(first) = self
            .first
            .as_ref()
            .filter(|first| first.step == Step::Engine)
        else {
            return;
        };
        let order = first.order();
        let now = first
            .chosen
            .and_then(|engine| order.iter().position(|each| *each == engine));
        let at = match now {
            None if step < 0 => order.len() - 1,
            None => 0,
            Some(at) => (at as isize + step).clamp(0, order.len() as isize - 1) as usize,
        };
        self.choose_engine(order[at], cx);
    }

    /// The button of the first step and Enter: the engine is kept and the
    /// import is offered. On the second step Enter starts the import, or
    /// ends the first launch when it is done.
    pub(super) fn first_continue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(first) = self.first.as_mut() else {
            return;
        };
        match first.step {
            Step::Engine => {
                let Some(engine) = first.chosen else {
                    return;
                };
                first.step = Step::Import;
                self.edit(cx, |store| store.settings.engine = Some(engine));
                cx.notify();
            }
            Step::Import => {
                if matches!(self.import.stage, crate::model::import::Stage::Done(_)) {
                    self.finish_first_launch(window, cx);
                } else if self.import.can_start(&self.data(cx).browsers) {
                    self.start_import(cx);
                }
            }
        }
    }

    /// Escape on the second step is "Skip".
    pub(super) fn first_skip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .first
            .as_ref()
            .is_some_and(|first| first.step == Step::Import)
        {
            self.finish_first_launch(window, cx);
        }
    }

    /// "Skip", or "Continue" after an import: the window turns into the
    /// usual one, with a new tab and the caret in its address field.
    pub(super) fn finish_first_launch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.first.take().is_none() {
            return;
        }
        window.focus(&self.focus, cx);
        self.focus_address(window, cx);
        cx.notify();
    }
}
