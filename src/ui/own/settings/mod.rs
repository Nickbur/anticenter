//! The settings page: the list of sections on the left, one section on the
//! right, and a field that looks through the rows of all of them.

mod blocking;
mod fields;
mod general;
mod import;
mod items;
mod privacy;
mod rows;
mod scenes;
mod sign_in;
mod sites;
mod sync;

use super::{self as own, nothing_found, search_field};
use crate::model::own::OwnPage;
use crate::model::sections::{Item, Section, found};
use crate::ui::Browser;
use crate::ui::theme::{CORNER, hsla, palette};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(in crate::ui) use fields::SettingsFields;
pub(in crate::ui) use privacy::ClearChoice;
use rows::{choice_rows, switch_over};

const NAV_WIDTH: Pixels = px(190.);
/// In a sheet narrower than `NAV_COMPACT_BELOW` the list of sections is this wide,
/// with less space around it.
const NAV_COMPACT: Pixels = px(150.);
const COMPACT_SIDE: Pixels = px(12.);
const NAV_COMPACT_BELOW: f32 = 700.;
const NAV_ROW: Pixels = px(34.);
const SIDE: Pixels = px(24.);
const TOP: Pixels = px(40.);
const COLUMN: Pixels = px(620.);

impl Browser {
    pub(in crate::ui) fn settings_page(
        &self,
        section: Section,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let sheet = self.sheet_width(window);
        let compact = sheet < NAV_COMPACT_BELOW;
        let side = if sheet < own::COMPACT_BELOW {
            px(16.)
        } else {
            px(40.)
        };
        let query = self.own.settings.search.read(cx).value().to_string();
        let searching = !query.trim().is_empty();
        let content = if searching {
            self.found_rows(&query, compact, window, cx)
        } else {
            self.section_rows(section, compact, window, cx)
        };
        let heading = if searching {
            "Search results"
        } else {
            section.title()
        };
        div()
            .id("settings-page")
            .debug_selector(|| "settings-page".into())
            .size_full()
            .flex()
            .child(self.nav(section, searching, compact, window, cx))
            .child(
                div()
                    .id("settings-content")
                    .debug_selector(|| "settings-content".into())
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .text_color(hsla(p.text))
                    .child(
                        div().w_full().px(side).pt(TOP).pb(TOP).child(
                            div()
                                .debug_selector(|| "settings-column".into())
                                .w_full()
                                .max_w(COLUMN)
                                .flex()
                                .flex_col()
                                .gap(px(20.))
                                .child(
                                    div()
                                        .text_size(px(22.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(heading),
                                )
                                .child(content),
                        ),
                    ),
            )
    }

    /// The search field over the list of sections.
    fn nav(
        &self,
        current: Section,
        searching: bool,
        compact: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (nav, side) = if compact {
            (NAV_COMPACT, COMPACT_SIDE)
        } else {
            (NAV_WIDTH, SIDE)
        };
        let p = palette(cx);
        let rows = Section::ALL.map(|section| {
            let chosen = section == current && !searching;
            div()
                .id(("settings-section", section as usize))
                .debug_selector(move || format!("settings-section-{}", section.slug()))
                .h(NAV_ROW)
                .px(px(14.))
                .flex()
                .flex_none()
                .items_center()
                .rounded(CORNER)
                .cursor_pointer()
                .when(chosen, |row| row.bg(hsla(p.select)))
                .when(!chosen, |row| {
                    row.hover(move |style| style.bg(hsla(p.hover)))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.show_section(section, window, cx);
                }))
                .child(section.title())
        });
        div()
            .debug_selector(|| "settings-nav".into())
            // The line at its right edge is part of the box.
            .w(nav + side * 2. + px(1.))
            .h_full()
            .flex_none()
            .px(side)
            .pt(TOP)
            .flex()
            .flex_col()
            .gap(px(16.))
            .border_r_1()
            .border_color(hsla(p.line))
            .child(div().flex().child(search_field(
                "settings-search",
                &self.own.settings.search,
                window,
                cx,
            )))
            // A low window cuts the list: it scrolls, so every section is reachable.
            .child(
                div()
                    .id("settings-sections")
                    .debug_selector(|| "settings-sections".into())
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .overflow_y_scroll()
                    .children(rows),
            )
    }

    /// The rows of one section between lines.
    fn section_rows(
        &self,
        section: Section,
        compact: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let signed_in = self.data(cx).account.is_some();
        let rows = section
            .items()
            .iter()
            .filter(|item| signed_in || !item.needs_account())
            .map(|item| self.item_view(*item, compact, window, cx))
            .collect::<Vec<_>>();
        rows_between_lines(rows, cx)
    }

    /// What the search found: the rows, each group under its section's name.
    fn found_rows(
        &self,
        query: &str,
        compact: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let data = self.data(cx);
        let groups = found(query, &data.settings, data.account.is_some());
        if groups.is_empty() {
            return nothing_found(
                "settings-nothing-found",
                "settings-clear-search",
                query,
                &self.own.settings.search,
                cx,
            )
            .into_any_element();
        }
        let mut column = div()
            .debug_selector(|| "settings-found".into())
            .flex()
            .flex_col()
            .gap(px(24.));
        for (section, items) in groups {
            let rows = items
                .iter()
                .map(|item| self.item_view(*item, compact, window, cx))
                .collect::<Vec<_>>();
            column = column.child(
                div()
                    .debug_selector(move || format!("found-{}", section.slug()))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(section.title()),
                    )
                    .child(rows_between_lines(rows, cx)),
            );
        }
        column.into_any_element()
    }

