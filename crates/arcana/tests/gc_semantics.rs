//! Compare the same observations with no automatic collection and with a
//! collection at each machine boundary. Identity comparisons stay within a run.

use std::collections::HashSet;
use std::fs;

use arcana::CollectionPolicy::{Disabled, Stress};
use arcana::{Arcanum, CollectionPolicy, ErrorKind, Evaluation, Handle, View, evaluate_with, load};
use arcana_project::Projects;
use tempfile::tempdir;

fn entry(source: &str, policy: CollectionPolicy) -> Evaluation {
    let mut eval = evaluate_with(source, ".", Projects::default()).unwrap();
    eval.set_collection_policy(policy);
    eval
}

fn members<const N: usize>(eval: &mut Evaluation, handle: Handle) -> [Handle; N] {
    let View::List(list) = eval.observe(handle).unwrap() else {
        panic!("expected a list")
    };
    assert_eq!(list.len(), N);
    std::array::from_fn(|i| list.get(i).unwrap())
}

fn token(eval: &mut Evaluation, handle: Handle) -> Arcanum {
    let View::Arcanum(token) = eval.observe(handle).unwrap() else {
        panic!("expected an Arcanum")
    };
    token
}

#[test]
fn temporary_operands_survive_while_only_the_machine_can_reach_them() {
    for source in [
        "(|x| || x)(42)() == 42",
        // The closure reads every parameter out of order. Two positions alias.
        "(|x,y,z| || [z,x,y])(a,a,b)() == [b,a,a] where { a = arcanum 1, b = arcanum 1 }",
        // The caller's environment is needed after the callee or condition returns.
        "(|x| make()(x))(42) == 42 where { make = || |y| y }",
        "(|x| if (|b| b)(true) then x else 0)(42) == 42",
        "(|i| make()[i])(0) == 42 where { make = || [42] }",
        // The left list and captured parameter survive computation of the index.
        "(|x| [|y| x+y])(40)[(|i| i)(0)](2) == 42",
        "decipher <core/list.arc>.generate(1, |i| arcanum (i+42))[0] == 42",
        // A pending operand retains either a handle or an environment.
        "(|x| ((|n| n)(40) + x))(2) == 42",
        "(|x| ((|n| n)(40) + (x + 1)))(1) == 42",
        "(|x| true or x)(1 / 0)",
        // Both a record cursor and a list cursor hold unvisited members.
        "[1, 2] == [1, 2]",
        "{ x: [1, 2], y: 3 } == { y: 3, x: [1, 2] }",
        "make(42) == make(42) where {
            make = |n| (r where { r = { back: [r, [n] == [42]], last: n } }),
        }",
        // Native frames retain the next argument, inputs and partial output.
        r#"decipher <core/record.arc>.get(
            <core/record.arc>.from_entries(<core/list.arc>.concat([
                [{ name: "x", value: arcanum 42 }],
                <core/list.arc>.generate(2, |i| {
                    name: <core/string.arc>.from_code_points([97+i]),
                    value: 1/0,
                }),
            ])),
            <core/string.arc>.concat(["", "x"]),
        ) == 42"#,
    ] {
        for policy in [Disabled, Stress] {
            let mut eval = entry(source, policy);
            let result = eval.observe(eval.root());
            assert!(
                matches!(result, Ok(View::Boolean(true))),
                "{source}: {result:?}"
            );
        }
    }
}

#[test]
fn overlapping_captures_keep_each_input_and_share_the_common_one() {
    let source = "(|x,y,z| [[y,x], [z,y]])(arcanum 1, arcanum 2, arcanum 3)";
    for policy in [Disabled, Stress] {
        let mut eval = entry(source, policy);
        let root = eval.root();
        let [left, right] = members(&mut eval, root);
        // Only the two delayed lists retain the arguments. Neither list
        // covers all three, and each reads its inputs in reverse order.
        eval.collect_garbage();
        let [z, y] = members(&mut eval, right);
        let shared = token(&mut eval, y);
        eval.collect_garbage();
        let [again, x] = members(&mut eval, left);
        assert_eq!(token(&mut eval, again).identity(), shared.identity());
        for (item, expected) in [(x, 1), (y, 2), (z, 3)] {
            let payload = token(&mut eval, item).payload();
            assert!(
                matches!(eval.observe(payload), Ok(View::Number(n)) if n.as_i64() == Some(expected))
            );
        }
    }
}

