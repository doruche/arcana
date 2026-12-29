#![doc = include_str!("../README.md")]

mod layout;
mod syntax;

use std::num::{NonZeroU8, NonZeroU16};

use arcana_diagnostics::Diagnostic;
use arcana_parser::Parser;
use arcana_source::SourceText;

/// Layout settings for a single source unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FormatOptions {
    /// Target line width in display columns. Long tokens can exceed it.
    pub line_width: NonZeroU16,
    /// Spaces per indentation level.
    pub indent_width: NonZeroU8,
}

impl Default for FormatOptions {
    fn default() -> Self {
        Self {
            line_width: NonZeroU16::new(100).unwrap(),
            indent_width: NonZeroU8::new(4).unwrap(),
        }
    }
}

/// Format one complete expression or return its first lexical or syntax error.
/// Preserves original token spellings, explicit grouping and line comments.
/// A trailing comma requests vertical layout and is added to expanded members.
pub fn format(source: &SourceText, options: &FormatOptions) -> Result<String, Diagnostic> {
    let mut lexemes = Vec::new();
    let ast = Parser::new(source)
        .on_lexeme(|event| lexemes.push(event))
        .parse()?;
    let signature = &source.as_str()[..source.content_start()];
    let (document, newline) = syntax::document(ast.root(), &lexemes);
    Ok(document.render(options, signature, newline))
}
