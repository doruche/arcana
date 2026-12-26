//! Environments are immutable maps from local names to shared cells.
//! New declarations follow all enclosing names. Keep sorted runs of
//! bindings, newest first, and coalesce adjacent small runs on extension.
//! A captured subset can therefore share a wide outer run even when a
//! fresh call contributes a different parameter on every invocation.

use std::collections::HashSet;
use std::sync::Arc;

use arcana_computation::Local;

use super::{CellId, Heap, Marker, Trace};
use crate::units::Site;

type Binding = (Local, CellId);
type Bindings = Arc<[Binding]>;
const WIDE: usize = 16;

#[derive(Clone, Copy, Default)]
pub(crate) enum Env {
    #[default]
    Empty,
    One(Local, CellId),
    Scope(usize),
}

pub(super) struct Scope {
    parent: Env,
    count: usize,
    bindings: Bindings,
}

/// Equal arrays of handles can share a backing store. No thunk is evaluated
/// here. The pool is never traced and loses every unowned array at sweep.
#[derive(Default)]
pub(super) struct Pool(HashSet<Bindings>);

impl Pool {
    pub fn prune(&mut self) {
        self.0.retain(|array| Arc::strong_count(array) > 1);
    }

    fn store(
        &mut self,
        bindings: Vec<Binding>,
        allowance: &mut super::collect::Allowance,
    ) -> Bindings {
        // Avoid hashing the small environments typical of local code.
        if bindings.len() >= WIDE
            && let Some(array) = self.0.get(bindings.as_slice())
        {
            return array.clone();
        }
        allowance.buffer(size_of_val(bindings.as_slice()));
        let array: Bindings = bindings.into();
        if array.len() >= WIDE {
            self.0.insert(array.clone());
        }
        array
    }
}

/// The same code can run in many dynamic scopes. Even identical thunks
/// can be delayed independently, so a thunk is never a cache key.
#[derive(Clone, Copy)]
pub(crate) struct Thunk {
    pub site: Site,
    pub env: Env,
}

impl Heap {
    pub fn binding(&self, mut env: Env, local: Local) -> CellId {
        while let Env::Scope(index) = env {
            let scope = &self.scopes[index];
            if local >= scope.bindings[0].0 {
                return lookup(&scope.bindings, local);
            }
            env = scope.parent;
        }
        if let Env::One(name, cell) = env
            && local == name
        {
            return cell;
        }
        unreachable!("missing lexical binding {local:?}")
    }

    fn count(&self, env: Env) -> usize {
        match env {
            Env::Empty => 0,
            Env::One(..) => 1,
            Env::Scope(index) => self.scopes[index].count,
        }
    }

    // Looking up a lexical cell never demands it. In particular, a
    // recursive group can project its cells before filling them in.
    pub fn project(&mut self, env: Env, mut locals: impl ExactSizeIterator<Item = Local>) -> Env {
        // A plan is a subset with no duplicate names, so matching lengths
        // mean that the whole environment is already the required one.
        if locals.len() == self.count(env) {
            return env;
        }
        match locals.len() {
            0 => Env::Empty,
            1 => {
                let local = locals.next().unwrap();
                Env::One(local, self.binding(env, local))
            },
            _ => {
                let mut selected: Vec<_> =
                    locals.map(|name| (name, self.binding(env, name))).collect();
                selected.sort_unstable_by_key(|&(name, _)| name);
                self.project_runs(env, selected)
            },
        }
    }

    // Preserve boundaries that allow sharing a wide array. Smaller
    // subsets can live in one run. Recursion visits at most one run per
    // binary size class, bounded by the number of bits in a slice length.
    fn project_runs(&mut self, env: Env, mut selected: Vec<Binding>) -> Env {
        if selected.len() < WIDE {
            return self.extend(Env::Empty, selected);
        }
        let Env::Scope(index) = env else {
            unreachable!("a wide subset needs a scope")
        };
        let scope = &self.scopes[index];
        if selected.len() == scope.count {
            return env;
        }
        let mid = selected.partition_point(|&(name, _)| name < scope.bindings[0].0);
        if mid == 0 {
            return self.extend(Env::Empty, selected);
        }
        let inner = selected.split_off(mid);
        let outer = self.project_runs(scope.parent, selected);
        self.extend(outer, inner)
    }

    // Append a group in declaration order. Merge smaller runs like carries
    // in a binary counter so that deep chains of where clauses stay shallow.
    pub fn extend(&mut self, mut parent: Env, mut bindings: Vec<Binding>) -> Env {
        if bindings.is_empty() {
            return parent;
        }
        if let (Env::Empty, &[(name, cell)]) = (parent, bindings.as_slice()) {
            return Env::One(name, cell);
        }
        while let Env::Scope(index) = parent {
            let scope = &self.scopes[index];
            if scope.bindings.len().ilog2() > bindings.len().ilog2() {
                break;
            }
            bindings.splice(..0, scope.bindings.iter().copied());
            parent = scope.parent;
        }
        debug_assert!(bindings.windows(2).all(|pair| pair[0].0 < pair[1].0));
        let bindings = self.pool.store(bindings, &mut self.remaining);
        self.remaining.object();
        self.statistics.scopes_allocated += 1;
        let count = self.count(parent) + bindings.len();
        Env::Scope(self.scopes.insert(Scope {
            parent,
            bindings,
            count,
        }))
    }
}

fn lookup(bindings: &[Binding], name: Local) -> CellId {
    let i = bindings
        .binary_search_by_key(&name, |&(n, _)| n)
        .expect("declared local");
    bindings[i].1
}

impl Trace for Scope {
    fn trace(&self, marker: &mut Marker) {
        let Self {
            parent,
            bindings,
            count: _,
        } = self;
        parent.trace(marker);
        if marker.first_visit(bindings) {
            marker.buffer(size_of_val(bindings.as_ref()));
            for (_, value) in bindings.iter() {
                value.trace(marker);
            }
        }
    }
}

#[cfg(test)]
mod tests;
