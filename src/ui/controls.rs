//! The small parts every view is made of: buttons, switches, fields, icons.

use super::theme::{CORNER, Palette, hsla, palette};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;

/// An icon that can be pressed: the hand over it, `muted` until it has a state.
/// One that has nothing to do is dimmed, with an arrow over it.
pub(super) fn icon_button(
    id: impl Into<SharedString>,
    name: &str,
    enabled: bool,
    cx: &App,
) -> Stateful<Div> {
    round_icon_button(id, name, enabled, 34., cx)
}

/// An icon button for a row of a menu or a bar, which are lower than the toolbar.
pub(super) fn small_icon_button(
    id: impl Into<SharedString>,
    name: &str,
    cx: &App,
) -> Stateful<Div> {
    round_icon_button(id, name, true, 28., cx)
}

pub(super) fn round_icon_button(
    id: impl Into<SharedString>,
    name: &str,
    enabled: bool,
    size: f32,
    cx: &App,
) -> Stateful<Div> {
    let p = palette(cx);
    let id: SharedString = id.into();
    let selector = id.to_string();
    let button = div()
        .id(id)
        .debug_selector(move || selector)
        .size(px(size))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(CORNER)
        .child(drawing(name, 16., hsla(p.muted)));
    if enabled {
        button
            .cursor_pointer()
            .hover(move |style| style.bg(hsla(p.hover)))
    } else {
        button.opacity(0.4).cursor_default()
    }
}

