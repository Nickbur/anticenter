//! The pages of the browser itself, which fill the sheet of a tab: one
//! column with a heading, a search field with the page's actions, and rows
//! between lines.

mod downloads;
mod history;
mod password_dialog;
mod passwords;
mod settings;

use super::relief::Relief;
use super::theme::{CORNER, hsla, palette};
use super::{Browser, carved, text_button};
use crate::model::clock;
use crate::model::own::OwnPage;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use jiff::civil::Date;
use std::collections::HashMap;

pub(super) use password_dialog::PasswordForm;
pub(super) use password_dialog::labelled;
pub(super) use passwords::Secret;
pub(super) use settings::{ClearChoice, SettingsFields};

/// The column is at most this wide, and stands this far from the top.
const COLUMN: Pixels = px(760.);
const TOP: Pixels = px(40.);
/// The space at the sides of a page, and the same in a sheet narrower than
/// `COMPACT_BELOW`.
const SIDE: Pixels = px(24.);
const COMPACT_SIDE: Pixels = px(16.);
pub(super) const COMPACT_BELOW: f32 = 620.;
/// A list narrower than this shows less in a row.
const NARROW_LIST: f32 = 560.;
const ROW: Pixels = px(48.);
/// The group the buttons that show under the pointer belong to.
const ROW_GROUP: &str = "own-row";

/// What a page puts over its rows: its id, its heading, its search field and
/// the scroll position when the page needs to read it.
pub(super) struct Head<'a> {
    pub id: &'static str,
    pub heading: &'static str,
    pub search: (&'static str, &'a Entity<InputState>),
    pub scroll: Option<&'a ScrollHandle>,
}

/// The state of the pages that is not in the profile: what is typed into
/// their fields and what a password shows for a while.
pub(super) struct Own {
    pub(super) history_search: Entity<InputState>,
    pub(super) downloads_search: Entity<InputState>,
    pub(super) passwords_search: Entity<InputState>,
    /// How far the history is scrolled: a long history draws only its visible rows.
    pub(super) history_scroll: ScrollHandle,
    pub(super) settings: SettingsFields,
    pub(super) site: Entity<InputState>,
    pub(super) user: Entity<InputState>,
    pub(super) password: Entity<InputState>,
    /// The passwords that are shown, each with the timer that hides it.
    pub(super) shown: HashMap<u64, Task<()>>,
    /// The password that was copied last, while "Copied" is on its button.
    pub(super) copied: Option<(u64, Task<()>)>,
    /// The system has confirmed who is at the computer; ends by itself.
    pub(super) confirmed: Option<Task<()>>,
    /// Empties the clipboard of the password that was copied last.
    pub(super) clipboard: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl Own {
    pub fn new(window: &mut Window, cx: &mut Context<Browser>) -> Own {
        let field = |window: &mut Window, cx: &mut Context<Browser>, placeholder: &'static str| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let history_search = field(window, cx, "Search history");
        let downloads_search = field(window, cx, "Search downloads");
        let passwords_search = field(window, cx, "Search passwords");
        let site = field(window, cx, "");
        let user = field(window, cx, "");
        let password = cx.new(|cx| InputState::new(window, cx).masked(true));
        let mut subscriptions = Vec::new();
        for search in [&history_search, &downloads_search, &passwords_search] {
            subscriptions.push(cx.subscribe(search, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        for field in [&site, &user, &password] {
            subscriptions.push(
                cx.subscribe_in(field, window, |this, _, event, window, cx| match event {
                    InputEvent::PressEnter { .. } => this.accept_dialog(window, cx),
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }),
            );
        }
        Own {
            settings: SettingsFields::new(window, cx),
            history_search,
            downloads_search,
            passwords_search,
            history_scroll: ScrollHandle::new(),
            site,
            user,
            password,
            shown: HashMap::new(),
            copied: None,
            confirmed: None,
            clipboard: None,
            _subscriptions: subscriptions,
        }
    }

    /// The fields of the dialog of a password, top to bottom.
    pub fn password_fields(&self) -> Vec<Entity<InputState>> {
        vec![self.site.clone(), self.user.clone(), self.password.clone()]
    }

    /// A password stays shown only while its tab is in front.
    pub fn hide_all(&mut self) {
        self.shown.clear();
    }
}

impl Browser {
    /// The page `page` in the sheet of the active tab.
    pub(super) fn own_page(
        &self,
        page: OwnPage,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        match page {
            OwnPage::History => self.history_page(window, cx),
            OwnPage::Downloads => self.downloads_page(window, cx),
            OwnPage::Passwords => self.passwords_page(window, cx),
            OwnPage::Settings(section) => self.settings_page(section, window, cx),
        }
    }

    /// The search field of the page in front, if it has one.
    fn active_search(&self) -> Option<Entity<InputState>> {
        match self.tabs.active().own_page()? {
            OwnPage::History => Some(self.own.history_search.clone()),
            OwnPage::Downloads => Some(self.own.downloads_search.clone()),
            OwnPage::Passwords => Some(self.own.passwords_search.clone()),
            OwnPage::Settings(_) => Some(self.own.settings.search.clone()),
        }
    }

    /// Types `text` into the search field of the page in front, as the user
    /// would.
    pub(super) fn type_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(search) = self.active_search() {
            search.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.focus(window, cx);
            });
        }
        cx.notify();
    }

    /// Shows `page`: in the tab that has it, or in a tab of its own; a tab
    /// that has nothing on it yet is used for it.
    pub(super) fn open_own(&mut self, page: OwnPage, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.tabs.showing(page) {
            self.show_tab(id, window, cx);
            if self.tabs.active().own_page() != Some(page) {
                self.open_address(page.address(), window, cx);
            }
        } else if self.tabs.active().address.is_none() {
            self.open_address(page.address(), window, cx);
        } else {
            self.open_address_in_new_tab(page.address(), window, cx);
        }
    }
}

impl Browser {
    /// The side space of a page narrows when the sheet does.
    pub(super) fn own_side(&self, window: &Window) -> Pixels {
        if self.sheet_width(window) < COMPACT_BELOW {
            COMPACT_SIDE
        } else {
            SIDE
        }
    }

