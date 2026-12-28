//! Measurements of an evaluation, independent of the values it computes.

/// Cumulative measurements for one [evaluation](crate::Evaluation).
/// These are implementation details, useful for comparing workloads on the
/// same build. They are neither language guarantees nor resource limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Statistics {
    /// Interpreter transitions across all observations, including retries.
    pub steps: u64,
    /// Largest pending continuation stack, in frames. Stack storage is reused.
    pub peak_stack_depth: usize,
    /// Cells allocated, including roots and materialized generated elements.
    pub cells_allocated: u64,
    /// Requests for environment nodes, including those served by sharing.
    /// Inline bindings, full captures and subtrees kept directly on
    /// extension need no request.
    pub env_node_requests: u64,
    /// Environment nodes allocated, including those placed in reclaimed slots.
    /// Collection can change which requests find an existing node.
    pub env_nodes_allocated: u64,
    /// List generators allocated, independently of their logical lengths.
    pub generators_allocated: u64,
    /// Occupied slots including unreachable objects awaiting collection.
    pub heap: HeapSize,
    /// Largest number of occupied slots before or between collections.
    pub peak_objects: usize,
    /// Completed automatic, stress and explicit collections.
    pub collections: u64,
    /// Total slots freed across all collections.
    pub objects_reclaimed: u64,
    /// Wall time spent tracing and sweeping, including explicit collections.
    pub collection_time: std::time::Duration,
}

/// Currently occupied heap slots. After an explicit collection these are
/// exactly the objects retained by the unit roots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeapSize {
    /// Suspended computations, completed results and pending updates.
    pub cells: usize,
    /// Nodes of shared lexical environments.
    pub env_nodes: usize,
    /// Deferred list descriptors.
    pub generators: usize,
}

impl HeapSize {
    /// Count occupied objects, excluding unused slots and Rust-owned buffers.
    pub fn total(self) -> usize {
        self.cells + self.env_nodes + self.generators
    }
}
