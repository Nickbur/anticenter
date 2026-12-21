//! What the pages of the demo weigh, where the links on their pictures stand
//! and which tabs she closed.

use super::{HARBOR_DOCS, NIGHT_SKY, NOT_FOUND, WPT, add_tab, page_for};
use crate::model::closed::ClosedTabs;
use crate::model::page::{Link, Page};
use crate::model::site::Permission;
use crate::model::tabs::Tabs;
use crate::model::weight::{Kind, Part, Weight};
use jiff::civil::{DateTime, datetime};

const KB: u64 = 1024;

/// (kind, requests, KB from the network, KB from the cache)
type Row = (Kind, u32, u64, u64);

fn weight(parts: &[Row], servers: u32, times: (u32, u32), unpacked: u64, memory: u64) -> Weight {
    let parts = parts.iter().map(|(kind, requests, network, cache)| Part {
        kind: *kind,
        requests: *requests,
        network: network * KB,
        cache: cache * KB,
    });
    Weight {
        parts: parts.collect(),
        servers,
        first_shown: times.0,
        loaded_in: times.1,
        unpacked: unpacked * KB,
        memory: memory * KB * KB,
    }
}

fn is(address: &str, known: &str) -> bool {
    address.trim_end_matches('/') == known.trim_end_matches('/')
}

/// A page of trouble has loaded nothing. A site the demo does not know weighs
/// what a usual page does, more or less by the letters of its address.
pub fn weight_of(address: &str) -> Option<Weight> {
    if matches!(page_for(address), Some(Page::Trouble(_))) {
        return None;
    }
    if is(address, NIGHT_SKY) {
        let parts = [
            (Kind::Images, 6, 1_104, 0),
            (Kind::Scripts, 3, 64, 31),
            (Kind::Fonts, 2, 0, 84),
            (Kind::Document, 1, 23, 0),
            (Kind::Styles, 2, 0, 18),
            (Kind::Data, 1, 2, 0),
        ];
        return Some(weight(&parts, 3, (310, 840), 2_160, 41));
    }
    if is(address, HARBOR_DOCS) {
        let parts = [
            (Kind::Fonts, 3, 0, 186),
            (Kind::Scripts, 4, 0, 148),
            (Kind::Images, 2, 46, 12),
            (Kind::Styles, 1, 0, 27),
            (Kind::Document, 1, 14, 0),
        ];
        return Some(weight(&parts, 1, (120, 290), 1_050, 28));
    }
    if is(address, WPT) {
        let parts = [
            (Kind::Data, 21, 2_410, 0),
            (Kind::Scripts, 14, 380, 910),
            (Kind::Fonts, 2, 0, 96),
            (Kind::Styles, 3, 12, 40),
            (Kind::Document, 1, 9, 0),
        ];
        return Some(weight(&parts, 4, (640, 2_300), 11_400, 124));
    }
    let more = u64::from(address.bytes().map(u32::from).sum::<u32>() % 160) + 40;
    let of = |usual: u64| usual * more / 100;
    let requests = |usual: u32| (usual * more as u32 / 100).max(1);
    let parts = [
        (Kind::Images, requests(18), of(1_480), of(310)),
        (Kind::Scripts, requests(11), of(420), of(260)),
        (Kind::Fonts, requests(3), of(0), of(120)),
        (Kind::Styles, requests(4), of(28), of(44)),
        (Kind::Document, 1, of(36), 0),
        (Kind::Data, requests(5), of(22), 0),
    ];
    let times = (of(420) as u32, of(1_350) as u32);
    Some(weight(&parts, requests(6), times, of(5_300), of(76)))
}

const fn link(address: &'static str, place: [f32; 4]) -> Link {
    Link { address, place }
}

/// The links on the picture of the night sky, in the pixels of the picture.
const NIGHT_SKY_LINKS: [Link; 5] = [
    link("https://night-sky.example/", [320., 30., 146., 22.]),
    link("https://night-sky.example/december", [334., 278., 99., 22.]),
    link(
        "https://astro-club.example/lists/taurus",
        [701., 310., 59., 22.],
    ),
    link(
        "https://en.wikipedia.org/wiki/Elnath",
        [299., 853., 56., 22.],
    ),
    link(
        "https://night-sky.example/crab-nebula",
        [619., 1142., 105., 22.],
    ),
];

const HARBOR_LINKS: [Link; 13] = [
    link("https://docs.harbor.example/", [36., 18., 92., 20.]),
    link("https://docs.harbor.example/guides", [154., 18., 43., 20.]),
    link(
        "https://docs.harbor.example/reference",
        [222., 18., 62., 20.],
    ),
    link(
        "https://docs.harbor.example/changelog",
        [309., 18., 68., 20.],
    ),
    link("https://docs.harbor.example/install", [36., 136., 36., 20.]),
    link(HARBOR_DOCS, [36., 164., 72., 20.]),
    link(
        "https://docs.harbor.example/berths-and-moorings",
        [36., 192., 39., 20.],
    ),
    link("https://docs.harbor.example/tides", [36., 220., 33., 20.]),
    link(
        "https://docs.harbor.example/restore-points",
        [36., 290., 89., 20.],
    ),
    link("https://docs.harbor.example/exports", [36., 318., 46., 20.]),
    link("https://docs.harbor.example/queries", [36., 346., 48., 20.]),
    link(
        "https://docs.harbor.example/commands",
        [36., 416., 71., 20.],
    ),
    link(
        "https://docs.harbor.example/settings",
        [36., 444., 50., 20.],
    ),
];

