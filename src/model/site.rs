//! What each site may do, what the owner set for it and what it keeps on this
//! computer (AC39).

use super::downloads::size_text;
use std::collections::BTreeMap;

/// Cookies and other data one site stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteData {
    pub cookies: u32,
    pub bytes: u64,
}

impl SiteData {
    /// "3 cookies and 412 KB of data".
    pub fn text(self) -> String {
        let plural = if self.cookies == 1 { "" } else { "s" };
        let size = size_text(self.bytes);
        format!("{} cookie{plural} and {size} of data", self.cookies)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Permission {
    Camera,
    Microphone,
    Location,
    Notifications,
    PopUps,
    Autoplay,
}

impl Permission {
    pub const ALL: [Permission; 6] = [
        Permission::Camera,
        Permission::Microphone,
        Permission::Location,
        Permission::Notifications,
        Permission::PopUps,
        Permission::Autoplay,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Permission::Camera => "Camera",
            Permission::Microphone => "Microphone",
            Permission::Location => "Location",
            Permission::Notifications => "Notifications",
            Permission::PopUps => "Pop-up windows",
            Permission::Autoplay => "Video and sound that start by themselves",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Permission::Camera => "camera",
            Permission::Microphone => "microphone",
            Permission::Location => "location",
            Permission::Notifications => "notifications",
            Permission::PopUps => "pop-ups",
            Permission::Autoplay => "autoplay",
        }
    }

    /// "wants to know your location"; a site cannot ask for the last two.
    pub fn request(self) -> &'static str {
        match self {
            Permission::Camera => "wants to use your camera",
            Permission::Microphone => "wants to use your microphone",
            Permission::Location => "wants to know your location",
            Permission::Notifications => "wants to send you notifications",
            Permission::PopUps => "wants to open windows",
            Permission::Autoplay => "wants to play sound",
        }
    }

    /// What can be chosen for it.
    pub fn answers(self) -> &'static [Answer] {
        match self {
            Permission::PopUps | Permission::Autoplay => &[Answer::Allow, Answer::Block],
            _ => &[Answer::Ask, Answer::Allow, Answer::Block],
        }
    }

    /// What a new profile answers every site.
    fn usual(self) -> Answer {
        match self {
            Permission::PopUps | Permission::Autoplay => Answer::Block,
            _ => Answer::Ask,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Ask,
    Allow,
    Block,
}

impl Answer {
    pub fn label(self) -> &'static str {
        match self {
            Answer::Ask => "Ask",
            Answer::Allow => "Allow",
            Answer::Block => "Block",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Answer::Ask => "ask",
            Answer::Allow => "allow",
            Answer::Block => "block",
        }
    }

    /// "Camera allowed", after the name of a permission.
    fn done(self) -> &'static str {
        match self {
            Answer::Ask => "asks",
            Answer::Allow => "allowed",
            Answer::Block => "blocked",
        }
    }
}

/// What one site has of its own; the rest is as for all sites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Site {
    data: Option<SiteData>,
    answers: BTreeMap<Permission, Answer>,
    zoom: Option<u16>,
    /// Its tabs are never put to sleep.
    awake: bool,
}

#[derive(Clone, Debug)]
pub struct Sites {
    list: BTreeMap<String, Site>,
    /// What every site without an answer of its own gets.
    answers: BTreeMap<Permission, Answer>,
}

impl Default for Sites {
    fn default() -> Sites {
        Sites {
            list: BTreeMap::new(),
            answers: Permission::ALL.map(|p| (p, p.usual())).into(),
        }
    }
}

impl Sites {
    pub fn from_data(data: Vec<(&str, SiteData)>) -> Sites {
        let mut sites = Sites::default();
        for (host, data) in data {
            sites.change(host, |site| site.data = Some(data));
        }
        sites
    }

    /// The sites that have something of their own, in alphabetical order.
    pub fn hosts(&self) -> Vec<&str> {
        self.list.keys().map(String::as_str).collect()
    }

    /// A site with nothing of its own left is dropped from the list.
    fn change(&mut self, host: &str, change: impl FnOnce(&mut Site)) {
        let mut site = self.list.remove(host).unwrap_or_default();
        change(&mut site);
        if site != Site::default() {
            self.list.insert(host.to_string(), site);
        }
    }

    pub fn data(&self, host: &str) -> Option<SiteData> {
        self.list.get(host)?.data
    }

    /// Deletes what every site stored.
    pub fn clear_all(&mut self) {
        for host in self.list.keys().cloned().collect::<Vec<_>>() {
            self.clear(&host);
        }
    }

    /// Deletes what `host` stored and says how much that was; `None` when it
    /// had stored nothing.
    pub fn clear(&mut self, host: &str) -> Option<SiteData> {
        let data = self.data(host);
        self.change(host, |site| site.data = None);
        data
    }

    pub fn usual_answer(&self, permission: Permission) -> Answer {
        self.answers[&permission]
    }

    pub fn set_usual_answer(&mut self, permission: Permission, answer: Answer) {
        self.answers.insert(permission, answer);
    }

    pub fn answer(&self, host: &str, permission: Permission) -> Answer {
        let own = self.list.get(host);
        let own = own.and_then(|site| site.answers.get(&permission));
        own.copied().unwrap_or(self.usual_answer(permission))
    }

