//! Light falls from above (passport, "Light and relief"). A plate on the
//! ground catches it on its top edge and casts a line of shade under its lower
//! one; a cut (a field, a track, a check box) is dark inside its upper side
//! and its lower lip is lit. Live state takes no part: what is live gives
//! light of its own, so it stays flat.
//!
//! Views reach for these instead of writing shadows of their own, so that the
//! light falls the same way everywhere.

use super::theme::{self, Palette};
use gpui_kit::{BoxShadow, Hsla, Pixels, Styled, hsla, px};

/// The light catches this much of an edge: the lip under a carved icon, the
/// rim of a plate, a cut hairline.
pub(super) const EDGE: Pixels = px(1.);
/// How far the shade inside a cut spreads down from its upper side.
const SHADE_BLUR: Pixels = px(2.);
/// Two edges at the top of a field cut in, inside its border. The shade
/// darkens its upper side and the lit lip lies under its lower one, so the eye
/// finds the middle of the field one edge under the middle of its box: this
/// inset puts what stands in the field there.
pub(super) const CUT_INSET: Pixels = px(2.);

/// How high a plate stands over the window, which sets the shadow it casts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Lift {
    /// Menus, popovers, the list of suggestions, the find bar.
    Popover,
    /// Dialogs and the tab column opened over the page.
    Dialog,
}

impl Lift {
    /// The shadows of GPUI's `shadow_md` and `shadow_lg`, which these plates
    /// had before the light came.
    fn shadows(self) -> [BoxShadow; 2] {
        let cast = hsla(0., 0., 0., 0.1);
        match self {
            Lift::Popover => [
                BoxShadow::new(px(0.), px(4.), cast)
                    .blur_radius(px(6.))
                    .spread_radius(px(-1.)),
                BoxShadow::new(px(0.), px(2.), cast)
                    .blur_radius(px(4.))
                    .spread_radius(px(-2.)),
            ],
            Lift::Dialog => [
                BoxShadow::new(px(0.), px(10.), cast)
                    .blur_radius(px(15.))
                    .spread_radius(px(-3.)),
                BoxShadow::new(px(0.), px(4.), cast)
                    .blur_radius(px(6.))
                    .spread_radius(px(-4.)),
            ],
        }
    }
}

/// The lit top edge, inside the plate.
fn rim(p: Palette) -> BoxShadow {
    BoxShadow::new(px(0.), EDGE, p.rim.hsla()).inset()
}

/// The line of shade a plate on the ground casts under its lower edge.
fn drop(p: Palette) -> BoxShadow {
    BoxShadow::new(px(0.), EDGE, p.drop.hsla())
}

/// The dark upper side inside a cut.
fn shade(p: Palette) -> BoxShadow {
    BoxShadow::new(px(0.), EDGE, p.shade.hsla())
        .blur_radius(SHADE_BLUR)
        .inset()
}

/// The lit lower lip of a cut, outside it.
fn lip(p: Palette) -> BoxShadow {
    lip_of(p.lip.hsla())
}

fn lip_of(colour: Hsla) -> BoxShadow {
    BoxShadow::new(px(0.), EDGE, colour)
}

/// GPUI draws a shadow under the whole element, not only around it. So each
/// relief that casts a line outside also fills the element with `fill`, which
/// hides the rest of that shadow: a plate or a cut without a fill of its own
/// would be tinted through.
pub(super) trait Relief: Styled + Sized {
    /// A plate that stands on the ground: the active tab, a button under the
    /// pointer, an outlined button.
    fn raised(self, fill: u32, p: Palette) -> Self {
        self.bg(theme::hsla(fill)).shadow(vec![rim(p), drop(p)])
    }

    /// A plate that floats over the window, with the shadow of its height.
    fn floating(self, fill: u32, p: Palette, lift: Lift) -> Self {
        let mut shadows = vec![rim(p)];
        shadows.extend(lift.shadows());
        self.bg(theme::hsla(fill)).shadow(shadows)
    }

    /// Cut into what is under it: fields, tracks, check boxes, the disc of a
    /// site.
    fn recessed(self, fill: u32, p: Palette) -> Self {
        self.bg(theme::hsla(fill)).shadow(vec![shade(p), lip(p)])
    }

    /// A field of text cut in: what stands in it stands on the middle the eye
    /// finds, under the inset of the cut.
    fn recessed_field(self, fill: u32, p: Palette) -> Self {
        self.recessed(fill, p).pt(CUT_INSET)
    }

    /// A button held down sinks into the ground. Only the inside is shaded, so
    /// it needs no fill of its own.
    fn pressed(self, p: Palette) -> Self {
        self.shadow(vec![shade(p)])
    }

    /// The page set into the window like a picture into a frame. The lines lie
    /// outside the sheet: nothing is drawn over the site.
    fn set_in(self, fill: u32, p: Palette) -> Self {
        self.bg(theme::hsla(fill))
            .shadow(vec![BoxShadow::new(px(0.), -EDGE, p.shade.hsla()), lip(p)])
    }

