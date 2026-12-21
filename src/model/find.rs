//! Find in page: how often a text occurs and which occurrence is current.
//! Only counted: the pages are pictures, so nothing can be marked in them.

/// How many times `query` occurs in `text`, ignoring case; 0 for no query.
pub fn count(text: &str, query: &str) -> usize {
    if query.is_empty() {
        return 0;
    }
    text.to_lowercase().matches(&query.to_lowercase()).count()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Find {
    query: String,
    matches: usize,
    current: usize,
}

impl Find {
    #[cfg(test)]
    pub fn query(&self) -> &str {
        &self.query
    }

    #[cfg(test)]
    pub fn matches(&self) -> usize {
        self.matches
    }

    /// The first match is current again whenever the text changes; the same
    /// text asked again keeps the match it is on.
    pub fn search(&mut self, query: &str, page_text: &str) {
        let same = self.query == query;
        self.query = query.to_string();
        self.matches = count(page_text, query);
        self.current = if same {
            self.current.min(self.matches.saturating_sub(1))
        } else {
            0
        };
    }

    /// Past the last match comes the first.
    pub fn next(&mut self) {
        if self.matches > 0 {
            self.current = (self.current + 1) % self.matches;
        }
    }

    pub fn previous(&mut self) {
        if self.matches > 0 {
            self.current = (self.current + self.matches - 1) % self.matches;
        }
    }

    /// "3 of 12", "No matches", and nothing before anything is typed.
    pub fn label(&self) -> String {
        if self.query.is_empty() {
            String::new()
        } else if self.matches == 0 {
            "No matches".into()
        } else {
            format!("{} of {}", self.current + 1, self.matches)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Elnath marks the horn. The star nearest to it, elnath, and ELNATH again.";

    #[test]
    fn matches_ignore_case_and_an_empty_query_has_none() {
        assert_eq!(count(TEXT, "elnath"), 3);
        assert_eq!(count(TEXT, "Taurus"), 0);
        assert_eq!(count(TEXT, ""), 0);
        assert_eq!(count("aaaa", "aa"), 2);
    }

    #[test]
    fn next_and_previous_wrap_around() {
        let mut find = Find::default();
        find.search("elnath", TEXT);
        assert_eq!(find.label(), "1 of 3");
        find.next();
        find.next();
        assert_eq!(find.label(), "3 of 3");
        find.next();
        assert_eq!(find.label(), "1 of 3");
        find.previous();
        assert_eq!(find.label(), "3 of 3");
    }

    #[test]
    fn a_new_text_starts_at_the_first_match() {
        let mut find = Find::default();
        find.search("elnath", TEXT);
        find.next();
        find.search("the", TEXT);
        assert_eq!(find.query(), "the");
        assert_eq!(find.matches(), 2);
        assert_eq!(find.label(), "1 of 2");
    }

    #[test]
    fn the_same_text_asked_again_keeps_its_match() {
        let mut find = Find::default();
        find.search("elnath", TEXT);
        find.next();
        find.search("elnath", TEXT);
        assert_eq!(find.label(), "2 of 3");
        find.search("elnath", "one elnath only");
        assert_eq!(find.label(), "1 of 1");
    }

    #[test]
    fn the_label_says_when_nothing_is_typed_and_when_nothing_matches() {
        let mut find = Find::default();
        assert_eq!(find.label(), "");
        find.search("comet", TEXT);
        assert_eq!(find.label(), "No matches");
        find.next();
        find.previous();
        assert_eq!(find.label(), "No matches");
    }
}
