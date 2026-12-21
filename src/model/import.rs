//! Taking bookmarks, passwords and history from another browser on this
//! computer (spec 4). The prototype counts what it would take; nothing is
//! copied into the profile.

use super::text::{counted, thousands};

/// A password the other browser holds but Anticenter couldn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub site: String,
    pub reason: String,
}

impl Unreadable {
    pub fn new(site: &str, reason: &str) -> Unreadable {
        Unreadable {
            site: site.into(),
            reason: reason.into(),
        }
    }

    fn text(&self) -> String {
        format!("{} {}", self.site, self.reason)
    }
}

/// A browser, or one profile of a browser, found on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub bookmarks: u32,
    pub passwords: u32,
    pub history: u32,
    /// Among the passwords: the ones that can't be taken.
    pub unreadable: Vec<Unreadable>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bookmarks,
    Passwords,
    History,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Bookmarks, Kind::Passwords, Kind::History];

    /// Lower case, for "Importing passwords".
    pub fn noun(self) -> &'static str {
        match self {
            Kind::Bookmarks => "bookmarks",
            Kind::Passwords => "passwords",
            Kind::History => "history",
        }
    }

    pub fn id(self) -> &'static str {
        self.noun()
    }

    /// "Bookmarks (214)", "History (12,480 pages)".
    pub fn row_label(self, source: &Source) -> String {
        match self {
            Kind::Bookmarks => format!("Bookmarks ({})", thousands(source.bookmarks)),
            Kind::Passwords => format!("Passwords ({})", thousands(source.passwords)),
            Kind::History => format!("History ({})", counted(source.history, "page", "pages")),
        }
    }

    fn count(self, source: &Source) -> u32 {
        match self {
            Kind::Bookmarks => source.bookmarks,
            Kind::Passwords => source.passwords,
            Kind::History => source.history,
        }
    }
}

/// What the owner ticked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub bookmarks: bool,
    pub passwords: bool,
    pub history: bool,
}

impl Wanted {
    pub fn has(self, kind: Kind) -> bool {
        match kind {
            Kind::Bookmarks => self.bookmarks,
            Kind::Passwords => self.passwords,
            Kind::History => self.history,
        }
    }

    fn toggle(&mut self, kind: Kind) {
        let flag = match kind {
            Kind::Bookmarks => &mut self.bookmarks,
            Kind::Passwords => &mut self.passwords,
            Kind::History => &mut self.history,
        };
        *flag = !*flag;
    }
}

/// How many steps a run takes: about this many ticks from start to end.
const TICKS: u32 = 40;

/// An import in progress: bookmarks first, then passwords, then history.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    source: Source,
    wanted: Wanted,
    done: u32,
}

impl Run {
    fn total(&self) -> u32 {
        Kind::ALL
            .into_iter()
            .filter(|kind| self.wanted.has(*kind))
            .map(|kind| kind.count(&self.source))
            .sum()
    }

    pub fn is_finished(&self) -> bool {
        self.done >= self.total()
    }

    /// How much one tick moves it on.
    pub fn step(&self) -> u32 {
        (self.total() / TICKS).max(1)
    }

    pub fn advance(&mut self, by: u32) {
        self.done = self.done.saturating_add(by).min(self.total());
    }

    /// The share of everything that is done, from 0 to 1.
    pub fn share(&self) -> f32 {
        match self.total() {
            0 => 1.,
            total => self.done as f32 / total as f32,
        }
    }

    /// The kind being taken and how far it is: (kind, done, of).
    fn phase(&self) -> Option<(Kind, u32, u32)> {
        let mut before = 0;
        for kind in Kind::ALL.into_iter().filter(|k| self.wanted.has(*k)) {
            let of = kind.count(&self.source);
            if self.done < before + of {
                return Some((kind, self.done - before, of));
            }
            before += of;
        }
        None
    }

    /// "Importing passwords: 61 of 96".
    pub fn text(&self) -> String {
        match self.phase() {
            Some((kind, done, of)) => format!(
                "Importing {}: {} of {}",
                kind.noun(),
                thousands(done),
                thousands(of)
            ),
            None => "Importing".into(),
        }
    }

    fn report(&self) -> Report {
        let wanted = |kind| self.wanted.has(kind).then(|| kind.count(&self.source));
        let failures = if self.wanted.passwords {
            self.source.unreadable.clone()
        } else {
            Vec::new()
        };
        Report {
            bookmarks: wanted(Kind::Bookmarks),
            passwords: wanted(Kind::Passwords).map(|n| n - failures.len() as u32),
            history: wanted(Kind::History),
            failures,
        }
    }
}

