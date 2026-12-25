//! Handles kept across collections.

use crate::heap::Gc;
use crate::trace::Edge;
use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;

/// The roots of a heap, shared with every [`Root`] so that dropping one takes
/// it off without reaching the heap.
pub(crate) type Roots = Rc<RefCell<RootTable>>;

#[derive(Default)]
pub(crate) struct RootTable {
    slots: Vec<Option<Edge>>,
    free: Vec<usize>,
}

impl RootTable {
    fn add(&mut self, edge: Edge) -> usize {
        match self.free.pop() {
            Some(at) => {
                self.slots[at] = Some(edge);
                at
            }
            None => {
                self.slots.push(Some(edge));
                self.slots.len() - 1
            }
        }
    }

    fn remove(&mut self, at: usize) {
        self.slots[at] = None;
        self.free.push(at);
    }

    /// Where a collection starts.
    pub fn edges(&self) -> impl Iterator<Item = Edge> + '_ {
        self.slots.iter().flatten().copied()
    }
}

/// A handle that keeps its object alive across collections, until it is
/// dropped. A clone is a root of its own.
pub struct Root<T> {
    table: Roots,
    at: usize,
    edge: Edge,
    gc: Gc<T>,
}

impl<T> Root<T> {
    pub(crate) fn new(table: Roots, edge: Edge, gc: Gc<T>) -> Root<T> {
        let at = table.borrow_mut().add(edge);
        Root {
            table,
            at,
            edge,
            gc,
        }
    }

    /// The handle, valid while this root is held.
    pub fn get(&self) -> Gc<T> {
        self.gc
    }
}

impl<T> Clone for Root<T> {
    fn clone(&self) -> Root<T> {
        Root::new(self.table.clone(), self.edge, self.gc)
    }
}

impl<T> Drop for Root<T> {
    fn drop(&mut self) {
        self.table.borrow_mut().remove(self.at);
    }
}
