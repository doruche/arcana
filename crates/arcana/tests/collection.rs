//! Storage regressions use heap counts rather than wall time. For retention,
//! bound peak and live slots without requiring one allocation per iteration.

use arcana::{CollectionPolicy, Evaluation, HeapSize, View, evaluate, evaluate_with};
use arcana_project::Projects;

fn check_accounting(eval: &Evaluation) {
    let stats = eval.statistics();
    assert_eq!(
        stats.objects_reclaimed + stats.heap.total() as u64,
        stats.cells_allocated + stats.env_nodes_allocated + stats.generators_allocated
    );
    assert!(stats.env_nodes_allocated <= stats.env_node_requests);
    assert!(stats.heap.total() <= stats.peak_objects);
}

#[test]
fn tail_recursion_collects_during_one_demand_with_bounded_occupancy() {
    let mut eval =
        evaluate("go(100000) where { go = |i| if i == 0 then true else go(i - 1) }").unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
    let stats = eval.statistics();
    assert!(stats.collections > 1);
    assert!(stats.objects_reclaimed > 0);
    assert!(stats.peak_objects < 20_000, "{stats:?}");
    check_accounting(&eval);
    eval.collect_garbage();
    assert_eq!(
        eval.statistics().heap,
        HeapSize {
            cells: 1,
            env_nodes: 0,
            generators: 0
        }
    );
    check_accounting(&eval);
}

#[test]
fn interrupts_can_be_retried_without_retaining_abandoned_activations() {
    let mut eval = evaluate(
        "{ x: go(0), y: 42 } where {
        go = |i| if i < 0 then null else go(i + 1),
    }",
    )
    .unwrap();
    let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let x = fields.get("x").unwrap();
    let mut footprint = None;
    for _ in 0..20 {
        let mut steps = 50_000;
        assert!(eval.observe_with_budget(x, &mut steps).unwrap().is_none());
        assert_eq!(steps, 0);
        eval.collect_garbage();
        let stats = eval.statistics();
        assert_eq!(*footprint.get_or_insert(stats.heap), stats.heap);
        assert!(stats.peak_objects < 20_000);
        check_accounting(&eval);
    }
    let View::Number(n) = eval.observe(fields.get("y").unwrap()).unwrap() else {
        panic!()
    };
    assert_eq!(n.as_i64(), Some(42));
}

#[test]
fn explicit_collection_discards_unreachable_cycles_and_preserves_failures() {
    let mut eval = evaluate_with(
        r#"{ ok: xs[0] == xs[0], bad: xs[1] } where {
            xs = <core/list.arc>.generate(2, |i| if i == 0 then arcanum xs else 1 / 0),
        }"#,
        ".",
        Projects::default(),
    )
    .unwrap();
    eval.set_collection_policy(CollectionPolicy::Disabled);
    let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let bad = fields.get("bad").unwrap();
    let error = eval.observe(bad).unwrap_err();
    eval.collect_garbage();
    assert_eq!(eval.statistics().heap.generators, 1);
    assert!(matches!(
        eval.observe(fields.get("ok").unwrap()),
        Ok(View::Boolean(true))
    ));
    assert_eq!(eval.statistics().collections, 1);
    eval.collect_garbage();
    let swept = eval.statistics();
    assert_eq!(swept.heap.generators, 0);
    assert_eq!(swept.collections, 2);
    assert!(swept.objects_reclaimed > 0);
    assert_eq!(
        format!("{:#}", eval.observe(bad).unwrap_err()),
        format!("{error:#}")
    );
    eval.collect_garbage();
    assert_eq!(eval.statistics().heap, swept.heap);
    check_accounting(&eval);
}

