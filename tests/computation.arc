{
    arithmetic: {
        exact: test.equal(1 / 3 + 1 / 6, 1 / 2),
        periods: test.equal(5 % (3 / 2), 1 / 2),
    },

    functions: {
        capture: test.equal([double(3), triple(3)], [6, 9]),
        recursive: test.equal(sum(10), 55),
    },

    equality: {
        paths: test.assert(["family", 0] != ["family", "first"]),
        absent: test.equal(value_or(null, 42), 42),
        present: test.equal(value_or(double, unused)(3), 6),
    },

    demand: {
        conditional: test.equal(if true then 42 else unused, 42),
        selection: test.equal([unused, 2][1], 2),
        short_circuit: test.assert(true or unused),
        difference: test.assert([1, unused] != [2, unused]),
    },
} where {
    test = <test/main.arc>,
    scale = |factor| |x| factor * x,
    double = scale(2),
    triple = scale(3),
    sum = |n| if n == 0 then 0 else n + sum(n - 1),
    value_or = |x, fallback| if x == null then fallback else x,
    unused = 1 / 0,
}
