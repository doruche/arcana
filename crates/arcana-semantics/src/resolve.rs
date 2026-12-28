//! Check the entire tree and reserve lexical bindings before emitting IR.

use std::collections::HashMap;

use arcana_bound::BindingId;
use arcana_bound::builder::Builder;
use arcana_diagnostics::Diagnostic;
use arcana_source::TextRange;
use arcana_syntax::ast::{Ast, Event, ExprKind, Fields, Identifier};
use arcana_syntax::identifier::normalize;

use crate::names::{duplicate, name};
use crate::scopes::Scopes;

/// Each lexical identifier in a single tree occupies a distinct source range.
/// Both declarations and references map to the same reserved binding.
#[derive(Default)]
pub(super) struct Bindings {
    occurrences: HashMap<TextRange, BindingId>,
}

impl Bindings {
    fn record(&mut self, identifier: Identifier<'_>, id: BindingId) {
        self.occurrences.insert(identifier.range(), id);
    }

    pub(super) fn get(&self, identifier: Identifier<'_>) -> BindingId {
        self.occurrences[&identifier.range()]
    }
}

pub(super) fn check(ast: &Ast, builder: &mut Builder) -> Result<Bindings, Vec<Diagnostic>> {
    let mut resolver = Resolver::default();
    for event in ast.walk() {
        match event {
            Event::Enter(expr) => match expr.kind() {
                ExprKind::Lambda { parameters, .. } => {
                    resolver.declare(parameters, "parameter", builder);
                },
                ExprKind::Where { definitions, .. } => {
                    resolver.declare(definitions.map(|d| d.name()), "definition", builder);
                },
                ExprKind::Identifier(identifier) => resolver.reference(identifier),
                ExprKind::Record(fields) => resolver.fields(fields),
                _ => {},
            },
            Event::Exit(expr) => {
                if matches!(
                    expr.kind(),
                    ExprKind::Lambda { .. } | ExprKind::Where { .. }
                ) {
                    resolver.scopes.exit();
                }
            },
        }
    }
    if resolver.errors.is_empty() {
        Ok(resolver.bindings)
    } else {
        // Trailing declarations are checked before earlier uses in the body.
        resolver.errors.sort_by_key(|error| error.range.start);
        Err(resolver.errors)
    }
}

#[derive(Default)]
struct Resolver<'ast> {
    scopes: Scopes<'ast>,
    bindings: Bindings,
    errors: Vec<Diagnostic>,
}

impl<'ast> Resolver<'ast> {
    fn declare(
        &mut self,
        declarations: impl ExactSizeIterator<Item = Identifier<'ast>>,
        role: &str,
        builder: &mut Builder,
    ) {
        self.scopes.enter(declarations.len());
        for identifier in declarations {
            let key = name(identifier);
            let normalized = key.normalized.clone();
            let id = builder.declare(key);
            self.bindings.record(identifier, id);
            if let Err(first) = self.scopes.insert(normalized, identifier, id) {
                self.errors.push(duplicate(role, identifier, first));
            }
        }
    }

    fn reference(&mut self, identifier: Identifier<'_>) {
        match self.scopes.lookup(&normalize(identifier.text())) {
            Some(binding) => self.bindings.record(identifier, binding),
            None => self.errors.push(Diagnostic::error(
                format!("unbound name '{}'", identifier.text()),
                identifier.range(),
            )),
        }
    }

    fn fields(&mut self, fields: Fields<'_>) {
        let mut seen = HashMap::with_capacity(fields.len());
        for field in fields {
            let key = normalize(field.name().text());
            if let Some(&first) = seen.get(&key) {
                self.errors.push(duplicate("field", field.name(), first));
            } else {
                seen.insert(key, field.name());
            }
        }
    }
}
