//! Internal results and the one-layer projections exposed to consumers.
//! Only the evaluator can inspect closures.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use arcana_computation::Lambda;
use arcana_resolver::Native;
use arcana_syntax::identifier;

use crate::heap::{CollectionId, Env, Marker, Owner, Trace};
use crate::units::UnitId;
use crate::{Handle, List, Number};

#[cfg(test)]
mod tests;

/// Native unit identities are already values. They need neither a synthetic
/// IR site nor a closure environment.
#[derive(Clone)]
pub(crate) enum Function {
    Closure {
        unit: UnitId,
        lambda: Arc<Lambda>,
        env: Env,
    },
    Native(Native),
}

#[derive(Clone)]
pub(crate) enum Data {
    Null,
    Boolean(bool),
    Number(Number),
    String(Arc<str>),
    Record(Record),
    List(List),
    Function(Function),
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

    pub fn kind(&self) -> Kind {
        match self {
            Self::Null => Kind::Null,
            Self::Boolean(_) => Kind::Boolean,
            Self::Number(_) => Kind::Number,
            Self::String(_) => Kind::String,
            Self::Record(_) => Kind::Record,
            Self::List(_) => Kind::List,
            Self::Function(_) => Kind::Function,
            Self::Arcanum(_) => Kind::Arcanum,
        }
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
    /// Names and handles in field construction order.
    Record(Record),
    /// Handles in element order.
    List(List),
    /// A function whose application is available to Arcana source.
    Function,
    /// A fresh identity paired with a payload handle.
    Arcanum(Arcanum),
}

impl View {
    fn value_kind(&self) -> Kind {
        match self {
            Self::Null => Kind::Null,
            Self::Boolean(_) => Kind::Boolean,
            Self::Number(_) => Kind::Number,
            Self::String(_) => Kind::String,
            Self::Record(_) => Kind::Record,
            Self::List(_) => Kind::List,
            Self::Function => Kind::Function,
            Self::Arcanum(_) => Kind::Arcanum,
        }
    }

    /// The name of this outer kind as used in runtime diagnostics.
    pub fn kind(&self) -> &'static str {
        self.value_kind().label()
    }

    /// The string returned by the Arcana function `core.type`.
    pub fn type_name(&self) -> &'static str {
        self.value_kind().type_name()
    }
}

// Both the interpreter and consumers use the same two spellings.
pub(crate) enum Kind {
    Null,
    Boolean,
    Number,
    String,
    Record,
    List,
    Function,
    Arcanum,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Boolean => "Boolean",
            Self::Arcanum => "Arcanum",
            _ => self.type_name(),
        }
    }

    pub fn type_name(self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Boolean => "boolean",
            Self::Number => "number",
            Self::String => "string",
            Self::Record => "record",
            Self::List => "list",
            Self::Function => "function",
            Self::Arcanum => "arcanum",
        }
    }
}

// A few lookups cost less than hashing every name in a wide record.
// The counter is a hint shared by aliases. OnceLock publishes the index.
// Store only positions so that indexing creates no new heap edges.
#[derive(Default)]
struct FieldIndex {
    scans: AtomicUsize,
    positions: OnceLock<HashMap<Arc<str>, usize>>,
}

/// Fields in construction order. Reading the names or handles demands no field.
#[derive(Clone)]
pub struct Record {
    id: CollectionId,
    pub(crate) fields: Arc<[(Arc<str>, Handle)]>,
    index: Option<Arc<FieldIndex>>,
}

impl fmt::Debug for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Record")
            .field("id", &self.id)
            .field("fields", &self.fields)
            .finish()
    }
}

impl Record {
    pub(crate) fn new(id: CollectionId, fields: Arc<[(Arc<str>, Handle)]>) -> Self {
        // Small records, including each {name, value} pair made by
        // record.entries, need no additional allocation.
        const LINEAR_LIMIT: usize = 16;
        let index = (fields.len() > LINEAR_LIMIT).then(Default::default);
        Self { id, fields, index }
    }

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
    /// Repeated lookups in large records share an index across clones.
    pub fn get(&self, name: &str) -> Option<Handle> {
        self.get_normalized(&identifier::normalize(name))
    }

    /// Compiled selectors and fixed native field names are already NFC.
    pub(crate) fn get_normalized(&self, key: &str) -> Option<Handle> {
        const INITIAL_SCANS: usize = 8;
        if let Some(index) = &self.index
            && (index.positions.get().is_some()
                || index.scans.fetch_add(1, Ordering::Relaxed) >= INITIAL_SCANS)
        {
            let positions = index.positions.get_or_init(|| {
                self.fields
                    .iter()
                    .enumerate()
                    .map(|(i, (name, _))| (name.clone(), i))
                    .collect()
            });
            return positions.get(key).map(|&i| self.fields[i].1);
        }
        self.iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    /// Returns the name and handle at a zero-based position in construction
    /// order. A cursor can visit fields in constant time per step without
    /// borrowing the record across observations.
    pub fn field_at(&self, index: usize) -> Option<(&str, Handle)> {
        self.fields
            .get(index)
            .map(|(name, value)| (name.as_ref(), *value))
    }

    /// Structural comparison has a different order from enumeration.
    pub(crate) fn sorted_fields(&self) -> Vec<(Arc<str>, Handle)> {
        let mut fields = self.fields.to_vec();
        fields.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        fields
    }

    /// Yields each normalized name with the corresponding handle.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&str, Handle)> + DoubleEndedIterator {
        self.fields
            .iter()
            .map(|(name, value)| (name.as_ref(), *value))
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
    pub(crate) payload: Handle,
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
    pub fn payload(&self) -> Handle {
        self.payload
    }
}

impl Trace for Data {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Self::Record(record) => record.trace(marker),
            Self::List(list) => list.trace(marker),
            Self::Function(Function::Closure { env, .. }) => env.trace(marker),
            Self::Arcanum(a) => a.payload.trace(marker),
            Self::String(s) => marker.scalar(s, s.len()),
            Self::Number(n) => n.trace(marker),
            Self::Null | Self::Boolean(_) | Self::Function(Function::Native(_)) => {},
        }
    }
}

impl Trace for Record {
    fn trace(&self, marker: &mut Marker) {
        if marker.first_visit(&self.fields) {
            self.fields.trace(marker);
        }
    }
}

impl Trace for [(Arc<str>, Handle)] {
    fn trace(&self, marker: &mut Marker) {
        marker.buffer(size_of_val(self));
        for (name, value) in self {
            marker.scalar(name, name.len());
            value.trace(marker);
        }
    }
}
