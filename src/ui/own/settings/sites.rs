//! The section "Sites": what every site may do, and everything about one site
//! in one place (AC39).

use super::general::chevron;
use super::{own, stacked_row};
use crate::model::sections::Item;
use crate::model::site::{Answer, Permission};
use crate::model::tabs::first_letter;
use crate::ui::dialog::{Content, Dialog, note};
use crate::ui::relief::Relief;
use crate::ui::theme::{CORNER, Palette, hsla, palette};
use crate::ui::{Answers, Browser, Cut, disc, switch, text_button};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const ROW: Pixels = px(48.);

impl Browser {
    pub(super) fn site_answers_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let sites = &self.data(cx).sites;
        let answers =
            Permission::ALL.map(|permission| (permission, sites.usual_answer(permission)));
        let rows = answers.map(|(permission, answer)| {
            let id = format!("usual-{}", permission.id());
            let control = segments(
                id,
                permission,
                answer,
                cx,
                |this, permission, answer, cx| {
                    this.edit(cx, |store| store.sites.set_usual_answer(permission, answer));
                },
            );
            named(permission.label(), control)
        });
        let body = div().flex().flex_col().children(rows).into_any_element();
        stacked_row(Item::SiteAnswers, None, body, cx).into_any_element()
    }

    pub(super) fn site_list_row(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let search = &self.own.settings.site_search;
        let query = search.read(cx).value().trim().to_lowercase();
        let all = self.data(cx).known_sites();
        let none = all.is_empty();
        let found: Vec<String> = all
            .into_iter()
            .filter(|site| site.contains(&query))
            .collect();
        let nothing = if none {
            Some("Nothing is set for a site yet, and none has stored anything")
        } else if found.is_empty() {
            Some("No site has this in its name")
        } else {
            None
        };
        let rows = found.into_iter().map(|site| self.site_row(site, cx));
        let rows = rows.collect::<Vec<_>>();
        let body = div()
            .flex()
            .flex_col()
            .when(!none, |body| {
                body.child(div().px(px(6.)).pb(px(6.)).flex().child(own::search_field(
                    "site-search",
                    search,
                    window,
                    cx,
                )))
            })
            .children(rows)
            .children(nothing.map(|text| {
                div()
                    .debug_selector(|| "sites-none".into())
                    .px(px(6.))
                    .py(px(6.))
                    .text_color(hsla(p.muted))
                    .child(text)
            }));
        stacked_row(Item::SiteList, None, body.into_any_element(), cx).into_any_element()
    }

    /// The name of a site and what it has of its own; a press opens the rest.
    fn site_row(&self, site: String, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let open = self.own.settings.open_site.as_deref() == Some(&*site);
        let data = self.data(cx);
        let mut rules = data.sites.own_rules(&site);
        rules.extend(data.blocking.is_off(&site).then(|| "Blocking off".into()));
        rules.extend(data.sites.data(&site).map(|data| data.text()));
        let name = site.clone();
        let selector = format!("site-{site}");
        let head = div()
            .id(SharedString::from(selector.clone()))
            .debug_selector(move || selector)
            .min_h(ROW)
            .px(px(6.))
            .py(px(6.))
            .flex()
            .items_center()
            .gap(px(12.))
            .rounded(CORNER)
            .cursor_pointer()
            .hover(move |style| style.bg(hsla(p.hover)))
            .on_click(cx.listener(move |this, _, _, cx| {
                let settings = &mut this.own.settings;
                let open = settings.open_site.as_ref() != Some(&name);
                settings.open_site = open.then(|| name.clone());
                cx.notify();
            }))
            .child(disc(first_letter(&site), cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().cut().child(site.clone()))
                    .child(
                        div()
                            .cut()
                            .text_size(px(12.))
                            .text_color(hsla(p.muted))
                            .child(rules.join(", ")),
                    ),
            )
            .child(chevron(open, cx));
        div()
            .child(head)
            .when(open, |row| row.child(self.site_rules(site, cx)))
    }

    /// Everything about one site.
    fn site_rules(&self, site: String, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let data = self.data(cx);
        let answers =
            Permission::ALL.map(|permission| (permission, data.sites.answer(&site, permission)));
        let zoom = data.sites.zoom(&site);
        let usual_zoom = data.settings.zoom;
        let (awake, off) = (data.sites.is_awake(&site), data.blocking.is_off(&site));
        let stored = data.sites.data(&site);
        let rows = answers.map(|(permission, answer)| {
            let site = site.clone();
            let id = format!("site-{}", permission.id());
            let control = segments(
                id,
                permission,
                answer,
                cx,
                move |this, permission, answer, cx| {
                    this.edit(cx, |store| {
                        store.sites.set_answer(&site, permission, answer)
                    });
                },
            );
            named(permission.label(), control)
        });
        let name = site.clone();
        let reset = zoom.map(|_| {
            text_button("site-zoom-reset", "Reset zoom", cx).on_click(
                cx.listener(move |this, _, _, cx| this.set_site_zoom(&name, usual_zoom, cx)),
            )
        });
        let zoom = quiet(format!("{}%", zoom.unwrap_or(usual_zoom)), p).children(reset);
        let name = site.clone();
        let blocking =
            switch("site-blocking", !off, p).on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| store.blocking.set_off(&name, !off))
            }));
        let name = site.clone();
        let sleep = switch("site-awake", awake, p).on_click(cx.listener(move |this, _, _, cx| {
            this.edit(cx, |store| store.sites.set_awake(&name, !awake))
        }));
        let name = site.clone();
        let clear = stored.map(|_| {
            text_button("site-data-clear", "Clear", cx).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.edit(cx, |store| store.sites.clear(&name));
                },
            ))
        });
        let stored = stored.map_or("Nothing".into(), |data| data.text());
        let forget = text_button("site-forget", "Forget this site", cx)
            .text_color(hsla(p.danger))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.show_dialog(Dialog::ForgetSite(site.clone()), window, cx);
            }));
        // Under the name of the site, after its disc.
        div()
            .debug_selector(|| "site-rules".into())
            .pl(px(28.))
            .pb(px(12.))
            .flex()
            .flex_col()
            .children(rows)
            .child(named("Zoom", zoom.into_any_element()))
            .child(named("Block ads and trackers", blocking.into_any_element()))
            .child(named("Never put to sleep", sleep.into_any_element()))
            .child(named(
                "Stored on this computer",
                quiet(stored, p).children(clear).into_any_element(),
            ))
            .child(div().pt(px(8.)).pl(px(6.)).flex().child(forget))
    }

    /// The settings open at this site, from its popovers.
    pub(in crate::ui) fn open_site_rules(
        &mut self,
        site: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings(Some(crate::model::sections::Section::Sites), window, cx);
        self.own.settings.open_site = Some(site.to_string());
        self.own
            .settings
            .site_search
            .update(cx, |input, cx| input.set_value(site, window, cx));
        cx.notify();
    }

    pub(in crate::ui) fn forget_site_content(&self, site: &str, cx: &App) -> Content {
        let text = "Its visits, cookies and data go, with everything set for it here. Bookmarks and passwords stay.";
        Content {
            heading: format!("Forget {site}?").into(),
            body: note(text, cx).into_any_element(),
            accept: "Forget site",
            danger: true,
            enabled: true,
        }
    }
}

