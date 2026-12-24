mod preview;

use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use arcana_project::Projects;
use arcana_test::{Filter, Mode, Outcome};
use clap::Args;

#[derive(Args)]
pub(crate) struct Options {
    /// Suite file. Defaults to tests/main.arc in the nearest project.
    file: Option<PathBuf>,
    /// Select one case or group by exact field path, e.g. list.map.
    #[arg(long, value_name = "PATH")]
    filter: Option<Filter>,
    /// List case names without checking them.
    #[arg(long)]
    list: bool,
    /// Hide passed cases, or omit the summary when listing.
    #[arg(short, long)]
    quiet: bool,
}

pub(crate) fn run(options: Options) -> Result<ExitCode, Box<dyn Error>> {
    let mut projects = Projects::default();
    let file = match options.file {
        Some(path) => path,
        None => {
            let directory = std::env::current_dir()?.canonicalize()?;
            let project = projects.discover(&directory)?.ok_or(
                "no arcana.toml found in this directory or its ancestors. Supply a test file with 'arcana test <FILE>'",
            )?;
            project.root.join("tests/main.arc")
        },
    };
    let mut eval = arcana::load_with(file, projects)?;
    let mode = if options.list { Mode::List } else { Mode::Run };
    let report = arcana_test::run(&mut eval, mode, options.filter.as_ref());
    if let Some(limit) = report.limit {
        return Err(format!(
            "test traversal stopped ({limit}). Select a smaller suite with --filter"
        )
        .into());
    }
    if report.entries.is_empty() {
        return Err("no tests found in the selected suite".into());
    }

    // Complete all judgments before observing any optional diagnostic data.
    let mut output = io::stdout().lock();
    let mut diagnostics = io::stderr().lock();
    let mut passed = 0;
    let mut failed = 0;
    let mut errors = 0;
    let mut invalid = 0;
    let mut listed = 0;
    for entry in &report.entries {
        let path = if entry.path.is_empty() {
            "<root>"
        } else {
            &entry.path
        };
        match &entry.outcome {
            Outcome::Listed => {
                listed += 1;
                writeln!(output, "{path}")?;
            },
            Outcome::Passed => {
                passed += 1;
                if !options.quiet {
                    writeln!(output, "PASS     {path}")?;
                }
            },
            Outcome::Failed { message, details } => {
                failed += 1;
                writeln!(diagnostics, "FAIL     {path}\n  {}", entry.origin)?;
                preview::write(&mut diagnostics, &mut eval, *message, *details)?;
            },
            Outcome::Invalid(reason) => {
                invalid += 1;
                writeln!(diagnostics, "INVALID  {path}\n  {}: {reason}", entry.origin)?;
            },
            Outcome::Error(error) => {
                errors += 1;
                writeln!(
                    diagnostics,
                    "ERROR    {path}\n  {}\n  {error}",
                    entry.origin
                )?;
            },
        }
    }
    if !options.list || !options.quiet {
        if options.list {
            write!(
                output,
                "{listed} test{}",
                if listed == 1 { "" } else { "s" }
            )?;
        } else {
            write!(output, "{passed} passed, {failed} failed")?;
        }
        if errors > 0 {
            write!(
                output,
                ", {errors} error{}",
                if errors == 1 { "" } else { "s" }
            )?;
        }
        if invalid > 0 {
            write!(output, ", {invalid} invalid")?;
        }
        writeln!(output)?;
    }
    output.flush()?;
    diagnostics.flush()?;
    Ok(if report.is_success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