#[test]
fn stress_and_disabled_modes_preserve_control_costs_and_can_switch_back() {
    let source = "{ first: go(5), second: go(10000) } where {
        go = |i| if i == 0 then 1 else go(i-1),
    }";
    let mut reference = None;
    for policy in [CollectionPolicy::Disabled, CollectionPolicy::Stress] {
        let mut eval = evaluate(source).unwrap();
        eval.set_collection_policy(policy);
        let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let first = fields.get("first").unwrap();
        assert!(matches!(eval.observe(first), Ok(View::Number(n)) if n.as_i64() == Some(1)));
        let before = eval.statistics();
        let cost = (
            before.steps,
            before.peak_stack_depth,
            before.cells_allocated,
            before.env_node_requests,
        );
        assert_eq!(*reference.get_or_insert(cost), cost);
        assert_eq!(
            before.collections,
            if policy == CollectionPolicy::Stress {
                before.steps
            } else {
                0
            }
        );
        eval.set_collection_policy(CollectionPolicy::Automatic);
        let second = fields.get("second").unwrap();
        assert!(matches!(eval.observe(second), Ok(View::Number(_))));
        let after = eval.statistics();
        assert!(after.collections > before.collections);
        assert!(after.collections - before.collections < 100);
        check_accounting(&eval);
    }
}

#[test]
fn evicting_shared_bindings_does_not_change_the_observation_budget() {
    // The first call's parameter map can die before the second call
    // prepares exactly the same bindings. Neither call needs b.
    let run = |policy| {
        let mut eval =
            evaluate("f(a,b) == f(a,b) where { f = |x,y| x, a = true, b = 1/0 }").unwrap();
        eval.set_collection_policy(policy);
        let mut remaining = usize::MAX;
        assert!(matches!(
            eval.observe_with_budget(eval.root(), &mut remaining),
            Ok(Some(View::Boolean(true)))
        ));
        check_accounting(&eval);
        (remaining, eval.statistics())
    };
    let (left, shared) = run(CollectionPolicy::Disabled);
    let (right, swept) = run(CollectionPolicy::Stress);
    assert!(shared.env_nodes_allocated < swept.env_nodes_allocated);
    assert_eq!(shared.env_node_requests, swept.env_node_requests);
    assert_eq!(shared.cells_allocated, swept.cells_allocated);
    assert_eq!(shared.steps, swept.steps);
    assert_eq!(left, right);
}

#[test]
fn large_unicode_buffers_trigger_collection_even_with_few_slots() {
    let source = format!(
        r#"go(64) where {{
            go = |i| if i == 0 then true
                else if s.length(text) == 65536 then go(i - 1) else false,
            s = <core/string.arc>,
            text = "{}",
        }}"#,
        "a".repeat(65536)
    );
    let mut eval = evaluate_with(source, ".", Projects::default()).unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
    let stats = eval.statistics();
    assert_eq!(stats.generators_allocated, 64);
    assert!(stats.cells_allocated < 1024);
    assert!(stats.collections > 1, "{stats:?}");
    assert_eq!(stats.heap.generators, 0);
    check_accounting(&eval);
}

#[test]
fn a_generated_length_alone_creates_no_buffer_pressure() {
    let mut eval = evaluate_with(
        format!("<core/list.arc>.generate({}, 1 / 0)", usize::MAX),
        ".",
        Projects::default(),
    )
    .unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::List(xs)) if xs.len() == usize::MAX));
    assert_eq!(eval.statistics().collections, 0);
    eval.collect_garbage();
    assert_eq!(eval.statistics().heap.generators, 1);
    check_accounting(&eval);
}

#[test]
fn closed_results_release_a_large_consumed_argument() {
    // The argument is forced before returning. In each case nothing in the
    // result should keep the generated range or its memoized elements.
    for result in [
        "|| 1",
        "|| if true then 1 else xs",
        "[if false then xs else 1]",
        "[1, 2, 3]",
        "arcanum (2 + 3)",
        "(|x| || x)(1)",
        "(|| x where { x = 1 })",
        "(x where { x = || 1 })",
    ] {
        let source =
            format!("(|xs| if xs == xs then {result} else null)(<core/list.arc>.range(0, 2000))");
        let mut eval = evaluate_with(source, ".", Projects::default()).unwrap();
        let view = eval.observe(eval.root()).unwrap();
        assert!(!matches!(view, View::Null));
        eval.collect_garbage();
        let stats = eval.statistics();
        assert!(stats.generators_allocated > 0, "{result}: {stats:?}");
        assert_eq!(stats.heap.generators, 0, "{result}: {stats:?}");
        assert!(stats.heap.cells < 100, "{result}: {stats:?}");
        check_accounting(&eval);
    }
}

