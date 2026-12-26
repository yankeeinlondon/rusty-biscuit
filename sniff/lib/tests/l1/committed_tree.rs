//! Public-API tests for `GitRepo::committed_tree` and `CommittedTreeSnapshot`.
//!
//! Fixtures are written through git2 (one temp repository per test, no
//! subprocess); the parity test compares the snapshot with read-only `git`
//! plumbing (`ls-tree`, `rev-parse`) as the independent oracle. Special
//! entries (symbolic link, executable, submodule) are written straight into
//! the index, so no filesystem symlink is needed and the test runs unchanged
//! on Windows.

use std::path::Path;
use std::process::Command;

use git2::{IndexEntry, IndexTime, Oid, Repository, Signature};
use tempfile::TempDir;

use sniff::SniffError;
use sniff::filesystem::git::{
    CommittedEntry, CommittedEntryKind, CommittedPathKind, CommittedTreeSnapshot, GitPath, GitRepo,
};

use crate::builder;

const MODE_FILE: u32 = 0o100_644;
const MODE_EXECUTABLE: u32 = 0o100_755;
const MODE_SYMLINK: u32 = 0o120_000;
const MODE_GITLINK: u32 = 0o160_000;

/// An empty repository whose unborn `HEAD` names `main`.
fn init(root: &Path) -> Repository {
    let repo = builder::init_repo(root);
    repo.set_head("refs/heads/main")
        .expect("point HEAD at main");
    repo
}

fn entry(path: &str, mode: u32, id: Oid) -> IndexEntry {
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
        flags_extended: 0,
        path: path.as_bytes().to_vec(),
    }
}

/// Stage `bytes` at `path` with `mode` in the index only (the worktree is
/// not touched).
fn stage_blob(repo: &Repository, path: &str, mode: u32, bytes: &[u8]) {
    let mut index = repo.index().expect("index");
    index
        .add_frombuffer(&entry(path, mode, Oid::zero()), bytes)
        .expect("stage blob");
    index.write().expect("write index");
}

/// Write `bytes` to `path` in the worktree and stage it.
fn write_and_stage(repo: &Repository, root: &Path, path: &str, bytes: &str) {
    builder::write_file(&root.join(path), bytes);
    let mut index = repo.index().expect("index");
    index.add_path(Path::new(path)).expect("stage file");
    index.write().expect("write index");
}

/// Commit the index onto `update_ref` (its current tip, if any, is the
/// parent) and return the new commit id.
fn commit_index(repo: &Repository, update_ref: &str, message: &str) -> Oid {
    let tree_id = repo
        .index()
        .expect("index")
        .write_tree()
        .expect("write tree");
    let tree = repo.find_tree(tree_id).expect("tree");
    let signature = Signature::new("Committed Tree", "tree@sniff.test", &git2::Time::new(0, 0))
        .expect("signature");
    let parent = repo
        .find_reference(update_ref)
        .ok()
        .and_then(|reference| reference.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    repo.commit(
        Some(update_ref),
        &signature,
        &signature,
        message,
        &tree,
        &parents,
    )
    .expect("commit")
}

fn capture(path: &Path) -> CommittedTreeSnapshot {
    GitRepo::discover(path)
        .expect("discover")
        .expect("fixture repository")
        .committed_tree()
        .expect("capture committed tree")
}

fn blob(bytes: &str) -> CommittedEntry {
    CommittedEntry::Blob {
        bytes: bytes.as_bytes().to_vec(),
        executable: false,
    }
}

fn read(snapshot: &CommittedTreeSnapshot, path: &str) -> CommittedEntry {
    snapshot.read_file(path).expect("read committed path")
}

/// The loose-object file holding `id`.
fn loose_object(repo: &Repository, id: Oid) -> std::path::PathBuf {
    let hex = id.to_string();
    repo.path().join("objects").join(&hex[..2]).join(&hex[2..])
}

/// Delete a loose object. Git writes them read-only, which blocks deletion
/// on Windows, so the bit is cleared first.
#[allow(clippy::permissions_set_readonly_false)]
fn delete_object(repo: &Repository, id: Oid) {
    let path = loose_object(repo, id);
    let mut permissions = std::fs::metadata(&path)
        .expect("object exists")
        .permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).expect("make object writable");
    std::fs::remove_file(&path).expect("delete object");
}

