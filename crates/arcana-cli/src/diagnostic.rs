use std::io::{self, Write};

use arcana_diagnostics::Diagnostic;
use arcana_source::SourceText;

pub(crate) fn report(
    name: &str,
    diagnostic: Diagnostic,
    source: Option<&SourceText<'_>>,
) -> io::Result<()> {
    let mut stderr = io::stderr().lock();
    if let Some(position) = source.and_then(|text| text.line_column(diagnostic.range.start)) {
        write!(stderr, "{name}:{}:{}", position.line, position.column)?;
    } else {
        write!(stderr, "{name}:{:?}", diagnostic.range)?;
    }
    writeln!(stderr, ": error: {}", diagnostic.message)
}
