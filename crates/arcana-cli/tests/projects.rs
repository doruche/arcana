use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

fn run(directory: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_arcana"))
        .env_remove("CLICOLOR_FORCE")
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap()
}

fn resolved(directory: &Path, args: &[&str], target: &Path) {
    let output = run(directory, args);
    assert_resolved(output, target);
}

fn assert_resolved(output: Output, target: &Path) {
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", target.canonicalize().unwrap().display())
    );
}

#[test]
fn init_preserves_sources_warns_about_nested_projects_and_refuses_overwrite() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("existing.arc"), "42").unwrap();
    let output = run(root, &["init"]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(fs::read(root.join("existing.arc")).unwrap(), b"42");
    assert!(!root.join("main.arc").exists());
    let manifest = root.join("arcana.toml");
    assert_eq!(fs::read(&manifest).unwrap(), b"[dependencies]\n");

    let nested = run(root, &["init", "sub/project"]);
    assert!(nested.status.success(), "{nested:?}");
    assert!(root.join("sub/project/arcana.toml").is_file());
    let warning = String::from_utf8(nested.stderr).unwrap();
    assert!(warning.contains("warning:"));
    assert!(warning.contains(&manifest.canonicalize().unwrap().display().to_string()));

    fs::write(&manifest, "# keep me").unwrap();
    let repeated = run(root, &["init", "."]);
    assert_eq!(repeated.status.code(), Some(1));
    assert!(repeated.stdout.is_empty());
    assert!(
        String::from_utf8(repeated.stderr)
            .unwrap()
            .contains("arcana.toml")
    );
    assert_eq!(fs::read(manifest).unwrap(), b"# keep me");
}

#[test]
fn resolve_uses_the_origin_for_both_files_and_dependency_names_without_parsing_source() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::create_dir_all(root.join("app/src")).unwrap();
    fs::create_dir(root.join("world")).unwrap();
    fs::write(
        root.join("app/arcana.toml"),
        "[dependencies]\ngeo = { path = '../world' }\n",
    )
    .unwrap();
    fs::write(root.join("world/arcana.toml"), "").unwrap();
    fs::write(root.join("app/src/main.arc"), "1 +").unwrap();
    fs::write(root.join("world/earth.arc"), [0xff]).unwrap();
    fs::write(root.join("app/src/ local"), "0").unwrap();
    resolved(
        &root.join("app/src"),
        &["resolve", "<geo/earth.arc>"],
        &root.join("world/earth.arc"),
    );
    for (reference, target) in [
        ("<geo/earth.arc>", "world/earth.arc"),
        ("<./ local>", "app/src/ local"),
    ] {
        resolved(
            root,
            &["resolve", "--from", "app/src/main.arc", reference],
            &root.join(target),
        );
    }
}

#[cfg(unix)]
#[test]
fn resolve_from_a_symlink_uses_the_target_directory_and_its_nearest_project() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::create_dir_all(root.join("lib/nested/src")).unwrap();
    for dir in ["", "lib", "lib/nested"] {
        let base = root.join(dir);
        fs::write(base.join("arcana.toml"), "dependencies.here.path = '.'").unwrap();
        fs::write(base.join("token"), "0").unwrap();
    }
    fs::write(root.join("lib/nested/src/main.arc"), "<here/token>").unwrap();
    fs::write(root.join("lib/nested/src/sibling"), "0").unwrap();
    std::os::unix::fs::symlink("lib/nested/src/main.arc", root.join("alias")).unwrap();
    for (reference, expected) in [
        ("<./sibling>", "lib/nested/src/sibling"),
        ("<here/token>", "lib/nested/token"),
    ] {
        resolved(
            root,
            &["resolve", "--from", "alias", reference],
            &root.join(expected),
        );
    }
}

#[test]
fn resolve_finds_toolchain_libraries_without_a_manifest() {
    let directory = tempdir().unwrap();
    for name in ["core", "std", "test"] {
        let file = format!("{name}/main.arc");
        resolved(
            directory.path(),
            &["resolve", &format!("<{file}>")],
            &arcana_project::library_root().join(file),
        );
    }
}

#[test]
fn resolve_prints_native_names_only_for_the_core_project() {
    let directory = tempdir().unwrap();
    let app = directory.path();
    fs::write(app.join("arcana.toml"), "").unwrap();
    let core = arcana_project::library_root().join("core");
    for reference in ["<native/type>", "<native/list/generate>"] {
        let args = ["resolve", "--color=always", "--from", "main.arc", reference];
        let output = run(&core, &args);
        assert!(output.status.success(), "{output:?}");
        assert_eq!(output.stdout, format!("{reference}\n").as_bytes());
        assert!(output.stderr.is_empty());
        let output = run(app, &["resolve", reference]);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains("undeclared dependency 'native'")
        );
    }
    let output = run(&core, &["resolve", "<native/unknown>"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("unknown native unit '<native/unknown>'")
    );
    fs::write(app.join("arcana.toml"), "dependencies.native.path = '.'").unwrap();
    fs::write(app.join("type"), "42").unwrap();
    resolved(app, &["resolve", "<native/type>"], &app.join("type"));
}

