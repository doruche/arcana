use std::borrow::Cow;
use std::error::Error;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use annotate_snippets::{
    AnnotationKind, Group, Level, Renderer, Snippet, normalize_untrusted_str, renderer::DecorStyle,
};
use arcana::Origin;
use arcana_diagnostics::{Diagnostic, Note, single_line};
use arcana_source::{SourceText, TextRange};

use super::{ACCENT, BOLD, ERROR, WARNING};

/// Plain redirected output retains the compact, location-first format.
pub(crate) struct Diagnostics {
    renderer: Option<Renderer>,
    cwd: Option<PathBuf>,
}

impl Diagnostics {
    pub(crate) fn new() -> Self {
        let renderer = super::rich(&anstream::stderr()).then(|| {
            let width = terminal_size::terminal_size()
                .map_or(100, |(w, _)| usize::from(w.0).clamp(40, 160));
            Renderer::styled()
                .decor_style(DecorStyle::Unicode)
                .term_width(width)
                .line_num(ACCENT)
                .context(ACCENT)
                .error(ERROR)
                .warning(WARNING)
                .emphasis(BOLD)
        });
        Self {
            renderer,
            cwd: std::env::current_dir().ok(),
        }
    }

    fn name(&self, path: Option<&Path>) -> String {
        let Some(path) = path else {
            return "<memory>".into();
        };
        let path = self
            .cwd
            .as_ref()
            .and_then(|dir| path.strip_prefix(dir).ok())
            .unwrap_or(path);
        if path.as_os_str().is_empty() {
            return ".".into();
        }
        normalize_untrusted_str(&single_line(&path.to_string_lossy()))
    }

    pub(crate) fn command(&self, error: &(dyn Error + 'static)) -> io::Result<()> {
        let mut out = anstream::stderr().lock();
        if self.renderer.is_none() {
            return writeln!(out, "arcana: {error}");
        }
        if let Some(runtime) = error.downcast_ref::<arcana::Error>() {
            return self.runtime(&mut out, runtime, None);
        }
        if let Some(arcana_resolver::Error::Manifest {
            path,
            text,
            diagnostic,
        }) = error.downcast_ref::<arcana_resolver::Error>()
        {
            return self.source(
                &mut out,
                &path.to_string_lossy(),
                text.as_ref(),
                std::slice::from_ref(diagnostic),
            );
        }
        let message = normalize_untrusted_str(&error.to_string());
        writeln!(out, "{ERROR}error{ERROR:#}{BOLD}: {message}{BOLD:#}")
    }

    pub(crate) fn source(
        &self,
        out: &mut impl Write,
        name: &str,
        text: Option<&SourceText>,
        errors: &[Diagnostic],
    ) -> io::Result<()> {
        let Some(renderer) = &self.renderer else {
            for error in errors {
                writeln!(out, "{}", error.display(name, text))?;
            }
            return Ok(());
        };
        let path = self.name(Some(Path::new(name)));
        render_errors(out, renderer, &path, text, errors, false)
    }

    /// The test name already serves as a heading. Put the reason next to
    /// the failed expression and show the assertion that demanded it.
    pub(crate) fn case(
        &self,
        out: &mut impl Write,
        origin: &Origin,
        reason: Option<&str>,
    ) -> io::Result<()> {
        let Some(renderer) = &self.renderer else {
            return match reason {
                Some(reason) => writeln!(out, "  {origin}: {reason}"),
                None => writeln!(out, "  {origin}"),
            };
        };
        let path = self.name(origin.path());
        let level = if reason.is_some() {
            Level::WARNING
        } else {
            Level::ERROR
        };
        let group = annotate(
            Group::with_level(level),
            &path,
            Some(origin.source_text()),
            origin.range(),
            &[],
            reason,
        );
        writeln!(out, "{}", renderer.render(&[group]))
    }

    pub(crate) fn runtime(
        &self,
        out: &mut impl Write,
        error: &arcana::Error,
        case: Option<&Origin>,
    ) -> io::Result<()> {
        let Some(renderer) = &self.renderer else {
            if let Some(origin) = case {
                write!(out, "  {origin}\n  ")?;
            }
            return writeln!(out, "{error}");
        };
        let path = self.name(error.path());
        if error.diagnostics().is_empty() {
            let message = error
                .source()
                .map_or_else(|| error.to_string(), |cause| format!("{path}: {cause}"));
            if case.is_some() {
                writeln!(out, "  {BOLD}{}{BOLD:#}", normalize_untrusted_str(&message))?;
            } else {
                let group = Group::with_title(Level::ERROR.primary_title(message));
                writeln!(out, "{}", renderer.render(&[group]))?;
            }
        } else {
            render_errors(
                out,
                renderer,
                &path,
                error.source_text(),
                error.diagnostics(),
                case.is_some(),
            )?;
        }
        let within_case = |path: Option<&Path>, at| {
            case.is_some_and(|origin| origin.path() == path && origin.range().contains(&at))
        };
        let mut shown = error
            .diagnostics()
            .iter()
            .any(|d| within_case(error.path(), d.range.start));
        let middle = 2..error.context().count().saturating_sub(2);
        for (i, context) in error.context().enumerate() {
            if middle.len() > 1 && middle.contains(&i) {
                if i == middle.start {
                    writeln!(
                        out,
                        "  {ACCENT}…{ACCENT:#} {} intervening locations omitted",
                        middle.len()
                    )?;
                }
                continue;
            }
            let note = context.note();
            shown |= within_case(context.path(), note.range.start);
            let source = context.source_text();
            let name = self.name(context.path());
            let location = position(&name, Some(source), &note.range);
            let message = normalize_untrusted_str(&single_line(&note.message));
            writeln!(out, "  {ACCENT}→{ACCENT:#} {message} at {location}")?;
        }
        if let Some(origin) = case
            && !shown
        {
            let name = self.name(origin.path());
            let position = position(&name, Some(origin.source_text()), &origin.range());
            writeln!(out, "  {ACCENT}→{ACCENT:#} test case at {position}")?;
        }
        Ok(())
    }
}

fn position(path: &str, text: Option<&SourceText>, range: &TextRange) -> String {
    match text.and_then(|s| s.position(range.start)) {
        Some(pos) => format!("{path}:{}:{}", pos.line, pos.column),
        None => format!("{path}:{range:?}"),
    }
}

fn render_errors(
    out: &mut impl Write,
    renderer: &Renderer,
    path: &str,
    text: Option<&SourceText>,
    errors: &[Diagnostic],
    under_case: bool,
) -> io::Result<()> {
    for (i, error) in errors.iter().enumerate() {
        if i > 0 {
            writeln!(out)?;
        }
        let line = single_line(&error.message);
        let message = line.as_ref();
        let (group, label) = if under_case {
            (Group::with_level(Level::ERROR), Some(message))
        } else {
            (Group::with_title(Level::ERROR.primary_title(message)), None)
        };
        let group = annotate(group, path, text, error.range.clone(), &error.notes, label);
        writeln!(out, "{}", renderer.render(&[group]))?;
    }
    Ok(())
}

// Base the excerpt on Arcana's own line index. Include nearby related
// locations, without scanning the whole source for every diagnostic.
fn annotate<'a>(
    group: Group<'a>,
    path: &'a str,
    text: Option<&'a SourceText>,
    range: TextRange,
    notes: &'a [Note],
    label: Option<&'a str>,
) -> Group<'a> {
    let note_message = |note: &Note| {
        let message = normalize_untrusted_str(&single_line(&note.message));
        let location = position(path, text, &note.range);
        Level::NOTE.message(format!("{message} at {location}"))
    };
    let Some((source, first, bytes)) = text.and_then(|s| window(s, &range, notes)) else {
        let at = position(path, text, &range);
        let mut group = group.element(annotate_snippets::Origin::path(at));
        if let Some(reason) = label {
            group = group.element(
                Level::ERROR
                    .no_name()
                    .message(normalize_untrusted_str(reason)),
            );
        }
        return group.elements(notes.iter().map(note_message));
    };
    let start = bytes.start;
    let end = bytes.end;
    let relative = |span: &TextRange| {
        let offset = |byte: usize| byte.clamp(start, end) - start;
        source.floor_char_boundary(offset(span.start))..source.ceil_char_boundary(offset(span.end))
    };
    let mut snippet = Snippet::source(excerpt(source))
        .line_start(first)
        .path(path)
        .fold(!range.is_empty())
        .annotation(
            AnnotationKind::Primary
                .span(relative(&range))
                .label(label.map(normalize_untrusted_str))
                .highlight_source(true),
        );
    let mut messages = Vec::new();
    for note in notes {
        if (start..=end).contains(&note.range.start) {
            snippet = snippet.annotation(
                AnnotationKind::Context
                    .span(relative(&note.range))
                    .label(normalize_untrusted_str(&single_line(&note.message))),
            );
        } else {
            messages.push(note_message(note));
        }
    }
    group.element(snippet).elements(messages)
}

