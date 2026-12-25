//! How the collector learns what an object holds.

use crate::heap::Gc;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::any::TypeId;

/// A handle with its type erased: the space of its type, its slot and the
/// generation it was made in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub space: usize,
    pub index: u32,
    pub generation: u32,
}

/// What every object in the heap does: hands the tracer each handle it holds,
/// so that what it holds lives as long as it does.
pub trait Trace {
    fn trace(&self, tracer: &mut Tracer<'_>);
}

/// Collects the handles an object hands over during a collection.
pub struct Tracer<'a> {
    pub(crate) kinds: &'a BTreeMap<TypeId, usize>,
    pub(crate) work: &'a mut Vec<Edge>,
}

impl Tracer<'_> {
    /// `gc` is held by the object being traced.
    pub fn edge<T: 'static>(&mut self, gc: Gc<T>) {
        // A handle exists only once its type has a space: `Heap::alloc` made it.
        let space = self.kinds[&TypeId::of::<T>()];
        self.work.push(gc.edge(space));
    }
}

impl<T: 'static> Trace for Gc<T> {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        tracer.edge(*self);
    }
}

impl<T: Trace> Trace for Option<T> {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        if let Some(value) = self {
            value.trace(tracer);
        }
    }
}

impl<T: Trace> Trace for Vec<T> {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        for value in self {
            value.trace(tracer);
        }
    }
}
