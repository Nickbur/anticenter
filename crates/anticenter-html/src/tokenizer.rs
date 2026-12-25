//! The tokenizer (HTML Standard, 13.2.5): a state machine over code points
//! that emits doctypes, tags, comments, characters and the end of the file.
//!
//! Input comes in pieces, as the network delivers it, and is prepared on the
//! way in (13.2.3.5): a CR LF pair and a lone CR become LF, a surrogate pair
//! becomes one code point, and a lone surrogate stays one, with a parse error.
//! A state that looks ahead waits for more input unless the input is finished.

use crate::entities::ENTITIES;
use alloc::collections::VecDeque;
use alloc::vec::Vec;
use anticenter_string::Str;

const NULL: u32 = 0x00;
const LF: u32 = 0x0A;
const CR: u32 = 0x0D;
const EXCLAMATION: u32 = 0x21;
const QUOTE: u32 = 0x22;
const NUMBER: u32 = 0x23;
const AMPERSAND: u32 = 0x26;
const APOSTROPHE: u32 = 0x27;
const HYPHEN: u32 = 0x2D;
const SOLIDUS: u32 = 0x2F;
const SEMICOLON: u32 = 0x3B;
const LESS_THAN: u32 = 0x3C;
const EQUALS: u32 = 0x3D;
const GREATER_THAN: u32 = 0x3E;
const QUESTION: u32 = 0x3F;
const RIGHT_BRACKET: u32 = 0x5D;
const LOW_LINE: u32 = 0x5F;
const GRAVE: u32 = 0x60;
const REPLACEMENT: u32 = 0xFFFD;

/// The states of the standard. A tree builder sets the tokenizer to the text
/// states (RCDATA after `<title>`, script data after `<script>`); a test may
/// start it in any of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Data,
    Rcdata,
    Rawtext,
    ScriptData,
    Plaintext,
    TagOpen,
    EndTagOpen,
    TagName,
    RcdataLessThanSign,
    RcdataEndTagOpen,
    RcdataEndTagName,
    RawtextLessThanSign,
    RawtextEndTagOpen,
    RawtextEndTagName,
    ScriptDataLessThanSign,
    ScriptDataEndTagOpen,
    ScriptDataEndTagName,
    ScriptDataEscapeStart,
    ScriptDataEscapeStartDash,
    ScriptDataEscaped,
    ScriptDataEscapedDash,
    ScriptDataEscapedDashDash,
    ScriptDataEscapedLessThanSign,
    ScriptDataEscapedEndTagOpen,
    ScriptDataEscapedEndTagName,
    ScriptDataDoubleEscapeStart,
    ScriptDataDoubleEscaped,
    ScriptDataDoubleEscapedDash,
    ScriptDataDoubleEscapedDashDash,
    ScriptDataDoubleEscapedLessThanSign,
    ScriptDataDoubleEscapeEnd,
    BeforeAttributeName,
    AttributeName,
    AfterAttributeName,
    BeforeAttributeValue,
    AttributeValueDoubleQuoted,
    AttributeValueSingleQuoted,
    AttributeValueUnquoted,
    AfterAttributeValueQuoted,
    SelfClosingStartTag,
    BogusComment,
    MarkupDeclarationOpen,
    CommentStart,
    CommentStartDash,
    Comment,
    CommentLessThanSign,
    CommentLessThanSignBang,
    CommentLessThanSignBangDash,
    CommentLessThanSignBangDashDash,
    CommentEndDash,
    CommentEnd,
    CommentEndBang,
    Doctype,
    BeforeDoctypeName,
    DoctypeName,
    AfterDoctypeName,
    AfterDoctypePublicKeyword,
    BeforeDoctypePublicIdentifier,
    DoctypePublicIdentifierDoubleQuoted,
    DoctypePublicIdentifierSingleQuoted,
    AfterDoctypePublicIdentifier,
    BetweenDoctypePublicAndSystemIdentifiers,
    AfterDoctypeSystemKeyword,
    BeforeDoctypeSystemIdentifier,
    DoctypeSystemIdentifierDoubleQuoted,
    DoctypeSystemIdentifierSingleQuoted,
    AfterDoctypeSystemIdentifier,
    BogusDoctype,
    CdataSection,
    CdataSectionBracket,
    CdataSectionEnd,
    ProcessingInstructionOpen,
    ProcessingInstructionTarget,
    AfterProcessingInstructionTarget,
    ProcessingInstructionData,
    ProcessingInstructionQuestionable,
    CharacterReference,
    NamedCharacterReference,
    AmbiguousAmpersand,
    NumericCharacterReference,
    HexadecimalCharacterReferenceStart,
    DecimalCharacterReferenceStart,
    HexadecimalCharacterReference,
    DecimalCharacterReference,
    NumericCharacterReferenceEnd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Doctype(Doctype),
    StartTag(Tag),
    EndTag(Tag),
    Comment(Str),
    /// `<?target data?>`, which HTML parses since September 2026.
    ProcessingInstruction {
        target: Str,
        data: Str,
    },
    /// One code point, which may be a lone surrogate.
    Character(u32),
    Eof,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doctype {
    /// `None` where the doctype had none, which differs from an empty one.
    pub name: Option<Str>,
    pub public_id: Option<Str>,
    pub system_id: Option<Str>,
    pub force_quirks: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: Str,
    /// Names and values in their order, a repeated name left out.
    pub attributes: Vec<(Str, Str)>,
    pub self_closing: bool,
}

#[derive(Default)]
struct Attribute {
    name: Vec<u16>,
    value: Vec<u16>,
    /// The name came before on the same tag: the attribute is dropped.
    repeated: bool,
}

#[derive(Default)]
struct TagBuilder {
    end: bool,
    name: Vec<u16>,
    attributes: Vec<Attribute>,
    self_closing: bool,
}

#[derive(Default)]
struct DoctypeBuilder {
    name: Option<Vec<u16>>,
    public_id: Option<Vec<u16>>,
    system_id: Option<Vec<u16>>,
    force_quirks: bool,
}

pub struct Tokenizer {
    input: VecDeque<u32>,
    /// A high surrogate at the end of a piece, waiting for its low one.
    high: Option<u16>,
    /// The last code point that came in was CR, so an LF after it goes.
    after_cr: bool,
    finished: bool,
    ended: bool,
    state: State,
    return_state: State,
    tokens: VecDeque<Token>,
    errors: Vec<&'static str>,
    tag: TagBuilder,
    comment: Vec<u16>,
    doctype: DoctypeBuilder,
    temporary: Vec<u32>,
    reference: u32,
    /// The target and the data of the processing instruction being read.
    instruction: (Vec<u16>, Vec<u16>),
    last_start_tag: Option<Vec<u16>>,
    foreign: bool,
}

impl Default for Tokenizer {
    fn default() -> Tokenizer {
        Tokenizer::new()
    }
}

impl Tokenizer {
    pub fn new() -> Tokenizer {
        Tokenizer {
            input: VecDeque::new(),
            high: None,
            after_cr: false,
            finished: false,
            ended: false,
            state: State::Data,
            return_state: State::Data,
            tokens: VecDeque::new(),
            errors: Vec::new(),
            tag: TagBuilder::default(),
            comment: Vec::new(),
            doctype: DoctypeBuilder::default(),
            temporary: Vec::new(),
            reference: 0,
            instruction: (Vec::new(), Vec::new()),
            last_start_tag: None,
            foreign: false,
        }
    }

    pub fn set_state(&mut self, state: State) {
        self.state = state;
    }

    /// The start tag an end tag must match to close a text state, as the
    /// tree builder last saw it.
    pub fn set_last_start_tag(&mut self, name: &Str) {
        self.last_start_tag = Some(name.units().collect());
    }

    /// Whether the adjusted current node of the tree builder is outside the
    /// HTML namespace, where `<![CDATA[` opens a CDATA section.
    pub fn set_foreign(&mut self, foreign: bool) {
        self.foreign = foreign;
    }

