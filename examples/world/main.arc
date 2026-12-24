{
    station: station,
    crew: { mei: mei, amir: amir },
    launches: { swift: swift, tern: tern },
    docks: {
        harbor: harbor,
        cove: cove,
        pier: pier,
        beacon: beacon,
        clinic: clinic,
    },
} where {
    core = <core/main.arc>,

    station = arcanum {
        name: "Grey Sound Rescue",
        base: harbor,
        coordinator: mei,
        roster: [
            { member: mei, role: "radio" },
            { member: amir, role: "pilot" },
        ],
        fleet: [swift, tern],
    },
    mei = arcanum { name: "Mei", station: station, home: cove },
    amir = arcanum { name: "Amir", station: station, home: pier },
    swift = arcanum { name: "Swift", station: station, range: 12 },
    tern = arcanum { name: "Tern", station: station, range: 22 },

    // Every dock has a charging point. Distances and ranges use nautical miles.
    dock = |name, legs| arcanum { name: name, legs: legs },
    leg = |to, distance| core.require(
        distance > 0,
        "a crossing must have positive length",
        { to: to, distance: distance },
    ),
    harbor = dock("Harbor", [leg(cove, 11), leg(pier, 9)]),
    cove = dock("Cove", [leg(harbor, 11), leg(clinic, 22)]),
    pier = dock("East Pier", [leg(harbor, 9), leg(beacon, 8)]),
    beacon = dock("Beacon", [leg(pier, 8), leg(clinic, 12)]),
    clinic = dock("Clinic", [leg(cove, 22), leg(beacon, 12)]),
}
