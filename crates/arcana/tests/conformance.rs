//! Observations from the language reference and the boundaries between them.

use arcana::{Error, ErrorKind, View, evaluate};

fn result(source: &str) -> Result<View, Error> {
    let mut eval = evaluate(source).unwrap();
    eval.observe(eval.root())
}

#[test]
fn lexical_scope_and_selective_demand() {
    for (source, expected) in [
        ("x where { x = y, y = 1, unused = unused }", 1),
        ("x where { x = y } where { y = 2 }", 2),
        ("if p then 1 else decipher 0 where { p = true }", 1),
        ("if false then <missing> else 3", 3),
        ("f(decipher 0) where { f = |x| 1 }", 1),
        ("[1, 1 / 0][0]", 1),
        ("[1 / 0, 2][2 / 2]", 2),
        ("{ a: x, b: 4 }.b where { x = x }", 4),
        ("{ é: 5 }.e\u{301}", 5),
        ("(decipher (arcanum { x: 1 })).x", 1),
        ("(|| 6)() where {}", 6),
    ] {
        let View::Number(number) = result(source).unwrap() else {
            panic!("{source}")
        };
        assert_eq!(number.as_i64(), Some(expected), "{source}");
    }
    let text = result(r#"(x where { x = "hello" }) where { x = 2 }"#).unwrap();
    assert!(matches!(text, View::String(s) if &*s == "hello"));
    assert!(matches!(
        result("false and (decipher 0)"),
        Ok(View::Boolean(false))
    ));
    assert!(matches!(result("true or (1 / 0)"), Ok(View::Boolean(true))));
    assert!(matches!(
        result("not false and (false or true)"),
        Ok(View::Boolean(true))
    ));
    assert!(matches!(
        result("r.self where { r = { self: r } }"),
        Ok(View::Record(_))
    ));
}

#[test]
fn decipher_opens_one_layer_and_retains_shared_constructions() {
    let mut eval = evaluate(
        "[a == alias, a == make(), (decipher wrapper) == a] where {
            make = || arcanum 1,
            a = make(),
            alias = a,
            wrapper = arcanum a,
        }",
    )
    .unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let answers = items
        .iter()
        .map(|value| {
            let View::Boolean(answer) = eval.observe(value).unwrap() else {
                panic!()
            };
            answer
        })
        .collect::<Vec<_>>();
    assert_eq!(answers, [true, false, true]);
    assert!(matches!(
        result("decipher arcanum (|| 1 / 0)"),
        Ok(View::Function)
    ));
}

#[test]
fn demanded_operations_reject_invalid_kinds_without_coercion() {
    for source in [
        "decipher 1",
        "(arcanum { x: 1 }).x",
        "true()",
        "if 1 then true else false",
        "not null",
        "true and 0",
        "1 or true",
        "false or 1",
        "-false",
        "1 + true",
        "1 < true",
        r#""a" < "b""#,
        r#""a" + "b""#,
        "1[0]",
        "[0][false]",
        "[].field",
    ] {
        assert_eq!(
            result(source).unwrap_err().kind(),
            ErrorKind::TypeMismatch,
            "{source}"
        );
    }
}

#[test]
fn failures_follow_the_order_of_demands() {
    use ErrorKind::*;
    for (source, expected) in [
        ("x where { x = x }", CyclicDemand),
        ("(x where { x = x + 1 }) where { x = 1 }", CyclicDemand),
        ("x where { x = y, y = x }", CyclicDemand),
        ("if 1 / 0 then x else x where { x = x }", DivisionByZero),
        ("{}.missing + (1 / 0)", MissingField),
        ("1 / 0 == {}.missing", DivisionByZero),
        ("null != (1 / 0)", DivisionByZero),
        ("(|| 0) == {}.missing", MissingField),
        ("{ a: 1 + true } == { a: null }", TypeMismatch),
        ("[1 / 0, true] == [null, 1]", DivisionByZero),
        ("(1 == true) or (1 / 0)", DivisionByZero),
        ("false + (1 / 0)", TypeMismatch),
        ("0[1 / 0]", TypeMismatch),
        ("(1 / 0)(decipher 0)", DivisionByZero),
        ("(|| null)(1 / 0)", ArityMismatch),
        ("(|x| x)()", ArityMismatch),
        ("[0][-1]", InvalidIndex),
        ("[0][1 / 2]", InvalidIndex),
        ("[0][1]", IndexOutOfBounds),
        ("[][0]", IndexOutOfBounds),
        ("[1][18446744073709551616]", IndexOutOfBounds),
        ("<>", InvalidReference),
        ("<missing>", InvalidReference),
    ] {
        assert_eq!(result(source).unwrap_err().kind(), expected, "{source}");
    }
}

#[test]
fn diagnostics_survive_the_evaluation_and_retain_the_original_source() {
    let error = evaluate("{ answer: 42, other: 1 + }").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Parse);
    let error = evaluate("if true then 1 else [unknown, missing]").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Static);
    assert_eq!(error.diagnostics().len(), 2);
    assert_eq!(error.to_string().lines().count(), 2);

    let input = "\u{feff}{ 城市: 1,\r\n  bad: x, alias: x } where { x = decipher 0 }";
    let mut eval = evaluate(input).unwrap();
    let View::Record(record) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let first = eval.observe(record.get("bad").unwrap()).unwrap_err();
    let second = eval.observe(record.get("alias").unwrap()).unwrap_err();
    drop(eval);
    assert_eq!(first.kind(), ErrorKind::TypeMismatch);
    assert_eq!(first.diagnostics(), second.diagnostics());
    let text = first.source_text().unwrap();
    assert_eq!(text.as_str(), input);
    assert_eq!(
        text.slice(first.diagnostics()[0].range.clone()),
        Some("decipher 0")
    );
    assert!(first.path().is_none());
    assert!(first.to_string().starts_with("<memory>:2:"));
}

#[test]
fn ordinary_error_reporting_omits_unrelated_source_text() {
    let error = result(r#"{ label: "unrelated", bad: decipher 0 }.bad"#).unwrap_err();
    assert!(!error.to_string().contains("unrelated"));
    assert!(!format!("{error:?}").contains("unrelated"));
    assert!(error.source_text().unwrap().as_str().contains("unrelated"));
}
