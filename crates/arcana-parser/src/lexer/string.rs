use std::str::Chars;

use crate::error::LexError;

const TRIPLE: &str = "\"\"\"";

/// Return the byte offset after the closing delimiter. The lexer can discard
/// decoded characters without allocating a string.
pub(super) fn scan(
    text: &str,
    start: usize,
    mut emit: impl FnMut(char),
) -> Result<usize, LexError> {
    if text[start..].starts_with(TRIPLE) {
        return multiline(text, start, emit);
    }

    let mut chars = text[start + 1..].chars();
    while let Some(ch) = chars.next() {
        let end = text.len() - chars.as_str().len();
        match ch {
            '"' => return Ok(end),
            '\r' | '\n' => {
                return Err(LexError::UnterminatedString {
                    range: start..end - 1,
                });
            },
            '\\' => emit(escape(&mut chars, end - 1)?),
            _ => emit(ch),
        }
    }
    Err(LexError::UnterminatedString {
        range: start..text.len(),
    })
}

fn escape(chars: &mut Chars<'_>, start: usize) -> Result<char, LexError> {
    match chars.next() {
        Some('\\') => Ok('\\'),
        Some('"') => Ok('"'),
        Some('n') => Ok('\n'),
        Some('r') => Ok('\r'),
        Some('t') => Ok('\t'),
        Some('0') => Ok('\0'),
        Some('u') => unicode_escape(chars, start),
        Some(ch) => Err(LexError::InvalidEscape {
            range: start..start + 1 + ch.len_utf8(),
        }),
        None => Err(LexError::InvalidEscape {
            range: start..start + 1,
        }),
    }
}

fn unicode_escape(chars: &mut Chars<'_>, start: usize) -> Result<char, LexError> {
    if chars.next() != Some('{') {
        return Err(LexError::InvalidUnicodeEscape {
            range: start..start + 2,
        });
    }

    let mut value = 0;
    let mut digits = 0;
    loop {
        let offset = start + 3 + digits;
        let Some(ch) = chars.next() else {
            return Err(LexError::InvalidUnicodeEscape {
                range: start..offset,
            });
        };
        if ch == '}' && digits > 0 {
            return char::from_u32(value).ok_or(LexError::InvalidUnicodeScalar {
                range: start..offset + 1,
            });
        }
        let Some(digit) = ch.to_digit(16).filter(|_| digits < 6) else {
            return Err(LexError::InvalidUnicodeEscape {
                range: start..offset + ch.len_utf8(),
            });
        };
        value = value * 16 + digit;
        digits += 1;
    }
}

fn after_newline(text: &str, offset: usize) -> Option<usize> {
    let rest = &text[offset..];
    if rest.starts_with("\r\n") {
        Some(offset + 2)
    } else if rest.starts_with(['\r', '\n']) {
        Some(offset + 1)
    } else {
        None
    }
}

fn multiline(text: &str, start: usize, mut emit: impl FnMut(char)) -> Result<usize, LexError> {
    let opening = start + TRIPLE.len();
    let first = after_newline(text, opening).ok_or(LexError::InvalidMultilineOpening {
        range: start..opening,
    })?;

    let closing = closing_quotes(text, first).ok_or(LexError::UnterminatedMultilineString {
        range: start..text.len(),
    })?;
    let line_start = text[..closing].rfind(['\r', '\n']).unwrap() + 1;
    let indent = &text[line_start..closing];
    if !indent.bytes().all(|b| matches!(b, b' ' | b'\t')) {
        return Err(LexError::InvalidMultilineClosing {
            range: closing..closing + TRIPLE.len(),
        });
    }

    let mut offset = first;
    while offset < line_start {
        if offset != first {
            emit('\n');
        }
        let end = offset + text[offset..line_start].find(['\r', '\n']).unwrap();
        content_line(&text[offset..end], offset, indent, &mut emit)?;
        offset = after_newline(text, end).unwrap();
    }
    Ok(closing + TRIPLE.len())
}

// Skip escaped characters while locating the delimiter. Decode escapes only
// after the closing line has established the indentation.
fn closing_quotes(text: &str, first: usize) -> Option<usize> {
    let mut chars = text[first..].char_indices();
    while let Some((index, ch)) = chars.next() {
        match ch {
            '\\' => {
                chars.next();
            },
            '"' if chars.as_str().starts_with("\"\"") => return Some(first + index),
            _ => {},
        }
    }
    None
}

fn content_line(
    line: &str,
    offset: usize,
    indent: &str,
    emit: &mut impl FnMut(char),
) -> Result<(), LexError> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    if trimmed.is_empty() {
        return Ok(());
    }
    let Some(content) = line.strip_prefix(indent) else {
        return Err(LexError::InvalidMultilineIndentation {
            range: offset..offset + (line.len() - trimmed.len()),
        });
    };
    let mut chars = content.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let start = offset + line.len() - chars.as_str().len() - 1;
            emit(escape(&mut chars, start)?);
        } else {
            emit(ch);
        }
    }
    Ok(())
}