fn assert_git_error<T: std::fmt::Debug>(result: sniff::Result<T>) {
    match result {
        Err(SniffError::Git { .. }) => {}
        other => panic!("expected SniffError::Git, got {other:?}"),
    }
}

/// Run a read-only `git` command in `root`, isolated from any ambient
/// repository selection a parent process (such as a hook) may export.
fn git(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .output()
        .expect("`git` is on PATH");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

#[test]
fn committed_tree_unborn_head_is_an_empty_view() {
    let dir = TempDir::new().unwrap();
    init(dir.path());

    let snapshot = capture(dir.path());

    assert_eq!(snapshot.commit_id(), None);
    assert_eq!(snapshot.tree_id(), None);
    assert_eq!(snapshot.paths().unwrap(), Vec::<String>::new());
    assert_eq!(read(&snapshot, "anything.txt"), CommittedEntry::Absent);
    assert!(
        matches!(
            snapshot.read_file("../escape"),
            Err(SniffError::InvalidRepositoryPath { .. })
        ),
        "path validation does not depend on HEAD being born"
    );
}

#[test]
fn committed_tree_matches_git_ls_tree_and_rev_parse() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    // Names chosen so tree order differs from naive per-level sorting:
    // `a.txt` < `a/` < `a0` in byte order.
    for (path, mode, bytes) in [
        ("a.txt", MODE_FILE, "dot\n"),
        ("a/b.txt", MODE_FILE, "nested\n"),
        ("a/c/d.txt", MODE_FILE, "deeper\n"),
        ("a0", MODE_FILE, "zero\n"),
        ("B.md", MODE_FILE, "upper\n"),
        ("bin/run.sh", MODE_EXECUTABLE, "#!/bin/sh\n"),
        ("link", MODE_SYMLINK, "a/b.txt"),
        ("z/y/x.txt", MODE_FILE, "last\n"),
    ] {
        stage_blob(&repo, path, mode, bytes.as_bytes());
    }
    let pinned_submodule = Oid::from_str("0123456789abcdef0123456789abcdef01234567").unwrap();
    let mut index = repo.index().unwrap();
    index
        .add(&entry("vendor/sub", MODE_GITLINK, pinned_submodule))
        .unwrap();
    index.write().unwrap();
    commit_index(&repo, "HEAD", "parity fixture");

    let snapshot = capture(root);

    let ids = String::from_utf8(git(root, &["rev-parse", "HEAD", "HEAD^{tree}"])).unwrap();
    let ids: Vec<&str> = ids.lines().collect();
    assert_eq!(snapshot.commit_id().as_deref(), Some(ids[0]));
    assert_eq!(snapshot.tree_id().as_deref(), Some(ids[1]));

    // `<mode> SP <type> SP <oid> TAB <path> NUL`, in tree order.
    let listing = git(root, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"]);
    let mut expected_paths = Vec::new();
    for record in listing
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
    {
        let record = std::str::from_utf8(record).unwrap();
        let (meta, path) = record.split_once('\t').unwrap();
        let fields: Vec<&str> = meta.split(' ').collect();
        let (mode, oid) = (fields[0], fields[2]);
        let entry = read(&snapshot, path);
        let stored = match (mode, &entry) {
            (
                "100644",
                CommittedEntry::Blob {
                    bytes,
                    executable: false,
                },
            )
            | (
                "100755",
                CommittedEntry::Blob {
                    bytes,
                    executable: true,
                },
            )
            | ("120000", CommittedEntry::Symlink { target: bytes }) => bytes.clone(),
            ("160000", CommittedEntry::Submodule { commit_id }) => {
                assert_eq!(commit_id, oid, "{path}");
                continue;
            }
            _ => panic!("{path}: git reports mode {mode}, snapshot reports {entry:?}"),
        };
        // Equal blob ids mean byte-for-byte what `git cat-file -p` prints.
        assert_eq!(
            Oid::hash_object(git2::ObjectType::Blob, &stored)
                .unwrap()
                .to_string(),
            oid,
            "{path}"
        );
        expected_paths.push(path.to_owned());
    }
    assert_eq!(snapshot.paths().unwrap(), expected_paths);
    assert_eq!(expected_paths.len(), 8, "every blob and symlink was listed");

    assert_eq!(read(&snapshot, "a"), CommittedEntry::Directory);
    assert_eq!(read(&snapshot, "a/c"), CommittedEntry::Directory);
    assert_eq!(
        read(&snapshot, "link"),
        CommittedEntry::Symlink {
            target: b"a/b.txt".to_vec()
        }
    );
    assert_eq!(
        read(&snapshot, "a.txt/below-a-file"),
        CommittedEntry::Absent
    );
    assert_eq!(
        read(&snapshot, "link/below-a-symlink"),
        CommittedEntry::Absent
    );
    assert_eq!(read(&snapshot, "vendor/sub/inside"), CommittedEntry::Absent);
    assert_eq!(read(&snapshot, "a/missing.txt"), CommittedEntry::Absent);
}

#[test]
fn committed_tree_reads_committed_bytes_not_working_copy_or_index() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    for path in ["staged.txt", "unstaged.txt", "deleted.txt"] {
        write_and_stage(&repo, root, path, "committed\n");
    }
    commit_index(&repo, "HEAD", "base");

    write_and_stage(&repo, root, "staged.txt", "staged edit\n");
    builder::write_file(&root.join("unstaged.txt"), "unstaged edit\n");
    std::fs::remove_file(root.join("deleted.txt")).unwrap();
    write_and_stage(&repo, root, "added.txt", "new\n");

    let snapshot = capture(root);

    assert_eq!(read(&snapshot, "staged.txt"), blob("committed\n"));
    assert_eq!(read(&snapshot, "unstaged.txt"), blob("committed\n"));
    assert_eq!(read(&snapshot, "deleted.txt"), blob("committed\n"));
    assert_eq!(read(&snapshot, "added.txt"), CommittedEntry::Absent);
    assert_eq!(
        snapshot.paths().unwrap(),
        ["deleted.txt", "staged.txt", "unstaged.txt"]
    );
}

