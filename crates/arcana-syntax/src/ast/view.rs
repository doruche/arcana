use std::fmt;
use std::slice;
use std::sync::Arc;

use arcana_source::TextRange;

use super::{Ast, BinaryOp, UnaryOp, storage};

/// An expression in its original source unit.
#[derive(Clone, Copy)]
pub struct Expr<'a> {
    ast: &'a Ast,
    id: storage::Id,
}

impl<'a> Expr<'a> {
    pub(super) fn new(ast: &'a Ast, id: &storage::Id) -> Self {
        Self { ast, id: *id }
    }

    pub(super) fn index_in(self, ast: &Ast) -> usize {
        assert!(
            std::ptr::eq(self.ast, ast),
            "expression belongs to another AST"
        );
        self.id.0
    }

    fn node(self) -> &'a storage::Expr {
        &self.ast.tree[self.id]
    }

    pub fn range(self) -> TextRange {
        self.node().range.clone()
    }

    pub(super) fn for_each_child(self, mut visit: impl FnMut(Self)) {
        self.node()
            .kind
            .for_each_child(|id| visit(Expr::new(self.ast, id)));
    }

    /// The full source spelling, including delimiters and internal trivia.
    pub fn text(self) -> &'a str {
        self.ast
            .source()
            .slice(self.range())
            .expect("valid expression range")
    }

    pub fn kind(self) -> ExprKind<'a> {
        use storage::ExprKind as Node;

        let ast = self.ast;
        let child = |node| Expr::new(ast, node);
        let node = self.node();
        match &node.kind {
            Node::Identifier => ExprKind::Identifier(Identifier::new(ast, &node.range)),
            Node::Number => ExprKind::Number,
            Node::String(value) => ExprKind::String(Arc::clone(value)),
            Node::Boolean(value) => ExprKind::Boolean(*value),
            Node::Null => ExprKind::Null,
            Node::SourceRef { content } => ExprKind::SourceRef(SourceRef {
                expr: self,
                content,
            }),
            Node::Group(inner) => ExprKind::Group(child(inner)),
            Node::List(items) => ExprKind::List(Expressions::new(ast, items)),
            Node::Record(fields) => ExprKind::Record(Fields::new(ast, fields)),
            Node::Prefix { op, operand } => ExprKind::Prefix {
                op: *op,
                operand: child(operand),
            },
            Node::Binary { op, left, right } => ExprKind::Binary {
                op: *op,
                left: child(left),
                right: child(right),
            },
            Node::Call { callee, arguments } => ExprKind::Call {
                callee: child(callee),
                arguments: Expressions::new(ast, arguments),
            },
            Node::FieldAccess { record, name } => ExprKind::FieldAccess {
                record: child(record),
                name: Identifier::new(ast, name),
            },
            Node::Index { collection, index } => ExprKind::Index {
                collection: child(collection),
                index: child(index),
            },
            Node::Lambda { parameters, body } => ExprKind::Lambda {
                parameters: Parameters::new(ast, parameters),
                body: child(body),
            },
            Node::If {
                condition,
                consequent,
                alternative,
            } => ExprKind::If {
                condition: child(condition),
                consequent: child(consequent),
                alternative: child(alternative),
            },
            Node::Where { body, definitions } => ExprKind::Where {
                body: child(body),
                definitions: Definitions::new(ast, definitions),
            },
        }
    }
}

impl fmt::Debug for Expr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.node().fmt(f)
    }
}

