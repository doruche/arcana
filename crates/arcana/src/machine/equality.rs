//! A structural comparison can suspend to demand a member, including a
//! member which starts its own independent comparison.

use std::collections::HashSet;

use super::{Control, Data, Demand, Error, ErrorKind, Frame, Machine, Record, Return, Site, Value};
use crate::heap::CollectionId;

pub(super) struct Comparison {
    site: Site,
    negate: bool,
    pending: Vec<(Value, Value)>,
    expanded: HashSet<(CollectionId, CollectionId)>,
}

impl Comparison {
    pub(super) fn new(site: Site, negate: bool) -> Box<Self> {
        Box::new(Self {
            site,
            negate,
            pending: Vec::new(),
            expanded: HashSet::new(),
        })
    }

    fn records(&mut self, left: &Record, right: &Record) -> bool {
        if left.len() != right.len() {
            return false;
        }
        // Establish the whole shape before demanding any field. Source order
        // remains available in each record but cannot affect this comparison.
        let mut a: Vec<_> = left.iter().collect();
        let mut b: Vec<_> = right.iter().collect();
        a.sort_unstable_by_key(|&(name, _)| name);
        b.sort_unstable_by_key(|&(name, _)| name);
        if a.iter().zip(&b).any(|(l, r)| l.0 != r.0) {
            return false;
        }
        self.pending
            .extend(a.into_iter().zip(b).rev().map(|((_, x), (_, y))| (x, y)));
        true
    }
}

impl Machine<'_> {
    pub(super) fn compare(
        &mut self,
        mut comparison: Box<Comparison>,
        left: Data,
        right: Data,
    ) -> Result<Control, Error> {
        let equal = match (&left, &right) {
            (Data::Null, Data::Null) => true,
            (Data::Boolean(a), Data::Boolean(b)) => a == b,
            (Data::Number(a), Data::Number(b)) => a == b,
            (Data::String(a), Data::String(b)) => a == b,
            (Data::Arcanum(a), Data::Arcanum(b)) => a.identity() == b.identity(),
            // Even (x, x) must be expanded once, since a member can fail.
            // Track the returned collections, including the initial pair.
            // A different computation can return the very same collection.
            (Data::Record(i, a), Data::Record(j, b)) => {
                !comparison.expanded.insert((*i, *j)) || comparison.records(a, b)
            },
            (Data::List(i, a), Data::List(j, b)) => {
                if !comparison.expanded.insert((*i, *j)) {
                    true
                } else if a.len() == b.len() {
                    comparison.pending.extend(a.iter().zip(b.iter()).rev());
                    true
                } else {
                    false
                }
            },
            (Data::Function(_), Data::Function(_)) => {
                return Err(self.units.error(
                    comparison.site,
                    ErrorKind::FunctionComparison,
                    "cannot compare functions",
                ));
            },
            _ => {
                return Err(self.units.error(
                    comparison.site,
                    ErrorKind::TypeMismatch,
                    format!("cannot compare {} with {}", left.kind(), right.kind()),
                ));
            },
        };
        if equal && let Some((a, b)) = comparison.pending.pop() {
            self.stack.push(Frame::CompareLeft(comparison, b));
            return Ok(Demand(a));
        }
        Ok(Return(Data::Boolean(equal != comparison.negate)))
    }
}
