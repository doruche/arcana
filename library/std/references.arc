{
    fold: fold,
    fold_to_depth: |root, depth, initial, step|
        with_depth(depth, reduce(root, depth, initial, step)),
    collect: |root| collect(root, null),
    collect_to_depth: |root, depth| with_depth(depth, collect(root, depth)),
    targets: |root| list.map(collect(root, null), |link| link.target),
    count: |root| fold(root, 0, |link, rest| 1 + rest),
    any: |root, p| fold(root, false, |link, rest| p(link) or rest),
    all: |root, p| fold(root, true, |link, rest| p(link) and rest),
} where {
    core = <core/main.arc>,
    list = core.list,
    with_depth = |depth, result| core.require(
        core.is_number(depth) and depth >= 0 and depth % 1 == 0,
        "reference depth must be a nonnegative integer",
        result,
    ),

    // Concatenate all siblings at once when a complete list is requested.
    collect = |root, depth| walk(root, depth, |link| [link], list.concat),

    // A subtree contributes a function of the rest of the traversal.
    // Passing that rest to step leaves later siblings deferred.
    fold = |root, initial, step| reduce(root, null, initial, step),
    reduce = |root, depth, initial, step| walk(
        root,
        depth,
        |link| |rest| step(link, rest),
        |children| |rest| list.foldr(children, rest, |child, tail| child(tail)),
    )(initial),

    walk = |root, depth, leaf, group| (
        visit(decipher root, [], depth)
        where {
            visit = |value, path, remaining| (
                if kind == "arcanum" then leaf({ path: path, target: value })
                else if remaining == 0 then group([])
                else if kind == "record" then group(list.map(
                    core.record.entries(value),
                    |field| visit(field.value, list.append(path, field.name), next),
                ))
                else if kind == "list" then group(list.map_indexed(
                    value,
                    |i, child| visit(child, list.append(path, i), next),
                ))
                else group([])
                where {
                    kind = core.type(value),
                    next = if remaining == null then null else remaining - 1,
                }
            ),
        }
    ),
}
