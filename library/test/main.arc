{
    assert: |condition| arcanum {
        check: condition,
    },
    equal: |actual, expected| arcanum {
        check: actual == expected,
        details: {
            actual: actual,
            expected: expected,
        },
    },
}