#[test]
fn committed_tree_keeps_reading_the_original_tree_after_refs_move() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    write_and_stage(&repo, root, "policy.yaml", "v1\n");
    let original = commit_index(&repo, "HEAD", "v1");

    let snapshot = capture(root);

    // A new commit on the current branch.
    write_and_stage(&repo, root, "policy.yaml", "v2\n");
    write_and_stage(&repo, root, "later.txt", "later\n");
    commit_index(&repo, "HEAD", "v2");
    // Then a switch to another branch with different content.
    stage_blob(&repo, "policy.yaml", MODE_FILE, b"other\n");
    let other = commit_index(&repo, "refs/heads/other", "other");
    repo.set_head("refs/heads/other").unwrap();

    assert_eq!(snapshot.commit_id(), Some(original.to_string()));
    assert_eq!(read(&snapshot, "policy.yaml"), blob("v1\n"));
    assert_eq!(read(&snapshot, "later.txt"), CommittedEntry::Absent);
    assert_eq!(snapshot.paths().unwrap(), ["policy.yaml"]);

    let fresh = capture(root);
    assert_eq!(
        fresh.commit_id(),
        Some(other.to_string()),
        "control: HEAD did move"
    );
    assert_eq!(read(&fresh, "policy.yaml"), blob("other\n"));
}

#[test]
fn committed_tree_in_a_linked_worktree_pins_that_worktrees_head() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("main");
    std::fs::create_dir(&root).unwrap();
    let repo = init(&root);
    write_and_stage(&repo, &root, "policy.yaml", "main\n");
    let main_tip = commit_index(&repo, "HEAD", "main");
    stage_blob(&repo, "policy.yaml", MODE_FILE, b"feature\n");
    let feature_tip = commit_index(&repo, "refs/heads/feature", "feature");

    let linked = dir.path().join("linked");
    let feature = repo.find_reference("refs/heads/feature").unwrap();
    let mut options = git2::WorktreeAddOptions::new();
    options.reference(Some(&feature));
    repo.worktree("linked", &linked, Some(&options)).unwrap();

    let linked_snapshot = capture(&linked);
    let main_snapshot = capture(&root);

    assert_eq!(linked_snapshot.commit_id(), Some(feature_tip.to_string()));
    assert_eq!(read(&linked_snapshot, "policy.yaml"), blob("feature\n"));
    assert_eq!(main_snapshot.commit_id(), Some(main_tip.to_string()));
    assert_eq!(read(&main_snapshot, "policy.yaml"), blob("main\n"));
}

