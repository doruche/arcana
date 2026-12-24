mod preview;

use std::error::Error;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use arcana_project::Projects;
use arcana_test::{Filter, Mode, Outcome};
use clap::Args;

use crate::ui::{self, BOLD, DIM, ERROR, SUCCESS, WARNING};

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
    let mut output = anstream::stdout().lock();
    let mut diagnostics = anstream::stderr().lock();
    let printer = ui::Diagnostics::new();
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
        if !matches!(entry.outcome, Outcome::Passed | Outcome::Listed)
            && failed + errors + invalid > 0
            && ui::rich(&diagnostics)
        {
            writeln!(diagnostics)?;
        }
        match &entry.outcome {
            Outcome::Listed => {
                listed += 1;
                if options.quiet {
                    writeln!(output, "{path}")?;
                } else {
                    writeln!(output, "{}", name(path))?;
                }
            },
            Outcome::Passed => {
                passed += 1;
                if !options.quiet {
                    writeln!(output, "{SUCCESS}PASS{SUCCESS:#}     {}", name(path))?;
                }
            },
            Outcome::Failed { message, details } => {
                failed += 1;
                writeln!(diagnostics, "{ERROR}FAIL{ERROR:#}     {}", name(path))?;
                printer.case(&mut diagnostics, &entry.origin, None)?;
                preview::write(&mut diagnostics, &mut eval, *message, *details)?;
            },
            Outcome::Invalid(reason) => {
                invalid += 1;
                writeln!(diagnostics, "{WARNING}INVALID{WARNING:#}  {}", name(path))?;
                printer.case(&mut diagnostics, &entry.origin, Some(reason))?;
            },
            Outcome::Error(error) => {
                errors += 1;
                writeln!(diagnostics, "{ERROR}ERROR{ERROR:#}    {}", name(path))?;
                printer.runtime(&mut diagnostics, error, Some(&entry.origin))?;
            },
        }
    }
    if !options.list || !options.quiet {
        if ui::rich(&output) && (!options.quiet || !report.is_success()) {
            writeln!(output)?;
        }
        if options.list {
            write!(
                output,
                "{BOLD}{listed} test{}{BOLD:#}",
                if listed == 1 { "" } else { "s" }
            )?;
        } else {
            let pass = if passed == 0 { DIM } else { SUCCESS };
            let fail = if failed == 0 { DIM } else { ERROR };
            write!(
                output,
                "{pass}{passed} passed{pass:#}, {fail}{failed} failed{fail:#}"
            )?;
        }
        if errors > 0 {
            write!(
                output,
                ", {ERROR}{errors} error{}{ERROR:#}",
                if errors == 1 { "" } else { "s" }
            )?;
        }
        if invalid > 0 {
            write!(output, ", {WARNING}{invalid} invalid{WARNING:#}")?;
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

fn name(path: &str) -> impl fmt::Display + '_ {
    fmt::from_fn(move |f| {
        let (group, case) = path.split_at(path.rfind('.').map_or(0, |dot| dot + 1));
        if !group.is_empty() {
            write!(f, "{DIM}{group}{DIM:#}")?;
        }
        write!(f, "{BOLD}{case}{BOLD:#}")
    })
}
