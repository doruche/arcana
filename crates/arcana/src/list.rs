//! The shape of a generated list is available before any call to its
//! generator. Concatenation likewise joins shapes, preserving element handles.

use std::sync::Arc;

use crate::Value;
use crate::heap::{CollectionId, GeneratorId};

/// An ordered sequence of handles. Reading a handle demands no element.
#[derive(Clone)]
pub struct List {
    id: CollectionId,
    items: Items,
}

#[derive(Clone)]
enum Items {
    Stored(Arc<[Value]>),
    Generated(GeneratorId, usize),
    Joined(Arc<Parts>),
}

impl Items {
    fn len(&self) -> usize {
        match self {
            Self::Stored(values) => values.len(),
            Self::Generated(_, len) => *len,
            Self::Joined(parts) => parts.len(),
        }
    }
}

// Strictly increasing exclusive ends allow binary search over the inputs.
// Keep the inputs shared, even when a list occurs many times in its parent.
#[derive(Default)]
pub(crate) struct Parts(Vec<(usize, Items)>);

impl Parts {
    fn len(&self) -> usize {
        self.0.last().map_or(0, |(end, _)| *end)
    }

    pub fn push(&mut self, part: List) -> Option<()> {
        if !part.is_empty() {
            let end = self.len().checked_add(part.len())?;
            self.0.push((end, part.items));
        }
        Some(())
    }

    pub fn finish(mut self, id: CollectionId) -> List {
        let items = match self.0.len() {
            0 => Items::Stored(Arc::from([])),
            1 => self.0.pop().unwrap().1,
            _ => Items::Joined(Arc::new(self)),
        };
        List { id, items }
    }
}

impl Drop for Parts {
    fn drop(&mut self) {
        // An externally retained view can outlive the heap. Release even a
        // long chain of appends without recursing through the host stack.
        let mut pending = std::mem::take(&mut self.0);
        while let Some((_, items)) = pending.pop() {
            if let Items::Joined(parts) = items
                && let Some(mut nested) = Arc::into_inner(parts)
            {
                pending.append(&mut nested.0);
            }
        }
    }
}

impl std::fmt::Debug for List {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("List")
            .field("len", &self.len())
            .finish_non_exhaustive()
    }
}

impl List {
    pub(crate) fn stored(id: CollectionId, values: Arc<[Value]>) -> Self {
        Self {
            id,
            items: Items::Stored(values),
        }
    }

    pub(crate) fn generated(id: CollectionId, generator: GeneratorId, len: usize) -> Self {
        Self {
            id,
            items: Items::Generated(generator, len),
        }
    }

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
        self.len() == 0
    }

    /// Returns the handle at a zero-based index, if present.
    pub fn get(&self, mut index: usize) -> Option<Value> {
        if index >= self.len() {
            return None;
        }
        let mut items = &self.items;
        loop {
            match items {
                Items::Stored(values) => return Some(values[index]),
                Items::Generated(generator, _) => return Some(generator.element(index)),
                Items::Joined(parts) => {
                    let part = parts.0.partition_point(|(end, _)| *end <= index);
                    if part > 0 {
                        index -= parts.0[part - 1].0;
                    }
                    items = &parts.0[part].1;
                },
            }
        }
    }

    /// Yields element handles in index order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Value> + DoubleEndedIterator {
        (0..self.len()).map(|i| self.get(i).unwrap())
    }
}
