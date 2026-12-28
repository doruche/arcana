use std::io::{self, Write};

use arcana_bound::{ExprKind, Unit};
use arcana_syntax::Token;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(crate) enum Emit {
    /// Show complete tokens in the order the parser reads them.
    Tokens,
    /// Show the parsed expression tree and source ranges.
    Ast,
    /// Show expressions and resolved bindings after static checks.
    #[value(alias = "ir")]
    Bound,
    /// Show deferred work, demands and the locals each computation needs.
    Computation,
}

pub(super) fn bound(output: &mut impl Write, unit: &Unit) -> io::Result<()> {
    writeln!(output, "root {:?}", unit.root())?;
    for (id, binding) in unit.bindings() {
        writeln!(
            output,
            "{id:?}\t{:?}\t{:?} {:?}",
            binding.name.range, binding.name.normalized, binding.kind
        )?;
    }
    for (id, expr) in unit.expressions() {
        write!(output, "{id:?}\t{:?}\t", expr.range)?;
        match &expr.kind {
            ExprKind::Integer => writeln!(output, "Integer({:?})", unit.text(&expr.range))?,
            ExprKind::SourceRef { content_range } => writeln!(
                output,
                "SourceRef {{ content: {:?}, content_range: {content_range:?} }}",
                unit.text(content_range)
            )?,
            kind => writeln!(output, "{kind:?}")?,
        }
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
