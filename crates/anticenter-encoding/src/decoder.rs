//! The decoders of the Encoding Standard, which turn bytes into the UTF-16 code
//! units the engine's strings hold. A decoder takes its bytes in pieces, as the
//! network brings them, and gives the same text however they are cut; a byte it
//! cannot decode becomes U+FFFD (the "replacement" error mode).

use crate::Encoding;
use crate::indexes::{
    BIG5, EUC_KR, GB18030, GB18030_RANGES, IBM866, ISO_8859_2, ISO_8859_3, ISO_8859_4, ISO_8859_5,
    ISO_8859_6, ISO_8859_7, ISO_8859_8, ISO_8859_10, ISO_8859_13, ISO_8859_14, ISO_8859_15,
    ISO_8859_16, JIS0208, JIS0212, KOI8_R, KOI8_U, MACINTOSH, WINDOWS_874, WINDOWS_1250,
    WINDOWS_1251, WINDOWS_1252, WINDOWS_1253, WINDOWS_1254, WINDOWS_1255, WINDOWS_1256,
    WINDOWS_1257, WINDOWS_1258, X_MAC_CYRILLIC,
};
use alloc::vec::Vec;

const REPLACEMENT: u32 = 0xFFFD;

/// What a step of a decoder did with its byte.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Continue,
    /// The end of the input left nothing to report.
    Finished,
}

/// The state of an ISO-2022-JP decoder: which set its bytes are in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Iso2022Jp {
    Ascii,
    Roman,
    Katakana,
    LeadingByte,
    TrailingByte,
    EscapeStart,
    Escape,
}

/// The state of each kind of decoder, as the standard names it.
enum State {
    Utf8 {
        code_point: u32,
        seen: u8,
        needed: u8,
        lower: u8,
        upper: u8,
    },
    SingleByte(&'static [u16; 128]),
    XUserDefined,
    Gb18030 {
        first: u8,
        second: u8,
        third: u8,
    },
    Big5 {
        leading: u8,
    },
    EucJp {
        jis0212: bool,
        leading: u8,
    },
    Iso2022Jp {
        state: Iso2022Jp,
        output_state: Iso2022Jp,
        leading: u8,
        output: bool,
    },
    ShiftJis {
        leading: u8,
    },
    EucKr {
        leading: u8,
    },
    Replacement {
        returned: bool,
    },
    Utf16 {
        big_endian: bool,
        leading_byte: Option<u8>,
        leading_surrogate: Option<u16>,
    },
}

impl State {
    fn new(encoding: Encoding) -> State {
        let table = match encoding {
            Encoding::Utf8 => {
                return State::Utf8 {
                    code_point: 0,
                    seen: 0,
                    needed: 0,
                    lower: 0x80,
                    upper: 0xBF,
                };
            }
            Encoding::Gbk | Encoding::Gb18030 => {
                return State::Gb18030 {
                    first: 0,
                    second: 0,
                    third: 0,
                };
            }
            Encoding::Big5 => return State::Big5 { leading: 0 },
            Encoding::EucJp => {
                return State::EucJp {
                    jis0212: false,
                    leading: 0,
                };
            }
            Encoding::Iso2022Jp => {
                return State::Iso2022Jp {
                    state: Iso2022Jp::Ascii,
                    output_state: Iso2022Jp::Ascii,
                    leading: 0,
                    output: false,
                };
            }
            Encoding::ShiftJis => return State::ShiftJis { leading: 0 },
            Encoding::EucKr => return State::EucKr { leading: 0 },
            Encoding::Replacement => return State::Replacement { returned: false },
            Encoding::Utf16Be | Encoding::Utf16Le => {
                return State::Utf16 {
                    big_endian: encoding == Encoding::Utf16Be,
                    leading_byte: None,
                    leading_surrogate: None,
                };
            }
            Encoding::XUserDefined => return State::XUserDefined,
            Encoding::Ibm866 => &IBM866,
            Encoding::Iso8859_2 => &ISO_8859_2,
            Encoding::Iso8859_3 => &ISO_8859_3,
            Encoding::Iso8859_4 => &ISO_8859_4,
            Encoding::Iso8859_5 => &ISO_8859_5,
            Encoding::Iso8859_6 => &ISO_8859_6,
            Encoding::Iso8859_7 => &ISO_8859_7,
            Encoding::Iso8859_8 | Encoding::Iso8859_8I => &ISO_8859_8,
            Encoding::Iso8859_10 => &ISO_8859_10,
            Encoding::Iso8859_13 => &ISO_8859_13,
            Encoding::Iso8859_14 => &ISO_8859_14,
            Encoding::Iso8859_15 => &ISO_8859_15,
            Encoding::Iso8859_16 => &ISO_8859_16,
            Encoding::Koi8R => &KOI8_R,
            Encoding::Koi8U => &KOI8_U,
            Encoding::Macintosh => &MACINTOSH,
            Encoding::Windows874 => &WINDOWS_874,
            Encoding::Windows1250 => &WINDOWS_1250,
            Encoding::Windows1251 => &WINDOWS_1251,
            Encoding::Windows1252 => &WINDOWS_1252,
            Encoding::Windows1253 => &WINDOWS_1253,
            Encoding::Windows1254 => &WINDOWS_1254,
            Encoding::Windows1255 => &WINDOWS_1255,
            Encoding::Windows1256 => &WINDOWS_1256,
            Encoding::Windows1257 => &WINDOWS_1257,
            Encoding::Windows1258 => &WINDOWS_1258,
            Encoding::XMacCyrillic => &X_MAC_CYRILLIC,
        };
        State::SingleByte(table)
    }
}

/// The code point of `pointer` in `index`, if it has one.
fn index(index: &[u16], pointer: usize) -> Option<u32> {
    index
        .get(pointer)
        .filter(|&&code_point| code_point != 0)
        .map(|&code_point| u32::from(code_point))
}

/// The index gb18030 ranges code point of a four-byte gb18030 sequence.
fn gb18030_range(pointer: u32) -> Option<u32> {
    if (39420..189000).contains(&pointer) || pointer > 1_237_575 {
        return None;
    }
    if pointer == 7457 {
        return Some(0xE7C7);
    }
    let at = GB18030_RANGES.partition_point(|&(start, _)| start <= pointer) - 1;
    let (offset, code_point) = GB18030_RANGES[at];
    Some(code_point + pointer - offset)
}

/// The output of a decoder: code points as UTF-16 code units.
struct Output<'a>(&'a mut Vec<u16>);

