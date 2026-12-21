//! The scenarios of the edges: titles and addresses far longer than a row,
//! few tabs, long names in every list, and a history of thousands.

use super::own_pages::own;
use super::{Scenario, scenario, then};
use crate::demo::{self, NOW};
use crate::launch::Show;
use crate::model::history::{Entry, History};
use crate::model::own::OwnPage;
use crate::model::page::Page;
use crate::model::passwords::Draft;
use crate::model::profile::Profile;
use jiff::ToSpan;

pub(super) const ALL: [Scenario; 8] = [
    scenario("edge-tabs", edge_tabs),
    scenario("two-tabs", two_tabs),
    then("names-site-info", long_site, Show::SiteInfo),
    scenario("names-history", names_history),
    scenario("names-passwords", names_passwords),
    then("names-bookmarks", names_bookmarks, Show::Bookmarks),
    scenario("history-5000", history_5000),
    then(
        "history-5000-search",
        history_5000,
        Show::Search("thread 4"),
    ),
];

/// A host of 66 characters.
pub(super) const LONG_HOST: &str =
    "the-northern-hemisphere-observing-society-of-lviv-and-kyiv.example";
/// A name of a folder of 63 characters.
const LONG_FOLDER: &str = "Trains and trips, with the long weekends of the whole year 2027";

/// The characters of a title that is not a title but a paragraph.
fn paragraph(length: usize) -> String {
    const SENTENCE: &str = "The collimation of a Newtonian telescope by eye, by cap and by laser, \
                            and why the three of them disagree at the edge of the field. ";
    SENTENCE.repeat(length / SENTENCE.len() + 1)[..length].to_string()
}

/// A title of 300 characters, a tab without a title, an address of 600
/// characters; the last is shown.
fn edge_tabs() -> Profile {
    let mut profile = demo::profile();
    let address = format!(
        "https://{LONG_HOST}/archive/2026/12/{}",
        "observing-notes-from-the-balcony/".repeat(16)
    );
    demo::add_tab(
        &mut profile.tabs,
        &paragraph(300),
        "https://astro-club.example/forum/collimation",
        Page::NoPicture,
    );
    demo::add_tab(
        &mut profile.tabs,
        "",
        "https://kitchen-notes.example/sourdough-week",
        Page::NoPicture,
    );
    demo::add_tab(
        &mut profile.tabs,
        "Observing notes from the balcony",
        &address[..600],
        Page::NoPicture,
    );
    profile
}

/// Only her first two tabs.
fn two_tabs() -> Profile {
    let mut profile = demo::profile();
    let ids: Vec<u64> = profile
        .tabs
        .list()
        .iter()
        .skip(2)
        .map(|tab| tab.id)
        .collect();
    for id in ids {
        profile.tabs.close(id);
    }
    profile
}

/// The page whose address has a host of 66 characters, shown with its info.
fn long_site() -> Profile {
    let mut profile = demo::profile();
    demo::add_tab(
        &mut profile.tabs,
        "Minutes of the winter meeting",
        &format!("https://{LONG_HOST}/minutes/winter"),
        Page::NoPicture,
    );
    profile
}

fn names_history() -> Profile {
    let mut profile = own(OwnPage::History);
    profile.history.visit(
        "Minutes of the winter meeting",
        &format!("https://{LONG_HOST}/minutes/winter"),
        NOW,
    );
    profile
}

fn names_passwords() -> Profile {
    let mut profile = own(OwnPage::Passwords);
    profile.passwords.add(Draft {
        site: LONG_HOST.into(),
        user: "olena.marchuk.observing.society.secretary@example.com".into(),
        password: "w1nter-m33ting".into(),
    });
    profile
}

/// A folder with a name of 63 characters and a page on a host of 66.
fn names_bookmarks() -> Profile {
    let mut profile = demo::profile();
    let folder = profile.bookmarks.add_folder();
    profile.bookmarks.rename_folder(folder, LONG_FOLDER);
    profile.bookmarks.add(
        "Minutes of the winter meeting",
        &format!("https://{LONG_HOST}/minutes/winter"),
        NOW.date(),
    );
    profile
        .bookmarks
        .move_to(&format!("https://{LONG_HOST}/minutes/winter"), folder);
    profile
}

/// Five thousand visits over about two months, none alike.
fn history_5000() -> Profile {
    const TOPICS: [&str; 7] = [
        "collimation",
        "sourdough starter",
        "the Lviv timetable",
        "a lifetime puzzle",
        "balcony door hinges",
        "the Crab Nebula",
        "weather for the weekend",
    ];
    let visits = (0..5000_i64)
        .map(|at| {
            let topic = TOPICS[at as usize % TOPICS.len()];
            let entry = Entry::new(
                &format!("Thread {at}: {topic}"),
                &format!("https://forum-{}.example/thread/{at}", at % 97),
            );
            (
                entry,
                NOW.checked_sub((at * 17).minutes())
                    .expect("two months back is a date"),
            )
        })
        .collect();
    let mut profile = own(OwnPage::History);
    profile.history = History::from_visits(visits);
    profile
}
