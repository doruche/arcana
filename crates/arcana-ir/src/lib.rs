#![doc = include_str!("../README.md")]

pub mod builder;

use std::fmt;
use std::ops::Index;
use std::sync::Arc;

use arcana_source::{SourceText, TextRange};

// Grouping has already been decided by the parser. Both representations
// use the same vocabulary of operations.
pub use arcana_syntax::ast::{BinaryOp, UnaryOp};

/// One expression occurrence in a particular unit.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct ExprId(usize);

/// One lexical declaration in a particular unit, across all its uses.
#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub struct BindingId(usize);

impl fmt::Debug for ExprId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "e{}", self.0)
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
pub struct Expr<'src> {
    pub range: TextRange,
    pub kind: ExprKind<'src>,
}

/// Children and lexical references use distinct, unit-local IDs.
#[derive(Debug)]
pub enum ExprKind<'src> {
    /// All decimal digits, including leading zeros. Negation is a prefix.
    Integer(&'src str),
    /// Decoded without Unicode normalization.
    String(Arc<str>),
    Boolean(bool),
    Null,
    /// The exact text and location between the angle brackets.
    SourceRef {
        content: &'src str,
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
pub struct Unit<'src> {
    source: &'src SourceText<'src>,
    root: ExprId,
    expressions: Vec<Expr<'src>>,
    bindings: Vec<Binding>,
}

impl<'src> Unit<'src> {
    pub fn source(&self) -> &'src SourceText<'src> {
        self.source
    }

    pub fn root(&self) -> ExprId {
        self.root
    }

    pub fn expressions(&self) -> impl ExactSizeIterator<Item = (ExprId, &Expr<'src>)> {
        self.expressions
            .iter()
            .enumerate()
            .map(|(i, expr)| (ExprId(i), expr))
    }

    pub fn bindings(&self) -> impl ExactSizeIterator<Item = (BindingId, &Binding)> {
        self.bindings
            .iter()
            .enumerate()
            .map(|(i, binding)| (BindingId(i), binding))
    }

    /// Retrieves the original spelling of a range from this unit.
    ///
    /// # Panics
    ///
    /// Panics if the range is outside the source or splits a UTF-8 character.
    pub fn text(&self, range: &TextRange) -> &'src str {
        self.source.slice(range.clone()).expect("valid IR range")
    }
}

impl<'src> Index<ExprId> for Unit<'src> {
    type Output = Expr<'src>;

    fn index(&self, id: ExprId) -> &Self::Output {
        &self.expressions[id.0]
    }
}

impl Index<BindingId> for Unit<'_> {
    type Output = Binding;

    fn index(&self, id: BindingId) -> &Self::Output {
        &self.bindings[id.0]
    }
}

impl fmt::Debug for Unit<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Unit")
            .field("root", &self.root)
            .field("expressions", &self.expressions)
            .field("bindings", &self.bindings)
            .finish()
    }
}
