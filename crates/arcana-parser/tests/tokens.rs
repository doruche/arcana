use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::TokenKind::*;
use arcana_syntax::ast::ExprKind;

#[test]
fn lookahead_emits_each_complete_token_once() {
    let source = SourceText::new("\u{feff}f([<=猫>], a+b<=<>, x<<!\n/>)");
    let mut tokens = Vec::new();
    let ast = Parser::new(&source)
        .on_token(|token| tokens.push((token.kind(), token.text())))
        .parse()
        .unwrap();
    let plain = Parser::new(&source).parse().unwrap();
    for tree in [&ast, &plain] {
        let ExprKind::Call { callee, arguments } = tree.root().kind() else {
            panic!()
        };
        assert_eq!(callee.text(), "f");
        assert!(
            arguments
                .map(|arg| arg.text())
                .eq(["[<=猫>]", "a+b<=<>", "x<<!\n/>"])
        );
    }
    assert_eq!(
        tokens,
        [
            (Identifier, "f"),
            (LParen, "("),
            (LBracket, "["),
            (SourceRef, "<=猫>"),
            (RBracket, "]"),
            (Comma, ","),
            (Identifier, "a"),
            (Plus, "+"),
            (Identifier, "b"),
            (LtEq, "<="),
            (SourceRef, "<>"),
            (Comma, ","),
            (Identifier, "x"),
            (Lt, "<"),
            (SourceRef, "<!\n/>"),
            (RParen, ")"),
        ]
    );
}

#[test]
fn failed_parses_expose_only_complete_tokens_through_first_error() {
    for (input, range, expected) in [
        ("r.<oops", 2..3, vec![Identifier, Dot]),
        ("{ <x>: 1 }", 2..3, vec![LBrace]),
        ("[<oops", 1..6, vec![LBracket]),
        ("a < b <= c", 6..8, vec![Identifier, Lt, Identifier, LtEq]),
        (
            "[1 2, <a>]",
            3..4,
            vec![LBracket, NumberLiteral, NumberLiteral],
        ),
        ("x <", 3..3, vec![Identifier, Lt]),
    ] {
        let source = SourceText::new(input);
        let mut tokens = Vec::new();
        let err = Parser::new(&source)
            .on_token(|token| tokens.push(token.kind()))
            .parse()
            .unwrap_err();
        assert_eq!(err.range, range, "{input}");
        assert_eq!(tokens, expected, "{input}");
        assert_eq!(err, Parser::new(&source).parse().unwrap_err());
    }
}

#[test]
fn comments_separate_tokens_but_preserve_literal_and_reference_contents() {
    let literal = "\"\"\"\n\t猫//\\u{21}\r\n\t\"\"\"";
    let input = format!("[{literal}, <https://a> // comment\n] /// end");
    let source = SourceText::new(&input);
    let mut tokens = Vec::new();
    let ast = Parser::new(&source)
        .on_token(|token| tokens.push((token.kind(), token.text())))
        .parse()
        .unwrap();
    assert_eq!(ast.root().range(), 0..input.find(']').unwrap() + 1);
    assert_eq!(
        tokens,
        [
            (LBracket, "["),
            (StringLiteral, literal),
            (Comma, ","),
            (SourceRef, "<https://a>"),
            (RBracket, "]"),
        ]
    );
}

#[test]
fn token_views_can_outlive_the_parser_and_its_lookahead() {
    let source = SourceText::new("\u{feff}城市 // trailing comment");
    let mut tokens = Vec::new();
    Parser::new(&source)
        .on_token(|token| tokens.push(token))
        .parse()
        .unwrap();
    let [token] = tokens[..] else { panic!() };
    assert_eq!(token.kind(), Identifier);
    assert_eq!(token.range(), 3..9);
    assert_eq!(token.text(), "城市");
    assert!(std::ptr::eq(token.text(), &source.as_str()[3..9]));
}

#[test]
fn conformance_literal_positions_are_original_byte_offsets() {
    for (input, expected) in [
        (
            r#"{ 城市: "杭州", 人口: 42 }"#,
            vec![(StringLiteral, 10..18), (NumberLiteral, 28..30)],
        ),
        ("-00042", vec![(Minus, 0..1), (NumberLiteral, 1..6)]),
        ("184467440737095516160", vec![(NumberLiteral, 0..21)]),
    ] {
        let source = SourceText::new(input);
        let mut actual = Vec::new();
        Parser::new(&source)
            .on_token(|token| {
                if matches!(token.kind(), StringLiteral | NumberLiteral | Minus) {
                    actual.push((token.kind(), token.range()));
                }
            })
            .parse()
            .unwrap();
        assert_eq!(actual, expected);
    }
}

#[test]
fn lexemes_cover_the_source_after_the_signature_in_order() {
    use arcana_syntax::Lexeme::*;

    let source = SourceText::new("\u{feff} // 猫\r\na\t<= <//\n>\r// end\n ");
    let mut events = Vec::new();
    Parser::new(&source)
        .on_lexeme(|event| events.push(event))
        .parse()
        .unwrap();
    assert!(matches!(events[..], [
        Whitespace { text: " ", .. }, LineComment { text: "// 猫", .. },
        Whitespace { text: "\r\n", .. }, Token(a),
        Whitespace { text: "\t", .. }, Token(op),
        Whitespace { text: " ", .. }, Token(reference),
        Whitespace { text: "\r", .. }, LineComment { text: "// end", .. },
        Whitespace { text: "\n ", .. },
    ] if a.kind() == Identifier && op.kind() == LtEq && reference.kind() == SourceRef));
    let mut offset = source.content_start();
    for event in events {
        assert_eq!(event.range().start, offset);
        assert!(std::ptr::eq(
            event.text(),
            source.slice(event.range()).unwrap()
        ));
        offset = event.range().end;
    }
    assert_eq!(offset, source.as_str().len());
}

#[test]
fn lexemes_stop_at_incomplete_tokens_but_include_scanned_trivia() {
    for (text, prefix) in [
        ("r. // why\n<foo>", "r. // why\n"),
        ("[ // end", "[ // end"),
        ("a // b\n + \"unfinished", "a // b\n + "),
        ("[1 2, 3]", "[1 2"),
    ] {
        let source = SourceText::new(text);
        let mut seen = String::new();
        let error = Parser::new(&source)
            .on_lexeme(|event| seen.push_str(event.text()))
            .parse()
            .unwrap_err();
        assert_eq!(seen, prefix);
        assert_eq!(error, Parser::new(&source).parse().unwrap_err());
    }
}
