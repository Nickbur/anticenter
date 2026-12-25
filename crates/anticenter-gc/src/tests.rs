//! The collector as the DOM and the JS engine see it: what lives, what dies,
//! and the handles that outlive their objects.

use crate::{Gc, Heap, Trace, Tracer};
use std::collections::HashSet;

/// A node of a test graph: a name, the nodes it holds and a leaf.
struct Node {
    name: &'static str,
    next: Vec<Gc<Node>>,
    leaf: Option<Gc<Leaf>>,
}

/// An object of a second type, which nodes hold.
struct Leaf(u32);

impl Trace for Node {
    fn trace(&self, tracer: &mut Tracer<'_>) {
        self.next.trace(tracer);
        self.leaf.trace(tracer);
    }
}

impl Trace for Leaf {
    fn trace(&self, _: &mut Tracer<'_>) {}
}

fn node(heap: &mut Heap, name: &'static str) -> Gc<Node> {
    heap.alloc(Node {
        name,
        next: Vec::new(),
        leaf: None,
    })
}

fn link(heap: &mut Heap, from: Gc<Node>, to: Gc<Node>) {
    heap.get_mut(from).next.push(to);
}

/// `Clone::clone` as a generic caller reaches it, though `Gc` is `Copy`.
fn cloned<T: Clone>(value: &T) -> T {
    value.clone()
}

#[test]
fn what_a_root_reaches_lives_and_the_rest_dies() {
    let mut heap = Heap::new();
    let document = node(&mut heap, "document");
    let body = node(&mut heap, "body");
    let detached = node(&mut heap, "p");
    link(&mut heap, document, body);
    let root = heap.root(document);
    assert_eq!(heap.collect(), 1);
    assert!(heap.is_alive(document) && heap.is_alive(body));
    assert!(!heap.is_alive(detached));
    assert_eq!(heap.live::<Node>(), 2);
    assert_eq!(heap.get(root.get()).name, "document");
}

#[test]
fn a_cycle_nobody_reaches_dies_whole() {
    // A button and the listener that removes it hold each other.
    let mut heap = Heap::new();
    let button = node(&mut heap, "button");
    let listener = node(&mut heap, "listener");
    link(&mut heap, button, listener);
    link(&mut heap, listener, button);
    let root = heap.root(button);
    assert_eq!(heap.collect(), 0, "rooted, the cycle lives");
    drop(root);
    assert_eq!(heap.collect(), 2);
    assert_eq!(heap.live::<Node>(), 0);
}

#[test]
fn objects_of_another_type_live_through_the_objects_that_hold_them() {
    let mut heap = Heap::new();
    let text = node(&mut heap, "text");
    let kept = heap.alloc(Leaf(7));
    let lost = heap.alloc(Leaf(8));
    heap.get_mut(text).leaf = Some(kept);
    let _root = heap.root(text);
    assert_eq!(heap.collect(), 1);
    assert_eq!(heap.get(kept).0, 7);
    assert!(!heap.is_alive(lost));
    assert_eq!(heap.live::<Leaf>(), 1);
}

#[test]
fn a_freed_slot_takes_a_new_object_that_the_old_handle_does_not_name() {
    let mut heap = Heap::new();
    let old = node(&mut heap, "old");
    heap.collect();
    let new = node(&mut heap, "new");
    assert_ne!(old, new);
    assert!(!heap.is_alive(old));
    assert_eq!(heap.get(new).name, "new");
    assert_eq!(format!("{old:?} {new:?}"), "Gc(0:0) Gc(0:1)");
}

#[test]
fn a_held_handle_of_a_freed_object_keeps_nothing_alive() {
    let mut heap = Heap::new();
    let gone = node(&mut heap, "gone");
    heap.collect();
    let holder = node(&mut heap, "holder");
    link(&mut heap, holder, gone);
    let _root = heap.root(holder);
    assert_eq!(heap.collect(), 0);
    assert!(!heap.is_alive(gone));
}

#[test]
#[should_panic(expected = "Gc(0:0) outlived its object")]
fn reading_through_a_handle_of_a_freed_object_panics() {
    let mut heap = Heap::new();
    let gone = node(&mut heap, "gone");
    heap.collect();
    heap.get(gone);
}

#[test]
#[should_panic(expected = "outlived its object")]
fn changing_through_a_handle_of_a_freed_object_panics() {
    let mut heap = Heap::new();
    let gone = node(&mut heap, "gone");
    heap.collect();
    heap.get_mut(gone).name = "back";
}

#[test]
#[should_panic(expected = "outlived its object")]
fn a_handle_from_another_heap_names_nothing_here() {
    let mut other = Heap::new();
    let leaf = other.alloc(Leaf(1));
    let mut heap = Heap::new();
    assert!(!heap.is_alive(leaf));
    assert_eq!(heap.live::<Leaf>(), 0);
    heap.get_mut(leaf).0 = 2;
}

#[test]
#[should_panic(expected = "can't be rooted: its object was freed")]
fn a_handle_of_a_freed_object_can_not_be_rooted() {
    let mut heap = Heap::new();
    let gone = node(&mut heap, "gone");
    heap.collect();
    heap.root(gone);
}

#[test]
fn a_clone_of_a_root_holds_the_object_on_its_own() {
    let mut heap = Heap::new();
    let window = node(&mut heap, "window");
    let first = heap.root(window);
    let second = first.clone();
    drop(first);
    heap.collect();
    assert!(heap.is_alive(window));
    drop(second);
    heap.collect();
    assert!(!heap.is_alive(window));
}

#[test]
fn a_dropped_root_leaves_its_place_to_the_next() {
    let mut heap = Heap::new();
    let left = node(&mut heap, "left");
    let kept = node(&mut heap, "kept");
    drop(heap.root(left));
    let root = heap.root(kept);
    assert_eq!(heap.collect(), 1);
    assert!(heap.is_alive(root.get()));
    assert!(!heap.is_alive(left));
}

#[test]
fn the_heap_counts_what_was_made_since_the_last_collection() {
    let mut heap = Heap::new();
    node(&mut heap, "a");
    node(&mut heap, "b");
    assert_eq!(heap.allocated_since_collection(), 2);
    heap.collect();
    assert_eq!(heap.allocated_since_collection(), 0);
}

#[test]
fn handles_are_equal_and_hash_by_the_object_they_name() {
    let mut heap = Heap::new();
    let a = node(&mut heap, "a");
    let b = node(&mut heap, "b");
    let set: HashSet<Gc<Node>> = [a, cloned(&a), b].into_iter().collect();
    assert_eq!(set.len(), 2);
    assert_eq!(cloned(&a), a);
}
