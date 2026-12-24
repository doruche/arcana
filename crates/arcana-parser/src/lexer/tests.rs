use arcana_source::SourceText;
use arcana_syntax::TokenKind::{self, *};

use super::{LexError, Lexer, Scan};

#[test]
fn tokens_slice_the_original_utf8_bytes() {
    let source =
        SourceText::from_bytes("\u{feff}城市 where whereabouts".as_bytes().to_vec()).unwrap();
    let mut tokens = Lexer::new(&source);

    for (kind, range, spelling) in [
        (Identifier, 3..9, "城市"),
        (Where, 10..15, "where"),
        (Identifier, 16..27, "whereabouts"),
    ] {
        let Scan::Token(token, _) = tokens.scan().unwrap() else {
            panic!()
        };
        assert_eq!(token.kind, kind);
        assert_eq!(token.range, range);
        assert_eq!(&source.as_str()[token.range], spelling);
    }
    assert_eq!(tokens.scan(), Ok(Scan::Eof(source.as_str().len())));
}

#[test]
fn identifiers_retain_original_spelling() {
    let source = SourceText::new("_\t_2\r\né e\u{301} where城 where_0");
    let mut lexer = Lexer::new(&source);
    let mut spellings = Vec::new();
    while let Scan::Token(token, _) = lexer.scan().unwrap() {
        assert_eq!(token.kind, Identifier);
        spellings.push(&source.as_str()[token.range]);
    }
    assert_eq!(
        spellings,
        ["_", "_2", "é", "e\u{301}", "where城", "where_0"]
    );
}

#[test]
fn continuation_characters_cannot_start_an_identifier() {
    for ch in ['\u{301}', '🦀'] {
        let source = SourceText::new(format!("{ch}where"));
        let mut tokens = Lexer::new(&source);
        assert_eq!(
            tokens.scan(),
            Err(LexError::UnsupportedCharacter {
                character: ch,
                range: 0..ch.len_utf8(),
            })
        );
    }
}

#[test]
fn only_one_initial_bom_is_skipped() {
    for input in ["", "\u{feff}", " \t\r\n"] {
        assert_eq!(
            Lexer::new(&SourceText::new(input)).scan(),
            Ok(Scan::Eof(input.len()))
        );
    }
    let source = SourceText::new("\u{feff}\u{feff}where");
    let mut tokens = Lexer::new(&source);
    assert_eq!(
        tokens.scan().unwrap_err(),
        LexError::UnsupportedCharacter {
            character: '\u{feff}',
            range: 3..6
        }
    );
}

fn assert_tokens(text: &str, expected: &[(TokenKind, &str)]) {
    let source = SourceText::new(text);
    let mut tokens = Lexer::new(&source);
    for &(kind, spelling) in expected {
        let Scan::Token(token, _) = tokens.scan().unwrap() else {
            panic!("expected {kind:?}")
        };
        assert_eq!(token.kind, kind);
        assert_eq!(&text[token.range], spelling);
    }
    assert_eq!(tokens.scan(), Ok(Scan::Eof(text.len())));
}

#[test]
fn words_are_classified_after_scanning_the_complete_name() {
    assert_tokens(
        "where if then else arcanum decipher not and or true false null if城 null_ True",
        &[
            (Where, "where"),
            (If, "if"),
            (Then, "then"),
            (Else, "else"),
            (Arcanum, "arcanum"),
            (Decipher, "decipher"),
            (Not, "not"),
            (And, "and"),
            (Or, "or"),
            (True, "true"),
            (False, "false"),
            (Null, "null"),
            (Identifier, "if城"),
            (Identifier, "null_"),
            (Identifier, "True"),
        ],
    );
}

#[test]
fn adjacent_symbols_use_the_longest_supported_operator() {
    assert_tokens(
        "===!== >>=+-*/%(){}[],:.|",
        &[
            (EqEq, "=="),
            (Eq, "="),
            (BangEq, "!="),
            (Eq, "="),
            (Gt, ">"),
            (GtEq, ">="),
            (Plus, "+"),
            (Minus, "-"),
            (Star, "*"),
            (Slash, "/"),
            (Percent, "%"),
            (LParen, "("),
            (RParen, ")"),
            (LBrace, "{"),
            (RBrace, "}"),
            (LBracket, "["),
            (RBracket, "]"),
            (Comma, ","),
            (Colon, ":"),
            (Dot, "."),
            (Pipe, "|"),
        ],
    );
}

