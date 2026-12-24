//! The resolver picks a file. Only an evaluation can establish whether
//! distinct routes to that file share one result.

use std::path::Path;

use arcana::{ErrorKind, Evaluation, View, load_with};
use arcana_project::Projects;

use super::Files;

fn project(path: impl AsRef<Path>) -> Evaluation {
    load_with(path, Projects::default()).unwrap()
}

fn entry(files: &Files, source: &str) -> Evaluation {
    files.write("app/main.arc", source);
    project(files.path("app/main.arc"))
}

#[test]
fn project_diamond() {
    let app =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/dependencies/app/main.arc");
    let mut eval = project(app);
    assert!(matches!(
        eval.observe(eval.root()).unwrap(),
        View::Boolean(true)
    ));
}

#[test]
fn dependency_names_belong_to_the_file_containing_the_reference() {
    let files = Files::new();
    files.write(
        "app/arcana.toml",
        r#"
        [dependencies]
        lib = { path = "../lib" }
        world = { path = "../home" }
    "#,
    );
    files.write(
        "lib/arcana.toml",
        r#"
        [dependencies]
        world = { path = "../away" }
        private = { path = "../away" }
    "#,
    );
    for name in ["home", "away"] {
        files.write(&format!("{name}/arcana.toml"), "");
        files.write(&format!("{name}/earth"), "arcanum null");
    }
    files.write(
        "lib/query",
        "|caller| { local: <world/earth>, caller: caller }",
    );
    let mut eval = entry(
        &files,
        r#"{
        distinct: result.local != result.caller,
        home: result.caller == <../home/earth>,
        away: result.local == <../lib/query>(null).local,
        hidden: <private/earth>,
    } where { result = <lib/query>(<world/earth>) }"#,
    );
    let View::Record(record) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let hidden = eval.observe(record.get("hidden").unwrap()).unwrap_err();
    assert_eq!(hidden.kind(), ErrorKind::Dependency);
    assert!(hidden.path().unwrap().ends_with("app/main.arc"));
    assert_eq!(
        hidden
            .source_text()
            .unwrap()
            .slice(hidden.diagnostics()[0].range.clone()),
        Some("<private/earth>")
    );
    for field in ["home", "away", "distinct"] {
        assert!(
            matches!(
                eval.observe(record.get(field).unwrap()).unwrap(),
                View::Boolean(true)
            ),
            "{field}"
        );
    }
}

#[test]
fn aliases_and_explicit_paths_share_successes_and_failures() {
    let files = Files::new();
    files.write(
        "app/arcana.toml",
        r#"
        [dependencies]
        first = { path = "../world" }
        second = { path = "../world" }
        unused = { path = "../absent" }
    "#,
    );
    files.write("world/arcana.toml", "");
    files.write("world/earth", "arcanum 42");
    files.write("world/bad", "1 / 0");
    let mut eval = entry(
        &files,
        "[<first/earth> == <second/earth> and <second/earth> == <../world/earth>,
          <first/bad>, <second/bad>, <../world/bad>, <unused/x>]",
    );
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut observe = |i| eval.observe(items.get(i).unwrap());
    assert!(matches!(observe(0).unwrap(), View::Boolean(true)));
    for (index, spelling) in [
        (1, "<first/bad>"),
        (2, "<second/bad>"),
        (3, "<../world/bad>"),
    ] {
        let error = observe(index).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
        assert_eq!(error.context().count(), 1);
        let site = error.context().next().unwrap();
        assert_eq!(
            site.source_text().slice(site.note().range.clone()),
            Some(spelling)
        );
        files.write("world/bad", "42");
    }
    // Reading the app manifest did not attempt to locate this dependency.
    files.write("absent/arcana.toml", "");
    files.write("absent/x", "true");
    assert!(matches!(observe(4).unwrap(), View::Boolean(true)));
}

