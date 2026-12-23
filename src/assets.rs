//! The app's own icons (passport, "Icons"), and the component library's for its
//! controls.

use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// The logo, for the new tab page and About.
pub const LOGO: &str = "logo.svg";

macro_rules! icons {
    ($($name:literal,)*) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((concat!("own/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg"))),)*
        ];
    };
}

// Drawn on the 16 grid with lines of 1.75 and round ends: thick enough that the
// lit lip under a carved icon reads as its edge, not as a second line.
icons![
    "back",
    "check",
    "chevron-down",
    "chevron-right",
    "chevron-up",
    "close",
    "copy",
    "download",
    "eye",
    "eye-off",
    "folder",
    "forward",
    "lock",
    "mask",
    "menu",
    "minus",
    "moon",
    "offline",
    "pencil",
    "panel",
    "plus",
    "recent",
    "reload",
    "ring",
    "ring-arc",
    "search",
    "shield",
    "speaker",
    "speaker-off",
    "star",
    "star-filled",
    "stop",
    "trash",
    "warning",
    "window-maximize",
    "window-minimize",
    "window-restore",
];

/// The pictures of the demo pages (spec 9.1): debug builds only.
#[cfg(debug_assertions)]
fn demo_picture(path: &str) -> Option<&'static [u8]> {
    match path {
        "demo/night-sky.png" => Some(include_bytes!("../assets/demo/night-sky.png")),
        "demo/harbor-docs.png" => Some(include_bytes!("../assets/demo/harbor-docs.png")),
        _ => None,
    }
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == LOGO {
            return Ok(Some(Cow::Borrowed(include_bytes!("../assets/logo.svg"))));
        }
        #[cfg(debug_assertions)]
        if let Some(picture) = demo_picture(path) {
            return Ok(Some(Cow::Borrowed(picture)));
        }
        match ICONS.iter().find(|(name, _)| *name == path) {
            Some((_, bytes)) => Ok(Some(Cow::Borrowed(bytes))),
            None => gpui_kit::assets::Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect();
        names.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(names)
    }
}

/// The asset path of an own icon.
pub fn icon(name: &str) -> SharedString {
    let path: SharedString = format!("own/{name}.svg").into();
    debug_assert!(
        ICONS.iter().any(|(own, _)| *own == path.as_ref()),
        "no icon {name}"
    );
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_own_icon_is_drawn_on_the_16_grid_with_round_ends() {
        for (name, bytes) in ICONS {
            let svg = std::str::from_utf8(bytes).unwrap();
            assert!(svg.contains("viewBox=\"0 0 16 16\""), "{name}");
            assert!(svg.contains("stroke-linecap=\"round\""), "{name}");
            assert!(svg.contains("stroke-width=\"1.75\""), "{name}");
        }
        assert_eq!(Assets.list("own/").unwrap().len(), ICONS.len());
    }

    #[test]
    fn own_and_library_icons_are_both_served() {
        assert!(Assets.load(&icon("reload")).unwrap().is_some());
        assert!(Assets.load("icons/check.svg").unwrap().is_some());
        assert!(Assets.load(LOGO).unwrap().is_some());
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_demo_pictures_are_served_and_other_pictures_are_not() {
        for picture in ["demo/night-sky.png", "demo/harbor-docs.png"] {
            let bytes = Assets.load(picture).unwrap().unwrap();
            assert!(bytes.starts_with(b"\x89PNG"), "{picture}");
        }
        assert!(Assets.load("demo/missing.png").is_err());
    }
}
