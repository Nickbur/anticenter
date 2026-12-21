//! Bookmarks, in folders.

use super::history::Entry;
use jiff::civil::Date;

/// Where a bookmark goes when no folder exists yet.
const FIRST_FOLDER: &str = "Bookmarks";
/// The name of a folder the user adds, until it is renamed.
const NEW_FOLDER: &str = "New folder";

/// A page that was kept, and the day it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bookmark {
    pub entry: Entry,
    pub added: Date,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub entries: Vec<Bookmark>,
}

/// A bookmark taken out of its folder, with the place to put it back to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    pub folder: usize,
    pub position: usize,
    pub bookmark: Bookmark,
}

/// A bookmark that matched a search, and the folder it is in.
#[derive(Clone, Copy, Debug)]
pub struct Hit<'a> {
    pub folder: usize,
    pub bookmark: &'a Bookmark,
}

/// Why an edit of a bookmark was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    NoAddress,
    /// Another bookmark has this address.
    Taken,
}

#[derive(Clone, Debug, Default)]
pub struct Bookmarks {
    folders: Vec<Folder>,
    /// The folder a bookmark was added to or moved into last.
    last: usize,
}

impl Bookmarks {
    pub fn from_folders(folders: Vec<Folder>) -> Bookmarks {
        Bookmarks { folders, last: 0 }
    }

    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    /// Every page, folder after folder.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.bookmarks().map(|bookmark| &bookmark.entry)
    }

    /// Every bookmark, folder after folder.
    pub fn bookmarks(&self) -> impl Iterator<Item = &Bookmark> {
        self.folders.iter().flat_map(|folder| &folder.entries)
    }

    pub fn total(&self) -> usize {
        self.bookmarks().count()
    }

    pub fn contains(&self, address: &str) -> bool {
        self.entries().any(|entry| entry.address == address)
    }

    /// The folder `address` is bookmarked in.
    pub fn folder_of(&self, address: &str) -> Option<usize> {
        self.folders.iter().position(|folder| {
            folder
                .entries
                .iter()
                .any(|bookmark| bookmark.entry.address == address)
        })
    }

    pub fn title_of(&self, address: &str) -> Option<&str> {
        self.entries()
            .find(|entry| entry.address == address)
            .map(|entry| &*entry.title)
    }

    /// The bookmarks of one folder, or of all of them, whose title or address
    /// match every word of `query`; each with its folder.
    pub fn search<'a>(&'a self, query: &str, folder: Option<usize>) -> Vec<Hit<'a>> {
        let mut hits = Vec::new();
        for (at, own) in self.folders.iter().enumerate() {
            if folder.is_some_and(|only| only != at) {
                continue;
            }
            for bookmark in own.entries.iter().filter(|b| b.entry.matches(query)) {
                hits.push(Hit {
                    folder: at,
                    bookmark,
                });
            }
        }
        hits
    }

    /// Adds the page to the folder used last, and returns that folder.
    pub fn add(&mut self, title: &str, address: &str, today: Date) -> usize {
        if self.folders.is_empty() {
            self.folders.push(Folder {
                name: FIRST_FOLDER.into(),
                entries: Vec::new(),
            });
        }
        if !self.contains(address) {
            self.folders[self.last].entries.push(Bookmark {
                entry: Entry::new(title, address),
                added: today,
            });
        }
        self.folder_of(address).unwrap_or(self.last)
    }

    pub fn rename(&mut self, address: &str, title: &str) {
        for bookmark in self.folders.iter_mut().flat_map(|f| &mut f.entries) {
            if bookmark.entry.address == address {
                bookmark.entry.title = title.into();
            }
        }
    }

    /// Gives a bookmark another name and address and moves it to `folder`.
    pub fn edit(
        &mut self,
        address: &str,
        title: &str,
        new_address: &str,
        folder: usize,
    ) -> Result<(), Refused> {
        let new_address = new_address.trim();
        if new_address.is_empty() {
            return Err(Refused::NoAddress);
        }
        if new_address != address && self.contains(new_address) {
            return Err(Refused::Taken);
        }
        for bookmark in self.folders.iter_mut().flat_map(|f| &mut f.entries) {
            if bookmark.entry.address == address {
                bookmark.entry.title = title.into();
                bookmark.entry.address = new_address.into();
            }
        }
        self.move_to(new_address, folder);
        Ok(())
    }

    /// Moves the bookmark to the end of another folder.
    pub fn move_to(&mut self, address: &str, folder: usize) {
        if folder >= self.folders.len() {
            return;
        }
        let Some(from) = self.folder_of(address) else {
            return;
        };
        let at = self.folders[from]
            .entries
            .iter()
            .position(|bookmark| bookmark.entry.address == address);
        if let Some(at) = at.filter(|_| from != folder) {
            let bookmark = self.folders[from].entries.remove(at);
            self.folders[folder].entries.push(bookmark);
        }
        self.last = folder;
    }

    pub fn remove(&mut self, address: &str) {
        for folder in &mut self.folders {
            folder
                .entries
                .retain(|bookmark| bookmark.entry.address != address);
        }
    }

    /// Takes the bookmark out and says where it stood.
    pub fn take(&mut self, address: &str) -> Option<Removed> {
        let folder = self.folder_of(address)?;
        let entries = &mut self.folders[folder].entries;
        let position = entries
            .iter()
            .position(|bookmark| bookmark.entry.address == address)?;
        Some(Removed {
            folder,
            position,
            bookmark: entries.remove(position),
        })
    }

    /// Puts a bookmark back where `take` found it, if that place is still
    /// there; the page may have been bookmarked again in the meantime.
    pub fn put_back(&mut self, removed: Removed) {
        let Removed {
            folder,
            position,
            bookmark,
        } = removed;
        if self.contains(&bookmark.entry.address) || folder >= self.folders.len() {
            return;
        }
        let entries = &mut self.folders[folder].entries;
        entries.insert(position.min(entries.len()), bookmark);
    }

    /// A folder with a name of its own; returns its place.
    pub fn add_folder(&mut self) -> usize {
        let taken = |name: &str| self.folders.iter().any(|folder| folder.name == name);
        let name = (1..)
            .map(|number| match number {
                1 => NEW_FOLDER.to_string(),
                _ => format!("{NEW_FOLDER} {number}"),
            })
            .find(|name| !taken(name))
            .unwrap_or_default();
        self.folders.push(Folder {
            name,
            entries: Vec::new(),
        });
        self.folders.len() - 1
    }

    /// A name that is empty keeps the folder's own.
    pub fn rename_folder(&mut self, folder: usize, name: &str) {
        let name = name.trim();
        if let Some(folder) = self.folders.get_mut(folder).filter(|_| !name.is_empty()) {
            folder.name = name.into();
        }
    }

    /// Takes the folder and its bookmarks away.
    pub fn remove_folder(&mut self, folder: usize) {
        if folder < self.folders.len() {
            self.folders.remove(folder);
            self.last = self.last.min(self.folders.len().saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    const TODAY: Date = date(2026, 12, 21);

    fn mark(title: &str, address: &str) -> Bookmark {
        Bookmark {
            entry: Entry::new(title, address),
            added: date(2026, 12, 1),
        }
    }

    fn sample() -> Bookmarks {
        Bookmarks::from_folders(vec![
            Folder {
                name: "Sky".into(),
                entries: vec![mark("Night sky", "https://night-sky.example/")],
            },
            Folder {
                name: "Work".into(),
                entries: vec![
                    mark("Harbor", "https://harbor.example/"),
                    mark("Ledger", "https://ledger.example/"),
                ],
            },
            Folder {
                name: "Someday".into(),
                entries: Vec::new(),
            },
        ])
    }

    #[test]
    fn entries_run_folder_after_folder() {
        let titles: Vec<_> = sample().entries().map(|e| e.title.clone()).collect();
        assert_eq!(titles, ["Night sky", "Harbor", "Ledger"]);
        assert_eq!(sample().total(), 3);
    }

    #[test]
    fn an_address_is_bookmarked_in_any_folder() {
        let bookmarks = sample();
        assert!(bookmarks.contains("https://ledger.example/"));
        assert!(!bookmarks.contains("https://other.example/"));
        assert!(!Bookmarks::default().contains("https://ledger.example/"));
        assert_eq!(bookmarks.folder_of("https://ledger.example/"), Some(1));
        assert_eq!(bookmarks.folder_of("https://other.example/"), None);
        assert_eq!(
            bookmarks.title_of("https://harbor.example/"),
            Some("Harbor")
        );
    }

    #[test]
    fn a_page_is_added_once_to_the_folder_used_last() {
        let mut bookmarks = sample();
        assert_eq!(bookmarks.add("Tides", "https://tides.example/", TODAY), 0);
        bookmarks.move_to("https://tides.example/", 1);
        assert_eq!(bookmarks.add("Berths", "https://berths.example/", TODAY), 1);
        assert_eq!(
            bookmarks.add("Berths again", "https://berths.example/", TODAY),
            1
        );
        assert_eq!(bookmarks.folders()[1].entries.len(), 4);
        assert_eq!(
            bookmarks.title_of("https://berths.example/"),
            Some("Berths")
        );
        let added = &bookmarks.folders()[1].entries[3];
        assert_eq!(added.added, TODAY);
    }

    #[test]
    fn the_first_bookmark_makes_a_folder() {
        let mut bookmarks = Bookmarks::default();
        assert_eq!(bookmarks.add("Tides", "https://tides.example/", TODAY), 0);
        assert_eq!(bookmarks.folders()[0].name, "Bookmarks");
    }

    #[test]
    fn a_bookmark_is_renamed_moved_and_removed() {
        let mut bookmarks = sample();
        bookmarks.rename("https://harbor.example/", "Harbor docs");
        assert_eq!(
            bookmarks.title_of("https://harbor.example/"),
            Some("Harbor docs")
        );
        bookmarks.move_to("https://harbor.example/", 0);
        assert_eq!(bookmarks.folder_of("https://harbor.example/"), Some(0));
        let titles: Vec<_> = bookmarks.folders()[0]
            .entries
            .iter()
            .map(|b| &*b.entry.title)
            .collect();
        assert_eq!(titles, ["Night sky", "Harbor docs"]);
        bookmarks.move_to("https://harbor.example/", 0);
        assert_eq!(bookmarks.folders()[0].entries.len(), 2);
        bookmarks.move_to("https://harbor.example/", 9);
        bookmarks.move_to("https://nothing.example/", 1);
        bookmarks.remove("https://harbor.example/");
        assert!(!bookmarks.contains("https://harbor.example/"));
        assert_eq!(bookmarks.entries().count(), 2);
    }

    #[test]
    fn the_search_looks_through_every_folder_and_names_each_folder() {
        let bookmarks = sample();
        let hits = bookmarks.search("example", None);
        let found: Vec<_> = hits
            .iter()
            .map(|hit| (hit.folder, &*hit.bookmark.entry.title))
            .collect();
        assert_eq!(found, [(0, "Night sky"), (1, "Harbor"), (1, "Ledger")]);
        assert_eq!(bookmarks.search("ledger", None).len(), 1);
        assert_eq!(bookmarks.search("example", Some(1)).len(), 2);
        assert!(bookmarks.search("tomato", None).is_empty());
        assert_eq!(bookmarks.search("", None).len(), 3);
    }

    #[test]
    fn an_edit_changes_name_address_and_folder_but_not_to_an_address_in_use() {
        let mut bookmarks = sample();
        let from = "https://harbor.example/";
        assert_eq!(
            bookmarks.edit(from, "Harbor", "https://ledger.example/", 1),
            Err(Refused::Taken)
        );
        assert_eq!(
            bookmarks.edit(from, "Harbor", "  ", 1),
            Err(Refused::NoAddress)
        );
        assert_eq!(bookmarks.title_of(from), Some("Harbor"));
        let to = "https://harbor.example/docs";
        assert_eq!(bookmarks.edit(from, "Harbor docs", to, 2), Ok(()));
        assert!(!bookmarks.contains(from));
        assert_eq!(bookmarks.title_of(to), Some("Harbor docs"));
        assert_eq!(bookmarks.folder_of(to), Some(2));
        assert_eq!(
            bookmarks.edit(to, "Docs", to, 2),
            Ok(()),
            "the same address"
        );
    }

    #[test]
    fn a_removed_bookmark_goes_back_where_it_stood() {
        let mut bookmarks = sample();
        let removed = bookmarks.take("https://harbor.example/").unwrap();
        assert_eq!((removed.folder, removed.position), (1, 0));
        assert!(!bookmarks.contains("https://harbor.example/"));
        assert_eq!(bookmarks.take("https://nothing.example/"), None);
        bookmarks.put_back(removed.clone());
        let titles: Vec<_> = bookmarks.folders()[1]
            .entries
            .iter()
            .map(|b| &*b.entry.title)
            .collect();
        assert_eq!(titles, ["Harbor", "Ledger"]);
        // Put back twice, or with its folder gone: nothing happens.
        bookmarks.put_back(removed.clone());
        assert_eq!(bookmarks.total(), 3);
        let again = bookmarks.take("https://harbor.example/").unwrap();
        bookmarks.remove_folder(1);
        bookmarks.remove_folder(1);
        bookmarks.put_back(again);
        assert_eq!(bookmarks.total(), 1);
    }

    #[test]
    fn folders_are_added_with_a_free_name_renamed_and_removed() {
        let mut bookmarks = sample();
        assert_eq!(bookmarks.add_folder(), 3);
        assert_eq!(bookmarks.add_folder(), 4);
        assert_eq!(bookmarks.folders()[3].name, "New folder");
        assert_eq!(bookmarks.folders()[4].name, "New folder 2");
        bookmarks.rename_folder(3, "  Cooking ");
        assert_eq!(bookmarks.folders()[3].name, "Cooking");
        bookmarks.rename_folder(3, "   ");
        bookmarks.rename_folder(9, "Nowhere");
        assert_eq!(bookmarks.folders()[3].name, "Cooking");
        bookmarks.remove_folder(1);
        assert!(!bookmarks.contains("https://harbor.example/"));
        assert_eq!(bookmarks.folders().len(), 4);
        bookmarks.remove_folder(9);
        assert_eq!(bookmarks.folders().len(), 4);
    }
}
