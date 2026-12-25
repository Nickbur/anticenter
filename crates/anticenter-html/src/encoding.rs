//! Determining the character encoding of a document from its first bytes
//! (HTML Standard, 13.2.3.2): a byte order mark, or a `<meta>` declaration that
//! a quick scan of the first 1024 bytes finds before any parsing.

use alloc::vec::Vec;
use anticenter_encoding::Encoding;

/// How sure the parser is of the encoding it decodes with. A tentative one
/// gives way to a `<meta>` the parser finds later (13.2.3.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confidence {
    Tentative,
    Certain,
}

/// The bytes the prescan looks at: declarations belong in the first 1024
/// bytes, and the standard encourages scanning no further.
const PRESCAN_LENGTH: usize = 1024;

/// The encoding sniffing algorithm for the bytes of a document available so
/// far, with `default` as the encoding when nothing names one: a byte order
/// mark is certain, a declaration the prescan finds is tentative.
pub fn sniff_encoding(bytes: &[u8], default: Encoding) -> (Encoding, Confidence) {
    if let Some((encoding, _)) = Encoding::for_bom(bytes) {
        return (encoding, Confidence::Certain);
    }
    (prescan(bytes).unwrap_or(default), Confidence::Tentative)
}

/// Prescan a byte stream to determine its encoding, ending after the first
/// 1024 bytes: when the bytes run out before a declaration, an XML
/// declaration at the very start may still name one.
fn prescan(bytes: &[u8]) -> Option<Encoding> {
    let bytes = &bytes[..bytes.len().min(PRESCAN_LENGTH)];
    Prescan { bytes, at: 0 }
        .scan()
        .or_else(|| xml_encoding(bytes))
}

fn is_space(byte: u8) -> bool {
    matches!(byte, 0x09 | 0x0A | 0x0C | 0x0D | 0x20)
}

/// How many bytes come before the first one `stop` accepts; `None` when no
/// byte does.
fn until(bytes: &[u8], stop: impl Fn(u8) -> bool) -> Option<usize> {
    bytes.iter().position(|&byte| stop(byte))
}

