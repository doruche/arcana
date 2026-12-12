use arcana_diagnostics::Diagnostic;
use arcana_source::TextRange;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LexError {
    UnsupportedCharacter { character: char, range: TextRange },
    UnterminatedSourceRef { range: TextRange },
    UnterminatedString { range: TextRange },
    InvalidEscape { range: TextRange },
    InvalidUnicodeEscape { range: TextRange },
    InvalidUnicodeScalar { range: TextRange },
    InvalidMultilineOpening { range: TextRange },
    UnterminatedMultilineString { range: TextRange },
    InvalidMultilineClosing { range: TextRange },
    InvalidMultilineIndentation { range: TextRange },
}

impl From<LexError> for Diagnostic {
    fn from(error: LexError) -> Self {
        match error {
            LexError::UnsupportedCharacter { character, range } => {
                Self::error(format!("lexer does not yet support {character:?}"), range)
            },
            LexError::UnterminatedSourceRef { range } => {
                Self::error("unterminated source reference", range)
            },
            LexError::UnterminatedString { range } => {
                Self::error("unterminated string literal", range)
            },
            LexError::InvalidEscape { range } => Self::error("invalid string escape", range),
            LexError::InvalidUnicodeEscape { range } => Self::error(
                "expected a Unicode escape with one to six hexadecimal digits in braces",
                range,
            ),
            LexError::InvalidUnicodeScalar { range } => {
                Self::error("Unicode escape does not denote a scalar value", range)
            },
            LexError::InvalidMultilineOpening { range } => Self::error(
                "expected a line break after the opening triple quotes",
                range,
            ),
            LexError::UnterminatedMultilineString { range } => {
                Self::error("unterminated multiline string literal", range)
            },
            LexError::InvalidMultilineClosing { range } => Self::error(
                "closing triple quotes must begin a line after optional indentation",
                range,
            ),
            LexError::InvalidMultilineIndentation { range } => Self::error(
                "expected the indentation of the closing triple quotes",
                range,
            ),
        }
    }
}
