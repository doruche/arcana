// Use the case protocol directly to check the library's constructors.
{
    assertion: {
        accepts: arcanum { check: (decipher test.assert(true)).check },
        rejects: arcanum { check: not (decipher test.assert(false)).check },
        fresh: arcanum { check: test.assert(true) != test.assert(true) },
        deferred: arcanum { check: pending == pending },
    },

    equality: {
        exact: arcanum { check: (decipher test.equal(1 / 3, 2 / 6)).check },
        different: arcanum { check: not comparison.check },
        actual: arcanum { check: comparison.details.actual == first },
        expected: arcanum { check: comparison.details.expected == second },
    },
} where {
    test = <../main.arc>,
    pending = test.assert(1 / 0),
    first = arcanum null,
    second = arcanum null,
    comparison = decipher test.equal(first, second),
}
