//! Show each code entry once, without following lexical links.

use std::collections::HashMap;
use std::io::{self, Write};

use arcana_computation::{
    Action, Arithmetic, CapturePlan, CodeId, Continuation, Form, Local, Operand, Order, Template,
    Unit,
};

use super::{Label, labels, list, located, separated};

pub(crate) fn computation(out: &mut impl Write, unit: &Unit, full: bool) -> io::Result<()> {
    // A use may precede its declaration in the listing. Number locals at
    // declarations so large, shared capture plans can stay compressed.
    let mut locals = HashMap::new();
    let mut declare = |local| {
        locals.insert(local, Label('l', locals.len()));
    };
    for (_, entry) in unit.entries() {
        match &entry.action {
            Action::LetRec { definitions, .. } => {
                for &(local, _) in definitions {
                    declare(local);
                }
            },
            Action::Return(Form::Function(lambda)) => {
                for &local in &lambda.parameters {
                    declare(local);
                }
            },
            _ => {},
        }
    }
    let printer = Printer {
        unit,
        full,
        locals,
        code: labels('c', unit.entries().map(|(id, _)| id)),
    };
    write!(out, "root ")?;
    printer.entry(out, unit.root())?;
    writeln!(out)?;
    for (id, code) in unit.entries() {
        write!(out, "{}\t{:?}\t", printer.code[&id], unit[code.site].range)?;
        printer.action(out, &code.action)?;
        writeln!(out)?;
    }
    Ok(())
}

struct Printer<'a> {
    unit: &'a Unit,
    full: bool,
    locals: HashMap<Local, Label>,
    code: HashMap<CodeId, Label>,
}

impl Printer<'_> {
    fn action(&self, out: &mut impl Write, action: &Action) -> io::Result<()> {
        match action {
            Action::Force(local) => write!(out, "force {}", self.locals[local]),
            Action::Load { content } => {
                write!(
                    out,
                    "load {}",
                    located(self.unit.text(content), content.clone())
                )
            },
            Action::LetRec {
                definitions,
                body,
                save,
            } => {
                write!(out, "letrec {{")?;
                separated(out, definitions, |out, (local, value)| {
                    write!(out, "{} = ", self.locals[local])?;
                    self.template(out, *value)
                })?;
                write!(out, "}} in {} ", self.code[body])?;
                self.captures(out, *save)
            },
            Action::Eval { first, save, then } => {
                write!(out, "eval {} save ", self.code[first])?;
                self.captures(out, *save)?;
                write!(out, " then ")?;
                self.continuation(out, then)
            },
            Action::Return(form) => {
                write!(out, "return ")?;
                self.form(out, form)
            },
        }
    }

    fn continuation(&self, out: &mut impl Write, then: &Continuation) -> io::Result<()> {
        use Continuation::*;
        match then {
            Apply(args) => {
                write!(out, "Apply ")?;
                self.operands(out, args.operands())
            },
            Branch { yes, no } => write!(out, "Branch {} else {}", self.code[yes], self.code[no]),
            Select(name) => write!(out, "Select {name:?}"),
            Index(index) => write!(out, "Index {}", self.code[index]),
            Negate => write!(out, "Negate"),
            Not => write!(out, "Not"),
            Decipher => write!(out, "Decipher"),
            ShortCircuit { stop_on, right } => {
                let op = if *stop_on { "or" } else { "and" };
                write!(out, "ShortCircuit {op} {}", self.code[right])
            },
            Equal { negate, right } => {
                let op = if *negate { "!=" } else { "==" };
                write!(out, "Compare {op} {}", self.code[right])
            },
            Arithmetic { op, right } => {
                write!(out, "Arithmetic {} {}", arithmetic(*op), self.code[right])
            },
            Order { op, right } => write!(out, "Compare {} {}", order(*op), self.code[right]),
        }
    }

    fn form(&self, out: &mut impl Write, form: &Form) -> io::Result<()> {
        match form {
            Form::Null => write!(out, "Null"),
            Form::Boolean(value) => write!(out, "Boolean {value}"),
            Form::String(value) => write!(out, "String {value:?}"),
            Form::Integer(digits) => write!(out, "Integer {:?}", self.unit.text(digits)),
            Form::Function(lambda) => {
                write!(out, "Function ")?;
                list(
                    out,
                    lambda.parameters.iter().map(|param| self.locals[param]),
                )?;
                write!(out, " -> {} ", self.code[&lambda.body])?;
                self.captures(out, lambda.captures)
            },
            Form::List(items) => {
                write!(out, "List ")?;
                self.operands(out, items)
            },
            Form::Record(fields) => {
                write!(out, "Record {{")?;
                separated(out, fields, |out, (name, value)| {
                    write!(out, "{name:?}: ")?;
                    self.operand(out, *value)
                })?;
                write!(out, "}}")
            },
            Form::Arcanum(value) => {
                write!(out, "Arcanum ")?;
                self.operand(out, *value)
            },
        }
    }

    fn captures(&self, out: &mut impl Write, plan: CapturePlan) -> io::Result<()> {
        const MAX_LOCALS: usize = 32;
        if !self.full && plan.len() > MAX_LOCALS {
            write!(out, "[{} locals]", plan.len())
        } else {
            list(
                out,
                self.unit.captures(plan).map(|local| self.locals[&local]),
            )
        }
    }

    fn entry(&self, out: &mut impl Write, value: Template) -> io::Result<()> {
        write!(out, "{}", self.code[&value.code])?;
        if value.origin != self.unit[value.code].site {
            write!(out, " origin {:?}", self.unit[value.origin].range)?;
        }
        Ok(())
    }

    fn template(&self, out: &mut impl Write, value: Template) -> io::Result<()> {
        self.entry(out, value)?;
        write!(out, " ")?;
        self.captures(out, value.captures)
    }

    fn operand(&self, out: &mut impl Write, value: Operand) -> io::Result<()> {
        match value {
            Operand::Reuse(local) => write!(out, "reuse {}", self.locals[&local]),
            Operand::Delay(value) => {
                write!(out, "delay ")?;
                self.template(out, value)
            },
        }
    }

    fn operands(&self, out: &mut impl Write, items: &[Operand]) -> io::Result<()> {
        write!(out, "[")?;
        separated(out, items, |out, &item| self.operand(out, item))?;
        write!(out, "]")
    }
}

fn arithmetic(op: Arithmetic) -> &'static str {
    match op {
        Arithmetic::Add => "+",
        Arithmetic::Subtract => "-",
        Arithmetic::Multiply => "*",
        Arithmetic::Divide => "/",
        Arithmetic::Remainder => "%",
    }
}

fn order(op: Order) -> &'static str {
    match op {
        Order::Less => "<",
        Order::LessEqual => "<=",
        Order::Greater => ">",
        Order::GreaterEqual => ">=",
    }
}