/// What an import took. A kind that was not asked for is `None`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub bookmarks: Option<u32>,
    pub passwords: Option<u32>,
    pub history: Option<u32>,
    pub failures: Vec<Unreadable>,
}

impl Report {
    /// "Imported 214 bookmarks, 95 passwords and 12,480 pages of history".
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(n) = self.bookmarks {
            parts.push(counted(n, "bookmark", "bookmarks"));
        }
        if let Some(n) = self.passwords {
            parts.push(counted(n, "password", "passwords"));
        }
        if let Some(n) = self.history {
            let page = if n == 1 { "page" } else { "pages" };
            parts.push(format!("{} {page} of history", thousands(n)));
        }
        let last = parts.pop();
        let list = match (parts.is_empty(), last) {
            (true, Some(last)) => last,
            (false, Some(last)) => format!("{} and {last}", parts.join(", ")),
            (_, None) => "nothing".into(),
        };
        format!("Imported {list}")
    }

    /// What went wrong: one line for each password when few, else one line.
    pub fn problems(&self) -> Vec<String> {
        match self.failures.as_slice() {
            [] => Vec::new(),
            [one] => vec![format!("1 password couldn't be read: {}", one.text())],
            many => {
                let mut lines = vec![format!(
                    "{} couldn't be read:",
                    counted(many.len() as u32, "password", "passwords")
                )];
                lines.extend(many.iter().map(Unreadable::text));
                lines
            }
        }
    }
}

/// Where the import on the settings page stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    Choosing,
    Running(Run),
    Done(Report),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// The row of the browsers that is chosen.
    pub chosen: usize,
    pub wanted: Wanted,
    pub stage: Stage,
}

impl Default for Import {
    fn default() -> Import {
        Import {
            chosen: 0,
            wanted: Wanted {
                bookmarks: true,
                passwords: true,
                history: true,
            },
            stage: Stage::Choosing,
        }
    }
}

impl Import {
    pub fn is_running(&self) -> bool {
        matches!(self.stage, Stage::Running(_))
    }

    pub fn choose(&mut self, source: usize) {
        if !self.is_running() {
            self.chosen = source;
        }
    }

    pub fn toggle(&mut self, kind: Kind) {
        if !self.is_running() {
            self.wanted.toggle(kind);
        }
    }

    /// Whether "Import" has anything to do.
    pub fn can_start(&self, sources: &[Source]) -> bool {
        !self.is_running()
            && sources.get(self.chosen).is_some()
            && Kind::ALL.into_iter().any(|kind| self.wanted.has(kind))
    }

    /// Starts taking what is ticked from the chosen browser.
    pub fn start(&mut self, sources: &[Source]) -> bool {
        if !self.can_start(sources) {
            return false;
        }
        let run = Run {
            source: sources[self.chosen].clone(),
            wanted: self.wanted,
            done: 0,
        };
        self.stage = Stage::Running(run);
        true
    }

    /// One tick of the run; `false` when nothing runs any more.
    pub fn tick(&mut self) -> bool {
        let Stage::Running(run) = &mut self.stage else {
            return false;
        };
        run.advance(run.step());
        if run.is_finished() {
            self.stage = Stage::Done(run.report());
            return false;
        }
        true
    }

