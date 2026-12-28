use arcana_bound::builder::Builder;
use arcana_bound::{BindingKind, ExprId, ExprKind, Field};
use arcana_syntax::ast::{Ast, Event, ExprKind as Syntax};

use crate::names::name;
use crate::resolve::Bindings;

pub(super) fn lower(ast: &Ast, bindings: &Bindings, builder: &mut Builder) -> ExprId {
    let mut results = ast.expr_map(None);
    for event in ast.walk() {
        let Event::Exit(expr) = event else { continue };
        let result = |child| results[child].expect("lowered child");
        let kind = match expr.kind() {
            Syntax::Group(inner) => {
                results[expr] = results[inner];
                continue;
            },
            Syntax::Identifier(id) => ExprKind::Reference(bindings.get(id)),
            Syntax::Number => ExprKind::Integer,
            Syntax::String(value) => ExprKind::String(value),
            Syntax::Boolean(value) => ExprKind::Boolean(value),
            Syntax::Null => ExprKind::Null,
            Syntax::SourceRef(reference) => ExprKind::SourceRef {
                content_range: reference.content_range(),
            },
            Syntax::List(items) => ExprKind::List(items.map(result).collect()),
            Syntax::Record(fields) => ExprKind::Record(
                fields
                    .map(|field| Field {
                        name: name(field.name()),
                        value: result(field.value()),
                    })
                    .collect(),
            ),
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
            Syntax::Lambda { parameters, body } => ExprKind::Lambda {
                parameters: parameters
                    .map(|parameter| {
                        let id = bindings.get(parameter);
                        builder.bind(id, BindingKind::Parameter);
                        id
                    })
                    .collect(),
                body: result(body),
            },
            Syntax::Where { body, definitions } => ExprKind::Where {
                body: result(body),
                definitions: definitions
                    .map(|definition| {
                        let id = bindings.get(definition.name());
                        let value = result(definition.value());
                        builder.bind(id, BindingKind::Definition { value });
                        id
                    })
                    .collect(),
            },
        };
        results[expr] = Some(builder.expression(expr.range(), kind));
    }
    results[ast.root()].expect("lowered root")
}
