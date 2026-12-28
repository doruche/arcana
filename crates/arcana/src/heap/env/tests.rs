use std::collections::{BTreeMap, HashSet};

use arcana_computation::{Action, Form};
use arcana_source::SourceText;

use super::*;
use crate::heap::Demand;
use crate::units::{Site, Units};
use crate::value::Data;

fn parameters(count: usize) -> (Site, Box<[Local]>) {
    let names = (0..count).map(|i| format!("x{i}")).collect::<Vec<_>>();
    let mut units = Units::default();
    let id = units
        .memory(SourceText::new(format!("|{}| null", names.join(","))))
        .unwrap();
    let root = units[id].root();
    let site = Site {
        unit: id,
        id: root.origin,
    };
    let Action::Return(Form::Function(lambda)) = &units[id][root.code].action else {
        panic!()
    };
    (site, lambda.parameters.clone())
}

#[test]
fn extensions_and_projections_agree_with_a_plain_map() {
    fn check(heap: &Heap, env: Env, model: &BTreeMap<Local, CellId>) {
        assert_eq!(heap.count(env), model.len());
        for (&name, &cell) in model {
            assert!(heap.binding(env, name) == cell, "wrong cell for {name:?}");
        }
    }

    let (site, names) = parameters(257);
    // Keep all, interleaved subsets, a single name or no names. Extend
    // the surviving map after each collection, including across holes.
    for (skip, stride) in [(0, 1), (0, 2), (1, 3), (0, names.len()), (names.len(), 1)] {
        let mut heap = Heap::new();
        let mut env = Env::default();
        let mut model = BTreeMap::new();
        for group in names.chunks(19) {
            // Distinct names may alias a cell. Equal values alone must
            // never make two independently allocated cells aliases.
            let shared = heap.ready(site, Data::Null);
            let bindings: Vec<_> = group
                .iter()
                .enumerate()
                .map(|(i, &name)| {
                    let cell = if i % 3 == 0 {
                        shared
                    } else {
                        heap.ready(site, Data::Null)
                    };
                    (name, cell)
                })
                .collect();
            let extended = heap.extend(env, &bindings);
            check(&heap, env, &model);
            model.extend(bindings);

            let keep = model.iter().rev().skip(skip).step_by(stride);
            env = heap.project(extended, keep.clone().map(|(&name, _)| name));
            check(&heap, extended, &model);
            model = keep.map(|(&name, &cell)| (name, cell)).collect();
            heap.collect(|marker| {
                env.trace(marker);
                std::iter::empty()
            });
            check(&heap, env, &model);
            let live: HashSet<_> = model.values().copied().collect();
            assert_eq!(heap.statistics().heap.cells, live.len());
            for cell in live {
                assert!(matches!(
                    heap.demand(heap.handle(cell)),
                    Demand::Ready(Ok(Data::Null))
                ));
            }
        }
    }
}

#[test]
fn a_full_projection_reuses_the_map_without_enumerating_names() {
    let (site, names) = parameters(129);
    let mut heap = Heap::new();
    let bindings: Vec<_> = names
        .iter()
        .map(|&name| (name, heap.ready(site, Data::Null)))
        .collect();
    let env = heap.extend(Env::default(), &bindings);
    let all = names
        .iter()
        .rev()
        .copied()
        .inspect(|_| panic!("read a name"));
    assert!(heap.project(env, all) == env);
}

// The remaining tests depend on the tree layout and its weak indexes.
fn node(heap: &Heap, env: Env) -> &Node {
    let Root::Node(i) = env.0 else { panic!() };
    &heap.environments.nodes[i]
}

#[test]
fn allocation_and_marking_each_charge_shared_leaf_arrays_once() {
    // A large number of node slots alone could trigger a collection.
    // Isolate the byte charge for two new leaves, two hits and one miss.
    let (site, names) = parameters(2 * LEAF_SIZE);
    let mut heap = Heap::new();
    let mut entries: Vec<_> = names
        .iter()
        .map(|&name| (name, heap.ready(site, Data::Null)))
        .collect();
    let other = heap.ready(site, Data::Null);
    let bytes = LEAF_SIZE * size_of::<Binding>();
    let start = heap.remaining.bytes_left();
    let first = heap.extend(Env::default(), &entries);
    assert_eq!(start - heap.remaining.bytes_left(), 2 * bytes);
    assert!(heap.extend(Env::default(), &entries) == first);
    assert_eq!(start - heap.remaining.bytes_left(), 2 * bytes);
    entries[LEAF_SIZE].1 = other;
    let changed = heap.extend(Env::default(), &entries);
    assert!(changed != first);
    assert_eq!(start - heap.remaining.bytes_left(), 3 * bytes);

    heap.collect(|marker| {
        // Account for the minimum allowance as other live storage so
        // the three leaf arrays affect the next interval directly.
        marker.buffer(start);
        first.trace(marker);
        changed.trace(marker);
        std::iter::empty()
    });
    assert_eq!(heap.remaining.bytes_left(), start + 3 * bytes);
}

