use crate::{ErrorKind, View, evaluate};

#[test]
fn wide_record_aliases_share_a_lazy_index_without_demanding_values() {
    let fields: String = (0..64).rev().map(|i| format!("f{i}: 1/0, ")).collect();
    let mut eval = evaluate(format!("{{{fields} e\u{301}: arcanum null}}")).unwrap();
    let View::Record(record) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let index = record.index.as_ref().unwrap();
    let original = record.get("é").unwrap();
    assert!(index.positions.get().is_none());

    let alias = record.clone();
    for (i, (name, value)) in record.iter().take(64).enumerate() {
        assert_eq!(name, format!("f{}", 63 - i));
        let field = alias.get(name).unwrap();
        assert_eq!(
            eval.origin(field).unwrap().range(),
            eval.origin(value).unwrap().range()
        );
    }
    assert_eq!(index.positions.get().unwrap().len(), record.len());
    assert!(alias.get("missing").is_none());
    let found = alias.get("e\u{301}").unwrap();
    let [a, b] = [original, found].map(|field| {
        let View::Arcanum(token) = eval.observe(field).unwrap() else {
            panic!()
        };
        token.identity()
    });
    assert_eq!(a, b);
    assert_eq!(alias.field_at(64).unwrap().0, "é");
    assert_eq!(
        eval.observe(record.get("f0").unwrap()).unwrap_err().kind(),
        ErrorKind::DivisionByZero,
    );
}

#[test]
fn small_records_do_not_allocate_an_index() {
    let mut eval = evaluate("{name: 1 / 0, value: 1 / 0}").unwrap();
    let View::Record(record) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for _ in 0..32 {
        assert!(record.get("name").is_some());
    }
    assert!(record.index.is_none());
}