/// A name at the left and a control at the right of a low row.
fn named(name: &'static str, control: AnyElement) -> Div {
    div()
        .min_h(px(40.))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().flex_1().min_w_0().child(name))
        .child(control)
}

/// A value that is only said, with the button that may stand after it.
fn quiet(text: String, p: Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .child(div().text_color(hsla(p.muted)).child(text))
}

/// The answers a permission can have, side by side.
fn segments(
    id: String,
    permission: Permission,
    chosen: Answer,
    cx: &mut Context<Browser>,
    set: impl Fn(&mut Browser, Permission, Answer, &mut Context<Browser>) + Clone + 'static,
) -> AnyElement {
    let p = palette(cx);
    let parts = permission.answers().iter().enumerate().map(|(at, answer)| {
        let (answer, set) = (*answer, set.clone());
        let name = format!("{id}-{}", answer.id());
        div()
            .id(SharedString::from(name.clone()))
            .debug_selector(move || name)
            .h_full()
            .w(px(56.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .when(at > 0, |part| part.border_l_1().border_color(hsla(p.input)))
            // The chosen answer is pressed into the plate of the answers.
            .when(answer == chosen, |part| part.answers(p.select, true, p))
            .when(answer != chosen, |part| {
                part.text_color(hsla(p.muted))
                    .hover(move |style| style.bg(hsla(p.hover)))
            })
            .on_click(cx.listener(move |this, _, _, cx| set(this, permission, answer, cx)))
            .child(answer.label())
    });
    div()
        .h(px(28.))
        .flex()
        .flex_none()
        .rounded(CORNER)
        .border_1()
        .border_color(hsla(p.input))
        // A plate like the outlined buttons, with the answers on it.
        .raised(p.field, p)
        .children(parts.collect::<Vec<_>>())
        .into_any_element()
}
