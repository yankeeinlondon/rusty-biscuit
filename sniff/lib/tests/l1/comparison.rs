//! Public-API tests for the comparison inputs: `GitRepo::pinned_index`,
//! `GitRepo::untracked_leaves`, `GitRepo::pinned_objects`, and
//! `GitRepo::gitlink_checkout`.
//!
//! Fixtures are written through git2 (one temp repository per test, no
//! subprocess). Special entries are written straight into the index, so the
//! tests need no filesystem symlink and run unchanged on Windows.

use std::path::Path;

use git2::{IndexEntry, IndexTime, Oid, Repository};
use tempfile::TempDir;

use sniff::filesystem::git::{GitRepo, IndexError, LeafMode, ObjectError, UntrackedKind};

use crate::builder;

fn entry(path: &[u8], mode: u32, id: Oid, flags_extended: u16) -> IndexEntry {
    IndexEntry {
        ctime: IndexTime::new(0, 0),
        mtime: IndexTime::new(0, 0),
        dev: 0,
        ino: 0,
        mode,
        uid: 0,
        gid: 0,
        file_size: 0,
        id,
        flags: 0,
        flags_extended,
        path: path.to_vec(),
    }
}

fn discover(root: &Path) -> GitRepo {
    GitRepo::discover(root)
        .expect("discover")
        .expect("fixture repository")
}

/// git2's `GIT_INDEX_ENTRY_INTENT_TO_ADD` extended flag.
const INTENT_TO_ADD: u16 = 1 << 13;

#[test]
fn comparison_pinned_index_keeps_modes_gitlinks_and_intent_to_add() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = builder::init_repo(root);
    let mut index = repo.index().unwrap();
    index
        .add_frombuffer(&entry(b"a.txt", 0o100_644, Oid::zero(), 0), b"a\n")
        .unwrap();
    index
        .add_frombuffer(&entry(b"run.sh", 0o100_755, Oid::zero(), 0), b"#!/bin/sh\n")
        .unwrap();
    index
        .add_frombuffer(&entry(b"link", 0o120_000, Oid::zero(), 0), b"a.txt")
        .unwrap();
    let submodule = Oid::from_str("0123456789abcdef0123456789abcdef01234567").unwrap();
    index
        .add(&entry(b"vendor/sub", 0o160_000, submodule, 0))
        .unwrap();
    let empty = repo.blob(b"").unwrap();
    index
        .add(&entry(b"planned.txt", 0o100_644, empty, INTENT_TO_ADD))
        .unwrap();
    index.write().unwrap();

    let git_repo = discover(root);
    let pinned = git_repo.pinned_index().expect("pin the index");
    let entries = pinned.entries();

    let modes: Vec<(&[u8], LeafMode, bool)> = entries
        .iter()
        .map(|(path, leaf)| (path.as_slice(), leaf.mode, leaf.intent_to_add))
        .collect();
    assert_eq!(
        modes,
        [
            (&b"a.txt"[..], LeafMode::Regular, false),
            (b"link", LeafMode::Symlink, false),
            (b"planned.txt", LeafMode::Regular, true),
            (b"run.sh", LeafMode::Executable, false),
            (b"vendor/sub", LeafMode::Gitlink, false),
        ]
    );
    assert_eq!(entries[b"vendor/sub".as_slice()].object_id, submodule.to_string());

    // Object access by id: sizes from headers, exact bytes, Git blob ids.
    let reader = git_repo.pinned_objects().reader();
    let a = &entries[b"a.txt".as_slice()].object_id;
    assert_eq!(reader.blob_size(a).unwrap(), 2);
    assert_eq!(reader.read_blob(a).unwrap(), b"a\n");
    assert_eq!(&reader.blob_id(b"a\n"), a);
    assert!(matches!(
        reader.read_blob(&"1".repeat(40)),
        Err(ObjectError::Missing { .. })
    ));
    assert!(matches!(
        reader.read_blob("not-hex"),
        Err(ObjectError::Unreadable { .. })
    ));

    // The view is pinned: a later `git add` is not observed.
    let mut index = repo.index().unwrap();
    index
        .add_frombuffer(&entry(b"later.txt", 0o100_644, Oid::zero(), 0), b"later\n")
        .unwrap();
    index.write().unwrap();
    assert_eq!(pinned.entries().len(), 5);
    assert_eq!(git_repo.pinned_index().unwrap().entries().len(), 6);
}

