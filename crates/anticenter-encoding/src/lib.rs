//! The encodings of the engine, as the WHATWG Encoding Standard defines them
//! (spec 3.1, stage 1): the forty encodings a browser supports and no other,
//! the labels that name them, the byte order marks that override them, and
//! the [`Decoder`] of each.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod decoder;
mod indexes;
mod labels;

pub use decoder::Decoder;
use labels::LABELS;

/// An encoding of the Encoding Standard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Ibm866,
    Iso8859_2,
    Iso8859_3,
    Iso8859_4,
    Iso8859_5,
    Iso8859_6,
    Iso8859_7,
    Iso8859_8,
    Iso8859_8I,
    Iso8859_10,
    Iso8859_13,
    Iso8859_14,
    Iso8859_15,
    Iso8859_16,
    Koi8R,
    Koi8U,
    Macintosh,
    Windows874,
    Windows1250,
    Windows1251,
    Windows1252,
    Windows1253,
    Windows1254,
    Windows1255,
    Windows1256,
    Windows1257,
    Windows1258,
    XMacCyrillic,
    Gbk,
    Gb18030,
    Big5,
    EucJp,
    Iso2022Jp,
    ShiftJis,
    EucKr,
    Replacement,
    Utf16Be,
    Utf16Le,
    XUserDefined,
}

/// The names of the encodings, in the order of [`Encoding`].
const NAMES: [&str; 40] = [
    "UTF-8",
    "IBM866",
    "ISO-8859-2",
    "ISO-8859-3",
    "ISO-8859-4",
    "ISO-8859-5",
    "ISO-8859-6",
    "ISO-8859-7",
    "ISO-8859-8",
    "ISO-8859-8-I",
    "ISO-8859-10",
    "ISO-8859-13",
    "ISO-8859-14",
    "ISO-8859-15",
    "ISO-8859-16",
    "KOI8-R",
    "KOI8-U",
    "macintosh",
    "windows-874",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "windows-1258",
    "x-mac-cyrillic",
    "GBK",
    "gb18030",
    "Big5",
    "EUC-JP",
    "ISO-2022-JP",
    "Shift_JIS",
    "EUC-KR",
    "replacement",
    "UTF-16BE",
    "UTF-16LE",
    "x-user-defined",
];

impl Encoding {
    /// The name the standard gives the encoding, as `document.characterSet`
    /// returns it.
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// Get an encoding: the encoding a label names, with ASCII whitespace
    /// around it and the case of its letters ignored. Bytes, since labels
    /// come from headers and from bytes not yet decoded.
    pub fn for_label(label: &[u8]) -> Option<Encoding> {
        let label = label.trim_ascii_start();
        let label = label.trim_ascii_end();
        LABELS
            .binary_search_by(|(known, _)| {
                known.bytes().cmp(label.iter().map(u8::to_ascii_lowercase))
            })
            .ok()
            .map(|at| LABELS[at].1)
    }

    /// BOM sniff: the encoding the first bytes of a resource name by a byte
    /// order mark, which wins over any label, and the length of that mark.
    pub fn for_bom(bytes: &[u8]) -> Option<(Encoding, usize)> {
        match bytes {
            [0xEF, 0xBB, 0xBF, ..] => Some((Encoding::Utf8, 3)),
            [0xFE, 0xFF, ..] => Some((Encoding::Utf16Be, 2)),
            [0xFF, 0xFE, ..] => Some((Encoding::Utf16Le, 2)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_label_names_its_encoding_and_every_name_is_a_label() {
        let mut named = Vec::new();
        for (label, encoding) in LABELS {
            assert_eq!(
                Encoding::for_label(label.as_bytes()),
                Some(encoding),
                "{label}"
            );
            assert_eq!(
                Encoding::for_label(encoding.name().as_bytes()),
                Some(encoding)
            );
            if !named.contains(&encoding) {
                named.push(encoding);
            }
        }
        assert_eq!(named.len(), NAMES.len());
        assert!(LABELS.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }

    #[test]
    fn a_label_ignores_case_and_the_whitespace_around_it() {
        assert_eq!(
            Encoding::for_label(b" \tISO8859-2\n\x0C\r"),
            Some(Encoding::Iso8859_2)
        );
        assert_eq!(Encoding::for_label(b"Latin1"), Some(Encoding::Windows1252));
        assert_eq!(Encoding::for_label(b"UTF-16"), Some(Encoding::Utf16Le));
        assert_eq!(Encoding::for_label(b"utf 8"), None);
        assert_eq!(Encoding::for_label(b"utf-7"), None);
        assert_eq!(Encoding::for_label(b""), None);
        assert_eq!(Encoding::Windows1251.name(), "windows-1251");
    }

    #[test]
    fn a_byte_order_mark_names_utf_8_or_utf_16() {
        assert_eq!(
            Encoding::for_bom(&[0xEF, 0xBB, 0xBF, b'<']),
            Some((Encoding::Utf8, 3))
        );
        assert_eq!(
            Encoding::for_bom(b"\xFE\xFF\0<"),
            Some((Encoding::Utf16Be, 2))
        );
        assert_eq!(
            Encoding::for_bom(b"\xFF\xFE<\0"),
            Some((Encoding::Utf16Le, 2))
        );
        assert_eq!(Encoding::for_bom(&[0xEF, 0xBB]), None);
        assert_eq!(Encoding::for_bom(b"<p>"), None);
    }
}
