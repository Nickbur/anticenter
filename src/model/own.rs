//! The pages of the browser itself, which open in a tab like any site.

use super::sections::Section;

const SCHEME: &str = "anticenter://";
const SETTINGS: &str = "anticenter://settings";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnPage {
    History,
    Downloads,
    Passwords,
    Settings(Section),
}

impl OwnPage {
    pub const ALL: [OwnPage; 15] = [
        OwnPage::History,
        OwnPage::Downloads,
        OwnPage::Passwords,
        OwnPage::Settings(Section::General),
        OwnPage::Settings(Section::Search),
        OwnPage::Settings(Section::Tabs),
        OwnPage::Settings(Section::Blocking),
        OwnPage::Settings(Section::Privacy),
        OwnPage::Settings(Section::Sites),
        OwnPage::Settings(Section::Passwords),
        OwnPage::Settings(Section::Import),
        OwnPage::Settings(Section::Sync),
        OwnPage::Settings(Section::Appearance),
        OwnPage::Settings(Section::Downloads),
        OwnPage::Settings(Section::About),
    ];

    pub fn address(self) -> &'static str {
        match self {
            OwnPage::History => "anticenter://history",
            OwnPage::Downloads => "anticenter://downloads",
            OwnPage::Passwords => "anticenter://passwords",
            OwnPage::Settings(Section::General) => "anticenter://settings/general",
            OwnPage::Settings(Section::Search) => "anticenter://settings/search",
            OwnPage::Settings(Section::Tabs) => "anticenter://settings/tabs",
            OwnPage::Settings(Section::Blocking) => "anticenter://settings/blocking",
            OwnPage::Settings(Section::Privacy) => "anticenter://settings/privacy",
            OwnPage::Settings(Section::Sites) => "anticenter://settings/sites",
            OwnPage::Settings(Section::Passwords) => "anticenter://settings/passwords",
            OwnPage::Settings(Section::Import) => "anticenter://settings/import",
            OwnPage::Settings(Section::Sync) => "anticenter://settings/sync",
            OwnPage::Settings(Section::Appearance) => "anticenter://settings/appearance",
            OwnPage::Settings(Section::Downloads) => "anticenter://settings/downloads",
            OwnPage::Settings(Section::About) => "anticenter://settings/about",
        }
    }

    /// Whether both are the same page of the browser; the sections of the
    /// settings are one page.
    pub fn same_page(self, other: OwnPage) -> bool {
        match (self, other) {
            (OwnPage::Settings(_), OwnPage::Settings(_)) => true,
            _ => self == other,
        }
    }

    /// The title of the tab and the heading of the page.
    pub fn title(self) -> &'static str {
        match self {
            OwnPage::History => "History",
            OwnPage::Downloads => "Downloads",
            OwnPage::Passwords => "Passwords",
            OwnPage::Settings(_) => "Settings",
        }
    }

    /// The page an address stands for, written in any case and with a slash at
    /// its end or without.
    pub fn from_address(address: &str) -> Option<OwnPage> {
        let address = address.trim().trim_end_matches('/').to_lowercase();
        if address == SETTINGS {
            return Some(OwnPage::Settings(Section::General));
        }
        if let Some(slug) = address.strip_prefix("anticenter://settings/") {
            return Section::from_slug(slug).map(OwnPage::Settings);
        }
        OwnPage::ALL
            .into_iter()
            .find(|page| page.address() == address)
    }

    /// Whether `address` is on the browser's own scheme, known page or not.
    pub fn is_own_address(address: &str) -> bool {
        address
            .trim()
            .get(..SCHEME.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(SCHEME))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_is_found_by_its_address_in_any_writing() {
        for page in OwnPage::ALL {
            assert_eq!(OwnPage::from_address(page.address()), Some(page));
        }
        assert_eq!(
            OwnPage::from_address(" Anticenter://History/ "),
            Some(OwnPage::History)
        );
        assert_eq!(OwnPage::from_address("anticenter://nowhere"), None);
        assert_eq!(OwnPage::from_address("https://history.example/"), None);
    }

    #[test]
    fn the_scheme_is_known_even_for_a_page_that_does_not_exist() {
        assert!(OwnPage::is_own_address("anticenter://nowhere"));
        assert!(OwnPage::is_own_address("ANTICENTER://history"));
        assert!(!OwnPage::is_own_address("https://anticenter.example/"));
        assert!(!OwnPage::is_own_address("anti"));
    }

    #[test]
    fn a_title_is_a_word_of_the_address() {
        for page in OwnPage::ALL {
            let address = page.address();
            let title = page.title().to_lowercase();
            assert!(address.contains(&title), "{address}");
        }
    }

    #[test]
    fn the_settings_open_at_a_section_or_at_the_first() {
        assert_eq!(
            OwnPage::from_address("anticenter://settings"),
            Some(OwnPage::Settings(Section::General))
        );
        assert_eq!(
            OwnPage::from_address("Anticenter://Settings/Sync/"),
            Some(OwnPage::Settings(Section::Sync))
        );
        assert_eq!(OwnPage::from_address("anticenter://settings/nowhere"), None);
        for section in Section::ALL {
            let page = OwnPage::Settings(section);
            assert!(page.address().ends_with(section.slug()));
        }
    }

    #[test]
    fn the_sections_of_the_settings_are_one_page_and_the_others_are_not() {
        let general = OwnPage::Settings(Section::General);
        assert!(general.same_page(OwnPage::Settings(Section::About)));
        assert!(!general.same_page(OwnPage::History));
        assert!(OwnPage::History.same_page(OwnPage::History));
    }
}
