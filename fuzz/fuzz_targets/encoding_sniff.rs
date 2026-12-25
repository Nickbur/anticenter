//! Fuzz target: the encoding sniffing algorithm
//! (`anticenter_html::sniff_encoding`) over the first bytes of a document.
//!
//! Invariants: a byte order mark makes the encoding certain, anything else
//! tentative; a `<meta>` never declares UTF-16 or x-user-defined, so only an
//! XML declaration in UTF-16 names UTF-16 without a mark; nothing after the
//! first 1024 bytes changes the result.

#![no_main]

use anticenter_encoding::Encoding;
use anticenter_html::{Confidence, sniff_encoding};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let (encoding, confidence) = sniff_encoding(data, Encoding::Windows1252);
    let bom = Encoding::for_bom(data);
    assert_eq!(confidence == Confidence::Certain, bom.is_some());
    if bom.is_none() {
        assert_ne!(encoding, Encoding::XUserDefined);
        if matches!(encoding, Encoding::Utf16Be | Encoding::Utf16Le) {
            assert!(matches!(
                data,
                [0x3C, 0x00, 0x3F, 0x00, 0x78, 0x00, ..] | [0x00, 0x3C, 0x00, 0x3F, 0x00, 0x78, ..]
            ));
        }
    }
    let head = &data[..data.len().min(1024)];
    assert_eq!(
        sniff_encoding(head, Encoding::Windows1252),
        (encoding, confidence)
    );
});
