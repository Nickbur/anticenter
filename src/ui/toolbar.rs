//! The row over the page: moving around, the address, the window buttons.

use super::command::{Command, key_hint};
use super::menus::has_menu_bar;
use super::over::{Over, Side};
use super::theme::{Palette, hsla, palette};
use super::{
    Browser, drag_area, drawing, has_traffic_lights, hint, icon_button, popover_button, tab_column,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::f32::consts::{FRAC_PI_2, TAU};

pub(super) const HEIGHT: Pixels = px(48.);

/// Back and forward, by the keys of this system.
const BACK_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd+["
} else {
    "Alt+Left"
};
const FORWARD_KEY: &str = if cfg!(target_os = "macos") {
    "Cmd+]"
} else {
    "Alt+Right"
};

/// Where the window's own controls begin, from its left edge: over the discs of
/// the tabs, or after the buttons that macOS draws there. The menu of Windows
/// stands there.
pub(super) fn controls_left(window: &Window) -> f32 {
    if has_traffic_lights(window) {
        76.
    } else {
        tab_column::DISC_LEFT
    }
}

impl Browser {
    pub(super) fn toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let tab = self.tabs.active();
        // A dimmed button has nothing to do, so a press on it does nothing.
        let back = icon_button("back", "back", tab.can_go_back(), cx)
            .tooltip(hint(format!("Back ({BACK_KEY})")))
            .on_click(cx.listener(|this, _, window, cx| this.go_back(window, cx)));
        let forward = icon_button("forward", "forward", tab.can_go_forward(), cx)
            .tooltip(hint(format!("Forward ({FORWARD_KEY})")))
            .on_click(cx.listener(|this, _, window, cx| this.go_forward(window, cx)));
        let reload = if tab.is_loading() {
            icon_button("stop", "stop", true, cx)
                .tooltip(hint("Stop"))
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)))
        } else {
            icon_button("reload", "reload", true, cx)
                .tooltip(hint(key_hint("Reload", "R")))
                .on_click(cx.listener(|this, _, _, cx| this.reload(cx)))
        };
        div()
            .h(HEIGHT)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .pl(px(4.))
            // The buttons of a macOS window take the whole top of a folded
            // column, so the toolbar begins after them, with the menu when the
            // commands are not in the menu bar.
            .when(
                has_traffic_lights(window) && self.is_folded(window),
                |bar| {
                    let bar = bar.pl(px(controls_left(window) - tab_column::DISCS));
                    if has_menu_bar(cx) {
                        bar
                    } else {
                        bar.child(self.menu_button(window, cx))
                    }
                },
            )
            .child(back)
            .child(forward)
            .child(reload)
            .child(self.address_field(window, cx))
            .child(self.downloads_button(window, cx))
            .child(self.closed_tabs_button(window, cx))
            .children(self.update_button(cx))
            .child(drag_area("drag-toolbar").flex_none().w(px(12.)).h_full())
            .when(!cfg!(target_os = "macos"), |bar| {
                bar.child(window_buttons(window, cx))
            })
    }
}

impl Browser {
    /// The arrow, with a ring around it that fills while a download runs.
    fn downloads_button(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let button = popover_button("downloads", "download", self.is_open(Over::Downloads), cx)
            .relative()
            .when(!self.is_open(Over::Downloads), |button| {
                button.tooltip(hint(Command::Downloads.hint()))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.toggle_over(Over::Downloads, window, cx)),
            )
            .when_some(self.data(cx).downloads.progress(), |button, share| {
                button.child(progress_ring(share, p))
            });
        self.hung(Over::Downloads, Side::Right, button, |this| {
            this.downloads_popover(window, cx)
        })
    }

    pub(super) fn menu_button(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let button = popover_button("menu", "menu", self.is_open(Over::Menu), cx)
            .relative()
            .children(self.update_mark(cx))
            // Over an open popover the words would cover its first row; so it is
            // with every button that has one.
            .when(!self.is_open(Over::Menu), |button| {
                button.tooltip(hint("Menu"))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.toggle_over(Over::Menu, window, cx)),
            );
        self.hung(Over::Menu, Side::Left, button, |this| this.menu(window, cx))
    }

    /// A button of the toolbar and the popover that hangs under it, lined up
    /// with its edge at `side`.
    pub(super) fn hung(
        &self,
        over: Over,
        side: Side,
        button: impl IntoElement,
        content: impl FnOnce(&Self) -> Stateful<Div>,
    ) -> Div {
        div()
            .relative()
            .flex_none()
            .child(button)
            .children(self.popover(over, side, || content(self)))
    }
}

/// A ring around a button: a `line` track and an `accent` arc from the top
/// that covers `share` of it.
fn progress_ring(share: f32, p: Palette) -> Div {
    div().absolute().top_0().left_0().size_full().child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let radius = bounds.size.width / 2. - px(2.);
                paint_arc(window, bounds.center(), radius, 1., hsla(p.line));
                paint_arc(window, bounds.center(), radius, share, hsla(p.accent));
            },
        )
        .size_full(),
    )
}

/// An arc of 2 px that starts at the top and turns `share` of a full circle.
fn paint_arc(window: &mut Window, centre: Point<Pixels>, radius: Pixels, share: f32, colour: Hsla) {
    const STEPS: f32 = 72.;
    let steps = (STEPS * share).ceil().max(1.);
    let mut path = PathBuilder::stroke(px(2.));
    for step in 0..=steps as u32 {
        let angle = -FRAC_PI_2 + TAU * share * step as f32 / steps;
        let at = point(
            centre.x + radius * angle.cos(),
            centre.y + radius * angle.sin(),
        );
        if step == 0 {
            path.move_to(at);
        } else {
            path.line_to(at);
        }
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, colour);
    }
}

/// Minimize, maximize and close: the system presses them, it knows these
/// places by their kind.
pub(super) fn window_buttons(window: &Window, cx: &App) -> Div {
    let p = palette(cx);
    let button = |id: &'static str, name: &'static str, area: WindowControlArea| {
        // On `danger` the cross is written like a text on a filled button.
        let (over, icon) = if area == WindowControlArea::Close {
            (p.danger, p.on_fill())
        } else {
            (p.hover, p.text)
        };
        div()
            .id(id)
            .debug_selector(move || id.to_string())
            .w(px(46.))
            .h_full()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .window_control_area(area)
            .group(id)
            .hover(move |style| style.bg(hsla(over)))
            .child(
                drawing(name, 14., hsla(p.text))
                    .group_hover(id, move |style| style.text_color(hsla(icon))),
            )
    };
    let size = if window.is_maximized() {
        "window-restore"
    } else {
        "window-maximize"
    };
    div()
        .h_full()
        .flex()
        .flex_none()
        .child(button(
            "window-minimize",
            "window-minimize",
            WindowControlArea::Min,
        ))
        .child(button("window-maximize", size, WindowControlArea::Max))
        .child(button("window-close", "close", WindowControlArea::Close))
}