#[test]
fn committed_tree_missing_objects_are_errors_not_absence() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_blob(&repo, "kept.txt", MODE_FILE, b"kept\n");
    stage_blob(&repo, "lost.txt", MODE_FILE, b"lost\n");
    stage_blob(&repo, "dir/inner.txt", MODE_FILE, b"inner\n");
    commit_index(&repo, "HEAD", "fixture");
    let head_tree = repo.head().unwrap().peel_to_tree().unwrap();
    let lost_blob = head_tree.get_path(Path::new("lost.txt")).unwrap().id();
    let subtree = head_tree.get_path(Path::new("dir")).unwrap().id();
    let root_tree = head_tree.id();

    let snapshot = capture(root);
    delete_object(&repo, lost_blob);

    assert_git_error(snapshot.read_file("lost.txt"));
    assert_eq!(
        read(&snapshot, "kept.txt"),
        blob("kept\n"),
        "control: other blobs read"
    );
    assert_eq!(read(&snapshot, "nope.txt"), CommittedEntry::Absent);
    assert_eq!(
        snapshot.paths().unwrap(),
        ["dir/inner.txt", "kept.txt", "lost.txt"]
    );

    delete_object(&repo, subtree);
    assert_git_error(snapshot.read_file("dir/inner.txt"));
    assert_git_error(snapshot.paths());

    delete_object(&repo, root_tree);
    assert_git_error(GitRepo::discover(root).unwrap().unwrap().committed_tree());
}

#[test]
fn committed_tree_rejects_paths_that_are_not_repository_relative() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    stage_blob(&repo, "a/b.txt", MODE_FILE, b"b\n");
    commit_index(&repo, "HEAD", "fixture");
    let snapshot = capture(dir.path());

    for path in [
        "",
        "/a/b.txt",
        "a/../a/b.txt",
        "..",
        "./a/b.txt",
        "a//b.txt",
        "a/",
        "a\\b.txt",
        "C:/a/b.txt",
        "c:",
        "a/b\0.txt",
    ] {
        match snapshot.read_file(path) {
            Err(SniffError::InvalidRepositoryPath { path: reported, .. }) => {
                assert_eq!(reported, path);
            }
            other => panic!("{path:?} should be rejected, got {other:?}"),
        }
    }
    assert_eq!(read(&snapshot, "a/b.txt"), blob("b\n"));
}

#[test]
fn committed_tree_snapshot_reads_from_other_threads() {
    let dir = TempDir::new().unwrap();
    let repo = init(dir.path());
    stage_blob(&repo, "shared.txt", MODE_FILE, b"shared\n");
    commit_index(&repo, "HEAD", "fixture");
    let snapshot = std::sync::Arc::new(capture(dir.path()));

    let readers: Vec<_> = (0..4)
        .map(|_| {
            let snapshot = std::sync::Arc::clone(&snapshot);
            std::thread::spawn(move || snapshot.read_file("shared.txt").unwrap())
        })
        .collect();
    for reader in readers {
        assert_eq!(reader.join().unwrap(), blob("shared\n"));
    }
}

fn discover(path: &Path) -> GitRepo {
    GitRepo::discover(path)
        .expect("discover")
        .expect("fixture repository")
}

#[test]
fn committed_tree_at_pins_the_named_commit_whatever_head_names() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    write_and_stage(&repo, root, "policy.yaml", "base\n");
    let base = commit_index(&repo, "HEAD", "base");
    write_and_stage(&repo, root, "policy.yaml", "head\n");
    write_and_stage(&repo, root, "added.txt", "added\n");
    let head = commit_index(&repo, "HEAD", "head");

    let git_repo = discover(root);
    let at_base = git_repo.committed_tree_at(&base.to_string()).unwrap();
    let at_head = git_repo.committed_tree_at(&head.to_string()).unwrap();

    assert_eq!(at_base.commit_id(), Some(base.to_string()));
    assert_eq!(read(&at_base, "policy.yaml"), blob("base\n"));
    assert_eq!(read(&at_base, "added.txt"), CommittedEntry::Absent);
    assert_eq!(at_head.commit_id(), Some(head.to_string()));
    assert_eq!(read(&at_head, "policy.yaml"), blob("head\n"));
    // The independent oracle agrees on the pinned tree.
    let tree = String::from_utf8(git(root, &["rev-parse", &format!("{base}^{{tree}}")])).unwrap();
    assert_eq!(at_base.tree_id().as_deref(), Some(tree.trim()));
}

