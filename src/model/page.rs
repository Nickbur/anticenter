//! What a tab shows.

use super::own::OwnPage;
use super::site::Permission;

/// A page the browser cannot show instead of the site.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    NotFound,
    Offline,
    NotEncrypted,
    Certificate,
    /// The site is on the lists of dangerous ones.
    Dangerous,
}

impl Trouble {
    /// The connection is unsafe, as opposed to a site that is just missing.
    pub fn is_unsafe(self) -> bool {
        matches!(
            self,
            Trouble::NotEncrypted | Trouble::Certificate | Trouble::Dangerous
        )
    }

    /// The site answered, safely or not. A site that can't be found, or a
    /// computer that is offline, made no connection and had nothing blocked
    /// (AC50).
    pub fn reached(self) -> bool {
        !matches!(self, Trouble::NotFound | Trouble::Offline)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    NewTab,
    Loading,
    /// A picture of the page from the demo, by its asset path.
    Picture(&'static str),
    /// The engine is not written: the sheet says so.
    NoPicture,
    Trouble(Trouble),
    /// A page of the browser itself.
    Own(OwnPage),
}

/// A link on the picture of a page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub address: &'static str,
    /// Left, top, width and height, in the pixels of the picture.
    pub place: [f32; 4],
}

/// The links of a picture. Only the demo has pictures.
pub fn links_on(picture: &str) -> &'static [Link] {
    #[cfg(debug_assertions)]
    return crate::demo::links_on(picture);
    #[cfg(not(debug_assertions))]
    {
        let _ = picture;
        &[]
    }
}

/// The words on the page of `address`, for find in page. Only the demo has
/// pages that show any.
pub fn text_of(address: &str) -> &'static str {
    #[cfg(debug_assertions)]
    return crate::demo::page_text(address);
    #[cfg(not(debug_assertions))]
    {
        let _ = address;
        ""
    }
}

/// What the page at `address` asks for once it is open. Only the demo has
/// pages that ask.
pub fn request_of(address: &str) -> Option<Permission> {
    #[cfg(debug_assertions)]
    return crate::demo::request_of(address);
    #[cfg(not(debug_assertions))]
    {
        let _ = address;
        None
    }
}

/// The page an address leads to. Only the demo knows pictures and trouble.
pub fn page_for(address: &str) -> Page {
    if let Some(page) = OwnPage::from_address(address) {
        return Page::Own(page);
    }
    #[cfg(debug_assertions)]
    if let Some(page) = crate::demo::page_for(address) {
        return page;
    }
    #[cfg(not(debug_assertions))]
    let _ = address;
    Page::NoPicture
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_broken_connection_is_unsafe() {
        assert!(Trouble::NotEncrypted.is_unsafe());
        assert!(Trouble::Certificate.is_unsafe());
        assert!(Trouble::Dangerous.is_unsafe());
        assert!(!Trouble::NotFound.is_unsafe());
        assert!(!Trouble::Offline.is_unsafe());
    }

    #[test]
    fn a_missing_site_and_no_network_reach_nothing_and_a_broken_connection_does() {
        assert!(!Trouble::NotFound.reached());
        assert!(!Trouble::Offline.reached());
        assert!(Trouble::NotEncrypted.reached());
        assert!(Trouble::Certificate.reached());
        assert!(Trouble::Dangerous.reached());
    }

    #[test]
    fn the_address_of_a_page_of_the_browser_leads_to_it() {
        assert_eq!(
            page_for("anticenter://downloads"),
            Page::Own(OwnPage::Downloads)
        );
    }

    #[test]
    fn an_unknown_address_has_no_picture() {
        assert_eq!(page_for("https://unknown.example/"), Page::NoPicture);
    }

    #[test]
    fn only_the_demo_pages_have_words() {
        assert!(text_of(crate::demo::NIGHT_SKY).contains("Elnath"));
        assert_eq!(text_of("https://unknown.example/"), "");
    }
}
