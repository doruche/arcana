use std::env;
use std::path::PathBuf;

pub(super) fn provides(name: &str) -> bool {
    matches!(name, "core" | "std" | "test")
}

/// Find the toolchain libraries under `lib/arcana` next to `bin`.
/// During development use the workspace's `library` directory.
pub fn library_root() -> PathBuf {
    if let Ok(exe) = env::current_exe()
        && let Some(bin) = exe.parent()
        && bin.ends_with("bin")
        && let Some(prefix) = bin.parent()
    {
        return prefix.join("lib/arcana");
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../library")
}