impl Output<'_> {
    fn push(&mut self, code_point: u32) {
        match u16::try_from(code_point) {
            Ok(unit) => self.0.push(unit),
            Err(_) => {
                let offset = code_point - 0x10000;
                self.0.push(0xD800 | (offset >> 10) as u16);
                self.0.push(0xDC00 | (offset & 0x3FF) as u16);
            }
        }
    }

    fn error(&mut self) {
        self.push(REPLACEMENT);
    }
}

/// Bytes a decoder gives back to its input, read again before the next byte:
/// the last one pushed is the next one read.
struct Restored(Vec<u8>);

impl Restored {
    /// Puts `bytes` back in front of the input, in their order.
    fn restore(&mut self, bytes: &[u8]) {
        self.0.extend(bytes.iter().rev());
    }
}

/// A decoder of one encoding, BOM sniffing included (the standard's decode):
/// a byte order mark at the start chooses the encoding and is dropped.
pub struct Decoder {
    encoding: Encoding,
    state: State,
    /// The first bytes, held until there are enough to sniff a byte order mark;
    /// `None` once it is sniffed.
    head: Option<Vec<u8>>,
}

impl Decoder {
    pub fn new(encoding: Encoding) -> Decoder {
        Decoder {
            encoding,
            state: State::new(encoding),
            head: Some(Vec::new()),
        }
    }

    /// The encoding the decoder decodes with: a byte order mark may have
    /// replaced the one it was made for.
    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// Decodes `bytes` into `out`, the next piece of the input; `last` tells
    /// that no more comes, so a sequence left unfinished is an error.
    pub fn decode(&mut self, bytes: &[u8], last: bool, out: &mut Vec<u16>) {
        let mut output = Output(out);
        let mut restored = Restored(Vec::new());
        let held;
        let bytes = match self.head.take() {
            Some(mut head) => {
                head.extend_from_slice(bytes);
                if head.len() < 3 && !last {
                    self.head = Some(head);
                    return;
                }
                let skip = match Encoding::for_bom(&head) {
                    Some((encoding, length)) => {
                        self.encoding = encoding;
                        self.state = State::new(encoding);
                        length
                    }
                    None => 0,
                };
                head.drain(..skip);
                held = head;
                held.as_slice()
            }
            None => bytes,
        };
        for &byte in bytes {
            restored.restore(&[byte]);
            while let Some(byte) = restored.0.pop() {
                self.step(Some(byte), &mut restored, &mut output);
            }
        }
        if !last {
            return;
        }
        while self.step(None, &mut restored, &mut output) == Step::Continue {
            while let Some(byte) = restored.0.pop() {
                self.step(Some(byte), &mut restored, &mut output);
            }
        }
    }

