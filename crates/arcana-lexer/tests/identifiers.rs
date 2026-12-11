use arcana_lexer::{LexError, Lexer};
use arcana_source::SourceText;
use arcana_syntax::TokenKind::{Identifier, Where};

#[test]
fn tokens_slice_the_original_utf8_bytes() {
    let source = SourceText::from_bytes("\u{feff}城市 where whereabouts".as_bytes()).unwrap();
    let mut tokens = Lexer::new(&source);

    for (kind, range, spelling) in [
        (Identifier, 3..9, "城市"),
        (Where, 10..15, "where"),
        (Identifier, 16..27, "whereabouts"),
    ] {
        let token = tokens.next().unwrap().unwrap();
        assert_eq!(token.kind, kind);
        assert_eq!(token.range, range);
        assert_eq!(&source.as_str()[token.range], spelling);
    }
    assert_eq!(tokens.next(), None);
}

#[test]
fn identifiers_retain_original_spelling() {
    let source = SourceText::new("_\t_2\r\né e\u{301} where城 where_0");
    let spellings: Vec<_> = Lexer::new(&source)
        .map(|result| {
            let token = result.unwrap();
            assert_eq!(token.kind, Identifier);
            &source.as_str()[token.range]
        })
        .collect();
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
            tokens.next(),
            Some(Err(LexError::UnsupportedCharacter {
                character: ch,
                range: 0..ch.len_utf8(),
            }))
        );
        assert_eq!(tokens.next().unwrap().unwrap().kind, Where);
        assert_eq!(tokens.next(), None);
    }
}

#[test]
fn only_one_initial_bom_is_skipped() {
    for input in ["", "\u{feff}", " \t\r\n"] {
        assert_eq!(Lexer::new(&SourceText::new(input)).next(), None);
    }
    let source = SourceText::new("\u{feff}\u{feff}where");
    let mut tokens = Lexer::new(&source);
    assert_eq!(
        tokens.next(),
        Some(Err(LexError::UnsupportedCharacter {
            character: '\u{feff}',
            range: 3..6,
        }))
    );
    assert_eq!(tokens.next().unwrap().unwrap().range, 6..11);
}

#[test]
fn invalid_and_truncated_utf8_report_original_byte_offset() {
    for suffix in [&[0xff][..], &[0xe7, 0x8c]] {
        let mut bytes = "\u{feff}城市".as_bytes().to_vec();
        bytes.extend_from_slice(suffix);
        assert_eq!(SourceText::from_bytes(&bytes).unwrap_err().valid_up_to(), 9);
    }
}
