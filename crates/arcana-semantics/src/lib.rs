#![doc = include_str!("../README.md")]

mod names;
mod scopes;

use std::collections::HashMap;

use arcana_diagnostics::Diagnostic;
use arcana_ir::builder::Builder;
use arcana_ir::{BindingId, BindingKind, ExprId, ExprKind, Field, Unit};
use arcana_source::SourceText;
use arcana_syntax::ast::{self, Ast, Event, ExprKind as Syntax, ExprMap};

use names::{duplicate, name, normalize};
use scopes::Scopes;

/// Check an entire parsed unit, including all deferred expressions.
///
/// The result shares the source with the AST. On failure, errors are in
/// source order and no partial unit is returned.
pub fn analyze(ast: &Ast) -> Result<Unit, Vec<Diagnostic>> {
    let mut analyzer = Analyzer {
        source: ast.source(),
        ir: Builder::new(ast.source()),
        scopes: Scopes::default(),
        errors: Vec::new(),
    };

    let mut results = ast.expr_map(None);
    for event in ast.walk() {
        match event {
            Event::Enter(expr) => analyzer.enter(expr),
            Event::Exit(expr) => results[expr] = analyzer.lower(expr, &results),
        }
    }
    if analyzer.errors.is_empty() {
        let root = results[ast.root()].expect("checked root");
        Ok(analyzer.ir.finish(root))
    } else {
        // Declarations in a trailing where block are visited before its body.
        analyzer.errors.sort_by_key(|error| error.range.start);
        Err(analyzer.errors)
    }
}

struct Analyzer<'src> {
    source: &'src SourceText,
    ir: Builder,
    scopes: Scopes,
    errors: Vec<Diagnostic>,
}

impl Analyzer<'_> {
    fn enter(&mut self, expr: ast::Expr<'_>) {
        match expr.kind() {
            Syntax::Lambda { parameters, .. } => self.declare(parameters, "parameter"),
            Syntax::Where { definitions, .. } => {
                self.declare(definitions.map(|d| d.name()), "definition");
            },
            _ => {},
        }
    }

    fn declare<'a>(
        &mut self,
        declarations: impl ExactSizeIterator<Item = ast::Identifier<'a>>,
        role: &str,
    ) {
        self.scopes.enter(declarations.len());
        for identifier in declarations {
            let key = name(identifier);
            let normalized = key.normalized.clone();
            let id = self.ir.declare(key);
            if let Err(first) = self.scopes.insert(normalized, identifier.range(), id) {
                self.errors
                    .push(duplicate(self.source, role, identifier, &first));
            }
        }
    }

    // Even on failure, leave each scope and check every name. Once an
    // error prevents us from returning a unit, stop emitting expressions.
    fn lower(
        &mut self,
        expr: ast::Expr<'_>,
        results: &ExprMap<'_, Option<ExprId>>,
    ) -> Option<ExprId> {
        let result = |child| results[child].expect("checked child");
        let kind = match expr.kind() {
            Syntax::Identifier(identifier) => {
                let key = normalize(identifier.text());
                let Some(binding) = self.scopes.lookup(&key) else {
                    self.errors.push(Diagnostic::error(
                        format!("unbound name '{}'", identifier.text()),
                        identifier.range(),
                    ));
                    return None;
                };
                ExprKind::Reference(binding)
            },
            Syntax::Record(fields) => ExprKind::Record(self.record(fields, results)),
            Syntax::Lambda { body, .. } => {
                let parameters = self.end_scope()?;
                for &id in &parameters {
                    self.ir.bind(id, BindingKind::Parameter);
                }
                ExprKind::Lambda {
                    parameters,
                    body: result(body),
                }
            },
            Syntax::Where { body, definitions } => {
                let ids = self.end_scope()?;
                for (&id, definition) in ids.iter().zip(definitions) {
                    let value = result(definition.value());
                    self.ir.bind(id, BindingKind::Definition { value });
                }
                ExprKind::Where {
                    body: result(body),
                    definitions: ids,
                }
            },
            _ if !self.errors.is_empty() => return None,
            Syntax::Group(inner) => return results[inner],
            Syntax::Number => ExprKind::Integer,
            Syntax::String(value) => ExprKind::String(value),
            Syntax::Boolean(value) => ExprKind::Boolean(value),
            Syntax::Null => ExprKind::Null,
            Syntax::SourceRef(reference) => ExprKind::SourceRef {
                content_range: reference.content_range(),
            },
            Syntax::List(items) => ExprKind::List(items.map(result).collect()),
            Syntax::Prefix { op, operand } => ExprKind::Prefix {
                op,
                operand: result(operand),
            },
            Syntax::Binary { op, left, right } => ExprKind::Binary {
                op,
                left: result(left),
                right: result(right),
            },
            Syntax::Call { callee, arguments } => ExprKind::Call {
                callee: result(callee),
                arguments: arguments.map(result).collect(),
            },
            Syntax::FieldAccess {
                record,
                name: field,
            } => ExprKind::FieldAccess {
                record: result(record),
                name: name(field),
            },
            Syntax::Index { collection, index } => ExprKind::Index {
                collection: result(collection),
                index: result(index),
            },
            Syntax::If {
                condition,
                consequent,
                alternative,
            } => ExprKind::If {
                condition: result(condition),
                consequent: result(consequent),
                alternative: result(alternative),
            },
        };
        self.errors
            .is_empty()
            .then(|| self.ir.expression(expr.range(), kind))
    }

    fn end_scope(&mut self) -> Option<Vec<BindingId>> {
        let bindings = self.scopes.exit();
        self.errors.is_empty().then_some(bindings)
    }

    fn record(
        &mut self,
        fields: ast::Fields<'_>,
        results: &ExprMap<'_, Option<ExprId>>,
    ) -> Vec<Field> {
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
            if self.errors.is_empty() {
                result.push(Field {
                    name: key,
                    value: results[field.value()].expect("checked field"),
                });
            }
        }
        result
    }
}
