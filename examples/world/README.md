# Grey Sound Rescue

A rescue station operates two electric launches in a small archipelago.
Which crossings can each launch take to reach the clinic?
The [model](main.arc) records the station, its crew, its fleet and five
docks as Arcanums.
Each dock can recharge a boat before its next crossing.

```text
    +------11------ Cove ------22-------+
    |                                   |
  Harbor                              Clinic
    |                                   |
    +--9-- East Pier --8-- Beacon --12--+
```

Distances and ranges use nautical miles.
The [dispatch query](dispatch.arc) keeps crossings within the boat's
range and searches for the route with the fewest crossings.

| Launch | Range | Route |
| --- | ---: | --- |
| Swift | 12 | Harbor → East Pier → Beacon → Clinic |
| Tern | 22 | Harbor → Cove → Clinic |
| Backup in the test | 11 | No route reaches the clinic |

Tern takes two crossings and travels 33 miles.
Swift takes three and travels 29 miles.
For the backup, the query returns `null`.
Both crossings into the clinic exceed its range.
A nonpositive distance would violate the model's contract and trigger
`core.require` when the leg is read.

## Looking at the same model through other relationships

The [tests](tests/main.arc) also use the
[standard library](../../library/std/README.md) to follow every reference
from the station.
Mei appears as coordinator and in the roster.
`std.references.collect` reports both paths.
`std.graph.reachable` with `std.references.targets` counts her identity once
and terminates even though each crew member points back to the station.

The consistency checks verify that return crossings have the same lengths
and that the crew and fleet agree about their station.
They also check that the named crew and launches refer to the same Arcanums
as the station's roster and fleet, regardless of order.
Run the suite from the workspace root.

```sh
cargo run --quiet --locked --bin arcana -- test examples/world/tests/main.arc
```
