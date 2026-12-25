#![doc = include_str!("../README.md")]

pub mod builder;

use std::fmt;
use std::num::NonZeroUsize;
use std::ops::Index;
use std::sync::Arc;

use arcana_source::{SourceText, TextRange};

// Grouping has already been decided by the parser. Both representations
// use the same vocabulary of operations.
pub use arcana_syntax::{BinaryOp, UnaryOp};

/// One expression occurrence in a particular unit.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct ExprId(NonZeroUsize);

impl ExprId {
    // Reserve zero so a pass can store an optional result in one word.
    fn new(index: usize) -> Self {
        Self(NonZeroUsize::new(index + 1).expect("expression index fits a vector"))
    }

    fn index(self) -> usize {
        self.0.get() - 1
    }
}

/// One lexical declaration in a particular unit, across all its uses.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct BindingId(usize);

impl fmt::Debug for ExprId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "e{}", self.index())
    }
}

impl fmt::Debug for BindingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "b{}", self.0)
    }
}

/// A declaration, field name or selector with its original spelling location.
#[derive(Debug)]
pub struct Name {
    pub normalized: Arc<str>,
    pub range: TextRange,
}

/// The source of a binding's computation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BindingKind {
    Parameter,
    Definition { value: ExprId },
}

/// A binding's position in the scope that declares it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BindingPosition {
    /// The lambda or `where` expression introducing the binding.
    pub owner: ExprId,
    /// Zero-based index in its parameters or definitions, in source order.
    pub index: usize,
}

/// Free lexical bindings of an expression, including nested functions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Captures {
    /// All references are bound inside the expression.
    None,
    /// Every free reference resolves to this binding.
    One(BindingId),
    /// At least two distinct bindings are required.
    Multiple,
}

#[derive(Debug)]
pub struct Binding {
    pub name: Name,
    pub kind: BindingKind,
}

#[derive(Debug)]
pub struct Field {
    pub name: Name,
    pub value: ExprId,
}

#[derive(Debug)]
pub struct Expr {
    pub range: TextRange,
    pub kind: ExprKind,
}

/// Children and lexical references use distinct, unit-local IDs.
#[derive(Debug)]
pub enum ExprKind {
    /// The expression range selects all decimal digits, including leading zeros.
    /// Negation is a separate prefix operation.
    Integer,
    /// Decoded without Unicode normalization.
    String(Arc<str>),
    Boolean(bool),
    Null,
    /// The range selects the original text between the angle brackets.
    SourceRef {
        content_range: TextRange,
    },
    Reference(BindingId),
    List(Vec<ExprId>),
    Record(Vec<Field>),
    Prefix {
        op: UnaryOp,
        operand: ExprId,
    },
    Binary {
        op: BinaryOp,
        left: ExprId,
        right: ExprId,
    },
    Call {
        callee: ExprId,
        arguments: Vec<ExprId>,
    },
    FieldAccess {
        record: ExprId,
        name: Name,
    },
    Index {
        collection: ExprId,
        index: ExprId,
    },
    Lambda {
        parameters: Vec<BindingId>,
        body: ExprId,
    },
    If {
        condition: ExprId,
        consequent: ExprId,
        alternative: ExprId,
    },
    /// The definitions are in scope in the body and in every definition value.
    Where {
        body: ExprId,
        definitions: Vec<BindingId>,
    },
}

/// One statically valid source unit. Index with IDs obtained from this unit.
pub struct Unit {
    source: SourceText,
    root: ExprId,
    expressions: Vec<Expr>,
    bindings: Vec<Binding>,
    lexical: Lexical,
}

#[derive(Default)]
struct Lexical {
    positions: Vec<BindingPosition>,
    captures: Vec<Captures>,
}

impl Unit {
    pub fn source(&self) -> &SourceText {
        &self.source
    }

    pub fn root(&self) -> ExprId {
        self.root
    }

    pub fn expressions(&self) -> impl ExactSizeIterator<Item = (ExprId, &Expr)> {
        self.expressions
            .iter()
            .enumerate()
            .map(|(i, expr)| (ExprId::new(i), expr))
    }

    pub fn bindings(&self) -> impl ExactSizeIterator<Item = (BindingId, &Binding)> {
        self.bindings
            .iter()
            .enumerate()
            .map(|(i, binding)| (BindingId(i), binding))
    }

    /// Locate a declaration independently of the builder's allocation order.
    pub fn binding_position(&self, id: BindingId) -> BindingPosition {
        self.lexical.positions[id.0]
    }

    /// Classify the lexical environment needed by an expression, including
    /// the free references of any functions nested inside it.
    pub fn captures(&self, id: ExprId) -> Captures {
        self.lexical.captures[id.index()]
    }

    /// Retrieves the original spelling of a range from this unit.
    ///
    /// # Panics
    ///
    /// Panics if the range is outside the source or splits a UTF-8 character.
    pub fn text(&self, range: &TextRange) -> &str {
        self.source.slice(range.clone()).expect("valid IR range")
    }
}

impl Index<ExprId> for Unit {
    type Output = Expr;

    fn index(&self, id: ExprId) -> &Self::Output {
        &self.expressions[id.index()]
    }
}

impl Index<BindingId> for Unit {
    type Output = Binding;

    fn index(&self, id: BindingId) -> &Self::Output {
        &self.bindings[id.0]
    }
}

impl fmt::Debug for Unit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unit")
            .field("root", &self.root)
            .field("expressions", &self.expressions)
            .field("bindings", &self.bindings)
            .finish()
    }
}
