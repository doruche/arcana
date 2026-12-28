use std::io::{self, Write};

use arcana_syntax::ast::{Ast, Event, Expr, ExprKind, Identifier};

use super::{Label, binary, list, located, prefix, separated};

fn nodes(ast: &Ast) -> impl Iterator<Item = Expr<'_>> {
    ast.walk().filter_map(|event| match event {
        Event::Enter(_) => None,
        Event::Exit(expr) => Some(expr),
    })
}

fn name(id: Identifier<'_>) -> impl std::fmt::Display + '_ {
    located(id.text(), id.range())
}

pub(crate) fn ast(out: &mut impl Write, ast: &Ast) -> io::Result<()> {
    let mut ids = ast.expr_map(Label('n', 0));
    for (i, expr) in nodes(ast).enumerate() {
        ids[expr] = Label('n', i);
    }
    writeln!(out, "root {}", ids[ast.root()])?;
    for expr in nodes(ast) {
        use ExprKind::*;
        write!(out, "{}\t{:?}\t", ids[expr], expr.range())?;
        match expr.kind() {
            Identifier(id) => write!(out, "Identifier {:?}", id.text())?,
            Number => write!(out, "Number {:?}", expr.text())?,
            String(value) => {
                write!(out, "String {value:?}")?;
                let raw = expr.text();
                if raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) != Some(&*value) {
                    write!(out, " from {raw:?}")?;
                }
            },
            Boolean(value) => write!(out, "Boolean {value}")?,
            Null => write!(out, "Null")?,
            SourceRef(r) => write!(out, "SourceRef {}", located(r.content(), r.content_range()))?,
            Group(inner) => write!(out, "Group {}", ids[inner])?,
            List(items) => {
                write!(out, "List ")?;
                list(out, items.map(|item| ids[item]))?;
            },
            Record(fields) => {
                write!(out, "Record {{")?;
                separated(out, fields, |out, field| {
                    write!(out, "{}: {}", name(field.name()), ids[field.value()])
                })?;
                write!(out, "}}")?;
            },
            Prefix { op, operand } => write!(out, "Prefix {} {}", prefix(op), ids[operand])?,
            Binary { op, left, right } => {
                write!(out, "Binary {} {} {}", ids[left], binary(op), ids[right])?;
            },
            Call { callee, arguments } => {
                write!(out, "Call {} ", ids[callee])?;
                list(out, arguments.map(|arg| ids[arg]))?;
            },
            FieldAccess {
                record,
                name: field,
            } => {
                write!(out, "FieldAccess {} {}", ids[record], name(field))?;
            },
            Index { collection, index } => write!(out, "Index {} {}", ids[collection], ids[index])?,
            Lambda { parameters, body } => {
                write!(out, "Lambda ")?;
                list(out, parameters.map(name))?;
                write!(out, " -> {}", ids[body])?;
            },
            If {
                condition,
                consequent,
                alternative,
            } => {
                write!(
                    out,
                    "If {} then {} else {}",
                    ids[condition], ids[consequent], ids[alternative]
                )?;
            },
            Where { body, definitions } => {
                write!(out, "Where {} {{", ids[body])?;
                separated(out, definitions, |out, def| {
                    write!(out, "{} = {}", name(def.name()), ids[def.value()])
                })?;
                write!(out, "}}")?;
            },
        }
        writeln!(out)?;
    }
    Ok(())
}
