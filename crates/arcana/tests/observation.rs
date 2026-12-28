//! Observations made through the public API, including revisits in one evaluation.

use std::collections::HashSet;

use arcana::{Arcanum, ErrorKind, Evaluation, Handle, View, evaluate};

fn root(source: &str) -> (Evaluation, View) {
    let mut eval = evaluate(source).unwrap();
    let view = eval.observe(eval.root()).unwrap();
    (eval, view)
}

fn arcanum(eval: &mut Evaluation, handle: Handle) -> Arcanum {
    let View::Arcanum(token) = eval.observe(handle).unwrap() else {
        panic!("expected an Arcanum")
    };
    token
}

#[test]
fn retained_views_enumerate_members_without_demanding_them() {
    let (mut eval, View::Record(record)) =
        root("{ z: [decipher null, null], e\u{301}: \"e\\u{301}\\0\", a: || decipher null }")
    else {
        panic!()
    };
    let names: Vec<_> = record.iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["z", "é", "a"]);
    assert_eq!(record.len(), 3);
    for (index, name) in names.iter().enumerate() {
        let (key, value) = record.field_at(index).unwrap();
        assert_eq!(&key, name);
        let by_name = record.get(name).unwrap();
        assert_eq!(
            eval.origin(value).unwrap().range(),
            eval.origin(by_name).unwrap().range()
        );
    }
    assert!(record.field_at(record.len()).is_none());
    assert!(record.get("absent").is_none());
    let View::List(list) = eval.observe(record.get("z").unwrap()).unwrap() else {
        panic!()
    };
    let items: Vec<_> = list.iter().collect();
    assert_eq!(items.len(), 2);
    assert!(list.get(list.len()).is_none());
    assert_eq!(
        eval.observe(items[0]).unwrap_err().kind(),
        ErrorKind::TypeMismatch
    );

    // Lookup normalizes the field name, while strings keep their decoded scalars.
    for spelling in ["é", "e\u{301}"] {
        let View::String(value) = eval.observe(record.get(spelling).unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(&*value, "e\u{301}\0");
    }
    assert!(matches!(eval.observe(items[1]), Ok(View::Null)));
    assert!(matches!(
        eval.observe(record.get("a").unwrap()),
        Ok(View::Function)
    ));
}

#[test]
fn observation_order_preserves_aliases_and_independent_constructions() {
    let source = "[a, if true then a else null, make(), decipher wrapper, wrapper] where {
        make = || arcanum bad,
        bad = decipher false,
        a = make(),
        wrapper = arcanum a,
    }";
    for order in [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0], [2, 1, 4, 0, 3]] {
        let (mut eval, View::List(list)) = root(source) else {
            panic!()
        };
        let first = order.map(|i| arcanum(&mut eval, list.get(i).unwrap()).identity());
        let View::List(again) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let tokens = [0, 1, 2, 3, 4].map(|i| arcanum(&mut eval, again.get(i).unwrap()));
        let ids = tokens.each_ref().map(|token| token.identity());
        assert_eq!(first, order.map(|i| ids[i]));
        let [a, alias, _, inner, wrapper] = tokens;
        assert_eq!(a.identity(), alias.identity());
        assert_eq!(a.identity(), inner.identity());
        let payload = arcanum(&mut eval, wrapper.payload());
        assert_eq!(a.identity(), payload.identity());
        assert_eq!(HashSet::from(ids).len(), 3);
        assert_eq!(
            eval.observe(a.payload()).unwrap_err().kind(),
            ErrorKind::TypeMismatch
        );
    }
}

#[test]
fn a_recursive_record_and_a_recursive_call_share_different_members() {
    for (source, same) in [
        ("r where { r = { next: r, token: arcanum null } }", true),
        (
            "make() where { make = || { next: make(), token: arcanum null } }",
            false,
        ),
    ] {
        let (mut eval, View::Record(first)) = root(source) else {
            panic!()
        };
        let View::Record(next) = eval.observe(first.get("next").unwrap()).unwrap() else {
            panic!()
        };
        let child = arcanum(&mut eval, next.get("token").unwrap());
        let parent = arcanum(&mut eval, first.get("token").unwrap());
        assert_eq!(child.identity() == parent.identity(), same, "{source}");
    }
}

