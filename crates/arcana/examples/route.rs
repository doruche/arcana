//! Follow one route until an already visited stop appears.

use std::collections::HashSet;

use arcana::{View, evaluate};

fn main() -> Result<(), arcana::Error> {
    let mut route = evaluate(
        r#"
        meadow where {
            stop = |name, next| arcanum { name: name, next: next },
            meadow = stop("Meadow", harbor),
            harbor = stop("Harbor", meadow),
        }
        "#,
    )?;

    let mut current = route.root();
    let mut visited = HashSet::new();
    loop {
        let View::Arcanum(stop) = route.observe(current)? else {
            panic!("expected a stop")
        };
        if !visited.insert(stop.identity()) {
            break;
        }
        let View::Record(fields) = route.observe(stop.payload())? else {
            panic!("expected a stop record")
        };
        let View::String(name) = route.observe(fields.get("name").unwrap())? else {
            panic!("expected a stop name")
        };
        println!("{name}");
        current = fields.get("next").unwrap();
    }
    Ok(())
}
