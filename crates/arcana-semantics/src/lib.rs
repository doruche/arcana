#![doc = include_str!("../README.md")]

mod names;

use std::collections::HashMap;
use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_ir::builder::Builder;
use arcana_ir::{BindingId, BindingKind, ExprId, ExprKind, Field, Unit};
use arcana_source::{SourceText, TextRange};
use arcana_syntax::ast::{self, Ast, ExprKind as Syntax};

use names::{duplicate, name, normalize};

/// Check an entire parsed unit, including all deferred expressions.
///
/// The result borrows only the original source. On failure, errors are in
/// source order and no partial unit is returned.
pub fn analyze<'src>(ast: &Ast<'src>) -> Result<Unit<'src>, Vec<Diagnostic>> {
    let mut analyzer = Analyzer {
        source: ast.source(),
        ir: Builder::new(ast.source()),
        scopes: Vec::new(),
        errors: Vec::new(),
    };
    let root = analyzer.expression(ast.root());
    if analyzer.errors.is_empty() {
        Ok(analyzer.ir.finish(root.expect("valid root")))
    } else {
        // Declarations in a trailing where block are visited before its body.
        analyzer.errors.sort_by_key(|error| error.range.start);
        Err(analyzer.errors)
    }
}

type Scope = HashMap<Arc<str>, (BindingId, TextRange)>;

struct Analyzer<'src> {
    source: &'src SourceText<'src>,
    ir: Builder<'src>,
    scopes: Vec<Scope>,
    errors: Vec<Diagnostic>,
}

impl<'src> Analyzer<'src> {
    // Missing children can only occur on paths that discard the builder.
    // Visit all siblings before propagating a missing ID.
    fn expression(&mut self, expr: ast::Expr<'_>) -> Option<ExprId> {
        let range = expr.range();
        let kind = match expr.kind() {
            Syntax::Group(inner) => return self.expression(inner),
            Syntax::Identifier(identifier) => ExprKind::Reference(self.resolve(identifier)?),
            Syntax::Number => ExprKind::Integer(self.text(&range)),
            Syntax::String(value) => ExprKind::String(value),
            Syntax::Boolean(value) => ExprKind::Boolean(value),
            Syntax::Null => ExprKind::Null,
            Syntax::SourceRef(reference) => {
                let content_range = reference.content_range();
                ExprKind::SourceRef {
                    content: self.text(&content_range),
                    content_range,
                }
            },
            Syntax::List(items) => ExprKind::List(self.expressions(items)),
            Syntax::Record(fields) => ExprKind::Record(self.record(fields)),
            Syntax::Prefix { op, operand } => ExprKind::Prefix {
                op,
                operand: self.expression(operand)?,
            },
            Syntax::Binary { op, left, right } => {
                let left = self.expression(left);
                let right = self.expression(right);
                ExprKind::Binary {
                    op,
                    left: left?,
                    right: right?,
                }
            },
            Syntax::Call { callee, arguments } => {
                let callee = self.expression(callee);
                let arguments = self.expressions(arguments);
                ExprKind::Call {
                    callee: callee?,
                    arguments,
                }
            },
            Syntax::FieldAccess {
                record,
                name: field,
            } => ExprKind::FieldAccess {
                record: self.expression(record)?,
                name: name(field),
            },
            Syntax::Index { collection, index } => {
                let collection = self.expression(collection);
                let index = self.expression(index);
                ExprKind::Index {
                    collection: collection?,
                    index: index?,
                }
            },
            Syntax::Lambda { parameters, body } => {
                let parameters = self.enter(parameters, "parameter");
                for &id in &parameters {
                    self.ir.bind(id, BindingKind::Parameter);
                }
                let body = self.expression(body);
                self.scopes.pop();
                ExprKind::Lambda {
                    parameters,
                    body: body?,
                }
            },
            Syntax::If {
                condition,
                consequent,
                alternative,
            } => {
                let condition = self.expression(condition);
                let consequent = self.expression(consequent);
                let alternative = self.expression(alternative);
                ExprKind::If {
                    condition: condition?,
                    consequent: consequent?,
                    alternative: alternative?,
                }
            },
            Syntax::Where { body, definitions } => {
                // All names are visible in the body and in every right-hand side.
                let names = definitions.clone().map(|definition| definition.name());
                let ids = self.enter(names, "definition");
                let body = self.expression(body);
                for (&id, definition) in ids.iter().zip(definitions) {
                    if let Some(value) = self.expression(definition.value()) {
                        self.ir.bind(id, BindingKind::Definition { value });
                    }
                }
                self.scopes.pop();
                ExprKind::Where {
                    body: body?,
                    definitions: ids,
                }
            },
        };
        Some(self.ir.expression(range, kind))
    }

    fn expressions(&mut self, items: ast::Expressions<'_>) -> Vec<ExprId> {
        items.filter_map(|item| self.expression(item)).collect()
    }

    fn record(&mut self, fields: ast::Fields<'_>) -> Vec<Field> {
        let mut seen = HashMap::with_capacity(fields.len());
        let mut result = Vec::with_capacity(fields.len());
        for field in fields {
            let key = name(field.name());
            if let Some(first) = seen.get(&key.normalized) {
                self.errors
                    .push(duplicate(self.source, "field", field.name(), first));
            } else {
                seen.insert(key.normalized.clone(), key.range.clone());
            }
            if let Some(value) = self.expression(field.value()) {
                result.push(Field { name: key, value });
            }
        }
        result
    }

    fn enter<'a>(
        &mut self,
        declarations: impl ExactSizeIterator<Item = ast::Identifier<'a>>,
        role: &str,
    ) -> Vec<BindingId> {
        let mut scope = Scope::with_capacity(declarations.len());
        let mut ids = Vec::with_capacity(declarations.len());
        for identifier in declarations {
            let key = name(identifier);
            let normalized = key.normalized.clone();
            let id = self.ir.declare(key);
            if let Some((_, first)) = scope.get(&normalized) {
                self.errors
                    .push(duplicate(self.source, role, identifier, first));
            } else {
                scope.insert(normalized, (id, identifier.range()));
            }
            ids.push(id);
        }
        self.scopes.push(scope);
        ids
    }

    fn resolve(&mut self, identifier: ast::Identifier<'_>) -> Option<BindingId> {
        let key = normalize(identifier.text());
        for scope in self.scopes.iter().rev() {
            if let Some(&(id, _)) = scope.get(key.as_ref()) {
                return Some(id);
            }
        }
        self.errors.push(Diagnostic::error(
            format!("unbound name '{}'", identifier.text()),
            identifier.range(),
        ));
        None
    }

    fn text(&self, range: &TextRange) -> &'src str {
        self.source
            .slice(range.clone())
            .expect("valid syntax range")
    }
}
