//! The judge of the tokenizer (spec 8): every case of the tokenizer suite of
//! html5lib-tests, which `scripts/suites.mjs` fetches into `suites/`.
//!
//! Each case runs twice: its input at once, and one code unit at a time, as
//! the slowest network would bring it. A case passes when both give its
//! tokens and its parse errors, compared by code in any order: the suite
//! also gives each error's position, which the tokenizer does not report.

use anticenter_html::{State, Token, Tokenizer};
use anticenter_string::Str;
use serde_json::Value;
use std::path::PathBuf;

/// A token as the suite writes it: characters run together, attributes by
/// name.
#[derive(Debug, PartialEq)]
enum Expected {
    Doctype(Option<Vec<u16>>, Option<Vec<u16>>, Option<Vec<u16>>, bool),
    StartTag(Vec<u16>, Vec<(Vec<u16>, Vec<u16>)>, bool),
    EndTag(Vec<u16>),
    Comment(Vec<u16>),
    ProcessingInstruction(Vec<u16>, Vec<u16>),
    Characters(Vec<u16>),
}

fn suite() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../suites/html5lib-tests/tokenizer")
}

/// The code units of `text`; a double escaped case writes some of them as
/// `\uXXXX`, lone surrogates among them.
fn units(text: &str, double_escaped: bool) -> Vec<u16> {
    let units: Vec<u16> = text.encode_utf16().collect();
    if !double_escaped {
        return units;
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < units.len() {
        let escape = units[at] == u16::from(b'\\') && units.get(at + 1) == Some(&u16::from(b'u'));
        if escape && at + 6 <= units.len() {
            let hex = String::from_utf16(&units[at + 2..at + 6]).expect("hex digits");
            if let Ok(unit) = u16::from_str_radix(&hex, 16) {
                out.push(unit);
                at += 6;
                continue;
            }
        }
        out.push(units[at]);
        at += 1;
    }
    out
}

fn text(value: &Value, double_escaped: bool) -> Option<Vec<u16>> {
    value.as_str().map(|text| units(text, double_escaped))
}

fn expected(output: &Value, double_escaped: bool) -> Vec<Expected> {
    let mut tokens = Vec::new();
    for token in output.as_array().expect("an output list") {
        let token = token.as_array().expect("a token");
        let field = |at: usize| text(&token[at], double_escaped);
        let next = match token[0].as_str().expect("a token kind") {
            "DOCTYPE" => Expected::Doctype(
                field(1),
                field(2),
                field(3),
                token[4].as_bool() == Some(false),
            ),
            "StartTag" => {
                let mut attributes: Vec<(Vec<u16>, Vec<u16>)> = token[2]
                    .as_object()
                    .expect("attributes")
                    .iter()
                    .map(|(name, value)| {
                        (
                            units(name, double_escaped),
                            text(value, double_escaped).unwrap(),
                        )
                    })
                    .collect();
                attributes.sort();
                let self_closing = token.get(3).and_then(Value::as_bool) == Some(true);
                Expected::StartTag(field(1).unwrap(), attributes, self_closing)
            }
            "EndTag" => Expected::EndTag(field(1).unwrap()),
            "Comment" => Expected::Comment(field(1).unwrap()),
            "ProcessingInstruction" => {
                Expected::ProcessingInstruction(field(1).unwrap(), field(2).unwrap())
            }
            "Character" => Expected::Characters(field(1).unwrap()),
            kind => panic!("a token of kind {kind}"),
        };
        tokens.push(next);
    }
    tokens
}

fn owned(text: &Str) -> Vec<u16> {
    text.units().collect()
}

/// What the tokenizer gives for `input`, fed in pieces of `piece` units.
fn run(
    input: &[u16],
    state: State,
    last_start_tag: Option<&str>,
    piece: usize,
) -> (Vec<Expected>, Vec<&'static str>) {
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_state(state);
    if let Some(name) = last_start_tag {
        tokenizer.set_last_start_tag(&Str::from(name));
    }
    let mut tokens = Vec::new();
    let take = |tokenizer: &mut Tokenizer, tokens: &mut Vec<Expected>| {
        while let Some(token) = tokenizer.next_token() {
            let next = match token {
                Token::Doctype(doctype) => Expected::Doctype(
                    doctype.name.as_ref().map(owned),
                    doctype.public_id.as_ref().map(owned),
                    doctype.system_id.as_ref().map(owned),
                    doctype.force_quirks,
                ),
                Token::StartTag(tag) => {
                    let mut attributes: Vec<_> = tag
                        .attributes
                        .iter()
                        .map(|(name, value)| (owned(name), owned(value)))
                        .collect();
                    attributes.sort();
                    Expected::StartTag(owned(&tag.name), attributes, tag.self_closing)
                }
                Token::EndTag(tag) => Expected::EndTag(owned(&tag.name)),
                Token::Comment(data) => Expected::Comment(owned(&data)),
                Token::ProcessingInstruction { target, data } => {
                    Expected::ProcessingInstruction(owned(&target), owned(&data))
                }
                Token::Character(point) => {
                    let mut units = Vec::new();
                    match u16::try_from(point) {
                        Ok(unit) => units.push(unit),
                        Err(_) => units.extend(
                            char::from_u32(point)
                                .unwrap()
                                .encode_utf16(&mut [0; 2])
                                .iter(),
                        ),
                    }
                    if let Some(Expected::Characters(run)) = tokens.last_mut() {
                        run.extend(units);
                        continue;
                    }
                    Expected::Characters(units)
                }
                Token::Eof => continue,
            };
            tokens.push(next);
        }
    };
    for chunk in input.chunks(piece.max(1)) {
        tokenizer.push(chunk);
        take(&mut tokenizer, &mut tokens);
    }
    tokenizer.finish();
    take(&mut tokenizer, &mut tokens);
    let mut errors = tokenizer.take_errors();
    errors.sort();
    (tokens, errors)
}

fn state(name: &str) -> State {
    match name {
        "Data state" => State::Data,
        "PLAINTEXT state" => State::Plaintext,
        "RCDATA state" => State::Rcdata,
        "RAWTEXT state" => State::Rawtext,
        "Script data state" => State::ScriptData,
        "CDATA section state" => State::CdataSection,
        other => panic!("an initial state the judge does not know: {other}"),
    }
}

#[test]
fn every_case_of_the_html5lib_tokenizer_suite_passes() {
    let folder = suite();
    assert!(
        folder.is_dir(),
        "{} is missing: run `node scripts/suites.mjs`",
        folder.display()
    );
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "test")
        })
        .collect();
    files.sort();
    let (mut cases, mut failures) = (0, Vec::new());
    for file in &files {
        let suite: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        for case in suite["tests"].as_array().into_iter().flatten() {
            let double_escaped = case["doubleEscaped"].as_bool() == Some(true);
            let input = units(case["input"].as_str().unwrap(), double_escaped);
            let want = expected(&case["output"], double_escaped);
            let mut want_errors: Vec<&str> = case["errors"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|error| error["code"].as_str().unwrap())
                .collect();
            want_errors.sort();
            let last_start_tag = case["lastStartTag"].as_str();
            let states: Vec<State> = match case["initialStates"].as_array() {
                Some(states) => states
                    .iter()
                    .map(|name| state(name.as_str().unwrap()))
                    .collect(),
                None => vec![State::Data],
            };
            for initial in states {
                cases += 1;
                for piece in [input.len(), 1] {
                    let (tokens, errors) = run(&input, initial, last_start_tag, piece);
                    if tokens != want || errors != want_errors {
                        failures.push(format!(
                            "{name}: {} ({initial:?}, pieces of {piece})\n  want {want:?} {want_errors:?}\n  got  {tokens:?} {errors:?}",
                            case["description"].as_str().unwrap_or("?")
                        ));
                        break;
                    }
                }
            }
        }
    }
    assert!(cases > 6000, "only {cases} cases were found");
    assert!(
        failures.is_empty(),
        "{} of {cases} cases failed:\n{}",
        failures.len(),
        failures
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
