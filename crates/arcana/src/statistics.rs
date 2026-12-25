//! Measurements of an evaluation, independent of the values it computes.

/// Cumulative measurements for one [evaluation](crate::Evaluation).
/// These are implementation details, useful for comparing workloads on the
/// same build. They are neither language guarantees nor resource limits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Statistics {
    /// Interpreter transitions across all observations, including retries.
    pub steps: u64,
    /// Largest pending continuation stack, in frames.
    pub peak_stack_depth: usize,
    /// Cells allocated, including roots and materialized generated elements.
    pub cells_allocated: u64,
    /// Nonempty lexical environments allocated for calls and definitions.
    pub scopes_allocated: u64,
    /// List generators allocated, independently of their logical lengths.
    pub generators_allocated: u64,
}
