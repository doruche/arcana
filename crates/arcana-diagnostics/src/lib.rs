#![doc = include_str!("../README.md")]

mod diagnostic;
mod display;

pub use diagnostic::{Diagnostic, Note};
pub use display::{DiagnosticDisplay, single_line};
