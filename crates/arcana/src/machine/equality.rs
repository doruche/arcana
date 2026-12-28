//! A structural comparison can suspend to demand a member, including a
//! member which starts its own independent comparison.

use std::collections::HashSet;
use std::fmt::Write;
use std::sync::Arc;

use super::{
    Control, Data, Demand, Error, ErrorKind, Frame, Handle, List, Machine, Record, Return, Site,
};
use crate::heap::{CollectionId, Marker, Trace};
use crate::units::Units;

// Keep a cursor for each active parent. A generated list can have a
// very large length while a difference at its first element suffices.
enum Members {
    Lists(List, List),
    Records(Vec<(Arc<str>, Handle)>, Vec<(Arc<str>, Handle)>),
}

struct Cursor {
    members: Members,
    next: usize,
}

impl Cursor {
    fn advance(&mut self) -> Option<(Handle, Handle)> {
        let i = self.next;
        let pair = match &self.members {
            Members::Lists(a, b) => (a.get(i)?, b.get(i)?),
            Members::Records(a, b) => (a.get(i)?.1, b.get(i)?.1),
        };
        self.next += 1;
        Some(pair)
    }
}

pub(super) struct Comparison {
    site: Site,
    negate: bool,
    path: Vec<Cursor>,
    expanded: HashSet<(CollectionId, CollectionId)>,
}

impl Comparison {
    pub(super) fn new(site: Site, negate: bool) -> Box<Self> {
        Box::new(Self {
            site,
            negate,
            path: Vec::new(),
            expanded: HashSet::new(),
        })
    }

    fn next(&mut self) -> Option<(Handle, Handle)> {
        while let Some(parent) = self.path.last_mut() {
            if let Some(pair) = parent.advance() {
                return Some(pair);
            }
            self.path.pop();
        }
        None
    }

    pub(super) fn context(&self, units: &Units, error: Error) -> Error {
        if self.path.is_empty() {
            return error;
        }
        let mut note = String::from("while comparing ");
        for cursor in &self.path {
            // Errors occur while comparing the pair just requested.
            let i = cursor.next - 1;
            match &cursor.members {
                Members::Lists(..) => write!(note, "[{i}]"),
                Members::Records(fields, _) => write!(note, ".{}", fields[i].0),
            }
            .expect("writing to a string cannot fail");
        }
        units.context(error, self.site, note)
    }

    // Even (x, x) must be expanded once, since a member can fail.
    // Track the returned collections, including the initial pair.
    // A different computation can return the very same collection.
    fn lists(&mut self, left: List, right: List) -> bool {
        if !self.expanded.insert((left.id(), right.id())) {
            return true;
        }
        if left.len() != right.len() {
            return false;
        }
        self.path.push(Cursor {
            members: Members::Lists(left, right),
            next: 0,
        });
        true
    }

    fn records(&mut self, left: &Record, right: &Record) -> bool {
        if !self.expanded.insert((left.id(), right.id())) {
            return true;
        }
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
        self.path.push(Cursor {
            members: Members::Records(a, b),
            next: 0,
        });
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
        let equal = match left {
            Data::Null => matches!(right, Data::Null),
            Data::Boolean(a) => matches!(right, Data::Boolean(b) if a == b),
            Data::Number(a) => matches!(right, Data::Number(b) if a == b),
            Data::String(a) => matches!(right, Data::String(b) if a == b),
            Data::Arcanum(a) => matches!(right, Data::Arcanum(b) if a.identity() == b.identity()),
            Data::Record(a) => match right {
                Data::Record(b) => comparison.records(&a, &b),
                _ => false,
            },
            Data::List(a) => match right {
                Data::List(b) => comparison.lists(a, b),
                _ => false,
            },
            Data::Function(_) => {
                if matches!(right, Data::Function(_)) {
                    let error = self.units.error(
                        comparison.site,
                        ErrorKind::FunctionComparison,
                        "cannot compare functions",
                    );
                    return Err(comparison.context(self.units, error));
                }
                false
            },
        };
        if equal && let Some((a, b)) = comparison.next() {
            self.stack.push(Frame::CompareLeft(comparison, b));
            return Ok(Demand(a));
        }
        Ok(Return(Data::Boolean(equal != comparison.negate)))
    }
}

impl Trace for Comparison {
    fn trace(&self, marker: &mut Marker) {
        // The expanded set contains permanent serial numbers, not handles.
        for cursor in &self.path {
            match &cursor.members {
                Members::Lists(a, b) => {
                    a.trace(marker);
                    b.trace(marker);
                },
                Members::Records(a, b) => {
                    a.trace(marker);
                    b.trace(marker);
                },
            }
        }
    }
}