#[test]
fn committed_tree_at_refuses_anything_but_a_full_commit_id() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    write_and_stage(&repo, root, "policy.yaml", "base\n");
    let commit = commit_index(&repo, "HEAD", "base");
    let git_repo = discover(root);
    let full = commit.to_string();

    // A ref name, an abbreviation, and a revision expression are never parsed.
    for spelling in ["HEAD", "main", &full[..12], &format!("{full}^"), ""] {
        assert_git_error(git_repo.committed_tree_at(spelling));
    }
    // A well-formed id of an object that is absent.
    assert_git_error(git_repo.committed_tree_at(&"0".repeat(40)));
    // A tree id names an object that is not a commit.
    let tree = repo.find_commit(commit).unwrap().tree_id().to_string();
    assert_git_error(git_repo.committed_tree_at(&tree));
}

/// Stage `bytes` at a raw byte path with `mode` in the index only, for names
/// that are not UTF-8 or that the host could not create on disk.
fn stage_raw(repo: &Repository, path: &[u8], mode: u32, bytes: &[u8]) {
    let id = repo.blob(bytes).expect("blob");
    let mut raw = entry("placeholder", mode, id);
    raw.path = path.to_vec();
    raw.file_size = bytes.len() as u32;
    let mut index = repo.index().expect("index");
    index.add(&raw).expect("stage raw entry");
    index.write().expect("write index");
}

fn git_path(bytes: &[u8]) -> GitPath {
    GitPath::new(bytes).expect("valid git path")
}

#[test]
fn entries_under_lists_metadata_in_byte_order_without_loading_blobs() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_blob(&repo, "src/lib.rs", MODE_FILE, b"lib\n");
    stage_blob(&repo, "src/bin/tool.sh", MODE_EXECUTABLE, b"#!/bin/sh\n");
    stage_blob(&repo, "src/link", MODE_SYMLINK, b"lib.rs");
    stage_blob(&repo, "src.rs", MODE_FILE, b"sibling\n");
    stage_blob(&repo, "other/readme.md", MODE_FILE, b"other\n");
    let pinned = Oid::from_str("0123456789abcdef0123456789abcdef01234567").unwrap();
    let mut index = repo.index().unwrap();
    index.add(&entry("src/vendor", MODE_GITLINK, pinned)).unwrap();
    index.write().unwrap();
    let commit = commit_index(&repo, "HEAD", "tree");
    let snapshot = discover(root).committed_tree_at(&commit.to_string()).unwrap();

    let collector = sniff::performance::PerformanceCollector::new_shared();
    let listed = sniff::performance::with_current_collector(Some(collector.clone()), || {
        snapshot.entries_under(Some(&git_path(b"src"))).unwrap()
    });
    let counters = collector.snapshot(std::time::Duration::ZERO).counters;
    assert_eq!(
        counters.get(sniff::performance::counters::GIT_BLOB_LOADS).copied().unwrap_or(0),
        0,
        "metadata only: {counters:?}"
    );
    let spelled: Vec<(String, CommittedEntryKind)> = listed
        .iter()
        .map(|entry| (entry.path.escaped(), entry.kind))
        .collect();
    assert_eq!(
        spelled,
        vec![
            ("src/bin/tool.sh".to_owned(), CommittedEntryKind::File { executable: true }),
            ("src/lib.rs".to_owned(), CommittedEntryKind::File { executable: false }),
            ("src/link".to_owned(), CommittedEntryKind::Symlink),
            ("src/vendor".to_owned(), CommittedEntryKind::Submodule),
        ],
        "the sibling src.rs and other/ are outside the prefix"
    );
    assert_eq!(listed[3].object_id, pinned.to_string());
    let lib_blob = repo.revparse_single(&format!("{commit}:src/lib.rs")).unwrap().id();
    assert_eq!(listed[1].object_id, lib_blob.to_string());

    let whole: Vec<String> = snapshot.entries_under(None).unwrap().iter().map(|e| e.path.escaped()).collect();
    assert_eq!(
        whole,
        ["other/readme.md", "src.rs", "src/bin/tool.sh", "src/lib.rs", "src/link", "src/vendor"],
        "the whole tree in git ls-tree -r order"
    );
    // A prefix that is not a directory has nothing under it.
    for prefix in [&b"src/lib.rs"[..], b"src/vendor", b"src/link", b"missing", b"src/missing/deeper"] {
        assert!(snapshot.entries_under(Some(&git_path(prefix))).unwrap().is_empty(), "{prefix:?}");
    }
}

