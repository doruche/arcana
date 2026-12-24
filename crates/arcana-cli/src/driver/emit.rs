use std::io::{self, Write};

use arcana_ir::Unit;
use arcana_syntax::Token;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Emit {
    /// Show complete tokens in the order the parser reads them.
    Tokens,
    /// Show the parsed expression tree and source ranges.
    Ast,
    /// Show expressions and resolved bindings after static checks.
    Ir,
}

pub(super) fn ir(output: &mut impl Write, unit: &Unit<'_>) -> io::Result<()> {
    writeln!(output, "root {:?}", unit.root())?;
    for (id, binding) in unit.bindings() {
        writeln!(
            output,
            "{id:?}\t{:?}\t{:?} {:?}",
            binding.name.range, binding.name.normalized, binding.kind
        )?;
    }
    for (id, expr) in unit.expressions() {
        writeln!(output, "{id:?}\t{:?}\t{:?}", expr.range, expr.kind)?;
    }
    Ok(())
}

pub(super) fn token(output: &mut impl Write, token: Token<'_>) -> io::Result<()> {
    writeln!(
        output,
        "{:?}\t{:?}\t{:?}",
        token.range(),
        token.kind(),
        token.text()
    )
}