fn window<'a>(
    text: &'a SourceText,
    range: &TextRange,
    notes: &[Note],
) -> Option<(&'a str, usize, TextRange)> {
    const NEARBY: usize = 6;
    let line = text.position(range.start)?.line;
    // A cursor on the empty line after a trailing newline needs context.
    let mut first = if range.is_empty() && line > 1 {
        line - 1
    } else {
        line
    };
    let mut last = line;
    for offset in std::iter::once(range.end).chain(notes.iter().map(|n| n.range.start)) {
        if let Some(at) = text.position(offset)
            && at.line.abs_diff(line) <= NEARBY
        {
            first = first.min(at.line);
            last = last.max(at.line);
        }
    }
    let bytes = text.line_range(first)?.start..text.line_range(last)?.end;
    // Many diagnostics can share a single very long line of generated code.
    // Bound the work per diagnostic and retain the indexed coordinates.
    if bytes.len() > 8192 {
        return None;
    }
    Some((&text.as_str()[bytes.clone()], first, bytes))
}

// The renderer accepts LF and CRLF. Convert isolated CR without changing
// any byte offsets, including those of multibyte identifiers.
fn excerpt(s: &str) -> Cow<'_, str> {
    if !s.contains('\r') && !s.ends_with('\n') {
        return Cow::Borrowed(s);
    }
    let mut lines = String::with_capacity(s.len() + 1);
    for (i, ch) in s.char_indices() {
        if ch == '\r' && s.as_bytes().get(i + 1) != Some(&b'\n') {
            lines.push('\n');
        } else {
            lines.push(ch);
        }
    }
    // A final LF ends a line in the renderer. Include the empty line too.
    if lines.ends_with('\n') {
        lines.push('\n');
    }
    Cow::Owned(lines)
}
