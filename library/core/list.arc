{
    length: length,
    is_empty: |xs| length(xs) == 0,
    first: |xs| if length(xs) == 0 then error("list.first expects a nonempty list") else xs[0],
    single: |xs|
        if length(xs) == 1 then xs[0] else error("list.single expects exactly one element"),

    generate: generate,
    concat: concat,
    range: |start, end|
        if start % 1 == 0 and end % 1 == 0 and start <= end
        then generate(end - start, |i| start + i)
        else error("list.range expects integer bounds with start <= end"),
    repeat: |n, value| generate(n, |i| value),
    append: |xs, x| concat([xs, [x]]),
    prepend: |xs, x| concat([[x], xs]),

    map: map,
    map_indexed: map_indexed,
    filter: |xs, p| concat(map(xs, |x| if p(x) then [x] else [])),
    flat_map: |xs, f| concat(map(xs, f)),
    reverse: |xs| (generate(n, |i| xs[n - i - 1]) where { n = length(xs) }),

    foldl: |xs, initial, f| (
        go(length(xs))
        where {
            go = |i| if i == 0 then initial else f(go(i - 1), xs[i - 1]),
        }
    ),
    foldr: foldr,
    any: any,
    all: |xs, p| foldr(xs, true, |x, rest| p(x) and rest),
    contains: |xs, value| any(xs, |x| x == value),
    find_index: find_index,
    find_or: find_or,
    find: |xs, p| find_or(xs, error("list.find found no match"), p),

    slice: slice,
    take: |xs, n| slice(xs, 0, n),
    drop: |xs, n| slice(xs, n, length(xs)),
    zip: |xs, ys| zip_with(xs, ys, |x, y| [x, y]),
    zip_with: zip_with,
    enumerate: |xs| map_indexed(xs, |i, x| { index: i, value: x }),
} where {
    error = <native/error>,
    length = <native/list/length>,
    generate = <native/list/generate>,
    concat = <native/list/concat>,

    map = |xs, f| generate(length(xs), |i| f(xs[i])),
    map_indexed = |xs, f| generate(length(xs), |i| f(i, xs[i])),

    // The second argument of f can leave the entire suffix untouched.
    foldr = |xs, initial, f| (
        go(0)
        where {
            n = length(xs),
            go = |i| if i == n then initial else f(xs[i], go(i + 1)),
        }
    ),
    any = |xs, p| foldr(xs, false, |x, rest| p(x) or rest),
    find_index = |xs, p| (
        go(0)
        where {
            n = length(xs),
            go = |i| if i == n then null else if p(xs[i]) then i else go(i + 1),
        }
    ),
    find_or = |xs, fallback, p| (
        if i == null then fallback else xs[i]
        where { i = find_index(xs, p) }
    ),

    slice = |xs, start, end|
        if start % 1 == 0 and end % 1 == 0 and start >= 0 and start <= end and end <= length(xs)
        then generate(end - start, |i| xs[start + i])
        else error("list.slice expects integer bounds with 0 <= start <= end <= length"),
    zip_with = |xs, ys, f| (
        if n == 0 then [] else generate(if n < m then n else m, |i| f(xs[i], ys[i]))
        where { n = length(xs), m = length(ys) }
    ),
}
