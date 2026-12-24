//! Static outcomes of the examples in reference/conformance/README.md.

use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

#[test]
fn invalid_units_are_rejected_after_a_successful_parse() {
    for (input, message) in [
        ("if true then 42 else unknown", "unbound name 'unknown'"),
        ("42 where { unused = unknown }", "unbound name 'unknown'"),
        ("x where { x = 1, x = 2 }", "duplicate definition 'x'"),
        ("|x, x| x", "duplicate parameter 'x'"),
        ("{ x: 1, x: 2 }", "duplicate field 'x'"),
        ("{ x: 1, y: x }", "unbound name 'x'"),
        ("|x| x where { y = x }", "unbound name 'x'"),
        (
            "é where { é = 1, e\u{301} = 2 }",
            "duplicate definition 'e\u{301}'",
        ),
        ("{ é: 1, e\u{301}: 2 }", "duplicate field 'e\u{301}'"),
        ("{ answer: 42, other: unknown }", "unbound name 'unknown'"),
    ] {
        let source = SourceText::new(input);
        let ast = Parser::new(&source).parse().unwrap();
        let errors = analyze(&ast).unwrap_err();
        assert_eq!(errors.len(), 1, "{input}");
        assert_eq!(errors[0].message, message, "{input}");
    }
}

#[test]
fn accept_static_examples_and_leave_runtime_observations_to_evaluation() {
    for input in [
        "(|x| x) where { x = 1 }",
        "{ x: 1 }.x",
        "|x| (x where { y = x })",
        "x where { x = y, y = x }",
        "é where { e\u{301} = 1 }",
        "{ answer: 42, other: decipher 0 }",
        "{ answer: 42, other: <other> }",
        "<a> == <a>",
        "<a>() == <a>()",
        "x where { x = y, y = 1, unused = unused }",
        "x where { x = y } where { y = 2 }",
        r#"(x where { x = "hello" }) where { x = 2 }"#,
        "(x where { x = x + 1 }) where { x = 1 }",
        "if p then 1 else decipher 0 where { p = true }",
        "false and (decipher 0)",
        "f(decipher 0) where { f = |x| 1 }",
        "r where { r = { self: r } }",
        "x where { x = x }",
        "[a == alias, a == make(), (decipher wrapper) == a] where {
            make = || arcanum 1,
            a = make(),
            alias = a,
            wrapper = arcanum a,
        }",
        "[1, true] == [1, true]",
        "{ x: 1 } == { x: 2 }",
        "f == f where { f = |x| x }",
        "1 == true",
        "decipher 1",
        // Open questions about calls, collections and targets stay open.
        "(|x| x)()",
        "(|| null)(1, 2)",
        "{}.missing",
        "[1][-1]",
        "<>",
        "|| [] where {}",
    ] {
        let source = SourceText::new(input);
        let ast = Parser::new(&source).parse().unwrap();
        analyze(&ast).unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
    }
}
