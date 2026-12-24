use std::fs;
use std::path::{Path, PathBuf};

use arcana_project::{Projects, init};
use arcana_resolver::{Dependencies, Error};
use tempfile::tempdir;

fn project(path: PathBuf, contents: impl AsRef<[u8]>) -> PathBuf {
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("arcana.toml"), contents).unwrap();
    path.canonicalize().unwrap()
}

#[test]
fn initialization_preserves_existing_sources_and_marks_new_boundaries() {
    let temp = tempdir().unwrap();
    let outer = project(temp.path().join("outer"), "[dependencies]");
    let target = outer.join("nested/examples");
    let files = init(&target).unwrap();
    assert_eq!(files.parent.unwrap(), outer.join("arcana.toml"));
    assert_eq!(files.manifest, target.join("arcana.toml"));
    assert_eq!(
        fs::read_to_string(&files.manifest).unwrap(),
        "[dependencies]\n"
    );
    assert_eq!(fs::read_dir(&target).unwrap().count(), 1);

    let source = target.join("main.arc");
    fs::write(&source, "123").unwrap();
    fs::write(&files.manifest, "# custom").unwrap();
    assert!(matches!(init(&target), Err(Error::Io { error, .. })
        if error.kind() == std::io::ErrorKind::AlreadyExists));
    assert_eq!(fs::read_to_string(&files.manifest).unwrap(), "# custom");
    fs::remove_file(&files.manifest).unwrap();
    init(&target).unwrap();
    assert_eq!(fs::read_to_string(source).unwrap(), "123");
}

#[test]
fn only_the_nearest_project_supplies_names_and_relative_paths() {
    let temp = tempdir().unwrap();
    let outer = project(
        temp.path().join("outer"),
        "[dependencies]\ngeo = { path = 'earth' }\nouter_only.path = 'earth'",
    );
    let earth = project(outer.join("earth"), "");
    let mars = project(outer.join("mars"), "");
    let nested = project(outer.join("nested"), "[dependencies.geo]\npath = '../mars'");
    let source = nested.join("src/sub");
    fs::create_dir_all(&source).unwrap();
    let mut projects = Projects::new(temp.path());
    assert_eq!(projects.discover(&source).unwrap().unwrap().root, nested);
    assert_eq!(projects.root(&source, "geo").unwrap(), mars);
    assert_eq!(projects.root(&outer, "geo").unwrap(), earth);
    let error = projects.root(&source, "outer_only").unwrap_err();
    assert!(matches!(error, Error::Dependency(_)));
    assert!(error.to_string().contains("outer_only"));
    assert!(
        error
            .to_string()
            .contains(nested.join("arcana.toml").to_string_lossy().as_ref())
    );
}

#[test]
fn dependency_names_compare_in_nfc_and_paths_can_be_absolute() {
    let temp = tempdir().unwrap();
    let target = project(temp.path().join("earth"), "");
    let app = project(
        temp.path().join("app"),
        format!(
            "\u{feff}[dependencies]\n'e\u{301}' = {{ path = '{}' }}",
            target.display()
        ),
    );
    let mut projects = Projects::new(temp.path());
    assert_eq!(projects.root(&app, "é").unwrap(), target);
}

#[test]
fn toolchain_roots_bypass_project_discovery() {
    let temp = tempdir().unwrap();
    let core = project(temp.path().join("core"), "");
    let std = project(temp.path().join("std"), "");
    let mut projects = Projects::new(temp.path());
    let standalone = temp.path().canonicalize().unwrap();
    let broken = project(temp.path().join("broken"), "INVALID");
    for dir in [&standalone, &broken] {
        assert_eq!(projects.root(dir, "core").unwrap(), core);
        assert_eq!(projects.root(dir, "std").unwrap(), std);
    }
    assert!(matches!(
        projects.root(&broken, "other"),
        Err(Error::Manifest { .. })
    ));
}

#[test]
fn the_target_must_have_its_own_manifest_but_its_dependencies_are_lazy() {
    let temp = tempdir().unwrap();
    let app = project(
        temp.path().join("app"),
        "[dependencies]\nno = { path = 'sub' }\nyes = { path = 'other' }",
    );
    let other = project(app.join("other"), "malformed");
    let sub = app.join("sub");
    fs::create_dir(&sub).unwrap();
    let mut projects = Projects::new(temp.path());
    assert_eq!(projects.root(&app, "yes").unwrap(), other);
    assert!(matches!(
        projects.root(&other, "no"),
        Err(Error::Manifest { .. })
    ));
    assert!(matches!(
        projects.root(&app, "no"),
        Err(Error::Dependency(_))
    ));
    init(&sub).unwrap();
    assert!(matches!(
        projects.root(&app, "no"),
        Err(Error::Dependency(_))
    ));
    assert_eq!(Projects::new(temp.path()).root(&app, "no").unwrap(), sub);
}

