{
    meadow: check_stop(meadow, "Meadow"),
    harbor: check_stop(harbor, "Harbor"),
} where {
    test = <test/main.arc>,
    meadow = <../main.arc>,
    next = |stop| (decipher stop).next,
    harbor = next(meadow),

    check_stop = |stop, name| {
        name: test.equal((decipher stop).name, name),
        moves: test.assert(next(stop) != stop),
        round_trip: test.equal(next(next(stop)), stop),
    },
}
