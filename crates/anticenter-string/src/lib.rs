//! The string of the engine (spec 3.1, AC53), which the DOM and JavaScript
//! share: a sequence of UTF-16 code units as JS defines it, lone surrogates
//! included, which a Rust `String` can't hold. Lengths and positions count
//! code units, as the DOM and JS do.
//!
//! A string whose units are all at most U+00FF keeps one byte for each (tag
//! names, and most text in Latin script), the others keep two. Strings are
//! immutable and hold no handles, so the collector never traces them: a clone
//! shares the buffer by reference count, which is how a DOM string and a JS
//! string will be one and the same.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[derive(Clone)]
pub struct Str(Units);

#[derive(Clone)]
enum Units {
    /// Every unit at most U+00FF, one byte each.
    Narrow(Rc<[u8]>),
    Wide(Rc<[u16]>),
}

impl Str {
    /// The string of `units`, in one byte each when they all fit.
    pub fn from_units(units: &[u16]) -> Str {
        match units.iter().map(|&unit| u8::try_from(unit)).collect() {
            Ok(bytes) => Str(Units::Narrow(bytes)),
            Err(_) => Str(Units::Wide(units.into())),
        }
    }

    /// The length in UTF-16 code units: a character beyond U+FFFF counts 2.
    pub fn len(&self) -> usize {
        match &self.0 {
            Units::Narrow(bytes) => bytes.len(),
            Units::Wide(units) => units.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The code unit at `at`, as `charCodeAt()` gives it.
    pub fn unit(&self, at: usize) -> u16 {
        match &self.0 {
            Units::Narrow(bytes) => u16::from(bytes[at]),
            Units::Wide(units) => units[at],
        }
    }

    pub fn units(&self) -> impl Iterator<Item = u16> + '_ {
        (0..self.len()).map(|at| self.unit(at))
    }

    /// Whether the string keeps one byte for each unit.
    pub fn is_narrow(&self) -> bool {
        matches!(self.0, Units::Narrow(_))
    }

    /// Whether the string is `text`, unit for unit.
    pub fn eq_str(&self, text: &str) -> bool {
        self.units().eq(text.encode_utf16())
    }

    /// The string as Rust text: a lone surrogate becomes U+FFFD, the
    /// replacement character.
    pub fn to_string_lossy(&self) -> String {
        char::decode_utf16(self.units())
            .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    }
}

impl From<&str> for Str {
    fn from(text: &str) -> Str {
        let units: Vec<u16> = text.encode_utf16().collect();
        Str::from_units(&units)
    }
}

impl PartialEq for Str {
    fn eq(&self, other: &Str) -> bool {
        self.len() == other.len() && self.units().eq(other.units())
    }
}

impl Eq for Str {}

impl fmt::Debug for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.to_string_lossy())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latin_text_keeps_a_byte_a_unit_and_other_text_two() {
        let latin = Str::from("Café Lviv");
        assert!(latin.is_narrow());
        assert_eq!(latin.len(), 9);
        let cyrillic = Str::from("Львів");
        assert!(!cyrillic.is_narrow());
        assert_eq!(cyrillic.len(), 5);
        assert_eq!(cyrillic.unit(0), 0x041B);
        assert_eq!(latin.unit(3), 0xE9);
    }

    #[test]
    fn a_character_beyond_the_basic_plane_is_two_units() {
        // U+10348, the Gothic letter hwair.
        let gothic = Str::from("a\u{10348}");
        assert_eq!(gothic.len(), 3);
        assert_eq!(gothic.units().collect::<Vec<_>>(), [0x61, 0xD800, 0xDF48]);
        assert_eq!(gothic.to_string_lossy(), "a\u{10348}");
    }

    #[test]
    fn a_lone_surrogate_is_kept_and_shown_as_the_replacement_character() {
        let half = Str::from_units(&[0x68, 0xD83D]);
        assert_eq!(half.len(), 2);
        assert_eq!(half.unit(1), 0xD83D);
        assert_eq!(half.to_string_lossy(), "h\u{FFFD}");
        assert!(
            !half.eq_str("h\u{FFFD}"),
            "the surrogate is not the replacement"
        );
        assert_eq!(format!("{half:?}"), "\"h\u{FFFD}\"");
    }

    #[test]
    fn strings_compare_unit_for_unit() {
        let div = Str::from("div");
        assert!(div.eq_str("div"));
        assert!(!div.eq_str("dl"));
        assert!(!div.eq_str("dim"));
        assert_eq!(div, Str::from_units(&[0x64, 0x69, 0x76]));
        assert_ne!(div, Str::from("divs"));
        assert_ne!(div, Str::from("dim"));
        assert_ne!(Str::from("ё"), Str::from("е"));
    }

    #[test]
    fn the_empty_string_is_empty() {
        let empty = Str::from("");
        assert!(empty.is_empty() && empty.is_narrow());
        assert!(!Str::from("a").is_empty());
    }

    #[test]
    fn a_clone_shares_the_buffer() {
        let text = Str::from("Львів");
        let copy = text.clone();
        let (Units::Wide(a), Units::Wide(b)) = (&text.0, &copy.0) else {
            panic!("Cyrillic is wide");
        };
        assert!(Rc::ptr_eq(a, b));
        let narrow = Str::from("Lviv");
        let (Units::Narrow(a), Units::Narrow(b)) = (&narrow.0, &narrow.clone().0) else {
            panic!("Latin is narrow");
        };
        assert!(Rc::ptr_eq(a, b));
    }
}
