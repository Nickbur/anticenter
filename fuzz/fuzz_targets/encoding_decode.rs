//! Fuzz target: the decoders of the Encoding Standard
//! (`anticenter_encoding::Decoder`).
//!
//! The first byte picks one of the forty encodings, the second where the input
//! is cut in two; the rest is the input. Invariants: the input decoded at once
//! and in two pieces, as the network may bring it, gives the same code units;
//! they are well-formed UTF-16, never a lone surrogate; a decoder keeps its
//! encoding unless a byte order mark replaces it with UTF-8 or UTF-16.

#![no_main]

use anticenter_encoding::{Decoder, Encoding};
use libfuzzer_sys::fuzz_target;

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

fuzz_target!(|data: &[u8]| {
    let [pick, cut, input @ ..] = data else {
        return;
    };
    let encoding = Encoding::for_label(NAMES[usize::from(*pick) % NAMES.len()].as_bytes()).unwrap();
    let cut = usize::from(*cut) % (input.len() + 1);

    let mut at_once = Vec::new();
    let mut whole = Decoder::new(encoding);
    whole.decode(input, true, &mut at_once);

    let mut in_two = Vec::new();
    let mut pieces = Decoder::new(encoding);
    pieces.decode(&input[..cut], false, &mut in_two);
    pieces.decode(&input[cut..], true, &mut in_two);

    assert_eq!(at_once, in_two);
    assert!(String::from_utf16(&at_once).is_ok(), "a lone surrogate");
    let used = whole.encoding();
    assert_eq!(used, pieces.encoding());
    assert!(used == encoding || Encoding::for_bom(input).is_some_and(|(bom, _)| bom == used));
});
