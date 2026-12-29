use std::fs;
use std::path::{Path, PathBuf};

use arcana_project::{Projects, init};
use arcana_resolver::{Dependencies, Dependency, Error, Native, Resolver, Target};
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
    let error = init(&target).unwrap_err();
    assert_eq!(error.path(), files.manifest);
    assert_eq!(error.io_error().kind(), std::io::ErrorKind::AlreadyExists);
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
    assert_eq!(
        projects.dependency(&source, "geo").unwrap(),
        Dependency::Directory(mars)
    );
    assert_eq!(
        projects.dependency(&outer, "geo").unwrap(),
        Dependency::Directory(earth)
    );
    let error = projects.dependency(&source, "outer_only").unwrap_err();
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
    assert_eq!(
        projects.dependency(&app, "é").unwrap(),
        Dependency::Directory(target)
    );
}

#[test]
fn toolchain_roots_bypass_project_discovery() {
    let temp = tempdir().unwrap();
    let mut projects = Projects::new(temp.path());
    let standalone = temp.path().canonicalize().unwrap();
    let broken = project(temp.path().join("broken"), "INVALID");
    for name in ["core", "std", "test"] {
        let root = project(temp.path().join(name), "");
        for dir in [&standalone, &broken] {
            assert_eq!(
                projects.dependency(dir, name).unwrap(),
                Dependency::Directory(root.clone())
            );
        }
    }
    assert!(matches!(
        projects.dependency(&broken, "other"),
        Err(Error::Manifest { .. })
    ));
}

#[test]
fn only_the_configured_core_project_supplies_native_units() {
    let temp = tempdir().unwrap();
    let libraries = temp.path().join("lib");
    let core = project(libraries.join("core"), "");
    let nested = project(core.join("nested"), "");
    let source = core.join("src");
    fs::create_dir(&source).unwrap();
    let mut resolver = Resolver::new(Projects::new(&libraries));
    for directory in [&core, &source] {
        assert_eq!(
            resolver.resolve(directory, "native/type").unwrap(),
            Target::Native(Native::Type)
        );
    }
    for directory in [
        nested,
        project(libraries.join("std"), ""),
        project(libraries.join("test"), ""),
        project(temp.path().join("core"), ""),
        temp.path().canonicalize().unwrap(),
    ] {
        assert!(matches!(
            resolver.resolve(&directory, "native/type"),
            Err(Error::Dependency(_))
        ));
    }
}

#[test]
fn other_projects_can_bind_native_to_a_directory_even_without_a_toolchain() {
    let temp = tempdir().unwrap();
    let libraries = temp.path().join("lib");
    let core = project(libraries.join("core"), "");
    let app = project(core.join("app"), "dependencies.native.path = 'local'");
    let local = project(app.join("local"), "");
    fs::write(local.join("type"), "1").unwrap();
    for root in [libraries, temp.path().join("missing")] {
        let mut resolver = Resolver::new(Projects::new(root));
        assert_eq!(
            resolver.resolve(&app, "native/type").unwrap(),
            Target::File(local.join("type").into())
        );
    }
}

#[cfg(unix)]
#[test]
fn the_canonical_origin_decides_native_access_through_symbolic_links() {
    use std::os::unix::fs::symlink;

    let temp = tempdir().unwrap();
    let core = project(temp.path().join("foundation"), "");
    let app = project(temp.path().join("app"), "");
    symlink(&core, temp.path().join("core")).unwrap();
    fs::write(core.join("real"), "").unwrap();
    fs::write(app.join("real"), "").unwrap();
    symlink(core.join("real"), app.join("inside")).unwrap();
    symlink(app.join("real"), core.join("outside")).unwrap();

    let mut resolver = Resolver::new(Projects::new(temp.path()));
    let mut resolve = |file: PathBuf| {
        let origin = resolver.file(&file).unwrap();
        resolver.resolve(origin.parent().unwrap(), "native/type")
    };
    assert_eq!(
        resolve(app.join("inside")).unwrap(),
        Target::Native(Native::Type),
    );
    assert!(matches!(
        resolve(core.join("outside")),
        Err(Error::Dependency(_))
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
    assert_eq!(
        projects.dependency(&app, "yes").unwrap(),
        Dependency::Directory(other.clone())
    );
    assert!(matches!(
        projects.dependency(&other, "no"),
        Err(Error::Manifest { .. })
    ));
    assert!(matches!(
        projects.dependency(&app, "no"),
        Err(Error::Dependency(_))
    ));
    init(&sub).unwrap();
    assert!(matches!(
        projects.dependency(&app, "no"),
        Err(Error::Dependency(_))
    ));
    assert_eq!(
        Projects::new(temp.path()).dependency(&app, "no").unwrap(),
        Dependency::Directory(sub)
    );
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
        projects.dependency(&app, "missing"),
        Err(Error::Io(_))
    ));
    let late = project(app.join("late"), "");
    project(app.clone(), "invalid");
    assert!(matches!(
        projects.dependency(&app, "missing"),
        Err(Error::Io(_))
    ));
    assert_eq!(
        projects.dependency(&app, "geo").unwrap(),
        Dependency::Directory(late)
    );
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
        assert!(matches!(error, Error::Io(err) if err.path() == directory.join("arcana.toml")));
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
        ("dependencies.test.path = '.'", "test"),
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
    assert_eq!(
        projects.dependency(&app, "ok").unwrap(),
        Dependency::Directory(world)
    );
    for (name, spelling) in [("bad", "world/a/.."), ("file", "world/a")] {
        let Error::Io(err) = projects.dependency(&app, name).unwrap_err() else {
            panic!("expected a directory error for {name}");
        };
        assert_eq!(err.path().as_os_str(), app.join(spelling).as_os_str());
    }
}

#[test]
fn formatting_and_dependency_settings_are_checked_independently() {
    use arcana_project::FormatSettings;

    let temp = tempdir().unwrap();
    let outer = project(temp.path().join("outer"), "fmt.line_width = 50");
    let nested = project(
        outer.join("nested"),
        "dependencies = false\n[fmt]\nindent_width = 0x02",
    );
    let mut projects = Projects::default();
    let root = projects.nearest_root(&nested).unwrap().unwrap();
    assert_eq!(root, nested);
    let settings = FormatSettings::read(root).unwrap();
    assert_eq!(settings.line_width, None);
    assert_eq!(settings.indent_width.unwrap().get(), 2);
    assert!(projects.discover(root).is_err());

    for (input, token) in [
        ("fmt = 42", "42"),
        ("[fmt]\nwidth = 80", "width"),
        ("[fmt]\nindent_width = -1", "-1"),
        ("fmt.indent_width = 256", "256"),
        ("fmt.line_width = 0", "0"),
        ("fmt.line_width = 65_536", "65_536"),
        ("fmt.line_width = '80'", "'80'"),
        ("fmt.line_width = 80.0", "80.0"),
    ] {
        project(
            nested.clone(),
            format!("dependencies.app.path = '.'\n{input}"),
        );
        let mut projects = Projects::default();
        assert_eq!(
            projects.dependency(&nested, "app").unwrap(),
            Dependency::Directory(nested.clone())
        );
        let Error::Manifest {
            diagnostic,
            text: Some(text),
            ..
        } = FormatSettings::read(&nested).unwrap_err()
        else {
            panic!("{input}")
        };
        assert_eq!(text.slice(diagnostic.range), Some(token), "{input}");
    }
}