/// The tooltip of a button: its name, with the key when it has one.
pub(super) fn hint(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// A switch. On, the track is `text` and the knob `ground`; off, the track is
/// `field` with an `input` border and the knob `muted`: it is not live, so it
/// has no `accent`.
pub(super) fn switch(id: &'static str, on: bool, p: Palette) -> Stateful<Div> {
    let knob = div()
        .size(px(14.))
        .rounded_full()
        .bg(hsla(if on { p.ground } else { p.muted }));
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .w(px(36.))
        .h(px(20.))
        .px(px(3.))
        .flex()
        .flex_none()
        .items_center()
        .when(on, |track| track.justify_end())
        .rounded_full()
        .cursor_pointer()
        .bg(hsla(if on { p.text } else { p.field }))
        .border_1()
        .border_color(hsla(if on { p.text } else { p.input }))
        .child(knob)
}

/// A field with a text in it, in the look of the address field. The ring
/// of `accent` is the focus.
pub(super) fn text_field(input: &Entity<InputState>, window: &Window, cx: &App) -> Div {
    let p = palette(cx);
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    div()
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(CORNER)
        .bg(hsla(p.field))
        .border_1()
        .border_color(hsla(if focused { p.accent } else { p.input }))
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

/// A button with a text, outlined so that it stands out on every surface.
pub(super) fn text_button(
    id: &'static str,
    label: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let p = palette(cx);
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .h(px(34.))
        .px(px(16.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(CORNER)
        .cursor_pointer()
        .bg(hsla(p.field))
        .border_1()
        .border_color(hsla(p.input))
        .text_color(hsla(p.text))
        .hover(move |style| style.bg(hsla(p.line)))
        .child(label.into())
}

pub(super) fn drawing(name: &str, size: f32, colour: Hsla) -> Svg {
    svg()
        .path(crate::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(colour)
}

/// What stands for a site without an icon: its letter on a disc.
pub(super) fn disc(letter: char, cx: &App) -> Div {
    let p = palette(cx);
    div()
        .size(px(16.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(hsla(p.field))
        .text_color(hsla(p.muted))
        .text_size(px(9.))
        .font_weight(FontWeight::BOLD)
        .child(letter.to_string())
}

/// One of several choices, as a row with a round mark: the chosen one has a
/// ring and a dot in `text`. The mark is not live, so it has no `accent`.
pub(super) fn choice_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    chosen: bool,
    p: Palette,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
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
        .id(id)
        .debug_selector(move || selector)
        .h(px(32.))
        .px(px(6.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .rounded(CORNER)
        .cursor_pointer()
        .hover(move |style| style.bg(hsla(p.hover)))
        .child(mark)
        .child(label.into())
}

/// A box that is ticked or not, with its label: the ticked one is filled with
/// `text` and holds a check. It is not live, so it has no `accent`.
pub(super) fn check_row(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    checked: bool,
    p: Palette,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
    let mark = div()
        .size(px(16.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(CORNER)
        .border_1()
        .border_color(hsla(if checked { p.text } else { p.input }))
        .when(checked, |mark| {
            mark.bg(hsla(p.text))
                .child(drawing("check", 12., hsla(p.ground)))
        });
    div()
        .id(id)
        .debug_selector(move || selector)
        .h(px(32.))
        .px(px(6.))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .rounded(CORNER)
        .cursor_pointer()
        .hover(move |style| style.bg(hsla(p.hover)))
        .child(mark)
        .child(label.into())
}

/// A word that does something when pressed, underlined so that it reads as a
/// link.
pub(super) fn link(id: &'static str, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .flex_none()
        .cursor_pointer()
        .underline()
        .child(label.into())
}

/// Text that does not fit is cut off and says so with three dots: the
/// keyboard has no ellipsis character.
pub(super) trait Cut: Styled + Sized {
    /// Cut at its end: for titles and paths.
    fn cut(self) -> Self {
        self.overflow_hidden()
            .whitespace_nowrap()
            .text_overflow(TextOverflow::Truncate("...".into()))
    }

    /// Cut in its middle: for names whose end, such as an extension, matters.
    fn cut_middle(self) -> Self {
        self.overflow_hidden()
            .whitespace_nowrap()
            .text_overflow(TextOverflow::TruncateMiddle("...".into()))
    }
}

impl<E: Styled + Sized> Cut for E {}

/// Where the element that holds it stood when it was drawn last: views that
/// choose what to show by their own width read it in the next frame.
pub(super) type Measure = Rc<Cell<Option<Bounds<Pixels>>>>;

/// A part of the element that writes down where that element stands, and asks
/// for another frame when the place changed.
pub(super) fn measured(cell: &Measure) -> impl IntoElement {
    let cell = cell.clone();
    canvas(
        move |bounds, window, _| {
            if cell.get() != Some(bounds) {
                cell.set(Some(bounds));
                window.refresh();
            }
        },
        |_, (), _, _| (),
    )
    .absolute()
    .size_full()
}

/// What follows the pointer while a row is dragged: its title, below and to the
/// right, so that the place under the pointer stays in sight.
pub(super) struct DragPreview {
    pub title: String,
    /// Where the row was taken, from its top left corner.
    pub taken_at: Point<Pixels>,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let title = div()
            .h(px(30.))
            .max_w(px(240.))
            .px(px(14.))
            .flex()
            .items_center()
            .rounded(CORNER)
            .bg(hsla(p.select))
            .text_color(hsla(p.text))
            .text_size(px(13.))
            .child(div().min_w_0().cut().child(self.title.clone()));
        div()
            .pl(self.taken_at.x + px(14.))
            .pt(self.taken_at.y + px(12.))
            .child(title)
    }
}

/// A part of the window that moves it like a title bar, and maximizes it by a
/// double click. Windows knows it by its kind, macOS is asked for the move.
pub(super) fn drag_area(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .window_control_area(WindowControlArea::Drag)
        .on_click(|event, window, _| {
            if event.click_count() == 2 {
                window.titlebar_double_click();
            }
        })
        .when(cfg!(target_os = "macos"), |area| {
            area.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
        })
}

/// macOS draws its three buttons over the top left corner of the window.
pub(super) fn has_traffic_lights(window: &Window) -> bool {
    cfg!(target_os = "macos") && !window.is_fullscreen()
}
