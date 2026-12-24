//! Low-level syntax tree construction for producers.
//!
//! Every range must select its original spelling in the same source unit.
//! Child ranges lie inside their parent and members follow source order.
//! See [`super::Ast::from_storage`] for the handoff to consumers.

use std::fmt;
use std::ops::Index;
use std::sync::Arc;

use arcana_source::{SourceText, TextRange};

use super::{BinaryOp, UnaryOp};

/// The position of a syntax node in its tree.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Id(pub(super) usize);

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "n{}", self.0)
    }
}

/// Nodes are stored flat so releasing a tree takes constant call-stack space,
/// even when parsing fails partway through a long operator chain.
#[derive(Default)]
pub struct Tree {
    nodes: Vec<Expr>,
}

impl Tree {
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Every child must already exist in this tree.
    pub fn push(&mut self, expr: Expr) -> Id {
        let id = Id(self.nodes.len());
        self.nodes.push(expr);
        id
    }

    pub(super) fn check(&self, source: &SourceText, root: Id) {
        assert!(root.0 < self.len(), "missing syntax root");
        let mut attached = vec![false; self.len()];
        attached[root.0] = true;
        for (index, expr) in self.nodes.iter().enumerate() {
            let text = source
                .slice(expr.range.clone())
                .expect("invalid expression range");
            assert!(!text.is_empty(), "empty expression range");
            if let ExprKind::SourceRef { content } = &expr.kind {
                assert!(
                    text.starts_with('<')
                        && text.ends_with('>')
                        && *content == (expr.range.start + 1..expr.range.end - 1),
                    "invalid source reference range"
                );
            }
            let mut next = expr.range.start;
            expr.kind.for_each_part(|part| {
                let range = match part {
                    Part::Expr(child) => {
                        assert!(child.0 < index, "syntax child must precede its parent");
                        assert!(!attached[child.0], "syntax node used more than once");
                        attached[child.0] = true;
                        &self[child].range
                    },
                    Part::Name(range) => {
                        assert!(
                            !range.is_empty() && source.slice(range.clone()).is_some(),
                            "invalid name range"
                        );
                        range
                    },
                };
                assert!(
                    next <= range.start && range.end <= expr.range.end,
                    "syntax parts must follow source order inside their parent"
                );
                next = range.end;
            });
        }
        assert!(
            attached.into_iter().all(|used| used),
            "detached syntax node"
        );
    }
}

impl Index<Id> for Tree {
    type Output = Expr;

    fn index(&self, id: Id) -> &Expr {
        &self.nodes[id.0]
    }
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.nodes.iter().enumerate().map(|(i, expr)| (Id(i), expr)))
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub range: TextRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    Identifier,
    Number,
    /// The decoded sequence of Unicode scalar values.
    String(Arc<str>),
    Boolean(bool),
    Null,
    SourceRef {
        content: TextRange,
    },
    Group(Id),
    List(Vec<Id>),
    Record(Vec<Field>),
    Prefix {
        op: UnaryOp,
        operand: Id,
    },
    Binary {
        op: BinaryOp,
        left: Id,
        right: Id,
    },
    Call {
        callee: Id,
        arguments: Vec<Id>,
    },
    FieldAccess {
        record: Id,
        name: TextRange,
    },
    Index {
        collection: Id,
        index: Id,
    },
    Lambda {
        parameters: Vec<TextRange>,
        body: Id,
    },
    If {
        condition: Id,
        consequent: Id,
        alternative: Id,
    },
    Where {
        body: Id,
        definitions: Vec<Definition>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: TextRange,
    pub value: Id,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: TextRange,
    pub value: Id,
}

// Construction checks and traversal share the order of a node's parts.
pub(super) enum Part<'a> {
    Expr(Id),
    Name(&'a TextRange),
}

impl ExprKind {
    pub(super) fn for_each_part(&self, mut visit: impl FnMut(Part<'_>)) {
        match self {
            Self::Identifier
            | Self::Number
            | Self::String(_)
            | Self::Boolean(_)
            | Self::Null
            | Self::SourceRef { .. } => {},
            Self::Group(inner) => visit(Part::Expr(*inner)),
            Self::List(items) => {
                for &item in items {
                    visit(Part::Expr(item));
                }
            },
            Self::Record(fields) => {
                for field in fields {
                    visit(Part::Name(&field.name));
                    visit(Part::Expr(field.value));
                }
            },
            Self::Prefix { operand, .. } => visit(Part::Expr(*operand)),
            Self::Binary { left, right, .. } => {
                visit(Part::Expr(*left));
                visit(Part::Expr(*right));
            },
            Self::Call { callee, arguments } => {
                visit(Part::Expr(*callee));
                for &argument in arguments {
                    visit(Part::Expr(argument));
                }
            },
            Self::FieldAccess { record, name } => {
                visit(Part::Expr(*record));
                visit(Part::Name(name));
            },
            Self::Index { collection, index } => {
                visit(Part::Expr(*collection));
                visit(Part::Expr(*index));
            },
            Self::Lambda { parameters, body } => {
                for parameter in parameters {
                    visit(Part::Name(parameter));
                }
                visit(Part::Expr(*body));
            },
            Self::If {
                condition,
                consequent,
                alternative,
            } => {
                visit(Part::Expr(*condition));
                visit(Part::Expr(*consequent));
                visit(Part::Expr(*alternative));
            },
            Self::Where { body, definitions } => {
                visit(Part::Expr(*body));
                for definition in definitions {
                    visit(Part::Name(&definition.name));
                    visit(Part::Expr(definition.value));
                }
            },
        }
    }
}
