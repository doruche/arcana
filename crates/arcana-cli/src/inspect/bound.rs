use std::io::{self, Write};

use arcana_bound::{BindingKind, ExprKind, Name, Unit};

use super::{binary, labels, list, located, prefix, separated};

fn name(field: &Name) -> impl std::fmt::Display + '_ {
    located(&field.normalized, field.range.clone())
}

pub(crate) fn bound(out: &mut impl Write, unit: &Unit) -> io::Result<()> {
    let bindings = labels('b', unit.bindings().map(|(id, _)| id));
    let exprs = labels('e', unit.expressions().map(|(id, _)| id));
    writeln!(out, "root {}", exprs[&unit.root()])?;
    for (id, binding) in unit.bindings() {
        write!(out, "{}\t{:?}\t", bindings[&id], binding.name.range)?;
        let name = &binding.name.normalized;
        match binding.kind {
            BindingKind::Parameter => writeln!(out, "Parameter {name:?}")?,
            BindingKind::Definition { value } => {
                writeln!(out, "Definition {name:?} = {}", exprs[&value])?;
            },
        }
    }
    for (id, expr) in unit.expressions() {
        use ExprKind::*;
        write!(out, "{}\t{:?}\t", exprs[&id], expr.range)?;
        match &expr.kind {
            Integer => write!(out, "Integer {:?}", unit.text(&expr.range))?,
            String(value) => write!(out, "String {value:?}")?,
            Boolean(value) => write!(out, "Boolean {value}")?,
            Null => write!(out, "Null")?,
            SourceRef { content_range } => {
                write!(
                    out,
                    "SourceRef {}",
                    located(unit.text(content_range), content_range.clone())
                )?;
            },
            Reference(id) => write!(out, "Reference {}", bindings[id])?,
            List(items) => {
                write!(out, "List ")?;
                list(out, items.iter().map(|item| exprs[item]))?;
            },
            Record(fields) => {
                write!(out, "Record {{")?;
                separated(out, fields, |out, field| {
                    write!(out, "{}: {}", name(&field.name), exprs[&field.value])
                })?;
                write!(out, "}}")?;
            },
            Prefix { op, operand } => write!(out, "Prefix {} {}", prefix(*op), exprs[operand])?,
            Binary { op, left, right } => {
                write!(
                    out,
                    "Binary {} {} {}",
                    exprs[left],
                    binary(*op),
                    exprs[right]
                )?;
            },
            Call { callee, arguments } => {
                write!(out, "Call {} ", exprs[callee])?;
                list(out, arguments.iter().map(|arg| exprs[arg]))?;
            },
            FieldAccess {
                record,
                name: field,
            } => {
                write!(out, "FieldAccess {} {}", exprs[record], name(field))?;
            },
            Index { collection, index } => {
                write!(out, "Index {} {}", exprs[collection], exprs[index])?
            },
            Lambda { parameters, body } => {
                write!(out, "Lambda ")?;
                list(out, parameters.iter().map(|param| bindings[param]))?;
                write!(out, " -> {}", exprs[body])?;
            },
            If {
                condition,
                consequent,
                alternative,
            } => {
                write!(
                    out,
                    "If {} then {} else {}",
                    exprs[condition], exprs[consequent], exprs[alternative]
                )?;
            },
            Where { body, definitions } => {
                write!(out, "Where {} ", exprs[body])?;
                list(out, definitions.iter().map(|def| bindings[def]))?;
            },
        }
        writeln!(out)?;
    }
    Ok(())
}
