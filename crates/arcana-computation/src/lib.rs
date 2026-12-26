#![doc = include_str!("../README.md")]

mod captures;
mod lower;

use std::fmt;
use std::ops::Index;
use std::sync::Arc;

use arcana_source::{SourceText, TextRange};

pub use captures::Capture;
pub use lower::lower;

/// A static computation in one unit. Each entry can run many times.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct CodeId(usize);

impl fmt::Debug for CodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "c{}", self.0)
    }
}

/// A lexical variable in one unit. Its contents are always a handle to
/// a shared computation, even when the handle comes from another unit.
/// Declarations within a group are ordered by source position.
/// Every group follows all the declarations in its enclosing scopes.
#[derive(Clone, Copy, Eq, Hash, Ord, PartialOrd, PartialEq)]
pub struct Local(usize);

impl fmt::Debug for Local {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "l{}", self.0)
    }
}

/// A code entry and the locals to carry from the enclosing environment.
/// A function body also receives its parameters when the function is called.
/// The enclosing operation decides whether to allocate a shared cell.
#[derive(Clone, Copy, Debug)]
pub struct Template {
    pub code: CodeId,
    pub captures: Capture,
}

/// Produce a handle without asking for its outer value.
#[derive(Clone, Copy, Debug)]
pub enum Operand {
    /// Forward the binding's handle, including its origin.
    Reuse(Local),
    /// Allocate a fresh shared computation each time this operand is prepared.
    Delay(Template),
}

/// Construct one outer value. The integer's digits are in the source range
/// of the enclosing computation. A function takes its parameters in order.
#[derive(Debug)]
pub enum Form {
    Null,
    Boolean(bool),
    Integer,
    String(Arc<str>),
    List(Vec<Operand>),
    Record(Vec<(Arc<str>, Operand)>),
    Arcanum(Operand),
    Function(Arc<Lambda>),
}

/// The immutable definition shared by all closures of one lambda.
/// Capture the free locals when creating a closure. Supply the parameter
/// handles only when entering the body.
#[derive(Debug)]
pub struct Lambda {
    pub parameters: Box<[Local]>,
    pub captures: Capture,
    pub body: CodeId,
}

/// The argument list waiting for a callee. Preparing the operands can
/// capture a local several times even though the continuation saves it once.
#[derive(Debug)]
pub struct Arguments {
    operands: Box<[Operand]>,
    captures: usize,
}

impl Arguments {
    fn new(operands: Box<[Operand]>) -> Self {
        let captures = operands.iter().map(captures::operand).sum();
        Self { operands, captures }
    }

    pub fn operands(&self) -> &[Operand] {
        &self.operands
    }

    /// Total number of bindings carried by all newly delayed arguments.
    pub fn template_captures(&self) -> usize {
        self.captures
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

#[derive(Clone, Copy, Debug)]
pub enum Order {
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
}

/// Work to perform on a successful outer value.
/// Check that value's kind before starting an index or a numeric right
/// operand. Check callability and arity before preparing arguments.
#[derive(Clone, Debug)]
pub enum Continuation {
    Apply(Arc<Arguments>),
    Branch {
        yes: CodeId,
        no: CodeId,
    },
    Select(Arc<str>),
    Index(CodeId),
    Negate,
    Not,
    Decipher,
    /// Require a Boolean. Return it on a match, otherwise require a
    /// Boolean from the right operand.
    ShortCircuit {
        stop_on: bool,
        right: CodeId,
    },
    /// Establish both outer values before starting structural comparison.
    Equal {
        negate: bool,
        right: CodeId,
    },
    Arithmetic {
        op: Arithmetic,
        right: CodeId,
    },
    Order {
        op: Order,
        right: CodeId,
    },
}

/// One demand for an outer value, without an implicit memoization point.
#[derive(Debug)]
pub enum Action {
    Return(Form),
    Force(Local),
    /// Resolve the original text between angle brackets on demand.
    Load {
        content: TextRange,
    },
    /// Reserve all definitions before capturing any of their environments.
    /// Each definition gets its own shared computation, even for an alias.
    LetRec {
        definitions: Vec<(Local, Template)>,
        /// Enter the body directly with its free locals from the extended
        /// scope. The body needs no new cell.
        body: Template,
    },
    /// Save the continuation's free locals and evaluate the first input
    /// in the current environment. Only a successful result enters `then`.
    Eval {
        first: CodeId,
        save: Capture,
        then: Continuation,
    },
}

/// A static action and the source range used for its origin and diagnostics.
#[derive(Debug)]
pub struct Computation {
    pub range: TextRange,
    pub action: Action,
    template_captures: usize,
}

impl Computation {
    /// Total number of bindings captured by the direct templates of this
    /// action, excluding any continuation. See [`Arguments::template_captures`]
    /// for the work done at application.
    pub fn template_captures(&self) -> usize {
        self.template_captures
    }
}

/// A complete static program for one source unit. IDs and capture plans
/// belong to this unit. No runtime handles or file resolutions live here.
pub struct Unit {
    source: SourceText,
    root: CodeId,
    code: Vec<Computation>,
    uses: captures::Uses,
}

impl Unit {
    pub fn source(&self) -> &SourceText {
        &self.source
    }

    pub fn root(&self) -> CodeId {
        self.root
    }

    pub fn computations(&self) -> impl ExactSizeIterator<Item = (CodeId, &Computation)> {
        self.code.iter().enumerate().map(|(i, c)| (CodeId(i), c))
    }

    /// Each free local in the plan exactly once, including uses in nested
    /// code that may never run. Distinct locals can refer to the same cell.
    /// Enumeration specifies neither a storage layout nor a demand order.
    pub fn captures(&self, plan: Capture) -> impl ExactSizeIterator<Item = Local> + '_ {
        self.uses.captures(plan)
    }

    /// Recover a spelling from this unit's source.
    ///
    /// # Panics
    ///
    /// Panics if the range is outside the source or splits a UTF-8 character.
    pub fn text(&self, range: &TextRange) -> &str {
        self.source.slice(range.clone()).expect("valid code range")
    }
}

impl Index<CodeId> for Unit {
    type Output = Computation;

    fn index(&self, id: CodeId) -> &Computation {
        &self.code[id.0]
    }
}