#[test]
fn failures_leave_completed_constructions_and_other_demands_intact() {
    let (mut eval, View::Record(record)) = root(
        "{ force: decipher bad, bad: bad, good: good, alias: x, cause: y } where {
            bad = arcanum (decipher bad), good = arcanum good,
            x = y, y = decipher false,
        }",
    ) else {
        panic!()
    };
    let field = |name| record.get(name).unwrap();
    let error = eval.observe(field("force")).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CyclicDemand);
    let bad = arcanum(&mut eval, field("bad"));
    assert_eq!(
        eval.observe(bad.payload()).unwrap_err().kind(),
        ErrorKind::CyclicDemand
    );
    for name in ["alias", "cause", "alias"] {
        let error = eval.observe(field(name)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TypeMismatch);
    }
    let good = arcanum(&mut eval, field("good"));
    assert_eq!(
        good.identity(),
        arcanum(&mut eval, good.payload()).identity()
    );
    assert_eq!(bad.identity(), arcanum(&mut eval, field("bad")).identity());
}

#[test]
fn language_calls_preserve_lexical_scope_and_dynamic_sharing() {
    for (source, expected) in [
        (
            "p.token == p.token where { p = { token: arcanum null } }",
            true,
        ),
        (
            "f() == f() where { f = || a where { a = arcanum null } }",
            true,
        ),
        (
            "f() == f() where { f = || (a where { a = arcanum null }) }",
            false,
        ),
        ("(|x| (|y| x == y)(x))(arcanum null)", true),
        ("(|x, y| x == y)(arcanum null, arcanum null)", false),
        ("arcanum p == arcanum p where { p = decipher null }", false),
        ("(|x| |y| x)(true)(decipher null)", true),
        // Two live closures capture distinct activations of the same parameter.
        (
            "first() and not second() and first() where {
                bind = |x| || x, first = bind(true), second = bind(false),
            }",
            true,
        ),
        // The closure retains one x and the deferred argument uses another.
        (
            "(|x| f(if true then x else null))(false) where {
                f = (|x| |y| x and not y)(true),
            }",
            true,
        ),
    ] {
        let (_, View::Boolean(actual)) = root(source) else {
            panic!("{source}")
        };
        assert_eq!(actual, expected, "{source}");
    }
}

#[test]
fn each_call_checks_its_own_arity_before_demanding_arguments() {
    for source in [
        "(|x, y| x)(decipher null)",
        "(|x| |y| x)(true, decipher null)",
        "(|| null)(decipher null)",
    ] {
        let mut eval = evaluate(source).unwrap();
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ArityMismatch, "{source}");
    }
}

#[test]
fn handles_remain_bound_to_their_original_evaluation() {
    let (original, View::List(list)) = root("[true]") else {
        panic!()
    };
    let mut other = evaluate("[false]").unwrap();
    let error = other.observe(original.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ForeignHandle);
    drop(original);
    let View::List(own) = other.observe(other.root()).unwrap() else {
        panic!()
    };
    let error = other.observe(list.get(0).unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ForeignHandle);
    assert!(matches!(
        other.observe(own.get(0).unwrap()),
        Ok(View::Boolean(false))
    ));
}

#[test]
fn collection_keys_track_aliases_across_computations_and_distinguish_equal_constructions() {
    let source = "[r, if true then r else null, {}, {}, xs] where {
        r = { back: xs }, xs = [r, xs],
    }";
    let keys = || {
        let (mut eval, View::List(items)) = root(source) else {
            panic!()
        };
        let [record, alias, left, right] = [0, 1, 2, 3].map(|i| {
            let View::Record(r) = eval.observe(items.get(i).unwrap()).unwrap() else {
                panic!()
            };
            r
        });
        let View::List(xs) = eval.observe(record.get("back").unwrap()).unwrap() else {
            panic!()
        };
        let View::List(back) = eval.observe(xs.get(1).unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(record.id(), alias.id());
        assert_eq!(xs.id(), back.id());
        [items.id(), record.id(), left.id(), right.id(), xs.id()]
    };
    let ids: HashSet<_> = keys().into_iter().chain(keys()).collect();
    assert_eq!(ids.len(), 10);
}

#[test]
fn origins_preserve_the_deferred_expression_even_after_a_failed_observation() {
    let (mut eval, View::Record(fields)) =
        root("\u{feff}{\r\n  城市: f(0), alias: x } where { f = |n| 1 / n, x = 42 }")
    else {
        panic!()
    };
    let value = fields.get("城市").unwrap();
    let call = eval.origin(value).unwrap();
    assert_eq!(call.to_string(), "<memory>:2:7");
    assert!(call.path().is_none());
    assert_eq!(call.source_text().slice(call.range()), Some("f(0)"));
    assert_eq!(
        eval.observe(value).unwrap_err().kind(),
        ErrorKind::DivisionByZero
    );
    assert_eq!(eval.origin(value).unwrap().range(), call.range());
    let alias = eval.origin(fields.get("alias").unwrap()).unwrap();
    drop(eval);
    assert_eq!(alias.source_text().slice(alias.range()), Some("42"));
    let other = evaluate("false").unwrap();
    assert_eq!(
        other.origin(value).unwrap_err().kind(),
        ErrorKind::ForeignHandle
    );
}
