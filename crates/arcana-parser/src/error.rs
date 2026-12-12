use arcana_diagnostics::Diagnostic;
use arcana_source::TextRange;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LexError {
    UnsupportedCharacter { character: char, range: TextRange },
    UnterminatedSourceRef { range: TextRange },
    UnterminatedString { range: TextRange },
    UnsupportedEscape { range: TextRange },
}

impl From<LexError> for Diagnostic {
    fn from(error: LexError) -> Self {
        let (message, range) = match error {
            LexError::UnsupportedCharacter { character, range } => {
                (format!("lexer does not yet support {character:?}"), range)
            },
            LexError::UnterminatedSourceRef { range } => {
                ("unterminated source reference".into(), range)
            },
            LexError::UnterminatedString { range } => ("unterminated string literal".into(), range),
            LexError::UnsupportedEscape { range } => (
                "string escape sequences are not yet supported".into(),
                range,
            ),
        };
        Self { message, range }
    }
}