#[test]
fn calls_with_the_same_captures_delay_fresh_arguments_and_forward_existing_ones() {
    let source = "[shared, xs, xs[0](), xs[1](), xs[0]()] where {
        shared = arcanum null,
        xs = <core/list.arc>.generate(2, |i| || send(shared, arcanum [i, shared])),
        send = |x,y| [y,x,y],
    }";
    for policy in [Disabled, Stress] {
        let mut eval = entry(source, policy);
        let root = eval.root();
        let [shared, xs, first, second, again] = members(&mut eval, root);
        let expected = token(&mut eval, shared).identity();
        let functions = members::<2>(&mut eval, xs);
        for function in functions {
            assert!(matches!(eval.observe(function), Ok(View::Function)));
        }
        eval.collect_garbage();

        // Keep all three arguments suspended together, then read them
        // backwards. Two share both the template and its captured cells.
        let pending = [(first, 0), (second, 1), (again, 0)]
            .map(|(call, i)| (members::<3>(&mut eval, call), i));
        eval.collect_garbage();
        let mut issued = HashSet::new();
        for ([fresh, forwarded, alias], i) in pending.into_iter().rev() {
            assert_eq!(
                &source[eval.origin(fresh).unwrap().range()],
                "arcanum [i, shared]"
            );
            let ticket = token(&mut eval, fresh);
            assert!(issued.insert(ticket.identity()));
            eval.collect_garbage();
            assert_eq!(token(&mut eval, alias).identity(), ticket.identity());
            let [index, captured] = members(&mut eval, ticket.payload());
            for original in [forwarded, captured] {
                assert_eq!(token(&mut eval, original).identity(), expected);
            }
            assert_eq!(
                eval.origin(index).unwrap().range(),
                eval.origin(functions[i]).unwrap().range()
            );
            assert!(
                matches!(eval.observe(index), Ok(View::Number(n)) if n.as_i64() == Some(i as i64))
            );
        }
    }
}

#[test]
fn completed_calls_release_private_inputs_before_the_shared_input() {
    let live = |eval: &mut Evaluation| {
        eval.collect_garbage();
        eval.statistics().heap.generators
    };
    for fail_first in [false, true] {
        // Use a single generated list to track one of the four inputs.
        // Only the two delayed calls can keep it alive after the guard.
        for (tracked, expected) in [
            (40, [1, usize::from(fail_first), 0, 0]), // a belongs to left
            (2, [1, 1, 1, 0]),                        // b survives in the returned member
            (0, [1, usize::from(!fail_first), 0, 0]), // c belongs to right
            (9, [0; 4]),                              // d belongs to the guard
        ] {
            let [a, b, c, d] = [40, 2, 0, 9].map(|n| {
                if n == tracked {
                    format!("<core/list.arc>.generate(1, |i| {n})")
                } else {
                    format!("[{n}]")
                }
            });
            let source = format!(
                "if a != null and b != null and c != null and d != null
                     and left != null and right != null
                 then [left(), right()] else null where {{
                    a = {a}, b = {b}, c = {c}, d = {d},
                    left = || if a[0] == 40 then [40 + b[0]] else null,
                    right = || b[0] / c[0],
                }}"
            );
            let mut eval = entry(&source, Disabled);
            let root = eval.root();
            let [left, right] = members(&mut eval, root);
            assert_eq!(eval.statistics().generators_allocated, 1);
            let initial = live(&mut eval);
            let fail = |eval: &mut Evaluation| {
                let error = eval.observe(right).unwrap_err();
                assert_eq!(error.kind(), ErrorKind::DivisionByZero);
            };
            let (one, [answer]) = if fail_first {
                fail(&mut eval);
                (live(&mut eval), members(&mut eval, left))
            } else {
                let answer = members(&mut eval, left);
                let one = live(&mut eval);
                fail(&mut eval);
                (one, answer)
            };
            let both = live(&mut eval);
            assert!(matches!(eval.observe(answer), Ok(View::Number(n)) if n.as_i64() == Some(42)));
            let done = live(&mut eval);
            fail(&mut eval);
            assert_eq!(
                [initial, one, both, done],
                expected,
                "tracking {tracked}, failure first {fail_first}"
            );
        }
    }
}

