#![doc = include_str!("../README.md")]

mod captures;
mod inputs;
mod lower;

use std::fmt;
use std::ops::Index;
use std::sync::Arc;

use arcana_source::{SourceText, TextRange};

pub use captures::CapturePlan;
pub use lower::lower;

/// The address of a static code entry in one unit.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct CodeId(usize);

impl fmt::Debug for CodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "c{}", self.0)
    }
}

/// A source location in one unit. Index the unit with this ID to read
/// the location independently of any code generated for it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SiteId(usize);

#[derive(Debug)]
pub struct SourceSite {
    pub range: TextRange,
    /// Whether the source expression itself is a call. A call reached
    /// inside a branch does not make the conditional a call.
    pub is_call: bool,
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

/// Instructions for creating a deferred computation. Keep its origin for
/// the lifetime of the handle, even if the code runs at a different site.
#[derive(Clone, Copy, Debug)]
pub struct Template {
    pub origin: SiteId,
    pub code: CodeId,
    pub captures: CapturePlan,
}

/// Produce a handle without asking for its outer value.
#[derive(Clone, Copy, Debug)]
pub enum Operand {
    /// Forward the binding's handle, including its origin.
    Reuse(Local),
    /// Allocate a fresh shared computation each time this operand is prepared.
    Delay(Template),
}

/// Construct one outer value.
#[derive(Debug)]
pub enum Form {
    Null,
    Boolean(bool),
    /// Read only these decimal digits when the number is demanded.
    Integer(TextRange),
    String(Arc<str>),
    List(Vec<Operand>),
    Record(Vec<(Arc<str>, Operand)>),
    Arcanum(Operand),
    Function(Arc<Lambda>),
}

/// The immutable definition shared by all closures of one lambda.
/// Capture the free locals when creating a closure. Supply the parameter
/// handles only when entering the body.
#[derive(Clone, Debug)]
pub struct Lambda {
    pub parameters: Box<[Local]>,
    pub captures: CapturePlan,
    pub body: CodeId,
}

/// The argument list waiting for a callee. Preparing the operands can
/// capture a local several times even though the continuation saves it once.
#[derive(Clone, Debug)]
pub struct Arguments {
    operands: Box<[Operand]>,
    capture_count: usize,
}

impl Arguments {
    pub fn operands(&self) -> &[Operand] {
        &self.operands
    }

    /// Total number of bindings carried by all newly delayed arguments.
    pub fn capture_count(&self) -> usize {
        self.capture_count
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
        body: CodeId,
        save: CapturePlan,
    },
    /// Save the continuation's free locals and evaluate the first input
    /// in the current environment. Only a successful result enters `then`.
    Eval {
        first: CodeId,
        save: CapturePlan,
        then: Continuation,
    },
}

/// An executable action and the site of its operation. The same entry
/// can run in many different environments.
#[derive(Debug)]
pub struct CodeEntry {
    pub site: SiteId,
    pub action: Action,
    capture_count: usize,
}

impl CodeEntry {
    /// Total bindings in the projections performed on entry. Count a
    /// binding once per plan, even if several plans save the same local.
    /// `LetRec` includes the body and each definition. `Eval` counts only
    /// the saved continuation. Preparing arguments after checking arity
    /// has a separate [`Arguments::capture_count`].
    pub fn capture_count(&self) -> usize {
        self.capture_count
    }
}

/// A complete static program for one source unit. IDs and capture plans
/// belong to this unit. No runtime handles or file resolutions live here.
pub struct Unit {
    source: SourceText,
    root: Template,
    code: Vec<CodeEntry>,
    sites: Vec<SourceSite>,
    uses: captures::Uses,
}

impl Unit {
    // The root template must reach every entry exactly once through
    // structural edges. Recursive references go through locals.
    // Number fresh locals in declaration order within each group, above
    // every enclosing local. Force and Reuse must name locals in scope.
    // A declaration seen in a previous sibling does not qualify.
    //
    // Input analysis assumes these invariants and replaces all capture
    // plans and totals, so assembly can leave those fields empty.
    fn from_code(
        source: SourceText,
        mut root: Template,
        mut code: Vec<CodeEntry>,
        sites: Vec<SourceSite>,
    ) -> Self {
        let uses = inputs::analyze(&mut root, &mut code);
        Self {
            source,
            root,
            code,
            sites,
            uses,
        }
    }

    pub fn source(&self) -> &SourceText {
        &self.source
    }

    /// The shared entry of this unit. Its capture plan is empty.
    pub fn root(&self) -> Template {
        self.root
    }

    /// Every code entry once, in storage order. Execution starts at
    /// [`Self::root`] and follows structural edges and lexical references.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = (CodeId, &CodeEntry)> {
        self.code.iter().enumerate().map(|(i, c)| (CodeId(i), c))
    }

    /// Each free local in the plan exactly once, including uses in nested
    /// code that may never run. Distinct locals can refer to the same cell.
    /// Enumeration specifies neither a storage layout nor a demand order.
    pub fn captures(&self, plan: CapturePlan) -> impl ExactSizeIterator<Item = Local> + '_ {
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
    type Output = CodeEntry;

    fn index(&self, id: CodeId) -> &CodeEntry {
        &self.code[id.0]
    }
}

impl Index<SiteId> for Unit {
    type Output = SourceSite;

    fn index(&self, id: SiteId) -> &SourceSite {
        &self.sites[id.0]
    }
}