#[test]
fn entries_under_and_read_git_path_on_an_unborn_head_are_empty() {
    let dir = TempDir::new().unwrap();
    init(dir.path());
    let snapshot = capture(dir.path());
    assert!(snapshot.entries_under(None).unwrap().is_empty());
    assert_eq!(snapshot.read_git_path(&git_path(b"a.rs")).unwrap(), CommittedEntry::Absent);
}

#[test]
fn read_git_path_reads_names_read_file_cannot_spell() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_raw(&repo, b"src/caf\xe9.rs", MODE_FILE, b"latin-1 name\n");
    stage_raw(&repo, b"src/back\\slash.rs", MODE_FILE, b"backslash name\n");
    stage_blob(&repo, "src/plain.rs", MODE_FILE, b"plain\n");
    let commit = commit_index(&repo, "HEAD", "names");
    let snapshot = discover(root).committed_tree_at(&commit.to_string()).unwrap();

    assert_eq!(
        snapshot.read_git_path(&git_path(b"src/caf\xe9.rs")).unwrap(),
        CommittedEntry::Blob { bytes: b"latin-1 name\n".to_vec(), executable: false }
    );
    assert_eq!(
        snapshot.read_git_path(&git_path(b"src/back\\slash.rs")).unwrap(),
        CommittedEntry::Blob { bytes: b"backslash name\n".to_vec(), executable: false }
    );
    assert!(snapshot.read_file("src/back\\slash.rs").is_err(), "the string API rejects '\\'");
    // The byte reader agrees with the string reader where both can spell the path.
    assert_eq!(snapshot.read_git_path(&git_path(b"src/plain.rs")).unwrap(), read(&snapshot, "src/plain.rs"));
    assert_eq!(snapshot.read_git_path(&git_path(b"src/plain.rs/below")).unwrap(), CommittedEntry::Absent);
    assert_eq!(snapshot.read_git_path(&git_path(b"src")).unwrap(), CommittedEntry::Directory);
    // Listing keeps the raw bytes, so each entry reads back exactly.
    for listed in snapshot.entries_under(None).unwrap() {
        assert!(matches!(snapshot.read_git_path(&listed.path).unwrap(), CommittedEntry::Blob { .. }), "{}", listed.path);
    }
    let escaped: Vec<String> = snapshot.entries_under(None).unwrap().iter().map(|e| e.path.escaped()).collect();
    assert_eq!(escaped, ["src/back\\\\slash.rs", "src/caf\\xe9.rs", "src/plain.rs"]);
}

#[test]
fn entries_under_a_missing_subtree_object_is_an_error() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_blob(&repo, "src/lib.rs", MODE_FILE, b"lib\n");
    let commit = commit_index(&repo, "HEAD", "tree");
    let snapshot = discover(root).committed_tree_at(&commit.to_string()).unwrap();
    let src_tree = repo.revparse_single(&format!("{commit}:src")).unwrap().id();
    delete_object(&repo, src_tree);
    assert_git_error(snapshot.entries_under(None));
    assert_git_error(snapshot.entries_under(Some(&git_path(b"src"))));
}