#[test]
fn literals_retain_their_entire_spelling() {
    assert_tokens(
        r#"{ 城市: "杭州", 人口: 42 }""-184467440737095516160"#,
        &[
            (LBrace, "{"),
            (Identifier, "城市"),
            (Colon, ":"),
            (StringLiteral, r#""杭州""#),
            (Comma, ","),
            (Identifier, "人口"),
            (Colon, ":"),
            (NumberLiteral, "42"),
            (RBrace, "}"),
            (StringLiteral, "\"\""),
            (Minus, "-"),
            (NumberLiteral, "184467440737095516160"),
        ],
    );
}

#[test]
fn unterminated_strings_stop_at_the_line_boundary_or_eof() {
    for tail in ["", "\n42", "\r42", "\r\n42"] {
        let source = SourceText::new(format!("\"猫{tail}"));
        let mut lexer = Lexer::new(&source);
        assert_eq!(
            lexer.scan(),
            Err(LexError::UnterminatedString { range: 0..4 })
        );
    }
}

#[test]
fn line_comments_are_trivia_only_between_tokens() {
    assert_tokens(
        "/// 汉\r\n8// \"/\r/ // comment\n02// eof",
        &[(NumberLiteral, "8"), (Slash, "/"), (NumberLiteral, "02")],
    );
    assert_tokens("// comment only", &[]);
    assert_tokens(r#""http://host""#, &[(StringLiteral, r#""http://host""#)]);
}

fn decode(input: &str) -> String {
    let mut value = String::new();
    let end = super::string::scan(input, 0, |ch| value.push(ch)).unwrap();
    assert_eq!(end, input.len());
    value
}

#[test]
fn escapes_decode_to_scalar_values_without_normalization() {
    assert_eq!(decode(r#""猫\"\\\n\r\t\0""#), "猫\"\\\n\r\t\0");
    assert_eq!(
        decode(r#""\u{0}\u{000041}e\u{301}\u{10FfFf}""#),
        "\0Ae\u{301}\u{10ffff}",
    );
    assert_eq!(decode(r#""\\n\u{22}""#), "\\n\"");
}

#[test]
fn invalid_escapes_use_original_byte_ranges() {
    for (input, error) in [
        (r#""猫\中""#, LexError::InvalidEscape { range: 4..8 }),
        ("\"\\", LexError::InvalidEscape { range: 1..2 }),
        (r#""\u41""#, LexError::InvalidUnicodeEscape { range: 1..3 }),
        (r#""\u{}""#, LexError::InvalidUnicodeEscape { range: 1..5 }),
        (r#""\u{1"#, LexError::InvalidUnicodeEscape { range: 1..5 }),
        (
            r#""\u{猫}""#,
            LexError::InvalidUnicodeEscape { range: 1..7 },
        ),
        (
            r#""\u{0000041}""#,
            LexError::InvalidUnicodeEscape { range: 1..11 },
        ),
        (
            r#""\u{D800}""#,
            LexError::InvalidUnicodeScalar { range: 1..9 },
        ),
        (
            r#""\u{110000}""#,
            LexError::InvalidUnicodeScalar { range: 1..11 },
        ),
        ("\"a\\\nb\"", LexError::InvalidEscape { range: 2..4 }),
    ] {
        assert_eq!(
            Lexer::new(&SourceText::new(input)).scan(),
            Err(error),
            "{input}"
        );
    }
}

#[test]
fn multiline_strings_strip_the_closing_prefix_before_decoding() {
    assert_eq!(decode("\"\"\"\n  \"\"\""), "");
    assert_eq!(decode("\"\"\"\n\n\n\"\"\""), "\n");
    assert_eq!(
        decode("\"\"\"\r\n\t  one\\ntwo\r  \n\t    three\r\n\t  \"\"\""),
        "one\ntwo\n\n  three"
    );
    assert_eq!(
        decode(
            r#""""
    " "" \""" // literal
    猫\u{21}
    """"#
        ),
        "\" \"\" \"\"\" // literal\n猫!"
    );
}

#[test]
fn malformed_multiline_strings_point_to_the_offending_source() {
    for (input, error) in [
        (
            "\"\"\"hi",
            LexError::InvalidMultilineOpening { range: 0..3 },
        ),
        (
            "\"\"\"\n猫",
            LexError::UnterminatedMultilineString { range: 0..7 },
        ),
        (
            "\"\"\"\n猫\"\"\"\n\"\"\"",
            LexError::InvalidMultilineClosing { range: 7..10 },
        ),
        (
            "\"\"\"\n猫\"\"\"",
            LexError::InvalidMultilineClosing { range: 7..10 },
        ),
        (
            "\"\"\"\n  x\n\t\"\"\"",
            LexError::InvalidMultilineIndentation { range: 4..6 },
        ),
        (
            "\"\"\"\n x\n  \"\"\"",
            LexError::InvalidMultilineIndentation { range: 4..5 },
        ),
        (
            "\"\"\"\r\n  猫\\q\n  \"\"\"",
            LexError::InvalidEscape { range: 10..12 },
        ),
    ] {
        assert_eq!(
            Lexer::new(&SourceText::new(input)).scan(),
            Err(error),
            "{input}"
        );
    }
}

#[test]
fn less_than_leaves_the_following_equal_sign_pending() {
    let source = SourceText::new("<=猫>");
    let mut lexer = Lexer::new(&source);
    assert_eq!(lexer.scan(), Ok(Scan::LessThan { start: 0 }));
    assert_eq!(lexer.offset, 1);
    assert_eq!(lexer.finish_source_ref(0).unwrap().range, 0..6);

    let mut lexer = Lexer::new(&source);
    assert_eq!(lexer.scan(), Ok(Scan::LessThan { start: 0 }));
    let comparison = lexer.finish_comparison(0);
    assert_eq!(comparison.kind, LtEq);
    assert_eq!(comparison.range, 0..2);
}