    /// The codes of the parse errors since the last call.
    pub fn take_errors(&mut self) -> Vec<&'static str> {
        core::mem::take(&mut self.errors)
    }

    /// A piece of the input, in UTF-16 code units.
    pub fn push(&mut self, units: &[u16]) {
        for &unit in units {
            if let Some(high) = self.high.take() {
                if (0xDC00..=0xDFFF).contains(&unit) {
                    let point =
                        0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(unit) - 0xDC00);
                    self.take_in(point);
                    continue;
                }
                self.take_in(u32::from(high));
            }
            if (0xD800..=0xDBFF).contains(&unit) {
                self.high = Some(unit);
            } else {
                self.take_in(u32::from(unit));
            }
        }
    }

    /// No more input comes: the tokenizer runs to the end of the file.
    pub fn finish(&mut self) {
        if let Some(high) = self.high.take() {
            self.take_in(u32::from(high));
        }
        self.finished = true;
    }

    fn take_in(&mut self, point: u32) {
        if core::mem::replace(&mut self.after_cr, false) && point == LF {
            return;
        }
        if point == CR {
            self.after_cr = true;
            self.input.push_back(LF);
            return;
        }
        if is_surrogate(point) {
            self.errors.push("surrogate-in-input-stream");
        } else if is_noncharacter(point) {
            self.errors.push("noncharacter-in-input-stream");
        } else if is_control(point) && !is_whitespace(point) && point != NULL {
            self.errors.push("control-character-in-input-stream");
        }
        self.input.push_back(point);
    }

    /// The next token; `None` when it needs more input, or after the end of
    /// the file.
    pub fn next_token(&mut self) -> Option<Token> {
        loop {
            if let Some(token) = self.tokens.pop_front() {
                return Some(token);
            }
            if self.ended || !self.step() {
                return None;
            }
        }
    }

    fn error(&mut self, code: &'static str) {
        self.errors.push(code);
    }

    fn emit(&mut self, point: u32) {
        self.tokens.push_back(Token::Character(point));
    }

    fn emit_eof(&mut self) {
        self.tokens.push_back(Token::Eof);
        self.ended = true;
    }

    fn reconsume(&mut self, next: Option<u32>, state: State) {
        if let Some(point) = next {
            self.input.push_front(point);
        }
        self.state = state;
    }

    fn start_tag(&mut self, end: bool) {
        self.tag = TagBuilder {
            end,
            ..TagBuilder::default()
        };
    }

    fn emit_tag(&mut self) {
        let tag = core::mem::take(&mut self.tag);
        let token = Tag {
            name: Str::from_units(&tag.name),
            attributes: tag
                .attributes
                .iter()
                .filter(|attribute| !attribute.repeated)
                .map(|attribute| {
                    (
                        Str::from_units(&attribute.name),
                        Str::from_units(&attribute.value),
                    )
                })
                .collect(),
            self_closing: tag.self_closing,
        };
        if tag.end {
            if !token.attributes.is_empty() {
                self.error("end-tag-with-attributes");
            }
            if token.self_closing {
                self.error("end-tag-with-trailing-solidus");
            }
            self.tokens.push_back(Token::EndTag(token));
        } else {
            self.last_start_tag = Some(tag.name);
            self.tokens.push_back(Token::StartTag(token));
        }
    }

    fn emit_comment(&mut self) {
        let data = Str::from_units(&self.comment);
        self.comment.clear();
        self.tokens.push_back(Token::Comment(data));
    }

    fn emit_doctype(&mut self) {
        let doctype = core::mem::take(&mut self.doctype);
        let text = |units: Option<Vec<u16>>| units.map(|units| Str::from_units(&units));
        self.tokens.push_back(Token::Doctype(Doctype {
            name: text(doctype.name),
            public_id: text(doctype.public_id),
            system_id: text(doctype.system_id),
            force_quirks: doctype.force_quirks,
        }));
    }

    /// The doctype ends early: with force-quirks, at the end of the file.
    fn eof_in_doctype(&mut self) {
        self.error("eof-in-doctype");
        self.doctype.force_quirks = true;
        self.emit_doctype();
        self.emit_eof();
    }

    fn start_attribute(&mut self) {
        self.tag.attributes.push(Attribute::default());
    }

    fn attribute(&mut self) -> &mut Attribute {
        self.tag
            .attributes
            .last_mut()
            .expect("an attribute is open")
    }

    /// Leaving the attribute name: a name the tag had before is a parse error
    /// and drops this attribute.
    fn end_attribute_name(&mut self) {
        let (last, earlier) = self
            .tag
            .attributes
            .split_last_mut()
            .expect("an attribute is open");
        if earlier.iter().any(|attribute| attribute.name == last.name) {
            last.repeated = true;
            self.error("duplicate-attribute");
        }
    }

    fn is_appropriate_end_tag(&self) -> bool {
        self.last_start_tag.as_ref() == Some(&self.tag.name)
    }

    fn in_attribute(&self) -> bool {
        matches!(
            self.return_state,
            State::AttributeValueDoubleQuoted
                | State::AttributeValueSingleQuoted
                | State::AttributeValueUnquoted
        )
    }

    /// The temporary buffer goes into the attribute value it was read in, or
    /// out as characters.
    fn flush_temporary(&mut self) {
        let temporary = core::mem::take(&mut self.temporary);
        if self.in_attribute() {
            let value = &mut self.attribute().value;
            for point in temporary {
                push_point(value, point);
            }
        } else {
            for point in temporary {
                self.emit(point);
            }
        }
    }

    /// The end of a text state's end tag name, shared by RCDATA, RAWTEXT and
    /// the two script data states that look for `</script>`.
    fn text_end_tag_name(&mut self, next: Option<u32>, text: State) {
        match next {
            Some(point) if is_whitespace(point) && self.is_appropriate_end_tag() => {
                self.state = State::BeforeAttributeName;
            }
            Some(SOLIDUS) if self.is_appropriate_end_tag() => {
                self.state = State::SelfClosingStartTag
            }
            Some(GREATER_THAN) if self.is_appropriate_end_tag() => {
                self.state = State::Data;
                self.emit_tag();
            }
            Some(point) if is_alpha(point) => {
                push_point(&mut self.tag.name, to_lower(point));
                self.temporary.push(point);
            }
            next => {
                self.emit(LESS_THAN);
                self.emit(SOLIDUS);
                for point in core::mem::take(&mut self.temporary) {
                    self.emit(point);
                }
                self.reconsume(next, text);
            }
        }
    }

    /// Whether the input starts with `text`; `None` while it can't tell yet.
    fn starts_with(&self, text: &str, ignore_case: bool) -> Option<bool> {
        for (at, expected) in text.bytes().enumerate() {
            let Some(&point) = self.input.get(at) else {
                return self.finished.then_some(false);
            };
            let expected = u32::from(expected);
            let same = if ignore_case {
                to_lower(point) == to_lower(expected)
            } else {
                point == expected
            };
            if !same {
                return Some(false);
            }
        }
        Some(true)
    }

    fn skip(&mut self, count: usize) {
        self.input.drain(..count);
    }

    /// One step of the machine; false when it needs more input to take it.
    fn step(&mut self) -> bool {
        match self.state {
            State::MarkupDeclarationOpen => return self.markup_declaration_open(),
            State::NamedCharacterReference => return self.named_character_reference(),
            State::NumericCharacterReferenceEnd => {
                self.numeric_character_reference_end();
                return true;
            }
            _ => {}
        }
        let next = match self.input.pop_front() {
            Some(point) => Some(point),
            None if self.finished => None,
            None => return false,
        };
        match self.state {
            State::Data => match next {
                Some(AMPERSAND) => {
                    self.return_state = State::Data;
                    self.state = State::CharacterReference;
                }
                Some(LESS_THAN) => self.state = State::TagOpen,
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    self.emit(NULL);
                }
                Some(point) => self.emit(point),
                None => self.emit_eof(),
            },
            State::Rcdata => match next {
                Some(AMPERSAND) => {
                    self.return_state = State::Rcdata;
                    self.state = State::CharacterReference;
                }
                Some(LESS_THAN) => self.state = State::RcdataLessThanSign,
                next => self.text_character(next),
            },
            State::Rawtext => match next {
                Some(LESS_THAN) => self.state = State::RawtextLessThanSign,
                next => self.text_character(next),
            },
            State::ScriptData => match next {
                Some(LESS_THAN) => self.state = State::ScriptDataLessThanSign,
                next => self.text_character(next),
            },
            State::Plaintext => self.text_character(next),
            State::TagOpen => match next {
                Some(EXCLAMATION) => self.state = State::MarkupDeclarationOpen,
                Some(SOLIDUS) => self.state = State::EndTagOpen,
                Some(point) if is_alpha(point) => {
                    self.start_tag(false);
                    self.reconsume(next, State::TagName);
                }
                Some(QUESTION) => {
                    self.temporary.clear();
                    self.state = State::ProcessingInstructionOpen;
                }
                None => {
                    self.error("eof-before-tag-name");
                    self.emit(LESS_THAN);
                    self.emit_eof();
                }
                Some(_) => {
                    self.error("invalid-first-character-of-tag-name");
                    self.emit(LESS_THAN);
                    self.reconsume(next, State::Data);
                }
            },
            State::EndTagOpen => match next {
                Some(point) if is_alpha(point) => {
                    self.start_tag(true);
                    self.reconsume(next, State::TagName);
                }
                Some(GREATER_THAN) => {
                    self.error("missing-end-tag-name");
                    self.state = State::Data;
                }
                None => {
                    self.error("eof-before-tag-name");
                    self.emit(LESS_THAN);
                    self.emit(SOLIDUS);
                    self.emit_eof();
                }
                Some(_) => {
                    self.error("invalid-first-character-of-tag-name");
                    self.comment.clear();
                    self.reconsume(next, State::BogusComment);
                }
            },
            State::TagName => match next {
                Some(point) if is_whitespace(point) => self.state = State::BeforeAttributeName,
                Some(SOLIDUS) => self.state = State::SelfClosingStartTag,
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_tag();
                }
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    push_point(&mut self.tag.name, REPLACEMENT);
                }
                Some(point) => push_point(&mut self.tag.name, to_lower(point)),
                None => {
                    self.error("eof-in-tag");
                    self.emit_eof();
                }
            },
            State::RcdataLessThanSign => {
                self.text_less_than_sign(next, State::RcdataEndTagOpen, State::Rcdata)
            }
            State::RcdataEndTagOpen => {
                self.text_end_tag_open(next, State::RcdataEndTagName, State::Rcdata)
            }
            State::RcdataEndTagName => self.text_end_tag_name(next, State::Rcdata),
            State::RawtextLessThanSign => {
                self.text_less_than_sign(next, State::RawtextEndTagOpen, State::Rawtext);
            }
            State::RawtextEndTagOpen => {
                self.text_end_tag_open(next, State::RawtextEndTagName, State::Rawtext)
            }
            State::RawtextEndTagName => self.text_end_tag_name(next, State::Rawtext),
            State::ScriptDataLessThanSign => match next {
                Some(SOLIDUS) => {
                    self.temporary.clear();
                    self.state = State::ScriptDataEndTagOpen;
                }
                Some(EXCLAMATION) => {
                    self.state = State::ScriptDataEscapeStart;
                    self.emit(LESS_THAN);
                    self.emit(EXCLAMATION);
                }
                next => {
                    self.emit(LESS_THAN);
                    self.reconsume(next, State::ScriptData);
                }
            },
            State::ScriptDataEndTagOpen => {
                self.text_end_tag_open(next, State::ScriptDataEndTagName, State::ScriptData);
            }
            State::ScriptDataEndTagName => self.text_end_tag_name(next, State::ScriptData),
            State::ScriptDataEscapeStart => match next {
                Some(HYPHEN) => {
                    self.state = State::ScriptDataEscapeStartDash;
                    self.emit(HYPHEN);
                }
                next => self.reconsume(next, State::ScriptData),
            },
            State::ScriptDataEscapeStartDash => match next {
                Some(HYPHEN) => {
                    self.state = State::ScriptDataEscapedDashDash;
                    self.emit(HYPHEN);
                }
                next => self.reconsume(next, State::ScriptData),
            },
            State::ScriptDataEscaped => match next {
                Some(HYPHEN) => {
                    self.state = State::ScriptDataEscapedDash;
                    self.emit(HYPHEN);
                }
                Some(LESS_THAN) => self.state = State::ScriptDataEscapedLessThanSign,
                next => self.script_comment_like(next, State::ScriptDataEscaped),
            },
            State::ScriptDataEscapedDash => match next {
                Some(HYPHEN) => {
                    self.state = State::ScriptDataEscapedDashDash;
                    self.emit(HYPHEN);
                }
                Some(LESS_THAN) => self.state = State::ScriptDataEscapedLessThanSign,
                next => self.script_comment_like(next, State::ScriptDataEscaped),
            },
            State::ScriptDataEscapedDashDash => match next {
                Some(HYPHEN) => self.emit(HYPHEN),
                Some(LESS_THAN) => self.state = State::ScriptDataEscapedLessThanSign,
                Some(GREATER_THAN) => {
                    self.state = State::ScriptData;
                    self.emit(GREATER_THAN);
                }
                next => self.script_comment_like(next, State::ScriptDataEscaped),
            },
            State::ScriptDataEscapedLessThanSign => match next {
                Some(SOLIDUS) => {
                    self.temporary.clear();
                    self.state = State::ScriptDataEscapedEndTagOpen;
                }
                Some(point) if is_alpha(point) => {
                    self.temporary.clear();
                    self.emit(LESS_THAN);
                    self.reconsume(next, State::ScriptDataDoubleEscapeStart);
                }
                next => {
                    self.emit(LESS_THAN);
                    self.reconsume(next, State::ScriptDataEscaped);
                }
            },
            State::ScriptDataEscapedEndTagOpen => {
                self.text_end_tag_open(
                    next,
                    State::ScriptDataEscapedEndTagName,
                    State::ScriptDataEscaped,
                );
            }
            State::ScriptDataEscapedEndTagName => {
                self.text_end_tag_name(next, State::ScriptDataEscaped)
            }
            State::ScriptDataDoubleEscapeStart => {
                self.double_escape_edge(
                    next,
                    State::ScriptDataDoubleEscaped,
                    State::ScriptDataEscaped,
                );
            }
            State::ScriptDataDoubleEscaped => match next {
                Some(HYPHEN) => {
                    self.state = State::ScriptDataDoubleEscapedDash;
                    self.emit(HYPHEN);
                }
                Some(LESS_THAN) => {
                    self.state = State::ScriptDataDoubleEscapedLessThanSign;
                    self.emit(LESS_THAN);
                }
                next => self.script_comment_like(next, State::ScriptDataDoubleEscaped),
            },
            State::ScriptDataDoubleEscapedDash => match next {
                Some(HYPHEN) => {
                    self.state = State::ScriptDataDoubleEscapedDashDash;
                    self.emit(HYPHEN);
                }
                Some(LESS_THAN) => {
                    self.state = State::ScriptDataDoubleEscapedLessThanSign;
                    self.emit(LESS_THAN);
                }
                next => self.script_comment_like(next, State::ScriptDataDoubleEscaped),
            },
            State::ScriptDataDoubleEscapedDashDash => match next {
                Some(HYPHEN) => self.emit(HYPHEN),
                Some(LESS_THAN) => {
                    self.state = State::ScriptDataDoubleEscapedLessThanSign;
                    self.emit(LESS_THAN);
                }
                Some(GREATER_THAN) => {
                    self.state = State::ScriptData;
                    self.emit(GREATER_THAN);
                }
                next => self.script_comment_like(next, State::ScriptDataDoubleEscaped),
            },
            State::ScriptDataDoubleEscapedLessThanSign => match next {
                Some(SOLIDUS) => {
                    self.temporary.clear();
                    self.state = State::ScriptDataDoubleEscapeEnd;
                    self.emit(SOLIDUS);
                }
                next => self.reconsume(next, State::ScriptDataDoubleEscaped),
            },
            State::ScriptDataDoubleEscapeEnd => {
                self.double_escape_edge(
                    next,
                    State::ScriptDataEscaped,
                    State::ScriptDataDoubleEscaped,
                );
            }
            State::BeforeAttributeName => match next {
                Some(point) if is_whitespace(point) => {}
                Some(SOLIDUS | GREATER_THAN) | None => {
                    self.reconsume(next, State::AfterAttributeName)
                }
                Some(EQUALS) => {
                    self.error("unexpected-equals-sign-before-attribute-name");
                    self.start_attribute();
                    self.attribute().name.push(EQUALS as u16);
                    self.state = State::AttributeName;
                }
                Some(_) => {
                    self.start_attribute();
                    self.reconsume(next, State::AttributeName);
                }
            },
            State::AttributeName => match next {
                Some(point) if is_whitespace(point) => {
                    self.end_attribute_name();
                    self.reconsume(next, State::AfterAttributeName);
                }
                Some(SOLIDUS | GREATER_THAN) | None => {
                    self.end_attribute_name();
                    self.reconsume(next, State::AfterAttributeName);
                }
                Some(EQUALS) => {
                    self.end_attribute_name();
                    self.state = State::BeforeAttributeValue;
                }
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    push_point(&mut self.attribute().name, REPLACEMENT);
                }
                Some(point) => {
                    if matches!(point, QUOTE | APOSTROPHE | LESS_THAN) {
                        self.error("unexpected-character-in-attribute-name");
                    }
                    push_point(&mut self.attribute().name, to_lower(point));
                }
            },
            State::AfterAttributeName => match next {
                Some(point) if is_whitespace(point) => {}
                Some(SOLIDUS) => self.state = State::SelfClosingStartTag,
                Some(EQUALS) => self.state = State::BeforeAttributeValue,
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_tag();
                }
                None => {
                    self.error("eof-in-tag");
                    self.emit_eof();
                }
                Some(_) => {
                    self.start_attribute();
                    self.reconsume(next, State::AttributeName);
                }
            },
            State::BeforeAttributeValue => match next {
                Some(point) if is_whitespace(point) => {}
                Some(QUOTE) => self.state = State::AttributeValueDoubleQuoted,
                Some(APOSTROPHE) => self.state = State::AttributeValueSingleQuoted,
                Some(GREATER_THAN) => {
                    self.error("missing-attribute-value");
                    self.state = State::Data;
                    self.emit_tag();
                }
                next => self.reconsume(next, State::AttributeValueUnquoted),
            },
            State::AttributeValueDoubleQuoted => {
                self.quoted_value(next, QUOTE, State::AttributeValueDoubleQuoted)
            }
            State::AttributeValueSingleQuoted => {
                self.quoted_value(next, APOSTROPHE, State::AttributeValueSingleQuoted);
            }
            State::AttributeValueUnquoted => match next {
                Some(point) if is_whitespace(point) => self.state = State::BeforeAttributeName,
                Some(AMPERSAND) => {
                    self.return_state = State::AttributeValueUnquoted;
                    self.state = State::CharacterReference;
                }
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_tag();
                }
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    push_point(&mut self.attribute().value, REPLACEMENT);
                }
                Some(point) => {
                    if matches!(point, QUOTE | APOSTROPHE | LESS_THAN | EQUALS | GRAVE) {
                        self.error("unexpected-character-in-unquoted-attribute-value");
                    }
                    push_point(&mut self.attribute().value, point);
                }
                None => {
                    self.error("eof-in-tag");
                    self.emit_eof();
                }
            },
            State::AfterAttributeValueQuoted => match next {
                Some(point) if is_whitespace(point) => self.state = State::BeforeAttributeName,
                Some(SOLIDUS) => self.state = State::SelfClosingStartTag,
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_tag();
                }
                None => {
                    self.error("eof-in-tag");
                    self.emit_eof();
                }
                Some(_) => {
                    self.error("missing-whitespace-between-attributes");
                    self.reconsume(next, State::BeforeAttributeName);
                }
            },
            State::SelfClosingStartTag => match next {
                Some(GREATER_THAN) => {
                    self.tag.self_closing = true;
                    self.state = State::Data;
                    self.emit_tag();
                }
                None => {
                    self.error("eof-in-tag");
                    self.emit_eof();
                }
                Some(_) => {
                    self.error("unexpected-solidus-in-tag");
                    self.reconsume(next, State::BeforeAttributeName);
                }
            },
            State::BogusComment => match next {
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_comment();
                }
                None => {
                    self.emit_comment();
                    self.emit_eof();
                }
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    push_point(&mut self.comment, REPLACEMENT);
                }
                Some(point) => push_point(&mut self.comment, point),
            },
            State::CommentStart => match next {
                Some(HYPHEN) => self.state = State::CommentStartDash,
                Some(GREATER_THAN) => {
                    self.error("abrupt-closing-of-empty-comment");
                    self.state = State::Data;
                    self.emit_comment();
                }
                next => self.reconsume(next, State::Comment),
            },
            State::CommentStartDash => match next {
                Some(HYPHEN) => self.state = State::CommentEnd,
                Some(GREATER_THAN) => {
                    self.error("abrupt-closing-of-empty-comment");
                    self.state = State::Data;
                    self.emit_comment();
                }
                None => self.eof_in_comment(),
                Some(_) => {
                    self.comment.push(HYPHEN as u16);
                    self.reconsume(next, State::Comment);
                }
            },
            State::Comment => match next {
                Some(LESS_THAN) => {
                    self.comment.push(LESS_THAN as u16);
                    self.state = State::CommentLessThanSign;
                }
                Some(HYPHEN) => self.state = State::CommentEndDash,
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    push_point(&mut self.comment, REPLACEMENT);
                }
                Some(point) => push_point(&mut self.comment, point),
                None => self.eof_in_comment(),
            },
            State::CommentLessThanSign => match next {
                Some(EXCLAMATION) => {
                    self.comment.push(EXCLAMATION as u16);
                    self.state = State::CommentLessThanSignBang;
                }
                Some(LESS_THAN) => self.comment.push(LESS_THAN as u16),
                next => self.reconsume(next, State::Comment),
            },
            State::CommentLessThanSignBang => match next {
                Some(HYPHEN) => self.state = State::CommentLessThanSignBangDash,
                next => self.reconsume(next, State::Comment),
            },
            State::CommentLessThanSignBangDash => match next {
                Some(HYPHEN) => self.state = State::CommentLessThanSignBangDashDash,
                next => self.reconsume(next, State::CommentEndDash),
            },
            State::CommentLessThanSignBangDashDash => {
                if !matches!(next, Some(GREATER_THAN) | None) {
                    self.error("nested-comment");
                }
                self.reconsume(next, State::CommentEnd);
            }
            State::CommentEndDash => match next {
                Some(HYPHEN) => self.state = State::CommentEnd,
                None => self.eof_in_comment(),
                Some(_) => {
                    self.comment.push(HYPHEN as u16);
                    self.reconsume(next, State::Comment);
                }
            },
            State::CommentEnd => match next {
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_comment();
                }
                Some(EXCLAMATION) => self.state = State::CommentEndBang,
                Some(HYPHEN) => self.comment.push(HYPHEN as u16),
                None => self.eof_in_comment(),
                Some(_) => {
                    self.comment.extend([HYPHEN as u16, HYPHEN as u16]);
                    self.reconsume(next, State::Comment);
                }
            },
            State::CommentEndBang => match next {
                Some(HYPHEN) => {
                    self.comment
                        .extend([HYPHEN as u16, HYPHEN as u16, EXCLAMATION as u16]);
                    self.state = State::CommentEndDash;
                }
                Some(GREATER_THAN) => {
                    self.error("incorrectly-closed-comment");
                    self.state = State::Data;
                    self.emit_comment();
                }
                None => self.eof_in_comment(),
                Some(_) => {
                    self.comment
                        .extend([HYPHEN as u16, HYPHEN as u16, EXCLAMATION as u16]);
                    self.reconsume(next, State::Comment);
                }
            },
            State::Doctype => match next {
                Some(point) if is_whitespace(point) => self.state = State::BeforeDoctypeName,
                Some(GREATER_THAN) => self.reconsume(next, State::BeforeDoctypeName),
                None => {
                    self.doctype = DoctypeBuilder::default();
                    self.eof_in_doctype();
                }
                Some(_) => {
                    self.error("missing-whitespace-before-doctype-name");
                    self.reconsume(next, State::BeforeDoctypeName);
                }
            },
            State::BeforeDoctypeName => match next {
                Some(point) if is_whitespace(point) => {}
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    self.start_doctype(REPLACEMENT);
                }
                Some(GREATER_THAN) => {
                    self.error("missing-doctype-name");
                    self.doctype = DoctypeBuilder {
                        force_quirks: true,
                        ..DoctypeBuilder::default()
                    };
                    self.state = State::Data;
                    self.emit_doctype();
                }
                None => {
                    self.doctype = DoctypeBuilder::default();
                    self.eof_in_doctype();
                }
                Some(point) => self.start_doctype(to_lower(point)),
            },
            State::DoctypeName => match next {
                Some(point) if is_whitespace(point) => self.state = State::AfterDoctypeName,
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_doctype();
                }
                Some(NULL) => {
                    self.error("unexpected-null-character");
                    push_point(self.doctype.name.get_or_insert_default(), REPLACEMENT);
                }
                Some(point) => {
                    push_point(self.doctype.name.get_or_insert_default(), to_lower(point))
                }
                None => self.eof_in_doctype(),
            },
            State::AfterDoctypeName => match next {
                Some(point) if is_whitespace(point) => {}
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_doctype();
                }
                None => self.eof_in_doctype(),
                Some(point) => {
                    self.input.push_front(point);
                    let public = self.starts_with("PUBLIC", true);
                    let system = self.starts_with("SYSTEM", true);
                    match (public, system) {
                        (Some(true), _) => {
                            self.skip(6);
                            self.state = State::AfterDoctypePublicKeyword;
                        }
                        (_, Some(true)) => {
                            self.skip(6);
                            self.state = State::AfterDoctypeSystemKeyword;
                        }
                        (None, _) | (_, None) => return false,
                        _ => {
                            self.error("invalid-character-sequence-after-doctype-name");
                            self.doctype.force_quirks = true;
                            self.state = State::BogusDoctype;
                        }
                    }
                }
            },
            State::AfterDoctypePublicKeyword => self.after_keyword(
                next,
                "missing-whitespace-after-doctype-public-keyword",
                State::BeforeDoctypePublicIdentifier,
                true,
            ),
            State::BeforeDoctypePublicIdentifier => self.before_identifier(next, true),
            State::DoctypePublicIdentifierDoubleQuoted => self.identifier(next, QUOTE, true),
            State::DoctypePublicIdentifierSingleQuoted => self.identifier(next, APOSTROPHE, true),
            State::AfterDoctypePublicIdentifier => match next {
                Some(point) if is_whitespace(point) => {
                    self.state = State::BetweenDoctypePublicAndSystemIdentifiers;
                }
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_doctype();
                }
                Some(QUOTE | APOSTROPHE) => {
                    self.error("missing-whitespace-between-doctype-public-and-system-identifiers");
                    self.open_identifier(next, false);
                }
                None => self.eof_in_doctype(),
                Some(_) => self.missing_quote(next, false),
            },
            State::BetweenDoctypePublicAndSystemIdentifiers => match next {
                Some(point) if is_whitespace(point) => {}
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_doctype();
                }
                Some(QUOTE | APOSTROPHE) => self.open_identifier(next, false),
                None => self.eof_in_doctype(),
                Some(_) => self.missing_quote(next, false),
            },
            State::AfterDoctypeSystemKeyword => self.after_keyword(
                next,
                "missing-whitespace-after-doctype-system-keyword",
                State::BeforeDoctypeSystemIdentifier,
                false,
            ),
            State::BeforeDoctypeSystemIdentifier => self.before_identifier(next, false),
            State::DoctypeSystemIdentifierDoubleQuoted => self.identifier(next, QUOTE, false),
            State::DoctypeSystemIdentifierSingleQuoted => self.identifier(next, APOSTROPHE, false),
            State::AfterDoctypeSystemIdentifier => match next {
                Some(point) if is_whitespace(point) => {}
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_doctype();
                }
                None => self.eof_in_doctype(),
                Some(_) => {
                    self.error("unexpected-character-after-doctype-system-identifier");
                    self.reconsume(next, State::BogusDoctype);
                }
            },
            State::BogusDoctype => match next {
                Some(GREATER_THAN) => {
                    self.state = State::Data;
                    self.emit_doctype();
                }
                Some(NULL) => self.error("unexpected-null-character"),
                Some(_) => {}
                None => {
                    self.emit_doctype();
                    self.emit_eof();
                }
            },
            State::CdataSection => match next {
                Some(RIGHT_BRACKET) => self.state = State::CdataSectionBracket,
                Some(point) => self.emit(point),
                None => {
                    self.error("eof-in-cdata");
                    self.emit_eof();
                }
            },
            State::CdataSectionBracket => match next {
                Some(RIGHT_BRACKET) => self.state = State::CdataSectionEnd,
                next => {
                    self.emit(RIGHT_BRACKET);
                    self.reconsume(next, State::CdataSection);
                }
            },
            State::CdataSectionEnd => match next {
                Some(RIGHT_BRACKET) => self.emit(RIGHT_BRACKET),
                Some(GREATER_THAN) => self.state = State::Data,
                next => {
                    self.emit(RIGHT_BRACKET);
                    self.emit(RIGHT_BRACKET);
                    self.reconsume(next, State::CdataSection);
                }
            },
            State::ProcessingInstructionOpen => match next {
                Some(point) if is_alpha(point) || point == LOW_LINE => {
                    self.reconsume(next, State::ProcessingInstructionTarget);
                }
                None => self.eof_in_instruction(),
                Some(_) => {
                    self.error("invalid-first-character-of-processing-instruction-target");
                    self.instruction_to_comment(next);
                }
            },
            State::ProcessingInstructionTarget => match next {
                Some(point)
                    if is_whitespace(point) || point == QUESTION || point == GREATER_THAN =>
                {
                    let target: Vec<u8> = self
                        .temporary
                        .iter()
                        .map(|&point| to_lower(point) as u8)
                        .collect();
                    if target == b"xml" || target == b"xml-stylesheet" {
                        self.error("disallowed-processing-instruction-target");
                        self.instruction_to_comment(next);
                    } else {
                        let mut name = Vec::new();
                        for &point in &self.temporary {
                            push_point(&mut name, point);
                        }
                        self.instruction = (name, Vec::new());
                        self.reconsume(next, State::AfterProcessingInstructionTarget);
                    }
                }
                Some(point) if is_alphanumeric(point) || point == HYPHEN || point == LOW_LINE => {
                    self.temporary.push(point);
                }
                None => self.eof_in_instruction(),
                Some(_) => {
                    self.error("invalid-processing-instruction-target");
                    self.instruction_to_comment(next);
                }
            },
            State::AfterProcessingInstructionTarget => match next {
                Some(point) if is_whitespace(point) => {}
                next => self.reconsume(next, State::ProcessingInstructionData),
            },
            State::ProcessingInstructionData => match next {
                Some(QUESTION) => self.state = State::ProcessingInstructionQuestionable,
                Some(GREATER_THAN) => self.emit_instruction(),
                Some(point) => push_point(&mut self.instruction.1, point),
                None => self.eof_in_instruction(),
            },
            State::ProcessingInstructionQuestionable => match next {
                Some(GREATER_THAN) => self.emit_instruction(),
                None => self.eof_in_instruction(),
                Some(_) => {
                    self.instruction.1.push(QUESTION as u16);
                    self.reconsume(next, State::ProcessingInstructionData);
                }
            },
            State::CharacterReference => {
                self.temporary.clear();
                self.temporary.push(AMPERSAND);
                match next {
                    Some(point) if is_alphanumeric(point) => {
                        self.reconsume(next, State::NamedCharacterReference);
                    }
                    Some(NUMBER) => {
                        self.temporary.push(NUMBER);
                        self.state = State::NumericCharacterReference;
                    }
                    next => {
                        self.flush_temporary();
                        let back = self.return_state;
                        self.reconsume(next, back);
                    }
                }
            }
            State::AmbiguousAmpersand => match next {
                Some(point) if is_alphanumeric(point) => {
                    if self.in_attribute() {
                        push_point(&mut self.attribute().value, point);
                    } else {
                        self.emit(point);
                    }
                }
                next => {
                    if next == Some(SEMICOLON) {
                        self.error("unknown-named-character-reference");
                    }
                    let back = self.return_state;
                    self.reconsume(next, back);
                }
            },
            State::NumericCharacterReference => {
                self.reference = 0;
                match next {
                    Some(point @ (0x78 | 0x58)) => {
                        self.temporary.push(point);
                        self.state = State::HexadecimalCharacterReferenceStart;
                    }
                    next => self.reconsume(next, State::DecimalCharacterReferenceStart),
                }
            }
            State::HexadecimalCharacterReferenceStart => match next {
                Some(point) if digit(point, 16).is_some() => {
                    self.reconsume(next, State::HexadecimalCharacterReference);
                }
                next => self.absence_of_digits(next),
            },
            State::DecimalCharacterReferenceStart => match next {
                Some(point) if digit(point, 10).is_some() => {
                    self.reconsume(next, State::DecimalCharacterReference);
                }
                next => self.absence_of_digits(next),
            },
            State::HexadecimalCharacterReference => self.reference_digit(next, 16),
            // The decimal character reference state. The three states that
            // consume nothing never come here: they were taken above.
            _ => self.reference_digit(next, 10),
        }
        true
    }

    /// A character of RCDATA, RAWTEXT, script data or PLAINTEXT, which have
    /// no markup of their own here.
    fn text_character(&mut self, next: Option<u32>) {
        match next {
            Some(NULL) => {
                self.error("unexpected-null-character");
                self.emit(REPLACEMENT);
            }
            Some(point) => self.emit(point),
            None => self.emit_eof(),
        }
    }

    fn text_less_than_sign(&mut self, next: Option<u32>, end_tag_open: State, text: State) {
        if next == Some(SOLIDUS) {
            self.temporary.clear();
            self.state = end_tag_open;
        } else {
            self.emit(LESS_THAN);
            self.reconsume(next, text);
        }
    }

    fn text_end_tag_open(&mut self, next: Option<u32>, end_tag_name: State, text: State) {
        match next {
            Some(point) if is_alpha(point) => {
                self.start_tag(true);
                self.reconsume(next, end_tag_name);
            }
            next => {
                self.emit(LESS_THAN);
                self.emit(SOLIDUS);
                self.reconsume(next, text);
            }
        }
    }

    /// A character of escaped or double escaped script data that is no dash
    /// and no less-than sign.
    fn script_comment_like(&mut self, next: Option<u32>, state: State) {
        match next {
            Some(NULL) => {
                self.error("unexpected-null-character");
                self.state = state;
                self.emit(REPLACEMENT);
            }
            Some(point) => {
                self.state = state;
                self.emit(point);
            }
            None => {
                self.error("eof-in-script-html-comment-like-text");
                self.emit_eof();
            }
        }
    }

    /// Where `<script` or `</script` inside an escaped script turns double
    /// escaping on or off.
    fn double_escape_edge(&mut self, next: Option<u32>, on_script: State, otherwise: State) {
        match next {
            Some(point) if is_whitespace(point) || point == SOLIDUS || point == GREATER_THAN => {
                let script = self
                    .temporary
                    .iter()
                    .copied()
                    .eq("script".bytes().map(u32::from));
                self.state = if script { on_script } else { otherwise };
                self.emit(point);
            }
            Some(point) if is_alpha(point) => {
                self.temporary.push(to_lower(point));
                self.emit(point);
            }
            next => {
                let back = if on_script == State::ScriptDataDoubleEscaped {
                    State::ScriptDataEscaped
                } else {
                    State::ScriptDataDoubleEscaped
                };
                self.reconsume(next, back);
            }
        }
    }

    fn quoted_value(&mut self, next: Option<u32>, quote: u32, state: State) {
        match next {
            Some(point) if point == quote => self.state = State::AfterAttributeValueQuoted,
            Some(AMPERSAND) => {
                self.return_state = state;
                self.state = State::CharacterReference;
            }
            Some(NULL) => {
                self.error("unexpected-null-character");
                push_point(&mut self.attribute().value, REPLACEMENT);
            }
            Some(point) => push_point(&mut self.attribute().value, point),
            None => {
                self.error("eof-in-tag");
                self.emit_eof();
            }
        }
    }

    fn eof_in_instruction(&mut self) {
        self.error("eof-in-processing-instruction");
        self.emit_eof();
    }

    /// A processing instruction with no valid target is a bogus comment of
    /// `?` and what was read of the target.
    fn instruction_to_comment(&mut self, next: Option<u32>) {
        self.comment = Vec::from([QUESTION as u16]);
        for point in core::mem::take(&mut self.temporary) {
            push_point(&mut self.comment, point);
        }
        self.reconsume(next, State::BogusComment);
    }

    fn emit_instruction(&mut self) {
        let (target, data) = core::mem::take(&mut self.instruction);
        self.state = State::Data;
        self.tokens.push_back(Token::ProcessingInstruction {
            target: Str::from_units(&target),
            data: Str::from_units(&data),
        });
    }

    fn eof_in_comment(&mut self) {
        self.error("eof-in-comment");
        self.emit_comment();
        self.emit_eof();
    }

    fn start_doctype(&mut self, first: u32) {
        let mut name = Vec::new();
        push_point(&mut name, first);
        self.doctype = DoctypeBuilder {
            name: Some(name),
            ..DoctypeBuilder::default()
        };
        self.state = State::DoctypeName;
    }

    /// The identifier the doctype opens now: an empty public or system one.
    fn open_identifier(&mut self, quote: Option<u32>, public: bool) {
        let double = quote == Some(QUOTE);
        if public {
            self.doctype.public_id = Some(Vec::new());
            self.state = if double {
                State::DoctypePublicIdentifierDoubleQuoted
            } else {
                State::DoctypePublicIdentifierSingleQuoted
            };
        } else {
            self.doctype.system_id = Some(Vec::new());
            self.state = if double {
                State::DoctypeSystemIdentifierDoubleQuoted
            } else {
                State::DoctypeSystemIdentifierSingleQuoted
            };
        }
    }

    fn missing_quote(&mut self, next: Option<u32>, public: bool) {
        self.error(if public {
            "missing-quote-before-doctype-public-identifier"
        } else {
            "missing-quote-before-doctype-system-identifier"
        });
        self.doctype.force_quirks = true;
        self.reconsume(next, State::BogusDoctype);
    }

    fn missing_identifier(&mut self, public: bool) {
        self.error(if public {
            "missing-doctype-public-identifier"
        } else {
            "missing-doctype-system-identifier"
        });
        self.doctype.force_quirks = true;
        self.state = State::Data;
        self.emit_doctype();
    }

    /// Right after `PUBLIC` or `SYSTEM`.
    fn after_keyword(
        &mut self,
        next: Option<u32>,
        no_space: &'static str,
        before: State,
        public: bool,
    ) {
        match next {
            Some(point) if is_whitespace(point) => self.state = before,
            Some(QUOTE | APOSTROPHE) => {
                self.error(no_space);
                self.open_identifier(next, public);
            }
            Some(GREATER_THAN) => self.missing_identifier(public),
            None => self.eof_in_doctype(),
            Some(_) => self.missing_quote(next, public),
        }
    }

    fn before_identifier(&mut self, next: Option<u32>, public: bool) {
        match next {
            Some(point) if is_whitespace(point) => {}
            Some(QUOTE | APOSTROPHE) => self.open_identifier(next, public),
            Some(GREATER_THAN) => self.missing_identifier(public),
            None => self.eof_in_doctype(),
            Some(_) => self.missing_quote(next, public),
        }
    }

    fn identifier(&mut self, next: Option<u32>, quote: u32, public: bool) {
        let after = if public {
            State::AfterDoctypePublicIdentifier
        } else {
            State::AfterDoctypeSystemIdentifier
        };
        match next {
            Some(point) if point == quote => self.state = after,
            Some(GREATER_THAN) => {
                self.error(if public {
                    "abrupt-doctype-public-identifier"
                } else {
                    "abrupt-doctype-system-identifier"
                });
                self.doctype.force_quirks = true;
                self.state = State::Data;
                self.emit_doctype();
            }
            None => self.eof_in_doctype(),
            Some(point) => {
                let point = if point == NULL {
                    self.error("unexpected-null-character");
                    REPLACEMENT
                } else {
                    point
                };
                let identifier = if public {
                    &mut self.doctype.public_id
                } else {
                    &mut self.doctype.system_id
                };
                push_point(identifier.get_or_insert_default(), point);
            }
        }
    }

    fn absence_of_digits(&mut self, next: Option<u32>) {
        self.error("absence-of-digits-in-numeric-character-reference");
        self.flush_temporary();
        let back = self.return_state;
        self.reconsume(next, back);
    }

    fn reference_digit(&mut self, next: Option<u32>, radix: u32) {
        match next.and_then(|point| digit(point, radix)) {
            // Past U+10FFFF the value only has to stay out of range.
            Some(value) => self.reference = (self.reference * radix + value).min(0x11_0000),
            None => {
                if next == Some(SEMICOLON) {
                    self.state = State::NumericCharacterReferenceEnd;
                } else {
                    self.error("missing-semicolon-after-character-reference");
                    self.reconsume(next, State::NumericCharacterReferenceEnd);
                }
            }
        }
    }

    fn numeric_character_reference_end(&mut self) {
        let mut point = self.reference;
        if point == 0 {
            self.error("null-character-reference");
            point = REPLACEMENT;
        } else if point > 0x10FFFF {
            self.error("character-reference-outside-unicode-range");
            point = REPLACEMENT;
        } else if is_surrogate(point) {
            self.error("surrogate-character-reference");
            point = REPLACEMENT;
        } else if is_noncharacter(point) {
            self.error("noncharacter-character-reference");
        } else if point == CR || (is_control(point) && !is_whitespace(point)) {
            self.error("control-character-reference");
            point = windows_1252(point).unwrap_or(point);
        }
        self.temporary.clear();
        self.temporary.push(point);
        self.flush_temporary();
        self.state = self.return_state;
    }

    fn markup_declaration_open(&mut self) -> bool {
        match self.starts_with("--", false) {
            None => return false,
            Some(true) => {
                self.skip(2);
                self.comment.clear();
                self.state = State::CommentStart;
                return true;
            }
            Some(false) => {}
        }
        match self.starts_with("DOCTYPE", true) {
            None => return false,
            Some(true) => {
                self.skip(7);
                self.state = State::Doctype;
                return true;
            }
            Some(false) => {}
        }
        match self.starts_with("[CDATA[", false) {
            None => return false,
            Some(true) => {
                self.skip(7);
                if self.foreign {
                    self.state = State::CdataSection;
                } else {
                    self.error("cdata-in-html-content");
                    self.comment = "[CDATA[".encode_utf16().collect();
                    self.state = State::BogusComment;
                }
                return true;
            }
            Some(false) => {}
        }
        self.error("incorrectly-opened-comment");
        self.comment.clear();
        self.state = State::BogusComment;
        true
    }

    /// The longest name of the table the input begins with (13.2.5.73).
    fn named_character_reference(&mut self) -> bool {
        let mut name = Vec::new();
        let mut longest = None;
        let mut at = 0;
        loop {
            let Some(&point) = self.input.get(at) else {
                if !self.finished {
                    return false;
                }
                break;
            };
            let Ok(byte) = u8::try_from(point) else {
                break;
            };
            name.push(byte);
            let (whole, longer) = lookup(&name);
            if let Some(points) = whole {
                longest = Some((at + 1, points));
            }
            if !longer {
                break;
            }
            at += 1;
        }
        let Some((length, (first, second))) = longest else {
            self.flush_temporary();
            self.state = State::AmbiguousAmpersand;
            return true;
        };
        let last = self.input[length - 1];
        // Historically `&copy=` and `&copyx` stay as they are inside an
        // attribute, for the query strings of URLs. Every name without its
        // semicolon has a longer form with it, so the loop above has waited
        // for the character after such a name already.
        if self.in_attribute()
            && last != SEMICOLON
            && let Some(&after) = self.input.get(length)
            && (after == EQUALS || is_alphanumeric(after))
        {
            self.temporary.extend(self.input.drain(..length));
            self.flush_temporary();
            self.state = self.return_state;
            return true;
        }
        self.skip(length);
        if last != SEMICOLON {
            self.error("missing-semicolon-after-character-reference");
        }
        self.temporary.clear();
        self.temporary.push(first);
        if second != 0 {
            self.temporary.push(second);
        }
        self.flush_temporary();
        self.state = self.return_state;
        true
    }
}

