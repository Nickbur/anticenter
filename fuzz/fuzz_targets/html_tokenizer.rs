//! Fuzz target: the HTML tokenizer (`anticenter_html::Tokenizer`).
//!
//! The first byte picks the state the tokenizer starts in, as the tree builder
//! sets it for `<title>`, `<style>`, `<script>` and `<plaintext>`, and whether
//! CDATA sections open (foreign content); the second picks where the input is
//! cut in two. The rest, two bytes to a code unit, is the input: lone
//! surrogates included. Invariant: the input fed at once and fed in two pieces,
//! as the network may bring it, gives the same tokens and the same errors.

#![no_main]

use anticenter_html::{State, Token, Tokenizer};
use anticenter_string::Str;
use libfuzzer_sys::fuzz_target;

const STARTS: [(State, &str); 5] = [
    (State::Data, "div"),
    (State::Rcdata, "title"),
    (State::Rawtext, "style"),
    (State::ScriptData, "script"),
    (State::Plaintext, "plaintext"),
];

fn tokenizer(start: u8) -> Tokenizer {
    let (state, tag) = STARTS[usize::from(start >> 1) % STARTS.len()];
    let mut tokenizer = Tokenizer::new();
    tokenizer.set_state(state);
    tokenizer.set_last_start_tag(&Str::from(tag));
    tokenizer.set_foreign(start & 1 == 1);
    tokenizer
}

fn drain(tokenizer: &mut Tokenizer, tokens: &mut Vec<Token>) {
    while let Some(token) = tokenizer.next_token() {
        tokens.push(token);
    }
}

fn errors(tokenizer: &mut Tokenizer) -> Vec<&'static str> {
    let mut errors = tokenizer.take_errors();
    errors.sort_unstable();
    errors
}

fuzz_target!(|data: &[u8]| {
    let [start, cut, rest @ ..] = data else {
        return;
    };
    let units: Vec<u16> = rest
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .collect();
    let cut = usize::from(*cut) % (units.len() + 1);

    let mut whole = tokenizer(*start);
    let mut at_once = Vec::new();
    whole.push(&units);
    whole.finish();
    drain(&mut whole, &mut at_once);

    let mut pieces = tokenizer(*start);
    let mut in_two = Vec::new();
    pieces.push(&units[..cut]);
    drain(&mut pieces, &mut in_two);
    pieces.push(&units[cut..]);
    pieces.finish();
    drain(&mut pieces, &mut in_two);

    assert_eq!(at_once.last(), Some(&Token::Eof));
    assert_eq!(at_once, in_two);
    assert_eq!(errors(&mut whole), errors(&mut pieces));
});
