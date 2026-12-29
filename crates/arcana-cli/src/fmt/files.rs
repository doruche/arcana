use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arcana_diagnostics::FileError;
use arcana_project::Projects;
use arcana_source::SourceText;

pub(super) fn sources(projects: &mut Projects, root: &Path) -> Result<Vec<PathBuf>, FileError> {
    let mut dirs = vec![root.to_owned()];
    let mut files = Vec::new();
    while let Some(dir) = dirs.pop() {
        let entries = fs::read_dir(&dir).map_err(|error| FileError::new(&dir, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| FileError::new(&dir, error))?;
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let path = entry.path();
            let kind = entry
                .file_type()
                .map_err(|error| FileError::new(&path, error))?;
            if kind.is_dir() && name != "target" && !projects.is_root(&path)? {
                dirs.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "arc") {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

// Staged replacements own temporary paths, not open file descriptors.
// Dropping the batch after an input or staging error removes the temporaries.
pub(super) struct Edit {
    target: Arc<Path>,
    source: SourceText,
    temp: tempfile::TempPath,
}

impl Edit {
    pub fn stage(target: Arc<Path>, source: SourceText, output: &str) -> Result<Self, FileError> {
        let temp = stage(&target, output).map_err(|error| FileError::new(&*target, error))?;
        Ok(Self {
            target,
            source,
            temp,
        })
    }

    pub fn apply(self) -> Result<(), FileError> {
        let path = &*self.target;
        let at_path = |error| FileError::new(path, error);
        if fs::read(path).map_err(at_path)? != self.source.as_str().as_bytes() {
            return Err(at_path(io::Error::other("file changed during formatting")));
        }
        self.temp
            .persist(path)
            .map_err(|error| at_path(error.error))
    }
}

fn stage(path: &Path, output: &str) -> io::Result<tempfile::TempPath> {
    let metadata = path.symlink_metadata()?;
    if !metadata.is_file() || metadata.permissions().readonly() {
        return Err(io::Error::other("expected a writable regular file"));
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::nlink(&metadata) > 1 {
        return Err(io::Error::other(
            "refusing to replace a file with multiple hard links",
        ));
    }
    // Rename checks directory access. Also check actual file write access
    // without truncating the original, including permissions granted by ACLs.
    fs::File::options().write(true).open(path)?;
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().expect("regular file"))?;
    temp.write_all(output.as_bytes())?;
    temp.as_file().set_permissions(metadata.permissions())?;
    temp.as_file().sync_all()?;
    Ok(temp.into_temp_path())
}