/// The code points of the name `name` if it is in the table, and whether a
/// longer name begins with it.
fn lookup(name: &[u8]) -> (Option<(u32, u32)>, bool) {
    let start = ENTITIES.partition_point(|(entity, _, _)| entity.as_bytes() < name);
    let whole = ENTITIES
        .get(start)
        .filter(|(entity, _, _)| entity.as_bytes() == name)
        .map(|&(_, first, second)| (first, second));
    let next = start + usize::from(whole.is_some());
    let longer = ENTITIES
        .get(next)
        .is_some_and(|(entity, _, _)| entity.as_bytes().starts_with(name));
    (whole, longer)
}

/// Appends a code point in UTF-16: two units beyond U+FFFF, and a lone
/// surrogate as itself.
fn push_point(units: &mut Vec<u16>, point: u32) {
    match u16::try_from(point) {
        Ok(unit) => units.push(unit),
        Err(_) => {
            let point = point - 0x10000;
            units.push(0xD800 + (point >> 10) as u16);
            units.push(0xDC00 + (point & 0x3FF) as u16);
        }
    }
}

fn is_whitespace(point: u32) -> bool {
    matches!(point, 0x09 | 0x0A | 0x0C | 0x20)
}

fn is_alpha(point: u32) -> bool {
    matches!(point, 0x41..=0x5A | 0x61..=0x7A)
}

