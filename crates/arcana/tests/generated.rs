//! Independent expectations for families of recursive and generative programs.

use std::fmt::Write;

use arcana::{ErrorKind, View, evaluate};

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

#[test]
fn captured_arguments_and_call_arguments_share_by_origin_in_any_observation_order() {
    // The two labels predict which construction each call returns.
    // Only their equality matters, never the runtime's allocation order.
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
                "[a[0], b[1], b[0], a[1], outer] where {{
                    make = (|x| |y| [{first}, {second}])(arcanum bad),
                    a = make(arcanum bad), b = make(arcanum bad),
                    outer = arcanum bad, bad = 1 / 0,
                }}"
            );
            let labels = [a0, b1, b0, a1, 'o'];
            for start in 0..labels.len() {
                let mut eval = evaluate(&source).unwrap();
                let View::List(list) = eval.observe(eval.root()).unwrap() else {
                    panic!("{source}")
                };
                let order = (start..labels.len()).chain(0..start);
                let mut seen = Vec::new();
                for i in order.clone().chain(order.rev()) {
                    let View::Arcanum(value) = eval.observe(list.get(i).unwrap()).unwrap() else {
                        panic!("{source}")
                    };
                    for &(label, id) in &seen {
                        assert_eq!(
                            labels[i] == label,
                            value.identity() == id,
                            "{source} at {i}"
                        );
                    }
                    seen.push((labels[i], value.identity()));
                }
            }
        }
    }
}
