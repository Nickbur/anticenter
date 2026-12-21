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
    /// The groups of tabs, in the order of `GroupColour::ALL`.
    groups: [u32; 8],
    dark: bool,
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

const DARK: Palette = Palette {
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
    groups: [
        0x5F97EA, 0x52B9AE, 0x7DBB6C, 0xDDBF55, 0xE39A5E, 0xE0736E, 0xDD87B8, 0xA58FE6,
    ],
    dark: true,
};

const LIGHT: Palette = Palette {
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

    #[test]
    fn what_is_written_on_a_fill_is_readable() {
        for p in [DARK, LIGHT] {
            assert!(contrast(p.on_fill(), p.accent) >= 4.5);
            assert!(contrast(p.on_fill(), p.danger) >= 4.5);
        }
    }
}
