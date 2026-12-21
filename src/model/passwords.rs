//! The passwords and passkeys the browser keeps.

use super::tabs::host;
use jiff::civil::Date;

/// How many dots stand for a hidden password: its length is not shown.
pub const DOTS: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Login {
    pub id: u64,
    /// The host the password is for: "telescope-shop.example".
    pub site: String,
    pub user: String,
    pub password: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passkey {
    pub id: u64,
    pub site: String,
    pub user: String,
    pub created: Date,
}

/// What a login is made of before it is saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub site: String,
    pub user: String,
    pub password: String,
}

/// What is missing from a draft, as the words under the fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub site: Option<&'static str>,
    pub user: Option<&'static str>,
    pub password: Option<&'static str>,
}

impl Missing {
    pub fn none(&self) -> bool {
        self.site.is_none() && self.user.is_none() && self.password.is_none()
    }
}

impl Draft {
    pub fn of(login: &Login) -> Draft {
        Draft {
            site: login.site.clone(),
            user: login.user.clone(),
            password: login.password.clone(),
        }
    }

    pub fn missing(&self) -> Missing {
        let empty = |text: &str| text.trim().is_empty();
        Missing {
            site: empty(&self.site).then_some("Enter the site"),
            user: empty(&self.user).then_some("Enter the user name"),
            password: self.password.is_empty().then_some("Enter the password"),
        }
    }
}

/// "https://www.Telescope-Shop.example/login" is the site "telescope-shop.example".
pub fn site_of(typed: &str) -> String {
    host(typed.trim()).to_lowercase()
}

#[derive(Clone, Debug, Default)]
pub struct Passwords {
    logins: Vec<Login>,
    passkeys: Vec<Passkey>,
    next_id: u64,
}