fn is_alphanumeric(point: u32) -> bool {
    is_alpha(point) || matches!(point, 0x30..=0x39)
}

fn to_lower(point: u32) -> u32 {
    if matches!(point, 0x41..=0x5A) {
        point + 0x20
    } else {
        point
    }
}

/// The value of an ASCII digit in `radix`; a digit is never beyond ASCII.
fn digit(point: u32, radix: u32) -> Option<u32> {
    u8::try_from(point)
        .ok()
        .and_then(|byte| char::from(byte).to_digit(radix))
}

fn is_surrogate(point: u32) -> bool {
    matches!(point, 0xD800..=0xDFFF)
}

fn is_noncharacter(point: u32) -> bool {
    matches!(point, 0xFDD0..=0xFDEF) || (point & 0xFFFE == 0xFFFE && point <= 0x10FFFF)
}

fn is_control(point: u32) -> bool {
    matches!(point, 0x00..=0x1F | 0x7F..=0x9F)
}

/// What a reference to a C1 control means in practice: the character of
/// windows-1252 at that byte (13.2.5.80).
fn windows_1252(point: u32) -> Option<u32> {
    Some(match point {
        0x80 => 0x20AC,
        0x82 => 0x201A,
        0x83 => 0x0192,
        0x84 => 0x201E,
        0x85 => 0x2026,
        0x86 => 0x2020,
        0x87 => 0x2021,
        0x88 => 0x02C6,
        0x89 => 0x2030,
        0x8A => 0x0160,
        0x8B => 0x2039,
        0x8C => 0x0152,
        0x8E => 0x017D,
        0x91 => 0x2018,
        0x92 => 0x2019,
        0x93 => 0x201C,
        0x94 => 0x201D,
        0x95 => 0x2022,
        0x96 => 0x2013,
        0x97 => 0x2014,
        0x98 => 0x02DC,
        0x99 => 0x2122,
        0x9A => 0x0161,
        0x9B => 0x203A,
        0x9C => 0x0153,
        0x9E => 0x017E,
        0x9F => 0x0178,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tokens of `pieces` fed in turn, written short: characters run
    /// together as one quoted text.
    fn read(tokenizer: &mut Tokenizer, pieces: &[&str]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for piece in pieces {
            tokenizer.push(&piece.encode_utf16().collect::<Vec<_>>());
            take(tokenizer, &mut out);
        }
        tokenizer.finish();
        take(tokenizer, &mut out);
        out
    }

    fn take(tokenizer: &mut Tokenizer, out: &mut Vec<String>) {
        while let Some(token) = tokenizer.next_token() {
            let text = match token {
                Token::Character(point) => {
                    let point = char::from_u32(point).unwrap();
                    if let Some(last) = out.last_mut().filter(|last| last.starts_with('"')) {
                        last.insert(last.len() - 1, point);
                        continue;
                    }
                    format!("\"{point}\"")
                }
                Token::Comment(data) => format!("<!--{}-->", data.to_string_lossy()),
                Token::ProcessingInstruction { target, data } => {
                    format!(
                        "<?{} {}?>",
                        target.to_string_lossy(),
                        data.to_string_lossy()
                    )
                }
                Token::StartTag(tag) => {
                    let attributes: Vec<String> = tag
                        .attributes
                        .iter()
                        .map(|(name, value)| {
                            format!(" {}={}", name.to_string_lossy(), value.to_string_lossy())
                        })
                        .collect();
                    format!("<{}{}>", tag.name.to_string_lossy(), attributes.concat())
                }
                Token::Doctype(doctype) => {
                    let part =
                        |text: Option<Str>| text.map_or("-".into(), |text| text.to_string_lossy());
                    format!(
                        "<!DOCTYPE {} {} {} {}>",
                        part(doctype.name),
                        part(doctype.public_id),
                        part(doctype.system_id),
                        if doctype.force_quirks { "quirks" } else { "ok" }
                    )
                }
                Token::EndTag(tag) => format!("</{}>", tag.name.to_string_lossy()),
                Token::Eof => "EOF".into(),
            };
            out.push(text);
        }
    }

    #[test]
    fn a_cdata_section_opens_only_in_foreign_content() {
        let mut svg = Tokenizer::default();
        svg.set_foreign(true);
        assert_eq!(
            read(&mut svg, &["<![CDATA[x<y]]></svg>"]),
            ["\"x<y\"", "</svg>", "EOF"]
        );
        assert!(svg.take_errors().is_empty());
        let mut html = Tokenizer::new();
        assert_eq!(
            read(&mut html, &["<![CDATA[x<y]]>"]),
            ["<!--[CDATA[x<y]]-->", "EOF"]
        );
        assert_eq!(html.take_errors(), ["cdata-in-html-content"]);
    }

    #[test]
    fn a_processing_instruction_with_an_xml_target_or_a_bad_one_is_a_bogus_comment() {
        let mut tokenizer = Tokenizer::new();
        let tokens = read(
            &mut tokenizer,
            &["<?xml version=\"1.0\"?><?XML-Stylesheet href=a?><?a!b><?x-y_z data?>"],
        );
        assert_eq!(
            tokens,
            [
                "<!--?xml version=\"1.0\"?-->",
                "<!--?XML-Stylesheet href=a?-->",
                "<!--?a!b-->",
                "<?x-y_z data?>",
                "EOF"
            ]
        );
        assert_eq!(
            tokenizer.take_errors(),
            [
                "disallowed-processing-instruction-target",
                "disallowed-processing-instruction-target",
                "invalid-processing-instruction-target"
            ]
        );
    }

    #[test]
    fn a_doctype_ends_where_an_identifier_was_due() {
        let mut tokenizer = Tokenizer::new();
        let tokens = read(
            &mut tokenizer,
            &["<!DOCTYPE html PUBLIC \"a\" ><!DOCTYPE html PUBLIC ><!DOCTYPE html SYSTEM >"],
        );
        assert_eq!(
            tokens,
            [
                "<!DOCTYPE html a - ok>",
                "<!DOCTYPE html - - quirks>",
                "<!DOCTYPE html - - quirks>",
                "EOF"
            ]
        );
        assert_eq!(
            tokenizer.take_errors(),
            [
                "missing-doctype-public-identifier",
                "missing-doctype-system-identifier"
            ]
        );
    }

    #[test]
    fn a_reference_without_its_semicolon_ends_at_the_end_or_at_a_letter_beyond_ascii() {
        let mut tokenizer = Tokenizer::new();
        assert_eq!(read(&mut tokenizer, &["&amp"]), ["\"&\"", "EOF"]);
        assert_eq!(
            read(&mut Tokenizer::new(), &["&ampé&ampЖ"]),
            ["\"&é&Ж\"", "EOF"]
        );
        assert_eq!(
            tokenizer.take_errors(),
            ["missing-semicolon-after-character-reference"]
        );
    }

    #[test]
    fn a_lone_surrogate_is_no_digit_of_a_reference() {
        let mut tokenizer = Tokenizer::new();
        tokenizer.push(&[0x26, 0x23, 0x78, 0xD800]);
        tokenizer.finish();
        let tokens: Vec<Token> = core::iter::from_fn(|| tokenizer.next_token()).collect();
        assert_eq!(
            tokens,
            [0x26, 0x23, 0x78, 0xD800]
                .map(Token::Character)
                .into_iter()
                .chain([Token::Eof])
                .collect::<Vec<_>>()
        );
        assert!(
            tokenizer
                .take_errors()
                .contains(&"absence-of-digits-in-numeric-character-reference")
        );
    }

    #[test]
    fn a_reference_in_an_attribute_waits_for_the_character_after_it() {
        let mut tokenizer = Tokenizer::new();
        tokenizer.push(&"<a href=\"?x&amp".encode_utf16().collect::<Vec<_>>());
        assert_eq!(
            tokenizer.next_token(),
            None,
            "an = or a letter after it keeps &amp"
        );
        assert_eq!(
            read(&mut tokenizer, &["=1\">"]),
            ["<a href=?x&amp=1>", "EOF"]
        );
        assert!(tokenizer.take_errors().is_empty());
        assert_eq!(
            tokenizer.next_token(),
            None,
            "nothing after the end of the file"
        );
    }
}
