//! A collection runs only between machine transitions or observations.
//! During tracing the heap is immutable. All recursion through heap slots
//! goes through an explicit worklist, including cycles of generated elements.

use std::collections::HashSet;
use std::time::Instant;

use super::table::Marks;
use super::{
    Cell, CollectionId, Env, Generated, Generator, GeneratorId, Heap, Location, Scope, State, Task,
    Thunk, Update, Value,
};
use crate::statistics::HeapSize;

/// When to reclaim unreachable computations in an [evaluation](crate::Evaluation).
/// Explicit calls to [collect_garbage](crate::Evaluation::collect_garbage)
/// work with every policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CollectionPolicy {
    /// Adapt the interval to the size of the surviving heap.
    #[default]
    Automatic,
    /// Collect only when requested. Useful for comparing execution costs.
    Disabled,
    /// Collect before every interpreter transition. For small diagnostic
    /// and test workloads only.
    Stress,
}

// Even an empty live set needs room to compute before the next collection.
pub(super) const MIN_INTERVAL: usize = 4096;

/// Enumerate direct references without evaluating anything.
pub(crate) trait Trace {
    fn trace(&self, marker: &mut Marker);
}

enum Work {
    Cell(usize),
    Scope(usize),
    Generator(usize),
}

pub(crate) struct Marker {
    cells: Marks,
    scopes: Marks,
    generators: Marks,
    pending: Vec<Work>,
    records: HashSet<CollectionId>,
    pieces: HashSet<*const ()>,
}

impl Marker {
    fn new(heap: &Heap) -> Self {
        Self {
            cells: heap.cells.marks(),
            scopes: heap.scopes.marks(),
            generators: heap.generators.marks(),
            pending: Vec::new(),
            records: HashSet::new(),
            pieces: HashSet::new(),
        }
    }

    fn mark(&mut self, work: Work) {
        let fresh = match work {
            Work::Cell(i) => self.cells.insert(i),
            Work::Scope(i) => self.scopes.insert(i),
            Work::Generator(i) => self.generators.insert(i),
        };
        if fresh {
            self.pending.push(work);
        }
    }

    pub(crate) fn first_record(&mut self, id: CollectionId) -> bool {
        self.records.insert(id)
    }

    // Arc backing stores stay alive for the whole mark phase. A fresh
    // marker is used at each collection. These keys never get dereferenced.
    pub(crate) fn first_piece<T: ?Sized>(&mut self, piece: &std::sync::Arc<T>) -> bool {
        self.pieces.insert(std::sync::Arc::as_ptr(piece).cast())
    }

    fn sweep(self, heap: &mut Heap) {
        heap.cells.sweep(self.cells);
        heap.scopes.sweep(self.scopes);
        heap.generators.sweep(self.generators);
    }

    fn drain(&mut self, heap: &Heap) {
        while let Some(work) = self.pending.pop() {
            match work {
                Work::Cell(i) => heap.cells[i].trace(self),
                Work::Scope(i) => heap.scopes[i].trace(self),
                Work::Generator(i) => heap.generators[i].trace(self),
            }
        }
    }
}

impl Heap {
    fn size(&self) -> HeapSize {
        HeapSize {
            cells: self.cells.occupied(),
            scopes: self.scopes.occupied(),
            generators: self.generators.occupied(),
        }
    }

    pub fn statistics(&self) -> crate::Statistics {
        let mut stats = self.statistics;
        stats.heap = self.size();
        stats.peak_objects = stats.peak_objects.max(stats.heap.total());
        stats
    }

    pub fn due(&self) -> bool {
        match self.policy {
            CollectionPolicy::Automatic => self.remaining == 0,
            CollectionPolicy::Disabled => false,
            CollectionPolicy::Stress => true,
        }
    }

    pub fn collect(&mut self, active: impl FnOnce(&mut Marker)) {
        let start = Instant::now();
        let before = self.size().total();
        let mut marker = Marker::new(self);
        for root in self.roots.values() {
            root.trace(&mut marker);
        }
        active(&mut marker);
        marker.drain(self);

        marker.sweep(self);

        let live = self.size().total();
        self.remaining = live.max(MIN_INTERVAL);
        let stats = &mut self.statistics;
        stats.peak_objects = stats.peak_objects.max(before);
        stats.collections += 1;
        stats.objects_reclaimed += (before - live) as u64;
        stats.collection_time += start.elapsed();
    }
}

impl Trace for Value {
    fn trace(&self, marker: &mut Marker) {
        marker.mark(match self.location {
            Location::Cell(i) => Work::Cell(i),
            Location::Element(slot, _) => Work::Generator(slot.get() - 1),
        });
    }
}

impl Trace for GeneratorId {
    fn trace(&self, marker: &mut Marker) {
        marker.mark(Work::Generator(self.slot.get() - 1));
    }
}

impl Trace for Update {
    fn trace(&self, marker: &mut Marker) {
        marker.mark(Work::Cell(self.0));
    }
}

impl Trace for Env {
    fn trace(&self, marker: &mut Marker) {
        if let Some(i) = self.0 {
            marker.mark(Work::Scope(i));
        }
    }
}

impl Trace for Thunk {
    fn trace(&self, marker: &mut Marker) {
        self.env.trace(marker);
    }
}

impl Trace for Scope {
    fn trace(&self, marker: &mut Marker) {
        let Self { parent, bindings } = self;
        parent.trace(marker);
        for value in bindings.values() {
            value.trace(marker);
        }
    }
}

impl Trace for Cell {
    fn trace(&self, marker: &mut Marker) {
        // Cancellation may restore an evaluating task to Suspended.
        match &self.state {
            State::Suspended(task) | State::Evaluating(task) => match task {
                Task::Expression(env) => env.trace(marker),
                Task::Generate(function, _) => function.trace(marker),
            },
            State::Ready(Ok(data)) => data.trace(marker),
            State::Ready(Err(_)) => {},
        }
    }
}

impl Trace for Generated {
    fn trace(&self, marker: &mut Marker) {
        let Self {
            site: _,
            source,
            elements,
        } = self;
        match source {
            Generator::Calls { function, len: _ } => function.trace(marker),
            Generator::Entries(record) => record.trace(marker),
            Generator::CodePoints(_) => {},
        }
        // Per-index results, including failures, belong to the generator.
        // Never enumerate the logical length or materialize a new element.
        for &i in elements.values() {
            marker.mark(Work::Cell(i));
        }
    }
}