#[test]
fn entry_kind_reads_tree_entries_without_their_objects() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_blob(&repo, "pkg/Cargo.toml", MODE_FILE, b"[package]\n");
    stage_blob(&repo, "pkg/run.sh", MODE_EXECUTABLE, b"#!/bin/sh\n");
    stage_blob(&repo, "pkg/link", MODE_SYMLINK, b"run.sh");
    let pinned = Oid::from_str("0123456789abcdef0123456789abcdef01234567").unwrap();
    let mut index = repo.index().unwrap();
    index.add(&entry("pkg/vendor", MODE_GITLINK, pinned)).unwrap();
    index.write().unwrap();
    let commit = commit_index(&repo, "HEAD", "tree");
    let snapshot = discover(root).committed_tree_at(&commit.to_string()).unwrap();
    let manifest = repo.revparse_single(&format!("{commit}:pkg/Cargo.toml")).unwrap().id();
    delete_object(&repo, manifest);

    let kind = |path: &[u8]| snapshot.entry_kind(&git_path(path)).unwrap();
    assert_eq!(kind(b"pkg/Cargo.toml"), Some(CommittedPathKind::File { executable: false }), "its blob is gone");
    assert_eq!(kind(b"pkg/run.sh"), Some(CommittedPathKind::File { executable: true }));
    assert_eq!(kind(b"pkg/link"), Some(CommittedPathKind::Symlink));
    assert_eq!(kind(b"pkg/vendor"), Some(CommittedPathKind::Submodule));
    assert_eq!(kind(b"pkg"), Some(CommittedPathKind::Directory));
    assert_eq!(kind(b"pkg/missing"), None);
    assert_eq!(kind(b"pkg/run.sh/below"), None);
    assert_git_error(snapshot.read_git_path(&git_path(b"pkg/Cargo.toml")));

    let pkg_tree = repo.revparse_single(&format!("{commit}:pkg")).unwrap().id();
    delete_object(&repo, pkg_tree);
    assert_git_error(snapshot.entry_kind(&git_path(b"pkg/Cargo.toml")));
    assert_eq!(snapshot.entry_kind(&git_path(b"pkg")).unwrap(), Some(CommittedPathKind::Directory));
}

#[test]
fn committed_tree_entries_list_every_leaf_with_mode_object_and_gitlinks() {
    use sniff::filesystem::git::{LeafMode, TreeLeaf};

    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_blob(&repo, "a.txt", MODE_FILE, b"a\n");
    stage_blob(&repo, "bin/run.sh", MODE_EXECUTABLE, b"#!/bin/sh\n");
    stage_blob(&repo, "link", MODE_SYMLINK, b"a.txt");
    stage_raw(&repo, b"caf\x80.txt", MODE_FILE, b"bytes\n");
    let pinned_submodule = Oid::from_str("0123456789abcdef0123456789abcdef01234567").unwrap();
    let mut index = repo.index().unwrap();
    index
        .add(&entry("vendor/sub", MODE_GITLINK, pinned_submodule))
        .unwrap();
    index.write().unwrap();
    commit_index(&repo, "HEAD", "entries fixture");

    let snapshot = capture(root);
    let entries = snapshot.entries().expect("entries");

    // The independent oracle: `<mode> SP <type> SP <oid> TAB <path> NUL`.
    let listing = git(root, &["ls-tree", "-r", "-z", "--full-tree", "HEAD"]);
    let mut expected = std::collections::BTreeMap::new();
    for record in listing.split(|byte| *byte == 0).filter(|r| !r.is_empty()) {
        let tab = record.iter().position(|byte| *byte == b'\t').unwrap();
        let meta = std::str::from_utf8(&record[..tab]).unwrap();
        let fields: Vec<&str> = meta.split(' ').collect();
        let mode = match fields[0] {
            "100644" => LeafMode::Regular,
            "100755" => LeafMode::Executable,
            "120000" => LeafMode::Symlink,
            "160000" => LeafMode::Gitlink,
            other => panic!("unexpected mode {other}"),
        };
        assert_eq!(mode.as_octal(), fields[0]);
        expected.insert(
            record[tab + 1..].to_vec(),
            TreeLeaf {
                mode,
                object_id: fields[2].to_owned(),
            },
        );
    }
    assert_eq!(entries, expected);
    assert_eq!(entries.len(), 5, "the gitlink and the non-UTF-8 name are listed");
    assert_eq!(
        entries[b"vendor/sub".as_slice()].object_id,
        pinned_submodule.to_string()
    );

    // Byte-native reads reach names the string API cannot spell.
    assert_eq!(
        snapshot.read_file_bytes(b"caf\x80.txt").unwrap(),
        blob("bytes\n")
    );
    assert_eq!(
        snapshot.read_file_bytes(b"bin/run.sh").unwrap(),
        CommittedEntry::Blob {
            bytes: b"#!/bin/sh\n".to_vec(),
            executable: true,
        }
    );
    assert_eq!(
        snapshot.read_file_bytes(b"vendor/sub").unwrap(),
        CommittedEntry::Submodule {
            commit_id: pinned_submodule.to_string()
        }
    );
    // `\` and a drive-like prefix are ordinary name bytes in a Git path.
    assert_eq!(
        snapshot.read_file_bytes(b"a\\b.txt").unwrap(),
        CommittedEntry::Absent
    );
    assert_eq!(
        snapshot.read_file_bytes(b"C:/a.txt").unwrap(),
        CommittedEntry::Absent
    );
    for invalid in [&b""[..], b"/a.txt", b"a//b", b"./a.txt", b"../a.txt", b"a\0b"] {
        assert!(
            matches!(
                snapshot.read_file_bytes(invalid),
                Err(SniffError::InvalidRepositoryPath { .. })
            ),
            "{invalid:?} should be rejected"
        );
    }

    // The legacy projections are unchanged: `paths()` still refuses a
    // non-UTF-8 name, and `read_file` still validates its string.
    assert_git_error(snapshot.paths());
    assert_eq!(read(&snapshot, "a.txt"), blob("a\n"));
    assert!(matches!(
        snapshot.read_file("a\\b.txt"),
        Err(SniffError::InvalidRepositoryPath { .. })
    ));
}

