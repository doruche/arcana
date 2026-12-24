#![doc = include_str!("../README.md")]

use std::collections::HashSet;
use std::str::FromStr;

use arcana::{Arcanum, CollectionId, Error, Evaluation, Origin, Record, Value, View};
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
        message: Option<Value>,
        /// Additional data such as the arguments to an equality assertion.
        details: Option<Value>,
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

/// Results in depth-first field order. Empty groups contribute no entries.
#[derive(Debug)]
pub struct Report {
    /// Selected cases and problems encountered reaching them.
    pub entries: Vec<Entry>,
}

impl Report {
    /// Whether at least one case was found and all requested observations succeeded.
    pub fn is_success(&self) -> bool {
        !self.entries.is_empty()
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
pub fn run(eval: &mut Evaluation, mode: Mode, filter: Option<&Filter>) -> Report {
    let mut walk = Walk {
        path: String::new(),
        active: HashSet::new(),
        pending: vec![Step::Visit {
            prefix: 0,
            field: String::new(),
            value: eval.root(),
        }],
    };
    let filter = filter.map_or(&[][..], |filter| filter.0.as_slice());
    let mut entries = Vec::new();
    while let Some(value) = walk.next() {
        let field = filter.get(walk.active.len()).map(String::as_str);
        let outcome = match eval.observe(value) {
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
    Report { entries }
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

// Keeping only the prefix length per pending child avoids copying entire
// paths at every level. Remove a group on exit so aliases remain separate.
enum Step {
    Visit {
        prefix: usize,
        field: String,
        value: Value,
    },
    Leave(CollectionId),
}

struct Walk {
    path: String,
    active: HashSet<CollectionId>,
    pending: Vec<Step>,
}

impl Walk {
    fn next(&mut self) -> Option<Value> {
        while let Some(step) = self.pending.pop() {
            match step {
                Step::Leave(id) => {
                    self.active.remove(&id);
                },
                Step::Visit {
                    prefix,
                    field,
                    value,
                } => {
                    self.path.truncate(prefix);
                    if prefix > 0 {
                        self.path.push('.');
                    }
                    self.path.push_str(&field);
                    return Some(value);
                },
            }
        }
        None
    }

    fn descend(&mut self, group: Record, field: Option<&str>) -> Result<(), String> {
        // Cycles reuse a key. Infinite generators can return a fresh one each time.
        const MAX_GROUPS: usize = 1024;
        if self.active.len() >= MAX_GROUPS {
            return Err(format!("test suite exceeds {MAX_GROUPS} nested groups"));
        }
        if !self.active.insert(group.id()) {
            return Err("recursive test suite".into());
        }
        self.pending.push(Step::Leave(group.id()));
        let prefix = self.path.len();
        if let Some(field) = field {
            let value = group
                .get(field)
                .ok_or_else(|| format!("no test or group named '{field}'"))?;
            self.pending.push(Step::Visit {
                prefix,
                field: field.to_owned(),
                value,
            });
        } else {
            self.pending
                .extend(group.iter().rev().map(|(field, value)| Step::Visit {
                    prefix,
                    field: field.to_owned(),
                    value,
                }));
        }
        Ok(())
    }
}
