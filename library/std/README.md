# References and graphs

Use `<std/main.arc>` for both modules or import [references](references.arc)
and [graph](graph.arc) individually.
Both use ordinary Arcana functions and the public
[core library](../core/README.md).

## Reference occurrences

This team has three links, including two to Mei.
Each `target` is the original Arcanum.
The following expression returns `true`.

```arcana
refs.collect(team) == [
    { path: ["lead"], target: mei },
    { path: ["roster", 0], target: mei },
    { path: ["roster", 1], target: amir },
] where {
    refs = <std/references.arc>,
    mei = arcanum "Mei",
    amir = arcanum "Amir",
    team = arcanum { lead: mei, roster: [mei, amir] },
}
```

Traversal starts inside the root Arcanum's payload.
It descends depth first through records in field order and lists in index
order, visiting a shared collection once for each path to it.
Path segments are NFC field names or zero-based indices.
An Arcanum at the payload root has path `[]`.
Traversal reports each Arcanum as a link and leaves its payload deferred.
Primitive values and functions contribute no links.

| Expression | Result |
| --- | --- |
| `refs.collect(a)` | List of links in traversal order |
| `refs.targets(a)` | List of their targets, retaining duplicates |
| `refs.count(a)` | Number of occurrences |
| `refs.fold(a, initial, step)` | Right fold of the links with `step(link, rest)` |
| `refs.any(a, p)` | Whether any link satisfies `p(link)` |
| `refs.all(a, p)` | Whether every link satisfies `p(link)` |
| `refs.collect_to_depth(a, n)` | Links whose paths have at most `n` segments |
| `refs.fold_to_depth(a, n, initial, step)` | Right fold with the same depth limit |

A fold can finish without demanding `rest`.
For example, this query returns `true` before the broken field is read.

```arcana
refs.any(a, |link| link.target == b) where {
    refs = <std/references.arc>,
    a = arcanum { first: b, broken: 1 / 0 },
    b = arcanum (1 / 0),
}
```

Constructing the entire result list requires a finite traversal, even if a
caller then reads just the first element.
A recursive record or list can have infinitely many paths.
Use an explicit nonnegative integer depth to bound such an unfolding.
For `r = { self: r, next: b }`, `refs.collect_to_depth(arcanum r, 2)`
visits both `["self", "next"]` and `["next"]`.
A depth limit restricts descent through collections.
Computing a single member can still fail or diverge.

## Graph queries

Each node is an Arcanum.
A caller supplies `neighbors(node)`, which returns an ordered list of
adjacent Arcanums.
Visiting or comparing a node of another kind raises a runtime error.
Pass `refs.targets` to follow every reference, or select a narrower relation
such as [crossings within range](../../examples/world/dispatch.arc).

| Expression | Result |
| --- | --- |
| `graph.reachable(root, neighbors)` | Breadth-first list of unique identities, starting with `root` |
| `graph.find_path(root, neighbors, p)` | Shortest path to a node satisfying `p(node)`, or `null` |
| `graph.has_path(root, neighbors, target)` | Whether `target` is reachable, including the root itself |
| `graph.incoming(nodes, neighbors, target)` | Entries of `nodes` adjacent to `target`, in input order |

Paths include both endpoints.
Each edge costs one step, with ties broken by discovery order.
The search tests a node once, when its identity is first discovered.
It stops immediately at a match, before asking for the remaining siblings
or the matching node's neighbors.
Building a neighbor list can itself require work, such as discovering all
links in a payload when calling `refs.targets`.
Incoming queries inspect each supplied source independently and stop at
its first matching edge.

For example, the shortest path from the station to the clinic uses the
direct ferry, even though the first neighbor leads to the same clinic.

```arcana
graph.find_path(station, refs.targets, |node| node == clinic) == [station, clinic]
where {
    graph = <std/graph.arc>,
    refs = <std/references.arc>,
    station = arcanum { bridge: pier, ferry: clinic },
    pier = arcanum [station, clinic],
    clinic = arcanum [],
}
```

A finite graph can have cycles and repeated edges.
A search can still diverge if it keeps finding fresh identities.
Each edge may require comparing its target with every identity discovered
so far.
See the [rescue example](../../examples/world/README.md) for both kinds of
query on one model.

From the workspace root, run the [library tests](tests/main.arc) with
`cargo run --quiet --locked --bin arcana -- test library/std/tests/main.arc`.