#[test]
fn retained_handles_keep_aliases_origins_and_pending_generators_after_views_drop() {
    let mut eval = entry(
        r#"<core/list.arc>.concat([
            xs, [arcanum 2], xs, <core/record.arc>.entries({ a: arcanum 5 }),
            <core/string.arc>.to_code_points("猫"),
        ]) where {
            xs = (|a| <core/list.arc>.generate(2, |i| arcanum [a,i]))(arcanum 1),
        }"#,
        Stress,
    );
    let root = eval.root();
    let [xs0, _, stored, alias, xs1, entry, point] = members(&mut eval, root);
    let origin = eval.origin(xs0).unwrap();
    eval.collect_garbage();
    let first = token(&mut eval, xs0);
    let [captured, _] = members(&mut eval, first.payload());
    eval.collect_garbage();
    let other = token(&mut eval, xs1);
    let [again, _] = members(&mut eval, other.payload());
    assert_ne!(first.identity(), other.identity());
    assert_eq!(token(&mut eval, alias).identity(), first.identity());
    assert_eq!(eval.origin(alias).unwrap().range(), origin.range());
    assert_eq!(
        token(&mut eval, captured).identity(),
        token(&mut eval, again).identity()
    );

    let View::Record(item) = eval.observe(entry).unwrap() else {
        panic!()
    };
    let value = item.get("value").unwrap();
    let id = item.id();
    drop(item);
    eval.collect_garbage();
    assert!(matches!(eval.observe(entry), Ok(View::Record(r)) if r.id() == id));
    assert!(matches!(eval.observe(point), Ok(View::Number(n)) if n.as_i64() == Some(29483)));
    for (handle, expected) in [(stored, 2), (value, 5)] {
        let payload = token(&mut eval, handle).payload();
        eval.collect_garbage();
        assert!(
            matches!(eval.observe(payload), Ok(View::Number(n)) if n.as_i64() == Some(expected))
        );
    }
}

#[test]
fn cached_unit_roots_keep_identity_and_the_right_failure_suffix() {
    let dir = tempdir().unwrap();
    let at = |name| dir.path().join(name);
    fs::write(at("model"), "{token: arcanum 1, bad: <./bad>}").unwrap();
    fs::write(at("bad"), "1/0").unwrap();
    for path in ["a", "b"] {
        fs::write(at(path), "<./model>.bad").unwrap();
    }
    fs::write(
        at("main"),
        "[<./model>.token, <./a>, <./b>, <./model>.token]",
    )
    .unwrap();
    let mut eval = load(at("main")).unwrap();
    eval.set_collection_policy(Stress);
    let root = eval.root();
    let [first, a, b, last] = members(&mut eval, root);
    let id = token(&mut eval, first).identity();
    for (handle, via) in [(a, "a"), (b, "b"), (a, "a")] {
        eval.collect_garbage();
        let error = eval.observe(handle).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
        assert!(error.path().unwrap().ends_with("bad"));
        let chain: Vec<_> = error
            .context()
            .map(|c| c.path().unwrap().file_name().unwrap().to_str().unwrap())
            .collect();
        assert_eq!(chain, ["main", via, "model"]);
    }
    eval.collect_garbage();
    assert_eq!(token(&mut eval, last).identity(), id);
}

#[test]
fn wide_cross_unit_calls_share_arguments_and_keep_results_distinct() {
    const N: usize = 32;
    let dir = tempdir().unwrap();
    let names = (0..N).map(|i| format!("x{i}")).collect::<Vec<_>>();
    let definitions = (0..N)
        .map(|i| format!("x{i} = arcanum {i}"))
        .collect::<Vec<_>>()
        .join(",");
    let forward = names.join(",");
    let reverse = names.into_iter().rev().collect::<Vec<_>>().join(",");
    // Matching local numbers can refer to different names in each unit.
    // Two calls pass the same cells in order, one passes them in reverse.
    let main = dir.path().join("main");
    fs::write(
        &main,
        format!(
            "[[{forward}], <./f>({forward}), <./f>({reverse}), <./f>({forward})]
             where {{ {definitions} }}"
        ),
    )
    .unwrap();
    fs::write(
        dir.path().join("f"),
        format!("|{reverse}| arcanum [{forward}]"),
    )
    .unwrap();

    for policy in [Disabled, Stress] {
        let mut eval = load(&main).unwrap();
        eval.set_collection_policy(policy);
        let root = eval.root();
        let [original, first, flipped, again] = members(&mut eval, root);
        let [a, b, c] = [first, flipped, again].map(|v| token(&mut eval, v));
        assert_ne!(a.identity(), c.identity());
        eval.collect_garbage();
        let [xs, ys, zs, ws] =
            [original, a.payload(), b.payload(), c.payload()].map(|v| members::<N>(&mut eval, v));
        for i in 0..N {
            let expected = token(&mut eval, xs[i]).identity();
            for item in [ys[N - 1 - i], zs[i], ws[N - 1 - i]] {
                let origin = eval.origin(item).unwrap();
                assert!(origin.path().unwrap().ends_with("main"));
                assert_eq!(origin.range(), eval.origin(xs[i]).unwrap().range());
                assert_eq!(token(&mut eval, item).identity(), expected);
            }
        }
    }
}