#[test]
fn comparison_pinned_index_rejects_conflicts_and_bare_repositories() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("work");
    let repo = builder::init_repo(&root);
    let mut index = repo.index().unwrap();
    let blob = repo.blob(b"side\n").unwrap();
    for stage in 1..=3u16 {
        let mut conflicted = entry(b"conflict.txt", 0o100_644, blob, 0);
        conflicted.flags = stage << 12;
        index.add(&conflicted).unwrap();
    }
    index.write().unwrap();

    match discover(&root).pinned_index() {
        Err(IndexError::Conflicted { path }) => assert_eq!(path, b"conflict.txt"),
        other => panic!("expected a conflicted index, got {other:?}"),
    }

    let bare = dir.path().join("bare.git");
    Repository::init_bare(&bare).unwrap();
    assert!(matches!(
        discover(&bare).pinned_index(),
        Err(IndexError::WorktreeRequired)
    ));
}

#[test]
fn comparison_untracked_leaves_skip_ignored_files_and_nested_repositories() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = builder::init_repo(root);
    builder::write_file(&root.join(".gitignore"), "*.log\nbuild/\n");
    builder::write_file(&root.join("tracked.txt"), "tracked\n");
    builder::commit_all(&repo, "base");
    builder::write_file(&root.join("debug.log"), "ignored\n");
    builder::write_file(&root.join("build/out.txt"), "ignored\n");
    builder::write_file(&root.join("new/deep/file.txt"), "untracked\n");
    builder::write_file(&root.join("top.txt"), "untracked\n");
    builder::init_repo(&root.join("nested"));
    builder::write_file(&root.join("nested/inner.txt"), "nested\n");

    let git_repo = discover(root);
    let index = git_repo.pinned_index().unwrap();
    let scan = git_repo.untracked_leaves(&index).expect("walk");

    assert_eq!(
        scan.leaves,
        [
            (b"new/deep/file.txt".to_vec(), UntrackedKind::File),
            (b"top.txt".to_vec(), UntrackedKind::File),
        ]
    );
    assert_eq!(scan.nested_repositories, [b"nested".to_vec()]);
    git_repo
        .worktree_capabilities()
        .expect("core.* filesystem settings");
}

const SKIP_WORKTREE: u16 = 1 << 14;

/// A directory whose index entries are all skip-worktree (outside a sparse
/// checkout) is still read: an untracked file created there is listed, and
/// a recreated tracked file is not. `core.ignorecase=false` selects the
/// case-sensitive index lookup that classifies such a directory as excluded.
#[test]
fn comparison_untracked_leaves_reach_directories_outside_a_sparse_checkout() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = builder::init_repo(root);
    repo.config().unwrap().set_bool("core.ignorecase", false).unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_frombuffer(&entry(b"in/a.txt", 0o100_644, Oid::zero(), 0), b"a\n")
        .unwrap();
    for path in [&b"out/b.txt"[..], b"out/deep/c.txt"] {
        let blob = repo.blob(b"excluded\n").unwrap();
        index.add(&entry(path, 0o100_644, blob, SKIP_WORKTREE)).unwrap();
    }
    index.write().unwrap();
    builder::write_file(&root.join("in/a.txt"), "a\n");
    builder::write_file(&root.join("out/b.txt"), "recreated\n");
    builder::write_file(&root.join("out/new.txt"), "untracked\n");
    builder::write_file(&root.join("out/deep/later.txt"), "untracked\n");

    let git_repo = discover(root);
    let index = git_repo.pinned_index().unwrap();
    assert!(index.entries()[b"out/b.txt".as_slice()].skip_worktree);
    let scan = git_repo.untracked_leaves(&index).expect("walk");

    assert_eq!(
        scan.leaves,
        [
            (b"out/deep/later.txt".to_vec(), UntrackedKind::File),
            (b"out/new.txt".to_vec(), UntrackedKind::File),
        ]
    );
    assert!(scan.nested_repositories.is_empty());
}

#[test]
fn comparison_gitlink_checkout_reads_only_the_checkout_head() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    builder::init_repo(root);
    std::fs::create_dir_all(root.join("uninit")).unwrap();
    let live = builder::init_repo(&root.join("live"));
    builder::write_file(&root.join("live/file.txt"), "inner\n");
    builder::commit_all(&live, "inner");
    let inner_head = live.head().unwrap().target().unwrap().to_string();
    let unborn = root.join("unborn");
    builder::init_repo(&unborn);

    let git_repo = discover(root);
    assert_eq!(git_repo.gitlink_checkout(b"uninit").unwrap(), None);
    assert_eq!(git_repo.gitlink_checkout(b"live").unwrap(), Some(inner_head));
    assert!(git_repo.gitlink_checkout(b"unborn").is_err());
}
