//! Show each code entry once, without following lexical links.

use std::fmt::{self, Display};
use std::io::{self, Write};

use arcana_computation::{Action, CapturePlan, Continuation, Form, Operand, Template, Unit};

pub(super) fn emit(out: &mut impl Write, unit: &Unit, full: bool) -> io::Result<()> {
    let printer = Printer { unit, full };
    writeln!(out, "root {}", printer.entry(unit.root()))?;
    for (id, code) in unit.entries() {
        write!(out, "{id:?}\t{:?}\t", unit[code.site].range)?;
        printer.action(out, &code.action)?;
        writeln!(out)?;
    }
    Ok(())
}

struct Printer<'a> {
    unit: &'a Unit,
    full: bool,
}

impl Printer<'_> {
    fn action(&self, out: &mut impl Write, action: &Action) -> io::Result<()> {
        match action {
            Action::Force(local) => write!(out, "force {local:?}"),
            Action::Load { content } => {
                write!(out, "load {:?} {content:?}", self.unit.text(content))
            },
            Action::LetRec {
                definitions,
                body,
                save,
            } => {
                write!(out, "letrec {{")?;
                separated(out, definitions, |out, (local, value)| {
                    write!(out, "{local:?} = {}", self.template(*value))
                })?;
                write!(out, "}} in {body:?} {}", self.captures(*save))
            },
            Action::Eval { first, save, then } => {
                write!(out, "eval {first:?} save {} then ", self.captures(*save))?;
                if let Continuation::Apply(args) = then {
                    write!(out, "Apply ")?;
                    self.operands(out, args.operands())
                } else {
                    write!(out, "{then:?}")
                }
            },
            Action::Return(form) => {
                write!(out, "return ")?;
                self.form(out, form)
            },
        }
    }

    fn form(&self, out: &mut impl Write, form: &Form) -> io::Result<()> {
        match form {
            Form::Integer(digits) => write!(out, "Integer({:?})", self.unit.text(digits)),
            Form::Function(lambda) => write!(
                out,
                "Function {:?} -> {:?} {}",
                lambda.parameters,
                lambda.body,
                self.captures(lambda.captures)
            ),
            Form::List(items) => {
                write!(out, "List ")?;
                self.operands(out, items)
            },
            Form::Record(fields) => {
                write!(out, "Record {{")?;
                separated(out, fields, |out, (name, value)| {
                    write!(out, "{name:?}: {}", self.operand(*value))
                })?;
                write!(out, "}}")
            },
            Form::Arcanum(value) => write!(out, "Arcanum {}", self.operand(*value)),
            Form::Null | Form::Boolean(_) | Form::String(_) => write!(out, "{form:?}"),
        }
    }

    fn captures(&self, plan: CapturePlan) -> impl Display + '_ {
        // Many nested closures can capture the same wide set. Read its
        // size directly to avoid expanding it at every level.
        const MAX_LOCALS: usize = 32;
        fmt::from_fn(move |f| {
            if !self.full && plan.len() > MAX_LOCALS {
                write!(f, "[{} locals]", plan.len())
            } else {
                f.debug_list().entries(self.unit.captures(plan)).finish()
            }
        })
    }

    fn entry(&self, value: Template) -> impl Display + '_ {
        fmt::from_fn(move |f| {
            write!(f, "{:?}", value.code)?;
            if value.origin != self.unit[value.code].site {
                write!(f, " origin {:?}", self.unit[value.origin].range)?;
            }
            Ok(())
        })
    }

    fn template(&self, value: Template) -> impl Display + '_ {
        fmt::from_fn(move |f| write!(f, "{} {}", self.entry(value), self.captures(value.captures)))
    }

    fn operand(&self, value: Operand) -> impl Display + '_ {
        fmt::from_fn(move |f| match value {
            Operand::Reuse(local) => write!(f, "reuse {local:?}"),
            Operand::Delay(value) => write!(f, "delay {}", self.template(value)),
        })
    }

    fn operands(&self, out: &mut impl Write, items: &[Operand]) -> io::Result<()> {
        write!(out, "[")?;
        separated(out, items, |out, &value| {
            write!(out, "{}", self.operand(value))
        })?;
        write!(out, "]")
    }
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
