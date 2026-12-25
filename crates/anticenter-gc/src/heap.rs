//! The heap: a space of slots for each type of object, and the collection.

use crate::roots::{Root, Roots};
use crate::trace::{Edge, Trace, Tracer};
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::any::{Any, TypeId};
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;

/// The name of an object of type `T` in a [`Heap`]. Copying it copies the
/// name, not the object.
pub struct Gc<T> {
    index: u32,
    generation: u32,
    // A name of a T, not a T: copyable whatever T is, and owning nothing.
    kind: PhantomData<fn() -> T>,
}

impl<T> Gc<T> {
    fn new(index: u32, generation: u32) -> Gc<T> {
        Gc {
            index,
            generation,
            kind: PhantomData,
        }
    }

    pub(crate) fn edge(self, space: usize) -> Edge {
        Edge {
            space,
            index: self.index,
            generation: self.generation,
        }
    }
}

impl<T> Clone for Gc<T> {
    fn clone(&self) -> Gc<T> {
        *self
    }
}

impl<T> Copy for Gc<T> {}

impl<T> PartialEq for Gc<T> {
    fn eq(&self, other: &Gc<T>) -> bool {
        (self.index, self.generation) == (other.index, other.generation)
    }
}

impl<T> Eq for Gc<T> {}

impl<T> Hash for Gc<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self.index, self.generation).hash(state);
    }
}

impl<T> fmt::Debug for Gc<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Gc({}:{})", self.index, self.generation)
    }
}

struct Slot<T> {
    generation: u32,
    marked: bool,
    value: Option<T>,
}

/// The objects of one type.
struct Space<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    live: usize,
}

impl<T> Default for Space<T> {
    fn default() -> Space<T> {
        Space {
            slots: Vec::new(),
            free: Vec::new(),
            live: 0,
        }
    }
}

impl<T> Space<T> {
    fn insert(&mut self, value: T) -> Gc<T> {
        self.live += 1;
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);
            return Gc::new(index, slot.generation);
        }
        let index = u32::try_from(self.slots.len()).expect("fewer than 2^32 objects of one type");
        self.slots.push(Slot {
            generation: 0,
            marked: false,
            value: Some(value),
        });
        Gc::new(index, 0)
    }

    fn get(&self, gc: Gc<T>) -> Option<&T> {
        self.slots
            .get(gc.index as usize)
            .filter(|slot| slot.generation == gc.generation)?
            .value
            .as_ref()
    }

    fn get_mut(&mut self, gc: Gc<T>) -> Option<&mut T> {
        self.slots
            .get_mut(gc.index as usize)
            .filter(|slot| slot.generation == gc.generation)?
            .value
            .as_mut()
    }
}

/// A space with its type erased, as the collection walks all of them.
trait Erased {
    /// Marks the object if it is alive and not marked yet; true when this
    /// call marked it, so that it is traced once.
    fn mark(&mut self, index: u32, generation: u32) -> bool;
    fn trace(&self, index: u32, tracer: &mut Tracer<'_>);
    /// Frees what is not marked and clears the marks; returns how many died.
    fn sweep(&mut self) -> usize;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T: Trace + 'static> Erased for Space<T> {
    fn mark(&mut self, index: u32, generation: u32) -> bool {
        // A handle that outlived its object marks nothing: using it panics.
        let Some(slot) = self
            .slots
            .get_mut(index as usize)
            .filter(|slot| slot.generation == generation && slot.value.is_some())
        else {
            return false;
        };
        !core::mem::replace(&mut slot.marked, true)
    }

    fn trace(&self, index: u32, tracer: &mut Tracer<'_>) {
        self.slots[index as usize].value.trace(tracer);
    }

    fn sweep(&mut self) -> usize {
        let mut died = 0;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if core::mem::replace(&mut slot.marked, false) || slot.value.take().is_none() {
                continue;
            }
            died += 1;
            // The last generation of a slot is its end: reused, a handle of
            // that generation would name the next object.
            if let Some(next) = slot.generation.checked_add(1) {
                slot.generation = next;
                self.free.push(index as u32);
            }
        }
        self.live -= died;
        died
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The heap of a renderer process.
#[derive(Default)]
pub struct Heap {
    spaces: Vec<Box<dyn Erased>>,
    /// The space of each type, by its place in `spaces`.
    kinds: BTreeMap<TypeId, usize>,
    roots: Roots,
    allocated: usize,
}

impl Heap {
    pub fn new() -> Heap {
        Heap::default()
    }

    /// Puts `value` in the heap. It lives until the first collection that
    /// cannot reach it.
    pub fn alloc<T: Trace + 'static>(&mut self, value: T) -> Gc<T> {
        self.allocated += 1;
        let next = self.spaces.len();
        let at = *self.kinds.entry(TypeId::of::<T>()).or_insert(next);
        if at == next {
            self.spaces.push(Box::new(Space::<T>::default()));
        }
        self.spaces[at]
            .as_any_mut()
            .downcast_mut::<Space<T>>()
            .expect("a space holds the type it was made for")
            .insert(value)
    }

    fn space<T: 'static>(&self) -> Option<&Space<T>> {
        let at = *self.kinds.get(&TypeId::of::<T>())?;
        self.spaces[at].as_any().downcast_ref()
    }

