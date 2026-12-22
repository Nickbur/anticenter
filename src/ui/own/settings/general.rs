//! What opens on start, the languages of sites and the spelling.

use super::{choice_rows, stacked_row, switch_over};
use crate::model::languages::Chosen;
use crate::model::sections::Item;
use crate::model::settings::OnStart;
use crate::model::suggest::{address_of, looks_like_address};
use crate::ui::address::address_line;
use crate::ui::store::Store;
use crate::ui::theme::{CORNER, hsla, palette};
use crate::ui::{Browser, carved, check_row, hint, small_icon_button, text_button, text_field};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The languages to choose from scroll past this height.
const LIST_HEIGHT: Pixels = px(192.);

impl Browser {
    pub(super) fn on_start_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let current = self.data(cx).settings.on_start;
        let set = |store: &mut Store, choice| store.settings.on_start = choice;
        let choices = choice_rows(current, set, cx);
        let body = div()
            .flex()
            .flex_col()
            .children(choices)
            .when(current == OnStart::Pages, |body| {
                body.child(self.start_pages(window, cx))
            });
        stacked_row(Item::OnStart, None, body.into_any_element(), cx).into_any_element()
    }

    /// The pages the browser starts with, a field for one more, and a button
    /// that takes the pages of the open tabs.
    fn start_pages(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let pages = self.data(cx).settings.start_pages.clone();
        let rows = pages.into_iter().enumerate().map(|(at, address)| {
            let remove = small_icon_button(format!("start-page-remove-{at}"), "close", cx)
                .tooltip(hint("Don't open this page"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.edit(cx, |store| store.settings.start_pages.remove(at));
                }));
            div()
                .debug_selector(move || format!("start-page-{at}"))
                .h(px(32.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(address_line(&address, cx).min_w_0())
                .child(remove)
        });
        let rows = rows.collect::<Vec<_>>();
        let field = div()
            .debug_selector(|| "start-page-field".into())
            .flex_1()
            .min_w_0()
            .child(text_field(&self.own.settings.start_page, window, cx));
        let add = text_button("start-page-add", "Add page", cx)
            .on_click(cx.listener(|this, _, window, cx| this.add_start_page(window, cx)));
        let take = text_button("start-page-tabs", "Use the open tabs", cx)
            .on_click(cx.listener(|this, _, _, cx| this.start_with_open_tabs(cx)));
        // Under the text of the choice it belongs to.
        div()
            .pl(px(32.))
            .pr(px(6.))
            .pb(px(6.))
            .flex()
            .flex_col()
            .children(rows)
            .child(
                div()
                    .pt(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(field)
                    .child(add),
            )
            .children(self.own.settings.start_page_wrong.then(|| {
                div()
                    .debug_selector(|| "start-page-wrong".into())
                    .pt(px(4.))
                    .text_size(px(12.))
                    .text_color(hsla(palette(cx).danger))
                    .child("Enter an address like example.com")
            }))
            .child(div().pt(px(8.)).flex().child(take))
    }

    pub(super) fn add_start_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.own.settings.start_page.clone();
        let typed = field.read(cx).value().trim().to_string();
        if !looks_like_address(&typed) {
            self.own.settings.start_page_wrong = true;
            cx.notify();
            return;
        }
        let address = address_of(&typed);
        self.edit(cx, |store| {
            let pages = &mut store.settings.start_pages;
            if !pages.contains(&address) {
                pages.push(address);
            }
        });
        field.update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn start_with_open_tabs(&mut self, cx: &mut Context<Self>) {
        let tabs = self.tabs.list().iter();
        let mut pages: Vec<String> = tabs
            .filter_map(|tab| tab.site_address().map(String::from))
            .collect();
        pages.dedup();
        self.edit(cx, |store| store.settings.start_pages = pages);
    }

    pub(super) fn languages_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = Item::Languages;
        let settings = &self.data(cx).settings;
        let caption = item.caption(settings);
        let own = settings.languages.list().to_vec();
        let only = own.len() == 1;
        let rows = own
            .into_iter()
            .enumerate()
            .map(|(at, own)| self.language_row(at, own, only, cx));
        let rows = rows.collect::<Vec<_>>();
        let adding = self.own.settings.adding_language;
        let button = text_button("language-add", "Add a language", cx).on_click(cx.listener(
            |this, _, _, cx| {
                this.own.settings.adding_language = !this.own.settings.adding_language;
                cx.notify();
            },
        ));
        let body = div()
            .flex()
            .flex_col()
            .children(rows)
            .child(div().pt(px(8.)).pl(px(6.)).flex().child(button))
            .when(adding, |body| body.child(self.other_languages(cx)));
        stacked_row(item, caption, body.into_any_element(), cx).into_any_element()
    }

    fn language_row(&self, at: usize, own: Chosen, only: bool, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let (code, name) = (own.language.code, own.language.name);
        let up = small_icon_button(format!("language-up-{code}"), "chevron-up", cx)
            .tooltip(hint("Prefer this language more"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| store.settings.languages.move_up(code));
            }));
        let remove = small_icon_button(format!("language-remove-{code}"), "close", cx)
            .tooltip(hint("Remove the language"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| store.settings.languages.remove(code));
            }));
        div()
            .debug_selector(move || format!("language-{code}"))
            .h(px(32.))
            .px(px(6.))
            .flex()
            .items_center()
            .gap(px(4.))
            .child(div().flex_1().min_w_0().child(name))
            .child(div().pr(px(8.)).text_color(hsla(p.muted)).child(code))
            // The first cannot be preferred more, and one always stays.
            .child(up.when(at == 0, |up| up.invisible()))
            .child(remove.when(only, |remove| remove.invisible()))
    }

    fn other_languages(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let others = self.data(cx).settings.languages.others();
        let rows = others.map(|language| {
            let code = language.code;
            div()
                .id(code)
                .debug_selector(move || format!("language-other-{code}"))
                .h(px(32.))
                .px(px(10.))
                .flex()
                .flex_none()
                .items_center()
                .rounded(CORNER)
                .cursor_pointer()
                .hover(move |style| style.bg(hsla(p.hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.own.settings.adding_language = false;
                    this.edit(cx, |store| store.settings.languages.add(code));
                }))
                .child(language.name)
        });
        div()
            .id("languages-others")
            .debug_selector(|| "languages-others".into())
            .mt(px(8.))
            .mx(px(6.))
            .max_h(LIST_HEIGHT)
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .rounded(CORNER)
            .border_1()
            .border_color(hsla(p.input))
            .children(rows.collect::<Vec<_>>())
    }

    /// The switch, and under it the languages the spelling is checked in.
    pub(super) fn spelling_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let settings = &self.data(cx).settings;
        let on = settings.spelling;
        let own = settings.languages.list().to_vec();
        let rows = own.into_iter().map(|own| {
            let code = own.language.code;
            let id = format!("spelling-{code}");
            check_row(id, own.language.name, own.spelling, p).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.edit(cx, |store| store.settings.languages.toggle_spelling(code));
                },
            ))
        });
        let body = div().flex().flex_col().children(rows.collect::<Vec<_>>());
        switch_over(
            Item::Spelling,
            "switch-spelling",
            on,
            |store| store.settings.spelling = !store.settings.spelling,
            body,
            self,
            cx,
        )
    }

    /// The least size a site may use, or how large its text usually is, with a
    /// line of that size.
    pub(super) fn size_sample(size: u8) -> Div {
        div()
            .debug_selector(|| "size-sample".into())
            .px(px(6.))
            .min_h(px(36.))
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(px(f32::from(size)))
            .child("Text on a site looks like this")
    }
}

/// Minus, a value and plus.
pub(super) fn stepper(
    id: &'static str,
    value: String,
    step: fn(&mut Store, isize),
    cx: &mut Context<Browser>,
) -> AnyElement {
    let button = |name: &'static str, icon, label, by: isize, cx: &mut Context<Browser>| {
        small_icon_button(format!("{id}-{name}"), icon, cx)
            .tooltip(hint(label))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| step(store, by));
            }))
    };
    let minus = button("minus", "minus", "Smaller", -1, cx);
    let plus = button("plus", "plus", "Larger", 1, cx);
    div()
        .flex()
        .flex_none()
        .items_center()
        .child(minus)
        .child(
            div()
                .debug_selector(move || format!("{id}-value"))
                .w(px(64.))
                .flex()
                .justify_center()
                .font_features(crate::ui::theme::tabular_numbers())
                .child(value),
        )
        .child(plus)
        .into_any_element()
}

/// A sign that a row opens, or is open.
pub(super) fn chevron(open: bool, cx: &App) -> Div {
    let name = if open {
        "chevron-down"
    } else {
        "chevron-right"
    };
    let p = palette(cx);
    carved(name, 12., hsla(p.muted), p)
}
