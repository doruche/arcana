{
    identity: test.equal(fn.identity(token), token),
    constant: test.equal(fn.constant(42)(unused), 42),
    shared: test.assert(always(null) == always(1)),
    compose: test.equal(fn.compose(|x| x + 1, |x| x * 2)(3), 7),
    lazy: test.equal(fn.compose(fn.constant(42), unused)(unused), 42),
    flip: test.equal(fn.flip(|x, y| x - y)(2, 5), 3),
} where {
    test = <test/main.arc>,
    fn = <../function.arc>,
    unused = 1 / 0,
    token = arcanum unused,
    always = fn.constant(arcanum unused),
}
