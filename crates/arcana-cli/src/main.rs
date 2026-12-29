mod driver;
mod fmt;
mod inspect;
mod scaffold;
mod test;
mod ui;

use std::error::Error;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arcana_diagnostics::display_path;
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
    /// Format files in place, or read stdin and write stdout with -.
    ///
    /// Without files, format the nearest project, excluding nested projects.
    /// Explicit files use their own projects' settings. Stdin uses the current
    /// directory. Command-line settings override [fmt] in arcana.toml.
    Fmt(fmt::Options),
    /// Check the syntax and static semantics of one source unit.
    Check(driver::Input),
    /// Show one source unit without loading references or evaluating it.
    ///
    /// Ranges are half-open byte offsets in the original UTF-8 input.
    /// Labels belong to one inspection. The text format can change.
    #[command(subcommand)]
    Inspect(driver::Inspect),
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
        Command::Fmt(options) => return fmt::run(options),
        Command::Check(input) => return input.check(),
        Command::Inspect(stage) => return stage.run(),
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
            display_path(&parent)
        )?;
    }
    writeln!(
        anstream::stdout().lock(),
        "{SUCCESS}Created{SUCCESS:#} {}",
        display_path(&project.manifest)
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
            let path = resolver.file(file)?;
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
