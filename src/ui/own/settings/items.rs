//! The rows of the sections that hold only switches and choices, and the
//! way every row is picked.

use super::general::stepper;
use super::{setting_row, stacked_row};
use crate::assets::LOGO;
use crate::config::{LICENSE_ADDRESS, PRODUCT_NAME, REPOSITORY_ADDRESS};
use crate::model::own::OwnPage;
use crate::model::sections::Item;
use crate::model::settings::{SearchEngine, ThemeChoice};
use crate::ui::store::Store;
use crate::ui::theme::{self, hsla, palette};
use crate::ui::{Browser, choice_row, link, switch, text_button};
use gpui_kit::*;

impl Browser {
    /// The row of `item`, as it stands in its section and in the search.
    pub(in crate::ui) fn item_view(
        &self,
        item: Item,
        compact: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            Item::OnStart => self.on_start_row(window, cx),
            Item::DefaultBrowser => self.default_browser_row(cx),
            Item::Languages => self.languages_row(cx),
            Item::Spelling => self.spelling_row(cx),
            Item::Engine => self.engine_row(cx),
            Item::Matches
            | Item::Suggestions
            | Item::AskClose
            | Item::Unencrypted
            | Item::Gestures => self.plain_switch_row(item, cx),
            Item::BlockedWeek => self.blocked_week_row(cx),
            Item::AutoUpdate => self.auto_update_row(cx),
            Item::Sleep => self.sleep_row(cx),
            Item::BlockAds | Item::BlockTrackers | Item::BlockCookies | Item::BlockDangerous => {
                self.block_row(item, cx)
            }
            Item::FilterLists => self.filter_lists_row(compact, cx),
            Item::BlockingOff => self.blocking_off_row(cx),
            Item::KeepHistory => self.keep_history_row(cx),
            Item::ClearOnClose => self.clear_on_close_row(cx),
            Item::ClearData => self.clear_data_row(cx),
            Item::Dns => self.dns_row(cx),
            Item::SiteAnswers => self.site_answers_row(cx),
            Item::SiteList => self.site_list_row(window, cx),
            Item::PrivateWindow | Item::SendsNothing => {
                setting_row(item, item.caption(&self.data(cx).settings), None, cx)
                    .into_any_element()
            }
            Item::OfferPasswords
            | Item::FillPasswords
            | Item::ConfirmPasswords
            | Item::ShowPasswords => self.passwords_row(item, cx),
            Item::ImportBrowser => self.import_browser_row(cx),
            Item::ImportFile => self.import_file_row(cx),
            Item::SyncAccount => self.sync_account_row(cx),
            Item::SyncWhat => self.sync_what_row(cx),
            Item::SyncComputers => self.sync_computers_row(cx),
            Item::Theme => self.theme_row(cx),
            Item::PageZoom => self.page_zoom_row(cx),
            Item::FontSize | Item::LeastSize => self.size_row(item, cx),
            Item::DownloadFolder | Item::AskWhere => self.downloads_row(item, cx),
            Item::Product => self.product_row(cx),
            Item::Updates => self.updates_row(cx),
            Item::Links => self.links_row(cx),
        }
    }

    /// A row with a switch at its right: `on` is what it shows, `toggle`
    /// what a press does.
    pub(super) fn switch_row(
        &self,
        item: Item,
        id: &'static str,
        on: bool,
        toggle: fn(&mut Store),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let control = switch(id, on, p)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, toggle);
            }))
            .into_any_element();
        setting_row(
            item,
            item.caption(&self.data(cx).settings),
            Some(control),
            cx,
        )
        .into_any_element()
    }

    fn default_browser_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let button = (!self.data(cx).settings.default_browser).then(|| {
            // The system's own dialog is out of reach of the prototype.
            text_button("make-default", "Make it the default", cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.edit(cx, |store| store.settings.default_browser = true);
                }))
                .into_any_element()
        });
        let item = Item::DefaultBrowser;
        setting_row(item, item.caption(&self.data(cx).settings), button, cx).into_any_element()
    }

    fn engine_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let chosen = self.data(cx).settings.engine;
        let choices = SearchEngine::ALL.map(|engine| {
            choice_row(
                format!("engine-{}", engine.id()),
                engine.name(),
                chosen == Some(engine),
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| store.settings.engine = Some(engine));
            }))
        });
        let body = div().flex().flex_col().children(choices).into_any_element();
        stacked_row(Item::Engine, None, body, cx).into_any_element()
    }

    /// The rows that are a switch and nothing else.
    fn plain_switch_row(&self, item: Item, cx: &mut Context<Self>) -> AnyElement {
        let settings = &self.data(cx).settings;
        let (id, on, toggle): (_, _, fn(&mut Store)) = match item {
            Item::Matches => ("switch-matches", settings.show_matches, |store| {
                store.settings.show_matches ^= true;
            }),
            Item::Suggestions => ("switch-suggestions", settings.suggestions, |store| {
                store.settings.suggestions ^= true;
            }),
            Item::AskClose => ("switch-ask-close", settings.ask_close, |store| {
                store.settings.ask_close ^= true;
            }),
            Item::Gestures => ("switch-gestures", settings.gestures, |store| {
                store.settings.gestures ^= true;
            }),
            _ => ("switch-unencrypted", settings.ask_unencrypted, |store| {
                store.settings.ask_unencrypted ^= true;
            }),
        };
        self.switch_row(item, id, on, toggle, cx)
    }

    fn passwords_row(&self, item: Item, cx: &mut Context<Self>) -> AnyElement {
        match item {
            Item::OfferPasswords => self.switch_row(
                item,
                "switch-offer",
                self.data(cx).settings.offer_passwords,
                |store| store.settings.offer_passwords = !store.settings.offer_passwords,
                cx,
            ),
            Item::FillPasswords => self.switch_row(
                item,
                "switch-fill",
                self.data(cx).settings.fill_passwords,
                |store| store.settings.fill_passwords = !store.settings.fill_passwords,
                cx,
            ),
            Item::ConfirmPasswords => self.switch_row(
                item,
                "switch-confirm",
                self.data(cx).settings.confirm_passwords,
                |store| store.settings.confirm_passwords = !store.settings.confirm_passwords,
                cx,
            ),
            _ => {
                let show = text_button("show-passwords", "Show passwords", cx)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_own(OwnPage::Passwords, window, cx);
                    }))
                    .into_any_element();
                setting_row(item, None, Some(show), cx).into_any_element()
            }
        }
    }

    fn theme_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let current = self.data(cx).settings.theme;
        let choices = ThemeChoice::ALL.map(|choice| {
            choice_row(
                format!("theme-{}", choice.id()),
                choice.label(),
                current == choice,
                p,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.edit(cx, |store| store.settings.theme = choice);
                theme::apply(cx, choice.forced_dark());
                cx.notify();
            }))
        });
        let body = div().flex().flex_col().children(choices).into_any_element();
        stacked_row(Item::Theme, None, body, cx).into_any_element()
    }

    fn page_zoom_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let item = Item::PageZoom;
        let settings = &self.data(cx).settings;
        let (zoom, caption) = (settings.zoom, item.caption(settings));
        let step = |store: &mut Store, by| {
            if by > 0 {
                store.settings.zoom_in();
            } else {
                store.settings.zoom_out();
            }
        };
        let control = stepper("zoom", format!("{zoom}%"), step, cx);
        setting_row(item, caption, Some(control), cx).into_any_element()
    }

    fn downloads_row(&self, item: Item, cx: &mut Context<Self>) -> AnyElement {
        if item == Item::AskWhere {
            return self.switch_row(
                item,
                "switch-ask",
                self.data(cx).settings.ask_where,
                |store| store.settings.ask_where = !store.settings.ask_where,
                cx,
            );
        }
        // The system's folder picker is out of reach of the prototype.
        let change = text_button("change-folder", "Change folder", cx).into_any_element();
        setting_row(
            item,
            item.caption(&self.data(cx).settings),
            Some(change),
            cx,
        )
        .into_any_element()
    }

    fn product_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let item = Item::Product;
        div()
            .debug_selector(|| "row-product".into())
            .w_full()
            .py(px(16.))
            .flex()
            .items_center()
            .gap(px(16.))
            .border_b_1()
            .border_color(hsla(p.line))
            .child(img(LOGO).size(px(64.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .debug_selector(|| "about-version".into())
                            .text_size(px(15.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{PRODUCT_NAME} {}", env!("CARGO_PKG_VERSION"))),
                    )
                    .children(
                        item.caption(&self.data(cx).settings)
                            .map(|line| div().text_color(hsla(p.muted)).child(line)),
                    ),
            )
            .into_any_element()
    }

    fn auto_update_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let item = Item::AutoUpdate;
        let settings = &self.data(cx).settings;
        let (on, caption) = (settings.auto_update, item.caption(settings));
        let control =
            switch("switch-auto-update", on, p).on_click(cx.listener(|this, _, _, cx| {
                this.store
                    .update(cx, |store, cx| store.toggle_auto_update(cx));
            }));
        setting_row(item, caption, Some(control.into_any_element()), cx).into_any_element()
    }

    /// Which version is out, and what can be done about it.
    fn updates_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let data = self.data(cx);
        let line = data.updates.line(data.clock.today());
        let controls = self.update_controls(cx);
        setting_row(Item::Updates, Some(line), controls, cx).into_any_element()
    }

    fn links_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let open = |id: &'static str,
                    label: &'static str,
                    address: &'static str,
                    cx: &mut Context<Self>| {
            link(id, label).on_click(cx.listener(move |this, _, window, cx| {
                this.open_address_in_new_tab(address, window, cx);
            }))
        };
        div()
            .debug_selector(|| "row-links".into())
            .w_full()
            .py(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .gap(px(20.))
                    .child(open("about-source", "Source code", REPOSITORY_ADDRESS, cx))
                    .child(open("about-licenses", "Licenses", LICENSE_ADDRESS, cx)),
            )
            .child(
                div()
                    .debug_selector(|| "about-author".into())
                    .text_color(hsla(p.muted))
                    .child("I build Anticenter alone, as open source. Mykola Burakov"),
            )
            .into_any_element()
    }
}
