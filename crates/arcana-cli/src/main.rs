use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arcana_diagnostics::Diagnostic;
use arcana_lexer::{LexError, Lexer};
use arcana_source::SourceText;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "arcana", version, about = "Inspect Arcana source code")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show token byte ranges, kinds, and spellings.
    Lex {
        /// Source file to inspect, or - for standard input.
        input: PathBuf,
    },
}

fn report(name: &str, diagnostic: Diagnostic, source: Option<&SourceText<'_>>) -> io::Result<()> {
    let mut stderr = io::stderr().lock();
    if let Some(position) = source.and_then(|text| text.line_column(diagnostic.range.start)) {
        write!(stderr, "{name}:{}:{}", position.line, position.column)?;
    } else {
        write!(stderr, "{name}:{:?}", diagnostic.range)?;
    }
    writeln!(stderr, ": error: {}", diagnostic.message)
}

fn inspect(name: &str, bytes: &[u8]) -> io::Result<ExitCode> {
    let source = match SourceText::from_bytes(bytes) {
        Ok(source) => source,
        Err(error) => {
            let start = error.valid_up_to();
            let end = error.error_len().map_or(bytes.len(), |len| start + len);
            report(
                name,
                Diagnostic {
                    message: "invalid UTF-8 input".into(),
                    range: start..end,
                },
                None,
            )?;
            return Ok(ExitCode::FAILURE);
        },
    };

    let mut output = io::stdout().lock();
    let mut status = ExitCode::SUCCESS;
    for result in Lexer::new(&source) {
        match result {
            Ok(token) => {
                let spelling = source
                    .slice(token.range.clone())
                    .expect("lexer token range must be valid for its source");
                writeln!(output, "{:?}\t{:?}\t{spelling:?}", token.range, token.kind)?;
            },
            Err(error) => {
                let diagnostic = match error {
                    LexError::UnsupportedCharacter { character, range } => Diagnostic {
                        message: format!("lexer does not yet support {character:?}"),
                        range,
                    },
                    LexError::UnterminatedString { range } => Diagnostic {
                        message: "unterminated string literal".into(),
                        range,
                    },
                    LexError::UnsupportedEscape { range } => Diagnostic {
                        message: "string escape sequences are not yet supported".into(),
                        range,
                    },
                };
                report(name, diagnostic, Some(&source))?;
                status = ExitCode::FAILURE;
            },
        }
    }
    output.flush()?;
    Ok(status)
}

fn run(input: &Path) -> io::Result<ExitCode> {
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
    inspect(&name, &bytes)
}

fn main() -> ExitCode {
    let Command::Lex { input } = Cli::parse().command;
    match run(&input) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("arcana: {error}");
            ExitCode::FAILURE
        },
    }
}
