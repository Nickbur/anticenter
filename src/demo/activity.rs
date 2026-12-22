//! What her browser did in the background: what it blocked, what it
//! downloaded and what sites keep on her computer.

use crate::model::blocking::{Blocked, Blocking, Kind};
use crate::model::downloads::{Download, Downloads, State};
use crate::model::site::{Answer, Permission, SiteData, Sites};
use jiff::civil::{DateTime, date, datetime};

/// What the blocker stopped, per host: (host, [(domain, kind, count)]).
type Report = (&'static str, &'static [(&'static str, Kind, u32)]);

pub(super) const BLOCKED: [Report; 8] = [
    (
        "night-sky.example",
        &[
            ("ads.sky-banners.example", Kind::Ad, 4),
            ("adserve.nova-net.example", Kind::Ad, 3),
            ("promo.starlink-offers.example", Kind::Ad, 2),
            ("t.skystat.example", Kind::Tracker, 2),
            ("pixel.audience-lab.example", Kind::Tracker, 2),
            ("metrics.nightowl.example", Kind::Tracker, 1),
        ],
    ),
    ("docs.harbor.example", &[]),
    (
        "old-forum.example",
        &[
            ("banners.forum-ads.example", Kind::Ad, 8),
            ("ads.click-harvest.example", Kind::Ad, 6),
            ("sponsor.swapmart.example", Kind::Ad, 5),
            ("t.forum-stats.example", Kind::Tracker, 4),
            ("cdn.popunder.example", Kind::Ad, 3),
            ("pixel.reach-me.example", Kind::Tracker, 3),
            ("ads.pixel-bids.example", Kind::Ad, 2),
            ("rotator.adserve-lite.example", Kind::Ad, 2),
            ("sync.adgraph.example", Kind::Tracker, 2),
            ("count.hitcount.example", Kind::Tracker, 2),
            ("metrics.threadwatch.example", Kind::Tracker, 2),
            ("id.cross-site.example", Kind::Tracker, 2),
        ],
    ),
    ("wpt.fyi", &[("t.analytics-hub.example", Kind::Tracker, 3)]),
    (
        "fix-it-yourself.example",
        &[
            ("ads.homeprize.example", Kind::Ad, 5),
            ("t.skystat.example", Kind::Tracker, 3),
        ],
    ),
    (
        "weather.example",
        &[
            ("ads.cloudbanner.example", Kind::Ad, 3),
            ("t.audience-lab.example", Kind::Tracker, 2),
        ],
    ),
    (
        "kitchen-notes.example",
        &[
            ("ads.recipe-feed.example", Kind::Ad, 4),
            ("pixel.reach-me.example", Kind::Tracker, 2),
        ],
    ),
    (
        "astro-club.example",
        &[
            ("ads.optics-shop.example", Kind::Ad, 5),
            ("t.forum-stats.example", Kind::Tracker, 2),
        ],
    ),
];

/// What a few sites keep on her computer: (host, cookies, kilobytes).
const STORED: [(&str, u32, u64); 3] = [
    ("night-sky.example", 3, 412),
    ("docs.harbor.example", 1, 38),
    ("old-forum.example", 5, 1228),
];

const MIB: f64 = 1024.0 * 1024.0;

fn mib(amount: f64) -> u64 {
    (amount * MIB) as u64
}

/// A download that was asked for at `started`.
fn download(
    id: u64,
    name: &str,
    site: &str,
    size: u64,
    started: DateTime,
    state: State,
) -> Download {
    Download {
        id,
        name: name.into(),
        address: format!("https://{site}/files/{name}"),
        size,
        started,
        state,
        private_from: None,
    }
}

fn at(day: i8, hour: i8, minute: i8) -> DateTime {
    datetime(2026, 12, day, hour, minute, 0, 0)
}

/// The file she saved from a private window a minute ago.
pub fn private_download(now: DateTime) -> Download {
    download(
        90,
        "boarding-pass-kyiv-lviv.pdf",
        "trains.example",
        mib(0.2),
        now,
        State::Done { at: now },
    )
}

/// Her downloads, newest first: one running now, then five days of files.
pub(super) fn downloads(now: DateTime) -> Downloads {
    let done = |day, hour, minute| State::Done {
        at: at(day, hour, minute),
    };
    Downloads::new(vec![
        download(
            1,
            "star-chart-december.pdf",
            "night-sky.example",
            mib(5.0),
            now,
            State::Running {
                received: mib(3.1),
                speed: mib(1.2),
            },
        ),
        download(
            2,
            "north-quay-ledger.csv",
            "docs.harbor.example",
            18 * 1024,
            at(21, 10, 41),
            done(21, 10, 42),
        ),
        download(
            3,
            "Mariana_berth4_photo.jpg",
            "harbor-photos.example",
            mib(2.4),
            at(20, 18, 4),
            done(20, 18, 5),
        ),
        download(
            4,
            "telescope-manual-newtonian-150-750-edition-3.pdf",
            "astro-club.example",
            mib(11.8),
            at(20, 17, 30),
            State::Failed("the connection was lost"),
        ),
        download(
            5,
            "sourdough-week.epub",
            "kitchen-notes.example",
            mib(3.6),
            at(20, 17, 10),
            State::Cancelled,
        ),
        download(
            6,
            "kyiv-lviv-ticket-0715.pdf",
            "trains.example",
            96 * 1024,
            at(19, 17, 46),
            done(19, 17, 47),
        ),
        download(
            7,
            "newtonian-150-750-assembly.pdf",
            "astro-club.example",
            mib(3.2),
            at(18, 21, 51),
            done(18, 21, 52),
        ),
        download(
            8,
            "price-list-december.pdf",
            "telescope-shop.example",
            212 * 1024,
            at(18, 21, 21),
            done(18, 21, 22),
        ),
        download(
            9,
            "harbor-api-reference.pdf",
            "docs.harbor.example",
            mib(4.7),
            at(17, 19, 31),
            done(17, 19, 32),
        ),
        download(
            10,
            "borscht-card.png",
            "kitchen-notes.example",
            640 * 1024,
            at(17, 12, 48),
            done(17, 12, 49),
        ),
    ])
}

/// What was stopped on the six days before the demo's today.
const WEEK_BEFORE: [(i8, u32); 6] = [
    (15, 412),
    (16, 1_087),
    (17, 236),
    (18, 958),
    (19, 503),
    (20, 171),
];

pub(super) fn blocking() -> Blocking {
    let mut blocking = Blocking::from_reports(
        BLOCKED
            .iter()
            .map(|(host, rows)| {
                let rows = rows
                    .iter()
                    .map(|(domain, kind, count)| Blocked::new(domain, *kind, *count))
                    .collect();
                (*host, rows)
            })
            .collect(),
    )
    .with_days(
        WEEK_BEFORE
            .iter()
            .map(|(day, count)| (date(2026, 12, *day), *count)),
    );
    // Today she has opened each of these sites once, so the count of the week
    // holds what the shield shows on the pages in her tabs.
    for (host, _) in BLOCKED {
        blocking.record(host, crate::demo::NOW.date());
    }
    blocking
}

pub(super) fn sites() -> Sites {
    let stored = STORED.iter().map(|(host, cookies, kilobytes)| {
        let data = SiteData {
            cookies: *cookies,
            bytes: kilobytes * 1024,
        };
        (*host, data)
    });
    let mut sites = Sites::from_data(stored.collect());
    sites.set_answer(
        "docs.harbor.example",
        Permission::Notifications,
        Answer::Block,
    );
    sites.set_answer("trains.example", Permission::Location, Answer::Allow);
    sites.set_zoom("harbor-photos.example", Some(125));
    sites.set_awake("kitchen-notes.example", true);
    sites
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocker_stopped_what_the_spec_says_on_her_main_pages() {
        let blocking = blocking();
        assert_eq!(blocking.total("night-sky.example"), 14);
        assert_eq!(blocking.count("night-sky.example", Kind::Ad), 9);
        assert_eq!(blocking.count("night-sky.example", Kind::Tracker), 5);
        assert_eq!(blocking.report("night-sky.example").len(), 6);
        assert_eq!(blocking.total("docs.harbor.example"), 0);
        assert_eq!(blocking.total("old-forum.example"), 41);
        let today: u32 = BLOCKED.iter().map(|(host, _)| blocking.total(host)).sum();
        let before: u32 = WEEK_BEFORE.iter().map(|(_, count)| count).sum();
        assert_eq!(before, 3_367);
        assert_eq!(blocking.week(crate::demo::NOW.date()), before + today);
        for (host, rows) in BLOCKED {
            let total = blocking.total(host);
            let big = [
                "docs.harbor.example",
                "old-forum.example",
                "night-sky.example",
            ];
            assert!(
                big.contains(&host) || (3..=8).contains(&total),
                "{host}: {total}"
            );
            assert_eq!(blocking.report(host).len(), rows.len());
        }
    }

    #[test]
    fn her_downloads_are_in_the_five_states_of_the_list() {
        let downloads = downloads(crate::demo::NOW);
        let today = crate::demo::NOW.date();
        let lines: Vec<String> = downloads
            .list()
            .iter()
            .map(|download| download.status(today))
            .collect();
        assert_eq!(
            &lines[..5],
            [
                "3.1 of 5.0 MB, 1.2 MB/s, 2 seconds left",
                "18 KB, today at 10:42",
                "2.4 MB, yesterday at 18:05",
                "Failed: the connection was lost",
                "Cancelled",
            ]
        );
        assert_eq!(downloads.list()[3].size, mib(11.8));
    }

    #[test]
    fn her_downloads_are_spread_over_five_days_newest_first() {
        let downloads = downloads(crate::demo::NOW);
        let days = downloads.days("");
        let counts: Vec<usize> = days.iter().map(|day| day.items.len()).collect();
        assert_eq!(counts, [2, 3, 1, 2, 2]);
        let times: Vec<DateTime> = downloads.list().iter().map(Download::when).collect();
        assert!(times.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn the_sites_that_stored_something_are_the_three_of_the_demo() {
        let mut sites = sites();
        assert_eq!(sites.clear("night-sky.example").unwrap().cookies, 3);
        assert_eq!(sites.clear("night-sky.example"), None);
        assert_eq!(sites.clear("old-forum.example").unwrap().bytes, 1228 * 1024);
    }
}
