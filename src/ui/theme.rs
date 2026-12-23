//! The two palettes of the visual passport and its corners.
//! Views read [`palette`]; no view writes a colour or a radius of its own.
//!
//! The palette is also written into the component library's theme, so its
//! fields, menus and tooltips follow it.

use crate::model::tabs::groups::GroupColour;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, FontFeatures, Global, Hsla, Pixels, WindowAppearance, px, rgb};
use std::sync::{Arc, LazyLock};

/// Everything with corners has these: the page, tabs, buttons, fields, menus,
/// dialogs. Only small marks are round: the disc of a site, the dot of a group,
/// the mark of a choice, a switch.
pub const CORNER: Pixels = px(2.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The window, the tab column, the toolbar.
    pub ground: u32,
    /// The active tab, menus, popovers.
    pub surface: u32,
    /// The address, text fields, the disc of a site without an icon.
    pub field: u32,
    /// Under the pointer.
    pub hover: u32,
    pub line: u32,
    pub select: u32,
    pub text: u32,
    pub muted: u32,
    /// Live state only: loading, the blocking count, downloads, the focus.
    pub accent: u32,
    /// A broken or insecure connection, a failed download, deleting.
    pub danger: u32,
    /// Borders of fields and outlined buttons.
    pub input: u32,
    /// Light falls from above (passport, "Light and relief"). The lit top edge
    /// of a plate that stands on the ground.
    pub rim: Tint,
    /// The lit lower lip of a cut: under a carved icon, under a field.
    pub lip: Tint,
    /// The dark upper side inside a cut.
    pub shade: Tint,
    /// What a plate on the ground casts under its lower edge.
    pub drop: Tint,
    /// The groups of tabs, in the order of `GroupColour::ALL`.
    groups: [u32; 8],
    dark: bool,
}

/// A colour seen through: light and shade lie over whatever surface is under
/// them, so one value serves the ground, a surface and a field alike.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub hex: u32,
    pub alpha: f32,
}

impl Tint {
    pub fn hsla(self) -> Hsla {
        hsla(self.hex).opacity(self.alpha)
    }
}

impl Palette {
    pub fn group(&self, colour: GroupColour) -> u32 {
        self.groups[colour as usize]
    }

    /// What is written on `accent`, on `danger` and on the colour of a group.
    pub fn on_fill(&self) -> u32 {
        if self.dark { self.ground } else { self.surface }
    }
}

pub(super) const DARK: Palette = Palette {
    ground: 0x0B1017,
    surface: 0x121A24,
    field: 0x1A2532,
    hover: 0x16202B,
    line: 0x233041,
    select: 0x27486F,
    text: 0xDCE6F0,
    muted: 0x8FA1B5,
    accent: 0x9CC3F5,
    danger: 0xF2A0A0,
    input: 0x5C6F84,
    // Nothing is darker than the night ground, so its cuts show by their
    // lit edges: a lip and a rim in the colour of the text.
    rim: Tint {
        hex: 0xDCE6F0,
        alpha: 0.09,
    },
    lip: Tint {
        hex: 0xDCE6F0,
        alpha: 0.13,
    },
    shade: Tint {
        hex: 0x000000,
        alpha: 0.55,
    },
    drop: Tint {
        hex: 0x000000,
        alpha: 0.35,
    },
    groups: [
        0x5F97EA, 0x52B9AE, 0x7DBB6C, 0xDDBF55, 0xE39A5E, 0xE0736E, 0xDD87B8, 0xA58FE6,
    ],
    dark: true,
};

pub(super) const LIGHT: Palette = Palette {
    ground: 0xE3E9EF,
    surface: 0xF1F4F7,
    field: 0xF4F7FA,
    hover: 0xEAEFF4,
    line: 0xC7D1DC,
    select: 0xC6DAF2,
    text: 0x142030,
    muted: 0x4F5F72,
    accent: 0x255EA3,
    danger: 0xA8323A,
    input: 0x72849A,
    rim: Tint {
        hex: 0xFFFFFF,
        alpha: 0.85,
    },
    lip: Tint {
        hex: 0xFFFFFF,
        alpha: 0.9,
    },
    shade: Tint {
        hex: 0x142030,
        alpha: 0.22,
    },
    drop: Tint {
        hex: 0x142030,
        alpha: 0.12,
    },
    groups: [
        0x2C66BE, 0x10746C, 0x3A7429, 0x8A6200, 0xA04E14, 0xB03A36, 0xA53A73, 0x6A4DBB,
    ],
    dark: false,
};