    /// A hairline cut into the surface: the `line` and its lit lip under it.
    fn cut_line(self, p: Palette) -> Self {
        self.bg(theme::hsla(p.line)).shadow(vec![lip(p)])
    }
}

impl<E: Styled + Sized> Relief for E {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::{self, DARK, LIGHT};
    use gpui_kit::{Fill, StyleRefinement, point};

    fn shadows(style: StyleRefinement) -> Vec<BoxShadow> {
        style.box_shadow.expect("a shadow is set")
    }

    fn two(style: StyleRefinement) -> [BoxShadow; 2] {
        shadows(style).try_into().expect("two shadows")
    }

    fn fill(colour: u32) -> Option<Fill> {
        Some(theme::hsla(colour).into())
    }

    #[test]
    fn what_casts_a_line_outside_is_filled_so_the_shadow_does_not_show_through() {
        // A transparent frame of answers once came out grey: the shadow of its
        // lower edge lay under the whole of it.
        for p in [DARK, LIGHT] {
            let fill_of = |style: StyleRefinement| {
                assert!(shadows(style.clone()).iter().any(|shadow| !shadow.inset));
                style.background
            };
            let none = StyleRefinement::default;
            assert_eq!(fill_of(none().raised(p.field, p)), fill(p.field));
            assert_eq!(
                fill_of(none().floating(p.surface, p, Lift::Popover)),
                fill(p.surface)
            );
            assert_eq!(fill_of(none().recessed(p.field, p)), fill(p.field));
            assert_eq!(fill_of(none().set_in(p.surface, p)), fill(p.surface));
            assert_eq!(fill_of(none().cut_line(p)), fill(p.line));
            // Shade inside only: what is under it shows as it is.
            let pressed = none().pressed(p);
            assert!(shadows(pressed.clone()).iter().all(|shadow| shadow.inset));
            assert_eq!(pressed.background, None);
        }
    }

    #[test]
    fn a_raised_plate_is_lit_on_top_and_casts_shade_below() {
        for p in [DARK, LIGHT] {
            let [top, below] = two(StyleRefinement::default().raised(p.surface, p));
            assert!(top.inset);
            assert_eq!(top.offset, point(px(0.), EDGE));
            assert_eq!(top.color, p.rim.hsla());
            assert!(!below.inset);
            assert_eq!(below.offset, point(px(0.), EDGE));
            assert_eq!(below.color, p.drop.hsla());
        }
    }

    #[test]
    fn a_cut_is_dark_inside_its_upper_side_and_lit_on_its_lip() {
        for p in [DARK, LIGHT] {
            let [inside, outside] = two(StyleRefinement::default().recessed(p.field, p));
            assert!(inside.inset);
            assert_eq!(inside.offset, point(px(0.), EDGE));
            assert_eq!(inside.blur_radius, SHADE_BLUR);
            assert_eq!(inside.color, p.shade.hsla());
            assert!(!outside.inset);
            assert_eq!(outside.offset, point(px(0.), EDGE));
            assert_eq!(outside.blur_radius, px(0.));
            assert_eq!(outside.color, p.lip.hsla());
        }
    }

    #[test]
    fn a_pressed_button_keeps_only_the_shade_of_the_cut() {
        let pressed = shadows(StyleRefinement::default().pressed(DARK));
        assert_eq!(pressed, vec![shade(DARK)]);
    }

    #[test]
    fn a_floating_plate_is_lit_on_top_and_casts_the_shadow_of_its_height() {
        for lift in [Lift::Popover, Lift::Dialog] {
            let floating = shadows(StyleRefinement::default().floating(LIGHT.surface, LIGHT, lift));
            assert_eq!(floating.len(), 3);
            assert_eq!(floating[0], rim(LIGHT));
            assert_eq!(floating[1..], lift.shadows());
        }
        // A dialog stands higher than a menu, so its shadow falls farther.
        let [menu, _] = Lift::Popover.shadows();
        let [dialog, _] = Lift::Dialog.shadows();
        assert!(dialog.offset.y > menu.offset.y);
        assert!(dialog.blur_radius > menu.blur_radius);
    }

    #[test]
    fn the_frame_of_the_page_lies_outside_it() {
        for p in [DARK, LIGHT] {
            let [over, under] = two(StyleRefinement::default().set_in(p.surface, p));
            for line in [&over, &under] {
                assert!(!line.inset, "an inset line would be drawn over the site");
                assert_eq!(line.blur_radius, px(0.));
                assert_eq!(line.spread_radius, px(0.));
            }
            assert_eq!(over.offset, point(px(0.), -EDGE));
            assert_eq!(over.color, p.shade.hsla());
            assert_eq!(under.offset, point(px(0.), EDGE));
            assert_eq!(under.color, p.lip.hsla());
        }
    }

    #[test]
    fn a_hairline_has_its_lip_under_it() {
        let line = shadows(StyleRefinement::default().cut_line(LIGHT));
        assert_eq!(line, vec![lip_of(LIGHT.lip.hsla())]);
    }
}
