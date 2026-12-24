use arcana_source::{Position, SourceText};

#[test]
fn positions_use_original_bytes_and_count_unicode_scalars() {
    let source = SourceText::new("\u{feff}猫\t🦀e\u{301}\r\na\rb\n");
    for (offset, line, column) in [
        (0, 1, 1),
        (3, 1, 1),
        (6, 1, 2),
        (7, 1, 3),
        (11, 1, 4),
        (12, 1, 5),
        (14, 1, 6),
        (15, 1, 6),
        (16, 2, 1),
        (18, 3, 1),
        (20, 4, 1),
    ] {
        assert_eq!(source.position(offset), Some(Position { line, column }));
    }
    for offset in [1, 4, 9, 21, usize::MAX] {
        assert_eq!(source.position(offset), None);
    }
}

#[test]
fn empty_and_signature_only_sources_end_at_the_first_column() {
    for text in ["", "\u{feff}"] {
        let source = SourceText::new(text);
        assert_eq!(
            source.position(text.len()),
            Some(Position { line: 1, column: 1 })
        );
    }
}

#[test]
fn invalid_and_truncated_utf8_report_original_byte_offset() {
    for suffix in [&[0xff][..], &[0xe7, 0x8c]] {
        let mut bytes = "\u{feff}城市".as_bytes().to_vec();
        bytes.extend_from_slice(suffix);
        let error = SourceText::from_bytes(bytes).unwrap_err();
        assert_eq!(error.utf8_error().valid_up_to(), 9);
        assert_eq!(&error.as_bytes()[9..], suffix);
    }
}

#[test]
fn long_lines_match_scalar_counting_at_every_byte_including_crlf() {
    let mut text = String::from("\u{feff}");
    let mut positions = vec![(0, Position { line: 1, column: 1 })];
    for (index, (content, ending)) in [
        ("a".repeat(1024), "\r\n"),
        ("🦀".repeat(1024), "\r"),
        ("".to_owned(), "\r"),
        ("z".repeat(1023) + &"猫e\u{301}\t".repeat(500), "\r\n"),
        ("short".to_owned(), "\n"),
        ("x".repeat(1025), ""),
    ]
    .into_iter()
    .enumerate()
    {
        let line = index + 1;
        let mut column = 1;
        for ch in content.chars() {
            positions.push((text.len(), Position { line, column }));
            text.push(ch);
            column += 1;
        }
        for ch in ending.chars() {
            positions.push((text.len(), Position { line, column }));
            text.push(ch);
        }
        if ending.is_empty() {
            positions.push((text.len(), Position { line, column }));
        }
    }
    let source = SourceText::new(&text);
    // Query backwards so correctness does not depend on monotonically increasing offsets.
    for offset in (0..=text.len()).rev() {
        let expected = if positions.last().unwrap().0 == offset {
            Some(positions.pop().unwrap().1)
        } else {
            None
        };
        assert_eq!(source.position(offset), expected, "byte {offset}");
    }
    assert!(positions.is_empty());
}

#[test]
fn line_ranges_address_original_bytes_without_bom_or_terminators() {
    for (input, lines) in [
        ("\u{feff}城市\r\n\rx\ny\r", &["城市", "", "x", "y", ""][..]),
        ("\u{feff}", &[""]),
        ("", &[""]),
        ("\n\nabc", &["", "", "abc"]),
    ] {
        let text = SourceText::new(input);
        for (index, &expected) in lines.iter().enumerate() {
            let line = index + 1;
            let range = text.line_range(line).unwrap();
            assert_eq!(
                text.position(range.start),
                Some(Position { line, column: 1 })
            );
            assert_eq!(text.slice(range), Some(expected));
        }
        for missing in [0, lines.len() + 1, usize::MAX] {
            assert!(text.line_range(missing).is_none());
        }
    }
}
