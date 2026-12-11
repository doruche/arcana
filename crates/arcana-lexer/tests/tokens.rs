use arcana_lexer::Lexer;
use arcana_source::SourceText;
use arcana_syntax::TokenKind::{self, *};

fn assert_tokens(text: &str, expected: &[(TokenKind, &str)]) {
    let mut tokens = Lexer::new(&SourceText::new(text));
    for &(kind, spelling) in expected {
        let token = tokens.next().unwrap().unwrap();
        assert_eq!(token.kind, kind);
        assert_eq!(&text[token.range], spelling);
    }
    assert_eq!(tokens.next(), None);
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
        "===!== <<= >>=+-*/%(){}[],:|",
        &[
            (EqEq, "=="),
            (Eq, "="),
            (BangEq, "!="),
            (Eq, "="),
            (Lt, "<"),
            (LtEq, "<="),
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
    use arcana_lexer::LexError;

    for tail in ["", "\n42", "\r42", "\r\n42"] {
        let text = format!("\"猫{tail}");
        let source = SourceText::new(&text);
        let mut lexer = Lexer::new(&source);
        assert_eq!(
            lexer.next(),
            Some(Err(LexError::UnterminatedString { range: 0..4 }))
        );
        if !tail.is_empty() {
            let token = lexer.next().unwrap().unwrap();
            assert_eq!(token.kind, NumberLiteral);
            assert_eq!(source.slice(token.range), Some("42"));
        }
        assert_eq!(lexer.next(), None);
    }
}

#[test]
fn unsupported_escape_recovers_after_the_closing_quote() {
    use arcana_lexer::LexError;

    let source = SourceText::new(r#""猫\"中"42"#);
    let mut lexer = Lexer::new(&source);
    assert_eq!(
        lexer.next(),
        Some(Err(LexError::UnsupportedEscape { range: 4..6 }))
    );
    assert_eq!(lexer.next().unwrap().unwrap().kind, NumberLiteral);
    assert_eq!(lexer.next(), None);
}
