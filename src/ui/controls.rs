//! The small parts every view is made of: buttons, switches, fields, icons.

use super::relief::{EDGE, Relief};
use super::theme::{CORNER, Palette, hsla, palette};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::cell::Cell;
use std::rc::Rc;

/// The line of the text in a field, and of a text that stands in the place of
/// a field until it takes the focus. It is even, as the fields are: an odd one
/// starts between two pixels, and on a screen of one pixel to a point it is
/// rounded to another place than the line of the input.
pub(super) const LINE: Pixels = px(20.);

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

/// An icon button of the toolbar that opens a popover: it stays held down
/// while the popover is open.
pub(super) fn popover_button(
    id: impl Into<SharedString>,
    name: &str,
    open: bool,
    cx: &App,
) -> Stateful<Div> {
    let p = palette(cx);
    icon_plate(id, name, 34., p)
        .cursor_pointer()
        .answers(p.hover, open, p)
}

pub(super) fn round_icon_button(
    id: impl Into<SharedString>,
    name: &str,
    enabled: bool,
    size: f32,
    cx: &App,
) -> Stateful<Div> {
    let p = palette(cx);
    let button = icon_plate(id, name, size, p);
    if enabled {
        button.cursor_pointer().answers(p.hover, false, p)
    } else {
        button.opacity(0.4).cursor_default()
    }
}

/// The square of an icon button with its carved icon, before it answers the
/// pointer.
fn icon_plate(id: impl Into<SharedString>, name: &str, size: f32, p: Palette) -> Stateful<Div> {
    let id: SharedString = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector)
        .size(px(size))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(CORNER)
        .child(carved(name, 16., hsla(p.muted), p))
}

/// How a button answers the pointer (passport, "Light and relief"): a plate in
/// the colour `under` rises beneath it, and sinks while it is held down. A
/// `held` one, whose popover is open or whose answer is the chosen one, stays
/// sunk and does not rise. Rows of lists only light up, flat.
///
/// It sets the hover style, which GPUI lets an element have once: a button
/// that answers takes no other hover.
pub(super) trait Answers: StatefulInteractiveElement + Styled + Sized {
    fn answers(self, under: u32, held: bool, p: Palette) -> Self {
        if held {
            sunk(self, under, p)
        } else {
            self.hover(move |style| style.raised(under, p))
                .active(move |style| sunk(style, under, p))
        }
    }
}

impl<E: StatefulInteractiveElement + Styled + Sized> Answers for E {}

fn sunk<E: Styled>(element: E, under: u32, p: Palette) -> E {
    element.bg(hsla(under)).pressed(p)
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
    // The knob slides in a groove: a plate in a cut.
    let knob = div()
        .size(px(14.))
        .rounded_full()
        .raised(if on { p.ground } else { p.muted }, p);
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
        .border_1()
        .border_color(hsla(if on { p.text } else { p.input }))
        .recessed(if on { p.text } else { p.field }, p)
        .child(knob)
}

/// A field with a text in it, in the look of the address field: cut into the
/// surface. The ring of `accent` is the focus.
pub(super) fn text_field(input: &Entity<InputState>, window: &Window, cx: &App) -> Div {
    let p = palette(cx);
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    div()
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(CORNER)
        .border_1()
        .border_color(hsla(if focused { p.accent } else { p.input }))
        .recessed_field(p.field, p)
        .child(field_input(input, px(13.)))
}

/// The input of a field. It keeps the height of its own size: hung from the
/// top of the field its line stands lower than the middle, so it is held in
/// the middle, on a line of `LINE`.
pub(super) fn field_input(input: &Entity<InputState>, text_size: Pixels) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .child(
            Input::new(input)
                .appearance(false)
                .bordered(false)
                .focus_bordered(false)
                // The field around it has the padding.
                .px_0()
                .h_full()
                .line_height(LINE)
                .text_size(text_size),
        )
}

/// A button with a text, outlined so that it stands out on every surface: a
/// plate on it.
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
        .border_1()
        .border_color(hsla(p.input))
        .text_color(hsla(p.text))
        .raised(p.field, p)
        .answers(p.line, false, p)
        .child(label.into())
}