fn stage_sources(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for file in from.read_dir().unwrap() {
        let file = file.unwrap();
        let path = file.path();
        let target = to.join(file.file_name());
        if file.file_type().unwrap().is_dir() {
            stage_sources(&path, &target);
        } else if file.file_name() == "arcana.toml" || path.extension().is_some_and(|e| e == "arc")
        {
            fs::copy(path, target).unwrap();
        }
    }
}

#[test]
fn installed_cli_locates_libraries_relative_to_the_executable() {
    let install = tempdir().unwrap();
    let caller = tempdir().unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_arcana"));
    let bin = install.path().join("bin");
    fs::create_dir(&bin).unwrap();
    let installed = bin.join(binary.file_name().unwrap());
    fs::copy(binary, &installed).unwrap();
    let libraries = install.path().join("lib/arcana");
    let checkout = arcana_project::library_root();
    stage_sources(&checkout, &libraries);
    for name in ["core", "std", "test"] {
        let target = libraries.join(name).join("main.arc");
        let output = Command::new(&installed)
            .env_remove("CLICOLOR_FORCE")
            .current_dir(caller.path())
            .args(["resolve", &format!("<{name}/main.arc>")])
            .output()
            .unwrap();
        assert_resolved(output, &target);
        let output = Command::new(&installed)
            .env_remove("CLICOLOR_FORCE")
            .current_dir(caller.path())
            .args(["resolve", "--from"])
            .arg(&target)
            .arg("<native/type>")
            .output()
            .unwrap();
        if name == "core" {
            assert!(output.status.success(), "{output:?}");
            assert_eq!(output.stdout, b"<native/type>\n");
        } else {
            assert_eq!(output.status.code(), Some(1));
            assert!(output.stdout.is_empty());
        }
    }
    // Even an identical copy of the core project has a different origin.
    let output = Command::new(&installed)
        .current_dir(caller.path())
        .args(["resolve", "--from"])
        .arg(checkout.join("core/main.arc"))
        .arg("<native/type>")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");

    // The same spelling names a local file at the argument and the
    // runtime's type function inside the installed core library.
    fs::write(
        caller.path().join("arcana.toml"),
        "dependencies.native.path = '.'",
    )
    .unwrap();
    fs::write(caller.path().join("type"), "42").unwrap();
    fs::write(
        caller.path().join("suite.arc"),
        r#"{
            kind: test.equal(<core/main.arc>.type(<native/type>), "number"),
            graph: test.equal(
                std.graph.reachable(root, std.references.targets),
                [root, next],
            ),
        } where {
            test = <test/main.arc>,
            std = <std/main.arc>,
            root = arcanum { links: [next, next] },
            next = arcanum root,
        }"#,
    )
    .unwrap();
    let output = Command::new(&installed)
        .current_dir(caller.path())
        .args(["test", "suite.arc", "--color=never", "-q"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(output.stdout, b"2 passed, 0 failed\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn resolve_expects_one_reference_and_reports_resolution_errors_on_stderr() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("ok"), "42").unwrap();
    fs::write(root.join("arcana.toml"), "").unwrap();
    for args in [
        &["resolve", "./ok"][..],
        &["resolve", "<./ok"],
        &["resolve", "<./ok> "],
        &["resolve", "<./ok><./ok>"],
        &["resolve", "<./missing>"],
        &["resolve", "<unknown/ok>"],
        &["resolve", "--from", "missing", "<./ok>"],
        &["resolve", "--from", ".", "<./ok>"],
    ] {
        let output = run(root, args);
        assert_eq!(output.status.code(), Some(1), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn check_and_inspect_leave_resolution_to_an_explicit_request() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::write(root.join("arcana.toml"), "[dependencies").unwrap();
    fs::write(root.join("main.arc"), "<missing/target.arc>").unwrap();
    let check = run(root, &["check", "main.arc"]);
    assert!(check.status.success(), "{check:?}");
    assert!(check.stdout.is_empty());
    assert!(check.stderr.is_empty());
    let ir = run(root, &["inspect", "ir", "main.arc"]);
    assert!(ir.status.success(), "{ir:?}");
    assert!(
        String::from_utf8(ir.stdout)
            .unwrap()
            .contains("missing/target.arc")
    );
    let resolve = run(root, &["resolve", "<missing/target.arc>"]);
    assert_eq!(resolve.status.code(), Some(1));
    assert!(resolve.stdout.is_empty());
    assert!(
        String::from_utf8(resolve.stderr)
            .unwrap()
            .contains("arcana.toml")
    );
}
