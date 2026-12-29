#![doc = include_str!("../README.md")]

mod error;
mod lexer;
mod observer;
mod parser;

pub use parser::Parser;
