//! Writes MANUAL.md on every build, from the format crate's vocabulary and
//! the CLI's help text.

use std::path::Path;

#[allow(dead_code)]
#[path = "src/cli.rs"]
mod cli;

fn main() {
    println!("cargo::rerun-if-changed=src/cli.rs");
    let manual = mapmaker_format::manual::render(&cli::reference());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("MANUAL.md");
    // Write only when the text changed, so an up-to-date checkout is never
    // touched (cargo publish rejects builds that modify the source directory).
    if std::fs::read_to_string(&path).ok().as_deref() != Some(manual.as_str()) {
        std::fs::write(&path, manual).expect("failed to write MANUAL.md");
    }
}
