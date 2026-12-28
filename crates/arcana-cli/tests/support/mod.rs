//! Run the workspace CLI or an installed copy with redirected streams.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BINARY: &str = env!("CARGO_BIN_EXE_arcana");

pub fn install(root: &Path) -> PathBuf {
    let bin = root.join("bin");
    fs::create_dir(&bin).unwrap();
    let installed = bin.join(Path::new(BINARY).file_name().unwrap());
    fs::copy(BINARY, &installed).unwrap();
    installed
}

pub fn command(binary: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(binary);
    command
        .args(args)
        .env_remove("CLICOLOR_FORCE")
        .env_remove("NO_COLOR");
    command
}

pub fn cli(args: &[&str]) -> Command {
    command(Path::new(BINARY), args)
}

pub fn run(directory: &Path, args: &[&str]) -> Output {
    cli(args).current_dir(directory).output().unwrap()
}

pub fn with_input(command: &mut Command, input: &[u8]) -> Output {
    if input.is_empty() {
        return command.output().unwrap();
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

pub fn checked(command: &mut Command, input: &[u8], status: i32) -> (String, String) {
    let output = with_input(command, input);
    assert_eq!(output.status.code(), Some(status), "{command:?} {output:?}");
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}
