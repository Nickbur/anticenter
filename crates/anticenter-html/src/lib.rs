//! The HTML parser of the engine, as the WHATWG HTML Standard defines it
//! (spec 3.1, stage 1). The [`Tokenizer`] turns code units into tokens
//! (section 13.2.5 of the standard); tree construction builds the DOM of
//! `anticenter-dom` from them; [`sniff_encoding`] finds the encoding of a
//! document's bytes before they are decoded.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod encoding;
mod entities;
mod tables;
mod tokenizer;
mod tree_builder;

pub use encoding::{Confidence, sniff_encoding};
pub use tokenizer::{Doctype, State, Tag, Token, Tokenizer};
pub use tree_builder::{parse_document, parse_document_bytes, parse_fragment};
