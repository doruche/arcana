use std::fs;
use std::path::{Path, PathBuf};

use arcana_resolver::{Dependencies, Error, Resolver, dependency_name};
use tempfile::tempdir;

// No project files. The caller chooses the name and supplies the directory.
struct Library(PathBuf);

impl Dependencies for Library {
    fn root(&mut self, directory: &Path, name: &str) -> Result<PathBuf, Error> {
        assert!(directory.ends_with("caller"));
        assert_eq!(name, "café");
        Ok(self.0.clone())
    }
}

#[test]
fn native_paths_bypass_name_lookup_and_preserve_spelling() {
    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let caller = root.join("caller");
    fs::create_dir(&caller).unwrap();
    fs::write(root.join("top"), "").unwrap();
    fs::write(caller.join(" local "), "").unwrap();
    let mut resolver = Resolver::new(Library(root.clone()));
    for (spelling, expected) in [
        ("../top", root.join("top")),
        ("./ local ", caller.join(" local ")),
        (root.join("top").to_str().unwrap(), root.join("top")),
    ] {
        let path = resolver.resolve(&caller, spelling).unwrap();
        assert_eq!(&*path, expected);
    }
}

#[test]
fn names_follow_the_same_identifier_and_nfc_rules_as_bindings() {
    for name in ["a1", "_", "城市", "whereabouts", "a_b"] {
        assert_eq!(dependency_name(name).as_deref(), Some(name));
    }
    for name in ["", "1a", "a-b", "a.b", "if", "true", " x", "a\n"] {
        assert_eq!(dependency_name(name), None);
    }

    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let caller = root.join("caller");
    fs::create_dir(&caller).unwrap();
    fs::write(root.join(" spaced"), [0xff]).unwrap();
    let mut resolver = Resolver::new(Library(root.clone()));
    for spelling in ["café/ spaced", "cafe\u{301}/caller/../ spaced"] {
        let target = resolver.resolve(&caller, spelling).unwrap();
        assert_eq!(&*target, root.join(" spaced"));
    }
}

#[test]
fn malformed_references_fail_before_any_lookup() {
    let mut resolver = Resolver::default();
    let directory = std::env::current_dir().unwrap().canonicalize().unwrap();
    for reference in [
        "",
        "./nul\0",
        "bare",
        "main.arc",
        ".hidden/file",
        "where/x",
        "missing/",
        "lib//absolute",
        "lib/../sibling",
        "lib/a/../../sibling",
        "x/y>z",
    ] {
        assert!(
            matches!(
                resolver.resolve(&directory, reference),
                Err(Error::InvalidReference(_))
            ),
            "{reference:?}"
        );
    }
    assert!(matches!(
        resolver.resolve(&directory, "lib/main.arc"),
        Err(Error::Dependency(_))
    ));
}

#[cfg(unix)]
#[test]
fn a_cached_file_cannot_bypass_or_poison_a_dependency_boundary() {
    let temp = tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let lib = root.join("lib");
    let caller = root.join("caller");
    fs::create_dir(&lib).unwrap();
    fs::create_dir(&caller).unwrap();
    fs::write(root.join("outside"), "").unwrap();
    std::os::unix::fs::symlink("../outside", lib.join("link")).unwrap();

    for order in [[true, false], [false, true]] {
        let mut resolver = Resolver::new(Library(lib.clone()));
        for named in order {
            if named {
                assert!(matches!(
                    resolver.resolve(&caller, "café/link"),
                    Err(Error::InvalidReference(_))
                ));
            } else {
                let path = resolver
                    .resolve(&caller, lib.join("link").to_str().unwrap())
                    .unwrap();
                assert_eq!(&*path, root.join("outside"));
            }
        }
    }
}