#[test]
fn local_lookups_retain_the_first_target_and_manifest_results() {
    let temp = tempdir().unwrap();
    let app = project(
        temp.path().join("app"),
        "[dependencies]\ngeo = { path = './late' }\nmissing = { path = 'late' }",
    );
    let mut projects = Projects::new(temp.path());
    assert!(matches!(
        projects.root(&app, "missing"),
        Err(Error::Io { .. })
    ));
    let late = project(app.join("late"), "");
    project(app.clone(), "invalid");
    assert!(matches!(
        projects.root(&app, "missing"),
        Err(Error::Io { .. })
    ));
    assert_eq!(projects.root(&app, "geo").unwrap(), late);
    let mut retry = Projects::new(temp.path());
    assert!(matches!(retry.discover(&app), Err(Error::Manifest { .. })));
    project(app.clone(), "");
    assert!(matches!(retry.discover(&app), Err(Error::Manifest { .. })));
    assert!(
        Projects::new(temp.path())
            .discover(&app)
            .unwrap()
            .unwrap()
            .dependencies
            .is_empty()
    );
}

#[cfg(unix)]
#[test]
fn malformed_boundaries_never_expose_an_enclosing_project() {
    use std::os::unix::fs::symlink;

    let temp = tempdir().unwrap();
    let outer = project(temp.path().join("outer"), "");
    let missing = outer.join("link");
    let folder = outer.join("folder");
    fs::create_dir_all(folder.join("arcana.toml")).unwrap();
    fs::create_dir(&missing).unwrap();
    symlink("missing", missing.join("arcana.toml")).unwrap();
    let mut projects = Projects::new(temp.path());
    for directory in [missing, folder] {
        let error = projects.discover(&directory).unwrap_err();
        assert!(matches!(error, Error::Io { path, .. } if path == directory.join("arcana.toml")));
    }
}

fn invalid(dir: &Path, input: impl AsRef<[u8]>) -> Error {
    let root = project(dir.join("app"), input);
    let mut projects = Projects::new(dir);
    projects.discover(&root).unwrap_err()
}

#[test]
fn schema_errors_refer_to_the_original_manifest_bytes() {
    let temp = tempdir().unwrap();
    for (input, token) in [
        ("[dependencis]", "dependencis"),
        ("dependencies = 1", "1"),
        ("dependencies.a = 'path'", "'path'"),
        ("dependencies.a = {}", "{}"),
        ("dependencies.a.path = 4", "4"),
        ("dependencies.a.path = ''", "''"),
        ("dependencies.a.path = \"x\\u0000y\"", "\"x\\u0000y\""),
        ("dependencies.a = {path = '.', git = 'github'}", "git"),
        ("dependencies.foo-bar.path = '.'", "foo-bar"),
        ("dependencies.where.path = '.'", "where"),
        ("dependencies.core.path = '.'", "core"),
        ("\u{feff}[dependencies]\r\nstd = {path = '.'}", "std"),
    ] {
        let Error::Manifest {
            path,
            diagnostic,
            text: Some(text),
        } = invalid(temp.path(), input)
        else {
            panic!("{input}");
        };
        assert!(path.ends_with("app/arcana.toml"));
        assert_eq!(text.as_str(), input);
        assert_eq!(text.slice(diagnostic.range), Some(token), "{input}");
    }
    let Error::Manifest {
        diagnostic,
        text: None,
        ..
    } = invalid(temp.path(), b"# ok\n\xff")
    else {
        panic!();
    };
    assert_eq!(diagnostic.range, 5..6);
}

#[test]
fn normalized_duplicates_show_both_locations_in_declaration_order() {
    let temp = tempdir().unwrap();
    let error = invalid(
        temp.path(),
        "[dependencies]\n'é'.path='.'\n'e\u{301}'.path='.'",
    );
    let Error::Manifest {
        diagnostic,
        text: Some(text),
        ..
    } = error
    else {
        panic!();
    };
    assert_eq!(text.slice(diagnostic.range), Some("'e\u{301}'"));
    assert_eq!(text.slice(diagnostic.notes[0].range.clone()), Some("'é'"));
}

#[test]
fn a_dependency_root_must_be_a_directory_as_spelled() {
    let temp = tempdir().unwrap();
    let app = project(
        temp.path().join("app"),
        "dependencies.ok.path = 'world'
dependencies.bad.path = 'world/a/..'
dependencies.file.path = 'world/a'",
    );
    let world = project(app.join("world"), "");
    fs::write(world.join("a"), "42").unwrap();
    let mut projects = Projects::new(temp.path());
    assert_eq!(projects.root(&app, "ok").unwrap(), world);
    for (name, spelling) in [("bad", "world/a/.."), ("file", "world/a")] {
        let Error::Io { path, .. } = projects.root(&app, name).unwrap_err() else {
            panic!("expected a directory error for {name}");
        };
        assert_eq!(path.as_os_str(), app.join(spelling).as_os_str());
    }
}
