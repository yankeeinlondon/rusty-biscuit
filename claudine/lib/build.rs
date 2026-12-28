//! Embeds Claudine's registration inventory, `claudine/registration/`.
//!
//! The walk and member checks are `src/composition/inventory/walk.rs`, which
//! the library compiles too; its member envelope admission is Simplified
//! Schema's `member_envelope.rs`, included by path. A folder that is not a valid inventory fails
//! the build with every problem listed. Otherwise the build writes
//! `$OUT_DIR/registration_inventory.txt`: one `KIND BYTES PATH [NAME]` line
//! per file in sorted relative-path order, an empty line, then the files'
//! texts back to back in the same order. It is data and not Rust, because CI
//! cannot narrow a test-only edit of a package whose shipped code includes
//! generated source (`docs/cicd/test-inputs.md`). Cargo reruns
//! this script when the folder or any file in it changes (an addition,
//! deletion, move, or edit, at any depth) and when the walk itself changes.

use std::fmt::Write as _;
use std::path::PathBuf;

#[allow(dead_code)]
#[path = "src/composition/inventory/walk.rs"]
mod walk;

#[allow(dead_code)]
#[path = "../../simplified-schema/lib/src/member_envelope.rs"]
mod member_envelope;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"));
    let root = manifest_dir.join("../registration");
    println!("cargo:rerun-if-changed=src/composition/inventory/walk.rs");
    println!("cargo:rerun-if-changed=../../simplified-schema/lib/src/member_envelope.rs");
    // A directory directive makes Cargo scan the whole tree for changed
    // modification times, which covers additions, deletions, and moves; each
    // file gets its own directive as well.
    println!("cargo:rerun-if-changed={}", root.display());
    let (members, directories) = match walk::walk(&root) {
        Ok(walked) => walked,
        Err(errors) => {
            let listed: Vec<String> = errors.iter().map(|error| format!("  - {error}")).collect();
            panic!("`claudine/registration/` is not a valid registration inventory:\n{}", listed.join("\n"));
        }
    };
    for directory in &directories {
        println!("cargo:rerun-if-changed={}", directory.display());
    }
    let mut table = String::new();
    let mut texts = String::new();
    for member in &members {
        println!("cargo:rerun-if-changed={}", member.file.display());
        // The walk admits no path or name holding a space.
        let name = member.name.as_ref().map(|name| format!(" {name}")).unwrap_or_default();
        let _ = writeln!(table, "{} {} {}{name}", member.kind.as_str(), member.text.len(), member.path);
        texts.push_str(&member.text);
    }
    table.push('\n');
    table.push_str(&texts);
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("registration_inventory.txt");
    std::fs::write(&out, table).unwrap_or_else(|error| panic!("cannot write `{}`: {error}", out.display()));
}
