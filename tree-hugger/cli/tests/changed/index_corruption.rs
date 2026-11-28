//! Every declaration format rejects malformed indexes before reporting.
//!
//! `hug` resolves the changed set once, through the library's
//! [`ChangedCheckout`] preflight, before any command or output mode is
//! chosen. So each damaged prefix length is checked in-process for both base
//! spellings and through one `hug` run, and the full command, base and mode
//! matrix runs once per checkout kind (main and linked), at one length.

use crate::{Repo, add_worktree, files_and_names};
use std::collections::HashSet;
use std::path::PathBuf;
use tree_hugger::package::checkout::{ChangedBase, ChangedCheckout, StatusPolicy};

const COMMANDS: [&str; 4] = ["functions", "types", "symbols", "classes"];
const BASES: [&str; 2] = ["--changed-files", "--changed-files=HEAD"];
/// The prefix length the command and mode matrix damages the index to.
const MATRIX_LENGTH: usize = 31;

/// A repository whose `leaf.rs` is edited in the checkout under test: the
/// main checkout, or a linked worktree of it.
struct Fixture {
    repo: Repo,
    root: PathBuf,
    index: PathBuf,
    original: Vec<u8>,
    // Keeps a linked worktree's parent directory alive.
    _parent: Option<tempfile::TempDir>,
}

impl Fixture {
    fn main() -> Self {
        let repo = Repo::committed(&[("leaf.rs", "fn original() {}\nstruct Original;\n")]);
        repo.write("leaf.rs", "fn edited() {}\nstruct Edited;\n");
        let root = repo.dir.path().to_path_buf();
        let index = root.join(".git/index");
        Self::new(repo, root, index, None)
    }

    fn linked() -> Self {
        let repo = Repo::committed(&[("leaf.rs", "fn original() {}\nstruct Original;\n")]);
        let parent = tempfile::TempDir::new().unwrap();
        let linked = parent.path().join("linked");
        add_worktree(repo.dir.path(), "linked", &linked);
        std::fs::write(linked.join("leaf.rs"), "fn edited() {}\nstruct Edited;\n").unwrap();
        let index = git2::Repository::open(&linked).unwrap().path().join("index");
        Self::new(repo, linked, index, Some(parent))
    }

    fn new(repo: Repo, root: PathBuf, index: PathBuf, parent: Option<tempfile::TempDir>) -> Self {
        let original = std::fs::read(&index).unwrap();
        assert_eq!(original.len(), 104, "known tool-written index");
        Self { repo, root, index, original, _parent: parent }
    }

    // The product names the repository by its canonical long spelling, which
    // differs from an 8.3 short Windows temp path or macOS `/var` symlink.
    fn canonical_root(&self) -> String {
        biscuit_file::canonicalize_simplified(&self.root).expect("canonical repository root").display().to_string()
    }

    fn damage(&self, length: usize) {
        std::fs::write(&self.index, &self.original[..length]).unwrap();
    }

    fn restore(&self) {
        std::fs::write(&self.index, &self.original).unwrap();
    }

    /// The files the preflight every changed command runs first reports for
    /// `base`, the spelling of a `--changed-files` flag.
    fn preflight(&self, base: &str) -> Result<HashSet<PathBuf>, String> {
        let base = base.split_once('=').map_or(ChangedBase::Omitted, |(_, token)| ChangedBase::from_token(token));
        let checkout = ChangedCheckout::preflight(&self.root, base, StatusPolicy::FileOnly).map_err(|error| error.to_string())?;
        checkout.present_owned_files().map_err(|error| error.to_string())
    }

    /// One `hug` run against the damaged index fails before any report or
    /// analysis, naming the index and the repository.
    fn assert_rejected(&self, args: &[&str]) {
        let output = self.repo.hug_in(&self.root, args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        assert!(output.stdout.is_empty(), "no partial report for {args:?}");
        assert!(stderr.contains("index"), "index context: {stderr}");
        assert!(stderr.contains(&self.canonical_root()), "repository context: {stderr}");
        assert!(!stderr.contains("cache: "), "failure precedes source/cache analysis: {stderr}");
    }
}

fn expected_names(command: &str) -> Vec<&'static str> {
    match command {
        "functions" => vec!["edited"],
        "symbols" => vec!["edited", "Edited"],
        _ => vec!["Edited"],
    }
}

/// `length`: the intact index lists the edited file for both bases (the
/// independent positive control), and every prefix of `length` bytes is
/// refused by the preflight for both bases and by `hug`.
fn assert_prefix_rejected(fixture: &Fixture, length: usize) {
    let leaf = biscuit_file::canonicalize_simplified(&fixture.root.join("leaf.rs")).expect("canonical leaf");
    for base in BASES {
        let files = fixture.preflight(base).unwrap_or_else(|error| panic!("{base}: {error}"));
        assert_eq!(files.iter().map(|file| biscuit_file::canonicalize_simplified(file).unwrap()).collect::<Vec<_>>(), std::slice::from_ref(&leaf), "{base}: independent positive control");
    }
    fixture.damage(length);
    for base in BASES {
        let error = fixture.preflight(base).expect_err("a damaged index is refused");
        assert!(error.contains("index"), "{length} {base}: index context: {error}");
    }
    fixture.assert_rejected(&["--verbose", "symbols", "--changed-files"]);
    fixture.restore();
}

