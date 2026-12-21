//! The languages sites are asked for, and those the spelling is checked in.

#[derive(Debug, PartialEq, Eq)]
pub struct Language {
    /// What is sent to a site: "uk".
    pub code: &'static str,
    pub name: &'static str,
}

const fn language(code: &'static str, name: &'static str) -> Language {
    Language { code, name }
}

/// In the order of their names, as the list to choose from shows them.
pub static ALL: [Language; 16] = [
    language("cs", "Czech"),
    language("nl", "Dutch"),
    language("en", "English"),
    language("fr", "French"),
    language("de", "German"),
    language("el", "Greek"),
    language("it", "Italian"),
    language("ja", "Japanese"),
    language("ko", "Korean"),
    language("pl", "Polish"),
    language("pt", "Portuguese"),
    language("ro", "Romanian"),
    language("es", "Spanish"),
    language("sv", "Swedish"),
    language("tr", "Turkish"),
    language("uk", "Ukrainian"),
];

/// The languages of the owner, the one liked most first; never empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Languages {
    list: Vec<Chosen>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub language: &'static Language,
    /// The spelling is checked in it too.
    pub spelling: bool,
}

impl Languages {
    /// The languages with these codes; the spelling is checked in all.
    pub fn of(codes: &[&str]) -> Languages {
        let mut languages = Languages { list: Vec::new() };
        for code in codes {
            languages.add(code);
        }
        languages
    }

    pub fn list(&self) -> &[Chosen] {
        &self.list
    }

    /// Those that can still be added.
    pub fn others(&self) -> impl Iterator<Item = &'static Language> {
        ALL.iter()
            .filter(|other| self.position(other.code).is_none())
    }

    fn position(&self, code: &str) -> Option<usize> {
        self.list.iter().position(|own| own.language.code == code)
    }

    pub fn add(&mut self, code: &str) {
        let found = self.others().find(|other| other.code == code);
        self.list.extend(found.map(|language| Chosen {
            language,
            spelling: true,
        }));
    }

    /// The last one stays: a site is always asked for some language.
    pub fn remove(&mut self, code: &str) {
        if self.list.len() > 1 {
            self.list.retain(|own| own.language.code != code);
        }
    }

    pub fn move_up(&mut self, code: &str) {
        if let Some(at) = self.position(code).filter(|at| *at > 0) {
            self.list.swap(at, at - 1);
        }
    }

    pub fn toggle_spelling(&mut self, code: &str) {
        if let Some(at) = self.position(code) {
            self.list[at].spelling = !self.list[at].spelling;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(languages: &Languages) -> Vec<&str> {
        languages
            .list()
            .iter()
            .map(|own| own.language.code)
            .collect()
    }

    #[test]
    fn languages_are_added_once_moved_up_and_removed_but_the_last() {
        let mut own = Languages::of(&["en", "uk", "en", "xx"]);
        assert_eq!(codes(&own), ["en", "uk"]);
        assert_eq!(own.others().count(), ALL.len() - 2);
        own.add("pl");
        own.move_up("pl");
        assert_eq!(codes(&own), ["en", "pl", "uk"]);
        own.move_up("en");
        assert_eq!(codes(&own), ["en", "pl", "uk"], "the first stays");
        own.remove("en");
        own.remove("pl");
        own.remove("uk");
        assert_eq!(codes(&own), ["uk"]);
    }

    #[test]
    fn the_spelling_is_checked_in_each_language_on_its_own() {
        let mut own = Languages::of(&["en", "uk"]);
        own.toggle_spelling("uk");
        own.toggle_spelling("fr");
        let checked: Vec<bool> = own.list().iter().map(|own| own.spelling).collect();
        assert_eq!(checked, [true, false]);
    }

    #[test]
    fn the_list_to_choose_from_is_in_order() {
        assert!(ALL.is_sorted_by_key(|language| language.name));
    }
}
