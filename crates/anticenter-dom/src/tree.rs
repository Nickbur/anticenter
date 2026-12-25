//! Putting nodes into trees and taking them out, with every link kept in step:
//! a parent knows its first and last child, each child its parent and both
//! siblings, so that inserting and removing anywhere costs the same.

use crate::node::Node;
use anticenter_gc::{Gc, Heap};

/// Puts `child` into `parent` before `before`, or last when `before` is
/// `None`. A child that has a parent leaves it first.
pub fn insert(heap: &mut Heap, parent: Gc<Node>, child: Gc<Node>, before: Option<Gc<Node>>) {
    remove(heap, child);
    let previous = match before {
        Some(before) => {
            let node = heap.get(before);
            assert_eq!(
                node.parent,
                Some(parent),
                "{before:?} is not a child of {parent:?}"
            );
            node.previous_sibling
        }
        None => heap.get(parent).last_child,
    };
    let node = heap.get_mut(child);
    node.parent = Some(parent);
    node.previous_sibling = previous;
    node.next_sibling = before;
    match previous {
        Some(previous) => heap.get_mut(previous).next_sibling = Some(child),
        None => heap.get_mut(parent).first_child = Some(child),
    }
    match before {
        Some(before) => heap.get_mut(before).previous_sibling = Some(child),
        None => heap.get_mut(parent).last_child = Some(child),
    }
}

/// Puts `child` last in `parent`.
pub fn append(heap: &mut Heap, parent: Gc<Node>, child: Gc<Node>) {
    insert(heap, parent, child, None);
}

/// Takes `node` out of its parent; a node without one stays as it is.
pub fn remove(heap: &mut Heap, node: Gc<Node>) {
    let removed = heap.get(node);
    let (parent, previous, next) = (
        removed.parent,
        removed.previous_sibling,
        removed.next_sibling,
    );
    let Some(parent) = parent else {
        return;
    };
    match previous {
        Some(previous) => heap.get_mut(previous).next_sibling = next,
        None => heap.get_mut(parent).first_child = next,
    }
    match next {
        Some(next) => heap.get_mut(next).previous_sibling = previous,
        None => heap.get_mut(parent).last_child = previous,
    }
    let removed = heap.get_mut(node);
    removed.parent = None;
    removed.previous_sibling = None;
    removed.next_sibling = None;
}

/// Moves every child of `from` to the end of `to`, in order: the adoption
/// agency of the HTML parser does it.
pub fn move_children(heap: &mut Heap, from: Gc<Node>, to: Gc<Node>) {
    while let Some(child) = heap.get(from).first_child {
        append(heap, to, child);
    }
}

/// The children of `parent`, first to last.
pub fn children(heap: &Heap, parent: Gc<Node>) -> Children<'_> {
    Children {
        heap,
        next: heap.get(parent).first_child,
    }
}

pub struct Children<'a> {
    heap: &'a Heap,
    next: Option<Gc<Node>>,
}

impl Iterator for Children<'_> {
    type Item = Gc<Node>;

    fn next(&mut self) -> Option<Gc<Node>> {
        let node = self.next?;
        self.next = self.heap.get(node).next_sibling;
        Some(node)
    }
}
