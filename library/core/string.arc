{
    concat: concat,
    to_code_points: points,
    from_code_points: text,
    length: |s| length(points(s)),
    is_empty: |s| length(points(s)) == 0,
    slice: |s, start, end| text(list.slice(points(s), start, end)),

    starts_with: |s, prefix| matches_at(points(s), points(prefix), 0),
    ends_with: |s, suffix| (
        matches_at(xs, ys, length(xs) - length(ys))
        where { xs = points(s), ys = points(suffix) }
    ),
    contains: |s, part| search(points(s), points(part))(0) != null,
    join: |strings, separator| (
        if n == 0 then ""
        else concat(list.generate(2 * n - 1, |i|
            if i % 2 == 0 then strings[i / 2] else separator
        ))
        where { n = length(strings) }
    ),
    split: split,
} where {
    list = <./list.arc>,
    length = list.length,
    concat = <native/string/concat>,
    points = <native/string/to_code_points>,
    text = <native/string/from_code_points>,

    matches_at = |xs, ys, start| (
        start >= 0 and start + width <= length(xs) and match(0)
        where {
            width = length(ys),
            match = |i| i == width or (xs[start + i] == ys[i] and match(i + 1)),
        }
    ),
    // KMP search. Each prefix[i] is the length of the longest proper prefix
    // of the first i + 1 elements of ys that is also a suffix.
    // Generate only the entries needed on mismatches and share them across
    // searches for successive separators.
    search = |xs, ys| (
        |start| if width > n - start then null else go(start, 0)
        where {
            n = length(xs),
            width = length(ys),
            prefix = list.generate(width, |i|
                if i == 0 then 0 else advance(prefix[i - 1], ys[i])
            ),
            advance = |j, x|
                if ys[j] == x then j + 1
                else if j == 0 then 0
                else advance(prefix[j - 1], x),
            go = |i, matched|
                if matched == width then i - width
                else if i == n then null
                else go(i + 1, advance(matched, xs[i])),
        }
    ),

    split = |s, separator| (
        if width == 0 then <native/error>("string.split expects a nonempty separator")
        else list.generate(last + 1, |i| text(list.slice(xs, start(i), ends[i])))
        where {
            xs = points(s),
            ys = points(separator),
            n = length(xs),
            width = length(ys),
            seek = search(xs, ys),

            // At most n + 1 parts. Each search resumes after the previous
            // separator. Only demand endpoints through the first missing match.
            start = |i| if i == 0 then 0 else ends[i - 1] + width,
            ends = list.generate(n + 1, |i| (
                if pos == null then n else pos
                where { pos = seek(start(i)) }
            )),
            last = list.find_index(ends, |end| end == n),
        }
    ),
}
