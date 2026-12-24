{
    signs: {
        integer: test.assert(n.is_integer(4 / 2) and not n.is_integer(-1 / 2)),
        positive: test.assert(n.is_positive(1 / 3) and not n.is_positive(0)),
        negative: test.assert(n.is_negative(-1 / 3) and not n.is_negative(0)),
        absolute: test.equal(n.abs(-5 / 3), 5 / 3),
        sign: test.equal([n.sign(-1 / 3), n.sign(0), n.sign(1 / 2)], [-1, 0, 1]),
    },
    bounds: {
        minimum: test.equal(n.min(-5 / 3, -1), -5 / 3),
        maximum: test.equal(n.max(1 / 3, 1 / 2), 1 / 2),
        clamp: test.equal([clamp(-1), clamp(1 / 3), clamp(7)], [0, 1 / 3, 1]),
        point: test.equal(n.clamp(1, 2, 2), 2),
    },
    rounding: {
        positive: test.equal(rounding(5 / 3), [1, 1, 2]),
        negative: test.equal(rounding(-5 / 3), [-1, -2, -1]),
        integer: test.equal(rounding(-42), [-42, -42, -42]),
        zero: test.equal(rounding(0), [0, 0, 0]),
    },
    fractions: {
        reduced: test.equal(parts(-42 / 30), [-7, 5]),
        zero: test.equal(parts(0), [0, 1]),
        integer: test.equal(parts(huge), [huge, 1]),
        exact: test.equal(parts(1 / 3 + 1 / 6), [1, 2]),
        large: test.equal(parts((huge + 1) / huge), [huge + 1, huge]),
    },
} where {
    test = <test/main.arc>,
    n = <../number.arc>,
    clamp = |x| n.clamp(x, 0, 1),
    rounding = |x| [n.trunc(x), n.floor(x), n.ceil(x)],
    parts = |x| [n.numerator(x), n.denominator(x)],
    huge = 184467440737095516160,
}
