//! Her five days of browsing, newest first. The same sites come back on
//! several days, a few of them with a page of their own each time.

use super::{BALCONY, HARBOR_DOCS, NIGHT_SKY, OFFLINE, OLD_FORUM, WPT};
use crate::model::history::{Entry, History};
use jiff::civil::{DateTime, datetime};

const RUST_BOOK: &str = "https://doc.rust-lang.org/book/ch10-03-lifetime-syntax.html";
const RUST_REFERENCE: &str = "https://doc.rust-lang.org/reference/types/trait-object.html";
const ELNATH: &str = "https://en.wikipedia.org/wiki/Elnath";
const BORSCHT: &str = "https://kitchen-notes.example/borscht-smoked-pears";
const TAURUS: &str = "https://astro-club.example/lists/taurus";
const COLLIMATION: &str = "https://astro-club.example/forum/collimation";
const KYIV_LVIV: &str = "https://trains.example/kyiv-lviv";

const BALCONY_TITLE: &str =
    "Balcony door won't close: fixing it before the first frost, step by step with pictures";

/// (days ago, hour, minute, title, address)
type Row = (i8, i8, i8, &'static str, &'static str);

#[rustfmt::skip]
const VISITS: [Row; 40] = [
    (0, 11, 14, "Looking away from the center of the galaxy", NIGHT_SKY),
    (0, 11, 2, "Your first ledger - Harbor docs", HARBOR_DOCS),
    (0, 10, 51, "web-platform-tests dashboard", WPT),
    (0, 10, 38, "Old forum: telescope swap", OLD_FORUM),
    (0, 10, 12, BALCONY_TITLE, BALCONY),
    (0, 9, 47, "Borscht with smoked pears - Kitchen notes", BORSCHT),
    (0, 9, 20, "Kyiv to Lviv, the 7:15 train", KYIV_LVIV),
    (0, 8, 55, "Elnath - Wikipedia", ELNATH),
    (0, 8, 31, "Weather in Lviv, 10 days", OFFLINE),
    (1, 22, 10, "Taurus on a November evening: an observing list", TAURUS),
    (1, 21, 48, "Collimating a Newtonian without a laser", COLLIMATION),
    (1, 21, 36, "Elnath - Wikipedia", ELNATH),
    (1, 21, 5, "Looking away from the center of the galaxy", NIGHT_SKY),
    (1, 19, 40, "Sourdough starter, day 5 - Kitchen notes", "https://kitchen-notes.example/sourdough-day-5"),
    (1, 19, 12, "Sourdough starter, day 4 - Kitchen notes", "https://kitchen-notes.example/sourdough-day-4"),
    (1, 18, 30, "Lviv to Kyiv, the Sunday evening train", "https://trains.example/lviv-kyiv"),
    (1, 15, 25, "Validating references with lifetimes - The Rust Programming Language", RUST_BOOK),
    (1, 15, 2, "Trait objects - The Rust Reference", RUST_REFERENCE),
    (1, 14, 40, "Berths and moorings - Harbor docs", "https://docs.harbor.example/berths-and-moorings"),
    (1, 11, 58, "web-platform-tests dashboard", WPT),
    (1, 10, 15, "Weather in Lviv, 10 days", OFFLINE),
    (2, 17, 45, "Kyiv to Lviv, the 7:15 train", KYIV_LVIV),
    (2, 17, 30, "Seat map, car 6 - Kyiv to Lviv", "https://trains.example/kyiv-lviv/seats"),
    (2, 9, 10, "Berth 4, photo gallery", "https://harbor-photos.example/berth-4"),
    (3, 23, 2, "Elnath - Wikipedia", ELNATH),
    (3, 22, 41, "Taurus on a November evening: an observing list", TAURUS),
    (3, 22, 15, "Collimating a Newtonian without a laser", COLLIMATION),
    (3, 21, 50, "Newtonian 150/750: the manual - Astro club", "https://astro-club.example/manuals/newtonian-150-750"),
    (3, 21, 20, "Newtonian 150/750, price list - Telescope shop", "https://telescope-shop.example/newtonian-150-750"),
    (3, 20, 58, "Finder scopes - Telescope shop", "https://telescope-shop.example/finder-scopes"),
    (3, 20, 30, "Sourdough starter, day 3 - Kitchen notes", "https://kitchen-notes.example/sourdough-day-3"),
    (3, 17, 12, "Old forum: telescope swap", OLD_FORUM),
    (3, 13, 44, BALCONY_TITLE, BALCONY),
    (3, 13, 20, "Adjusting a door hinge, with pictures", "https://fix-it-yourself.example/door-hinges"),
    (3, 9, 5, "web-platform-tests dashboard", WPT),
    (4, 20, 18, "Trait objects - The Rust Reference", RUST_REFERENCE),
    (4, 20, 1, "Validating references with lifetimes - The Rust Programming Language", RUST_BOOK),
    (4, 19, 30, "Your first ledger - Harbor docs", HARBOR_DOCS),
    (4, 12, 47, "Borscht with smoked pears - Kitchen notes", BORSCHT),
    (4, 8, 20, "Weather in Lviv, 10 days", OFFLINE),
];

/// The moment a row stands at, counted back from `now`.
fn moment(now: DateTime, days_ago: i8, hour: i8, minute: i8) -> DateTime {
    let date = now
        .date()
        .checked_sub(jiff::ToSpan::days(days_ago))
        .unwrap_or(now.date());
    datetime(date.year(), date.month(), date.day(), hour, minute, 0, 0)
}

pub(super) fn history(now: DateTime) -> History {
    History::from_visits(
        VISITS
            .iter()
            .map(|(days_ago, hour, minute, title, address)| {
                (
                    Entry::new(title, address),
                    moment(now, *days_ago, *hour, *minute),
                )
            })
            .collect(),
    )
}

/// The titles and addresses of her history, for the scenarios that need many
/// tabs.
pub(super) fn entries() -> Vec<Entry> {
    VISITS
        .iter()
        .map(|(_, _, _, title, address)| Entry::new(title, address))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::NOW;

    #[test]
    fn five_days_of_browsing_with_uneven_days() {
        let history = history(NOW);
        let days = history.days("");
        let counts: Vec<usize> = days.iter().map(|day| day.visits.len()).collect();
        assert_eq!(counts, [9, 12, 3, 11, 5]);
        assert_eq!(history.visits().len(), 40);
    }

    #[test]
    fn nothing_is_later_than_now_and_the_order_is_newest_first() {
        let history = history(NOW);
        let times: Vec<DateTime> = history.visits().iter().map(|visit| visit.at).collect();
        assert!(times.iter().all(|at| *at <= NOW));
        assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn the_same_sites_come_back_on_several_days() {
        let history = history(NOW);
        let night_sky = history
            .visits()
            .iter()
            .filter(|visit| visit.entry.address == NIGHT_SKY)
            .count();
        assert_eq!(night_sky, 2);
        let astro = history
            .visits()
            .iter()
            .filter(|visit| {
                visit
                    .entry
                    .address
                    .starts_with("https://astro-club.example")
            })
            .count();
        assert!(astro >= 4);
        assert!(history.visits().iter().any(|visit| {
            visit
                .entry
                .address
                .starts_with("https://telescope-shop.example")
        }));
        assert!(
            history
                .visits()
                .iter()
                .any(|visit| visit.entry.address.starts_with("https://trains.example"))
        );
        assert!(history.visits().iter().any(|visit| {
            visit
                .entry
                .address
                .starts_with("https://kitchen-notes.example")
        }));
    }
}
