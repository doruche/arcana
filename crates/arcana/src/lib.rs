#![doc = include_str!("../README.md")]

mod error;
mod heap;
mod list;
mod machine;
mod number;
mod statistics;
mod units;
mod value;

use std::fmt;
use std::path::Path;

use arcana_resolver::{Dependencies, Resolver};
use arcana_source::SourceText;

pub use error::{Error, ErrorContext, ErrorKind};
use heap::Heap;
pub use heap::{CollectionId, CollectionPolicy, Handle};
pub use list::List;
pub use number::Number;
pub use statistics::{HeapSize, Statistics};
pub use units::Origin;
use units::{UnitId, Units};
pub use value::{Arcanum, Identity, Record, View};

/// Checks one in-memory entry and leaves its result deferred.
/// A demanded source reference fails with [`ErrorKind::InvalidReference`].
/// Use [`evaluate_with`] to supply a base directory or [`load`] for a file entry.
pub fn evaluate(source: impl Into<String>) -> Result<Evaluation, Error> {
    let mut units = Units::default();
    let entry = units.memory(SourceText::new(source))?;
    Ok(Evaluation::new(units, entry))
}

/// Check in-memory source with a base directory and named dependencies.
/// The directory must exist and is canonicalized when the entry is created.
/// References are resolved on demand as for a file in that directory.
/// The entry itself has no file identity and [`Origin::path`] returns `None`.
///
/// Use trusted source.
/// As with [`load_with`], explicit paths can refer to files outside the
/// base directory.
///
/// ```
/// use arcana::{View, evaluate_with};
/// use arcana_project::Projects;
///
/// let mut eval = evaluate_with("<core/main.arc>.type([1 / 0])", ".", Projects::default())?;
/// assert!(matches!(eval.observe(eval.root())?, View::String(name) if &*name == "list"));
/// # Ok::<(), arcana::Error>(())
/// ```
pub fn evaluate_with(
    source: impl Into<String>,
    directory: impl AsRef<Path>,
    dependencies: impl Dependencies + 'static,
) -> Result<Evaluation, Error> {
    let mut units = Units::new(Resolver::new(dependencies));
    let entry = units.memory_in(SourceText::new(source), directory.as_ref())?;
    Ok(Evaluation::new(units, entry))
}

/// Reads and checks a local entry file with file references only.
/// Use [`load_with`] to supply named dependencies.
/// References are loaded on demand.
/// Relative references start in the canonical directory of the referring file.
///
/// A file can refer to other files accessible to the process, including
/// absolute paths and paths outside the entry directory.
/// The first lookup of each requested path and the first read of each
/// canonical file are remembered, including errors. Other paths can be
/// discovered later. Call `load` again to retry with a fresh evaluation.
///
/// ```no_run
/// let mut eval = arcana::load("main.arc")?;
/// let view = eval.observe(eval.root())?;
/// # Ok::<(), arcana::Error>(())
/// ```
pub fn load(path: impl AsRef<Path>) -> Result<Evaluation, Error> {
    load_file(path.as_ref(), Resolver::default())
}

/// Load a file with a provider for named dependencies.
/// Only a demanded reference consults the provider, starting in the
/// canonical directory of the file containing that reference.
/// Ordinary file references have the same behavior as in [`load`].
///
/// ```no_run
/// use arcana_project::Projects;
///
/// let mut eval = arcana::load_with("main.arc", Projects::default())?;
/// let root = eval.observe(eval.root())?;
/// # Ok::<(), arcana::Error>(())
/// ```
pub fn load_with(
    path: impl AsRef<Path>,
    dependencies: impl Dependencies + 'static,
) -> Result<Evaluation, Error> {
    load_file(path.as_ref(), Resolver::new(dependencies))
}

fn load_file(path: &Path, mut resolver: Resolver) -> Result<Evaluation, Error> {
    let key = resolver
        .file(path)
        .map_err(|error| Error::io(path, error))?;
    let mut units = Units::new(resolver);
    let entry = units.file(key)?;
    Ok(Evaluation::new(units, entry))
}