    /// The handler of the decoder for one byte, or for the end of the input.
    fn step(&mut self, byte: Option<u8>, restored: &mut Restored, out: &mut Output) -> Step {
        match &mut self.state {
            State::Utf8 {
                code_point,
                seen,
                needed,
                lower,
                upper,
            } => {
                let Some(byte) = byte else {
                    if *needed == 0 {
                        return Step::Finished;
                    }
                    *needed = 0;
                    out.error();
                    return Step::Continue;
                };
                if *needed == 0 {
                    match byte {
                        0x00..=0x7F => out.push(u32::from(byte)),
                        0xC2..=0xDF => {
                            *needed = 1;
                            *code_point = u32::from(byte & 0x1F);
                        }
                        0xE0..=0xEF => {
                            if byte == 0xE0 {
                                *lower = 0xA0;
                            }
                            if byte == 0xED {
                                *upper = 0x9F;
                            }
                            *needed = 2;
                            *code_point = u32::from(byte & 0xF);
                        }
                        0xF0..=0xF4 => {
                            if byte == 0xF0 {
                                *lower = 0x90;
                            }
                            if byte == 0xF4 {
                                *upper = 0x8F;
                            }
                            *needed = 3;
                            *code_point = u32::from(byte & 0x7);
                        }
                        _ => out.error(),
                    }
                    return Step::Continue;
                }
                if !(*lower..=*upper).contains(&byte) {
                    (*code_point, *needed, *seen, *lower, *upper) = (0, 0, 0, 0x80, 0xBF);
                    restored.restore(&[byte]);
                    out.error();
                    return Step::Continue;
                }
                (*lower, *upper) = (0x80, 0xBF);
                *code_point = (*code_point << 6) | u32::from(byte & 0x3F);
                *seen += 1;
                if *seen == *needed {
                    out.push(*code_point);
                    (*code_point, *needed, *seen) = (0, 0, 0);
                }
                Step::Continue
            }
            State::SingleByte(table) => {
                let Some(byte) = byte else {
                    return Step::Finished;
                };
                match byte {
                    0x00..=0x7F => out.push(u32::from(byte)),
                    _ => match index(&table[..], usize::from(byte - 0x80)) {
                        Some(code_point) => out.push(code_point),
                        None => out.error(),
                    },
                }
                Step::Continue
            }
            State::XUserDefined => {
                let Some(byte) = byte else {
                    return Step::Finished;
                };
                match byte {
                    0x00..=0x7F => out.push(u32::from(byte)),
                    _ => out.push(0xF780 + u32::from(byte) - 0x80),
                }
                Step::Continue
            }
            State::Gb18030 {
                first,
                second,
                third,
            } => {
                let Some(byte) = byte else {
                    if (*first, *second, *third) == (0, 0, 0) {
                        return Step::Finished;
                    }
                    (*first, *second, *third) = (0, 0, 0);
                    out.error();
                    return Step::Continue;
                };
                if *third != 0 {
                    if !byte.is_ascii_digit() {
                        restored.restore(&[*second, *third, byte]);
                        (*first, *second, *third) = (0, 0, 0);
                        out.error();
                        return Step::Continue;
                    }
                    let pointer = (u32::from(*first) - 0x81) * (10 * 126 * 10)
                        + (u32::from(*second) - 0x30) * (10 * 126)
                        + (u32::from(*third) - 0x81) * 10
                        + u32::from(byte)
                        - 0x30;
                    (*first, *second, *third) = (0, 0, 0);
                    match gb18030_range(pointer) {
                        Some(code_point) => out.push(code_point),
                        None => out.error(),
                    }
                    return Step::Continue;
                }
                if *second != 0 {
                    if (0x81..=0xFE).contains(&byte) {
                        *third = byte;
                        return Step::Continue;
                    }
                    restored.restore(&[*second, byte]);
                    (*first, *second) = (0, 0);
                    out.error();
                    return Step::Continue;
                }
                if *first != 0 {
                    if byte.is_ascii_digit() {
                        *second = byte;
                        return Step::Continue;
                    }
                    let leading = usize::from(*first);
                    *first = 0;
                    let offset = if byte < 0x7F { 0x40 } else { 0x41 };
                    let pointer = matches!(byte, 0x40..=0x7E | 0x80..=0xFE)
                        .then(|| (leading - 0x81) * 190 + usize::from(byte) - offset);
                    return Self::two_bytes(
                        pointer.and_then(|pointer| index(&GB18030, pointer)),
                        byte,
                        restored,
                        out,
                    );
                }
                match byte {
                    0x00..=0x7F => out.push(u32::from(byte)),
                    0x80 => out.push(0x20AC),
                    0x81..=0xFE => *first = byte,
                    _ => out.error(),
                }
                Step::Continue
            }
            State::Big5 { leading } => {
                let Some(byte) = byte else {
                    return Self::end_of_lead(leading, out);
                };
                if *leading != 0 {
                    let lead = usize::from(*leading);
                    *leading = 0;
                    let offset = if byte < 0x7F { 0x40 } else { 0x62 };
                    let pointer = matches!(byte, 0x40..=0x7E | 0xA1..=0xFE)
                        .then(|| (lead - 0x81) * 157 + usize::from(byte) - offset);
                    let pair = match pointer {
                        Some(1133) => Some((0x00CA, 0x0304)),
                        Some(1135) => Some((0x00CA, 0x030C)),
                        Some(1164) => Some((0x00EA, 0x0304)),
                        Some(1166) => Some((0x00EA, 0x030C)),
                        _ => None,
                    };
                    if let Some((first, second)) = pair {
                        out.push(first);
                        out.push(second);
                        return Step::Continue;
                    }
                    let code_point = pointer
                        .and_then(|pointer| BIG5.get(pointer))
                        .filter(|&&code_point| code_point != 0)
                        .copied();
                    return Self::two_bytes(code_point, byte, restored, out);
                }
                match byte {
                    0x00..=0x7F => out.push(u32::from(byte)),
                    0x81..=0xFE => *leading = byte,
                    _ => out.error(),
                }
                Step::Continue
            }
            State::EucJp { jis0212, leading } => {
                let Some(byte) = byte else {
                    return Self::end_of_lead(leading, out);
                };
                if *leading == 0x8E && (0xA1..=0xDF).contains(&byte) {
                    *leading = 0;
                    out.push(0xFF61 - 0xA1 + u32::from(byte));
                    return Step::Continue;
                }
                if *leading == 0x8F && (0xA1..=0xFE).contains(&byte) {
                    *jis0212 = true;
                    *leading = byte;
                    return Step::Continue;
                }
                if *leading != 0 {
                    let lead = usize::from(*leading);
                    *leading = 0;
                    let table: &[u16] = if *jis0212 { &JIS0212 } else { &JIS0208 };
                    let code_point = ((0xA1..=0xFE).contains(&lead)
                        && (0xA1..=0xFE).contains(&byte))
                    .then(|| (lead - 0xA1) * 94 + usize::from(byte) - 0xA1)
                    .and_then(|pointer| index(table, pointer));
                    *jis0212 = false;
                    return Self::two_bytes(code_point, byte, restored, out);
                }
                match byte {
                    0x00..=0x7F => out.push(u32::from(byte)),
                    0x8E | 0x8F | 0xA1..=0xFE => *leading = byte,
                    _ => out.error(),
                }
                Step::Continue
            }
            State::Iso2022Jp {
                state,
                output_state,
                leading,
                output,
            } => Self::iso_2022_jp(state, output_state, leading, output, byte, restored, out),
            State::ShiftJis { leading } => {
                let Some(byte) = byte else {
                    return Self::end_of_lead(leading, out);
                };
                if *leading != 0 {
                    let lead = usize::from(*leading);
                    *leading = 0;
                    let offset = if byte < 0x7F { 0x40 } else { 0x41 };
                    let lead_offset = if lead < 0xA0 { 0x81 } else { 0xC1 };
                    let pointer = matches!(byte, 0x40..=0x7E | 0x80..=0xFC)
                        .then(|| (lead - lead_offset) * 188 + usize::from(byte) - offset);
                    if let Some(pointer @ 8836..=10715) = pointer {
                        // Windows' end-user-defined characters, kept for compatibility.
                        out.push(0xE000 - 8836 + pointer as u32);
                        return Step::Continue;
                    }
                    return Self::two_bytes(
                        pointer.and_then(|pointer| index(&JIS0208, pointer)),
                        byte,
                        restored,
                        out,
                    );
                }
                match byte {
                    0x00..=0x80 => out.push(u32::from(byte)),
                    0xA1..=0xDF => out.push(0xFF61 - 0xA1 + u32::from(byte)),
                    0x81..=0x9F | 0xE0..=0xFC => *leading = byte,
                    _ => out.error(),
                }
                Step::Continue
            }
            State::EucKr { leading } => {
                let Some(byte) = byte else {
                    return Self::end_of_lead(leading, out);
                };
                if *leading != 0 {
                    let lead = usize::from(*leading);
                    *leading = 0;
                    let pointer = (0x41..=0xFE)
                        .contains(&byte)
                        .then(|| (lead - 0x81) * 190 + usize::from(byte) - 0x41);
                    return Self::two_bytes(
                        pointer.and_then(|pointer| index(&EUC_KR, pointer)),
                        byte,
                        restored,
                        out,
                    );
                }
                match byte {
                    0x00..=0x7F => out.push(u32::from(byte)),
                    0x81..=0xFE => *leading = byte,
                    _ => out.error(),
                }
                Step::Continue
            }
            State::Replacement { returned } => {
                // One U+FFFD for the whole input, whatever it holds.
                if byte.is_some() && !*returned {
                    *returned = true;
                    out.error();
                }
                Step::Finished
            }
            State::Utf16 {
                big_endian,
                leading_byte,
                leading_surrogate,
            } => {
                let Some(byte) = byte else {
                    if leading_byte.is_none() && leading_surrogate.is_none() {
                        return Step::Finished;
                    }
                    (*leading_byte, *leading_surrogate) = (None, None);
                    out.error();
                    return Step::Continue;
                };
                let Some(first) = leading_byte.take() else {
                    *leading_byte = Some(byte);
                    return Step::Continue;
                };
                let unit = if *big_endian {
                    u16::from_be_bytes([first, byte])
                } else {
                    u16::from_le_bytes([first, byte])
                };
                if let Some(leading) = leading_surrogate.take() {
                    if (0xDC00..=0xDFFF).contains(&unit) {
                        out.push(
                            0x10000
                                + ((u32::from(leading) - 0xD800) << 10)
                                + (u32::from(unit) - 0xDC00),
                        );
                        return Step::Continue;
                    }
                    let bytes = if *big_endian {
                        unit.to_be_bytes()
                    } else {
                        unit.to_le_bytes()
                    };
                    restored.restore(&bytes);
                    out.error();
                    return Step::Continue;
                }
                match unit {
                    0xD800..=0xDBFF => *leading_surrogate = Some(unit),
                    0xDC00..=0xDFFF => out.error(),
                    _ => out.push(u32::from(unit)),
                }
                Step::Continue
            }
        }
    }

