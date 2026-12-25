//! The popover of the lock: how the page was reached and what was blocked.

use super::{Over, frame, heading, requests_blocked};
use crate::model::page::{Page, Trouble};
use crate::model::tabs::{Tab, host};
use crate::ui::address::connection;
use crate::ui::command::Command;
use crate::ui::theme::{hsla, palette};
use crate::ui::trouble::EXPIRED_ON;
use crate::ui::{Browser, carved, drawing, text_button};
use gpui_kit::*;

/// How the page was reached, in a line.
fn connection_text(tab: &Tab) -> String {
    if !tab.reached() {
        "No connection was made".to_string()
    } else if matches!(tab.target(), Page::Trouble(Trouble::Certificate)) {
        format!("The certificate ran out on {EXPIRED_ON}")
    } else if matches!(tab.target(), Page::Trouble(Trouble::Dangerous)) {
        "The site is on the lists of dangerous ones".to_string()
    } else if connection(tab).1 {
        "The connection isn't encrypted".to_string()
    } else {
        "The connection is encrypted".to_string()
    }
}

/// What the blocker did on the site, in a line.
fn blocked_text(off: bool, total: u32) -> String {
    match (off, total) {
        (true, _) => "Blocking is off here".to_string(),
        (false, 0) => "No requests blocked".to_string(),
        (false, count) => requests_blocked(count),
    }
}

impl Browser {
    pub(in crate::ui) fn site_info(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let tab = self.tabs.active();
        let name = tab.address.as_deref().map_or("", host).to_string();
        let (icon, unsafe_connection) = connection(tab);
        let connection_text = connection_text(tab);
        let tone = if unsafe_connection { p.danger } else { p.text };
        let blocked = blocked_text(
            self.data(cx).blocking.is_off(&name),
            self.blocked_here(&name, None, cx),
        );
        let clearing = match &self.cleared {
            Some(line) => div()
                .debug_selector(|| "site-cleared".into())
                .text_color(hsla(p.muted))
                .child(line.clone())
                .into_any_element(),
            None => text_button("site-clear", "Clear site data", cx)
                .on_click(cx.listener(|this, _, _, cx| this.clear_site_data(cx)))
                .into_any_element(),
        };
        let own_rules = self.data(cx).sites.own_rules(&name);
        let rules = (!own_rules.is_empty()).then(|| {
            div()
                .debug_selector(|| "site-info-rules".into())
                .text_color(hsla(p.muted))
                .child(own_rules.join(", "))
        });
        let site = name.clone();
        let settings = text_button("site-info-settings", "Site settings", cx).on_click(
            cx.listener(move |this, _, window, cx| this.open_site_rules(&site, window, cx)),
        );
        frame("site-info", 320., 12., window, cx)
            .gap(px(12.))
            .child(heading(name))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .text_color(hsla(tone))
                    .child(if unsafe_connection {
                        drawing(icon, 16., hsla(tone)).into_any_element()
                    } else {
                        carved(icon, 16., hsla(tone), p).into_any_element()
                    })
                    .child(div().min_w_0().child(connection_text)),
            )
            .child(
                div()
                    .id("site-info-blocked")
                    .debug_selector(|| "site-info-blocked".into())
                    .h(px(32.))
                    .px(px(12.))
                    .mx(px(-12.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |style| style.bg(hsla(p.hover)))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_over(Over::Blocking, window, cx);
                    }))
                    .child(blocked),
            )
            .children(rules)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(settings)
                    .child(clearing),
            )
            .child(
                super::super::link("site-info-report", Command::ReportPage.label()).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.run(Command::ReportPage, window, cx);
                    }),
                ),
            )
    }

    fn clear_site_data(&mut self, cx: &mut Context<Self>) {
        let name = self
            .tabs
            .active()
            .address
            .as_deref()
            .map_or("", host)
            .to_string();
        self.cleared = Some(match self.edit(cx, |store| store.sites.clear(&name)) {
            Some(data) => format!("Cleared {}", data.text()),
            None => "This site has stored nothing".to_string(),
        });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{blocked_text, connection_text};
    use crate::demo;
    use crate::model::page::{Page, Trouble};

    #[test]
    fn the_line_names_how_the_page_was_reached() {
        let mut tabs = demo::profile().tabs;
        assert_eq!(
            connection_text(tabs.active()),
            "The connection is encrypted"
        );
        tabs.activate_number(5);
        assert_eq!(
            connection_text(tabs.active()),
            "The connection isn't encrypted"
        );
        tabs.active_mut().page = Page::Trouble(Trouble::Certificate);
        assert_eq!(
            connection_text(tabs.active()),
            "The certificate ran out on 3 December 2026"
        );
        // An address without encryption that never answered made no
        // connection at all, safe or not.
        for trouble in [Trouble::Offline, Trouble::NotFound] {
            tabs.active_mut().page = Page::Trouble(trouble);
            assert_eq!(connection_text(tabs.active()), "No connection was made");
        }
    }

    #[test]
    fn the_blocked_line_says_off_none_one_and_many() {
        assert_eq!(blocked_text(true, 14), "Blocking is off here");
        assert_eq!(blocked_text(false, 0), "No requests blocked");
        assert_eq!(blocked_text(false, 1), "1 request blocked");
        assert_eq!(blocked_text(false, 14), "14 requests blocked");
    }
}