/// Every command, base and output mode refuses the damaged index, each after
/// its own positive control on the intact one.
fn assert_every_mode_rejects(fixture: &Fixture, command: &str) {
    for base in BASES {
        let files = files_and_names(&fixture.repo.json_in(&fixture.root, &[command, base, "--json"]));
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].1, expected_names(command), "independent positive control");
        fixture.damage(MATRIX_LENGTH);
        let mut modes: Vec<Vec<&str>> = vec![
            vec![], vec!["--plain"], vec!["--format", "plain"], vec!["--format", "table"],
            vec!["--json"], vec!["--jsonl"], vec!["--json-full"], vec!["--count"],
            vec!["--stats"], vec!["--stats", "--json"],
        ];
        if command != "classes" { modes.push(vec!["--tree"]); }
        for mode in modes {
            let mut args = vec!["--verbose", command, base];
            args.extend(mode);
            fixture.assert_rejected(&args);
        }
        fixture.restore();
    }
}

fn main_index(length: usize) {
    assert_prefix_rejected(&Fixture::main(), length);
}

fn linked_index(length: usize) {
    let fixture = Fixture::linked();
    assert_prefix_rejected(&fixture, length);
    std::fs::remove_file(&fixture.index).unwrap();
    assert_eq!(files_and_names(&fixture.repo.json_in(&fixture.root, &["symbols", "--changed-files", "--json"]))[0].1, vec!["edited", "Edited"]);
}

macro_rules! index_prefix_tests {
    ($(($main:ident, $linked:ident, $length:expr)),+ $(,)?) => {
        const PREFIX_LENGTHS: &[usize] = &[$($length),+];
        $(
            #[test]
            fn $main() { main_index($length); }
            #[test]
            fn $linked() { linked_index($length); }
        )+
    };
}

index_prefix_tests! {
    (main_0, linked_0, 0), (main_1, linked_1, 1), (main_4, linked_4, 4),
    (main_8, linked_8, 8), (main_11, linked_11, 11), (main_12, linked_12, 12),
    (main_13, linked_13, 13), (main_16, linked_16, 16), (main_20, linked_20, 20),
    (main_31, linked_31, 31), (main_84, linked_84, 84), (main_103, linked_103, 103),
}

macro_rules! mode_matrix_tests {
    ($(($main:ident, $linked:ident, $command:literal)),+ $(,)?) => {
        const MATRIX_COMMANDS: &[&str] = &[$($command),+];
        $(
            #[test]
            fn $main() { assert_every_mode_rejects(&Fixture::main(), $command); }
            #[test]
            fn $linked() { assert_every_mode_rejects(&Fixture::linked(), $command); }
        )+
    };
}

mode_matrix_tests! {
    (main_modes_functions, linked_modes_functions, "functions"),
    (main_modes_types, linked_modes_types, "types"),
    (main_modes_symbols, linked_modes_symbols, "symbols"),
    (main_modes_classes, linked_modes_classes, "classes"),
}

#[test]
fn mode_matrix_covers_every_command_at_a_tested_prefix() {
    assert_eq!(MATRIX_COMMANDS, COMMANDS);
    assert!(PREFIX_LENGTHS.contains(&MATRIX_LENGTH));
}

#[test]
fn absent_and_tool_written_empty_indexes_preserve_current_declarations() {
    let repo = Repo::committed(&[("leaf.rs", "fn original() {}\nstruct Original;\n")]);
    repo.write("leaf.rs", "fn edited() {}\nstruct Edited;\n");
    std::fs::remove_file(repo.dir.path().join(".git/index")).unwrap();
    assert_eq!(files_and_names(&repo.json(&["symbols", "--changed-files", "--json"]))[0].1, vec!["edited", "Edited"]);
    let unborn = Repo::unborn();
    unborn.write("first.rs", "fn first() {}\nstruct First;\n");
    for empty_index in [false, true] {
        if empty_index { git2::Repository::open(unborn.dir.path()).unwrap().index().unwrap().write().unwrap(); }
        for (command, names) in [("functions", vec!["first"]), ("types", vec!["First"]), ("symbols", vec!["first", "First"]), ("classes", vec!["First"])] {
            let files = files_and_names(&unborn.json(&[command, "--changed-files", "--json"]));
            assert_eq!(files.len(), 1);
            assert_eq!(files[0].1, names);
        }
    }
}