#[test]
fn dead_nodes_lose_their_keys_even_when_all_their_inputs_survive() {
    let (site, names) = parameters(2 * LEAF_SIZE);
    let mut heap = Heap::new();
    let entries: Vec<_> = names
        .iter()
        .map(|&name| (name, heap.ready(site, Data::Null)))
        .collect();
    let env = heap.extend(Env::default(), &entries);
    let left = heap.project(env, names[..LEAF_SIZE].iter().copied());
    let right = heap.project(env, names[LEAF_SIZE..].iter().copied());
    // Drop the branch and an overlapping leaf. Their children and cells
    // are independently reachable through the two projections.
    heap.extend(Env::default(), &entries[1..=LEAF_SIZE]);
    heap.collect(|marker| {
        left.trace(marker);
        right.trace(marker);
        std::iter::empty()
    });
    assert_eq!(heap.environments.leaves.len(), 2);
    assert!(heap.environments.branches.is_empty());
    assert_eq!(heap.statistics().heap.cells, entries.len());

    // Refill the free slots before asking for the same keys again.
    heap.extend(Env::default(), &entries[..2]);
    heap.extend(Env::default(), &entries[2..4]);
    for bindings in [&entries[..], &entries[1..=LEAF_SIZE]] {
        let rebuilt = heap.extend(Env::default(), bindings);
        assert_eq!(heap.count(rebuilt), bindings.len());
        for &(name, cell) in bindings {
            assert!(heap.binding(rebuilt, name) == cell);
        }
    }
}

#[test]
fn wide_subsets_share_storage_but_only_live_environments_keep_it() {
    let (site, names) = parameters(129);
    let (&parameter, outer) = names.split_last().unwrap();
    let mut heap = Heap::new();
    // Repeat after freeing every slot. No old array should survive reuse.
    for flag in [true, false] {
        let bindings: Vec<_> = outer
            .iter()
            .map(|&name| (name, heap.ready(site, Data::Boolean(flag))))
            .collect();
        let parent = heap.extend(Env::default(), &bindings);
        let [a, b] = [true, false].map(|value| {
            let cell = heap.ready(site, Data::Boolean(value));
            let activation = heap.extend(parent, &[(parameter, cell)]);
            let selected = names.iter().step_by(2).rev().copied();
            let env = heap.project(activation, selected);
            assert!(heap.binding(env, parameter) == cell);
            env
        });
        assert!(heap.binding(a, parameter) != heap.binding(b, parameter));
        let prefix = |env| {
            let NodeKind::Branch { left, .. } = node(&heap, env).kind else {
                panic!()
            };
            left
        };
        assert!(prefix(a) == prefix(b));
        let mut current = prefix(a);
        let weak = loop {
            match &node(&heap, current).kind {
                NodeKind::Branch { left, .. } => current = *left,
                NodeKind::Leaf(entries) => break Arc::downgrade(entries),
            }
        };

        heap.collect(|marker| {
            a.trace(marker);
            b.trace(marker);
            std::iter::empty()
        });
        assert_eq!(heap.statistics().heap.cells, 64 + 2);
        assert_eq!(heap.environments.leaves.len(), 64 / LEAF_SIZE);
        heap.collect(|marker| {
            b.trace(marker);
            std::iter::empty()
        });
        assert_eq!(heap.statistics().heap.cells, 64 + 1);
        for &(name, expected) in bindings.iter().step_by(2) {
            assert!(heap.binding(b, name) == expected);
        }
        heap.collect(|_| std::iter::empty());
        assert_eq!(heap.statistics().heap.total(), 0);
        assert!(heap.environments.leaves.is_empty() && heap.environments.branches.is_empty());
        assert!(weak.upgrade().is_none());
    }
}

#[test]
fn equal_maps_have_the_same_root_across_groupings_and_nested_projections() {
    let (site, names) = parameters(1023);
    for width in [1, 3, 17, 64, 511] {
        let mut heap = Heap::new();
        let all: Vec<_> = names
            .iter()
            .map(|&name| (name, heap.ready(site, Data::Null)))
            .collect();
        let mut env = Env::default();
        for group in all.chunks(width) {
            env = heap.extend(env, group);
        }
        for stride in [1, 2, 5, 31, 512, 1024] {
            let entries: Vec<_> = all.iter().step_by(stride).copied().collect();
            let result = heap.project(env, entries.iter().rev().map(|&(name, _)| name));
            for &(name, cell) in &entries {
                assert!(heap.binding(result, name) == cell);
            }
            let direct = heap.extend(Env::default(), &entries);
            assert!(direct == result);
            check_tree(&heap, result);
            // Restricting the saved subset again must find the same map
            // as selecting those names directly from the original input.
            let fewer = entries.iter().step_by(2).map(|&(local, _)| local);
            let nested = heap.project(result, fewer.clone());
            assert!(nested == heap.project(env, fewer.rev()));
        }
    }
}