    /// The answer for all sites is not kept as one of the site's own.
    pub fn set_answer(&mut self, host: &str, permission: Permission, answer: Answer) {
        let usual = self.usual_answer(permission);
        self.change(host, |site| {
            if answer == usual {
                site.answers.remove(&permission);
            } else {
                site.answers.insert(permission, answer);
            }
        });
    }

    pub fn zoom(&self, host: &str) -> Option<u16> {
        self.list.get(host)?.zoom
    }

    pub fn set_zoom(&mut self, host: &str, zoom: Option<u16>) {
        self.change(host, |site| site.zoom = zoom);
    }

    pub fn is_awake(&self, host: &str) -> bool {
        self.list.get(host).is_some_and(|site| site.awake)
    }

    pub fn set_awake(&mut self, host: &str, awake: bool) {
        self.change(host, |site| site.awake = awake);
    }

    pub fn forget(&mut self, host: &str) {
        self.list.remove(host);
    }

    /// "Camera allowed", "Zoom 125%", "Never sleeps": what the site has of its
    /// own besides its data.
    pub fn own_rules(&self, host: &str) -> Vec<String> {
        let Some(site) = self.list.get(host) else {
            return Vec::new();
        };
        let answers = site.answers.iter();
        let mut rules: Vec<String> = answers
            .map(|(permission, answer)| format!("{} {}", permission.label(), answer.done()))
            .collect();
        rules.extend(site.zoom.map(|zoom| format!("Zoom {zoom}%")));
        rules.extend(site.awake.then(|| "Never sleeps".to_string()));
        rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOST: &str = "night-sky.example";
    const STORED: SiteData = SiteData {
        cookies: 3,
        bytes: 412 * 1024,
    };

    #[test]
    fn clearing_a_site_reports_and_forgets_what_it_stored() {
        let mut sites = Sites::from_data(vec![(HOST, STORED)]);
        assert_eq!(sites.data(HOST), Some(STORED));
        let cleared = sites.clear(HOST).unwrap();
        assert_eq!(cleared.text(), "3 cookies and 412 KB of data");
        assert_eq!(sites.clear(HOST), None);
        assert_eq!(sites.clear("other.example"), None);
        assert!(sites.hosts().is_empty(), "nothing of its own is left");
    }

    #[test]
    fn one_cookie_is_not_plural() {
        let one = SiteData {
            cookies: 1,
            bytes: 900,
        };
        assert_eq!(one.text(), "1 cookie and 900 B of data");
    }

    #[test]
    fn clearing_everything_forgets_the_data_and_keeps_the_rules() {
        let mut sites = Sites::from_data(vec![("a.example", STORED), ("b.example", STORED)]);
        sites.set_awake("b.example", true);
        sites.clear_all();
        assert_eq!(sites.hosts(), ["b.example"]);
        assert_eq!(sites.data("b.example"), None);
        assert!(sites.is_awake("b.example"));
    }

    #[test]
    fn a_site_gets_the_answer_for_all_until_it_has_its_own() {
        let mut sites = Sites::default();
        assert_eq!(sites.answer(HOST, Permission::Camera), Answer::Ask);
        assert_eq!(sites.answer(HOST, Permission::PopUps), Answer::Block);
        sites.set_usual_answer(Permission::Camera, Answer::Block);
        assert_eq!(sites.answer(HOST, Permission::Camera), Answer::Block);
        sites.set_answer(HOST, Permission::Camera, Answer::Allow);
        assert_eq!(sites.answer(HOST, Permission::Camera), Answer::Allow);
        assert_eq!(
            sites.answer("other.example", Permission::Camera),
            Answer::Block
        );
        sites.set_answer(HOST, Permission::Camera, Answer::Block);
        assert!(sites.hosts().is_empty(), "the usual answer is not its own");
    }

    #[test]
    fn the_rules_of_a_site_are_said_in_words() {
        let mut sites = Sites::default();
        assert!(sites.own_rules(HOST).is_empty());
        sites.set_answer(HOST, Permission::Location, Answer::Allow);
        sites.set_answer(HOST, Permission::Camera, Answer::Block);
        sites.set_answer(HOST, Permission::PopUps, Answer::Allow);
        sites.set_zoom(HOST, Some(125));
        sites.set_awake(HOST, true);
        assert_eq!(
            sites.own_rules(HOST),
            [
                "Camera blocked",
                "Location allowed",
                "Pop-up windows allowed",
                "Zoom 125%",
                "Never sleeps"
            ]
        );
        assert_eq!(sites.zoom(HOST), Some(125));
        sites.forget(HOST);
        assert!(sites.own_rules(HOST).is_empty() && sites.zoom(HOST).is_none());
    }

    #[test]
    fn only_what_a_site_can_ask_for_has_three_answers() {
        for permission in Permission::ALL {
            let asks = permission.usual() == Answer::Ask;
            assert_eq!(permission.answers().contains(&Answer::Ask), asks);
            assert!(permission.request().starts_with("wants to "));
        }
        let ids: std::collections::HashSet<_> = Permission::ALL.map(Permission::id).into();
        assert_eq!(ids.len(), 6);
    }
}