    /// Whether `gc` still names its object.
    pub fn is_alive<T: 'static>(&self, gc: Gc<T>) -> bool {
        self.space::<T>().and_then(|space| space.get(gc)).is_some()
    }

    /// The object `gc` names. Panics if it was freed: a handle kept across a
    /// collection must be rooted or reached from a rooted object.
    pub fn get<T: 'static>(&self, gc: Gc<T>) -> &T {
        self.space::<T>()
            .and_then(|space| space.get(gc))
            .unwrap_or_else(|| outlived(gc))
    }

    /// The same as [`Heap::get`], to change the object.
    pub fn get_mut<T: 'static>(&mut self, gc: Gc<T>) -> &mut T {
        let at = self.kinds.get(&TypeId::of::<T>()).copied();
        at.and_then(|at| self.spaces[at].as_any_mut().downcast_mut::<Space<T>>())
            .and_then(|space| space.get_mut(gc))
            .unwrap_or_else(|| outlived(gc))
    }

    /// Keeps the object of `gc` alive until the root is dropped.
    pub fn root<T: 'static>(&self, gc: Gc<T>) -> Root<T> {
        assert!(
            self.is_alive(gc),
            "{gc:?} can't be rooted: its object was freed"
        );
        let edge = gc.edge(self.kinds[&TypeId::of::<T>()]);
        Root::new(self.roots.clone(), edge, gc)
    }

    /// How many objects of type `T` are alive.
    pub fn live<T: 'static>(&self) -> usize {
        self.space::<T>().map_or(0, |space| space.live)
    }

    /// How many objects were made since the last collection: what the
    /// embedder weighs to decide when the next one is worth it.
    pub fn allocated_since_collection(&self) -> usize {
        self.allocated
    }

    /// Frees every object the roots can't reach; returns how many. Call it at
    /// a safe point only: a handle held outside the heap and not rooted is
    /// not a root.
    pub fn collect(&mut self) -> usize {
        let mut work: Vec<Edge> = self.roots.borrow().edges().collect();
        let spaces = &mut self.spaces;
        let kinds = &self.kinds;
        while let Some(edge) = work.pop() {
            let space = &mut spaces[edge.space];
            if space.mark(edge.index, edge.generation) {
                space.trace(
                    edge.index,
                    &mut Tracer {
                        kinds,
                        work: &mut work,
                    },
                );
            }
        }
        self.allocated = 0;
        self.spaces.iter_mut().map(|space| space.sweep()).sum()
    }
}

fn outlived<T, R>(gc: Gc<T>) -> R {
    panic!("{gc:?} outlived its object: hold it as a Root across a collection")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Cell;

    impl Trace for Cell {
        fn trace(&self, _: &mut Tracer<'_>) {}
    }

    #[test]
    fn a_slot_at_its_last_generation_is_retired_not_reused() {
        let mut space = Space::default();
        let first = space.insert(Cell);
        let (kinds, mut work) = (BTreeMap::new(), Vec::new());
        space.trace(
            first.index,
            &mut Tracer {
                kinds: &kinds,
                work: &mut work,
            },
        );
        assert!(work.is_empty(), "a cell holds nothing");
        space.slots[0].generation = u32::MAX;
        assert_eq!(space.sweep(), 1);
        let next = space.insert(Cell);
        assert_ne!(next.index, first.index);
        assert_eq!(space.slots.len(), 2);
    }
}
