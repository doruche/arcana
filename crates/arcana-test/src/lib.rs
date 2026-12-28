#![doc = include_str!("../README.md")]

use std::collections::HashSet;
use std::fmt;
use std::ops::Range;
use std::str::FromStr;

use arcana::{Arcanum, CollectionId, Error, Evaluation, Handle, Origin, Record, View};
use arcana_syntax::identifier::{is_identifier, normalize};

/// Which parts of selected tests to observe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Discover case paths without opening their payloads.
    List,
    /// Demand a Boolean check from each case.
    Run,
}

/// A nonempty, dot-separated path of Arcana identifiers.
/// A path may select either a single case or a whole suite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filter(Vec<String>);

impl FromStr for Filter {
    type Err = String;

    fn from_str(path: &str) -> Result<Self, Self::Err> {
        let mut fields = Vec::new();
        for field in path.split('.') {
            if !is_identifier(field) {
                return Err(format!(
                    "expected a dot-separated path of identifiers, got {path:?}"
                ));
            }
            fields.push(normalize(field).into_owned());
        }
        Ok(Self(fields))
    }
}

/// The result of observing one case or a problem in the suite structure.
#[derive(Debug)]
pub enum Outcome {
    /// Found an Arcanum in [`Mode::List`].
    Listed,
    /// `check` yielded `true`.
    Passed,
    /// `check` yielded `false`. Diagnostics are optional and remain deferred.
    Failed {
        /// Optional failure explanation, conventionally a string.
        message: Option<Handle>,
        /// Additional data such as the arguments to an equality assertion.
        details: Option<Handle>,
    },
    /// A required observation failed.
    Error(Error),
    /// A value violated the protocol or the selected path was unavailable.
    Invalid(String),
}

/// One result with its position in the suite and the source of its computation.
#[derive(Debug)]
pub struct Entry {
    /// Normalized field path, empty for the root itself.
    pub path: String,
    /// Origin of the case or the branch that could not be traversed.
    pub origin: Origin,
    /// The observation result.
    pub outcome: Outcome,
}

// A finite graph can describe exponentially many paths. Limit the work of
// the consumer, independently of what it costs to evaluate each expression.
const MAX_GROUPS: usize = 1024;
const MAX_VISITS: usize = 100_000;
const MAX_PATH_BYTES: usize = 8 * 1024 * 1024;

/// Reason why traversal stopped before completing the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Too many nested groups on one path.
    Depth,
    /// Too many nodes, counting each path to a shared group separately.
    Visits,
    /// The cumulative size of the visited paths exceeded the byte budget.
    PathBytes,
}

impl fmt::Display for Limit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Depth => write!(f, "more than {MAX_GROUPS} nested groups"),
            Self::Visits => write!(f, "more than {MAX_VISITS} suite nodes"),
            Self::PathBytes => write!(f, "more than {MAX_PATH_BYTES} bytes of suite paths"),
        }
    }
}

/// Results in depth-first field order. Empty groups contribute no entries.
#[derive(Debug)]
pub struct Report {
    /// Selected cases and problems encountered reaching them.
    pub entries: Vec<Entry>,
    /// If set, entries cover only the prefix visited before this limit.
    pub limit: Option<Limit>,
}

impl Report {
    /// Whether at least one case was found and all requested observations succeeded.
    pub fn is_success(&self) -> bool {
        self.limit.is_none()
            && !self.entries.is_empty()
            && self
                .entries
                .iter()
                .all(|entry| matches!(entry.outcome, Outcome::Passed | Outcome::Listed))
    }
}

