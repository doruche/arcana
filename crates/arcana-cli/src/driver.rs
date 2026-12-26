mod computation;
mod emit;

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use arcana_diagnostics::Diagnostic;
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

use crate::ui::Diagnostics;
pub(crate) use emit::Emit;

pub(crate) fn run(input: &Path, emit: Option<Emit>) -> io::Result<ExitCode> {
    let (name, bytes) = if input.as_os_str() == "-" {
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes)?;
        ("<stdin>".into(), bytes)
    } else {
        let bytes = fs::read(input).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", input.display()))
        })?;
        (input.to_string_lossy(), bytes)
    };

    let source = match SourceText::from_bytes(bytes) {
        Ok(source) => source,
        Err(error) => {
            let diagnostic = Diagnostic::invalid_utf8(&error);
            Diagnostics::new().source(
                &mut anstream::stderr().lock(),
                &name,
                None,
                &[diagnostic],
            )?;
            return Ok(ExitCode::FAILURE);
        },
    };

    let mut output = io::stdout().lock();
    let errors = inspect(&source, emit, &mut output)?;
    output.flush()?;
    if errors.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let mut stderr = io::BufWriter::new(anstream::stderr().lock());
    Diagnostics::new().source(&mut stderr, &name, Some(&source), &errors)?;
    stderr.flush()?;
    Ok(ExitCode::FAILURE)
}

fn inspect(
    source: &SourceText,
    emit: Option<Emit>,
    output: &mut impl Write,
) -> io::Result<Vec<Diagnostic>> {
    let parser = Parser::new(source);
    if let Some(Emit::Tokens) = emit {
        let mut written = Ok(());
        let result = parser
            .on_token(|token| {
                if written.is_ok() {
                    written = emit::token(output, token);
                }
            })
            .parse();
        written?;
        return Ok(result.err().into_iter().collect());
    }
    let ast = match parser.parse() {
        Ok(ast) => ast,
        Err(error) => return Ok(vec![error]),
    };
    if let Some(Emit::Ast) = emit {
        writeln!(output, "{ast:#?}")?;
    } else {
        let unit = match analyze(&ast) {
            Ok(unit) => unit,
            Err(errors) => return Ok(errors),
        };
        drop(ast);
        if let Some(Emit::Bound) = emit {
            emit::bound(output, &unit)?;
        } else if let Some(Emit::Computation) = emit {
            computation::emit(output, &arcana_computation::lower(&unit))?;
        }
    }
    Ok(Vec::new())
}
