use std::io::{self, Write};

use arcana_syntax::Token;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Emit {
    /// Show complete tokens in the order the parser reads them.
    Tokens,
    /// Show the parsed expression tree and source ranges.
    Ast,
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
