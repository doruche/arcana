use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arcana_diagnostics::{Diagnostic, FileError};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

use crate::inspect;
use crate::ui::Diagnostics;

#[derive(clap::Args)]
pub(crate) struct Input {
    /// Source file, or - for standard input.
    file: PathBuf,
}

impl Input {
    pub(crate) fn check(&self) -> Result<ExitCode, Box<dyn Error>> {
        run(&self.file, None)
    }
}

#[derive(clap::Subcommand)]
pub(crate) enum Inspect {
    /// Show complete tokens in the order the parser reads them.
    ///
    /// On a parse error, stdout keeps the complete tokens read so far.
    Tokens(Input),
    /// Show syntax, grouping and original spellings before name resolution.
    Ast(Input),
    /// Show expressions and resolved bindings after static checks.
    Bound(Input),
    /// Show deferred work, demands and the locals each computation needs.
    Computation {
        #[command(flatten)]
        input: Input,
        /// Expand every capture plan, including large sets of locals.
        #[arg(long)]
        full: bool,
    },
}

impl Inspect {
    pub(crate) fn run(&self) -> Result<ExitCode, Box<dyn Error>> {
        let input = match self {
            Self::Tokens(input)
            | Self::Ast(input)
            | Self::Bound(input)
            | Self::Computation { input, .. } => input,
        };
        run(&input.file, Some(self))
    }
}

fn run(input: &Path, inspect: Option<&Inspect>) -> Result<ExitCode, Box<dyn Error>> {
    let (name, bytes) = if input.as_os_str() == "-" {
        let mut bytes = Vec::new();
        io::stdin().lock().read_to_end(&mut bytes)?;
        ("<stdin>".into(), bytes)
    } else {
        let bytes = fs::read(input).map_err(|error| FileError::new(input, error))?;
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

    let errors = process(&source, inspect)?;
    if errors.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let mut stderr = io::BufWriter::new(anstream::stderr().lock());
    Diagnostics::new().source(&mut stderr, &name, Some(&source), &errors)?;
    stderr.flush()?;
    Ok(ExitCode::FAILURE)
}

// A reader such as head can stop early. Only ignore a closed pipe on
// inspection output, so source and diagnostic errors still reach the caller.
fn print(write: impl FnOnce(&mut io::StdoutLock<'_>) -> io::Result<()>) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match write(&mut out).and_then(|()| out.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}

fn process(source: &SourceText, inspect: Option<&Inspect>) -> io::Result<Vec<Diagnostic>> {
    let parser = Parser::new(source);
    if let Some(Inspect::Tokens(_)) = inspect {
        let mut errors = Vec::new();
        print(|out| {
            let mut written = Ok(());
            let result = parser
                .on_token(|token| {
                    if written.is_ok() {
                        written = inspect::token(out, token);
                    }
                })
                .parse();
            errors.extend(result.err());
            written
        })?;
        return Ok(errors);
    }
    let ast = match parser.parse() {
        Ok(ast) => ast,
        Err(error) => return Ok(vec![error]),
    };
    if let Some(Inspect::Ast(_)) = inspect {
        print(|out| inspect::ast(out, &ast))?;
        return Ok(Vec::new());
    }
    let unit = match analyze(&ast) {
        Ok(unit) => unit,
        Err(errors) => return Ok(errors),
    };
    drop(ast);
    match inspect {
        None => {},
        Some(Inspect::Bound(_)) => print(|out| inspect::bound(out, &unit))?,
        Some(Inspect::Computation { full, .. }) => {
            let code = arcana_computation::lower(&unit);
            drop(unit);
            print(|out| inspect::computation(out, &code, *full))?;
        },
        Some(Inspect::Ast(_) | Inspect::Tokens(_)) => unreachable!("syntax inspection complete"),
    }
    Ok(Vec::new())
}
