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

#[test]
fn new_creates_a_model_and_test_under_a_fresh_project_boundary() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    let outer = root.join("arcana.toml");
    fs::write(&outer, "").unwrap();

    let output = run(root, &["new", "models/earth"]);
    assert!(output.status.success(), "{output:?}");
    let warning = String::from_utf8(output.stderr).unwrap();
    assert!(warning.contains("warning:"));
    assert!(warning.contains(&outer.canonicalize().unwrap().display().to_string()));

    let project = root.join("models/earth");
    let manifest = project.join("arcana.toml");
    assert_eq!(fs::read(&manifest).unwrap(), b"[dependencies]\n");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("Created {}\n", manifest.canonicalize().unwrap().display())
    );
    for file in ["main.arc", "tests/main.arc"] {
        let check = run(&project, &["check", file]);
        assert!(check.status.success(), "{check:?}");
    }
}

#[test]
fn new_requires_an_unused_destination_even_for_an_empty_directory() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    assert_eq!(run(root, &["new"]).status.code(), Some(2));
    fs::create_dir(root.join("empty")).unwrap();
    fs::create_dir(root.join("existing")).unwrap();
    fs::write(root.join("existing/main.arc"), "keep").unwrap();
    fs::write(root.join("file"), "keep").unwrap();

    for path in ["empty", "existing", "file", "missing/.."] {
        let output = run(root, &["new", path]);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8(output.stderr).unwrap().contains(path));
    }
    assert_eq!(fs::read_dir(root.join("empty")).unwrap().count(), 0);
    assert_eq!(fs::read_dir(root.join("existing")).unwrap().count(), 1);
    assert_eq!(fs::read(root.join("existing/main.arc")).unwrap(), b"keep");
    assert_eq!(fs::read(root.join("file")).unwrap(), b"keep");
    assert!(!root.join("missing").exists());
}

#[test]
fn an_invalid_parent_boundary_leaves_the_destination_available_for_retry() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::create_dir(root.join("arcana.toml")).unwrap();
    let output = run(root, &["new", "child"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("arcana.toml")
    );
    assert!(!root.join("child").exists());
}

#[cfg(unix)]
#[test]
fn new_refuses_a_symlink_to_an_existing_directory() {
    let directory = tempdir().unwrap();
    let root = directory.path();
    fs::create_dir(root.join("existing")).unwrap();
    std::os::unix::fs::symlink("existing", root.join("link")).unwrap();
    let output = run(root, &["new", "link"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(fs::read_dir(root.join("existing")).unwrap().count(), 0);
}
