//! Embeds the planner's implementation digest (`IMPLEMENTATION_SHA256`): the
//! SHA-256 of every selection source file, framed by
//! `src/context/framing.rs`. The digest depends only on the files' paths
//! relative to the repository root and their LF-normalized content, never on
//! the checkout path, the build time, or the target, so every build of one
//! source tree on every platform shares it.

#[path = "src/context/framing.rs"]
mod framing;

use std::path::{Path, PathBuf};

/// Directories walked recursively, repository-relative.
const DIRECTORIES: &[&str] = &[
    "ci-planner/lib/src",
    "evidence-client/lib/src/plan_contract",
    "evidence-client/lib/src/canonical",
    "evidence-client/lib/src/git_inputs",
    "tree-hugger/lib/src",
    "tree-hugger/lib/queries",
];

/// Single files, repository-relative.
const FILES: &[&str] = &[
    "ci-planner/lib/Cargo.toml",
    "ci-planner/lib/build.rs",
    "evidence-client/lib/src/plan_contract.rs",
    "evidence-client/lib/src/canonical.rs",
    "biscuit-hash/lib/src/xx.rs",
    "scripts/ci/gate-input-policy.json",
    "tree-hugger/lib/Cargo.toml",
];

/// Locked packages whose version changes what the search for tests reads.
const LOCKED: &[&str] = &["tree-sitter", "tree-sitter-rust"];

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("Cargo sets CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..");
    let mut paths: Vec<String> = FILES.iter().map(|path| (*path).to_owned()).collect();
    for directory in DIRECTORIES {
        walk(&root, directory, &mut paths);
    }
    paths.sort();
    paths.dedup();
    let mut contents = Vec::with_capacity(paths.len());
    for path in &paths {
        let full = on_disk(&root, path);
        println!("cargo:rerun-if-changed={}", full.display());
        let content = std::fs::read(&full).unwrap_or_else(|error| {
            panic!("the implementation digest input {path} cannot be read ({}): {error}", full.display())
        });
        contents.push(content);
    }
    let lock_path = on_disk(&root, "Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock_path.display());
    let lock = std::fs::read_to_string(&lock_path)
        .unwrap_or_else(|error| panic!("the implementation digest input Cargo.lock cannot be read: {error}"));
    for name in LOCKED {
        let entry = framing::locked_package(&lock, name);
        assert!(!entry.is_empty(), "Cargo.lock names no package {name}");
        paths.push(format!("{}{name}", framing::LOCKED_PACKAGE));
        contents.push(entry.into_bytes());
    }
    let files: Vec<(&str, &[u8])> = paths.iter().map(String::as_str).zip(contents.iter().map(Vec::as_slice)).collect();
    let digest = framing::implementation_digest(&files);
    let listed: Vec<String> = paths.iter().map(|path| format!("{path:?}")).collect();
    let generated = format!(
        "/// The selection-code digest: SHA-256 of the framed selection sources.\n\
         pub const IMPLEMENTATION_SHA256: &str = \"{digest}\";\n\
         /// The repository-relative files [`IMPLEMENTATION_SHA256`] covers, sorted, then\n\
         /// each locked package it covers as [`LOCKED_PACKAGE`] and its name.\n\
         pub const IMPLEMENTATION_FILES: &[&str] = &[{}];\n",
        listed.join(", ")
    );
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    std::fs::write(out.join("implementation.rs"), generated).expect("write the implementation digest");
}

fn on_disk(root: &Path, relative: &str) -> PathBuf {
    relative.split('/').fold(root.to_path_buf(), |path, part| path.join(part))
}

/// Every file under `directory`, recursively. Names beginning with `.`
/// (`.DS_Store`, editor swap files) are never tracked sources and are
/// skipped, so an untracked local file cannot change the digest.
fn walk(root: &Path, directory: &str, paths: &mut Vec<String>) {
    let full = on_disk(root, directory);
    println!("cargo:rerun-if-changed={}", full.display());
    let entries = std::fs::read_dir(&full).unwrap_or_else(|error| {
        panic!("the implementation digest directory {directory} cannot be read ({}): {error}", full.display())
    });
    let mut names: Vec<String> = entries
        .map(|entry| entry.expect("a directory entry").file_name().to_string_lossy().into_owned())
        .filter(|name| !name.starts_with('.'))
        .collect();
    names.sort();
    for name in names {
        let relative = format!("{directory}/{name}");
        let path = on_disk(root, &relative);
        if path.is_dir() {
            walk(root, &relative, paths);
        } else {
            paths.push(relative);
        }
    }
}
