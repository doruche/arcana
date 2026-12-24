{
    names: test.equal(
        core.list.map([null, false, 1 / 3, "hello", [], {}, core.type, token], core.type),
        ["null", "boolean", "number", "string", "list", "record", "function", "arcanum"],
    ),
    null_value: test.assert(core.is_null(null) and not core.is_null(core.type)),
    boolean: test.assert(core.is_boolean(false) and not core.is_boolean(0)),
    number: test.assert(core.is_number(1 / 2) and not core.is_number("1")),
    string: test.assert(core.is_string("") and not core.is_string([])),
    list: test.assert(core.is_list([unused]) and not core.is_list({})),
    record: test.assert(core.is_record({ x: unused }) and not core.is_record(token)),
    functions: test.assert(core.is_function(core.error) and core.is_function(|| unused)),
    token: test.assert(core.is_arcanum(token) and not core.is_arcanum(null)),
    require: test.equal(core.require(true, unused, token), token),
    deferred: test.assert(core.is_record({ x: core.require(false, "unused", 42) })),
} where {
    core = <../main.arc>,
    test = <test/main.arc>,
    token = arcanum unused,
    unused = core.error("unexpected demand"),
}