    /// Moves a run on by `by` steps at once, as many ticks would.
    pub fn skip(&mut self, by: u32) {
        if let Stage::Running(run) = &mut self.stage {
            run.advance(by);
            if run.is_finished() {
                self.stage = Stage::Done(run.report());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chrome() -> Source {
        Source {
            name: "Chrome (Olena)".into(),
            bookmarks: 214,
            passwords: 96,
            history: 12480,
            unreadable: vec![Unreadable::new("photo-club.example", "has no user name")],
        }
    }

    fn edge() -> Source {
        Source {
            name: "Microsoft Edge".into(),
            bookmarks: 1,
            passwords: 0,
            history: 1,
            unreadable: Vec::new(),
        }
    }

    fn run_to_end(import: &mut Import) -> usize {
        let mut ticks = 0;
        while import.tick() {
            ticks += 1;
        }
        ticks
    }

    #[test]
    fn the_rows_say_how_much_there_is_to_take() {
        let source = chrome();
        assert_eq!(Kind::Bookmarks.row_label(&source), "Bookmarks (214)");
        assert_eq!(Kind::Passwords.row_label(&source), "Passwords (96)");
        assert_eq!(Kind::History.row_label(&source), "History (12,480 pages)");
        assert_eq!(Kind::History.row_label(&edge()), "History (1 page)");
    }

    #[test]
    fn a_run_goes_through_bookmarks_passwords_and_history_and_says_where_it_is() {
        let sources = [chrome()];
        let mut import = Import::default();
        assert!(import.start(&sources));
        import.skip(10);
        let Stage::Running(run) = &import.stage else {
            panic!("it runs");
        };
        assert_eq!(run.text(), "Importing bookmarks: 10 of 214");
        import.skip(214 - 10 + 61);
        let Stage::Running(run) = &import.stage else {
            panic!("it runs");
        };
        assert_eq!(run.text(), "Importing passwords: 61 of 96");
        import.skip(35);
        let Stage::Running(run) = &import.stage else {
            panic!("it runs");
        };
        assert_eq!(run.text(), "Importing history: 0 of 12,480");
        assert!(run.share() > 0.02 && run.share() < 0.03);
    }

    #[test]
    fn a_run_ends_with_what_it_took_and_what_it_could_not() {
        let sources = [chrome()];
        let mut import = Import::default();
        import.start(&sources);
        assert!(run_to_end(&mut import) >= 30);
        let Stage::Done(report) = &import.stage else {
            panic!("it is done");
        };
        assert_eq!(
            report.summary(),
            "Imported 214 bookmarks, 95 passwords and 12,480 pages of history"
        );
        assert_eq!(
            report.problems(),
            ["1 password couldn't be read: photo-club.example has no user name"]
        );
        assert!(!import.is_running());
    }

    #[test]
    fn only_what_is_ticked_is_taken() {
        let sources = [chrome()];
        let mut import = Import::default();
        import.toggle(Kind::Passwords);
        import.toggle(Kind::History);
        import.start(&sources);
        run_to_end(&mut import);
        let Stage::Done(report) = &import.stage else {
            panic!("it is done");
        };
        assert_eq!(report.summary(), "Imported 214 bookmarks");
        assert!(report.problems().is_empty());
    }

    #[test]
    fn nothing_ticked_or_no_browser_is_nothing_to_start() {
        let mut import = Import::default();
        assert!(!import.start(&[]));
        for kind in Kind::ALL {
            import.toggle(kind);
        }
        assert!(!import.can_start(&[chrome()]));
        assert!(!import.start(&[chrome()]));
        assert_eq!(import.stage, Stage::Choosing);
    }

    #[test]
    fn the_choice_is_locked_while_it_runs() {
        let sources = [chrome(), edge()];
        let mut import = Import::default();
        import.start(&sources);
        import.choose(1);
        import.toggle(Kind::History);
        assert_eq!(import.chosen, 0);
        assert!(import.wanted.history);
        assert!(!import.start(&sources), "no second run");
    }

    #[test]
    fn one_of_each_is_said_in_the_singular() {
        let sources = [edge()];
        let mut import = Import::default();
        import.start(&sources);
        run_to_end(&mut import);
        let Stage::Done(report) = &import.stage else {
            panic!("it is done");
        };
        assert_eq!(
            report.summary(),
            "Imported 1 bookmark, 0 passwords and 1 page of history"
        );
    }

    #[test]
    fn several_unreadable_passwords_are_listed() {
        let report = Report {
            bookmarks: None,
            passwords: Some(90),
            history: None,
            failures: vec![
                Unreadable::new("a.example", "has no user name"),
                Unreadable::new("b.example", "has no password"),
            ],
        };
        assert_eq!(report.summary(), "Imported 90 passwords");
        assert_eq!(
            report.problems(),
            [
                "2 passwords couldn't be read:",
                "a.example has no user name",
                "b.example has no password"
            ]
        );
        let nothing = Report {
            bookmarks: None,
            passwords: None,
            history: None,
            failures: Vec::new(),
        };
        assert_eq!(nothing.summary(), "Imported nothing");
    }

    #[test]
    fn a_run_with_nothing_in_it_is_at_its_end() {
        let sources = [Source {
            name: "Empty".into(),
            bookmarks: 0,
            passwords: 0,
            history: 0,
            unreadable: Vec::new(),
        }];
        let mut import = Import::default();
        import.start(&sources);
        let Stage::Running(run) = &import.stage else {
            panic!("it starts");
        };
        assert!(run.is_finished());
        assert_eq!(run.share(), 1.);
        assert_eq!(run.text(), "Importing");
        assert!(!import.tick());
        assert!(matches!(import.stage, Stage::Done(_)));
    }
}
