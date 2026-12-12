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
            LexError::UnsupportedEscape { range } => {
                Self::error("string escape sequences are not yet supported", range)
            },
        }
    }
}