    /// A section of the list was pressed: its page replaces this one, and the
    /// search is over.
    fn show_section(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        self.own
            .settings
            .search
            .update(cx, |input, cx| input.set_value("", window, cx));
        let page = OwnPage::Settings(section);
        if self.tabs.active().own_page() != Some(page) {
            self.open_address(page.address(), window, cx);
        }
        cx.notify();
    }

    /// Opens the settings: where they are open already they stay at their
    /// section, unless `section` names one.
    pub(in crate::ui) fn open_settings(
        &mut self,
        section: Option<Section>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = OwnPage::Settings(section.unwrap_or(Section::General));
        let Some(id) = self.tabs.showing(page) else {
            self.open_own(page, window, cx);
            return;
        };
        self.show_tab(id, window, cx);
        if section.is_some() && self.tabs.active().own_page() != Some(page) {
            self.open_address(page.address(), window, cx);
        }
    }
}

/// Rows with a line over the first and under each.
fn rows_between_lines(rows: Vec<AnyElement>, cx: &App) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(hsla(palette(cx).line))
        .children(rows)
        .into_any_element()
}

/// One row: the name, and under it the caption in `muted` where there is
/// one, with the control at the right.
fn setting_row(item: Item, caption: Option<String>, control: Option<AnyElement>, cx: &App) -> Div {
    let p = palette(cx);
    let head = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(item.name())
        .children(caption.map(|caption| {
            div()
                .debug_selector(move || format!("caption-{}", item.id()))
                .text_size(px(12.))
                .text_color(hsla(p.muted))
                .child(caption)
        }));
    div()
        .debug_selector(move || format!("row-{}", item.id()))
        .w_full()
        .min_h(px(52.))
        .py(px(10.))
        .flex()
        .items_center()
        .gap(px(16.))
        .border_b_1()
        .border_color(hsla(p.line))
        .child(head)
        .children(control)
}

/// A row whose choices or lists stand under its name.
fn stacked_row(item: Item, caption: Option<String>, body: AnyElement, cx: &App) -> Div {
    let p = palette(cx);
    div()
        .debug_selector(move || format!("row-{}", item.id()))
        .w_full()
        .py(px(10.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .border_b_1()
        .border_color(hsla(p.line))
        .child(div().child(item.name()))
        .children(caption.map(|caption| {
            div()
                .text_size(px(12.))
                .text_color(hsla(p.muted))
                .child(caption)
        }))
        .child(div().mx(px(-6.)).child(body))
}
