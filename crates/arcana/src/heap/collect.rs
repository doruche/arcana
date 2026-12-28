//! A collection runs only between machine transitions or observations.
//! During tracing the heap is immutable. All recursion through heap slots
//! goes through an explicit worklist, including cycles of generated elements.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;

use super::table::Marks;
use super::{
    Cell, CellId, Env, Generated, Generator, GeneratorId, Handle, Heap, Location, State, Task,
    Update,
};
use crate::statistics::HeapSize;

/// When to reclaim unreachable computations in an [evaluation](crate::Evaluation).
/// Explicit calls to [collect_garbage](crate::Evaluation::collect_garbage)
/// work with every policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CollectionPolicy {
    /// Adapt to allocation pressure and the cost of tracing the live heap.
    #[default]
    Automatic,
    /// Collect only when requested. Useful for comparing execution costs.
    Disabled,
    /// Collect before every interpreter transition. For small diagnostic
    /// and test workloads only.
    Stress,
}

// Even an empty live set needs room to compute before the next collection.
const MIN_INTERVAL: usize = 4096;
const MIN_BYTES: usize = 1024 * 1024;

// Large native buffers and many small objects put different kinds of
// pressure on the heap. Neither allowance is a hard allocation limit.
pub(super) struct Allowance {
    objects: usize,
    bytes: usize,
}

impl Allowance {
    pub(super) fn new(objects: usize, bytes: usize) -> Self {
        let objects = objects.max(MIN_INTERVAL);
        let bytes = bytes.max(MIN_BYTES).max(objects.saturating_mul(128));
        Self { objects, bytes }
    }

    pub(super) fn object(&mut self) {
        self.objects = self.objects.saturating_sub(1);
    }

    pub(super) fn buffer(&mut self, bytes: usize) {
        self.bytes = self.bytes.saturating_sub(bytes);
    }

    #[cfg(test)]
    pub(super) fn bytes_left(&self) -> usize {
        self.bytes
    }
}

/// Enumerate direct references without evaluating anything.
pub(crate) trait Trace {
    fn trace(&self, marker: &mut Marker);
}

enum Work {
    Cell(usize),
    EnvNode(usize),
    Generator(usize),
}

pub(crate) struct Marker {
    cells: Marks,
    env_nodes: Marks,
    generators: Marks,
    pending: Vec<Work>,
    scans: usize,
    buffer_bytes: usize,
    shared: HashSet<*const ()>,
}

impl Marker {
    fn new(heap: &Heap) -> Self {
        Self {
            cells: heap.cells.marks(),
            env_nodes: heap.environments.marks(),
            generators: heap.generators.marks(),
            pending: Vec::new(),
            scans: 0,
            buffer_bytes: 0,
            shared: HashSet::new(),
        }
    }

    fn mark(&mut self, work: Work) {
        self.scans += 1;
        let fresh = match work {
            Work::Cell(i) => self.cells.insert(i),
            Work::EnvNode(i) => self.env_nodes.insert(i),
            Work::Generator(i) => self.generators.insert(i),
        };
        if fresh {
            self.pending.push(work);
        }
    }

    // Arc backing stores stay alive for the whole mark phase. A fresh
    // marker is used at each collection. These keys never get dereferenced.
    pub(crate) fn first_visit<T: ?Sized>(&mut self, allocation: &Arc<T>) -> bool {
        // A uniquely held piece cannot form a shared subtree by itself.
        // If an external clone is dropped during marking, a redundant
        // visit is harmless.
        if Arc::strong_count(allocation) > 1 && !self.shared.insert(Arc::as_ptr(allocation).cast())
        {
            return false;
        }
        self.scans += 1;
        true
    }

    // Small scalars are already covered by the per-object allowance.
    // Avoid an extra hash table entry for each one.
    pub(crate) fn scalar<T: ?Sized>(&mut self, value: &Arc<T>, bytes: usize) {
        if bytes >= 4096 && self.first_visit(value) {
            self.buffer(bytes);
        }
    }

