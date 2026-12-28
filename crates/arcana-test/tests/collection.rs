//! Run the repository's Arcana cases with the most aggressive collector.
//! A different collection schedule must not change the runner's work.

use arcana::{CollectionPolicy, load_with};
use arcana_project::Projects;
use arcana_test::{Mode, Outcome, run};

#[test]
#[cfg_attr(debug_assertions, ignore = "full stress run in the release profile")]
fn the_workspace_suite_has_identical_observations_under_every_policy() {
    let suite = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/main.arc");
    let mut baseline = None;
    for policy in [
        CollectionPolicy::Disabled,
        CollectionPolicy::Automatic,
        CollectionPolicy::Stress,
    ] {
        let mut eval = load_with(suite, Projects::default()).unwrap();
        eval.set_collection_policy(policy);
        let report = run(&mut eval, Mode::Run, None);
        assert!(report.is_success(), "{policy:?}: {report:#?}");
        let cases: Vec<_> = report
            .entries
            .into_iter()
            .map(|entry| {
                assert!(matches!(entry.outcome, Outcome::Passed), "{entry:?}");
                (
                    entry.path,
                    entry.origin.path().unwrap().to_owned(),
                    entry.origin.range(),
                )
            })
            .collect();

        // Compare costs only between collection policies on this build.
        let stats = eval.statistics();
        let cost = (
            stats.steps,
            stats.peak_stack_depth,
            stats.cells_allocated,
            // Collection can evict a shared node between identical requests.
            stats.env_node_requests,
            stats.generators_allocated,
        );
        if let Some((expected_cases, expected_cost)) = &baseline {
            assert_eq!(expected_cases, &cases, "{policy:?}");
            assert_eq!(expected_cost, &cost, "{policy:?}");
        } else {
            baseline = Some((cases, cost));
        }
        match policy {
            CollectionPolicy::Disabled => assert_eq!(stats.collections, 0),
            CollectionPolicy::Automatic => assert!(stats.collections > 0),
            CollectionPolicy::Stress => assert_eq!(stats.collections, stats.steps),
        }
    }
}
