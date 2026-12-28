//! Immutable maps of lexical names to cells. Extension preserves unmodified
//! subtrees directly. Interning also shares equal subtrees built separately,
//! for instance when projecting the same subset of a wide environment.

use std::collections::HashMap;
use std::sync::Arc;

use arcana_computation::Local;

use super::table::{Marks, Table};
use super::{CellId, Heap, Marker, Trace};

type Binding = (Local, CellId);

// A split must never divide an existing leaf.
const LEAF_SIZE: usize = 16;
const _: () = assert!(LEAF_SIZE.is_power_of_two());

/// An immutable map in one heap. The default map is empty.
#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
pub(crate) struct Env(Root);

#[derive(Clone, Copy, Default, Hash, PartialEq, Eq)]
enum Root {
    #[default]
    Empty,
    One(Local, CellId),
    Node(usize),
}

struct Node {
    count: usize,
    last: Local,
    kind: NodeKind,
}

enum NodeKind {
    Leaf(Arc<[Binding]>),
    Branch { left: Env, pivot: Local, right: Env },
}

// The keys contain only local numbers and heap handles. The code using
// an environment supplies its unit. Neither code nor results are interned.
pub(super) struct Environments {
    nodes: Table<Node>,
    leaves: HashMap<Arc<[Binding]>, usize>,
    branches: HashMap<(Env, Env), usize>,
}

impl Environments {
    pub(super) fn new() -> Self {
        Self {
            nodes: Table::new(),
            leaves: HashMap::new(),
            branches: HashMap::new(),
        }
    }

    pub(super) fn occupied(&self) -> usize {
        self.nodes.occupied()
    }

    pub(super) fn marks(&self) -> Marks {
        self.nodes.marks()
    }

    pub(super) fn trace(&self, index: usize, marker: &mut Marker) {
        self.nodes[index].trace(marker);
    }

    pub(super) fn sweep(&mut self, live: Marks) {
        // The indexes are weak. A live node traces every handle in its
        // key. Forget the other keys before any slot can be reused.
        self.leaves.retain(|_, slot| live.contains(*slot));
        self.branches.retain(|_, slot| live.contains(*slot));
        self.nodes.sweep(live);
    }
}

impl Heap {
    /// Return the cell bound to an in-scope local without demanding it.
    pub(super) fn binding(&self, mut env: Env, local: Local) -> CellId {
        while let Root::Node(index) = env.0 {
            match &self.environments.nodes[index].kind {
                NodeKind::Leaf(entries) => {
                    let i = entries
                        .binary_search_by_key(&local, |&(name, _)| name)
                        .expect("declared local");
                    return entries[i].1;
                },
                NodeKind::Branch { left, pivot, right } => {
                    env = if local <= *pivot { *left } else { *right };
                },
            }
        }
        if let Root::One(name, cell) = env.0
            && local == name
        {
            return cell;
        }
        unreachable!("missing lexical binding {local:?}")
    }

    fn count(&self, env: Env) -> usize {
        match env.0 {
            Root::Empty => 0,
            Root::One(..) => 1,
            Root::Node(index) => self.environments.nodes[index].count,
        }
    }

    fn last(&self, env: Env) -> Local {
        match env.0 {
            Root::Empty => unreachable!("a branch has two nonempty children"),
            Root::One(local, _) => local,
            Root::Node(index) => self.environments.nodes[index].last,
        }
    }

    /// Restrict a map to the distinct, in-scope names in a capture plan.
    /// Enumeration order has no bearing on which cells the result retains.
    pub(super) fn project(
        &mut self,
        env: Env,
        mut locals: impl ExactSizeIterator<Item = Local>,
    ) -> Env {
        // A duplicate-free subset of equal size is the whole domain.
        let requested = locals.len();
        let available = self.count(env);
        debug_assert!(requested <= available);
        if requested == available {
            return env;
        }
        match requested {
            0 => Env::default(),
            1 => {
                let local = locals.next().unwrap();
                Env(Root::One(local, self.binding(env, local)))
            },
            _ => {
                let mut selected: Vec<_> =
                    locals.map(|name| (name, self.binding(env, name))).collect();
                selected.sort_unstable_by_key(|&(name, _)| name);
                self.extend(Env::default(), &selected)
            },
        }
    }

