mod driver;

use std::error::Error;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arcana_project::Projects;
use arcana_resolver::Resolver;
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "arcana",
    version,
    about = "Work with Arcana projects and source units"
)]
enum Command {
    /// Create an arcana.toml in a new or existing directory.
    Init {
        /// Project directory.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Check the syntax and static semantics of one source unit.
    Check {
        /// Source file, or - for standard input.
        file: PathBuf,
    },
    /// Print a representation of one source unit.
    Inspect {
        #[arg(value_enum)]
        stage: driver::Emit,
        /// Source file, or - for standard input.
        file: PathBuf,
    },
    /// Print the canonical path of a source reference without evaluating it.
    Resolve {
        /// Resolve from this file instead of the current directory.
        #[arg(long, value_name = "FILE")]
        from: Option<PathBuf>,
        /// One quoted source reference, e.g. '<std/main.arc>'.
        reference: String,
    },
}

fn main() -> ExitCode {
    match run(Command::parse()) {
        Ok(status) => status,
        Err(error) => {
            eprintln!("arcana: {error}");
            ExitCode::FAILURE
        },
    }
}

fn run(command: Command) -> Result<ExitCode, Box<dyn Error>> {
    match command {
        Command::Check { file } => return Ok(driver::run(&file, None)?),
        Command::Inspect { stage, file } => return Ok(driver::run(&file, Some(stage))?),
        Command::Init { path } => {
            let project = arcana_project::init(&path)?;
            if let Some(parent) = project.parent {
                eprintln!(
                    "warning: files in this project will no longer use dependencies from {}",
                    parent.display()
                );
            }
            writeln!(
                io::stdout().lock(),
                "Created {}",
                project.manifest.display()
            )?;
        },
        Command::Resolve { from, reference } => resolve(from.as_deref(), &reference)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn resolve(from: Option<&Path>, reference: &str) -> Result<(), Box<dyn Error>> {
    let content = reference
        .strip_prefix('<')
        .and_then(|s| s.strip_suffix('>'))
        .ok_or("expected one source reference in angle brackets, e.g. '<./main.arc>'")?;
    let mut resolver = Resolver::new(Projects::default());
    let directory = match from {
        Some(file) => {
            let path = resolver
                .file(file)
                .map_err(|error| arcana_resolver::Error::io(file, error))?;
            path.parent().expect("regular file").to_owned()
        },
        None => std::env::current_dir()?.canonicalize()?,
    };
    let path = resolver.resolve(&directory, content)?;
    writeln!(io::stdout().lock(), "{}", path.display())?;
    Ok(())
}
