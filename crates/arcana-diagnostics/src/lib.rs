#![doc = include_str!("../README.md")]

mod diagnostic;
mod display;
mod file;

pub use diagnostic::{Diagnostic, Note};
pub use display::{DiagnosticDisplay, display_path, single_line};
pub use file::FileError;
