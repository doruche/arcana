{
    reachable: |root, neighbors| search(root, neighbors, |node| false).nodes,
    find_path: |root, neighbors, predicate| search(root, neighbors, predicate).path,
    has_path: |root, neighbors, target| (
        search(root, neighbors, |node| node == end).found where { end = with_node(target, target) }
    ),
    incoming: |nodes, neighbors, target| (
        list.filter(
            nodes,
            |source| with_node(
                source,
                list.any(neighbors(source), |node| with_node(node, node == end)),
            ),
        )
        where { end = with_node(target, target) }
    ),
} where {
    core = <core/main.arc>,
    list = core.list,
    with_node = |node, result| core.require(
        core.is_arcanum(node),
        "graph nodes must be Arcanums",
        result,
    ),

    // Scan each parent's neighbors in order. A match can skip even the next
    // sibling. Extending the seen predicate avoids reindexing the growing
    // queue from its beginning for every edge.
    search = |root, neighbors, matches| (
        scan([], |node| false, 0, [root], 0, [])
        where {
            expand = |queue, seen, next| (
                if next == list.length(queue) then {
                    nodes: list.map(queue, |entry| entry.node),
                    found: false,
                    path: null,
                }
                else scan(queue, seen, next + 1, neighbors(parent.node), 0, parent.path)
                where { parent = queue[next] }
            ),
            scan = |queue, seen, next, candidates, i, prefix| (
                if i == list.length(candidates) then expand(queue, seen, next)
                else with_node(
                    node,
                    if seen(node) then advance(queue, seen)
                    else if matches(node) then { found: true, path: path }
                    else advance(
                        list.append(queue, { node: node, path: path }),
                        |other| node == other or seen(other),
                    ),
                )
                where {
                    node = candidates[i],
                    path = list.append(prefix, node),
                    advance = |updated, known|
                        scan(updated, known, next, candidates, i + 1, prefix),
                }
            ),
        }
    ),
}