#[test]
fn committed_tree_entries_and_pins_type_missing_objects() {
    use sniff::filesystem::git::ObjectError;

    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    stage_blob(&repo, "dir/inner.txt", MODE_FILE, b"inner\n");
    let commit = commit_index(&repo, "HEAD", "fixture");
    let head_tree = repo.head().unwrap().peel_to_tree().unwrap();
    let subtree = head_tree.get_path(Path::new("dir")).unwrap().id();
    let root_tree = head_tree.id();

    let git_repo = discover(root);
    let snapshot = git_repo.pin_commit_tree(&commit.to_string()).unwrap();
    assert_eq!(snapshot.commit_id(), Some(commit.to_string()));
    assert_eq!(snapshot.entries().unwrap().len(), 1);

    delete_object(&repo, subtree);
    match snapshot.entries() {
        Err(ObjectError::Missing { object_id }) => assert_eq!(object_id, subtree.to_string()),
        other => panic!("expected a missing tree, got {other:?}"),
    }
    delete_object(&repo, root_tree);
    match git_repo.pin_commit_tree(&commit.to_string()) {
        Err(ObjectError::Missing { object_id }) => assert_eq!(object_id, root_tree.to_string()),
        other => panic!("expected a missing root tree, got {other:?}"),
    }
    assert!(matches!(
        git_repo.pin_commit_tree(&"0".repeat(40)),
        Err(ObjectError::Missing { .. })
    ));
    assert!(matches!(
        git_repo.pin_commit_tree("HEAD"),
        Err(ObjectError::Unreadable { .. })
    ));
}

#[test]
fn committed_tree_resolve_commit_peels_tags_and_types_failures() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    let repo = init(root);
    write_and_stage(&repo, root, "a.txt", "a\n");
    let commit = commit_index(&repo, "HEAD", "base");
    let signature = Signature::new("Tagger", "tag@sniff.test", &git2::Time::new(0, 0)).unwrap();
    let object = repo.find_object(commit, None).unwrap();
    repo.tag("v1", &object, &signature, "annotated", false).unwrap();

    let git_repo = discover(root);
    for revision in ["main", "HEAD", "v1", &commit.to_string()[..10]] {
        assert_eq!(git_repo.resolve_commit(revision).unwrap(), commit.to_string(), "{revision}");
    }
    assert!(matches!(
        git_repo.resolve_commit("no-such-ref"),
        Err(SniffError::UnresolvedReference { .. })
    ));
    assert!(matches!(
        git_repo.resolve_commit(""),
        Err(SniffError::UnresolvedReference { .. })
    ));
    assert!(matches!(
        git_repo.resolve_commit("HEAD^{tree}"),
        Err(SniffError::NonCommitReference { kind: "tree", .. })
    ));
}
