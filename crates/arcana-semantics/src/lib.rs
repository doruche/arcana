#![doc = include_str!("../README.md")]

mod names;
mod scopes;

use std::collections::HashMap;

use arcana_diagnostics::Diagnostic;
use arcana_ir::builder::Builder;
use arcana_ir::{BindingKind, ExprId, ExprKind, Field, Unit};
use arcana_source::{SourceText, TextRange};
use arcana_syntax::ast::{self, Ast, Event, ExprKind as Syntax};

use names::{duplicate, name, normalize};
use scopes::Scopes;

/// Check an entire parsed unit, including all deferred expressions.
///
/// The result borrows only the original source. On failure, errors are in
/// source order and no partial unit is returned.
pub fn analyze<'src>(ast: &Ast<'src>) -> Result<Unit<'src>, Vec<Diagnostic>> {
    let mut analyzer = Analyzer {
        source: ast.source(),
        ir: Builder::new(ast.source()),
        scopes: Scopes::default(),
        errors: Vec::new(),
    };

    // Entry records where this expression's child results will begin.
    // Exit replaces those results with one ID, or None after an error.
    let mut starts = Vec::new();
    let mut results = Vec::new();
    for event in ast.walk() {
        match event {
            Event::Enter(expr) => {
                starts.push(results.len());
                analyzer.enter(expr);
            },
            Event::Exit(expr) => {
                let start = starts.pop().expect("matching entry");
                let result = analyzer.lower(expr, &results[start..]);
                results.truncate(start);
                results.push(result);
            },
        }
    }
    if analyzer.errors.is_empty() {
        let [Some(root)] = results[..] else {
            unreachable!("one complete expression")
        };
        Ok(analyzer.ir.finish(root))
    } else {
        // Declarations in a trailing where block are visited before its body.
        analyzer.errors.sort_by_key(|error| error.range.start);
        Err(analyzer.errors)
    }
}

struct Analyzer<'src> {
    source: &'src SourceText<'src>,
    ir: Builder<'src>,
    scopes: Scopes,
    errors: Vec<Diagnostic>,
}

impl<'src> Analyzer<'src> {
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

    // All direct children have been visited, even if some failed. Close
    // lexical scopes and check field names before propagating missing IDs.
    fn lower(&mut self, expr: ast::Expr<'_>, children: &[Option<ExprId>]) -> Option<ExprId> {
        let range = expr.range();
        let kind = match expr.kind() {
            Syntax::Group(_) => return children[0],
            Syntax::Identifier(identifier) => {
                let key = normalize(identifier.text());
                let Some(binding) = self.scopes.lookup(&key) else {
                    self.errors.push(Diagnostic::error(
                        format!("unbound name '{}'", identifier.text()),
                        range,
                    ));
                    return None;
                };
                ExprKind::Reference(binding)
            },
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
            Syntax::List(_) => ExprKind::List(children.iter().copied().collect::<Option<_>>()?),
            Syntax::Record(fields) => ExprKind::Record(self.record(fields, children)),
            Syntax::Prefix { op, .. } => ExprKind::Prefix {
                op,
                operand: children[0]?,
            },
            Syntax::Binary { op, .. } => ExprKind::Binary {
                op,
                left: children[0]?,
                right: children[1]?,
            },
            Syntax::Call { .. } => ExprKind::Call {
                callee: children[0]?,
                arguments: children[1..].iter().copied().collect::<Option<_>>()?,
            },
            Syntax::FieldAccess { name: field, .. } => ExprKind::FieldAccess {
                record: children[0]?,
                name: name(field),
            },
            Syntax::Index { .. } => ExprKind::Index {
                collection: children[0]?,
                index: children[1]?,
            },
            Syntax::Lambda { .. } => {
                let parameters = self.scopes.exit();
                for &id in &parameters {
                    self.ir.bind(id, BindingKind::Parameter);
                }
                ExprKind::Lambda {
                    parameters,
                    body: children[0]?,
                }
            },
            Syntax::If { .. } => ExprKind::If {
                condition: children[0]?,
                consequent: children[1]?,
                alternative: children[2]?,
            },
            Syntax::Where { .. } => {
                let definitions = self.scopes.exit();
                for (&id, &child) in definitions.iter().zip(&children[1..]) {
                    self.ir.bind(id, BindingKind::Definition { value: child? });
                }
                ExprKind::Where {
                    body: children[0]?,
                    definitions,
                }
            },
        };
        Some(self.ir.expression(range, kind))
    }

    fn record(&mut self, fields: ast::Fields<'_>, children: &[Option<ExprId>]) -> Vec<Field> {
        let mut seen = HashMap::with_capacity(fields.len());
        let mut result = Vec::with_capacity(fields.len());
        for (field, &child) in fields.zip(children) {
            let key = name(field.name());
            if let Some(first) = seen.get(&key.normalized) {
                self.errors
                    .push(duplicate(self.source, "field", field.name(), first));
            } else {
                seen.insert(key.normalized.clone(), key.range.clone());
            }
            if let Some(value) = child {
                result.push(Field { name: key, value });
            }
        }
        result
    }

    fn text(&self, range: &TextRange) -> &'src str {
        self.source
            .slice(range.clone())
            .expect("valid syntax range")
    }
}
