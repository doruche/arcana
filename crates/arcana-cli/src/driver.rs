mod computation;
mod emit;

use std::error::Error;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arcana_diagnostics::Diagnostic;
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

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
    Tokens(Input),
    /// Show the parsed expression tree and source ranges.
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
    let errors = process(&source, inspect, &mut output)?;
    output.flush()?;
    if errors.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let mut stderr = io::BufWriter::new(anstream::stderr().lock());
    Diagnostics::new().source(&mut stderr, &name, Some(&source), &errors)?;
    stderr.flush()?;
    Ok(ExitCode::FAILURE)
}

fn process(
    source: &SourceText,
    inspect: Option<&Inspect>,
    output: &mut impl Write,
) -> io::Result<Vec<Diagnostic>> {
    let parser = Parser::new(source);
    if let Some(Inspect::Tokens(_)) = inspect {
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
    if let Some(Inspect::Ast(_)) = inspect {
        writeln!(output, "{ast:#?}")?;
        return Ok(Vec::new());
    }
    let unit = match analyze(&ast) {
        Ok(unit) => unit,
        Err(errors) => return Ok(errors),
    };
    drop(ast);
    match inspect {
        None => {},
        Some(Inspect::Bound(_)) => emit::bound(output, &unit)?,
        Some(Inspect::Computation { full, .. }) => {
            computation::emit(output, &arcana_computation::lower(&unit), *full)?;
        },
        Some(Inspect::Ast(_) | Inspect::Tokens(_)) => unreachable!("syntax inspection complete"),
    }
    Ok(Vec::new())
}