    /// The end of the input after a leading byte of a two-byte encoding.
    fn end_of_lead(leading: &mut u8, out: &mut Output) -> Step {
        if *leading == 0 {
            return Step::Finished;
        }
        *leading = 0;
        out.error();
        Step::Continue
    }

    /// The second byte of a two-byte sequence: its code point, or an error that
    /// gives an ASCII byte back to be read on its own.
    fn two_bytes(
        code_point: Option<u32>,
        byte: u8,
        restored: &mut Restored,
        out: &mut Output,
    ) -> Step {
        match code_point {
            Some(code_point) => out.push(code_point),
            None => {
                if byte.is_ascii() {
                    restored.restore(&[byte]);
                }
                out.error();
            }
        }
        Step::Continue
    }

    /// The ISO-2022-JP decoder: escape sequences switch between ASCII, JIS X
    /// 0201 Roman, halfwidth katakana and the two-byte set of JIS X 0208.
    fn iso_2022_jp(
        state: &mut Iso2022Jp,
        output_state: &mut Iso2022Jp,
        leading: &mut u8,
        output: &mut bool,
        byte: Option<u8>,
        restored: &mut Restored,
        out: &mut Output,
    ) -> Step {
        match *state {
            Iso2022Jp::Ascii | Iso2022Jp::Roman | Iso2022Jp::Katakana | Iso2022Jp::LeadingByte => {
                let Some(byte) = byte else {
                    return Step::Finished;
                };
                if byte == 0x1B {
                    *state = Iso2022Jp::EscapeStart;
                    return Step::Continue;
                }
                *output = false;
                match (*state, byte) {
                    (Iso2022Jp::Roman, 0x5C) => out.push(0x00A5),
                    (Iso2022Jp::Roman, 0x7E) => out.push(0x203E),
                    (Iso2022Jp::Ascii | Iso2022Jp::Roman, 0x00..=0x7F)
                        if byte != 0x0E && byte != 0x0F =>
                    {
                        out.push(u32::from(byte));
                    }
                    (Iso2022Jp::Katakana, 0x21..=0x5F) => out.push(0xFF61 - 0x21 + u32::from(byte)),
                    (Iso2022Jp::LeadingByte, 0x21..=0x7E) => {
                        *leading = byte;
                        *state = Iso2022Jp::TrailingByte;
                    }
                    _ => out.error(),
                }
                Step::Continue
            }
            Iso2022Jp::TrailingByte => {
                match byte {
                    Some(0x1B) => *state = Iso2022Jp::EscapeStart,
                    Some(byte @ 0x21..=0x7E) => {
                        *state = Iso2022Jp::LeadingByte;
                        let pointer =
                            (usize::from(*leading) - 0x21) * 94 + usize::from(byte) - 0x21;
                        if let Some(code_point) = index(&JIS0208, pointer) {
                            out.push(code_point);
                            return Step::Continue;
                        }
                    }
                    _ => *state = Iso2022Jp::LeadingByte,
                }
                out.error();
                Step::Continue
            }
            Iso2022Jp::EscapeStart => {
                if let Some(byte @ (0x24 | 0x28)) = byte {
                    *leading = byte;
                    *state = Iso2022Jp::Escape;
                    return Step::Continue;
                }
                if let Some(byte) = byte {
                    restored.restore(&[byte]);
                }
                *output = false;
                *state = *output_state;
                out.error();
                Step::Continue
            }
            Iso2022Jp::Escape => {
                let lead = *leading;
                *leading = 0;
                let next = match (lead, byte) {
                    (0x28, Some(0x42)) => Some(Iso2022Jp::Ascii),
                    (0x28, Some(0x4A)) => Some(Iso2022Jp::Roman),
                    (0x28, Some(0x49)) => Some(Iso2022Jp::Katakana),
                    (0x24, Some(0x40 | 0x42)) => Some(Iso2022Jp::LeadingByte),
                    _ => None,
                };
                if let Some(next) = next {
                    *state = next;
                    *output_state = next;
                    // Two escapes in a row with nothing between them are an error.
                    if core::mem::replace(output, true) {
                        out.error();
                    }
                    return Step::Continue;
                }
                match byte {
                    Some(byte) => restored.restore(&[lead, byte]),
                    None => restored.restore(&[lead]),
                }
                *output = false;
                *state = *output_state;
                out.error();
                Step::Continue
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::labels::LABELS;

    /// The text of `bytes` in `encoding`, decoded at once and one byte at a
    /// time, which must agree.
    fn decode(encoding: Encoding, bytes: &[u8]) -> String {
        let mut whole = Vec::new();
        Decoder::new(encoding).decode(bytes, true, &mut whole);
        let mut pieces = Vec::new();
        let mut decoder = Decoder::new(encoding);
        for byte in bytes {
            decoder.decode(core::slice::from_ref(byte), false, &mut pieces);
        }
        decoder.decode(&[], true, &mut pieces);
        assert_eq!(whole, pieces, "{encoding:?} {bytes:02X?}");
        String::from_utf16(&whole).expect("a decoder never gives a lone surrogate")
    }

    fn text(code_points: impl IntoIterator<Item = u32>) -> String {
        code_points
            .into_iter()
            .map(|code_point| char::from_u32(code_point).unwrap())
            .collect()
    }

    /// Decodes every pointer of `table` that has a code point, from the bytes
    /// `bytes` makes of it, and compares with the table.
    fn round_trip(
        encoding: Encoding,
        table: &[u32],
        pointers: impl Iterator<Item = usize>,
        bytes: impl Fn(usize) -> Vec<u8>,
    ) {
        let (mut input, mut want) = (Vec::new(), Vec::new());
        for pointer in pointers.filter(|&pointer| table[pointer] != 0) {
            input.extend(bytes(pointer));
            want.push(table[pointer]);
        }
        assert!(!want.is_empty());
        assert_eq!(decode(encoding, &input), text(want), "{encoding:?}");
    }

    fn wide(table: &[u16]) -> Vec<u32> {
        table
            .iter()
            .map(|&code_point| u32::from(code_point))
            .collect()
    }

    #[test]
    fn every_two_byte_pointer_decodes_to_its_code_point() {
        let gb = wide(&GB18030);
        round_trip(Encoding::Gb18030, &gb, 0..gb.len(), |pointer| {
            let trail = pointer % 190;
            vec![
                (pointer / 190 + 0x81) as u8,
                (trail + if trail < 0x3F { 0x40 } else { 0x41 }) as u8,
            ]
        });
        round_trip(
            Encoding::Big5,
            &BIG5,
            (0..BIG5.len()).filter(|pointer| ![1133, 1135, 1164, 1166].contains(pointer)),
            |pointer| {
                let trail = pointer % 157;
                vec![
                    (pointer / 157 + 0x81) as u8,
                    (trail + if trail < 0x3F { 0x40 } else { 0x62 }) as u8,
                ]
            },
        );
        let jis0208 = wide(&JIS0208);
        round_trip(
            Encoding::ShiftJis,
            &jis0208,
            (0..jis0208.len()).filter(|pointer| !(8836..=10715).contains(pointer)),
            |pointer| {
                let (lead, trail) = (pointer / 188, pointer % 188);
                vec![
                    (lead + if lead < 0x1F { 0x81 } else { 0xC1 }) as u8,
                    (trail + if trail < 0x3F { 0x40 } else { 0x41 }) as u8,
                ]
            },
        );
        round_trip(Encoding::EucJp, &jis0208, 0..8836, |pointer| {
            vec![(pointer / 94 + 0xA1) as u8, (pointer % 94 + 0xA1) as u8]
        });
        // One escape into JIS X 0208 for all of them: two escapes in a row
        // with nothing between are an error.
        let (mut input, mut want) = (vec![0x1B, 0x24, 0x42], String::new());
        for pointer in (0..8836).filter(|&pointer| jis0208[pointer] != 0) {
            input.extend([(pointer / 94 + 0x21) as u8, (pointer % 94 + 0x21) as u8]);
            want.push(char::from_u32(jis0208[pointer]).unwrap());
        }
        input.extend([0x1B, 0x28, 0x42]);
        assert_eq!(decode(Encoding::Iso2022Jp, &input), want);
        let jis0212 = wide(&JIS0212);
        round_trip(Encoding::EucJp, &jis0212, 0..jis0212.len(), |pointer| {
            vec![
                0x8F,
                (pointer / 94 + 0xA1) as u8,
                (pointer % 94 + 0xA1) as u8,
            ]
        });
        let euc_kr = wide(&EUC_KR);
        round_trip(Encoding::EucKr, &euc_kr, 0..euc_kr.len(), |pointer| {
            vec![(pointer / 190 + 0x81) as u8, (pointer % 190 + 0x41) as u8]
        });
    }

    #[test]
    fn familiar_characters_come_out_of_the_indexes() {
        assert_eq!(decode(Encoding::ShiftJis, &[0x82, 0xA0]), "\u{3042}");
        assert_eq!(decode(Encoding::EucJp, &[0xA4, 0xA2]), "\u{3042}");
        assert_eq!(decode(Encoding::EucKr, &[0xB0, 0xA1]), "\u{AC00}");
        assert_eq!(decode(Encoding::Gbk, &[0xC4, 0xE3]), "\u{4F60}");
        assert_eq!(decode(Encoding::Big5, &[0xA4, 0xA4]), "\u{4E2D}");
        assert_eq!(
            decode(Encoding::Windows1251, &[0xCB, 0xFC, 0xE2, 0xB3, 0xE2]),
            "\u{41B}\u{44C}\u{432}\u{456}\u{432}"
        );
        assert_eq!(decode(Encoding::Koi8R, &[0xC1]), "\u{430}");
        assert_eq!(
            decode(Encoding::Windows1252, &[0x80, 0x81]),
            "\u{20AC}\u{81}"
        );
        assert_eq!(decode(Encoding::Windows874, &[0xDB]), "\u{FFFD}");
        assert_eq!(
            decode(Encoding::XUserDefined, &[0x41, 0x80, 0xFF]),
            "A\u{F780}\u{F7FF}"
        );
    }

    #[test]
    fn every_single_byte_encoding_decodes_its_upper_half() {
        let upper: Vec<u8> = (0x80..=0xFF).collect();
        let mut seen = Vec::new();
        for (_, encoding) in LABELS {
            if seen.contains(&encoding) {
                continue;
            }
            seen.push(encoding);
            if let State::SingleByte(table) = State::new(encoding) {
                let want: String = table
                    .iter()
                    .map(|&code_point| {
                        char::from_u32(u32::from(code_point))
                            .filter(|_| code_point != 0)
                            .unwrap_or('\u{FFFD}')
                    })
                    .collect();
                assert_eq!(decode(encoding, &upper), want, "{encoding:?}");
                assert_eq!(decode(encoding, b"<p>"), "<p>", "{encoding:?}");
            }
        }
        assert_eq!(seen.len(), 40);
        assert_eq!(
            decode(Encoding::Iso8859_8I, &[0xE0]),
            decode(Encoding::Iso8859_8, &[0xE0])
        );
    }

    #[test]
    fn utf_8_replaces_each_broken_sequence_as_unicode_advises() {
        let cases: [(&[u8], &str); 9] = [
            (
                b"a\xC3\xA9\xE2\x82\xAC\xF0\x90\x8D\x88",
                "a\u{E9}\u{20AC}\u{10348}",
            ),
            (b"\xC0\x80", "\u{FFFD}\u{FFFD}"),
            (b"\xE0\x80\x80", "\u{FFFD}\u{FFFD}\u{FFFD}"),
            (&[0xED, 0xA0, 0x80], "\u{FFFD}\u{FFFD}\u{FFFD}"),
            (b"\xF4\x90\x80\x80", "\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}"),
            (b"\xF0\x9F\x8E", "\u{FFFD}"),
            (b"\xE2\x82a", "\u{FFFD}a"),
            (b"\xFF", "\u{FFFD}"),
            (b"\xF4\x8F\xBF\xBF\xED\x9F\xBF", "\u{10FFFF}\u{D7FF}"),
        ];
        for (bytes, want) in cases {
            assert_eq!(decode(Encoding::Utf8, bytes), want, "{bytes:02X?}");
        }
    }

    #[test]
    fn utf_16_pairs_surrogates_and_replaces_lone_ones() {
        assert_eq!(
            decode(Encoding::Utf16Le, &[0x41, 0x00, 0x00, 0xD8, 0x48, 0xDF]),
            "A\u{10348}"
        );
        assert_eq!(
            decode(Encoding::Utf16Be, &[0x00, 0x41, 0xD8, 0x00, 0xDF, 0x48]),
            "A\u{10348}"
        );
        assert_eq!(
            decode(Encoding::Utf16Le, &[0xB9, 0xDF, 0x41, 0x00]),
            "\u{FFFD}A"
        );
        assert_eq!(
            decode(Encoding::Utf16Le, &[0x3C, 0xD8, 0x41, 0x00]),
            "\u{FFFD}A"
        );
        assert_eq!(
            decode(Encoding::Utf16Be, &[0xD8, 0x3C, 0x00, 0x41]),
            "\u{FFFD}A"
        );
        assert_eq!(decode(Encoding::Utf16Le, &[0x41, 0x00, 0x42]), "A\u{FFFD}");
        assert_eq!(decode(Encoding::Utf16Le, &[0x3C, 0xD8]), "\u{FFFD}");
    }

    #[test]
    fn a_byte_order_mark_chooses_the_encoding_and_is_dropped() {
        let mut out = Vec::new();
        let mut decoder = Decoder::new(Encoding::Windows1252);
        decoder.decode(&[0xEF, 0xBB], false, &mut out);
        assert!(out.is_empty());
        decoder.decode(&[0xBF, 0xC3, 0xA9], true, &mut out);
        assert_eq!(decoder.encoding(), Encoding::Utf8);
        assert_eq!(String::from_utf16(&out).unwrap(), "\u{E9}");
        assert_eq!(decode(Encoding::Utf8, &[0xFF, 0xFE, 0x41, 0x00]), "A");
        let latin1: String = [0xEF, 0xBB].map(char::from).iter().collect();
        assert_eq!(decode(Encoding::Windows1252, &[0xEF, 0xBB]), latin1);
        assert_eq!(decode(Encoding::Utf8, &[0xFE, 0xFF]), "");
    }

    #[test]
    fn gb18030_reads_four_byte_sequences_through_its_ranges() {
        let cases: [(&[u8], &str); 11] = [
            (&[0x81, 0x30, 0x81, 0x30], "\u{80}"),
            (&[0x84, 0x31, 0xA4, 0x39], "\u{FFFF}"),
            (&[0x90, 0x30, 0x81, 0x30], "\u{10000}"),
            (&[0xE3, 0x32, 0x9A, 0x35], "\u{10FFFF}"),
            (&[0x81, 0x35, 0xF4, 0x37], "\u{E7C7}"),
            (&[0x84, 0x31, 0xA5, 0x30], "\u{FFFD}"),
            (&[0xE3, 0x32, 0x9A, 0x36], "\u{FFFD}"),
            (&[0x81, 0x30, 0x81, 0x41], "\u{FFFD}0\u{4E04}"),
            (&[0x81, 0x30, 0x20], "\u{FFFD}0 "),
            (&[0x81, 0x30, 0x81], "\u{FFFD}"),
            (&[0x80, 0xFF, 0x81, 0x7F], "\u{20AC}\u{FFFD}\u{FFFD}\u{7F}"),
        ];
        for (bytes, want) in cases {
            assert_eq!(decode(Encoding::Gb18030, bytes), want, "{bytes:02X?}");
        }
    }

    #[test]
    fn a_two_byte_sequence_that_fails_gives_its_ascii_byte_back() {
        let leads = [
            (Encoding::Big5, 0xA1),
            (Encoding::EucKr, 0xA1),
            (Encoding::ShiftJis, 0x81),
            (Encoding::EucJp, 0xA1),
            (Encoding::Gbk, 0xA1),
        ];
        for (encoding, lead) in leads {
            assert_eq!(
                decode(encoding, &[lead, 0x0A]),
                "\u{FFFD}\n",
                "{encoding:?}"
            );
            assert_eq!(decode(encoding, &[lead]), "\u{FFFD}", "{encoding:?}");
        }
        assert_eq!(
            decode(Encoding::Big5, &[0xA1, 0xFF, 0xFF, 0x80]),
            "\u{FFFD}\u{FFFD}\u{FFFD}"
        );
        assert_eq!(
            decode(
                Encoding::Big5,
                &[0x88, 0x62, 0x88, 0x64, 0x88, 0xA3, 0x88, 0xA5]
            ),
            "\u{CA}\u{304}\u{CA}\u{30C}\u{EA}\u{304}\u{EA}\u{30C}"
        );
        assert_eq!(
            decode(Encoding::EucKr, &[0x81, 0x40, 0xFF]),
            "\u{FFFD}@\u{FFFD}"
        );
    }

    #[test]
    fn japanese_encodings_keep_their_single_byte_kana_and_user_area() {
        assert_eq!(
            decode(Encoding::ShiftJis, &[0x80, 0xA1, 0xDF]),
            "\u{80}\u{FF61}\u{FF9F}"
        );
        assert_eq!(
            decode(Encoding::ShiftJis, &[0xF0, 0x40, 0xF9, 0xFC]),
            "\u{E000}\u{E757}"
        );
        assert_eq!(
            decode(Encoding::ShiftJis, &[0xA0, 0xFD]),
            "\u{FFFD}\u{FFFD}"
        );
        assert_eq!(
            decode(Encoding::EucJp, &[0x8E, 0xA1, 0x8F, 0xA2, 0xAF]),
            "\u{FF61}\u{2D8}"
        );
        assert_eq!(
            decode(Encoding::EucJp, &[0x8E, 0x41, 0x8F, 0x41, 0xFF]),
            "\u{FFFD}A\u{FFFD}A\u{FFFD}"
        );
    }

    #[test]
    fn iso_2022_jp_switches_sets_with_escapes() {
        let null = (0..8836).find(|&pointer| JIS0208[pointer] == 0).unwrap();
        let unmapped = [
            0x1B,
            0x24,
            0x42,
            (null / 94 + 0x21) as u8,
            (null % 94 + 0x21) as u8,
        ];
        let cases: [(&[u8], &str); 12] = [
            (b"\x1B(J\\~\x1B(Ba\\", "\u{A5}\u{203E}a\\"),
            (b"\x1B(I\x21\x5F\x60", "\u{FF61}\u{FF9F}\u{FFFD}"),
            (b"\x1B$@\x24\x22\x1B(B", "\u{3042}"),
            (b"\x1B$B\x1B(Ba", "\u{FFFD}a"),
            (b"\x1Bxa", "\u{FFFD}xa"),
            (b"\x1B(x", "\u{FFFD}(x"),
            (b"\x1B$", "\u{FFFD}$"),
            (b"\x1B", "\u{FFFD}"),
            (b"\x1B$B\x24", "\u{FFFD}"),
            (b"\x1B$B\x24\x1B(Ba", "\u{FFFD}a"),
            (b"\x1B$B\x24\x0A\x0A", "\u{FFFD}\u{FFFD}"),
            (b"a\x0E\x80", "a\u{FFFD}\u{FFFD}"),
        ];
        for (bytes, want) in cases {
            assert_eq!(decode(Encoding::Iso2022Jp, bytes), want, "{bytes:02X?}");
        }
        assert_eq!(decode(Encoding::Iso2022Jp, &unmapped), "\u{FFFD}");
    }

    #[test]
    fn the_replacement_encoding_gives_one_replacement_character() {
        assert_eq!(decode(Encoding::Replacement, b"<p>hello</p>"), "\u{FFFD}");
        assert_eq!(decode(Encoding::Replacement, b""), "");
    }
}
