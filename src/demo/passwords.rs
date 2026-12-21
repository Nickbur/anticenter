//! What her browser keeps for signing in: eleven passwords and three
//! passkeys. The passwords are the kind a person or a generator makes up and
//! belong to no real service.

use crate::model::passwords::{Draft, Passwords};
use jiff::civil::date;

const OLENA: &str = "olena.marchuk@example.com";

/// (site, user name, password)
const LOGINS: [(&str, &str, &str); 11] = [
    ("telescope-shop.example", OLENA, "Kestrel-47-lamp"),
    ("harbor-photos.example", "olena_m", "q7Vn-2Lfa-Rt9x"),
    ("docs.harbor.example", OLENA, "north-quay-0412"),
    (
        "kitchen-notes.example",
        "olena.marchuk",
        "Borscht&Pears2026",
    ),
    ("astro-club.example", "elnath_watcher", "w3Gp-Zk81-mBdc"),
    ("trains.example", OLENA, "lviv7:15-kyiv"),
    ("fix-it-yourself.example", "olena_m", "hinge-hinge-hinge-9"),
    ("night-sky.example", OLENA, "Tp5r!Cc0uLq2"),
    ("old-forum.example", "elnath_watcher", "swap-my-newtonian"),
    ("photo-club.example", "olena.marchuk", "Yb4-mnE7-hq3S"),
    ("weather.example", OLENA, "rain-in-Lviv-31"),
];

pub(super) fn passwords() -> Passwords {
    Passwords::new(
        LOGINS
            .iter()
            .map(|(site, user, password)| Draft {
                site: (*site).into(),
                user: (*user).into(),
                password: (*password).into(),
            })
            .collect(),
        vec![
            ("harbor-photos.example", OLENA, date(2026, 10, 4)),
            ("docs.harbor.example", "olena_m", date(2026, 11, 12)),
            ("trains.example", OLENA, date(2026, 8, 21)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn she_keeps_eleven_passwords_and_three_passkeys() {
        let store = passwords();
        assert_eq!(store.logins("").len(), 11);
        assert_eq!(store.passkeys("").len(), 3);
    }

    #[test]
    fn every_site_is_a_made_up_one_and_no_password_is_empty() {
        let store = passwords();
        for login in store.logins("") {
            assert!(login.site.ends_with(".example"), "{}", login.site);
            assert!(login.password.len() >= 12, "{}", login.site);
        }
        for passkey in store.passkeys("") {
            assert!(passkey.site.ends_with(".example"));
        }
    }
}
