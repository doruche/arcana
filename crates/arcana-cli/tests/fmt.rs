pub mod support;

use std::fs;
use std::path::Path;

use support::{checked, cli, run};
use tempfile::tempdir;

fn project(root: &Path, settings: &str) {
    fs::create_dir_all(root).unwrap();
    fs::write(root.join("arcana.toml"), settings).unwrap();
}

#[test]
fn stdin_uses_the_current_project_and_keeps_output_plain() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    project(root, "[fmt]\nline_width = 6\nindent_width = 2");
    let format =
        |args: &[&str], input: &[u8], status| checked(cli(args).current_dir(root), input, status);
    let source = b"[abc,def]";
    let (out, err) = format(&["fmt", "--color=always", "-"], source, 0);
    assert_eq!(out, "[\n  abc,\n  def,\n]\n");
    assert!(err.is_empty());
    let check = ["fmt", "--check", "-"];
    assert_eq!(
        format(&check, source, 1),
        ("<stdin>\n".into(), String::new())
    );
    assert_eq!(format(&check, out.as_bytes(), 0), Default::default());
    let (out, _) = format(&["fmt", "--line-width", "50", "-"], source, 0);
    assert_eq!(out, "[abc, def]\n");
    let (out, err) = format(&["fmt", "-"], b"1 +", 1);
    assert!(out.is_empty());
    assert!(err.starts_with("<stdin>:1:4: error:"));
    for args in [
        ["fmt", "-", "main.arc"],
        ["fmt", "--indent-width=0", "-"],
        ["fmt", "--line-width=65536", "-"],
    ] {
        assert_eq!(run(root, &args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn project_walk_includes_unreferenced_sources_and_stops_at_boundaries() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    let app = root.join("app");
    project(&app, "dependencies.broken = false");
    project(&app.join("other"), "malformed!");
    fs::create_dir_all(app.join("src")).unwrap();
    let included = ["app/main.arc", "app/src/unused.arc"];
    let excluded = [
        "app/other/main.arc",
        "app/.private/cache.arc",
        "app/.hidden.arc",
        "app/target/debug/generated.arc",
        "app/readme.txt",
        "world.arc",
    ];
    for name in included.into_iter().chain(excluded) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x+<../world.arc>").unwrap();
    }
    assert_eq!(run(root, &["fmt"]).status.code(), Some(1));
    let output = run(&app.join("src"), &["fmt", "--check"]);
    assert_eq!(output.status.code(), Some(1));
    let list = String::from_utf8(output.stdout).unwrap();
    assert_eq!(list.lines().count(), 2);
    for (line, name) in list.lines().zip(included) {
        assert!(line.ends_with(name));
        assert_eq!(fs::read(root.join(name)).unwrap(), b"x+<../world.arc>");
    }
    let output = run(&app.join("src"), &["fmt"]);
    assert!(output.status.success(), "{output:?}");
    assert!(output.stdout.is_empty());
    for name in included {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"x + <../world.arc>\n");
    }
    for name in excluded {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"x+<../world.arc>");
    }
    assert!(run(&app, &["fmt", "--check"]).status.success());
}

#[test]
fn explicit_files_choose_independent_settings_and_allow_standalone_inputs() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    project(&root.join("app"), "fmt.indent_width = 2");
    project(&root.join("app/lib"), "");
    for name in ["app/main.arc", "app/lib/main.arc", "single"] {
        fs::write(root.join(name), "[x,]").unwrap();
    }
    let files = [
        "app/main.arc",
        "./app/main.arc",
        "app/lib/main.arc",
        "single",
    ];
    let mut args = vec!["fmt", "--check"];
    args.extend(files);
    let changes = run(root, &args);
    assert_eq!(changes.status.code(), Some(1));
    assert_eq!(changes.stdout, b"app/main.arc\napp/lib/main.arc\nsingle\n");
    args.remove(1);
    assert!(run(root, &args).status.success());
    assert_eq!(fs::read(root.join(files[0])).unwrap(), b"[\n  x,\n]\n");
    for file in &files[2..] {
        assert_eq!(fs::read(root.join(file)).unwrap(), b"[\n    x,\n]\n");
    }
    args.push("--indent-width=3");
    assert!(run(root, &args).status.success());
    for file in files {
        assert_eq!(fs::read(root.join(file)).unwrap(), b"[\n   x,\n]\n");
    }
}

