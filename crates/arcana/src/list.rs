//! The shape of a generated list is available before any call to its
//! generator. Concatenation likewise joins shapes, preserving element handles.

use std::sync::Arc;

use crate::Handle;
use crate::heap::{CollectionId, GeneratorId, Marker, Trace};

/// An ordered sequence of handles. Reading a handle demands no element.
#[derive(Clone)]
pub struct List {
    id: CollectionId,
    items: Items,
}

#[derive(Clone)]
enum Items {
    Stored(Arc<[Handle]>),
    Generated(GeneratorId, usize),
    Joined(Arc<Branch>),
}

// An immutable AVL tree over nonempty pieces. Height is bounded by the
// number of bits in a list length times two, including when the two sides
// share storage. Both joining and releasing a retained view can recurse
// along a spine without depending on the depth of Arcana calls.
#[derive(Clone)]
struct Branch {
    left: Items,
    right: Items,
    len: usize,
    height: u8,
}

impl Items {
    fn len(&self) -> usize {
        match self {
            Self::Stored(values) => values.len(),
            Self::Generated(_, len) => *len,
            Self::Joined(branch) => branch.len,
        }
    }

    fn height(&self) -> u8 {
        match self {
            Self::Joined(branch) => branch.height,
            _ => 0,
        }
    }

    fn branch(left: Self, right: Self) -> Self {
        debug_assert!(left.len() > 0 && right.len() > 0);
        debug_assert!(left.height().abs_diff(right.height()) <= 1);
        Self::Joined(Arc::new(Branch {
            len: left.len() + right.len(),
            height: 1 + left.height().max(right.height()),
            left,
            right,
        }))
    }

    fn children(self) -> (Self, Self) {
        let Self::Joined(branch) = self else {
            unreachable!("a tree taller than a leaf must have children")
        };
        let branch = Arc::unwrap_or_clone(branch);
        (branch.left, branch.right)
    }

    // Descend the taller tree towards the join, then restore balance with
    // a single or double rotation if that side grew by one level.
    fn join(left: Self, right: Self) -> Self {
        if left.height() > right.height() + 1 {
            let (a, b) = left.children();
            let tail = Self::join(b, right);
            if tail.height() <= a.height() + 1 {
                return Self::branch(a, tail);
            }
            let (b, c) = tail.children();
            if b.height() > c.height() {
                let (b1, b2) = b.children();
                return Self::branch(Self::branch(a, b1), Self::branch(b2, c));
            }
            return Self::branch(Self::branch(a, b), c);
        }
        if right.height() > left.height() + 1 {
            let (b, c) = right.children();
            let head = Self::join(left, b);
            if head.height() <= c.height() + 1 {
                return Self::branch(head, c);
            }
            let (a, b) = head.children();
            if b.height() > a.height() {
                let (b1, b2) = b.children();
                return Self::branch(Self::branch(a, b1), Self::branch(b2, c));
            }
            return Self::branch(a, Self::branch(b, c));
        }
        Self::branch(left, right)
    }
}

/// Keep pending trees in decreasing height order. Equal-size leaves merge
/// in pairs during the scan, so a flat concatenation needs linear work.
#[derive(Default)]
pub(crate) struct Parts {
    len: usize,
    pending: Vec<Items>,
}

impl Parts {
    pub fn push(&mut self, part: List) -> Option<()> {
        if part.is_empty() {
            return Some(());
        }
        self.len = self.len.checked_add(part.len())?;
        let mut next = part.items;
        while let Some(left) = self.pending.pop_if(|p| p.height() <= next.height()) {
            next = Items::join(left, next);
        }
        self.pending.push(next);
        Some(())
    }

    pub fn finish(self, id: CollectionId) -> List {
        let items = self
            .pending
            .into_iter()
            .rev()
            .reduce(|right, left| Items::join(left, right))
            .unwrap_or_else(|| Items::Stored(Arc::from([])));
        List { id, items }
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
    pub(crate) fn stored(id: CollectionId, values: Arc<[Handle]>) -> Self {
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
    pub fn get(&self, mut index: usize) -> Option<Handle> {
        if index >= self.len() {
            return None;
        }
        let mut items = &self.items;
        loop {
            match items {
                Items::Stored(values) => return Some(values[index]),
                Items::Generated(generator, _) => return Some(generator.element(index)),
                Items::Joined(branch) => {
                    let left_len = branch.left.len();
                    if index < left_len {
                        items = &branch.left;
                    } else {
                        index -= left_len;
                        items = &branch.right;
                    }
                },
            }
        }
    }

    /// Yields element handles in index order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = Handle> + DoubleEndedIterator {
        (0..self.len()).map(|i| self.get(i).unwrap())
    }
}

impl Trace for List {
    fn trace(&self, marker: &mut Marker) {
        self.items.trace(marker);
    }
}

impl Trace for Parts {
    fn trace(&self, marker: &mut Marker) {
        for piece in &self.pending {
            piece.trace(marker);
        }
    }
}

impl Trace for Items {
    fn trace(&self, marker: &mut Marker) {
        // Traverse physical pieces. A few joins can represent a list with
        // exponentially many logical members or a shared generated range.
        let mut next = Some(self);
        let mut pending = Vec::new();
        while let Some(piece) = next {
            match piece {
                Self::Generated(id, _) => id.trace(marker),
                Self::Stored(values) => {
                    if marker.first_visit(values) {
                        marker.buffer(size_of_val(values.as_ref()));
                        for value in values.iter() {
                            value.trace(marker);
                        }
                    }
                },
                Self::Joined(branch) => {
                    if marker.first_visit(branch) {
                        pending.push(&branch.right);
                        next = Some(&branch.left);
                        continue;
                    }
                },
            }
            next = pending.pop();
        }
    }
}
