use arcana_source::{LineColumn, SourceText};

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
        assert_eq!(
            source.line_column(offset),
            Some(LineColumn { line, column })
        );
    }
    for offset in [1, 4, 9, 21, usize::MAX] {
        assert_eq!(source.line_column(offset), None);
    }
}

#[test]
fn empty_and_signature_only_sources_end_at_the_first_column() {
    for text in ["", "\u{feff}"] {
        let source = SourceText::new(text);
        assert_eq!(
            source.line_column(text.len()),
            Some(LineColumn { line: 1, column: 1 })
        );
    }
}

#[test]
fn invalid_and_truncated_utf8_report_original_byte_offset() {
    for suffix in [&[0xff][..], &[0xe7, 0x8c]] {
        let mut bytes = "\u{feff}城市".as_bytes().to_vec();
        bytes.extend_from_slice(suffix);
        assert_eq!(SourceText::from_bytes(&bytes).unwrap_err().valid_up_to(), 9);
    }
}
