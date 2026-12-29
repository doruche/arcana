{
    is_integer: |x| x % 1 == 0,
    is_positive: |x| x > 0,
    is_negative: |x| x < 0,
    abs: abs,
    sign: |x| if x < 0 then -1 else if x > 0 then 1 else 0,
    min: min,
    max: max,
    clamp: |x, lower, upper|
        if lower <= upper then min(upper, max(lower, x))
        else <native/error>("number.clamp expects lower <= upper"),

    trunc: trunc,
    floor: floor,
    ceil: |x| -floor(-x),
    numerator: |x| x / unit(x),
    denominator: |x| 1 / unit(x),
} where {
    abs = |x| if x < 0 then -x else x,
    min = |x, y| if x <= y then x else y,
    max = |x, y| if x >= y then x else y,
    trunc = |x| x - x % 1,
    floor = |x| (
        if x < t then t - 1 else t
        where { t = trunc(x) }
    ),

    // For reduced p/q with positive q, gcd(abs(p/q), 1) is exactly 1/q.
    gcd = |a, b| if b == 0 then a else gcd(b, a % b),
    unit = |x| gcd(abs(x), 1),
}