    pub(crate) fn stack(&mut self, frames: &[impl Trace]) {
        self.scans += frames.len();
        for frame in frames {
            frame.trace(self);
        }
    }

    pub(crate) fn buffer(&mut self, bytes: usize) {
        self.buffer_bytes = self.buffer_bytes.saturating_add(bytes);
    }

    fn sweep(self, heap: &mut Heap) {
        heap.environments.sweep(self.env_nodes);
        heap.cells.sweep(self.cells);
        heap.generators.sweep(self.generators);
        // Charging only for surviving slots can cause quadratic retracing
        // of deep control stacks or a growing DAG of shared list pieces.
        let objects = heap.size().total().max(self.scans / 8);
        heap.remaining = Allowance::new(objects, self.buffer_bytes);
    }

    fn drain(&mut self, heap: &Heap) {
        while let Some(work) = self.pending.pop() {
            match work {
                Work::Cell(i) => heap.cells[i].trace(self),
                Work::EnvNode(i) => heap.environments.trace(i, self),
                Work::Generator(i) => heap.generators[i].trace(self),
            }
        }
    }
}

impl Heap {
    fn size(&self) -> HeapSize {
        HeapSize {
            cells: self.cells.occupied(),
            env_nodes: self.environments.occupied(),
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
            CollectionPolicy::Automatic => self.remaining.objects == 0 || self.remaining.bytes == 0,
            CollectionPolicy::Disabled => false,
            CollectionPolicy::Stress => true,
        }
    }

    // Trace the active roots, then inspect the pending writes after all
    // strong edges have been followed. The iterator borrows the same stack.
    pub fn collect<'a, I>(&mut self, active: impl FnOnce(&mut Marker) -> I)
    where
        I: IntoIterator<Item = &'a mut Update>,
    {
        let start = Instant::now();
        let before = self.size().total();
        let mut marker = Marker::new(self);
        for root in self.roots.values() {
            root.trace(&mut marker);
        }
        let updates = active(&mut marker);
        marker.drain(self);

        // A write alone cannot make a result observable. Disconnect every
        // dead target before the sweep can reuse its slot. Any reachable
        // cell still retains the original task for cancellation.
        for update in updates {
            update.target = update.target.filter(|id| marker.cells.contains(id.0));
        }

        marker.sweep(self);

        let live = self.size().total();
        let stats = &mut self.statistics;
        stats.peak_objects = stats.peak_objects.max(before);
        stats.collections += 1;
        stats.objects_reclaimed += (before - live) as u64;
        stats.collection_time += start.elapsed();
    }
}

impl Trace for CellId {
    fn trace(&self, marker: &mut Marker) {
        marker.mark(Work::Cell(self.0));
    }
}

impl Trace for Handle {
    fn trace(&self, marker: &mut Marker) {
        match self.location {
            Location::Cell(id) => id.trace(marker),
            Location::Element(slot, _) => marker.mark(Work::Generator(slot.get() - 1)),
        }
    }
}

impl Trace for GeneratorId {
    fn trace(&self, marker: &mut Marker) {
        marker.mark(Work::Generator(self.slot.get() - 1));
    }
}

impl Trace for Env {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Self::Empty => {},
            Self::One(_, value) => value.trace(marker),
            Self::Node(i) => marker.mark(Work::EnvNode(*i)),
        }
    }
}

impl Trace for Cell {
    fn trace(&self, marker: &mut Marker) {
        // Cancellation may restore an evaluating task to Suspended.
        match &self.state {
            State::Suspended(task) | State::Evaluating(task) => match task {
                Task::Expression(_, env) => env.trace(marker),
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
            Generator::CodePoints(points) => marker.buffer(size_of_val(points.as_ref())),
        }
        // Per-index results, including failures, belong to the generator.
        // Never enumerate the logical length or materialize a new element.
        for cell in elements.values() {
            cell.trace(marker);
        }
    }
}
