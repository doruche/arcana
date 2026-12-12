use arcana_source::SourceText;
use arcana_syntax::TokenKind::{self, *};

use super::{LexError, Lexer, Scan};

#[test]
fn tokens_slice_the_original_utf8_bytes() {
    let source = SourceText::from_bytes("\u{feff}城市 where whereabouts".as_bytes()).unwrap();
    let mut tokens = Lexer::new(&source);

    for (kind, range, spelling) in [
        (Identifier, 3..9, "城市"),
        (Where, 10..15, "where"),
        (Identifier, 16..27, "whereabouts"),
    ] {
        let Scan::Token(token) = tokens.scan().unwrap() else {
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
    while let Scan::Token(token) = lexer.scan().unwrap() {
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
        let input = format!("{ch}where");
        let mut tokens = Lexer::new(&SourceText::new(&input));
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
    let mut tokens = Lexer::new(&SourceText::new(text));
    for &(kind, spelling) in expected {
        let Scan::Token(token) = tokens.scan().unwrap() else {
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
        let text = format!("\"猫{tail}");
        let mut lexer = Lexer::new(&SourceText::new(&text));
        assert_eq!(
            lexer.scan(),
            Err(LexError::UnterminatedString { range: 0..4 })
        );
    }
}

#[test]
fn unsupported_escape_points_to_the_first_pair() {
    let source = SourceText::new(r#""猫\"中"42"#);
    let mut lexer = Lexer::new(&source);
    assert_eq!(
        lexer.scan(),
        Err(LexError::UnsupportedEscape { range: 4..6 })
    );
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
