use arcana_computation::{Action, Form};
use arcana_source::SourceText;

use super::*;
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

fn scope(heap: &Heap, env: Env) -> &Scope {
    let Env::Scope(i) = env else { panic!() };
    &heap.scopes[i]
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
        let parent = heap.extend(Env::Empty, bindings.clone());
        let [a, b] = [true, false].map(|value| {
            let cell = heap.ready(site, Data::Boolean(value));
            let activation = heap.extend(parent, vec![(parameter, cell)]);
            let selected = names.iter().step_by(2).rev().copied();
            let env = heap.project(activation, selected);
            assert!(heap.binding(env, parameter) == cell);
            env
        });
        assert!(heap.binding(a, parameter) != heap.binding(b, parameter));
        let left = &scope(&heap, scope(&heap, a).parent).bindings;
        let right = &scope(&heap, scope(&heap, b).parent).bindings;
        assert!(Arc::ptr_eq(left, right));
        let weak = Arc::downgrade(left);

        heap.collect(|marker| {
            a.trace(marker);
            b.trace(marker);
            std::iter::empty()
        });
        assert_eq!(heap.statistics().heap.cells, 64 + 2);
        assert_eq!(heap.pool.0.len(), 1);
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
        assert!(heap.pool.0.is_empty());
        assert!(weak.upgrade().is_none());
    }
}

#[test]
fn extending_and_projecting_runs_preserves_each_binding() {
    let (site, names) = parameters(1023);
    for width in [1, 3, 17, 64, 511] {
        let mut heap = Heap::new();
        let all: Vec<_> = names
            .iter()
            .map(|&name| (name, heap.ready(site, Data::Null)))
            .collect();
        let mut env = Env::Empty;
        for group in all.chunks(width) {
            env = heap.extend(env, group.to_vec());
        }
        for stride in [1, 2, 5, 31, 512, 1024] {
            let subset = all.iter().step_by(stride);
            let result = heap.project(env, subset.clone().rev().map(|&(name, _)| name));
            for &(name, cell) in subset {
                assert!(heap.binding(result, name) == cell);
            }
            let mut current = result;
            let mut previous = None;
            while let Env::Scope(index) = current {
                let run = &heap.scopes[index];
                let size = run.bindings.len().ilog2();
                assert!(previous.is_none_or(|n| n < size));
                previous = Some(size);
                current = run.parent;
            }
        }
    }
}
