//! Show each static computation once. Resolve capture plans to the locals
//! the machine will actually save, without following lexical links.

use std::fmt::{self, Display};
use std::io::{self, Write};

use arcana_computation::{Action, CapturePlan, Continuation, Form, Operand, Template, Unit};

pub(super) fn emit(out: &mut impl Write, unit: &Unit) -> io::Result<()> {
    writeln!(out, "root {}", entry(unit, unit.root()))?;
    for (id, code) in unit.entries() {
        write!(out, "{id:?}\t{:?}\t", unit[code.site].range)?;
        match &code.action {
            Action::Force(local) => write!(out, "force {local:?}")?,
            Action::Load { content } => write!(out, "load {:?} {content:?}", unit.text(content))?,
            Action::LetRec {
                definitions,
                body,
                save,
            } => {
                write!(out, "letrec {{")?;
                separated(out, definitions, |out, (local, value)| {
                    write!(out, "{local:?} = {}", template(unit, *value))
                })?;
                write!(out, "}} in {body:?} {}", captures(unit, *save))?;
            },
            Action::Eval { first, save, then } => {
                write!(out, "eval {first:?} save {} then ", captures(unit, *save))?;
                if let Continuation::Apply(args) = then {
                    write!(out, "Apply ")?;
                    operands(out, unit, args.operands())?;
                } else {
                    write!(out, "{then:?}")?;
                }
            },
            Action::Return(form) => {
                write!(out, "return ")?;
                match form {
                    Form::Integer(digits) => write!(out, "Integer({:?})", unit.text(digits))?,
                    Form::Function(lambda) => {
                        write!(
                            out,
                            "Function {:?} -> {:?} {}",
                            lambda.parameters,
                            lambda.body,
                            captures(unit, lambda.captures)
                        )?;
                    },
                    Form::List(items) => {
                        write!(out, "List ")?;
                        operands(out, unit, items)?;
                    },
                    Form::Record(fields) => {
                        write!(out, "Record {{")?;
                        separated(out, fields, |out, (name, value)| {
                            write!(out, "{name:?}: {}", operand(unit, *value))
                        })?;
                        write!(out, "}}")?;
                    },
                    Form::Arcanum(value) => write!(out, "Arcanum {}", operand(unit, *value))?,
                    Form::Null | Form::Boolean(_) | Form::String(_) => write!(out, "{form:?}")?,
                }
            },
        }
        writeln!(out)?;
    }
    Ok(())
}

fn captures(unit: &Unit, plan: CapturePlan) -> impl Display + '_ {
    fmt::from_fn(move |f| f.debug_list().entries(unit.captures(plan)).finish())
}

fn entry(unit: &Unit, value: Template) -> impl Display + '_ {
    fmt::from_fn(move |f| {
        write!(f, "{:?}", value.code)?;
        if value.origin != unit[value.code].site {
            write!(f, " origin {:?}", unit[value.origin].range)?;
        }
        Ok(())
    })
}

fn template(unit: &Unit, value: Template) -> impl Display + '_ {
    fmt::from_fn(move |f| {
        write!(
            f,
            "{} {}",
            entry(unit, value),
            captures(unit, value.captures)
        )
    })
}

fn operand(unit: &Unit, value: Operand) -> impl Display + '_ {
    fmt::from_fn(move |f| match value {
        Operand::Reuse(local) => write!(f, "reuse {local:?}"),
        Operand::Delay(value) => write!(f, "delay {}", template(unit, value)),
    })
}

fn operands(out: &mut impl Write, unit: &Unit, items: &[Operand]) -> io::Result<()> {
    write!(out, "[")?;
    separated(out, items, |out, &value| {
        write!(out, "{}", operand(unit, value))
    })?;
    write!(out, "]")
}

fn separated<W: Write, T>(
    out: &mut W,
    items: &[T],
    emit: impl Fn(&mut W, &T) -> io::Result<()>,
) -> io::Result<()> {
    for (i, item) in items.iter().enumerate() {
        if i != 0 {
            write!(out, ", ")?;
        }
        emit(out, item)?;
    }
    Ok(())
}