impl Passwords {
    pub fn new(logins: Vec<Draft>, passkeys: Vec<(&str, &str, Date)>) -> Passwords {
        let mut store = Passwords::default();
        for draft in logins {
            store.add(draft);
        }
        for (site, user, created) in passkeys {
            let id = store.take_id();
            store.passkeys.push(Passkey {
                id,
                site: site.into(),
                user: user.into(),
                created,
            });
        }
        store
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn is_empty(&self) -> bool {
        self.logins.is_empty() && self.passkeys.is_empty()
    }

    pub fn login(&self, id: u64) -> Option<&Login> {
        self.logins.iter().find(|login| login.id == id)
    }

    /// Saves a draft that has nothing missing; the site is kept as its host.
    pub fn add(&mut self, draft: Draft) -> u64 {
        let id = self.take_id();
        self.logins.push(Login {
            id,
            site: site_of(&draft.site),
            user: draft.user.trim().to_string(),
            password: draft.password,
        });
        id
    }

    /// Changes a login in place; `false` when it is gone.
    pub fn update(&mut self, id: u64, draft: Draft) -> bool {
        let Some(login) = self.logins.iter_mut().find(|login| login.id == id) else {
            return false;
        };
        login.site = site_of(&draft.site);
        login.user = draft.user.trim().to_string();
        login.password = draft.password;
        true
    }

    pub fn remove(&mut self, id: u64) {
        self.logins.retain(|login| login.id != id);
    }

    pub fn remove_passkey(&mut self, id: u64) {
        self.passkeys.retain(|passkey| passkey.id != id);
    }

    /// The logins whose site or user name has every word of `query`, by site.
    pub fn logins(&self, query: &str) -> Vec<&Login> {
        let mut found: Vec<&Login> = self
            .logins
            .iter()
            .filter(|login| says_all(query, &login.site, &login.user))
            .collect();
        found.sort_by_key(|login| (login.site.clone(), login.user.to_lowercase()));
        found
    }

    pub fn passkeys(&self, query: &str) -> Vec<&Passkey> {
        let mut found: Vec<&Passkey> = self
            .passkeys
            .iter()
            .filter(|passkey| says_all(query, &passkey.site, &passkey.user))
            .collect();
        found.sort_by_key(|passkey| (passkey.site.clone(), passkey.user.to_lowercase()));
        found
    }
}

fn says_all(query: &str, site: &str, user: &str) -> bool {
    let site = site.to_lowercase();
    let user = user.to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| site.contains(word) || user.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    fn draft(site: &str, user: &str, password: &str) -> Draft {
        Draft {
            site: site.into(),
            user: user.into(),
            password: password.into(),
        }
    }

    fn store() -> Passwords {
        Passwords::new(
            vec![
                draft("trains.example", "olena_m", "t-1-a"),
                draft("astro-club.example", "olena.marchuk", "t-2-b"),
                draft(
                    "kitchen-notes.example",
                    "olena.marchuk@example.com",
                    "t-3-c",
                ),
            ],
            vec![
                ("trains.example", "olena_m", date(2026, 8, 21)),
                ("astro-club.example", "olena.marchuk", date(2026, 10, 4)),
            ],
        )
    }

    fn sites(logins: &[&Login]) -> Vec<String> {
        logins.iter().map(|login| login.site.clone()).collect()
    }

    #[test]
    fn logins_are_listed_by_site() {
        let store = store();
        assert_eq!(
            sites(&store.logins("")),
            [
                "astro-club.example",
                "kitchen-notes.example",
                "trains.example"
            ]
        );
        assert!(!store.is_empty());
        assert!(Passwords::default().is_empty());
    }

    #[test]
    fn the_search_looks_at_the_site_and_the_user_name_for_both_lists() {
        let store = store();
        assert_eq!(sites(&store.logins("KITCHEN")), ["kitchen-notes.example"]);
        assert_eq!(store.logins("marchuk").len(), 2);
        assert_eq!(store.logins("marchuk astro").len(), 1);
        assert!(store.logins("tomato").is_empty());
        assert_eq!(store.passkeys("trains").len(), 1);
        assert_eq!(store.passkeys("").len(), 2);
        assert_eq!(store.passkeys("")[0].site, "astro-club.example");
        assert!(store.passkeys("kitchen").is_empty());
    }

    #[test]
    fn a_site_is_kept_as_its_host_in_lower_case() {
        assert_eq!(
            site_of(" https://www.Telescope-Shop.example/login "),
            "telescope-shop.example"
        );
        assert_eq!(site_of("telescope-shop.example"), "telescope-shop.example");
        let mut store = Passwords::default();
        let id = store.add(draft("https://Harbor-Photos.example/in", " olena ", "x"));
        let login = store.login(id).unwrap();
        assert_eq!(login.site, "harbor-photos.example");
        assert_eq!(login.user, "olena");
    }

    #[test]
    fn what_is_missing_is_named_field_by_field() {
        let empty = Draft::default().missing();
        assert_eq!(empty.site, Some("Enter the site"));
        assert_eq!(empty.user, Some("Enter the user name"));
        assert_eq!(empty.password, Some("Enter the password"));
        assert!(!empty.none());
        let spaces = draft("  ", "olena", "pass").missing();
        assert_eq!(spaces.site, Some("Enter the site"));
        assert_eq!(spaces.user, None);
        assert!(draft("a.example", "olena", "pass").missing().none());
    }

    #[test]
    fn a_login_is_changed_in_place_and_a_missing_one_is_refused() {
        let mut store = store();
        let id = store.logins("trains")[0].id;
        assert!(store.update(id, draft("trains.example", "olena", "new-one")));
        let login = store.login(id).unwrap();
        assert_eq!(
            (login.user.as_str(), login.password.as_str()),
            ("olena", "new-one")
        );
        assert_eq!(Draft::of(login).password, "new-one");
        assert!(!store.update(999, Draft::default()));
    }

    #[test]
    fn a_login_and_a_passkey_are_removed_by_id() {
        let mut store = store();
        let login = store.logins("trains")[0].id;
        let passkey = store.passkeys("trains")[0].id;
        store.remove(login);
        store.remove_passkey(passkey);
        assert!(store.logins("trains").is_empty());
        assert!(store.passkeys("trains").is_empty());
        assert_eq!(store.logins("").len(), 2);
        store.remove(999);
        store.remove_passkey(999);
        assert_eq!(store.logins("").len(), 2);
    }
}
