use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use arcana_diagnostics::FileError;
use arcana_project::Initialized;

pub(crate) fn create(directory: &Path) -> Result<Initialized, FileError> {
    if directory.file_name().is_none() {
        return Err(FileError::new(
            directory,
            io::Error::new(io::ErrorKind::InvalidInput, "expected a new directory name"),
        ));
    }
    if let Some(parent) = directory.parent() {
        fs::create_dir_all(parent).map_err(|error| FileError::new(parent, error))?;
    }
    // Reserve the last component exclusively, even for an empty directory.
    fs::create_dir(directory).map_err(|error| FileError::new(directory, error))?;
    let project = arcana_project::init(directory).inspect_err(|_| {
        // Only undo an empty directory. Never recursively remove user files.
        let _ = fs::remove_dir(directory);
    })?;
    let tests = directory.join("tests");
    fs::create_dir(&tests).map_err(|error| FileError::new(&tests, error))?;
    write_new(
        &directory.join("main.arc"),
        include_str!("template/main.arc"),
    )?;
    write_new(
        &tests.join("main.arc"),
        include_str!("template/tests/main.arc"),
    )?;
    Ok(project)
}

fn write_new(path: &Path, source: &str) -> Result<(), FileError> {
    File::create_new(path)
        .and_then(|mut file| file.write_all(source.as_bytes()))
        .map_err(|error| FileError::new(path, error))
}
