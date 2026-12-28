mod context;
mod libraries;
mod memory;
mod projects;

use std::fs;
use std::path::PathBuf;

use arcana::{ErrorKind, Evaluation, View, load};

struct Files(tempfile::TempDir);

impl Files {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn write(&self, name: &str, content: impl AsRef<[u8]>) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn entry(&self, source: &str) -> Evaluation {
        self.write("main.arc", source);
        load(self.path("main.arc")).unwrap()
    }

    fn assert_true(&self, source: &str) {
        let mut eval = self.entry(source);
        let view = eval.observe(eval.root()).unwrap();
        assert!(matches!(view, View::Boolean(true)), "{source}: {view:?}");
    }
}

#[test]
fn references_share_a_unit_result_but_calls_are_independent() {
    let files = Files::new();
    files.write("a", "arcanum 1");
    files.write("f", "|| arcanum 1");
    files.assert_true("<./a> == <./a> and <./a> == <././a> and <./f>() != <./f>()");
}

#[cfg(unix)]
#[test]
fn canonical_paths_determine_both_identity_and_relative_lookup() {
    let files = Files::new();
    files.write("dir/a", "arcanum <./label>");
    files.write("dir/label", "true");
    files.write("label", "false");
    std::os::unix::fs::symlink("dir/a", files.path("alias")).unwrap();
    fs::hard_link(files.path("dir/a"), files.path("linked")).unwrap();

    // Reach the unit through its symlink first, before caching the direct path.
    files.assert_true(
        "<./alias> == <./dir/a> and decipher <./alias>
         and <./linked> != <./dir/a> and not decipher <./linked>",
    );
}

#[test]
fn closures_and_delayed_arguments_retain_their_own_unit_and_scope() {
    let files = Files::new();
    files.write("token", "arcanum true");
    files.write("lib/token", "arcanum false");
    files.write(
        "lib/f",
        "|arg| { captured: x, local: <./token>, caller: arg } where { x = <./token> }",
    );
    files.assert_true(
        "r.captured == <./lib/token> and r.local == r.captured
         and r.caller == <./token> and r.caller != r.captured
         where { x = true, r = <./lib/f>(if x then <./token> else null) }",
    );
}

#[test]
fn a_cycle_can_revisit_the_entry_but_cannot_demand_an_unfinished_root() {
    let files = Files::new();
    files.write("bridge", "{ back: <./main.arc> }");
    files.write("one", "<./two>");
    files.write("two", "<./one>");
    let mut eval = files.entry(
        "{ token: arcanum true, through: <./bridge>.back.token, one: <./one>, two: <./two> }",
    );
    let View::Record(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let View::Arcanum(token) = eval.observe(root.get("token").unwrap()).unwrap() else {
        panic!()
    };
    for field in ["one", "two", "one"] {
        let error = eval.observe(root.get(field).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::CyclicDemand);
    }
    let View::Arcanum(through) = eval.observe(root.get("through").unwrap()).unwrap() else {
        panic!()
    };
    assert_eq!(through.identity(), token.identity());
}

#[test]
fn a_demanded_reference_checks_the_whole_target_and_reports_its_locations() {
    let files = Files::new();
    files.write("parse", "1 +");
    files.write("scope", "{ x: y, ok: true }");
    files.write("bytes", b"true //\xff");
    files.write("target.arc", "true");
    files.write(" spaced", "{ answer: true, bad: decipher 0 }");
    let mut eval = files.entry(
        "{ answer: <./ spaced>.answer, bad: <./ spaced>.bad, missing: <./target>,
           parse: <./parse>, scope: <./scope>.ok, bytes: <./bytes> } where { y = true }",
    );
    let View::Record(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let answer = root.get("answer").unwrap();
    assert!(matches!(eval.observe(answer).unwrap(), View::Boolean(true)));
    for (name, kind, range) in [
        ("parse", ErrorKind::Parse, 3..3),
        ("scope", ErrorKind::Static, 5..6),
        ("bytes", ErrorKind::Decode, 7..8),
    ] {
        let error = eval.observe(root.get(name).unwrap()).unwrap_err();
        let target = files.path(name).canonicalize().unwrap();
        assert_eq!(error.kind(), kind, "{error}");
        assert_eq!(error.path(), Some(target.as_path()));
        assert_eq!(error.diagnostics()[0].range, range);
    }
    let missing = eval.observe(root.get("missing").unwrap()).unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::Io);
    let bad = eval.observe(root.get("bad").unwrap()).unwrap_err();
    assert_eq!(bad.kind(), ErrorKind::TypeMismatch);
    assert_eq!(
        bad.path().unwrap(),
        files.path(" spaced").canonicalize().unwrap()
    );
    assert!(matches!(eval.observe(answer).unwrap(), View::Boolean(true)));
}