#[test]
fn a_pending_right_operand_releases_unused_bindings() {
    for expression in ["add(go(i-1), one)", "go(i-1) + 1"] {
        let mut eval = evaluate(format!(
            "go(20000) where {{
                add = |a, b| a + b,
                go = |i| if i == 0 then 0 else {expression},
                one = 1,
            }}"
        ))
        .unwrap();
        assert!(
            matches!(eval.observe(eval.root()), Ok(View::Number(n)) if n.as_i64() == Some(20_000))
        );
        let stats = eval.statistics();
        assert!(stats.peak_stack_depth >= 20_000);
        assert!(stats.peak_objects < 15_000, "{expression}: {stats:?}");
        check_accounting(&eval);
    }
}

#[test]
fn a_pending_write_does_not_pin_an_unshared_argument() {
    let mut eval = evaluate(
        "go(20000) where {
            go = |i| if i == 0 then true else take(go(i-1)),
            take = |arg| arg,
        }",
    )
    .unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
    let stats = eval.statistics();
    assert!(stats.objects_reclaimed > 0);
    assert!(stats.peak_objects < 10_000, "{stats:?}");
    check_accounting(&eval);
}

#[test]
fn dynamically_normalized_names_contribute_to_buffer_pressure() {
    let source = format!(
        r#"go(40) where {{
            go = |i| if i == 0 then true
                else if r.has(r.from_entries([entry]), "other") then false
                else go(i-1),
            r = <core/record.arc>,
            entry = {{ name: "{}e\u{{301}}", value: 1/0 }},
        }}"#,
        "a".repeat(32768)
    );
    let mut eval = evaluate_with(source, ".", Projects::default()).unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
    let stats = eval.statistics();
    assert!(stats.cells_allocated < 1024);
    assert!(stats.collections > 1, "{stats:?}");
    check_accounting(&eval);
}

#[test]
fn unary_calls_share_a_wide_closure_even_after_an_interruption() {
    // Leave every payload suspended. Each keeps the same 255 outer
    // bindings and one fresh index. Grow the groups from the inside out.
    let mut groups = String::new();
    let mut names = String::new();
    for level in 0..8 {
        groups.push_str(" where {");
        for i in (1 << level)..(2 << level) {
            groups.push_str(&format!("x{i} = {i},"));
            names.push_str(&format!(", x{i}"));
        }
        groups.push('}');
    }
    let callback = format!("|i| arcanum [i{names}]");
    // Stop just after binding the second argument. Ordinary calls also
    // enter the application and look up f before demanding the callee.
    for (source, mut budget) in [
        (format!("(|f| [f(0),f(1),f(2)])({callback}){groups}"), 5),
        (
            format!("<core/list.arc>.generate(3, {callback}){groups}"),
            3,
        ),
    ] {
        let mut eval = evaluate_with(source, ".", Projects::default()).unwrap();
        let View::List(xs) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        assert!(matches!(
            eval.observe(xs.get(0).unwrap()),
            Ok(View::Arcanum(_))
        ));
        eval.collect_garbage();
        // At most one node per tree level, even with singleton leaves.
        let check_path = |eval: &Evaluation, before: u64| {
            let requests = eval.statistics().env_node_requests - before;
            assert!((1..=9).contains(&requests), "{requests} requests");
        };
        let before = eval.statistics().env_node_requests;
        assert!(
            eval.observe_with_budget(xs.get(1).unwrap(), &mut budget)
                .unwrap()
                .is_none()
        );
        check_path(&eval, before);
        eval.collect_garbage();
        for i in [1, 2] {
            let before = eval.statistics().env_node_requests;
            assert!(matches!(
                eval.observe(xs.get(i).unwrap()),
                Ok(View::Arcanum(_))
            ));
            check_path(&eval, before);
            eval.collect_garbage();
            check_accounting(&eval);
        }
        for i in (0..3).rev() {
            let View::Arcanum(a) = eval.observe(xs.get(i).unwrap()).unwrap() else {
                panic!()
            };
            let View::List(values) = eval.observe(a.payload()).unwrap() else {
                panic!()
            };
            assert_eq!(values.len(), 256);
            for (position, expected) in [(0, i), (1, 1), (255, 255)] {
                let value = eval.observe(values.get(position).unwrap()).unwrap();
                assert!(matches!(value, View::Number(n) if n.as_i64() == Some(expected as i64)));
            }
        }
    }
}