    /// The width a list of rows has, which decides how much a row shows.
    pub(super) fn list_width(&self, window: &Window) -> f32 {
        self.sheet_width(window) - 2. * f32::from(self.own_side(window))
    }

    /// The list is too narrow for the columns of a row: they go under each
    /// other.
    pub(super) fn list_narrow(&self, window: &Window) -> bool {
        self.list_width(window) < NARROW_LIST
    }

    /// The heading, the search field with the page's actions, and the page.
    fn frame(
        &self,
        head: Head,
        actions: Vec<AnyElement>,
        body: AnyElement,
        window: &Window,
        cx: &App,
    ) -> Stateful<Div> {
        let Head {
            id,
            heading,
            search,
            scroll,
        } = head;
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .size_full()
            .overflow_y_scroll()
            .when_some(scroll, |page, scroll| page.track_scroll(scroll))
            .child(
                div()
                    .w_full()
                    .px(self.own_side(window))
                    .pt(TOP)
                    .pb(TOP)
                    .child(
                        div()
                            .debug_selector(move || format!("{id}-column"))
                            .w_full()
                            .max_w(COLUMN)
                            .mx_auto()
                            .flex()
                            .flex_col()
                            .gap(px(20.))
                            .child(
                                div()
                                    .text_size(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(heading),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(search_field(search.0, search.1, window, cx))
                                    .children(actions),
                            )
                            .child(body),
                    ),
            )
    }
}

/// A field of 36 with a magnifier, in the look of the address field.
pub(in crate::ui) fn search_field(
    id: &'static str,
    input: &Entity<InputState>,
    window: &Window,
    cx: &App,
) -> Div {
    let p = palette(cx);
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    div()
        .debug_selector(move || id.to_string())
        .flex_1()
        .min_w_0()
        .h(px(36.))
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(CORNER)
        .border_1()
        .border_color(hsla(if focused { p.accent } else { p.input }))
        .recessed(p.field, p)
        .child(carved("search", 16., hsla(p.muted), p))
        .child(
            div().flex_1().min_w_0().h_full().child(
                Input::new(input)
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false)
                    .px_0()
                    .h_full()
                    .text_size(px(13.)),
            ),
        )
}

/// A button of the page's actions, as high as the search field. One with
/// nothing to do is dimmed and does nothing.
fn action(id: &'static str, label: &'static str, enabled: bool, cx: &App) -> Stateful<Div> {
    let button = text_button(id, label, cx).h(px(36.));
    if enabled {
        button
    } else {
        button.opacity(0.4).cursor_default()
    }
}

/// The height of the name of a day: its space over it, a line of text and 8 px
/// under it. A history that draws only the rows in view needs it exact.
fn heading_height(first: bool) -> f32 {
    // 13 px text at the default line height of 1.618.
    const LINE: f32 = 13. * std::f32::consts::GOLDEN_RATIO;
    (if first { 8. } else { 24. }) + LINE + 8.
}

/// The name of a day above its rows; every day but the first stands 24 px
/// below the one before.
fn day_heading(date: Date, today: Date, first: bool) -> Div {
    div()
        .debug_selector(move || format!("day-{date}"))
        .h(px(heading_height(first)))
        .flex_none()
        .pt(px(if first { 8. } else { 24. }))
        .pb(px(8.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(clock::day_label(date, today))
}

/// A list of rows: a line over the first and one under each.
fn list(rows: Vec<Stateful<Div>>, p: super::theme::Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .border_t_1()
        .border_color(hsla(p.line))
        .children(rows)
}

/// One row of a list: 48 high, a line under it, a ground under the pointer.
fn row(id: impl Into<ElementId>, selector: String, cx: &App) -> Stateful<Div> {
    let p = palette(cx);
    div()
        .id(id)
        .debug_selector(move || selector)
        .group(ROW_GROUP)
        .h(ROW)
        .px(px(8.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(hsla(p.line))
        .hover(move |style| style.bg(hsla(p.hover)))
}

/// Something that shows only while the pointer is over its row.
pub(in crate::ui) fn on_hover(content: impl IntoElement) -> Div {
    on_hover_in(ROW_GROUP, content)
}

/// The same for a row that is in the group `group`.
pub(in crate::ui) fn on_hover_in(group: &'static str, content: impl IntoElement) -> Div {
    div()
        .flex_none()
        .invisible()
        .group_hover(group, |style| style.visible())
        .child(content)
}

/// What a page says when it has nothing: a heading, a line, maybe a button.
pub(in crate::ui) fn empty(
    selector: &'static str,
    heading: &'static str,
    text: &'static str,
    button: Option<Stateful<Div>>,
    cx: &App,
) -> Div {
    div()
        .debug_selector(move || selector.to_string())
        .pt(px(40.))
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .child(
            div()
                .max_w(px(420.))
                .text_color(hsla(palette(cx).muted))
                .child(text),
        )
        .children(button.map(|button| div().pt(px(8.)).flex().child(button)))
}

/// "Nothing found for "tomato"" with the button that clears the search.
pub(in crate::ui) fn nothing_found<V: 'static>(
    selector: &'static str,
    clear: &'static str,
    query: &str,
    search: &Entity<InputState>,
    cx: &Context<V>,
) -> Div {
    let search = search.clone();
    let button =
        text_button(clear, "Clear search", cx).on_click(cx.listener(move |_, _, window, cx| {
            search.update(cx, |input, cx| input.set_value("", window, cx));
        }));
    let heading = format!("Nothing found for \"{}\"", query.trim());
    div()
        .debug_selector(move || selector.to_string())
        .pt(px(40.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading),
        )
        .child(button)
}
