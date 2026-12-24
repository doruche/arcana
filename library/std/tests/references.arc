{
    shape: {
        direct: test.equal(refs.collect(arcanum bob), direct),
        self: test.equal(refs.targets(self), [self]),
        empty: test.equal(refs.collect(without_links), []),
        no_links: test.assert(refs.all(arcanum {}, broken)),
        no_match: test.assert(not refs.any(arcanum [], broken)),
    },
    occurrences: {
        order: test.equal(refs.collect(root), expected),
        repeats: test.equal(refs.targets(root), [bob, sol, bob, sol, bob]),
        count: test.equal(refs.count(root), 5),
        normalized: test.equal(refs.collect(accent)[0].path, ["é"]),
        fold: test.equal(
            refs.fold(root, [], |link, rest| list.prepend(rest, link)),
            expected,
        ),
        predicate: test.assert(refs.any(root, |link|
            link.path == ["a", 1, "next"])),
        all: test.assert(refs.all(root, |link|
            link.target == bob or link.target == sol)),
    },
    demand: {
        first: test.equal(refs.fold(lazy, broken, first_target), bob),
        any: test.assert(refs.any(lazy, |link| link.target == bob)),
        all: test.assert(not refs.all(lazy, |link| link.target == sol)),
        boundary: test.equal(refs.collect_to_depth(lazy, 1), []),
        depth_zero: test.equal(refs.collect_to_depth(arcanum bob, 0), direct),
    },
    recursion: {
        record: test.equal(refs.collect_to_depth(arcanum nested, 2), [
            { path: ["self", "next"], target: bob },
            { path: ["next"], target: bob },
        ]),
        list: test.equal(
            refs.fold_to_depth(arcanum chain, 3, 0, |link, n| 1 + n),
            3,
        ),
        short_circuit: test.assert(refs.any(arcanum chain, |link|
            link.path == [1, 1, 0])),
    },
} where {
    test = <test/main.arc>,
    list = <core/list.arc>,
    refs = <../main.arc>.references,
    broken = 1 / 0,
    bob = arcanum broken,
    sol = arcanum bob,
    self = arcanum self,
    direct = [{ path: [], target: bob }],
    without_links = arcanum [null, 1, "Bob", true, || bob, {}, []],
    accent = arcanum { é: bob },
    shared = [sol, { next: bob }],
    root = arcanum { z: bob, a: shared, other: shared },
    expected = [
        { path: ["z"], target: bob },
        { path: ["a", 0], target: sol },
        { path: ["a", 1, "next"], target: bob },
        { path: ["other", 0], target: sol },
        { path: ["other", 1, "next"], target: bob },
    ],
    lazy = arcanum { first: [bob, broken], last: { invalid: broken } },
    first_target = |link, rest| link.target,
    nested = { self: nested, next: bob },
    chain = [bob, chain],
}
