//! A page that the engine draws wrong, reported by the one who saw it (AC47):
//! a new issue of the repository on GitHub, filled with the address of the
//! page. Nothing is sent by the browser: the person sends it there.

use super::settings::percent_encode;
use super::tabs::host;
use crate::config::REPOSITORY_ADDRESS;

/// The form of the repository the report fills in. It puts the label
/// `broken-page` on the issue: a label in the address itself works only for
/// those with rights on the repository, and GitHub answers anyone else with
/// "404 Not Found".
pub const FORM: &str = "broken-page.yml";

/// The address of a new issue about `page`.
pub fn issue_address(page: &str) -> String {
    let title = format!("Broken page: {}", host(page));
    format!(
        "{REPOSITORY_ADDRESS}/issues/new?template={FORM}&title={}&address={}",
        percent_encode(&title),
        percent_encode(page)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORM_TEXT: &str = include_str!("../../.github/ISSUE_TEMPLATE/broken-page.yml");

    #[test]
    fn the_issue_names_the_page_and_fills_the_address_of_the_form() {
        let address = issue_address("https://old-forum.example/swap?item=7&lang=en");
        assert!(address.starts_with(&format!(
            "{REPOSITORY_ADDRESS}/issues/new?template=broken-page.yml&"
        )));
        assert!(!address.contains("labels="));
        assert!(address.contains("title=Broken%20page%3A%20old-forum.example"));
        // The address of the page is written whole, its own `&` and `=`
        // encoded, so it cannot spill into the other fields of the issue.
        assert!(
            address.ends_with(
                "&address=https%3A%2F%2Fold-forum.example%2Fswap%3Fitem%3D7%26lang%3Den"
            )
        );
        assert_eq!(address.matches('&').count(), 2);
    }

    #[test]
    fn the_form_has_the_field_the_browser_fills_and_gives_the_label() {
        assert!(FORM_TEXT.contains("    - type: input\n      id: address\n"));
        assert!(FORM_TEXT.contains("labels: ['broken-page']"));
        assert!(FORM_TEXT.contains("title: 'Broken page: '"));
    }
}