    /// Append a declaration group in increasing local order. Computation
    /// IR places every new name after all the enclosing declarations.
    pub(crate) fn extend(&mut self, parent: Env, bindings: &[Binding]) -> Env {
        debug_assert!(
            matches!(parent.0, Root::Empty)
                || bindings.is_empty()
                || self.last(parent) < bindings[0].0
        );
        debug_assert!(bindings.windows(2).all(|pair| pair[0].0 < pair[1].0));
        self.append(parent, bindings)
    }

    // Split at the largest power of two strictly below the new count.
    // Only one child can need both old and new entries at each split.
    // This bounds recursion by the bits in a length and copying of old
    // bindings by one partial leaf, even when many calls share a parent.
    fn append(&mut self, parent: Env, extra: &[Binding]) -> Env {
        if extra.is_empty() {
            return parent;
        }
        let old = self.count(parent);
        let total = old + extra.len();
        if total <= LEAF_SIZE {
            return self.append_leaf(parent, extra);
        }

        let split = 1usize << (total - 1).ilog2();
        if old > split {
            // The parent already has this split. Keep its left subtree.
            let Root::Node(index) = parent.0 else {
                unreachable!("a wide map has a root slot")
            };
            let NodeKind::Branch { left, right, .. } = self.environments.nodes[index].kind else {
                unreachable!("the existing split lies inside the parent")
            };
            let right = self.append(right, extra);
            return self.branch(left, right);
        }
        let (suffix, rest) = extra.split_at(split - old);
        let left = self.append(parent, suffix);
        let right = self.append(Env::default(), rest);
        self.branch(left, right)
    }

    fn allocate_node(&mut self, node: Node) -> usize {
        self.remaining.object();
        self.statistics.env_nodes_allocated += 1;
        self.environments.nodes.insert(node)
    }

    fn append_leaf(&mut self, parent: Env, extra: &[Binding]) -> Env {
        let prefix: &[Binding] = match parent.0 {
            Root::Empty => return self.leaf(extra),
            Root::One(name, cell) => &[(name, cell)],
            Root::Node(index) => {
                let NodeKind::Leaf(entries) = &self.environments.nodes[index].kind else {
                    unreachable!("a small map fits in one leaf")
                };
                entries
            },
        };
        self.leaf(&[prefix, extra].concat())
    }

    fn leaf(&mut self, entries: &[Binding]) -> Env {
        if let &[(name, cell)] = entries {
            return Env(Root::One(name, cell));
        }
        self.statistics.env_node_requests += 1;
        if let Some(&index) = self.environments.leaves.get(entries) {
            return Env(Root::Node(index));
        }
        self.remaining.buffer(size_of_val(entries));
        let bindings: Arc<[Binding]> = entries.into();
        let index = self.allocate_node(Node {
            count: entries.len(),
            last: entries.last().unwrap().0,
            kind: NodeKind::Leaf(bindings.clone()),
        });
        self.environments.leaves.insert(bindings, index);
        Env(Root::Node(index))
    }

    fn branch(&mut self, left: Env, right: Env) -> Env {
        self.statistics.env_node_requests += 1;
        if let Some(&index) = self.environments.branches.get(&(left, right)) {
            return Env(Root::Node(index));
        }
        let index = self.allocate_node(Node {
            count: self.count(left) + self.count(right),
            last: self.last(right),
            kind: NodeKind::Branch {
                left,
                pivot: self.last(left),
                right,
            },
        });
        self.environments.branches.insert((left, right), index);
        Env(Root::Node(index))
    }
}

impl Trace for Env {
    fn trace(&self, marker: &mut Marker) {
        match self.0 {
            Root::Empty => {},
            Root::One(_, cell) => cell.trace(marker),
            Root::Node(i) => marker.env_node(i),
        }
    }
}

impl Trace for Node {
    fn trace(&self, marker: &mut Marker) {
        match &self.kind {
            NodeKind::Leaf(entries) => {
                // Each shared array belongs to exactly one marked slot.
                marker.buffer(size_of_val(entries.as_ref()));
                for (_, cell) in entries.iter() {
                    cell.trace(marker);
                }
            },
            NodeKind::Branch { left, right, .. } => {
                left.trace(marker);
                right.trace(marker);
            },
        }
    }
}

#[cfg(test)]
mod tests;