/// Walk a suite in one evaluation, optionally selecting an exact subtree.
/// A single case at the root is also accepted.
/// An error in one branch does not stop observation of later branches.
/// All handles in the report belong to `eval`.
/// A traversal limit stops the entire run and makes the report unsuccessful.
/// An individual evaluation can still diverge.
pub fn run(eval: &mut Evaluation, mode: Mode, filter: Option<&Filter>) -> Report {
    let mut walk = Walk {
        root: Some(eval.root()),
        ..Walk::default()
    };
    let filter = filter.map_or(&[][..], |filter| filter.0.as_slice());
    let mut entries = Vec::new();
    let mut limit = None;
    let mut visits = 0;
    let mut path_bytes = 0;
    while let Some(value) = walk.next() {
        visits += 1;
        path_bytes += walk.path.len();
        if visits > MAX_VISITS {
            limit = Some(Limit::Visits);
            break;
        }
        if path_bytes > MAX_PATH_BYTES {
            limit = Some(Limit::PathBytes);
            break;
        }
        let field = filter.get(walk.stack.len()).map(String::as_str);
        let outcome = match eval.observe(value) {
            Ok(View::Record(_)) if walk.stack.len() >= MAX_GROUPS => {
                limit = Some(Limit::Depth);
                break;
            },
            Ok(View::Record(group)) => match walk.descend(group, field) {
                Ok(()) => continue,
                Err(reason) => Outcome::Invalid(reason),
            },
            Ok(View::Arcanum(case)) => {
                if let Some(field) = field {
                    Outcome::Invalid(format!("cannot select '{field}' inside a test case"))
                } else if mode == Mode::List {
                    Outcome::Listed
                } else {
                    judge(eval, case).unwrap_or_else(Outcome::Error)
                }
            },
            Ok(other) => Outcome::Invalid(format!(
                "expected a record or test Arcanum, found {}",
                other.kind()
            )),
            Err(error) => Outcome::Error(error),
        };
        entries.push(Entry {
            path: walk.path.clone(),
            origin: eval.origin(value).expect("handle from this evaluation"),
            outcome,
        });
    }
    Report { entries, limit }
}

fn judge(eval: &mut Evaluation, case: Arcanum) -> Result<Outcome, Error> {
    let payload = eval.observe(case.payload())?;
    let View::Record(fields) = payload else {
        return Ok(Outcome::Invalid(format!(
            "expected a record as the case payload, found {}",
            payload.kind()
        )));
    };
    let Some(check) = fields.get("check") else {
        return Ok(Outcome::Invalid("case payload has no 'check' field".into()));
    };
    Ok(match eval.observe(check)? {
        View::Boolean(true) => Outcome::Passed,
        View::Boolean(false) => Outcome::Failed {
            message: fields.get("message"),
            details: fields.get("details"),
        },
        other => Outcome::Invalid(format!(
            "expected a Boolean 'check', found {}",
            other.kind()
        )),
    })
}

// One cursor per ancestor keeps pending work proportional to depth, even
// for a very wide group. A filter restricts the cursor to a single field.
struct Cursor {
    group: Record,
    prefix: usize,
    fields: Range<usize>,
}

#[derive(Default)]
struct Walk {
    root: Option<Handle>,
    path: String,
    active: HashSet<CollectionId>,
    stack: Vec<Cursor>,
}

impl Walk {
    fn next(&mut self) -> Option<Handle> {
        if let Some(root) = self.root.take() {
            return Some(root);
        }
        while let Some(cursor) = self.stack.last_mut() {
            if let Some(index) = cursor.fields.next() {
                let (field, value) = cursor.group.field_at(index).expect("index in this record");
                self.path.truncate(cursor.prefix);
                if cursor.prefix > 0 {
                    self.path.push('.');
                }
                self.path.push_str(field);
                return Some(value);
            }
            // An alias can be visited again after leaving the current path.
            self.active.remove(&cursor.group.id());
            self.stack.pop();
        }
        None
    }

    fn descend(&mut self, group: Record, field: Option<&str>) -> Result<(), String> {
        let fields = match field {
            Some(field) => {
                let index = group
                    .iter()
                    .position(|(name, _)| name == field)
                    .ok_or_else(|| format!("no test or group named '{field}'"))?;
                index..index + 1
            },
            None => 0..group.len(),
        };
        if !self.active.insert(group.id()) {
            return Err("recursive test suite".into());
        }
        self.stack.push(Cursor {
            group,
            prefix: self.path.len(),
            fields,
        });
        Ok(())
    }
}
