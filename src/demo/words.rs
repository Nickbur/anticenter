//! The words on the two pictured pages, for find in page.

use super::{HARBOR_DOCS, NIGHT_SKY};

/// The words of the two pictured pages, as the pictures show them.
const NIGHT_SKY_TEXT: &str = "Night Sky Notes. Observing from a balcony in Lviv. \
Looking away from the center of the galaxy. Olena Marchuk, 18 December 2026. \
In December the winter stars rise early, and with them a quiet corner of the sky that few people look at on purpose. \
Between the horns of Taurus and the feet of Auriga lies the galactic anticenter: the direction exactly opposite the middle of the Milky Way. \
Elnath. galactic anticenter. Aldebaran. Taurus and Auriga around nine in the evening, drawn by hand. \
There is nothing to see at the point itself. That is the appeal. The star nearest to it, Elnath, marks the tip of one horn, \
and beyond it the disc of the galaxy thins out into the dark between galaxies. \
How to find it. Start at Orion's belt and follow it up to the right until you reach Aldebaran, the orange eye of the bull. \
From there the horns point the way. Elnath is at the end of the upper one; the anticenter is a finger's width further, toward Auriga. \
Binoculars help. A few degrees to the south sits the Crab Nebula, a faint grey patch left by a star that Chinese astronomers watched explode in 1054. \
What to bring. A warm coat, a chair that lets you lean back and twenty minutes for your eyes to get used to the dark. The rest is patience.";

const HARBOR_DOCS_TEXT: &str = "Harbor docs. Guides. Reference. Changelog. \
Getting started. Install. First ledger. Berths. Tides. Working with data. Restore points. Exports. Queries. Reference. Commands. Settings. \
Your first ledger. A ledger records which ship lies at which berth and when it leaves. \
This page takes one from an empty folder to the first entry. \
Create it. Choose the folder the ledger should live in and start it there. The file is plain text, so you can keep it in git. \
harbor new north-quay. cd north-quay. harbor add \"Mariana\" --berth 4 --until 2026-12-24. \
Check the berths. The list shows who is where today. Berths without a ship stay out of it. \
Berth. Ship. Until. 2. Chaika. 22 Dec. 4. Mariana. 24 Dec. 7. Old Tom. 2 Jan. \
Undo a mistake. Every change makes a restore point. Go back to the one before with a single command; \
nothing is deleted, the later entries become a branch of their own. harbor restore --last. \
Next. Berths explains how to name and group them. Tides adds the water level to the list, so a ship with a deep draught doesn't get a shallow place.";

/// The words on the page of a site the demo has a picture for.
pub fn page_text(address: &str) -> &'static str {
    let wanted = address.trim_end_matches('/');
    if wanted == NIGHT_SKY.trim_end_matches('/') {
        NIGHT_SKY_TEXT
    } else if wanted == HARBOR_DOCS.trim_end_matches('/') {
        HARBOR_DOCS_TEXT
    } else {
        ""
    }
}

#[cfg(test)]
mod tests {
    use super::page_text;
    use crate::demo::{NIGHT_SKY, WPT};

    #[test]
    fn the_two_pictured_pages_have_words_and_the_others_have_none() {
        assert!(page_text(NIGHT_SKY).contains("Elnath"));
        assert!(page_text("https://docs.harbor.example/first-ledger/").contains("berth"));
        assert_eq!(page_text(WPT), "");
    }
}