struct Current(Palette);

impl Global for Current {}

/// The theme a scenario asked for, in place of the system's.
struct Forced(Option<bool>);

impl Global for Forced {}

/// The palette in use.
pub fn palette(cx: &App) -> Palette {
    cx.try_global::<Current>().map_or(DARK, |current| current.0)
}

pub fn hsla(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Digits of equal width, so that a changing count does not move its
/// neighbours.
pub fn tabular_numbers() -> FontFeatures {
    static TNUM: LazyLock<FontFeatures> =
        LazyLock::new(|| FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
    TNUM.clone()
}

/// Follows the system's theme, or `forced_dark` when a scenario sets one.
pub fn apply(cx: &mut App, forced_dark: Option<bool>) {
    cx.set_window_appearance(forced_dark.map(|dark| {
        if dark {
            WindowAppearance::Dark
        } else {
            WindowAppearance::Light
        }
    }));
    cx.set_global(Forced(forced_dark));
    follow(cx);
}

/// The system's theme can change while the window is open.
pub fn follow(cx: &mut App) {
    let forced = cx.try_global::<Forced>().and_then(|forced| forced.0);
    // Until the first window is open the system's theme is all that
    // `window_appearance` reports, an override included.
    let dark = forced.unwrap_or_else(|| {
        matches!(
            cx.window_appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        )
    });
    let p = if dark { DARK } else { LIGHT };
    cx.set_global(Current(p));
    install(cx, p);
}

/// The mode is set first: changing it reloads that mode's registered theme,
/// which would overwrite colours written in the same update.
fn install(cx: &mut App, p: Palette) {
    let mode = if p.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        let c = &mut theme.colors;
        c.background = hsla(p.ground);
        c.foreground = hsla(p.text);
        c.muted = hsla(p.surface);
        c.muted_foreground = hsla(p.muted);
        c.border = hsla(p.line);
        c.input = hsla(p.input);
        c.primary = hsla(p.accent);
        c.primary_hover = hsla(p.accent);
        c.primary_active = hsla(p.accent);
        c.primary_foreground = hsla(p.on_fill());
        c.secondary = hsla(p.field);
        c.secondary_hover = hsla(p.hover);
        c.secondary_active = hsla(p.select);
        c.secondary_foreground = hsla(p.text);
        c.accent = hsla(p.hover);
        c.accent_foreground = hsla(p.text);
        c.popover = hsla(p.surface);
        c.popover_foreground = hsla(p.text);
        c.list_hover = hsla(p.hover);
        c.caret = hsla(p.accent);
        c.selection = hsla(p.select);
        c.ring = hsla(p.accent);
        c.link = hsla(p.accent);
        c.danger = hsla(p.danger);
        c.scrollbar = hsla(p.ground).opacity(0.);
        c.scrollbar_thumb = hsla(p.muted).opacity(0.35);
        c.scrollbar_thumb_hover = hsla(p.muted).opacity(0.6);
        theme.scrollbar_mode = ScrollbarMode::Hover;
        theme.radius = CORNER;
        theme.radius_lg = CORNER;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance of a `0xRRGGBB` colour.
    fn luminance(hex: u32) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from((hex >> shift) & 0xFF) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    impl Tint {
        /// The opaque colour it gives over `under`.
        fn over(self, under: u32) -> u32 {
            let alpha = f64::from(self.alpha);
            let channel = |shift: u32| {
                let top = f64::from((self.hex >> shift) & 0xFF);
                let bottom = f64::from((under >> shift) & 0xFF);
                (top * alpha + bottom * (1. - alpha)).round() as u32
            };
            (channel(16) << 16) | (channel(8) << 8) | channel(0)
        }
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_keeps_its_contrast_on_every_surface() {
        for p in [DARK, LIGHT] {
            for surface in [p.ground, p.surface, p.field, p.hover] {
                for (name, colour) in [
                    ("text", p.text),
                    ("muted", p.muted),
                    ("accent", p.accent),
                    ("danger", p.danger),
                ] {
                    let ratio = contrast(colour, surface);
                    assert!(ratio >= 4.5, "{name} on {surface:06X}: {ratio:.2}");
                }
            }
            for around in [p.ground, p.surface] {
                let border = contrast(p.input, around);
                assert!(border >= 3., "input on {around:06X}: {border:.2}");
            }
            assert!(contrast(p.text, p.select) >= 4.5);
        }
    }

    #[test]
    fn a_group_is_seen_on_the_column_and_its_number_is_read() {
        for p in [DARK, LIGHT] {
            for colour in GroupColour::ALL {
                let (group, name) = (p.group(colour), colour.name());
                assert!(contrast(p.on_fill(), group) >= 4.5, "text on {name}");
                for around in [p.ground, p.surface, p.hover, p.select] {
                    assert!(contrast(group, around) >= 3., "{name} on {around:06X}");
                }
            }
        }
    }

    #[test]
    fn a_forced_theme_wins_over_the_systems() {
        let app = gpui_kit::TestAppContext::single();
        app.update(|cx| {
            gpui_kit::init(cx);
            for (dark, wanted) in [(false, LIGHT), (true, DARK), (false, LIGHT)] {
                apply(cx, Some(dark));
                assert_eq!(palette(cx), wanted);
                follow(cx);
                assert_eq!(palette(cx), wanted);
            }
        });
    }

    /// The lip under the icons of Opera 12, measured on its toolbar (#F9F9F9
    /// on #F1F1F1), is 1.07: light and shade are faint on purpose, but they
    /// are seen.
    const SEEN: f64 = 1.05;

    #[test]
    fn light_and_shade_are_seen_on_every_surface_they_lie_on() {
        for p in [DARK, LIGHT] {
            // Carved icons stand on all four; fields and tracks on the ground.
            for under in [p.ground, p.surface, p.hover, p.field] {
                let lip = p.lip.over(under);
                assert!(contrast(lip, under) >= SEEN, "lip on {under:06X}");
                assert!(luminance(lip) > luminance(under), "a lip is lit");
            }
            // The active tab, menus and dialogs are surfaces; a button under
            // the pointer is the hover.
            for under in [p.surface, p.hover] {
                let rim = p.rim.over(under);
                assert!(contrast(rim, under) >= SEEN, "rim on {under:06X}");
                assert!(luminance(rim) > luminance(under), "a rim is lit");
            }
            // Fields, and a button held down.
            for under in [p.field, p.hover] {
                let shade = p.shade.over(under);
                assert!(contrast(shade, under) >= SEEN, "shade on {under:06X}");
                assert!(luminance(shade) < luminance(under), "a shade is dark");
            }
            for under in [p.ground, p.surface] {
                assert!(luminance(p.drop.over(under)) < luminance(under));
            }
        }
    }

    #[test]
    fn a_tint_lies_over_what_is_under_it() {
        let half = Tint {
            hex: 0xFFFFFF,
            alpha: 0.5,
        };
        assert_eq!(half.over(0x000000), 0x808080);
        assert_eq!(half.over(0xFFFFFF), 0xFFFFFF);
        let none = Tint {
            hex: 0x123456,
            alpha: 0.,
        };
        assert_eq!(none.over(0xABCDEF), 0xABCDEF);
        assert_eq!(half.hsla().a, 0.5);
    }

    #[test]
    fn what_is_written_on_a_fill_is_readable() {
        for p in [DARK, LIGHT] {
            assert!(contrast(p.on_fill(), p.accent) >= 4.5);
            assert!(contrast(p.on_fill(), p.danger) >= 4.5);
        }
    }
}
