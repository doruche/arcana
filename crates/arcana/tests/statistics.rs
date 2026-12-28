use arcana::{View, evaluate};

#[test]
fn snapshots_do_not_demand_values_and_count_work_across_observations() {
    let mut eval = evaluate("{ ok: true, later: go(0) } where { go = |n| go(n + 1) }").unwrap();
    let initial = eval.statistics();
    assert_eq!(initial.steps, 0);
    assert_eq!(initial.cells_allocated, 1);
    assert_eq!(eval.statistics(), initial);
    let View::Record(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let before = eval.statistics();
    assert!(before.steps > 0 && before.peak_stack_depth > 0);
    let mut budget = 500;
    assert!(
        eval.observe_with_budget(root.get("later").unwrap(), &mut budget)
            .unwrap()
            .is_none()
    );
    let after = eval.statistics();
    assert_eq!(after.steps - before.steps, 500);
    assert!(after.env_nodes_allocated > before.env_nodes_allocated);
    assert!(after.cells_allocated > before.cells_allocated);
    assert_eq!(after.generators_allocated, 0);
    assert!(matches!(
        eval.observe(root.get("ok").unwrap()),
        Ok(View::Boolean(true))
    ));
    assert!(eval.statistics().steps > after.steps);
}

#[test]
fn the_last_transition_before_cancellation_counts_toward_stack_depth() {
    let mut eval = evaluate("true").unwrap();
    let mut steps = 1;
    assert!(
        eval.observe_with_budget(eval.root(), &mut steps)
            .unwrap()
            .is_none()
    );
    assert_eq!(eval.statistics().steps, 1);
    assert_eq!(eval.statistics().peak_stack_depth, 1);
}
