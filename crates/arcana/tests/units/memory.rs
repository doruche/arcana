use arcana::{ErrorKind, View, evaluate, evaluate_with};
use arcana_project::Projects;

use super::Files;

#[test]
fn a_directory_supplies_context_without_claiming_any_file_identity() {
    let files = Files::new();
    files.write("app/arcana.toml", "dependencies.lib.path = '../lib'");
    files.write("app/main.arc", "arcanum null");
    files.write("lib/arcana.toml", "");
    files.write("lib/main.arc", "arcanum null");
    files.write("lib/query", "|arg| { caller: arg, local: <./main.arc> }");

    let source = r#"
        result.caller == <./main.arc> and result.local != result.caller
        and result.local == <../lib/main.arc>
        and <core/main.arc>.type(result.caller) == "arcanum"
        where { result = <lib/query>(<./main.arc>) }
    "#;
    let mut eval = evaluate_with(source, files.path("app"), Projects::default()).unwrap();
    let origin = eval.origin(eval.root()).unwrap();
    assert_eq!(origin.path(), None);
    assert_eq!(origin.source_text().as_str(), source);
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
}

#[test]
fn native_access_depends_on_the_selected_project() {
    let files = Files::new();
    files.write("core/arcana.toml", "");
    files.write("core/nested/arcana.toml", "");
    let check = |dir| {
        let mut eval = evaluate_with(
            r#"<native/type>(null) == "null""#,
            files.path(dir),
            Projects::new(files.path("")),
        )
        .unwrap();
        eval.observe(eval.root())
    };
    assert!(matches!(check("core"), Ok(View::Boolean(true))));
    assert_eq!(
        check("core/nested").unwrap_err().kind(),
        ErrorKind::Dependency
    );
}

#[test]
fn memory_and_file_diagnostics_keep_their_respective_sources() {
    let files = Files::new();
    files.write("arcana.toml", "[dependencies");
    let from_memory = |text| evaluate_with(text, files.path(""), Projects::default());
    let error = from_memory("unknown").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Static);
    assert_eq!(error.path(), None);
    let mut eval = from_memory("[<./late>, <unknown/target>, 1 / 0]").unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    // Opening the entry and the list leaves the file and manifest unread.
    files.write("late", "1 / 0");
    for (index, kind, path, reference) in [
        (0, ErrorKind::DivisionByZero, "late", "<./late>"),
        (1, ErrorKind::Manifest, "arcana.toml", "<unknown/target>"),
    ] {
        let error = eval.observe(items.get(index).unwrap()).unwrap_err();
        assert_eq!(error.kind(), kind);
        assert_eq!(
            error.path().unwrap(),
            files.path(path).canonicalize().unwrap()
        );
        let caller = error.context().next().unwrap();
        assert_eq!(caller.path(), None);
        assert_eq!(
            caller.source_text().slice(caller.note().range.clone()),
            Some(reference)
        );
    }
    let local = eval.observe(items.get(2).unwrap()).unwrap_err();
    assert_eq!(local.kind(), ErrorKind::DivisionByZero);
    assert_eq!(local.path(), None);
    assert!(local.to_string().starts_with("<memory>:1:"));
}

#[test]
fn directory_validation_is_eager_and_plain_memory_still_has_no_origin() {
    let files = Files::new();
    files.write("file", "1");
    for path in [files.path("file"), files.path("missing")] {
        let error = evaluate_with("true", &path, Projects::default()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Io);
        assert_eq!(error.path(), Some(path.as_path()));
    }
    let mut plain = evaluate("<core/main.arc>").unwrap();
    let error = plain.observe(plain.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidReference);
}

#[cfg(unix)]
#[test]
fn an_explicit_directory_is_fixed_before_the_first_observation() {
    let files = Files::new();
    files.write("app/token", "arcanum null");
    files.write("app/arcana.toml", "dependencies.here.path = '.'");
    let alias = files.path("alias");
    std::os::unix::fs::symlink("app", &alias).unwrap();
    let mut eval = evaluate_with("<./token> == <here/token>", &alias, Projects::default()).unwrap();
    std::fs::remove_file(alias).unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
}