/// Children borrow the same syntax tree as their parent.
pub enum ExprKind<'a> {
    Identifier(Identifier<'a>),
    Number,
    /// Decoded once and shared with consumers.
    String(Arc<str>),
    Boolean(bool),
    Null,
    SourceRef(SourceRef<'a>),
    Group(Expr<'a>),
    List(Expressions<'a>),
    Record(Fields<'a>),
    Prefix {
        op: UnaryOp,
        operand: Expr<'a>,
    },
    Binary {
        op: BinaryOp,
        left: Expr<'a>,
        right: Expr<'a>,
    },
    Call {
        callee: Expr<'a>,
        arguments: Expressions<'a>,
    },
    FieldAccess {
        record: Expr<'a>,
        name: Identifier<'a>,
    },
    Index {
        collection: Expr<'a>,
        index: Expr<'a>,
    },
    Lambda {
        parameters: Parameters<'a>,
        body: Expr<'a>,
    },
    If {
        condition: Expr<'a>,
        consequent: Expr<'a>,
        alternative: Expr<'a>,
    },
    Where {
        body: Expr<'a>,
        definitions: Definitions<'a>,
    },
}

#[derive(Clone, Copy)]
pub struct SourceRef<'a> {
    expr: Expr<'a>,
    content: &'a TextRange,
}

impl<'a> SourceRef<'a> {
    pub fn range(self) -> TextRange {
        self.expr.range()
    }

    pub fn text(self) -> &'a str {
        self.expr.text()
    }

    pub fn content_range(self) -> TextRange {
        self.content.clone()
    }

    /// The uninterpreted text between the angle brackets.
    pub fn content(self) -> &'a str {
        self.expr
            .ast
            .source()
            .slice(self.content_range())
            .expect("valid source reference content")
    }
}

/// A name in its original spelling, before normalization or resolution.
#[derive(Clone, Copy)]
pub struct Identifier<'a> {
    ast: &'a Ast,
    range: &'a TextRange,
}

impl<'a> Identifier<'a> {
    fn new(ast: &'a Ast, range: &'a TextRange) -> Self {
        Self { ast, range }
    }

    pub fn range(self) -> TextRange {
        self.range.clone()
    }

    pub fn text(self) -> &'a str {
        self.ast
            .source()
            .slice(self.range())
            .expect("valid identifier range")
    }
}

#[derive(Clone, Copy)]
pub struct Field<'a> {
    ast: &'a Ast,
    node: &'a storage::Field,
}

impl<'a> Field<'a> {
    fn new(ast: &'a Ast, node: &'a storage::Field) -> Self {
        Self { ast, node }
    }

    pub fn name(self) -> Identifier<'a> {
        Identifier::new(self.ast, &self.node.name)
    }

    pub fn value(self) -> Expr<'a> {
        Expr::new(self.ast, &self.node.value)
    }
}

#[derive(Clone, Copy)]
pub struct Definition<'a> {
    ast: &'a Ast,
    node: &'a storage::Definition,
}

impl<'a> Definition<'a> {
    fn new(ast: &'a Ast, node: &'a storage::Definition) -> Self {
        Self { ast, node }
    }

    pub fn name(self) -> Identifier<'a> {
        Identifier::new(self.ast, &self.node.name)
    }

    pub fn value(self) -> Expr<'a> {
        Expr::new(self.ast, &self.node.value)
    }
}

// Each iterator wraps a borrowed slice and constructs views only as requested.
macro_rules! members {
    ($iter:ident, $item:ident, $node:ty) => {
        #[derive(Clone)]
        pub struct $iter<'a> {
            ast: &'a Ast,
            nodes: slice::Iter<'a, $node>,
        }

        impl<'a> $iter<'a> {
            fn new(ast: &'a Ast, nodes: &'a [$node]) -> Self {
                Self {
                    ast,
                    nodes: nodes.iter(),
                }
            }
        }

        impl<'a> Iterator for $iter<'a> {
            type Item = $item<'a>;

            fn next(&mut self) -> Option<Self::Item> {
                self.nodes.next().map(|node| $item::new(self.ast, node))
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                self.nodes.size_hint()
            }
        }

        impl ExactSizeIterator for $iter<'_> {}
    };
}

members!(Expressions, Expr, storage::Id);
members!(Fields, Field, storage::Field);
members!(Parameters, Identifier, TextRange);
members!(Definitions, Definition, storage::Definition);