#[test]
fn files_are_opened_on_first_demand_and_results_last_for_one_evaluation() {
    let files = Files::new();
    let mut eval =
        files.entry("[<./late>, <././late>, <./absent>, <./absent>, <./invalid>, <././invalid>]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut read = |i| eval.observe(items.get(i).unwrap());
    files.write("late", "true");
    assert!(matches!(read(0), Ok(View::Boolean(true))));
    files.write("late", "false");
    assert!(matches!(read(1), Ok(View::Boolean(true))));

    assert_eq!(read(2).unwrap_err().kind(), ErrorKind::Io);
    files.write("absent", "true");
    assert_eq!(read(3).unwrap_err().kind(), ErrorKind::Io);
    files.write("invalid", "unknown");
    assert_eq!(read(4).unwrap_err().kind(), ErrorKind::Static);
    files.write("invalid", "true");
    assert_eq!(read(5).unwrap_err().kind(), ErrorKind::Static);

    files.assert_true("not <./late> and <./absent> and <./invalid>");
}

#[test]
fn file_errors_are_distinct_from_invalid_references_and_memory_has_no_file_access() {
    use std::error::Error as _;

    let files = Files::new();
    assert_eq!(load(files.path("")).unwrap_err().kind(), ErrorKind::Io);
    let missing = load(files.path("missing")).unwrap_err();
    assert!(missing.source().unwrap().is::<std::io::Error>());
    let mut eval = files.entry("[<>, <bad\0path>, <.>]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (index, expected) in [
        ErrorKind::InvalidReference,
        ErrorKind::InvalidReference,
        ErrorKind::Io,
    ]
    .into_iter()
    .enumerate()
    {
        let error = eval.observe(items.get(index).unwrap()).unwrap_err();
        assert_eq!(error.kind(), expected);
    }
    let path = files.path("main.arc");
    let mut memory = arcana::evaluate(format!("<{}>", path.display())).unwrap();
    assert_eq!(
        memory.observe(memory.root()).unwrap_err().kind(),
        ErrorKind::InvalidReference
    );
}

#[test]
fn the_same_file_loaded_twice_has_independent_identities_and_handles() {
    let files = Files::new();
    let mut first = files.entry("arcanum (1 / 0)");
    let mut second = load(files.path("main.arc")).unwrap();
    let View::Arcanum(a) = first.observe(first.root()).unwrap() else {
        panic!()
    };
    let View::Arcanum(b) = second.observe(second.root()).unwrap() else {
        panic!()
    };
    assert_ne!(a.identity(), b.identity());
    assert_eq!(
        second.observe(a.payload()).unwrap_err().kind(),
        ErrorKind::ForeignHandle
    );
}

#[cfg(unix)]
#[test]
fn regular_files_cannot_serve_as_directories_even_after_caching() {
    let files = Files::new();
    files.write("a", "true");
    assert_eq!(load(files.path("a/")).unwrap_err().kind(), ErrorKind::Io);

    let mut eval = files.entry("[<./a>, <./a/>, <./a/.>, <./a/../a>]");
    let View::List(paths) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    assert!(matches!(
        eval.observe(paths.get(0).unwrap()),
        Ok(View::Boolean(true))
    ));
    for value in paths.iter().skip(1) {
        assert_eq!(eval.observe(value).unwrap_err().kind(), ErrorKind::Io);
    }
}

#[test]
fn failure_to_locate_a_path_does_not_reserve_a_canonical_target() {
    for (first, second) in [("./missing", "././missing"), ("././missing", "./missing")] {
        let files = Files::new();
        let mut eval = files.entry(&format!("[<{first}>, <{second}>, <{first}>]"));
        let View::List(paths) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let mut read = |index| eval.observe(paths.get(index).unwrap());
        assert_eq!(read(0).unwrap_err().kind(), ErrorKind::Io);
        files.write("missing", "true");
        assert!(matches!(read(1), Ok(View::Boolean(true))));
        assert_eq!(read(2).unwrap_err().kind(), ErrorKind::Io);
    }
}

#[test]
fn locating_a_deferred_field_reports_its_own_unit_and_does_not_open_its_target() {
    let files = Files::new();
    files.write("lib/group", "{ item: <./later> }");
    let mut eval = files.entry("<./lib/group>");
    let View::Record(group) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let value = group.get("item").unwrap();
    let origin = eval.origin(value).unwrap();
    assert_eq!(
        origin.path().unwrap(),
        files.path("lib/group").canonicalize().unwrap()
    );
    assert_eq!(
        origin.source_text().slice(origin.range()),
        Some("<./later>")
    );
    files.write("lib/later", "true");
    assert!(matches!(eval.observe(value), Ok(View::Boolean(true))));
}
