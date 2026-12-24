mod emit;

use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use arcana_diagnostics::Diagnostic;
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

use emit::Emit;

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("mode").required(true).args(["check", "emit"])))]
pub(crate) struct DriverArgs {
    /// Source file to inspect, or - for standard input.
    input: PathBuf,
    /// Check syntax and static semantics without printing a result.
    #[arg(long)]
    check: bool,
    /// Inspect the unit at a specific stage of the frontend.
    #[arg(long, value_enum)]
    emit: Option<Emit>,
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

    let source = match SourceText::from_bytes(bytes) {
        Ok(source) => source,
        Err(error) => {
            let utf8 = error.utf8_error();
            let start = utf8.valid_up_to();
            let end = utf8
                .error_len()
                .map_or(error.as_bytes().len(), |len| start + len);
            let diagnostic = Diagnostic::error("invalid UTF-8 input", start..end);
            writeln!(io::stderr().lock(), "{}", diagnostic.display(&name, None))?;
            return Ok(ExitCode::FAILURE);
        },
    };

    let mut output = io::stdout().lock();
    let errors = inspect(&source, args.emit, &mut output)?;
    output.flush()?;
    if errors.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let mut stderr = io::BufWriter::new(io::stderr().lock());
    for error in errors {
        writeln!(stderr, "{}", error.display(&name, Some(&source)))?;
    }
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
        if let Some(Emit::Ir) = emit {
            emit::ir(output, &unit)?;
        }
    }
    Ok(Vec::new())
}
