//! Run the repository's Arcana cases with the most aggressive collector.
//! A different collection schedule must not change the runner's work.

use arcana::{CollectionPolicy, load_with};
use arcana_project::Projects;
use arcana_test::{Mode, run};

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
        let stats = eval.statistics();
        let paths: Vec<_> = report.entries.into_iter().map(|entry| entry.path).collect();
        let observation = (
            paths,
            stats.steps,
            stats.peak_stack_depth,
            stats.cells_allocated,
            // Collection can evict a shared node between identical requests.
            stats.env_node_requests,
            stats.generators_allocated,
        );
        if let Some(expected) = &baseline {
            assert_eq!(expected, &observation, "{policy:?}");
        } else {
            baseline = Some(observation);
        }
        match policy {
            CollectionPolicy::Disabled => assert_eq!(stats.collections, 0),
            CollectionPolicy::Automatic => assert!(stats.collections > 0),
            CollectionPolicy::Stress => assert_eq!(stats.collections, stats.steps),
        }
    }
}
