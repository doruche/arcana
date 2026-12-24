use std::fmt;
use std::sync::Arc;

use arcana_semantics::normalize_name;

use crate::Number;
use crate::heap::{Location, Owner};

/// An opaque handle to a computation in one [`crate::Evaluation`].
/// Copying it preserves sharing. Handles have no language equality.
#[derive(Clone, Copy)]
pub struct Value {
    pub(crate) owner: Owner,
    pub(crate) location: Location,
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Value").finish_non_exhaustive()
    }
}

/// A retained, one-layer observation. A function is visible only by kind.
#[derive(Clone, Debug)]
pub enum View {
    /// The unique null value.
    Null,
    /// A truth value.
    Boolean(bool),
    /// An exact rational.
    Number(Number),
    /// Decoded text with the original sequence of Unicode scalar values.
    String(Arc<str>),
    /// Names and handles in field declaration order.
    Record(Record),
    /// Handles in element order.
    List(List),
    /// A function whose application is available to Arcana source.
    Function,
    /// A fresh identity paired with a payload handle.
    Arcanum(Arcanum),
}

/// Fields in source order. Reading the names or handles demands no field.
#[derive(Clone, Debug)]
pub struct Record(pub(crate) Arc<[(Arc<str>, Value)]>);

impl Record {
    /// Returns the number of fields.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the record has no fields.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Looks up a field using the same NFC comparison as an Arcana selector.
    pub fn get(&self, name: &str) -> Option<Value> {
        let key = normalize_name(name);
        self.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    /// Yields each normalized name with the corresponding handle.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, Value)> + DoubleEndedIterator {
        self.0.iter().map(|(name, value)| (name.as_ref(), *value))
    }
}

/// An ordered sequence of handles. Reading a handle demands no element.
#[derive(Clone, Debug)]
pub struct List(pub(crate) Arc<[Value]>);

impl List {
    /// Returns the number of elements.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the list has no elements.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the handle at a zero-based index, if present.
    pub fn get(&self, index: usize) -> Option<Value> {
        self.0.get(index).copied()
    }

    /// Yields element handles in index order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Value> + DoubleEndedIterator {
        self.0.iter().copied()
    }
}

/// An opaque identity, fresh for each Arcanum construction.
/// Identities from separate evaluations are always distinct.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Identity {
    pub(crate) owner: Owner,
    pub(crate) serial: u64,
}

impl fmt::Debug for Identity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Identity").finish_non_exhaustive()
    }
}

/// One identity and its deferred payload.
#[derive(Clone, Copy, Debug)]
pub struct Arcanum {
    pub(crate) identity: Identity,
    pub(crate) payload: Value,
}

impl Arcanum {
    /// Returns the identity used by Arcana equality, without observing the payload.
    pub fn identity(&self) -> Identity {
        self.identity
    }

    /// Returns a handle without evaluating or recursively deciphering it.
    pub fn payload(&self) -> Value {
        self.payload
    }
}
