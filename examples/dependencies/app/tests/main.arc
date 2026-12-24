{
    same_planet: test.assert(<../main.arc>),
    name: test.equal((decipher <astronomy/main.arc>.moon.orbits).name, "Earth"),
    fresh: test.assert(<geography/main.arc>.everest.planet != arcanum { name: "Earth" }),
} where {
    test = <test/main.arc>,
}
