mod files;

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::io::{self, Read, Write};
use std::num::{NonZeroU8, NonZeroU16};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use arcana_diagnostics::{Diagnostic, FileError, display_path};
use arcana_fmt::{FormatOptions, format};
use arcana_project::{FormatSettings, Projects};
use arcana_resolver::Resolver;
use arcana_source::SourceText;
use clap::Args;

use crate::ui::Diagnostics;

#[derive(Args)]
pub(crate) struct Options {
    /// List inputs that would change and return status 1 without writing.
    #[arg(long)]
    check: bool,
    /// Target display columns per line (default 100).
    #[arg(long)]
    line_width: Option<NonZeroU16>,
    /// Spaces per indentation level (default 4).
    #[arg(long)]
    indent_width: Option<NonZeroU8>,
    /// Source files, or - by itself for standard input.
    #[arg(value_name = "FILE")]
    files: Vec<PathBuf>,
}

impl Options {
    fn settings(&self, project: FormatSettings) -> FormatOptions {
        let defaults = FormatOptions::default();
        FormatOptions {
            line_width: self
                .line_width
                .or(project.line_width)
                .unwrap_or(defaults.line_width),
            indent_width: self
                .indent_width
                .or(project.indent_width)
                .unwrap_or(defaults.indent_width),
        }
    }
}

#[derive(Default)]
struct Batch {
    projects: Projects,
    // None marks an invalid manifest already diagnosed in this batch.
    settings: HashMap<PathBuf, Option<FormatSettings>>,
    paths: Resolver,
    seen: HashSet<Arc<Path>>,
    edits: Vec<files::Edit>,
}

pub(crate) fn run(mut options: Options) -> Result<ExitCode, Box<dyn Error>> {
    let mut batch = Batch::default();
    if options.files.iter().any(|file| file.as_os_str() == "-") {
        if options.files.len() != 1 {
            writeln!(
                anstream::stderr().lock(),
                "error: standard input (-) must be the only input"
            )?;
            return Ok(ExitCode::from(2));
        }
        let current = std::env::current_dir()?.canonicalize()?;
        let project = batch
            .projects
            .nearest_root(&current)?
            .map(FormatSettings::read)
            .transpose()?
            .unwrap_or_default();
        return stdin(options.settings(project), options.check);
    }
    if options.files.is_empty() {
        let current = std::env::current_dir()?.canonicalize()?;
        let root = batch.projects.nearest_root(&current)?.ok_or(
            "no arcana.toml found in this directory or its ancestors. Supply files or use 'arcana fmt -'",
        )?;
        batch
            .settings
            .insert(root.to_owned(), Some(FormatSettings::read(root)?));
        options.files = files::sources(&mut batch.projects, root)?;
    }

    // Read and format the whole selection before replacing any file.
    let mut success = true;
    for path in &options.files {
        match batch.prepare(path, &options) {
            Ok(ok) => success &= ok,
            Err(error) => {
                Diagnostics::new().command(error.as_ref())?;
                success = false;
            },
        }
    }
    if !success {
        return Ok(ExitCode::FAILURE);
    }
    for edit in batch.edits {
        edit.apply()?;
    }
    Ok(ExitCode::SUCCESS)
}

impl Batch {
    fn settings_for(
        &mut self,
        directory: &Path,
    ) -> Result<Option<FormatSettings>, arcana_resolver::Error> {
        let Some(root) = self.projects.nearest_root(directory)? else {
            return Ok(Some(FormatSettings::default()));
        };
        if let Some(settings) = self.settings.get(root) {
            return Ok(*settings);
        }
        let settings = FormatSettings::read(root);
        self.settings
            .insert(root.to_owned(), settings.as_ref().ok().copied());
        settings.map(Some)
    }

    fn prepare(&mut self, path: &Path, options: &Options) -> Result<bool, Box<dyn Error>> {
        let target = self.paths.file(path)?;
        if !self.seen.insert(target.clone()) {
            return Ok(true);
        }
        let Some(settings) = self.settings_for(target.parent().expect("regular file"))? else {
            return Ok(false);
        };
        let bytes = std::fs::read(&target).map_err(|error| FileError::new(path, error))?;
        let Some((source, output)) = formatted(path, bytes, options.settings(settings))? else {
            return Ok(false);
        };
        if source.as_str() != output {
            if options.check {
                writeln!(io::stdout().lock(), "{}", display_path(path))?;
                return Ok(false);
            }
            self.edits
                .push(files::Edit::stage(target, source, &output)?);
        }
        Ok(true)
    }
}

fn stdin(options: FormatOptions, check: bool) -> Result<ExitCode, Box<dyn Error>> {
    let mut bytes = Vec::new();
    io::stdin().lock().read_to_end(&mut bytes)?;
    let Some((source, output)) = formatted(Path::new("<stdin>"), bytes, options)? else {
        return Ok(ExitCode::FAILURE);
    };
    let mut stdout = io::stdout().lock();
    if check {
        if source.as_str() != output {
            writeln!(stdout, "<stdin>")?;
            return Ok(ExitCode::FAILURE);
        }
    } else {
        stdout.write_all(output.as_bytes())?;
        stdout.flush()?;
    }
    Ok(ExitCode::SUCCESS)
}

fn formatted(
    path: &Path,
    bytes: Vec<u8>,
    options: FormatOptions,
) -> io::Result<Option<(SourceText, String)>> {
    let report = |source: Option<&SourceText>, error: Diagnostic| {
        Diagnostics::new().source(
            &mut anstream::stderr().lock(),
            &path.to_string_lossy(),
            source,
            &[error],
        )
    };
    let source = match SourceText::from_bytes(bytes) {
        Ok(source) => source,
        Err(error) => {
            report(None, Diagnostic::invalid_utf8(&error))?;
            return Ok(None);
        },
    };
    match format(&source, &options) {
        Ok(output) => Ok(Some((source, output))),
        Err(error) => {
            report(Some(&source), error)?;
            Ok(None)
        },
    }
}
