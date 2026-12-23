//! The list under the address field while typing (spec 9.1).

use super::bookmarks::Bookmarks;
use super::history::{Entry, History};
use super::own::OwnPage;
use super::settings::SearchEngine;
use super::tabs::host;

/// The most matches from the history and the bookmarks.
const MATCHES: usize = 6;
/// The most open tabs the list offers to switch to.
const TABS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The text is an address: open it.
    Go,
    /// The text is words: search with the chosen engine.
    Search,
    /// Words the engine suggests.
    Suggested,
    /// A tab of the window that is open already, by its id: switch to it.
    Tab(u64),
    Bookmark,
    Visited,
}

/// A tab of the window as the list sees it: the one in front is left out by
/// the caller, as is a tab with nothing open in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenTab<'a> {
    pub id: u64,
    pub title: &'a str,
    pub address: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    pub title: String,
    /// What stands after the title in `muted`.
    pub detail: String,
    /// Where the row leads.
    pub address: String,
}

/// The row that opens what was typed, as Enter does without a choice. Words
/// have no row until an engine is chosen.
pub fn first_row(text: &str, engine: Option<SearchEngine>) -> Option<Row> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if looks_like_address(text) {
        return Some(Row {
            kind: Kind::Go,
            title: text.to_string(),
            detail: "Go to this address".into(),
            address: address_of(text),
        });
    }
    let engine = engine?;
    Some(Row {
        kind: Kind::Search,
        title: text.to_string(),
        detail: format!("Search with {}", engine.name()),
        address: engine.search_address(text),
    })
}

/// The most suggestions of the engine.
const SUGGESTED: usize = 4;

/// What the engine suggests for `text`. An address is not sent to it. Only the
/// demo has an engine that answers.
pub fn suggested(text: &str, engine: SearchEngine) -> Vec<Row> {
    let text = text.trim();
    if text.is_empty() || looks_like_address(text) {
        return Vec::new();
    }
    #[cfg(debug_assertions)]
    let words = crate::demo::suggestions(text);
    #[cfg(not(debug_assertions))]
    let words: Vec<&str> = Vec::new();
    let rows = words.into_iter().take(SUGGESTED).map(|words| Row {
        kind: Kind::Suggested,
        title: words.into(),
        detail: String::new(),
        address: engine.search_address(words),
    });
    rows.collect()
}

/// The rows for `text`: the first one, then the open tabs it matches, then
/// what the profile remembers. A page that is open in a tab is offered as
/// that tab, not a second time from the history.
pub fn rows(
    text: &str,
    engine: Option<SearchEngine>,
    open: &[OpenTab],
    history: &History,
    bookmarks: &Bookmarks,
) -> Vec<Row> {
    let Some(first) = first_row(text, engine) else {
        return Vec::new();
    };
    let text = text.trim();
    let mut rows = vec![first];
    rows.extend(open_tabs(text, open));
    let remembered: Vec<Row> = matches(text, history, bookmarks)
        .into_iter()
        .filter(|row| !rows.iter().any(|tab| tab.address == row.address))
        .collect();
    rows.extend(remembered);
    rows
}

/// The open tabs whose title or address has `text` in it, in their order.
fn open_tabs(text: &str, open: &[OpenTab]) -> Vec<Row> {
    let text = text.to_lowercase();
    open.iter()
        .filter(|tab| {
            tab.title.to_lowercase().contains(&text) || tab.address.to_lowercase().contains(&text)
        })
        .take(TABS)
        .map(|tab| Row {
            kind: Kind::Tab(tab.id),
            title: tab.title.to_string(),
            detail: host(tab.address).to_string(),
            address: tab.address.to_string(),
        })
        .collect()
}

pub fn looks_like_address(text: &str) -> bool {
    !text.contains(char::is_whitespace)
        && (text.contains('.') || text.starts_with("http") || OwnPage::is_own_address(text))
}

pub fn address_of(text: &str) -> String {
    if let Some(page) = OwnPage::from_address(text) {
        page.address().to_string()
    } else if text.starts_with("http://")
        || text.starts_with("https://")
        || OwnPage::is_own_address(text)
    {
        text.to_string()
    } else {
        format!("https://{text}")
    }
}

