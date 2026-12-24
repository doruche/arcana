use arcana::{ErrorKind, Number, View, evaluate};

fn number(source: &str) -> Number {
    let mut eval = evaluate(source).unwrap();
    let View::Number(number) = eval.observe(eval.root()).unwrap() else {
        panic!("expected a number for {source}");
    };
    number
}

#[test]
fn arithmetic_preserves_exact_values_and_uses_truncated_quotients_for_remainder() {
    for (source, expected) in [
        ("-00042", "-42"),
        ("-(-0)", "0"),
        ("1 / 3 * 3", "1"),
        ("6 / -8", "-3/4"),
        ("1 / 2 - 3 / 4 + 1 / 7", "-3/28"),
        ("-7 % 3", "-1"),
        ("7 % -3", "1"),
        ("(-7 / 2) % (2 / 3)", "-1/6"),
        ("5 % (-3 / 2)", "1/2"),
        ("184467440737095516160 + 1", "184467440737095516161"),
        ("(2 * 9223372036854775808 - 1) / 3", "6148914691236517205"),
    ] {
        assert_eq!(number(source).to_string(), expected, "{source}");
    }
}

#[test]
fn integer_extraction_checks_the_range_and_denominator() {
    let fraction = number("-6 / 10");
    assert_eq!(fraction.numerator().to_string(), "-3");
    assert_eq!(fraction.denominator().to_string(), "5");
    assert!(!fraction.is_integer());
    assert_eq!(fraction.as_i64(), None);
    assert_eq!(number("3/2").as_u64(), None);
    assert_eq!(number("-1").as_u64(), None);
    assert_eq!(number("-9223372036854775808").as_i64(), Some(i64::MIN));
    assert_eq!(number("18446744073709551615").as_u64(), Some(u64::MAX));
    assert_eq!(number("18446744073709551615").as_i64(), None);
    assert_eq!(number("18446744073709551616").as_u64(), None);
    assert_eq!(number("123 / 3").as_i64(), Some(41));
}

#[test]
fn comparison_is_exact_across_different_denominators_and_large_integers() {
    for source in [
        "1 / 3 * 3 == 1",
        "9007199254740992 < 9007199254740993",
        "(-7 / 3) <= (-2)",
        "1 / 3 > 33333333333333333333 / 100000000000000000000",
        "-2 / 6 >= -1 / 3",
        "not 2 / 3 < 1 / 2",
    ] {
        let mut eval = evaluate(source).unwrap();
        assert!(
            matches!(eval.observe(eval.root()), Ok(View::Boolean(true))),
            "{source}"
        );
    }
}

#[test]
fn zero_divisors_fail_only_on_demand() {
    let mut eval = evaluate("[1 / 0, 0 % (2 - 2), 0 / 2, 0 % 2]").unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (i, value) in items.iter().enumerate() {
        let result = eval.observe(value);
        if i < 2 {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::DivisionByZero);
        } else {
            assert!(matches!(result, Ok(View::Number(n)) if n.as_i64() == Some(0)));
        }
    }
}

#[test]
fn every_numeric_operator_checks_its_left_operand_before_demanding_the_right() {
    for op in ["+", "-", "*", "/", "%", "<", "<=", ">", ">="] {
        for (left, right, kind) in [
            ("false", "(1 / 0)", ErrorKind::TypeMismatch),
            ("0", "false", ErrorKind::TypeMismatch),
            ("0", "(1 / 0)", ErrorKind::DivisionByZero),
        ] {
            let source = format!("{left} {op} {right}");
            let mut eval = evaluate(&source).unwrap();
            let error = eval.observe(eval.root()).unwrap_err();
            assert_eq!(error.kind(), kind, "{source}");
        }
    }
}