#[test]
fn aliases_charge_for_distinct_blocks_and_reuse_unchanged_blocks() {
    // The aliases agree within each call. Only i changes across calls.
    let names: String = (0..1024).map(|i| format!(", p{i}")).collect();
    let run = |arg: &str| {
        let source = format!(
            "go(300) where {{
                go = |i| if i == 0 then true else next(i-1{}),
                next = |i{names}| go(i),
                x = 1/0,
            }}",
            arg.repeat(1024)
        );
        let mut eval = evaluate(source).unwrap();
        assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
        let stats = eval.statistics();
        assert!(stats.cells_allocated < 1024);
        check_accounting(&eval);
        stats
    };
    let stable = run(", x");
    let changing = run(", i");
    assert!(changing.collections > 1, "{changing:?}");
    assert!(stable.env_nodes_allocated < changing.env_nodes_allocated);
}

#[test]
fn capturing_some_bindings_does_not_retain_the_previous_argument_chain() {
    for result in ["|| i", "[i + 1]", "|| i + k", "[i + k]"] {
        let mut eval = evaluate(format!(
            "go(20000, null) where {{
                go = |i, previous| if i == 0 then previous else go(i - 1, {result}),
                k = 1,
            }}"
        ))
        .unwrap();
        let view = eval.observe(eval.root()).unwrap();
        eval.collect_garbage();
        let stats = eval.statistics();
        assert!(stats.heap.total() < 10, "{result}: {stats:?}");
        assert!(stats.peak_objects < 10000, "{result}: {stats:?}");
        check_accounting(&eval);
        match view {
            View::Function => assert!(result.starts_with("||")),
            View::List(xs) => assert!(matches!(
                eval.observe(xs.get(0).unwrap()), Ok(View::Number(n)) if n.as_i64() == Some(2)
            )),
            other => panic!("unexpected result {other:?}"),
        }
    }
}

#[test]
fn waiting_for_a_condition_or_callee_releases_a_consumed_local_list() {
    for (pending, done) in [
        ("if go(i-1) then true else false", "true"),
        ("go(i-1)()", "|| done"),
        ("go(i-1)(k)", "|x| if x == 1 then done else null"),
    ] {
        // Demand all members before recursing. Keeping xs while waiting for
        // the first input would retain at least 64 * 256 element cells.
        let source = format!(
            "go(64) where {{
                go = |i| if i == 0 then done else
                    (if xs == xs then {pending} else null
                        where {{ xs = <core/list.arc>.range(0, 256) }}),
                done = {done}, k = 1,
            }}"
        );
        let mut eval = evaluate_with(source, ".", Projects::default()).unwrap();
        let result = eval.observe(eval.root()).unwrap();
        match result {
            View::Function => assert_ne!(done, "true"),
            View::Boolean(true) => assert_eq!(done, "true"),
            other => panic!("unexpected result {other:?}"),
        }
        eval.collect_garbage();
        let stats = eval.statistics();
        assert!(stats.peak_stack_depth >= 64);
        assert!(stats.generators_allocated > 0, "{pending}: {stats:?}");
        assert!(stats.peak_objects < 10_000, "{pending}: {stats:?}");
        assert_eq!(stats.heap.generators, 0);
        check_accounting(&eval);
    }
}

#[test]
fn entering_nested_bodies_drops_bindings_used_only_by_definitions() {
    // Unused cycles can span multiple scopes. Only x is needed once
    // the definitions have been connected.
    for group in [
        " where { a = [b, x], b = a }",
        " where { a = [b, x] } where { b = c, c = b }",
    ] {
        let source = format!("x{} where {{ x = 42 }}", group.repeat(10_000));
        let mut eval = evaluate(source).unwrap();
        assert!(matches!(eval.observe(eval.root()), Ok(View::Number(n)) if n.as_i64() == Some(42)));
        eval.collect_garbage();
        let stats = eval.statistics();
        assert!(stats.peak_objects < 10_000, "{group}: {stats:?}");
        assert_eq!(stats.heap.total(), 1);
        check_accounting(&eval);
    }
}
