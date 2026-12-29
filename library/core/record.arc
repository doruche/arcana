{
    entries: entries,
    from_entries: from_entries,
    keys: |r| list.map(entries(r), |e| e.name),
    values: |r| list.map(entries(r), |e| e.value),
    length: |r| list.length(entries(r)),
    is_empty: |r| list.is_empty(entries(r)),

    has: has,
    get: get,
    get_or: get_or,
    map_entries: map_entries,
    map_values: |r, f| map_entries(r, |e| { name: e.name, value: f(e.value) }),
    filter: filter,
    pick: |r, names| select(r, names, true),
    omit: |r, names| select(r, names, false),

    // Keep the left field positions, then append new fields in right order.
    merge: |left, right|
        from_entries(list.concat([
            list.map(
                entries(left),
                |e| {
                    name: e.name,
                    value: get_or(right, e.name, e.value),
                },
            ),
            list.filter(entries(right), |e| not has(left, e.name)),
        ])),
} where {
    list = <./list.arc>,
    entries = <native/record/entries>,
    from_entries = <native/record/from_entries>,
    has = <native/record/has>,
    get = <native/record/get>,

    get_or = |r, name, fallback| if has(r, name) then get(r, name) else fallback,
    map_entries = |r, f| from_entries(list.map(entries(r), f)),
    filter = |r, p| from_entries(list.filter(entries(r), p)),

    // Field lookup compares names in NFC. Comparing raw strings would lose aliases.
    select = |r, names, keep| (
        filter(r, |e| has(selected, e.name) == keep)
        where {
            selected = from_entries(list.map(names, |name| { name: name, value: null })),
        }
    ),
}
