{
    dispatch: {
        swift: test.equal(
            dispatch.route_to_clinic(world.launches.swift),
            [docks.harbor, docks.pier, docks.beacon, docks.clinic],
        ),
        tern: test.equal(
            dispatch.route_to_clinic(world.launches.tern),
            [docks.harbor, docks.cove, docks.clinic],
        ),
        out_of_range: test.equal(dispatch.route_to_clinic(backup), null),
        final_legs: test.equal(
            graph.incoming(all_docks, swift_destinations, docks.clinic),
            [docks.beacon],
        ),
    },
    consistency: {
        return_crossings: test.assert(list.all(all_docks, has_returns)),
        local_crew: test.assert(list.all(
            station.roster,
            |slot| (decipher slot.member).station == world.station,
        )),
        fleet:
            test.assert(list.all(station.fleet, |boat| (decipher boat).station == world.station)),
        named_crew: test.assert(same_entities(
            core.record.values(world.crew),
            list.map(station.roster, |slot| slot.member),
        )),
        named_launches: test.assert(same_entities(
            core.record.values(world.launches),
            station.fleet,
        )),
    },
    references: {
        coordinator: test.equal(
            list.map(mei_links, |link| link.path),
            [
                ["coordinator"],
                ["roster", 0, "member"],
            ],
        ),
        unique_entities: test.equal(list.length(entities), 10),
        all_docks: test.assert(list.all(all_docks, |dock| list.contains(entities, dock))),
    },
} where {
    test = <test/main.arc>,
    core = <core/main.arc>,
    list = core.list,
    std = <std/main.arc>,
    graph = std.graph,
    world = <../main.arc>,
    dispatch = <../dispatch.arc>,

    docks = world.docks,
    all_docks = core.record.values(docks),
    station = decipher world.station,
    same_entities = |named, members|
        list.length(named) == list.length(members)
            and list.all(named, |entity| list.contains(members, entity))
            and list.all(members, |entity| list.contains(named, entity)),
    backup = arcanum { station: world.station, range: 11 },
    swift_destinations = |dock| dispatch.destinations(dock, (decipher world.launches.swift).range),
    has_returns = |dock| list.all(
        (decipher dock).legs,
        |leg| list.any(
            (decipher leg.to).legs,
            |back| back.to == dock and back.distance == leg.distance,
        ),
    ),
    entities = graph.reachable(world.station, std.references.targets),
    mei_links =
        list.filter(std.references.collect(world.station), |link| link.target == world.crew.mei),
}