fn check_tree(heap: &Heap, env: Env) {
    if let Root::Node(i) = env.0 {
        let node = &heap.environments.nodes[i];
        match &node.kind {
            NodeKind::Leaf(entries) => {
                assert!((2..=LEAF_SIZE).contains(&entries.len()));
                assert_eq!(node.count, entries.len());
                assert_eq!(node.last, entries.last().unwrap().0);
            },
            NodeKind::Branch { left, pivot, right } => {
                assert!(node.count > LEAF_SIZE);
                assert_eq!(heap.count(*left), 1 << (node.count - 1).ilog2());
                assert_eq!(node.count, heap.count(*left) + heap.count(*right));
                assert_eq!(node.last, heap.last(*right));
                assert_eq!(heap.last(*left), *pivot);
                check_tree(heap, *left);
                check_tree(heap, *right);
            },
        }
    }
}

#[test]
fn each_unary_call_extends_only_the_rightmost_path() {
    const LEAVES: usize = 16;
    const WIDTH: usize = LEAVES * LEAF_SIZE;
    let (site, names) = parameters(WIDTH);
    let (&parameter, outer) = names.split_last().unwrap();
    let mut heap = Heap::new();
    let bindings: Vec<_> = outer
        .iter()
        .map(|&name| (name, heap.ready(site, Data::Null)))
        .collect();
    // Groups of size 128, 64, ..., 1 used to merge on every call.
    let mut parent = Env::default();
    let mut rest = bindings.as_slice();
    while !rest.is_empty() {
        let (group, tail) = rest.split_at(rest.len().div_ceil(2));
        parent = heap.extend(parent, group);
        rest = tail;
    }
    assert!(heap.extend(Env::default(), &bindings) == parent);
    let mut calls = Vec::new();
    for _ in 0..64 {
        let argument = heap.ready(site, Data::Null);
        let before = heap.statistics();
        let result = heap.extend(parent, &[(parameter, argument)]);
        let after = heap.statistics();
        // Rebuilding the whole map could find the same live subtrees.
        // Count requests as well as allocations to catch that work.
        let path = 1 + u64::from(LEAVES.ilog2());
        assert_eq!(after.env_node_requests - before.env_node_requests, path);
        assert_eq!(after.env_nodes_allocated - before.env_nodes_allocated, path);
        calls.push((result, argument));
    }
    heap.collect(|marker| {
        for (env, _) in &calls {
            env.trace(marker);
        }
        std::iter::empty()
    });
    assert_eq!(heap.environments.leaves.len(), LEAVES - 1 + calls.len());
    assert_eq!(heap.statistics().heap.cells, outer.len() + calls.len());
    for (env, argument) in calls {
        assert!(heap.binding(env, parameter) == argument);
        for &(local, cell) in &bindings {
            assert!(heap.binding(env, local) == cell);
        }
    }
}

#[test]
fn changing_one_binding_preserves_every_subtree_outside_its_path() {
    const LEAVES: usize = 16;
    const WIDTH: usize = LEAVES * LEAF_SIZE;
    let (site, names) = parameters(WIDTH);
    let mut heap = Heap::new();
    let common = heap.ready(site, Data::Null);
    let mut entries: Vec<_> = names.iter().map(|&name| (name, common)).collect();
    let original = heap.extend(Env::default(), &entries);
    for position in [0, LEAF_SIZE - 1, LEAF_SIZE, WIDTH / 2, WIDTH - 1] {
        let mut rows = vec![original];
        for _ in 0..32 {
            entries[position].1 = heap.ready(site, Data::Null);
            let row = heap.extend(Env::default(), &entries);
            for &(local, cell) in &entries {
                assert!(heap.binding(row, local) == cell);
            }
            rows.push(row);
        }
        entries[position].1 = common;
        heap.collect(|marker| {
            for row in rows {
                row.trace(marker);
            }
            std::iter::empty()
        });
        // Each changed position adds one leaf and one node at each split.
        assert_eq!(heap.environments.leaves.len(), LEAVES + 32);
        assert_eq!(
            heap.environments.branches.len(),
            LEAVES - 1 + 32 * LEAVES.ilog2() as usize
        );
        assert_eq!(heap.statistics().heap.cells, 33);
    }
}
