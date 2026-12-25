//! The document tree (DOM) of the engine. Its nodes are objects of the heap of
//! `anticenter-gc` (AC52): a node lives as long as a document, a script or
//! another live object reaches it, and the links between nodes are handles.
//!
//! The functions of [`tree`] take the heap and keep every link of the tree in
//! step. They make the trees the HTML parser builds; the checks the DOM asks
//! of a script's `insertBefore()` belong to the script API.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod node;
pub mod tree;

pub use node::{Attribute, DocumentType, Element, Namespace, Node, NodeKind, QuirksMode};

#[cfg(test)]
mod tests;
