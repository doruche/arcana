mod driver;
mod scaffold;
mod test;
mod ui;

use std::error::Error;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arcana_project::Projects;
use arcana_resolver::{Resolver, Target};
use clap::{ColorChoice, Parser, Subcommand};
use ui::{SUCCESS, WARNING};

#[derive(Parser)]
#[command(
    name = "arcana",
    version,
    styles = ui::help_styles(),
    about = "Work with Arcana projects and source units"
)]
struct Cli {
    /// Color output.
    #[arg(long, global = true, value_enum, default_value_t)]
    color: ColorChoice,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new project with an example model and test.
    New {
        /// Directory to create. It must not already exist.
        path: PathBuf,
    },
    /// Create an arcana.toml in a new or existing directory.
    Init {
        /// Project directory.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// Run a test suite, or list its cases without opening their payloads.
    Test(test::Options),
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
    /// Print a source reference's canonical path or native name without evaluating it.
    Resolve {
        /// Resolve from this file instead of the current directory.
        #[arg(long, value_name = "FILE")]
        from: Option<PathBuf>,
        /// One quoted source reference, e.g. '<std/main.arc>'.
        reference: String,
    },
}

fn main() -> ExitCode {
    let cli = Cli::try_parse().unwrap_or_else(|error| {
        ui::set_color(ui::early_color());
        error.exit();
    });
    ui::set_color(cli.color);
    match run(cli.command) {
        Ok(status) => status,
        Err(error) => {
            let _ = ui::Diagnostics::new().command(error.as_ref());
            ExitCode::FAILURE
        },
    }
}

fn run(command: Command) -> Result<ExitCode, Box<dyn Error>> {
    match command {
        Command::Test(options) => return test::run(options),
        Command::Check { file } => return Ok(driver::run(&file, None)?),
        Command::Inspect { stage, file } => return Ok(driver::run(&file, Some(stage))?),
        Command::New { path } => created(scaffold::create(&path)?)?,
        Command::Init { path } => created(arcana_project::init(&path)?)?,
        Command::Resolve { from, reference } => resolve(from.as_deref(), &reference)?,
    }
    Ok(ExitCode::SUCCESS)
}

fn created(project: arcana_project::Initialized) -> io::Result<()> {
    if let Some(parent) = project.parent {
        writeln!(
            anstream::stderr().lock(),
            "{WARNING}warning{WARNING:#}: files in this project will no longer use dependencies from {}",
            parent.display()
        )?;
    }
    writeln!(
        anstream::stdout().lock(),
        "{SUCCESS}Created{SUCCESS:#} {}",
        project.manifest.display()
    )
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
    let target = resolver.resolve(&directory, content)?;
    let mut out = io::stdout().lock();
    match target {
        Target::File(path) => writeln!(out, "{}", path.display())?,
        Target::Native(unit) => writeln!(out, "<native/{}>", unit.path())?,
    }
    Ok(())
}
