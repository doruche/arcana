//! Internal results and the one-layer projections exposed to consumers.
//! Only the evaluator can inspect closures.

use std::fmt;
use std::sync::Arc;

use arcana_semantics::normalize_name;

use crate::heap::{CollectionId, Owner, Thunk};
use crate::{Number, Value};

/// The internal result retains a closure for calls made by Arcana code.
#[derive(Clone)]
pub(crate) enum Data {
    Null,
    Boolean(bool),
    Number(Number),
    String(Arc<str>),
    Record(Record),
    List(List),
    Function(Thunk),
    Arcanum(Arcanum),
}

impl Data {
    pub fn view(self) -> View {
        match self {
            Self::Null => View::Null,
            Self::Boolean(value) => View::Boolean(value),
            Self::Number(value) => View::Number(value),
            Self::String(value) => View::String(value),
            Self::Record(value) => View::Record(value),
            Self::List(value) => View::List(value),
            Self::Function(_) => View::Function,
            Self::Arcanum(value) => View::Arcanum(value),
        }
    }

    pub fn kind(&self) -> &'static str {
        self.clone().view().kind()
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

impl View {
    /// The name of this outer kind as used in runtime diagnostics.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Boolean(_) => "Boolean",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Record(..) => "record",
            Self::List(..) => "list",
            Self::Function => "function",
            Self::Arcanum(_) => "Arcanum",
        }
    }
}

/// Fields in source order. Reading the names or handles demands no field.
#[derive(Clone, Debug)]
pub struct Record {
    pub(crate) id: CollectionId,
    pub(crate) fields: Arc<[(Arc<str>, Value)]>,
}

impl Record {
    /// Returns a traversal key without demanding any member.
    pub fn id(&self) -> CollectionId {
        self.id
    }

    /// Returns the number of fields.
    pub fn len(&self) -> usize {
        self.fields.len()
    }

    /// Whether the record has no fields.
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    /// Looks up a field using the same NFC comparison as an Arcana selector.
    pub fn get(&self, name: &str) -> Option<Value> {
        let key = normalize_name(name);
        self.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    /// Returns the name and handle at a zero-based position in declaration
    /// order. A cursor can visit fields in constant time per step without
    /// borrowing the record across observations.
    pub fn field_at(&self, index: usize) -> Option<(&str, Value)> {
        self.fields
            .get(index)
            .map(|(name, value)| (name.as_ref(), *value))
    }

    /// Structural comparison has a different order from enumeration.
    pub(crate) fn sorted_fields(&self) -> Vec<(Arc<str>, Value)> {
        let mut fields = self.fields.to_vec();
        fields.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        fields
    }

    /// Yields each normalized name with the corresponding handle.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, Value)> + DoubleEndedIterator {
        self.fields
            .iter()
            .map(|(name, value)| (name.as_ref(), *value))
    }
}

/// An ordered sequence of handles. Reading a handle demands no element.
#[derive(Clone, Debug)]
pub struct List {
    pub(crate) id: CollectionId,
    pub(crate) items: Arc<[Value]>,
}

impl List {
    /// Returns a traversal key without demanding any member.
    pub fn id(&self) -> CollectionId {
        self.id
    }

    /// Returns the number of elements.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the list has no elements.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Returns the handle at a zero-based index, if present.
    pub fn get(&self, index: usize) -> Option<Value> {
        self.items.get(index).copied()
    }

    /// Yields element handles in index order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Value> + DoubleEndedIterator {
        self.items.iter().copied()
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
    ///
    /// ```rust
    /// use arcana::{View, evaluate};
    ///
    /// let mut eval = evaluate("a where { a = arcanum a }")?;
    /// let View::Arcanum(outer) = eval.observe(eval.root())? else {
    ///     panic!("expected an Arcanum")
    /// };
    /// let View::Arcanum(inner) = eval.observe(outer.payload())? else {
    ///     panic!("expected the same Arcanum")
    /// };
    /// assert_eq!(outer.identity(), inner.identity());
    /// # Ok::<(), arcana::Error>(())
    /// ```
    pub fn identity(&self) -> Identity {
        self.identity
    }

    /// Returns a handle without evaluating or recursively deciphering it.
    pub fn payload(&self) -> Value {
        self.payload
    }
}
