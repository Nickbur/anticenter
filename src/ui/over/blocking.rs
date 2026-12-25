//! The popover of the shield: what was blocked here and a switch for the site.

use super::{Over, frame, heading, requests_blocked};
use crate::model::blocking::{Blocked, Kind};
use crate::model::text::counted;
use crate::ui::relief::Relief;
use crate::ui::theme::{hsla, palette, tabular_numbers};
use crate::ui::{Browser, Cut, carved, hint, switch};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The list of domains scrolls past this height.
const LIST_HEIGHT: Pixels = px(220.);

impl Browser {
    /// What the blocker stopped on the page in front, of one kind or of all.
    /// A page whose site was never reached had nothing blocked, whatever its
    /// last visit left (AC50).
    pub(in crate::ui) fn blocked_here(&self, host: &str, kind: Option<Kind>, cx: &App) -> u32 {
        if !self.tabs.active().reached() {
            return 0;
        }
        let blocking = &self.data(cx).blocking;
        kind.map_or_else(|| blocking.total(host), |kind| blocking.count(host, kind))
    }

    /// The shield at the end of the address field, with the count of what was
    /// blocked on the page. The field has no shield without a site in it.
    pub(in crate::ui) fn shield(&self, window: &Window, cx: &mut Context<Self>) -> Option<Div> {
        let p = palette(cx);
        let host = self.active_host()?;
        let count = self.blocked_here(host, None, cx);
        let button = self
            .field_button("blocking", Over::Blocking, cx)
            .when(!self.is_open(Over::Blocking), |button| {
                button.tooltip(hint("Blocking"))
            })
            .child(carved("shield", 16., hsla(p.muted), p))
            .when(count > 0, |button| {
                button.px(px(8.)).gap(px(5.)).child(
                    div()
                        .debug_selector(|| "blocking-count".into())
                        .text_size(px(12.))
                        .font_features(tabular_numbers())
                        .text_color(hsla(p.accent))
                        .child(count.to_string()),
                )
            });
        Some(self.hung_in_field(Over::Blocking, button, || {
            self.blocking_popover(host, window, cx)
        }))
    }

    fn blocking_popover(
        &self,
        name: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let (off, total, ads, trackers) = (
            self.data(cx).blocking.is_off(name),
            self.blocked_here(name, None, cx),
            self.blocked_here(name, Some(Kind::Ad), cx),
            self.blocked_here(name, Some(Kind::Tracker), cx),
        );
        let panel = frame("blocking-popover", 340., 12., window, cx)
            .gap(px(12.))
            .child(heading(title(name, off, total)));
        let panel = if total > 0 {
            panel
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(count_row("Ads", ads, cx))
                        .child(count_row("Trackers", trackers, cx)),
                )
                .child(self.domain_list(name, cx))
        } else {
            panel
        };
        panel
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.))
                            .child(div().min_w_0().cut().child(format!("Block on {name}")))
                            .child(switch("blocking-switch", !off, p).on_click(
                                cx.listener(move |this, _, _, cx| this.set_blocking_here(off, cx)),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(hsla(p.muted))
                            .child("The page loads again when you change it."),
                    ),
            )
            .child(div().h(px(1.)).flex_none().cut_line(p))
            .child(
                div()
                    .debug_selector(|| "blocking-week".into())
                    .text_size(px(12.))
                    .text_color(hsla(p.muted))
                    .font_features(tabular_numbers())
                    .child(week_text(
                        self.data(cx).blocking.week(self.data(cx).clock.today()),
                    )),
            )
    }

    fn domain_list(&self, name: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let report = self.data(cx).blocking.report(name);
        let rows = report
            .iter()
            .map(|row| domain_row(row, cx))
            .collect::<Vec<_>>();
        div()
            .id("blocking-domains")
            .debug_selector(|| "blocking-domains".into())
            .max_h(LIST_HEIGHT)
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll()
            .children(rows)
    }

    /// The switch turns blocking on or off for this host and loads the page
    /// again, so that it is seen without and with the blocker.
    fn set_blocking_here(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(name) = self.active_host().map(String::from) else {
            return;
        };
        self.edit(cx, |store| store.blocking.set_off(&name, !on));
        self.start_loading(cx);
    }
}

/// What was stopped on every site in the last 7 days, today with them.
fn week_text(count: u32) -> String {
    if count == 0 {
        "Nothing was blocked in the last 7 days".to_string()
    } else {
        format!(
            "{} in the last 7 days",
            counted(count, "request blocked", "requests blocked")
        )
    }
}

/// The heading: what was blocked, or why nothing is.
fn title(host: &str, off: bool, total: u32) -> String {
    if off {
        format!("Blocking is off for {host}")
    } else if total == 0 {
        "Nothing was blocked here".to_string()
    } else {
        requests_blocked(total)
    }
}

fn count_row(label: &'static str, count: u32, cx: &App) -> Div {
    div().flex().justify_between().child(label).child(
        div()
            .font_features(tabular_numbers())
            .text_color(hsla(palette(cx).muted))
            .child(count.to_string()),
    )
}

fn domain_row(row: &Blocked, cx: &App) -> Div {
    let p = palette(cx);
    div()
        .flex()
        .justify_between()
        .gap(px(12.))
        .text_size(px(12.))
        .text_color(hsla(p.muted))
        .child(div().min_w_0().cut().child(row.domain.clone()))
        .child(
            div()
                .flex_none()
                .font_features(tabular_numbers())
                .child(row.count.to_string()),
        )
}

#[cfg(test)]
mod tests {
    use super::{title, week_text};

    #[test]
    fn the_week_is_counted_in_words() {
        assert_eq!(
            week_text(3_381),
            "3,381 requests blocked in the last 7 days"
        );
        assert_eq!(week_text(1), "1 request blocked in the last 7 days");
        assert_eq!(week_text(0), "Nothing was blocked in the last 7 days");
    }

    #[test]
    fn the_heading_says_what_was_blocked_or_why_nothing_was() {
        assert_eq!(title("a.example", false, 14), "14 requests blocked");
        assert_eq!(title("a.example", false, 1), "1 request blocked");
        assert_eq!(title("a.example", false, 0), "Nothing was blocked here");
        assert_eq!(title("a.example", true, 0), "Blocking is off for a.example");
    }
}
