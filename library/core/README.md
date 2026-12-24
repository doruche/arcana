# Core library

Bind `core = <core/main.arc>` in a `where` block or refer to a module
directly, for example `<core/list.arc>`.
The toolchain supplies `core` without a manifest declaration.
The following expression selects the name of the only capital.

```arcana
(decipher list.single(list.filter(cities, |city| (decipher city).capital))).name
where {
    list = <core/list.arc>,
    cities = [
        arcanum { name: "Harbor", capital: true },
        arcanum { name: "Meadow", capital: false },
    ],
}
```

Run the [library suite](tests/main.arc) with the CLI built from this
checkout so its [private native dependency](../../docs/projects.md#native-units-in-core)
belongs to this copy of core.

```sh
cargo run --quiet --locked --bin arcana -- test library/core/tests/main.arc
```

## [Values and requirements](main.arc)

`core.type(x)` reads the outer value only.
It returns `"null"`, `"boolean"`, `"number"`, `"string"`, `"list"`, `"record"`,
`"function"` or `"arcanum"`.
The matching predicates are `is_null`, `is_boolean`, `is_number`, `is_string`,
`is_list`, `is_record`, `is_function` and `is_arcanum`.
In particular, `core.is_arcanum(arcanum (1 / 0))` is true.

Demanding `core.error(message)` raises a runtime error with the given string.
`core.require(condition, message, value)` returns `value` when the Boolean
condition holds and raises the error otherwise.
Only the selected argument is demanded.
Place the check around precisely the part of the model it constrains.

```arcana
|age| arcanum {
    age: core.require(age >= 0, "age must be nonnegative", age),
} where { core = <core/main.arc> }
```

This check runs when the age is read.
Constructing the Arcanum leaves the check deferred.

## [Functions](function.arc)

`identity(x)` returns `x`.
`constant(x)` returns a unary function that shares `x` across calls and
ignores its argument.
`compose(f, g)(x)` computes `f(g(x))`.
`flip(f)(x, y)` computes `f(y, x)`.

## [Lists](list.arc)

Indices start at zero.
Intervals include the start and exclude the end.

| Function | Result |
| --- | --- |
| `length(xs)`, `is_empty(xs)` | Number of elements, or whether the length is zero. |
| `first(xs)`, `single(xs)` | The first element. Require at least one or exactly one element, respectively. |
| `generate(n, f)` | A list of length `n` with `f(i)` at index `i`. Each call is deferred and shared at its index. |
| `repeat(n, x)` | A list of `n` references to the same `x`. |
| `range(start, end)` | Consecutive integers from `start` up to `end`, with `start <= end`. |
| `concat(xss)` | Concatenate one level of lists in order, preserving element sharing. |
| `append(xs, x)`, `prepend(xs, x)` | Add `x` after or before the elements of `xs`. |
| `map(xs, f)`, `map_indexed(xs, f)` | At index `i`, compute `f(xs[i])` or `f(i, xs[i])`. |
| `filter(xs, p)`, `flat_map(xs, f)` | Keep elements satisfying `p`, or concatenate the lists returned by `f`. |
| `reverse(xs)` | Elements in reverse order. |
| `slice(xs, start, end)` | Elements in `[start, end)` with `0 <= start <= end <= length(xs)`. |
| `take(xs, n)`, `drop(xs, n)` | Keep or skip the first `n` elements. The list must have at least `n` elements. |
| `zip(xs, ys)`, `zip_with(xs, ys, f)` | Pairs `[x, y]` or results of `f(x, y)`, ending with the shorter input. |
| `enumerate(xs)` | Records `{ index: i, value: xs[i] }` in index order. |

Counts and indices must be nonnegative integers.
List lengths must fit the platform's index size.
Obtaining the length of a mapped list leaves the mapper and elements deferred.
The shape of a filtered list depends on all its predicate results.
The shape of a concatenation depends on the lengths of its input lists.
Zipping an empty first list leaves the second list deferred.

### Folds and search

`foldl([a, b], z, f)` computes `f(f(z, a), b)`.
`foldr([a, b], z, f)` computes `f(a, f(b, z))`.
Both return `z` for an empty list.
The callback chooses which arguments to demand.
For example, a right fold can skip the entire suffix.

```arcana
list.foldr([2, 1 / 0], false, |x, rest| x == 2 or rest)
where { list = <core/list.arc> }
```

`any(xs, p)` and `all(xs, p)` stop at the first true or false predicate result,
respectively.
On empty input they return false and true.
`contains(xs, x)` tests [equality](../../reference/dynamic-semantics.md#equality)
against each element until a match.

| Function | First match | No match |
| --- | --- | --- |
| `find_index(xs, p)` | Index | `null` |
| `find(xs, p)` | Element | Runtime error |
| `find_or(xs, fallback, p)` | Element, including `null` | `fallback` |

## [Records](record.arc)

`entries(r)` returns a list of `{ name: string, value: x }` records in field
order, with names in NFC and values still deferred.
`from_entries(xs)` builds a record in list order.
Each entry must supply both fields.
Only the names are needed to build the record.
They must be valid [field names](../../reference/lexical.md#identifiers)
and unique after NFC normalization.

| Function | Result |
| --- | --- |
| `length(r)`, `is_empty(r)` | Number of fields, or whether there are none. |
| `keys(r)`, `values(r)` | Names or values in field order. |
| `has(r, name)` | Whether a field exists, using the same NFC comparison as field selection. |
| `get(r, name)`, `get_or(r, name, fallback)` | The field value. A missing field causes an error or selects the fallback, respectively. |
| `map_values(r, f)` | Apply `f(value)` to each value while retaining its name. |
| `map_entries(r, f)` | Apply `f(entry)` to each entry and assemble the result with `from_entries`. |
| `filter(r, p)` | Keep entries where `p(entry)` is true. |
| `pick(r, names)`, `omit(r, names)` | Keep or remove matching fields in original order. The requested names follow the same rules as `from_entries`. Absent names are ignored. |
| `merge(left, right)` | Right values override matching fields in place. Append new fields in right order. |

## [Numbers](number.arc)

These operations take exact rational numbers.
`is_integer(x)`, `is_positive(x)` and `is_negative(x)` test numeric properties.
For an arbitrary value, use `core.is_number(x) and core.number.is_integer(x)`.

| Function | Result |
| --- | --- |
| `abs(x)`, `sign(x)` | Magnitude, or one of `-1`, `0`, `1`. |
| `min(x, y)`, `max(x, y)` | The smaller or larger value. |
| `clamp(x, lower, upper)` | Limit `x` to the closed interval. Requires `lower <= upper`. |
| `trunc(x)`, `floor(x)`, `ceil(x)` | Round to an integer toward zero, down or up, respectively. |
| `numerator(x)`, `denominator(x)` | Reduced fraction components with positive denominator. Integers have denominator one. |

## [Strings](string.arc)

These operations work on Unicode scalar values.
They preserve combining marks and do not normalize text.
Each input to `from_code_points` must be an integer from 0 through 1114111,
excluding the surrogate range 55296 through 57343.
An invalid scalar raises a runtime error at its first occurrence.

| Function | Result |
| --- | --- |
| `to_code_points(s)`, `from_code_points(xs)` | Convert between text and a list of integer Unicode scalar values. |
| `length(s)`, `is_empty(s)` | Scalar count, or whether the string is empty. |
| `slice(s, start, end)` | Text in the same half-open bounds as `list.slice`. |
| `starts_with(s, prefix)`, `ends_with(s, suffix)`, `contains(s, part)` | Test an exact prefix, suffix or substring. The empty string always matches. |
| `concat(strings)`, `join(strings, separator)` | Concatenate in order, optionally inserting a separator between adjacent strings. |
| `split(s, separator)` | Split at nonoverlapping matches of a nonempty separator. Retain empty parts, including leading and trailing ones. |

For example, `split("::a::::b::", "::")` yields `["", "a", "", "b", ""]`.
