mod emit;

use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use arcana_diagnostics::Diagnostic;
use arcana_parser::Parser;
use arcana_source::SourceText;

use emit::Emit;

#[derive(clap::Args)]
pub(crate) struct DriverArgs {
    /// Source file to inspect, or - for standard input.
    input: PathBuf,
    /// Output to produce while parsing the source unit.
    #[arg(long, value_enum)]
    emit: Emit,
}

pub(crate) fn run(args: DriverArgs) -> io::Result<ExitCode> {
    let input = args.input;
    let (name, bytes) = if input.as_os_str() == "-" {
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes)?;
        ("<stdin>".into(), bytes)
    } else {
        let bytes = fs::read(&input).map_err(|error| {
            io::Error::new(error.kind(), format!("{}: {error}", input.display()))
        })?;
        (input.to_string_lossy(), bytes)
    };

    let source = match SourceText::from_bytes(&bytes) {
        Ok(source) => source,
        Err(error) => {
            let start = error.valid_up_to();
            let end = error.error_len().map_or(bytes.len(), |len| start + len);
            let diagnostic = Diagnostic::error("invalid UTF-8 input", start..end);
            writeln!(io::stderr().lock(), "{}", diagnostic.display(&name, None))?;
            return Ok(ExitCode::FAILURE);
        },
    };

    let mut output = io::stdout().lock();
    let parser = Parser::new(&source);
    let result = match args.emit {
        Emit::Tokens => {
            let mut written = Ok(());
            let result = parser
                .on_token(|token| {
                    if written.is_ok() {
                        written = emit::token(&mut output, &source, token);
                    }
                })
                .parse();
            written?;
            result
        },
        Emit::Ast => {
            let result = parser.parse();
            if let Ok(expr) = &result {
                writeln!(output, "{expr:#?}")?;
            }
            result
        },
    };
    output.flush()?;
    match result {
        Ok(_) => Ok(ExitCode::SUCCESS),
        Err(diagnostic) => {
            writeln!(
                io::stderr().lock(),
                "{}",
                diagnostic.display(&name, Some(&source))
            )?;
            Ok(ExitCode::FAILURE)
        },
    }
}