#[test]
fn input_errors_are_reported_before_any_replacement() {
    let temp = tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("ready.arc"), "1+2").unwrap();
    fs::write(root.join("bad.arc"), "x where {").unwrap();
    fs::write(root.join("bytes.arc"), [0xff]).unwrap();
    project(&root.join("app"), "[fmt]\nindent_width = -1");
    fs::write(root.join("app/main.arc"), "[1,]").unwrap();
    fs::write(root.join("app/other.arc"), "null").unwrap();
    let (out, err) = checked(
        cli(&[
            "fmt",
            "ready.arc",
            "bad.arc",
            "bytes.arc",
            "app/main.arc",
            "app/other.arc",
            "missing.arc",
            "app",
        ])
        .current_dir(root),
        &[],
        1,
    );
    assert!(out.is_empty());
    for message in [
        "bad.arc:1:10",
        "bytes.arc:0..1",
        "arcana.toml:2:16",
        "missing.arc",
        "regular file",
    ] {
        assert!(err.contains(message), "{message} in {err}");
    }
    assert_eq!(err.matches("arcana.toml:2:16").count(), 1);
    assert_eq!(fs::read(root.join("ready.arc")).unwrap(), b"1+2");
    assert_eq!(fs::read(root.join("bad.arc")).unwrap(), b"x where {");
    assert_eq!(fs::read(root.join("bytes.arc")).unwrap(), [0xff]);
}

#[cfg(unix)]
#[test]
fn project_walk_skips_links_and_explicit_paths_preserve_them() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    let temp = tempdir().unwrap();
    let root = temp.path();
    project(&root.join("app"), "");
    project(&root.join("other"), "fmt.indent_width = 2");
    let source = root.join("other/source.arc");
    fs::write(&source, "[a,]").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o750)).unwrap();
    let alias = root.join("app/alias.arc");
    symlink("../other/source.arc", &alias).unwrap();
    symlink("..", root.join("app/cycle")).unwrap();
    assert!(run(&root.join("app"), &["fmt"]).status.success());
    assert_eq!(fs::read(&source).unwrap(), b"[a,]");
    let args = ["fmt", "app/alias.arc"];
    assert!(run(root, &args).status.success());
    assert!(alias.is_symlink());
    assert_eq!(fs::read(&source).unwrap(), b"[\n  a,\n]\n");
    let metadata = source.metadata().unwrap();
    assert_eq!(metadata.mode() & 0o777, 0o750);
    assert!(run(root, &args).status.success());
    assert_eq!(source.metadata().unwrap().ino(), metadata.ino());

    fs::write(&source, "[x,]").unwrap();
    fs::hard_link(&source, root.join("other/second")).unwrap();
    assert_eq!(run(root, &args).status.code(), Some(1));
    assert_eq!(fs::read(&source).unwrap(), b"[x,]");
}

#[cfg(unix)]
#[test]
fn unwritable_input_prevents_the_batch_and_leaves_no_temporary_files() {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempdir().unwrap();
    let root = temp.path();
    let second = root.join("second");
    fs::write(root.join("first"), "1+2").unwrap();
    fs::write(&second, "3+4").unwrap();
    for mode in [0o444, 0o420] {
        fs::set_permissions(&second, fs::Permissions::from_mode(mode)).unwrap();
        // A privileged test process may have write access despite the mode.
        if mode == 0o420 && fs::File::options().write(true).open(&second).is_ok() {
            continue;
        }
        let args = ["fmt", "first", "second"];
        assert_eq!(run(root, &args).status.code(), Some(1));
        assert_eq!(fs::read(root.join("first")).unwrap(), b"1+2");
        assert_eq!(fs::read(&second).unwrap(), b"3+4");
        assert_eq!(fs::read_dir(root).unwrap().count(), 2);
    }
}
