//! Assign labels to syntax and IR nodes here, independently of how their
//! IDs are stored or formatted for Rust debugging.

mod ast;
mod bound;
mod computation;

use std::collections::HashMap;
use std::fmt::{self, Display};
use std::hash::Hash;
use std::io::{self, Write};

use arcana_source::TextRange;
use arcana_syntax::{BinaryOp, Token, UnaryOp};

pub(crate) use ast::ast;
pub(crate) use bound::bound;
pub(crate) use computation::computation;

pub(crate) fn token(out: &mut impl Write, token: Token<'_>) -> io::Result<()> {
    writeln!(
        out,
        "{:?}\t{:?}\t{:?}",
        token.range(),
        token.kind(),
        token.text()
    )
}

#[derive(Clone, Copy)]
struct Label(char, usize);

impl Display for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.0, self.1)
    }
}

fn labels<K: Eq + Hash>(prefix: char, keys: impl Iterator<Item = K>) -> HashMap<K, Label> {
    keys.enumerate()
        .map(|(i, key)| (key, Label(prefix, i)))
        .collect()
}

fn located(text: &str, range: TextRange) -> impl Display + '_ {
    fmt::from_fn(move |f| write!(f, "{text:?}@{range:?}"))
}

fn separated<W: Write, T>(
    out: &mut W,
    items: impl IntoIterator<Item = T>,
    emit: impl Fn(&mut W, T) -> io::Result<()>,
) -> io::Result<()> {
    for (i, item) in items.into_iter().enumerate() {
        if i != 0 {
            write!(out, ", ")?;
        }
        emit(out, item)?;
    }
    Ok(())
}

fn list(out: &mut impl Write, items: impl IntoIterator<Item = impl Display>) -> io::Result<()> {
    write!(out, "[")?;
    separated(out, items, |out, item| write!(out, "{item}"))?;
    write!(out, "]")
}

fn prefix(op: UnaryOp) -> &'static str {
    match op {
        UnaryOp::Negate => "-",
        UnaryOp::Not => "not",
        UnaryOp::Arcanum => "arcanum",
        UnaryOp::Decipher => "decipher",
    }
}

fn binary(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Subtract => "-",
        BinaryOp::Multiply => "*",
        BinaryOp::Divide => "/",
        BinaryOp::Remainder => "%",
        BinaryOp::Less => "<",
        BinaryOp::LessEqual => "<=",
        BinaryOp::Greater => ">",
        BinaryOp::GreaterEqual => ">=",
        BinaryOp::Equal => "==",
        BinaryOp::NotEqual => "!=",
        BinaryOp::And => "and",
        BinaryOp::Or => "or",
    }
}
