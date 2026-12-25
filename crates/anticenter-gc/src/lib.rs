//! The garbage collector of the engine (spec 3.1, AC52): one heap per renderer
//! process for the DOM and, once the JS engine is written, for JavaScript, so
//! that a node lives exactly as long as a document or a script can reach it.
//!
//! Objects are named by [`Gc`] handles: an index and a generation. A handle of
//! a freed object is caught when it is used, never confused with the object
//! that took its place. The heap collects only when its embedder calls
//! [`Heap::collect`] at a safe point, and it finds the living from precise
//! roots, never by scanning the stack: between two collections a `Gc` held
//! anywhere stays valid, and one kept across a collection is held as a
//! [`Root`] or reached from a rooted object.

#![cfg_attr(not(test), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

mod heap;
mod roots;
mod trace;

#[cfg(test)]
mod tests;

pub use heap::{Gc, Heap};
pub use roots::Root;
pub use trace::{Trace, Tracer};