#[test]
fn retry_needs_the_original_inputs_even_after_the_continuation_has_used_them() {
    for source in [
        "(|flag| [if flag then 42 else 0, [false]])(true)",
        "(|x| [x + 2, [1]])(40)",
        // After consuming gate, the callee needs a and its callback needs b.
        // The sibling can use b and c independently of the interrupted call.
        "(|gate,a,b,c| [
            (if gate then (|k| k(a)) else (|k| k(c)))(|x| x - b),
            [if c - b == 28 then false else 1 / 0],
        ])(true, 44, 2, 30)",
    ] {
        let mut normal = entry(source, Disabled);
        let root = normal.root();
        let [answer, _] = members(&mut normal, root);
        let mut remaining = usize::MAX;
        normal
            .observe_with_budget(answer, &mut remaining)
            .unwrap()
            .unwrap();
        let cost = usize::MAX - remaining;

        for limit in 0..=cost {
            let mut eval = entry(source, Stress);
            let root = eval.root();
            let [answer, sibling] = members(&mut eval, root);
            let mut budget = limit;
            let attempt = eval.observe_with_budget(answer, &mut budget).unwrap();
            assert_eq!(attempt.is_some(), limit == cost);
            assert_eq!(budget, 0);

            // After the branch or addition has read its first input,
            // only the restartable task may still need that cell.
            // Let another observation reuse any prematurely freed slot.
            eval.collect_garbage();
            eval.set_collection_policy(Disabled);
            let [other] = members(&mut eval, sibling);
            eval.observe(other).unwrap();
            eval.collect_garbage();
            assert!(
                matches!(eval.observe(answer), Ok(View::Number(n)) if n.as_i64() == Some(42)),
                "{source}, budget {limit}"
            );
        }
    }
}

#[test]
fn interrupting_each_transition_preserves_a_shared_generated_element_on_retry() {
    let source = r#"xs where { xs = <core/list.arc>.generate(2, |i|
        if i == 0 then arcanum 0 else <core/record.arc>.get(
            <core/record.arc>.from_entries([{name: "token", value: xs[0]}]),
            "token",
        )
    ) }"#;
    let mut normal = entry(source, Disabled);
    let root = normal.root();
    let [_, second] = members(&mut normal, root);
    let mut remaining = usize::MAX;
    assert!(
        normal
            .observe_with_budget(second, &mut remaining)
            .unwrap()
            .is_some()
    );
    let cost = usize::MAX - remaining;
    for limit in 0..=cost {
        let mut eval = entry(source, Stress);
        let root = eval.root();
        let [first, second] = members(&mut eval, root);
        let mut steps = limit;
        let attempt = eval.observe_with_budget(second, &mut steps).unwrap();
        assert_eq!(steps, 0);
        assert_eq!(attempt.is_some(), limit == cost);
        eval.collect_garbage();
        let initial = token(&mut eval, first).identity();
        assert_eq!(token(&mut eval, second).identity(), initial);
        if let Some(view) = attempt {
            assert!(matches!(view, View::Arcanum(a) if a.identity() == initial));
        }
    }
}