#[test]
fn project_cycles_follow_the_same_demand_rules_as_files() {
    let files = Files::new();
    files.write("app/arcana.toml", "dependencies.lib.path = '../lib'");
    files.write("lib/arcana.toml", "dependencies.app.path = '../app'");
    files.write("lib/root", "<app/main.arc>");
    files.write("lib/bad", "<app/main.arc>.bad");
    let mut eval = entry(
        &files,
        "{ token: x, same: <lib/root>.token == x, bad: <lib/bad> } where { x = arcanum 1 }",
    );
    let View::Record(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let error = eval.observe(root.get("bad").unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::CyclicDemand);
    assert!(error.path().unwrap().ends_with("app/main.arc"));
    assert!(matches!(
        eval.observe(root.get("same").unwrap()).unwrap(),
        View::Boolean(true)
    ));
}

#[test]
fn manifest_failure_points_to_its_own_text_with_the_current_demand_path() {
    let files = Files::new();
    files.write("app/arcana.toml", "dependencies.lib.path = '../lib'");
    files.write("lib/arcana.toml", "[dependencies]\nx = { path = false }");
    files.write("lib/use", "<x/file>");
    let mut eval = entry(&files, "[<lib/use>, <../lib/use>, <lib/ok>]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut observe = |i| eval.observe(items.get(i).unwrap());
    files.write("lib/ok", "true");
    assert!(matches!(observe(2).unwrap(), View::Boolean(true)));
    for (index, spelling) in [(0, "<lib/use>"), (1, "<../lib/use>")] {
        let error = observe(index).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Manifest);
        assert!(error.path().unwrap().ends_with("lib/arcana.toml"));
        assert_eq!(
            error
                .source_text()
                .unwrap()
                .slice(error.diagnostics()[0].range.clone()),
            Some("false")
        );
        let sites: Vec<_> = error
            .context()
            .map(|site| site.source_text().slice(site.note().range.clone()).unwrap())
            .collect();
        assert_eq!(sites, [spelling, "<x/file>"]);
    }
}

#[test]
fn standalone_files_can_use_the_toolchain_libraries() {
    let files = Files::new();
    let mut eval = entry(&files, "[<core/main.arc>, <std/main.arc>, <test/main.arc>]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for item in items.iter() {
        assert!(matches!(eval.observe(item).unwrap(), View::Record(_)));
    }
}

#[test]
fn test_library_constructs_cases_with_deferred_checks_and_shared_arguments() {
    let files = Files::new();
    let mut eval = entry(
        &files,
        "[
            (decipher test.assert(true)).check,
            (decipher test.assert(false)).check,
            (decipher test.equal(1 / 3, 2 / 6)).check,
            comparison.check,
            comparison.details.actual == token,
            comparison.details.expected == other,
            test.assert(1 / 0),
        ] where {
            test = <test/main.arc>,
            token = arcanum null,
            other = arcanum null,
            comparison = decipher test.equal(token, other),
        }",
    );
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (i, expected) in [true, false, true, false, true, true]
        .into_iter()
        .enumerate()
    {
        let view = eval.observe(items.get(i).unwrap()).unwrap();
        assert!(
            matches!(view, View::Boolean(value) if value == expected),
            "{i}"
        );
    }
    let View::Arcanum(case) = eval.observe(items.get(6).unwrap()).unwrap() else {
        panic!()
    };
    let View::Record(payload) = eval.observe(case.payload()).unwrap() else {
        panic!()
    };
    let error = eval.observe(payload.get("check").unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
}

#[test]
fn an_embedder_can_supply_roots_without_manifest_discovery() {
    use arcana_resolver::{Dependencies, Dependency, Error};
    use std::path::PathBuf;

    struct Mapping(PathBuf);

    impl Dependencies for Mapping {
        fn dependency(&mut self, directory: &Path, name: &str) -> Result<Dependency, Error> {
            // Only the demanded reference needs a mapping.
            assert_eq!(directory, self.0.join("app"));
            assert_eq!(name, "model");
            Ok(Dependency::Directory(self.0.join("data")))
        }
    }

    let files = Files::new();
    files.write("app/arcana.toml", "broken");
    files.write(
        "app/query",
        "if true then <model/earth> == <../data/earth> else <unused/x>",
    );
    files.write("data/earth", "arcanum true");
    let path = files.path("app/query");
    let mapping = Mapping(files.path("").canonicalize().unwrap());
    let mut eval = load_with(&path, mapping).unwrap();
    assert!(matches!(
        eval.observe(eval.root()).unwrap(),
        View::Boolean(true)
    ));

    let mut files_only = arcana::load(path).unwrap();
    let error = files_only.observe(files_only.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Dependency);
}

#[test]
fn a_bare_file_name_has_no_implicit_local_fallback() {
    let files = Files::new();
    files.write("app/earth.arc", "true");
    files.write("app/geo/earth.arc", "true");
    files.write("app/arcana.toml", "");
    let mut eval = entry(
        &files,
        "[<earth.arc>, <geo/earth.arc>, <./earth.arc>, <./geo/earth.arc>]",
    );
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut observe = |i| eval.observe(items.get(i).unwrap());
    assert_eq!(observe(0).unwrap_err().kind(), ErrorKind::InvalidReference);
    assert_eq!(observe(1).unwrap_err().kind(), ErrorKind::Dependency);
    for i in [2, 3] {
        assert!(matches!(observe(i).unwrap(), View::Boolean(true)));
    }
}
