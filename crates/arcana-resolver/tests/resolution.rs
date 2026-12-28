use std::fs;
use std::path::{Path, PathBuf};

use arcana_resolver::{Dependencies, Dependency, Error, Native, Resolver, Target, dependency_name};
use tempfile::tempdir;

// No project files. The caller chooses the name and supplies the directory.
struct Library(PathBuf);

impl Dependencies for Library {
    fn dependency(&mut self, directory: &Path, name: &str) -> Result<Dependency, Error> {
        assert!(directory.ends_with("caller"));
        assert_eq!(name, "café");
        Ok(Dependency::Directory(self.0.clone()))
    }
}

#[test]
fn file_paths_bypass_name_lookup_and_preserve_spelling() {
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
        assert_eq!(path, Target::File(expected.into()));
    }
}

#[test]
fn entry_and_reference_errors_keep_the_failed_request_and_cause() {
    use std::error::Error as _;
    use std::io;

    let temp = tempdir().unwrap();
    let directory = temp.path().canonicalize().unwrap();
    let path = directory.join("./missing");
    let mut resolver = Resolver::default();
    let first = resolver.file(&path).unwrap_err();
    assert_eq!(first.path().as_os_str(), path.as_os_str());
    assert_eq!(first.io_error().kind(), io::ErrorKind::NotFound);

    // The same spelling must still report the first lookup's failure.
    fs::write(&path, "null").unwrap();
    let again = resolver.resolve(&directory, "./missing").unwrap_err();
    let Error::Io(file) = &again else {
        panic!("{again}")
    };
    assert_eq!(file.path().as_os_str(), path.as_os_str());
    assert_eq!(file.io_error().kind(), io::ErrorKind::NotFound);
    let cause = again.source().unwrap().downcast_ref::<io::Error>().unwrap();
    assert_eq!(cause.kind(), io::ErrorKind::NotFound);
    assert_eq!(again.to_string(), first.to_string());
    assert!(Resolver::default().file(&path).is_ok());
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
        assert_eq!(target, Target::File(root.join(" spaced").into()));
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
                assert_eq!(path, Target::File(root.join("outside").into()));
            }
        }
    }
}

#[test]
fn native_names_are_provider_local_and_use_the_exact_suffix() {
    struct Runtime;

    impl Dependencies for Runtime {
        fn dependency(&mut self, _: &Path, name: &str) -> Result<Dependency, Error> {
            match name {
                "runtime" => Ok(Dependency::Native),
                _ => Err(Error::Dependency(format!("unknown dependency '{name}'"))),
            }
        }
    }

    let directory = std::env::current_dir().unwrap().canonicalize().unwrap();
    let mut resolver = Resolver::new(Runtime);
    for native in [
        Native::Type,
        Native::Error,
        Native::ListLength,
        Native::ListGenerate,
        Native::ListConcat,
        Native::RecordEntries,
        Native::RecordFromEntries,
        Native::RecordHas,
        Native::RecordGet,
        Native::StringConcat,
        Native::StringToCodePoints,
        Native::StringFromCodePoints,
    ] {
        let reference = format!("runtime/{}", native.path());
        assert_eq!(
            resolver.resolve(&directory, &reference).unwrap(),
            Target::Native(native)
        );
    }
    for suffix in [
        "type.arc",
        "type/",
        "./type",
        "type\n",
        "Type",
        "list/../type",
        "list//length",
        "list/./length",
    ] {
        let reference = format!("runtime/{suffix}");
        assert!(matches!(
            resolver.resolve(&directory, &reference),
            Err(Error::InvalidReference(message)) if message.contains(&reference)
        ));
    }
    assert!(matches!(
        resolver.resolve(&directory, "native/type"),
        Err(Error::Dependency(_))
    ));
}