/// Where `needle` first occurs in `bytes`, ASCII letters in any case.
fn find(bytes: &[u8], needle: &[u8]) -> Option<usize> {
    bytes
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

/// An attribute the prescan read: its name and value, with ASCII letters in
/// lowercase.
struct Attribute {
    name: Vec<u8>,
    value: Vec<u8>,
}

/// The position of the prescan in its bytes. Each step returns `None` when
/// the bytes run out, which ends the prescan without an encoding.
struct Prescan<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Prescan<'_> {
    fn byte(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn rest(&self) -> &[u8] {
        &self.bytes[self.at..]
    }

    fn scan(&mut self) -> Option<Encoding> {
        if self
            .bytes
            .starts_with(&[0x3C, 0x00, 0x3F, 0x00, 0x78, 0x00])
        {
            return Some(Encoding::Utf16Le);
        }
        if self
            .bytes
            .starts_with(&[0x00, 0x3C, 0x00, 0x3F, 0x00, 0x78])
        {
            return Some(Encoding::Utf16Be);
        }
        loop {
            let rest = self.rest();
            match rest {
                [] => return None,
                [b'<', b'!', b'-', b'-', ..] => {
                    // The `>` of the first `-->`, whose dashes may be those
                    // of the `<!--` itself.
                    self.at += 2 + find(&rest[2..], b"-->")? + 2;
                }
                [b'<', m, e, t, a, after, ..]
                    if [*m, *e, *t, *a].eq_ignore_ascii_case(b"meta")
                        && (is_space(*after) || *after == b'/') =>
                {
                    self.at += 5;
                    if let Some(encoding) = self.meta()? {
                        return Some(encoding);
                    }
                }
                [b'<', b'/', letter, ..] | [b'<', letter, ..] if letter.is_ascii_alphabetic() => {
                    self.at += until(rest, |byte| is_space(byte) || byte == b'>')?;
                    while self.attribute()?.is_some() {}
                }
                [b'<', b'!' | b'/' | b'?', ..] => self.at += until(rest, |byte| byte == b'>')?,
                _ => {}
            }
            self.at += 1;
        }
    }

    /// The attributes of a `<meta>` and whether they declare an encoding:
    /// `charset`, or `content` together with `http-equiv="content-type"`.
    fn meta(&mut self) -> Option<Option<Encoding>> {
        let mut names: Vec<Vec<u8>> = Vec::new();
        let mut got_pragma = false;
        let mut need_pragma = None;
        // `None` before a declaration, `Some(None)` for one that names no
        // encoding.
        let mut charset: Option<Option<Encoding>> = None;
        while let Some(attribute) = self.attribute()? {
            if names.contains(&attribute.name) {
                continue;
            }
            match attribute.name.as_slice() {
                b"http-equiv" => got_pragma |= attribute.value == b"content-type",
                b"content" => {
                    if let (Some(encoding), None) = (encoding_in_content(&attribute.value), charset)
                    {
                        charset = Some(Some(encoding));
                        need_pragma = Some(true);
                    }
                }
                b"charset" => {
                    charset = Some(Encoding::for_label(&attribute.value));
                    need_pragma = Some(false);
                }
                _ => {}
            }
            names.push(attribute.name);
        }
        let encoding = match (need_pragma, charset) {
            (Some(true), _) if !got_pragma => return Some(None),
            (Some(_), Some(Some(encoding))) => encoding,
            _ => return Some(None),
        };
        Some(Some(match encoding {
            Encoding::Utf16Be | Encoding::Utf16Le => Encoding::Utf8,
            Encoding::XUserDefined => Encoding::Windows1252,
            encoding => encoding,
        }))
    }

    /// Get an attribute: the next attribute of a tag, or `Some(None)` at the
    /// `>` that ends it.
    fn attribute(&mut self) -> Option<Option<Attribute>> {
        if self.skip(|byte| is_space(byte) || byte == b'/')? == b'>' {
            return Some(None);
        }
        let mut attribute = Attribute {
            name: Vec::new(),
            value: Vec::new(),
        };
        loop {
            match self.byte()? {
                b'=' if !attribute.name.is_empty() => {
                    self.at += 1;
                    return self.value(attribute).map(Some);
                }
                byte if is_space(byte) => break,
                b'/' | b'>' => return Some(Some(attribute)),
                byte => attribute.name.push(byte.to_ascii_lowercase()),
            }
            self.at += 1;
        }
        if self.skip(is_space)? != b'=' {
            return Some(Some(attribute));
        }
        self.at += 1;
        self.value(attribute).map(Some)
    }

    /// Moves past the bytes `skipped` accepts; the byte after them, or `None`
    /// when the bytes run out first.
    fn skip(&mut self, skipped: impl Fn(u8) -> bool) -> Option<u8> {
        loop {
            let byte = self.byte()?;
            if !skipped(byte) {
                return Some(byte);
            }
            self.at += 1;
        }
    }

    fn value(&mut self, mut attribute: Attribute) -> Option<Attribute> {
        match self.skip(is_space)? {
            quote @ (b'"' | b'\'') => loop {
                self.at += 1;
                match self.byte()? {
                    byte if byte == quote => {
                        self.at += 1;
                        return Some(attribute);
                    }
                    byte => attribute.value.push(byte.to_ascii_lowercase()),
                }
            },
            b'>' => return Some(attribute),
            byte => {
                attribute.value.push(byte.to_ascii_lowercase());
                self.at += 1;
            }
        }
        loop {
            match self.byte()? {
                byte if is_space(byte) || byte == b'>' => return Some(attribute),
                byte => attribute.value.push(byte.to_ascii_lowercase()),
            }
            self.at += 1;
        }
    }
}

/// The algorithm for extracting a character encoding from a meta element
/// (HTML Standard, 2.5.3): the `charset=` inside a `content` value such as
/// `text/html; charset=utf-8`.
pub(crate) fn encoding_in_content(content: &[u8]) -> Option<Encoding> {
    let mut at = 0;
    loop {
        at += find(&content[at..], b"charset")? + b"charset".len();
        let after = content[at..].trim_ascii_start();
        let Some(value) = after.strip_prefix(b"=") else {
            at = content.len() - after.len();
            continue;
        };
        let value = value.trim_ascii_start();
        return match value {
            [quote @ (b'"' | b'\''), rest @ ..] => {
                let end = rest.iter().position(|byte| byte == quote)?;
                Encoding::for_label(&rest[..end])
            }
            [] => None,
            _ => {
                let end =
                    until(value, |byte| is_space(byte) || byte == b';').unwrap_or(value.len());
                Encoding::for_label(&value[..end])
            }
        };
    }
}

/// Get an XML encoding: the `encoding` of an XML declaration that opens the
/// bytes, `<?xml version="1.0" encoding="windows-1251"?>`.
fn xml_encoding(bytes: &[u8]) -> Option<Encoding> {
    if !bytes.starts_with(b"<?xml") {
        return None;
    }
    let end = until(bytes, |byte| byte == b'>')?;
    let at = find(&bytes[..end], b"encoding")? + b"encoding".len();
    let rest = skip_controls(&bytes[at..]);
    let rest = skip_controls(rest.strip_prefix(b"=")?);
    // The `=` came before the `>` that ends the declaration, so bytes follow.
    let (&quote, rest) = rest.split_first().expect("the > of the declaration");
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let label = &rest[..until(rest, |byte| byte == quote)?];
    if label.iter().any(|&byte| byte <= 0x20) {
        return None;
    }
    match Encoding::for_label(label)? {
        Encoding::Utf16Be | Encoding::Utf16Le => Some(Encoding::Utf8),
        encoding => Some(encoding),
    }
}

/// The bytes after any ASCII space or control character at their start.
fn skip_controls(bytes: &[u8]) -> &[u8] {
    let start = until(bytes, |byte| byte > 0x20).unwrap_or(bytes.len());
    &bytes[start..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_byte_order_mark_is_certain_and_a_declaration_tentative() {
        assert_eq!(
            sniff_encoding(b"\xFF\xFE<\0", Encoding::Windows1252),
            (Encoding::Utf16Le, Confidence::Certain)
        );
        assert_eq!(
            sniff_encoding(b"<meta charset=koi8-u>", Encoding::Windows1252),
            (Encoding::Koi8U, Confidence::Tentative)
        );
        assert_eq!(
            sniff_encoding(b"<p>", Encoding::Windows1251),
            (Encoding::Windows1251, Confidence::Tentative)
        );
    }

    #[test]
    fn an_xml_declaration_in_utf_16_names_its_byte_order() {
        assert_eq!(prescan(b"<\0?\0x\0m\0l\0"), Some(Encoding::Utf16Le));
        assert_eq!(prescan(b"\0<\0?\0x\0m\0l"), Some(Encoding::Utf16Be));
    }

    #[test]
    fn the_first_of_two_alike_attributes_counts() {
        assert_eq!(
            prescan(b"<meta charset=\"koi8-r\" charset=\"utf-8\">"),
            Some(Encoding::Koi8R)
        );
    }

    #[test]
    fn a_meta_may_not_declare_utf_16_or_x_user_defined() {
        assert_eq!(prescan(b"<meta charset=utf-16le>"), Some(Encoding::Utf8));
        assert_eq!(
            prescan(b"<meta charset='x-user-defined'>"),
            Some(Encoding::Windows1252)
        );
    }

    #[test]
    fn an_empty_charset_declares_nothing_and_the_scan_goes_on() {
        assert_eq!(
            prescan(b"<meta charset=><meta charset=koi8-u>"),
            Some(Encoding::Koi8U)
        );
    }

    #[test]
    fn the_scan_finds_nothing_where_the_bytes_run_out_inside_a_tag() {
        for bytes in [
            &b"<p a="[..],
            b"<p a",
            b"<meta chars",
            b"<meta charset ",
            b"<meta charset=\"utf-8",
            b"<meta charset=utf-8",
            b"<!-- <meta charset=utf-8>",
            b"</p",
        ] {
            assert_eq!(prescan(bytes), None, "{}", String::from_utf8_lossy(bytes));
        }
    }

    #[test]
    fn content_names_its_charset_after_the_word_and_an_equals_sign() {
        let meta = |content: &str| {
            let tag = format!("<meta http-equiv=Content-Type content=\"{content}\">");
            prescan(tag.as_bytes())
        };
        assert_eq!(meta("charset; charset = ibm866"), Some(Encoding::Ibm866));
        assert_eq!(meta("text/html; charset="), None);
        assert_eq!(meta("text/html; charset='gbk"), None);
        assert_eq!(meta("text/html; CHARSET=big5;x"), Some(Encoding::Big5));
        assert_eq!(
            encoding_in_content(b"Charset=EUC-KR"),
            Some(Encoding::EucKr)
        );
    }

    #[test]
    fn an_xml_declaration_names_an_encoding_when_no_meta_does() {
        let cases: [(&[u8], Option<Encoding>); 9] = [
            (
                b"<?xml version=\"1.0\" encoding=\"windows-1251\"?><p>",
                Some(Encoding::Windows1251),
            ),
            (b"<?xml encoding = 'UTF-16'?>", Some(Encoding::Utf8)),
            (b"<?xml version=\"1.0\"?>", None),
            (b"<?xml encoding=\"utf-8\"", None),
            (b"<?xml encoding utf-8>", None),
            (b"<?xml encoding=utf-8>", None),
            (b"<?xml encoding=\"utf-8>", None),
            (b"<?xml encoding=\"utf 8\">", None),
            (b"<?xml encoding=\"utf-7\">", None),
        ];
        for (bytes, encoding) in cases {
            assert_eq!(
                prescan(bytes),
                encoding,
                "{}",
                String::from_utf8_lossy(bytes)
            );
        }
    }
}