fn matches(text: &str, history: &History, bookmarks: &Bookmarks) -> Vec<Row> {
    let text = text.to_lowercase();
    // A bookmark comes before the history, so it wins when both name an address.
    let candidates = bookmarks
        .entries()
        .map(|entry| (Kind::Bookmark, entry))
        .chain(history.entries().map(|entry| (Kind::Visited, entry)));
    let mut found: Vec<(Kind, &Entry)> = Vec::new();
    for (kind, entry) in candidates {
        let seen = found.iter().any(|(_, own)| own.address == entry.address);
        if !seen && entry.matches(&text) {
            found.push((kind, entry));
        }
    }
    // Stable: the hosts that start with the text first, the rest in order.
    found.sort_by_key(|(_, entry)| !host(&entry.address).to_lowercase().starts_with(&text));
    found
        .into_iter()
        .take(MATCHES)
        .map(|(kind, entry)| Row {
            kind,
            title: entry.title.clone(),
            detail: host(&entry.address).to_string(),
            address: entry.address.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::bookmarks::{Bookmark, Folder};

    const ENGINE: Option<SearchEngine> = Some(SearchEngine::DuckDuckGo);

    fn history(entries: &[(&str, &str)]) -> History {
        let at = jiff::civil::datetime(2026, 12, 21, 9, 0, 0, 0);
        History::from_visits(
            entries
                .iter()
                .map(|(t, a)| (Entry::new(t, a), at))
                .collect(),
        )
    }

    fn bookmarks(entries: &[(&str, &str)]) -> Bookmarks {
        Bookmarks::from_folders(vec![Folder {
            name: "Work".into(),
            entries: entries
                .iter()
                .map(|(title, address)| Bookmark {
                    entry: Entry::new(title, address),
                    added: jiff::civil::date(2026, 12, 1),
                })
                .collect(),
        }])
    }

    #[test]
    fn nothing_typed_gives_no_rows() {
        assert!(
            rows(
                "  ",
                ENGINE,
                &OPEN,
                &History::default(),
                &Bookmarks::default()
            )
            .is_empty()
        );
        assert_eq!(first_row("", ENGINE), None);
    }

    #[test]
    fn a_text_with_a_dot_and_no_spaces_is_an_address() {
        let row = first_row("night-sky.example/anticenter", ENGINE).unwrap();
        assert_eq!(row.kind, Kind::Go);
        assert_eq!(row.address, "https://night-sky.example/anticenter");
        let row = first_row("http://old-forum.example/swap", ENGINE).unwrap();
        assert_eq!(row.address, "http://old-forum.example/swap");
        assert_eq!(first_row("https", ENGINE).unwrap().kind, Kind::Go);
    }

    #[test]
    fn words_and_dotted_words_with_spaces_are_a_search() {
        let row = first_row("harbor docs", ENGINE).unwrap();
        assert_eq!(row.kind, Kind::Search);
        assert_eq!(row.detail, "Search with DuckDuckGo");
        assert_eq!(row.address, "https://duckduckgo.com/?q=harbor%20docs");
        assert_eq!(first_row("a. b", ENGINE).unwrap().kind, Kind::Search);
    }

    #[test]
    fn words_have_no_row_until_an_engine_is_chosen() {
        assert_eq!(first_row("harbor docs", None), None);
        assert_eq!(
            first_row("harbor.example", None).unwrap().kind,
            Kind::Go,
            "an address needs no engine"
        );
    }

    #[test]
    fn every_word_must_be_in_the_title_or_the_address() {
        let history = history(&[
            (
                "Your first ledger - Harbor docs",
                "https://docs.harbor.example/first-ledger",
            ),
            ("Harbor tide table", "https://tides.example/harbor"),
        ]);
        let found = rows(
            "HARBOR ledger",
            ENGINE,
            &[],
            &history,
            &Bookmarks::default(),
        );
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].kind, Kind::Visited);
        assert_eq!(found[1].detail, "docs.harbor.example");
        assert_eq!(
            rows(
                "harbor nothing",
                ENGINE,
                &[],
                &history,
                &Bookmarks::default()
            )
            .len(),
            1
        );
    }

    #[test]
    fn hosts_that_start_with_the_text_come_first() {
        let history = history(&[
            ("A guide to the harbor", "https://guides.example/harbor"),
            ("Harbor", "https://www.harbor.example/"),
        ]);
        let found = rows("harbor", ENGINE, &[], &history, &Bookmarks::default());
        assert_eq!(found[1].address, "https://www.harbor.example/");
        assert_eq!(found[2].address, "https://guides.example/harbor");
    }

    #[test]
    fn a_bookmark_wins_over_a_history_entry_of_the_same_address() {
        let history = history(&[("Harbor docs (visited)", "https://harbor.example/")]);
        let bookmarks = bookmarks(&[("Harbor docs", "https://harbor.example/")]);
        let found = rows("harbor", ENGINE, &[], &history, &bookmarks);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].kind, Kind::Bookmark);
        assert_eq!(found[1].title, "Harbor docs");
    }

    #[test]
    fn at_most_six_matches_follow_the_first_row() {
        let many: Vec<(String, String)> = (0..10)
            .map(|n| (format!("Star {n}"), format!("https://star{n}.example/")))
            .collect();
        let borrowed: Vec<(&str, &str)> = many.iter().map(|(t, a)| (&**t, &**a)).collect();
        let found = rows(
            "star",
            ENGINE,
            &[],
            &history(&borrowed),
            &Bookmarks::default(),
        );
        assert_eq!(found.len(), 7);
    }

    const OPEN: [OpenTab; 4] = [
        OpenTab {
            id: 3,
            title: "Berths and moorings - Harbor docs",
            address: "https://docs.harbor.example/berths",
        },
        OpenTab {
            id: 5,
            title: "Old forum: telescope swap",
            address: "http://old-forum.example/swap",
        },
        OpenTab {
            id: 7,
            title: "Harbor tide table",
            address: "https://tides.example/harbor",
        },
        OpenTab {
            id: 8,
            title: "Berth 4, photo gallery",
            address: "https://harbor-photos.example/berth-4",
        },
    ];

    #[test]
    fn open_tabs_come_right_after_the_first_row_to_switch_to() {
        let found = rows(
            "harbor",
            ENGINE,
            &OPEN,
            &History::default(),
            &Bookmarks::default(),
        );
        let kinds: Vec<Kind> = found.iter().map(|row| row.kind).collect();
        // By title or by address, at most three, in the order of the column.
        assert_eq!(
            kinds,
            [Kind::Search, Kind::Tab(3), Kind::Tab(7), Kind::Tab(8)]
        );
        assert_eq!(found[1].title, "Berths and moorings - Harbor docs");
        assert_eq!(found[1].detail, "docs.harbor.example");
        assert_eq!(found[1].address, "https://docs.harbor.example/berths");
        // All four have "example" in their address; three are offered.
        let found = rows(
            "example",
            ENGINE,
            &OPEN,
            &History::default(),
            &Bookmarks::default(),
        );
        assert_eq!(found.len(), 4);
    }

    #[test]
    fn a_page_open_in_a_tab_is_not_offered_again_from_the_history() {
        let history = history(&[
            ("Harbor tide table", "https://tides.example/harbor"),
            ("Harbor master", "https://harbor-master.example/"),
        ]);
        let found = rows("TIDE", ENGINE, &OPEN, &history, &Bookmarks::default());
        let kinds: Vec<Kind> = found.iter().map(|row| row.kind).collect();
        assert_eq!(kinds, [Kind::Search, Kind::Tab(7)]);
        let found = rows(
            "harbor-master",
            ENGINE,
            &OPEN,
            &history,
            &Bookmarks::default(),
        );
        assert_eq!(found.last().map(|row| row.kind), Some(Kind::Visited));
        assert!(rows("comet", ENGINE, &OPEN, &history, &Bookmarks::default())[1..].is_empty());
    }
}
