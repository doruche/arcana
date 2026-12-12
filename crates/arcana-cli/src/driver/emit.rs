use std::io::{self, Write};

use arcana_source::SourceText;
use arcana_syntax::Token;

#[derive(Clone, Copy, clap::ValueEnum)]
pub(super) enum Emit {
    /// Show complete tokens in the order the parser reads them.
    Tokens,
    /// Show the parsed expression tree and source ranges.
    Ast,
}

pub(super) fn token(
    output: &mut impl Write,
    source: &SourceText<'_>,
    token: &Token,
) -> io::Result<()> {
    let spelling = source
        .slice(token.range.clone())
        .expect("valid token range");
    writeln!(output, "{:?}\t{:?}\t{spelling:?}", token.range, token.kind)
}
