//! Render completed judgments in suite order. Only failed checks can
//! request additional observations for a diagnostic preview.

use std::fmt;
use std::io::{self, Write};

use arcana::Evaluation;
use arcana_test::{Mode, Outcome, Report};

use super::preview;
use crate::ui::{self, BOLD, DIM, ERROR, SUCCESS, WARNING};

pub(super) fn write(
    eval: &mut Evaluation,
    report: &Report,
    mode: Mode,
    quiet: bool,
) -> io::Result<()> {
    let mut output = anstream::stdout().lock();
    let mut diagnostics = anstream::stderr().lock();
    let printer = ui::Diagnostics::new();
    let rich = ui::rich(&diagnostics);
    let mut summary = Summary::default();
    for entry in &report.entries {
        let path = if entry.path.is_empty() {
            "<root>"
        } else {
            &entry.path
        };
        if !matches!(entry.outcome, Outcome::Passed | Outcome::Listed)
            && summary.has_problems()
            && rich
        {
            writeln!(diagnostics)?;
        }
        match &entry.outcome {
            Outcome::Listed => {
                summary.listed += 1;
                if quiet {
                    writeln!(output, "{path}")?;
                } else {
                    writeln!(output, "{}", name(path))?;
                }
            },
            Outcome::Passed => {
                summary.passed += 1;
                if !quiet {
                    writeln!(output, "{SUCCESS}PASS{SUCCESS:#}     {}", name(path))?;
                }
            },
            Outcome::Failed { message, details } => {
                summary.failed += 1;
                writeln!(diagnostics, "{ERROR}FAIL{ERROR:#}     {}", name(path))?;
                printer.case(&mut diagnostics, &entry.origin, None)?;
                preview::write(&mut diagnostics, eval, *message, *details)?;
            },
            Outcome::Invalid(reason) => {
                summary.invalid += 1;
                writeln!(diagnostics, "{WARNING}INVALID{WARNING:#}  {}", name(path))?;
                printer.case(&mut diagnostics, &entry.origin, Some(reason))?;
            },
            Outcome::Error(error) => {
                summary.errors += 1;
                writeln!(diagnostics, "{ERROR}ERROR{ERROR:#}    {}", name(path))?;
                printer.runtime(&mut diagnostics, error, Some(&entry.origin))?;
            },
        }
    }
    if mode == Mode::Run || !quiet {
        if ui::rich(&output) && (!quiet || summary.has_problems()) {
            writeln!(output)?;
        }
        summary.write(&mut output, mode)?;
    }
    output.flush()?;
    diagnostics.flush()
}

#[derive(Default)]
struct Summary {
    passed: usize,
    failed: usize,
    errors: usize,
    invalid: usize,
    listed: usize,
}

impl Summary {
    fn has_problems(&self) -> bool {
        self.failed + self.errors + self.invalid > 0
    }

    fn write(&self, output: &mut impl Write, mode: Mode) -> io::Result<()> {
        let Self {
            passed,
            failed,
            errors,
            invalid,
            listed,
        } = *self;
        if mode == Mode::List {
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
        writeln!(output)
    }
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
