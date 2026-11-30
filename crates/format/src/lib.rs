//! The `.dungeon` text format: its vocabulary, the parsed model, the parser,
//! and the reference manual generated from the vocabulary's doc comments.

pub mod grid;
pub mod manual;
pub mod model;
mod parse;
mod tree;
pub mod vocab;

use std::fmt;

pub use parse::parse;

/// An error or warning tied to a line of the source file.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Diagnostic {
    pub line: usize,
    pub message: String,
}

impl Diagnostic {
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Diagnostic {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}
