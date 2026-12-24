//! A structural comparison can suspend to demand a member, including a
//! member which starts its own independent comparison.

use std::collections::HashSet;
use std::fmt::Write;
use std::sync::Arc;

use super::{Control, Data, Demand, Error, ErrorKind, Frame, Machine, Record, Return, Site, Value};
use crate::heap::CollectionId;
use crate::units::Units;

enum Member {
    Index(usize),
    Field(Arc<str>),
}

struct Pair {
    depth: usize,
    member: Member,
    left: Value,
    right: Value,
}

pub(super) struct Comparison {
    site: Site,
    negate: bool,
    pending: Vec<Pair>,
    path: Vec<Member>,
    expanded: HashSet<(CollectionId, CollectionId)>,
}

impl Comparison {
    pub(super) fn new(site: Site, negate: bool) -> Box<Self> {
        Box::new(Self {
            site,
            negate,
            pending: Vec::new(),
            path: Vec::new(),
            expanded: HashSet::new(),
        })
    }

    // Pending siblings share the same path prefix. Keep only its length
    // with each pair, and render the current path only if comparison fails.
    fn schedule(&mut self, pairs: impl DoubleEndedIterator<Item = (Member, Value, Value)>) {
        let depth = self.path.len();
        self.pending
            .extend(pairs.rev().map(|(member, left, right)| Pair {
                depth,
                member,
                left,
                right,
            }));
    }

    fn next(&mut self) -> Option<(Value, Value)> {
        let pair = self.pending.pop()?;
        self.path.truncate(pair.depth);
        self.path.push(pair.member);
        Some((pair.left, pair.right))
    }

    pub(super) fn context(&self, units: &Units, error: Error) -> Error {
        if self.path.is_empty() {
            return error;
        }
        let mut note = String::from("while comparing ");
        for member in &self.path {
            match member {
                Member::Index(index) => write!(note, "[{index}]"),
                Member::Field(name) => write!(note, ".{name}"),
            }
            .expect("writing to a string cannot fail");
        }
        units.context(error, self.site, note)
    }

    fn records(&mut self, left: &Record, right: &Record) -> bool {
        if left.len() != right.len() {
            return false;
        }
        // Establish the whole shape before demanding any field. Source order
        // remains available in each record but cannot affect this comparison.
        let a = left.sorted_fields();
        let b = right.sorted_fields();
        if a.iter().zip(&b).any(|(l, r)| l.0 != r.0) {
            return false;
        }
        self.schedule(
            a.into_iter()
                .zip(b)
                .map(|((name, x), (_, y))| (Member::Field(name), x, y)),
        );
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
            (Data::Record(a), Data::Record(b)) => {
                !comparison.expanded.insert((a.id(), b.id())) || comparison.records(a, b)
            },
            (Data::List(a), Data::List(b)) => {
                if !comparison.expanded.insert((a.id(), b.id())) {
                    true
                } else if a.len() == b.len() {
                    comparison.schedule(
                        a.iter()
                            .zip(b.iter())
                            .enumerate()
                            .map(|(i, (x, y))| (Member::Index(i), x, y)),
                    );
                    true
                } else {
                    false
                }
            },
            (Data::Function(_), Data::Function(_)) => {
                let error = self.units.error(
                    comparison.site,
                    ErrorKind::FunctionComparison,
                    "cannot compare functions",
                );
                return Err(comparison.context(self.units, error));
            },
            _ => {
                let error = self.units.error(
                    comparison.site,
                    ErrorKind::TypeMismatch,
                    format!("cannot compare {} with {}", left.kind(), right.kind()),
                );
                return Err(comparison.context(self.units, error));
            },
        };
        if equal && let Some((a, b)) = comparison.next() {
            self.stack.push(Frame::CompareLeft(comparison, b));
            return Ok(Demand(a));
        }
        Ok(Return(Data::Boolean(equal != comparison.negate)))
    }
}