pub fn links_on(picture: &str) -> &'static [Link] {
    match picture {
        "demo/night-sky.png" => &NIGHT_SKY_LINKS,
        "demo/harbor-docs.png" => &HARBOR_LINKS,
        _ => &[],
    }
}

/// The pages that ask for something, by the end of their address.
pub fn request_of(address: &str) -> Option<Permission> {
    [
        ("docs.harbor.example/tides", Permission::Location),
        ("docs.harbor.example/changelog", Permission::Notifications),
        ("harbor-photos.example/berth-4", Permission::Camera),
        ("trains.example/lviv-kyiv", Permission::Location),
    ]
    .into_iter()
    .find(|(end, _)| address.trim_end_matches('/').ends_with(end))
    .map(|(_, permission)| permission)
}

/// What her engine suggests, for the words the demo is typed with.
const SUGGESTIONS: [&str; 12] = [
    "harbor tides today",
    "harbor photo exhibition lviv",
    "hardy winter plants for a balcony",
    "harvest moon 2026",
    "night sky december 2026",
    "night train kyiv lviv",
    "telescope collimation cap",
    "telescope swap meet",
    "taurus constellation map",
    "rust lifetimes explained",
    "balcony door seal",
    "borscht with smoked pears",
];

pub fn suggestions(text: &str) -> Vec<&'static str> {
    let text = text.to_lowercase();
    let all = SUGGESTIONS.into_iter();
    all.filter(|words| words.starts_with(&text)).collect()
}

/// The tabs she closed since yesterday noon, the first closed first.
#[rustfmt::skip]
const CLOSED: [(DateTime, &str, &str); 6] = [
    (datetime(2026, 12, 20, 14, 52, 0, 0), "Berths and moorings - Harbor docs", "https://docs.harbor.example/berths-and-moorings"),
    (datetime(2026, 12, 20, 18, 41, 0, 0), "Lviv to Kyiv, the Sunday evening train", "https://trains.example/lviv-kyiv"),
    (datetime(2026, 12, 20, 22, 26, 0, 0), "Taurus on a November evening: an observing list", "https://astro-club.example/lists/taurus"),
    (datetime(2026, 12, 21, 8, 33, 0, 0), "nigth-sky.example", NOT_FOUND),
    (datetime(2026, 12, 21, 9, 4, 0, 0), "Elnath - Wikipedia", "https://en.wikipedia.org/wiki/Elnath"),
    (datetime(2026, 12, 21, 10, 5, 0, 0), "Borscht with smoked pears - Kitchen notes", "https://kitchen-notes.example/borscht-smoked-pears"),
];

pub(super) fn closed() -> ClosedTabs {
    let mut closed = ClosedTabs::default();
    for (at, title, address) in CLOSED {
        let mut tabs = Tabs::default();
        add_tab(
            &mut tabs,
            title,
            address,
            page_for(address).unwrap_or(Page::NoPicture),
        );
        let closing = tabs.close(tabs.active().id);
        // No window of this run has this number: they open next to the active tab.
        closed.add(closing.into_iter().collect(), 0, at);
    }
    closed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{BALCONY, NOW, OFFLINE};

    #[test]
    fn every_site_weighs_something_and_a_page_of_trouble_nothing() {
        for address in [NIGHT_SKY, HARBOR_DOCS, WPT, BALCONY, "https://a.example/"] {
            let weight = weight_of(address).expect(address);
            assert!(weight.total() > 100 * KB, "{address}");
            assert!(weight.unpacked > weight.total(), "{address}");
            assert!(weight.first_shown < weight.loaded_in, "{address}");
            let sizes: Vec<u64> = weight.parts.iter().map(Part::total).collect();
            assert!(sizes.is_sorted_by(|a, b| a >= b), "{address} {sizes:?}");
        }
        assert_eq!(weight_of(OFFLINE), None);
        assert_ne!(weight_of(BALCONY), weight_of("https://a.example/"));
    }

    #[test]
    fn the_links_stand_on_the_pictures() {
        for picture in ["demo/night-sky.png", "demo/harbor-docs.png"] {
            let links = links_on(picture);
            assert!(!links.is_empty());
            for link in links {
                let [left, top, width, height] = link.place;
                assert!(
                    left + width <= 1018. && top + height <= 1500.,
                    "{}",
                    link.address
                );
            }
        }
        assert!(links_on("demo/other.png").is_empty());
    }

    #[test]
    fn she_closed_six_tabs_in_a_day() {
        let closed = closed();
        let recent = closed.recent(NOW);
        assert_eq!(recent.len(), CLOSED.len());
        assert_eq!(recent[0].closing.tab.title, CLOSED[5].1);
    }
}
