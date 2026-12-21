//! Her bookmarks: five folders, 31 pages, one name too long for its row and
//! one folder with nothing in it yet.

use super::{HARBOR_DOCS, NIGHT_SKY, OFFLINE, WPT};
use crate::model::bookmarks::{Bookmark, Bookmarks, Folder};
use crate::model::history::Entry;
use jiff::ToSpan;
use jiff::civil::Date;

/// (title, address, days before today it was added)
type Row = (&'static str, &'static str, i32);

const SKY: [Row; 7] = [
    ("Looking away from the center of the galaxy", NIGHT_SKY, 36),
    (
        "Elnath - Wikipedia",
        "https://en.wikipedia.org/wiki/Elnath",
        112,
    ),
    (
        "Taurus observing list",
        "https://astro-club.example/lists/taurus",
        64,
    ),
    (
        "Messier marathon planner",
        "https://sky-notes.example/messier-marathon",
        190,
    ),
    (
        "Dark sky map of western Ukraine",
        "https://sky-notes.example/dark-sky-map",
        143,
    ),
    (
        "Binoculars or a telescope for the first year",
        "https://sky-notes.example/first-optics",
        205,
    ),
    (
        "Moon phases until March",
        "https://sky-notes.example/moon-phases",
        9,
    ),
];

const COOKING: [Row; 6] = [
    (
        "Borscht with smoked pears",
        "https://kitchen-notes.example/borscht-smoked-pears",
        19,
    ),
    (
        "Sourdough, day by day",
        "https://kitchen-notes.example/sourdough-day-5",
        7,
    ),
    (
        "Poppy seed rolls, the long way",
        "https://kitchen-notes.example/poppy-seed-rolls",
        88,
    ),
    (
        "Kvas from rye crusts",
        "https://kitchen-notes.example/kvas",
        131,
    ),
    (
        "Why the dough sticks to the bench",
        "https://kitchen-notes.example/sticky-dough",
        52,
    ),
    (
        "Pickled plums",
        "https://kitchen-notes.example/pickled-plums",
        97,
    ),
];

const WORK: [Row; 8] = [
    ("Harbor docs: your first ledger", HARBOR_DOCS, 25),
    ("wpt.fyi results", WPT, 14),
    (
        "Rust Reference: trait objects",
        "https://doc.rust-lang.org/reference/types/trait-object.html",
        71,
    ),
    (
        "Rust Book: lifetimes",
        "https://doc.rust-lang.org/book/ch10-03-lifetime-syntax.html",
        70,
    ),
    (
        "SQLite: when WAL mode helps",
        "https://sqlite-notes.example/wal-mode",
        160,
    ),
    (
        "Reading a flame graph",
        "https://perf-notes.example/flame-graphs",
        45,
    ),
    (
        "CSS Grid: the parts that bite",
        "https://css-notes.example/grid-traps",
        118,
    ),
    (
        "API naming guide",
        "https://api-guidelines.example/naming",
        33,
    ),
];

const TRIPS: [Row; 10] = [
    (
        "Kyiv to Lviv, the 7:15 train",
        "https://trains.example/kyiv-lviv",
        11,
    ),
    (
        "Lviv to Kyiv, the Sunday evening train",
        "https://trains.example/lviv-kyiv",
        11,
    ),
    (
        "Carpathian hut booking",
        "https://huts.example/carpathians",
        23,
    ),
    (
        "Packing list for four days",
        "https://trips.example/packing-four-days",
        27,
    ),
    (
        "Second class seat map",
        "https://trains.example/seat-map",
        150,
    ),
    ("Weather in Lviv, 10 days", OFFLINE, 3),
    (
        "Bus from Lviv to Uzhhorod, winter timetable",
        "https://buses.example/lviv-uzhhorod",
        58,
    ),
    (
        "Where to stay in Chernivtsi",
        "https://stays.example/chernivtsi",
        79,
    ),
    (
        "Everything I need to know before walking the whole Carpathian main ridge in one summer, from the first marked trail to the last mountain hut and the bus home",
        "https://trips.example/main-ridge-in-one-summer",
        41,
    ),
    (
        "Border crossing hours, western checkpoints",
        "https://borders.example/hours",
        66,
    ),
];

/// The folders with their pages; "Someday" has none.
const FOLDERS: [(&str, &[Row]); 5] = [
    ("Sky", &SKY),
    ("Cooking", &COOKING),
    ("Work", &WORK),
    ("Trains and trips", &TRIPS),
    ("Someday", &[]),
];

pub(super) fn bookmarks(today: Date) -> Bookmarks {
    let added = |days: i32| today.checked_sub(days.days()).unwrap_or(today);
    Bookmarks::from_folders(
        FOLDERS
            .iter()
            .map(|(name, rows)| Folder {
                name: (*name).into(),
                entries: rows
                    .iter()
                    .map(|(title, address, days)| Bookmark {
                        entry: Entry::new(title, address),
                        added: added(*days),
                    })
                    .collect(),
            })
            .collect(),
    )
}