#[test]
fn failures_in_recursive_generated_comparisons_keep_their_local_context() {
    let source = "xs where {
        xs = <core/list.arc>.generate(3, |i|
            if i == 0 then xs[0]
            else if i == 1 then [{ next: xs[0] }] == [{ next: 0 }]
            else true),
    }";
    for policy in [Disabled, Stress] {
        let mut eval = entry(source, policy);
        let root = eval.root();
        let [cycle, comparison, ok] = members(&mut eval, root);
        let failure = eval.observe(comparison).unwrap_err();
        assert_eq!(failure.kind(), ErrorKind::CyclicDemand);
        assert!(
            failure
                .context()
                .any(|c| c.note().message == "while comparing [0].next")
        );
        eval.collect_garbage();
        let direct = eval.observe(cycle).unwrap_err();
        assert_eq!(direct.kind(), ErrorKind::CyclicDemand);
        assert!(
            !direct
                .context()
                .any(|c| c.note().message.starts_with("while comparing"))
        );
        assert!(matches!(eval.observe(ok), Ok(View::Boolean(true))));
        let again = eval.observe(comparison).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{again:#}"));
    }
}

#[test]
fn a_doubled_generated_list_is_traced_by_storage_instead_of_logical_length() {
    let depth = usize::BITS / 2;
    let width = (1usize << depth) - 1;
    let source = format!(
        "double({depth}) where {{
        list = <core/list.arc>,
        double = |n| if n == 0 then list.generate({width}, |i| arcanum i)
            else (list.concat([xs, xs]) where {{ xs = double(n-1) }}),
    }}"
    );
    // Build without automatic collection, then retain only two indices
    // that reach the same unmaterialized element through different branches.
    let mut eval = entry(&source, Disabled);
    let View::List(list) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    assert_eq!(list.len(), width << depth);
    let first = list.get(width - 1).unwrap();
    let last = list.iter().next_back().unwrap();
    drop(list);
    eval.set_collection_policy(Stress);
    eval.collect_garbage();
    let id = token(&mut eval, last).identity();
    eval.collect_garbage();
    assert_eq!(token(&mut eval, first).identity(), id);
}

#[test]
fn discarded_update_targets_leave_their_error_context_on_the_stack() {
    let source = "(|x| x)(outer()) where {
        outer = || (|x| x)(if true then middle() else 0),
        middle = || (|x| x)(inner()),
        inner = || 1 / 0,
    }";
    for policy in [Disabled, Stress] {
        let mut eval = entry(source, policy);
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
        let calls: Vec<_> = error
            .context()
            .map(|frame| &source[frame.note().range.clone()])
            .collect();
        // The delayed conditional owns the middle update. Its selected
        // call has no separate sharing boundary or local call note.
        assert_eq!(calls, ["outer()", "inner()"]);
    }
}

#[test]
fn a_retired_update_cannot_cancel_or_overwrite_the_next_slot_user() {
    // Once 'arg' is demanded, only its pending update knows the argument
    // slot. The newly allocated payload can reuse that slot under stress.
    let source = "(|arg| arg)(arcanum 42)";
    let mut normal = entry(source, Disabled);
    let root = normal.root();
    token(&mut normal, root);
    let cost = normal.statistics().steps as usize;
    for mut remaining in 0..=cost {
        let mut eval = entry(source, Stress);
        let root = eval.root();
        let _ = eval.observe_with_budget(root, &mut remaining).unwrap();
        eval.collect_garbage();
        let result = token(&mut eval, root);
        assert!(
            matches!(eval.observe(result.payload()), Ok(View::Number(n)) if n.as_i64() == Some(42))
        );
        assert_eq!(result.identity(), token(&mut eval, root).identity());
    }
}

#[test]
fn a_single_capture_survives_new_scopes_and_recursive_aliases() {
    // A closure that needs one outer cell can introduce more bindings
    // later. The names of nested parameters may shadow other captures.
    let source = "[
        (|outer, skip| |x,y| [x, y, outer, outer])(42, 1/0)(1, 2) == [1, 2, 42, 42],
        (|x| |y| |x| x + y)(1/0)(40)(2) == 42,
        (|x| (f(2) where { f = |i| if i == 0 then a else f(i-1), a = b, b = x }))(42) == 42,
        (|x,y| (|| z where { z = x + y }))(10,32)() == 42,
        a == b and not (a == c),
    ] where { a = b, b = arcanum a, c = arcanum a }";
    for policy in [Disabled, Stress] {
        let mut eval = entry(source, policy);
        let root = eval.root();
        for item in members::<5>(&mut eval, root) {
            eval.collect_garbage();
            assert!(matches!(eval.observe(item), Ok(View::Boolean(true))));
        }
    }
}
