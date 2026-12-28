//! Independent expectations for families of recursive and generative programs.

use std::fmt::Write;

use arcana::{CollectionPolicy, ErrorKind, View, evaluate};

// First follow every 'a' field, then compare 'z' values on the way back.
// Vary declaration order and use aliases for edges.
fn ring(source: &mut String, name: &str, size: usize, offset: usize, marker: &str) {
    for i in 0..size {
        let next = format!("{name}{}", (i + 1) % size);
        let value = if i == size - 1 - offset { marker } else { "0" };
        let record = if i % 2 == 0 {
            format!("{{ z: {value}, a: id({next}) }}")
        } else {
            format!("{{ a: {next}, z: {value} }}")
        };
        write!(source, ", {name}{i} = {record}").unwrap();
    }
}

#[test]
fn the_last_pair_before_a_back_edge_determines_which_member_is_demanded_first() {
    // The pair repeats after lcm(p, q) edges. Its predecessor is always
    // (p - 1, q - 1). Count backwards from there without simulating a walk.
    for p in 1..=5 {
        for q in 1..=5 {
            let period = (1..=p * q).find(|n| n % p == 0 && n % q == 0).unwrap();
            for left in 0..p {
                for right in 0..q {
                    let mut source = String::from("x0 == y0 where { id = |v| v");
                    ring(&mut source, "x", p, left, "1 / 0");
                    ring(&mut source, "y", q, right, "1");
                    source.push_str(" }");
                    let mut eval = evaluate(&source).unwrap();
                    let outcome = eval.observe(eval.root());
                    if left <= right {
                        let error = outcome.unwrap_err();
                        assert_eq!(error.kind(), ErrorKind::DivisionByZero, "{source}");
                        let prefix = ".a".repeat(period - 1 - left);
                        assert_eq!(
                            error.context().next().unwrap().note().message,
                            format!("while comparing {prefix}.z"),
                            "{source}"
                        );
                    } else {
                        assert!(
                            matches!(outcome, Ok(View::Boolean(false))),
                            "{source}: {outcome:?}"
                        );
                    }
                }
            }
        }
    }
}

enum Expected {
    Token(&'static str, char),
    Failure(&'static [&'static str]),
}

// Visit each member twice in opposite orders. On the second run, interrupt
// the first demand and let its neighbor complete before retrying.
fn observe_members(source: &str, expected: &[Expected], start: usize, policy: CollectionPolicy) {
    // Expected origins are the first occurrences, even when a later call
    // repeats the same argument or constructs an identical Arcanum.
    let range = |expression: &str| {
        let offset = source.find(expression).unwrap();
        offset..offset + expression.len()
    };
    let mut remaining = usize::MAX;
    for retry in [false, true] {
        let case = format_args!("{source} with {policy:?}, start {start}, retry {retry}");
        let mut eval = evaluate(source).unwrap();
        eval.set_collection_policy(policy);
        let View::List(items) = eval.observe(eval.root()).unwrap() else {
            panic!("{case}")
        };
        assert_eq!(items.len(), expected.len());
        let mut order: Vec<_> = (0..items.len()).collect();
        order.rotate_left(start);
        if retry {
            // Choose a point inside this demand without fixing its cost.
            let mut budget = (usize::MAX - remaining) / 2;
            let first = items.get(start).unwrap();
            let attempt = eval.observe_with_budget(first, &mut budget);
            assert!(matches!(attempt, Ok(None)), "{case}: {attempt:?}");
            eval.collect_garbage();
            order.swap(0, 1);
        }

        let mut seen = Vec::new();
        for (visit, &i) in order.iter().chain(order.iter().rev()).enumerate() {
            if retry && visit == 1 {
                eval.collect_garbage();
            }
            let handle = items.get(i).unwrap();
            let origin = eval.origin(handle).unwrap().range();
            let outcome = if !retry && visit == 0 {
                eval.observe_with_budget(handle, &mut remaining)
                    .map(Option::unwrap)
            } else {
                eval.observe(handle)
            };
            match expected[i] {
                Expected::Token(expression, label) => {
                    assert_eq!(origin, range(expression), "{case} at {i}");
                    let View::Arcanum(value) = outcome.unwrap() else {
                        panic!("{case} at {i}")
                    };
                    for &(prior, id) in &seen {
                        assert_eq!(label == prior, value.identity() == id, "{case} at {i}");
                    }
                    seen.push((label, value.identity()));
                },
                Expected::Failure(path) => {
                    assert_eq!(origin, range(path[0]), "{case} at {i}");
                    let error = outcome.unwrap_err();
                    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
                    assert_eq!(error.diagnostics()[0].range, range("1 / 0"));
                    let calls: Vec<_> = error
                        .context()
                        .map(|frame| &source[frame.note().range.clone()])
                        .collect();
                    assert_eq!(calls, path, "{case} at {i}");
                },
            }
        }
    }
}

#[test]
fn closures_preserve_sharing_origins_and_failure_paths_in_any_observation_order() {
    use Expected::{Failure, Token};
    // Labels predict which construction each call returns. Only their
    // equality matters, never the runtime's allocation order.
    let members = [
        ("x", ['x', 'x']),
        ("y", ['a', 'b']),
        ("outer", ['o', 'o']),
        ("decipher (arcanum x)", ['x', 'x']),
        ("(y where { y = x })", ['x', 'x']),
        ("(|x| x)(y)", ['a', 'b']),
    ];
    for (first, [a0, b0]) in members {
        for (second, [a1, b1]) in members {
            let source = format!(
                "[a[0], b[1], b[0], a[1], outer, if true then outer else null,
                  read(a[0]), read(b[1]), bad] where {{
                    outer = arcanum bad, read = |v| decipher v,
                    make = (|x| |y| [{first}, {second}])(arcanum bad),
                    a = make(arcanum bad), b = make(arcanum bad),
                    bad = fail(), fail = || 1 / 0,
                }}"
            );
            let expected = [
                Token("a[0]", a0),
                Token("b[1]", b1),
                Token("b[0]", b0),
                Token("a[1]", a1),
                Token("arcanum bad", 'o'),
                Token("if true then outer else null", 'o'),
                Failure(&["read(a[0])", "fail()"]),
                Failure(&["read(b[1])", "fail()"]),
                Failure(&["fail()"]),
            ];
            for start in 0..expected.len() {
                for policy in [
                    CollectionPolicy::Automatic,
                    CollectionPolicy::Disabled,
                    CollectionPolicy::Stress,
                ] {
                    observe_members(&source, &expected, start, policy);
                }
            }
        }
    }
}
