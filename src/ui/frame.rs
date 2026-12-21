//! Where the windows stood when they were closed, and how wide the tab column
//! was (spec 9.1). The next window opens there, on the same monitor; the
//! bookmarks window has a place of its own. The place of the window of the
//! program is kept in `window.json` of the data folder.

use crate::window_frame::{Fills, Frame};
use gpui_kit::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A new window stands so much beside the one it was opened from.
const ASIDE: f32 = 28.;
/// The place is written when the window has stood still for this long.
const SETTLE: Duration = Duration::from_millis(500);

/// What `window.json` holds.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Places {
    pub main: Option<Frame>,
    pub bookmarks: Option<Frame>,
    /// The width of the tab column; 0 until it was dragged.
    pub column: f32,
    /// The tab column is folded to the discs of the tabs.
    pub folded: bool,
}

impl Default for Places {
    fn default() -> Places {
        Places {
            main: None,
            bookmarks: None,
            column: 0.,
            folded: false,
        }
    }
}

impl Places {
    /// What the file holds; a missing or a damaged file holds nothing.
    pub fn read(path: &Path) -> Places {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn write(&self, path: &Path) {
        let text = serde_json::to_string(self).expect("places are plain numbers");
        if let Err(e) = std::fs::write(path, text) {
            log::warn!("the place of the window can't be kept: {e}");
        }
    }
}

/// The places of the run, and the file they are kept in.
#[derive(Default)]
struct Kept {
    places: Places,
    /// As the file has it.
    written: Places,
    /// `None` keeps nothing, as the tests do.
    path: Option<PathBuf>,
    /// Writes the places once the window has stood still.
    settling: Option<Task<()>>,
}

impl Global for Kept {}

/// Reads where the windows stood in the run before. `path` is the file the
/// places go to from now on.
pub fn install(path: Option<PathBuf>, cx: &mut App) {
    let places = path.as_deref().map(Places::read).unwrap_or_default();
    cx.set_global(Kept {
        places,
        written: places,
        path,
        settling: None,
    });
}

pub fn places(cx: &App) -> Places {
    cx.try_global::<Kept>()
        .map(|kept| kept.places)
        .unwrap_or_default()
}

/// Which of the two places a window has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Main,
    Bookmarks,
}

/// The tab column as the user left it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    pub width: f32,
    pub folded: bool,
}

/// The window stands at `frame` now, and its tab column is like `column`.
pub fn used(place: Place, frame: Option<Frame>, column: Option<Column>, cx: &mut App) {
    let kept = cx.default_global::<Kept>();
    if let Some(frame) = frame {
        match place {
            Place::Main => kept.places.main = Some(frame),
            Place::Bookmarks => kept.places.bookmarks = Some(frame),
        }
    }
    if let Some(column) = column {
        kept.places.column = column.width;
        kept.places.folded = column.folded;
    }
    if kept.path.is_none() || kept.places == kept.written {
        return;
    }
    let settling = cx.spawn(async move |cx| {
        cx.background_executor().timer(SETTLE).await;
        cx.update(write);
    });
    // The task before it is dropped: the writing waits for the last move.
    cx.default_global::<Kept>().settling = Some(settling);
}

/// Writes the places down, if they are other than the file has them.
pub fn write(cx: &mut App) {
    let kept = cx.default_global::<Kept>();
    let Some(path) = kept.path.clone().filter(|_| kept.places != kept.written) else {
        return;
    };
    kept.written = kept.places;
    kept.places.write(&path);
}

/// The place for a window of the browser that has none of its own: where the
/// last one was, or a little beside it while that one is open.
pub fn next(open: usize, cx: &App) -> Option<Frame> {
    let frame = places(cx).main?;
    Some(if open == 0 { frame } else { beside(frame) })
}

/// The frame of a window that is opened from another one.
pub fn beside(frame: Frame) -> Frame {
    Frame {
        x: frame.x + ASIDE,
        y: frame.y + ASIDE,
        fills: Fills::Nothing,
        ..frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    // The glob of GPUI brings a `test` of its own along.
    use std::prelude::v1::test;

    const FRAME: Frame = Frame {
        x: 100.,
        y: 50.,
        width: 1000.,
        height: 700.,
        fills: Fills::Desktop,
        monitor: Some(2),
    };

    #[test]
    fn the_places_are_written_and_read_back() {
        let folder = Folder::new("places");
        let path = folder.0.join("window.json");
        let places = Places {
            main: Some(FRAME),
            bookmarks: Some(Frame {
                width: 900.,
                ..FRAME
            }),
            column: 310.,
            folded: true,
        };
        places.write(&path);
        assert_eq!(Places::read(&path), places);
    }

    #[test]
    fn a_missing_or_damaged_file_holds_nothing() {
        let folder = Folder::new("places-damaged");
        let path = folder.0.join("window.json");
        assert_eq!(Places::read(&path), Places::default());
        std::fs::write(&path, "{\"main\": [1, 2").unwrap();
        assert_eq!(Places::read(&path), Places::default());
        std::fs::write(&path, "{\"column\": 280}").unwrap();
        assert_eq!(Places::read(&path).column, 280.);
        assert_eq!(Places::read(&path).main, None);
    }

    #[test]
    fn a_new_window_stands_aside_while_another_is_open() {
        let app = TestAppContext::single();
        app.update(|cx| {
            assert_eq!(next(0, cx), None);
            install(None, cx);
            let column = Column {
                width: 300.,
                folded: true,
            };
            used(Place::Main, Some(FRAME), Some(column), cx);
            used(Place::Main, None, None, cx);
            assert_eq!(
                next(0, cx),
                Some(FRAME),
                "no window is open: the same place"
            );
            let aside = next(1, cx).unwrap();
            assert_eq!((aside.x, aside.y, aside.fills), (128., 78., Fills::Nothing));
            assert_eq!(places(cx).column, 300.);
            assert!(places(cx).folded);
        });
    }

    #[test]
    fn the_run_starts_where_the_run_before_ended() {
        let folder = Folder::new("places-run");
        let path = folder.0.join("window.json");
        let app = TestAppContext::single();
        app.update(|cx| {
            install(Some(path.clone()), cx);
            used(Place::Bookmarks, Some(FRAME), None, cx);
            write(cx);
        });
        assert_eq!(Places::read(&path).bookmarks, Some(FRAME));
        app.update(|cx| {
            install(Some(path.clone()), cx);
            assert_eq!(places(cx).bookmarks, Some(FRAME));
            // Nothing changed since: nothing is written.
            std::fs::remove_file(&path).unwrap();
            write(cx);
        });
        assert!(!path.exists());
    }
}