/// An icon drawn flat: for what is live or alarming, which gives light of its
/// own, and for marks on a fill. Icons with no state are [`carved`].
pub(super) fn drawing(name: &str, size: f32, colour: Hsla) -> Svg {
    svg()
        .path(crate::assets::icon(name))
        .size(px(size))
        .flex_none()
        .text_color(colour)
}

/// An icon cut into what it stands on (passport, "Light and relief"): the lit
/// lip of the cut shows under the glyph.
pub(super) fn carved(name: &str, size: f32, colour: Hsla, p: Palette) -> Div {
    let (lip_name, glyph_name) = (format!("lip-{name}"), format!("glyph-{name}"));
    let lip = drawing(name, size, p.lip.hsla())
        .debug_selector(move || lip_name)
        .absolute()
        .top(EDGE)
        .left_0();
    let glyph = drawing(name, size, colour)
        .debug_selector(move || glyph_name)
        .absolute()
        .top_0()
        .left_0();
    div()
        .relative()
        .size(px(size))
        .flex_none()
        .child(lip)
        .child(glyph)
}

/// What stands for a site without an icon: its letter on a disc, cut into
/// the row.
pub(super) fn disc(letter: char, cx: &App) -> Div {
    let p = palette(cx);
    div()
        .size(px(16.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .recessed(p.field, p)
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
        .recessed(p.field, p)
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
        .recessed(if checked { p.text } else { p.field }, p)
        .when(checked, |mark| {
            mark.child(drawing("check", 12., hsla(p.ground)))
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

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI's own `test` attribute would come with it.
    use super::{Answers, icon_button, popover_button, sunk, text_button};
    use crate::ui::relief::Relief;
    use crate::ui::theme::{self, DARK, LIGHT, hsla, palette};
    use gpui_kit::{Fill, InteractiveElement, StyleRefinement, Styled, TestAppContext, div};

    fn fill(colour: u32) -> Option<Fill> {
        Some(hsla(colour).into())
    }

    #[test]
    fn held_down_a_button_sinks_into_its_colour() {
        for p in [DARK, LIGHT] {
            let sinks = sunk(StyleRefinement::default(), p.line, p);
            assert_eq!(sinks.background, fill(p.line));
            assert_eq!(
                sinks.box_shadow,
                StyleRefinement::default().pressed(p).box_shadow
            );
        }
    }

    #[test]
    fn a_held_button_stays_sunk_and_a_free_one_stands_flat() {
        for p in [DARK, LIGHT] {
            let mut held = div().id("held").answers(p.line, true, p);
            assert_eq!(held.style().background, fill(p.line));
            assert_eq!(
                held.style().box_shadow,
                StyleRefinement::default().pressed(p).box_shadow
            );
            let mut free = div().id("free").answers(p.line, false, p);
            assert_eq!(free.style().background, None);
            assert_eq!(free.style().box_shadow, None);
        }
    }

    #[test]
    fn a_button_at_rest_is_flat_and_an_outlined_one_stands() {
        let app = TestAppContext::single();
        app.update(|cx| {
            gpui_kit::init(cx);
            theme::apply(cx, Some(true));
            let p = palette(cx);
            let mut ghost = icon_button("ghost", "back", true, cx);
            assert_eq!(ghost.style().box_shadow, None);
            let mut closed = popover_button("closed", "menu", false, cx);
            assert_eq!(closed.style().box_shadow, None);
            let mut open = popover_button("open", "menu", true, cx);
            assert_eq!(
                open.style().box_shadow,
                StyleRefinement::default().pressed(p).box_shadow
            );
            assert_eq!(open.style().background, fill(p.hover));
            let mut outlined = text_button("outlined", "Save", cx);
            assert_eq!(
                outlined.style().box_shadow,
                StyleRefinement::default().raised(p.field, p).box_shadow
            );
            assert_eq!(outlined.style().background, fill(p.field));
        });
    }
}