/// One independent entry and all computations shared across its observations.
/// Reachable values, shared failures and compiled units survive collection.
pub struct Evaluation {
    units: Units,
    heap: Heap,
    stack: machine::Stack,
    root: Handle,
}

impl Evaluation {
    fn new(units: Units, entry: UnitId) -> Self {
        let mut heap = Heap::new();
        let root = heap.root(entry, units[entry].root());
        Self {
            units,
            heap,
            root,
            stack: Default::default(),
        }
    }

    /// Returns a handle to the entry's result without evaluating it.
    pub fn root(&self) -> Handle {
        self.root
    }

    /// Snapshot the work so far without demanding any value.
    pub fn statistics(&self) -> Statistics {
        self.heap.statistics()
    }

    /// Change the automatic collection policy for subsequent observations.
    /// The initial policy is [automatic](CollectionPolicy::Automatic).
    pub fn set_collection_policy(&mut self, policy: CollectionPolicy) {
        self.heap.policy = policy;
    }

    /// Reclaim unreachable computations without demanding any value.
    /// Existing handles and their origins stay valid. Storage can be reused
    /// by later observations and may remain reserved by the allocator.
    pub fn collect_garbage(&mut self) {
        self.heap.collect(|_| []);
    }

    /// Locates the expression associated with a handle without demanding it.
    /// A reference can reuse its binding's handle, in which case this points
    /// to the binding's computation. A generated element points to the call
    /// that generated the list. The origin survives success and failure.
    /// A handle from another evaluation yields [`ErrorKind::ForeignHandle`].
    pub fn origin(&self, handle: Handle) -> Result<Origin, Error> {
        if !self.heap.owns(handle) {
            return Err(Error::foreign_handle());
        }
        Ok(self.units.origin(self.heap.site(handle)))
    }

    /// Demands the outer value. Members in the returned view are handles
    /// that can be observed independently and in any order.
    ///
    /// An observation can require arbitrarily many steps or diverge.
    /// A failing observation leaves other handles usable. Supplying a handle
    /// from another evaluation produces [`ErrorKind::ForeignHandle`].
    pub fn observe(&mut self, handle: Handle) -> Result<View, Error> {
        Ok(self.demand(handle, None)?.expect("unlimited observation"))
    }

    /// Like [`Self::observe`], with a work budget shared across observations.
    /// Each interpreter transition costs at least one unit. Large operations
    /// such as copying strings or multiplying large integers can cost more.
    /// Returns `Ok(None)` if the budget runs out before a result is available.
    /// This leaves unfinished computations retryable and retains completed work.
    ///
    /// Useful for optional diagnostics. Costs are implementation details
    /// and give no hard bound on elapsed time, memory or file I/O.
    /// [`Statistics::steps`] still counts actual interpreter transitions.
    ///
    /// ```
    /// let mut eval = arcana::evaluate("f() where { f = || f() }")?;
    /// let mut budget = 100;
    /// assert!(eval.observe_with_budget(eval.root(), &mut budget)?.is_none());
    /// assert_eq!(budget, 0);
    /// # Ok::<(), arcana::Error>(())
    /// ```
    pub fn observe_with_budget(
        &mut self,
        handle: Handle,
        remaining: &mut usize,
    ) -> Result<Option<View>, Error> {
        self.demand(handle, Some(remaining))
    }

    fn demand(
        &mut self,
        handle: Handle,
        budget: Option<&mut usize>,
    ) -> Result<Option<View>, Error> {
        if !self.heap.owns(handle) {
            return Err(Error::foreign_handle());
        }
        let collections = self.heap.statistics.collections;
        let result = self
            .stack
            .observe(&mut self.units, &mut self.heap, handle, budget);
        // A large observation may drop most of its live set on the last
        // return, failure or cancellation. Avoid rescanning for every small
        // observation, particularly when walking a large shared result.
        if self.heap.policy == CollectionPolicy::Automatic
            && self.heap.statistics.collections != collections
        {
            self.collect_garbage();
        }
        Ok(result?.map(value::Data::view))
    }
}

impl fmt::Debug for Evaluation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Evaluation").finish_non_exhaustive()
    }
}
