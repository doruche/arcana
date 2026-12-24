{
    route_to_clinic: |launch| (
        graph.find_path(
            station.base,
            |dock| destinations(dock, boat.range),
            |dock| dock == world.docks.clinic,
        )
        where {
            boat = decipher launch,
            station = decipher boat.station,
        }
    ),
    destinations: destinations,
} where {
    world = <./main.arc>,
    list = <core/list.arc>,
    graph = <std/graph.arc>,

    destinations = |dock, range| list.map(
        list.filter((decipher dock).legs, |leg| leg.distance <= range),
        |leg| leg.to,
    ),
}
