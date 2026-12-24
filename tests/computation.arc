{
    arithmetic: {
        exact: test.equal(1 / 3 + 1 / 6, 1 / 2),
        periods: test.equal(5 % (3 / 2), 1 / 2),
    },

    functions: {
        capture: test.equal([double(3), triple(3)], [6, 9]),
        recursive: test.equal(sum(10), 55),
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
    unused = 1 / 0,
}
