//! Capture tests against hermetic temporary repositories.
//!
//! Every fixture is built with the `git` CLI isolated from the host's
//! configuration (no system or global config, a private `HOME`, an empty
//! hooks directory, fixed identities and dates, no signing). Commit history
//! is written in one `git fast-import` stream, so modes, symbolic links,
//! gitlinks, and non-UTF-8 names need no filesystem support.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use super::{CaptureHooks, Captured, capture};
use crate::report::{
    DiagnosticCode, Digest, Entry, FileChange, FileKind, GitOid, GitPath, Outcome, RenameEvidence, Side, SideKind,
};
use crate::side::ReadOutcome;
use crate::{AnalysisRequest, Comparison};

const SUBMODULE_COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

/// `(mode, path, content)` of one committed leaf.
type TreeFile<'a> = (&'a str, &'a [u8], &'a [u8]);

struct Fixture {
    _dir: tempfile::TempDir,
    base: PathBuf,
    root: PathBuf,
}

/// A `git` command isolated from the host configuration, run in `cwd`.
fn git_command(base: &Path, cwd: &Path) -> Command {
    let home = base.join("home");
    let mut command = Command::new("git");
    command
        .current_dir(cwd)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", &home)
        .env("GIT_AUTHOR_NAME", "Fixture")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.invalid")
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_NAME", "Fixture")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.invalid")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .arg("-c")
        .arg(format!("core.hooksPath={}", base.join("hooks").display()))
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false", "-c", "core.autocrlf=false"]);
    command
}

fn run(mut command: Command, stdin: Option<&[u8]>) -> std::process::Output {
    command.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().expect("`git` is on PATH");
    if let Some(bytes) = stdin {
        use std::io::Write as _;
        child.stdin.take().expect("piped stdin").write_all(bytes).expect("write stdin");
    }
    child.wait_with_output().expect("wait for git")
}

impl Fixture {
    fn new() -> Self {
        Self::init(false)
    }

    fn bare() -> Self {
        Self::init(true)
    }

    fn init(bare: bool) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let base = dir.path().to_path_buf();
        std::fs::create_dir_all(base.join("home")).unwrap();
        std::fs::write(base.join("home/.gitconfig"), "").unwrap();
        std::fs::create_dir_all(base.join("hooks")).unwrap();
        let root = base.join("repo");
        std::fs::create_dir_all(&root).unwrap();
        let fixture = Self { _dir: dir, base, root };
        if bare {
            fixture.git(&["init", "-q", "--bare", "-b", "main"]);
        } else {
            fixture.git(&["init", "-q", "-b", "main"]);
        }
        fixture
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.root, args)
    }

    fn git_in(&self, cwd: &Path, args: &[&str]) -> String {
        let mut command = git_command(&self.base, cwd);
        command.args(args);
        let output = run(command, None);
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    }

    /// Write `commits` onto `refs/heads/main` in one fast-import stream.
    /// Each commit lists its whole tree as `(mode, path, content)`; a
    /// `160000` entry's content is the pinned commit id.
    fn import(&self, commits: &[&[TreeFile<'_>]]) {
        self.import_stream(&commit_stream("refs/heads/main", commits, 1, None));
    }

    fn import_stream(&self, stream: &[u8]) {
        let mut command = git_command(&self.base, &self.root);
        command.args(["fast-import", "--quiet"]);
        let output = run(command, Some(stream));
        assert!(
            output.status.success(),
            "fast-import failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn write(&self, path: &str, bytes: &[u8]) {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn capture(&self, comparison: Comparison) -> Captured {
        self.capture_with(comparison, &CaptureHooks::default())
    }

    fn capture_with(&self, comparison: Comparison, hooks: &CaptureHooks) -> Captured {
        capture(&AnalysisRequest::new(&self.root, comparison), hooks)
    }
}

fn quote(path: &[u8]) -> String {
    let mut out = String::from("\"");
    for byte in path {
        match byte {
            b'"' | b'\\' => {
                out.push('\\');
                out.push(*byte as char);
            }
            0x20..=0x7e => out.push(*byte as char),
            _ => out.push_str(&format!("\\{byte:03o}")),
        }
    }
    out.push('"');
    out
}

fn commit_stream(
    reference: &str,
    commits: &[&[TreeFile<'_>]],
    first_mark: usize,
    from: Option<usize>,
) -> Vec<u8> {
    let mut out = Vec::new();
    for (offset, files) in commits.iter().enumerate() {
        let mark = first_mark + offset;
        let message = format!("commit {mark}\n");
        out.extend_from_slice(
            format!(
                "commit {reference}\nmark :{mark}\nauthor Fixture <fixture@example.invalid> 1767225600 +0000\n\
                 committer Fixture <fixture@example.invalid> 1767225600 +0000\ndata {}\n{message}",
                message.len()
            )
            .as_bytes(),
        );
        if offset == 0
            && let Some(from) = from
        {
            out.extend_from_slice(format!("from :{from}\n").as_bytes());
        }
        out.extend_from_slice(b"deleteall\n");
        for (mode, path, content) in *files {
            if *mode == "160000" {
                let id = std::str::from_utf8(content).unwrap();
                out.extend_from_slice(format!("M 160000 {id} {}\n", quote(path)).as_bytes());
            } else {
                out.extend_from_slice(format!("M {mode} inline {}\ndata {}\n", quote(path), content.len()).as_bytes());
                out.extend_from_slice(content);
                out.push(b'\n');
            }
        }
        out.push(b'\n');
    }
    out
}

fn rows_at<'a>(captured: &'a Captured, path: &str) -> Vec<&'a FileChange> {
    let path = GitPath::from(path);
    captured
        .files
        .iter()
        .filter(|row| row.old_path.as_ref() == Some(&path) || row.new_path.as_ref() == Some(&path))
        .collect()
}

fn row<'a>(captured: &'a Captured, path: &str) -> &'a FileChange {
    let rows = rows_at(captured, path);
    assert_eq!(rows.len(), 1, "{path}: expected one row in {:#?}", captured.files);
    rows[0]
}

fn codes(captured: &Captured) -> Vec<DiagnosticCode> {
    captured.findings.diagnostics.iter().map(|diagnostic| diagnostic.code).collect()
}

fn blob(content: &[u8]) -> Entry {
    Entry::Blob {
        executable: false,
        digest: Digest::of_bytes(content),
    }
}

fn read_bytes(snapshot: &dyn crate::side::Snapshot, path: &str) -> Vec<u8> {
    match snapshot.read(path.as_bytes(), u64::MAX) {
        Ok(ReadOutcome::Bytes(bytes)) => bytes.to_vec(),
        other => panic!("{path}: expected bytes, got {other:?}"),
    }
}

#[test]
fn capture_commits_reports_each_change_kind() {
    let fixture = Fixture::new();
    fixture.import(&[
        &[
            ("100644", b"keep.txt", b"same\n"),
            ("100644", b"edit.txt", b"v1\n"),
            ("100644", b"gone.txt", b"bye\n"),
            ("100644", b"move-src.txt", b"unique moved content\n"),
            ("100644", b"run.sh", b"#!/bin/sh\n"),
            ("100644", b"link", b"target-text"),
            ("100644", b"thing", b"a file\n"),
            ("100644", b"dup.txt", b"dup\n"),
        ],
        &[
            ("100644", b"keep.txt", b"same\n"),
            ("100644", b"edit.txt", b"v2\n"),
            ("100644", b"added.txt", b"new\n"),
            ("100644", b"move-dst.txt", b"unique moved content\n"),
            ("100755", b"run.sh", b"#!/bin/sh\n"),
            ("120000", b"link", b"target-text"),
            ("100644", b"thing/inner.txt", b"inner\n"),
            ("100644", b"dup-a.txt", b"dup\n"),
            ("100644", b"dup-b.txt", b"dup\n"),
        ],
    ]);

    let captured = fixture.capture(Comparison::Commits {
        base: "main~1".into(),
        head: "main".into(),
    });

    assert_eq!(captured.outcome, Outcome::Completed, "{:?}", captured.findings);
    assert!(rows_at(&captured, "keep.txt").is_empty());
    let edit = row(&captured, "edit.txt");
    assert_eq!((edit.kind, edit.content_changed, edit.mode_changed), (FileKind::Modified, true, false));
    assert_eq!(edit.new_entry, Some(blob(b"v2\n")));
    assert_eq!(row(&captured, "gone.txt").kind, FileKind::Deleted);
    assert_eq!(row(&captured, "added.txt").kind, FileKind::Added);
    let moved = row(&captured, "move-dst.txt");
    assert_eq!(moved.kind, FileKind::Renamed);
    assert_eq!(moved.old_path, Some(GitPath::from("move-src.txt")));
    assert_eq!(moved.rename_evidence, Some(RenameEvidence::IdenticalContent));
    assert!(!moved.content_changed && !moved.mode_changed);
    let chmod = row(&captured, "run.sh");
    assert_eq!(
        (chmod.kind, chmod.content_changed, chmod.mode_changed, chmod.type_changed),
        (FileKind::Modified, false, true, false)
    );
    let link = row(&captured, "link");
    assert_eq!(
        (link.kind, link.content_changed, link.mode_changed, link.type_changed),
        (FileKind::TypeChanged, false, true, true)
    );
    assert_eq!(
        link.new_entry,
        Some(Entry::Symlink {
            digest: Digest::of_bytes(b"target-text")
        })
    );
    // A file replaced by a directory keeps the old leaf and each new one.
    assert_eq!(row(&captured, "thing").kind, FileKind::Deleted);
    assert_eq!(row(&captured, "thing/inner.txt").kind, FileKind::Added);
    // One removal, two identical additions: ambiguous, so no rename.
    assert_eq!(row(&captured, "dup.txt").kind, FileKind::Deleted);
    assert_eq!(row(&captured, "dup-a.txt").kind, FileKind::Added);
    assert_eq!(row(&captured, "dup-b.txt").kind, FileKind::Added);
    assert!(captured.files.iter().all(|row| row.staging.is_none()));

    let base = captured.comparison.base.as_ref().unwrap();
    assert_eq!((base.kind, base.revision.as_deref(), base.complete), (SideKind::Commit, Some("main~1"), true));
    assert!(base.inventory_id.is_some() && captured.comparison.comparison_id.is_some());
    assert_eq!(read_bytes(captured.old.as_ref(), "edit.txt"), b"v1\n");
    assert_eq!(read_bytes(captured.new.as_ref(), "edit.txt"), b"v2\n");
    assert_eq!(read_bytes(captured.old.as_ref(), "keep.txt"), b"same\n", "lazy read of an unchanged leaf");
    assert!(matches!(
        captured.new.read(b"edit.txt", 1),
        Ok(ReadOutcome::TooLarge)
    ));
    assert_eq!(captured.new.entries().get(b"keep.txt".as_slice()), Some(&blob(b"same\n")));
    assert_eq!(captured.new.entries().len(), 9);

    let again = fixture.capture(Comparison::Commits {
        base: "main~1".into(),
        head: "main".into(),
    });
    assert_eq!(again.comparison, captured.comparison, "identities are deterministic");
    assert_eq!(again.files, captured.files);
}

#[test]
fn capture_commits_keeps_gitlinks_and_byte_paths() {
    let fixture = Fixture::bare();
    fixture.import(&[
        &[
            ("160000", b"vendor/a", SUBMODULE_COMMIT.as_bytes()),
            ("100644", b"caf\x80.txt", b"old\n"),
        ],
        &[
            ("160000", b"vendor/b", SUBMODULE_COMMIT.as_bytes()),
            ("100644", b"caf\x80.txt", b"new\n"),
        ],
    ]);

    let captured = fixture.capture(Comparison::Commits {
        base: "main~1".into(),
        head: "main".into(),
    });

    assert_eq!(captured.outcome, Outcome::Completed, "{:?}", captured.findings);
    assert_eq!(captured.repo_root, None, "a bare repository has no worktree root");
    let moved = row(&captured, "vendor/b");
    assert_eq!(moved.kind, FileKind::Renamed);
    assert_eq!(moved.rename_evidence, Some(RenameEvidence::IdenticalPointer));
    assert_eq!(
        moved.new_entry,
        Some(Entry::Gitlink {
            commit: GitOid(SUBMODULE_COMMIT.into())
        })
    );
    let byte_path = GitPath::new(b"caf\x80.txt".to_vec());
    let edited = captured.files.iter().find(|row| row.new_path.as_ref() == Some(&byte_path)).unwrap();
    assert_eq!(edited.kind, FileKind::Modified);
    assert!(
        matches!(captured.new.read(b"vendor/b", u64::MAX), Ok(ReadOutcome::Absent)),
        "gitlinks have no bytes"
    );

    for local in [Comparison::Worktree, Comparison::Staged] {
        let captured = fixture.capture(local);
        assert_eq!(captured.outcome, Outcome::Failed);
        assert_eq!(codes(&captured), [DiagnosticCode::WorktreeRequired]);
    }
}

#[test]
fn capture_commits_rejects_unresolved_and_non_commit_revisions() {
    let fixture = Fixture::new();
    fixture.import(&[&[("100644", b"a.txt", b"a\n")]]);
    fixture.import_stream(
        b"tag v1\nfrom refs/heads/main\ntagger Fixture <fixture@example.invalid> 1767225600 +0000\ndata 4\nv1!\n\n",
    );

    let missing = fixture.capture(Comparison::Commits {
        base: "no-such-branch".into(),
        head: "v1".into(),
    });
    assert_eq!(missing.outcome, Outcome::Failed);
    assert_eq!(missing.findings.diagnostics.len(), 1);
    assert_eq!(missing.findings.diagnostics[0].code, DiagnosticCode::RevisionNotFound);
    assert_eq!(missing.findings.diagnostics[0].side, Some(Side::Old.into()));
    assert!(missing.files.is_empty());
    let base = missing.comparison.base.as_ref().unwrap();
    assert_eq!((base.revision.as_deref(), base.complete), (Some("no-such-branch"), false));
    let head = missing.comparison.head.as_ref().unwrap();
    // The annotated tag peels to the commit it names.
    assert_eq!(head.commit.as_ref().map(|id| id.0.as_str()), Some(fixture.git(&["rev-parse", "main"]).as_str()));
    assert!(head.complete && head.inventory_id.is_none());
    assert!(missing.comparison.comparison_id.is_none() && missing.comparison.options_digest.is_none());

    let tree = fixture.capture(Comparison::Commits {
        base: "main".into(),
        head: "main^{tree}".into(),
    });
    assert_eq!(tree.outcome, Outcome::Failed);
    assert_eq!(codes(&tree), [DiagnosticCode::RevisionNotCommit]);
    assert_eq!(tree.findings.diagnostics[0].side, Some(Side::New.into()));
}

#[test]
fn capture_outside_a_repository_fails() {
    let dir = tempfile::tempdir().unwrap();
    let captured = capture(&AnalysisRequest::new(dir.path(), Comparison::Worktree), &CaptureHooks::default());
    assert_eq!(captured.outcome, Outcome::Failed);
    assert_eq!(codes(&captured), [DiagnosticCode::NotARepository]);
    assert!(captured.comparison.repository.is_none());
}

#[test]
fn capture_local_modes_separate_staged_from_disk() {
    let fixture = Fixture::new();
    fixture.import(&[&[
        ("100644", b"a.txt", b"v1\n"),
        ("100644", b"b.txt", b"b1\n"),
        ("100644", b"c.txt", b"c1\n"),
    ]]);
    fixture.git(&["reset", "-q", "--hard"]);
    fixture.write("a.txt", b"v2\n");
    fixture.write("b.txt", b"b2\n");
    fixture.write("new.txt", b"staged addition\n");
    fixture.write("ita.txt", b"intent\n");
    fixture.git(&["add", "a.txt", "b.txt", "new.txt"]);
    fixture.git(&["add", "-N", "ita.txt"]);
    fixture.write("a.txt", b"v3\n");
    fixture.write("b.txt", b"b1\n");
    std::fs::remove_file(fixture.root.join("new.txt")).unwrap();
    fixture.write("u.txt", b"untracked\n");

    let staged = fixture.capture(Comparison::Staged);
    assert_eq!(staged.outcome, Outcome::Completed, "{:?}", staged.findings);
    assert_eq!(staged.comparison.head.as_ref().unwrap().kind, SideKind::Index);
    assert_eq!(row(&staged, "a.txt").new_entry, Some(blob(b"v2\n")));
    assert_eq!(row(&staged, "b.txt").new_entry, Some(blob(b"b2\n")));
    assert_eq!(row(&staged, "new.txt").kind, FileKind::Added);
    assert!(rows_at(&staged, "u.txt").is_empty() && rows_at(&staged, "ita.txt").is_empty());
    let staging = row(&staged, "a.txt").staging.clone().unwrap();
    assert!(staging.staged && !staging.unstaged && !staging.untracked);
    assert_eq!(read_bytes(staged.new.as_ref(), "a.txt"), b"v2\n");

    let worktree = fixture.capture(Comparison::Worktree);
    assert_eq!(worktree.outcome, Outcome::Completed, "{:?}", worktree.findings);
    let a = row(&worktree, "a.txt");
    assert_eq!((a.kind, a.new_entry.clone()), (FileKind::Modified, Some(blob(b"v3\n"))));
    let staging = a.staging.clone().unwrap();
    assert!(staging.staged && staging.unstaged && !staging.untracked);
    assert_eq!(staging.staged_entry, Some(blob(b"v2\n")));
    assert_eq!(read_bytes(worktree.new.as_ref(), "a.txt"), b"v3\n");

    // Staged, then restored on disk.
    let b = row(&worktree, "b.txt");
    assert_eq!(b.kind, FileKind::UnchangedOnDisk);
    assert_eq!((b.old_entry.clone(), b.new_entry.clone()), (Some(blob(b"b1\n")), Some(blob(b"b1\n"))));
    assert_eq!(b.staging.as_ref().unwrap().staged_entry, Some(blob(b"b2\n")));
    assert!(!b.content_changed && !b.mode_changed && !b.type_changed);

    // A staged addition deleted from disk keeps its path and staged entry.
    let undone = row(&worktree, "new.txt");
    assert_eq!(undone.kind, FileKind::UnchangedOnDisk);
    assert_eq!((undone.old_entry.as_ref(), undone.new_entry.as_ref()), (None, None));
    assert_eq!(undone.new_path, Some(GitPath::from("new.txt")));
    assert_eq!(
        undone.staging.as_ref().unwrap().staged_entry,
        Some(blob(b"staged addition\n"))
    );

    let untracked = row(&worktree, "u.txt");
    assert_eq!(untracked.kind, FileKind::Added);
    assert!(untracked.staging.as_ref().unwrap().untracked);
    let intent = row(&worktree, "ita.txt");
    assert_eq!(intent.kind, FileKind::Added);
    let intent = intent.staging.clone().unwrap();
    assert_eq!((intent.intent_to_add, intent.staged, intent.unstaged), (Some(true), false, true));
    assert!(rows_at(&worktree, "c.txt").is_empty());

    let again = fixture.capture(Comparison::Worktree);
    assert_eq!(again.comparison, worktree.comparison, "identities are deterministic");
    assert!(worktree.comparison.comparison_id.is_some());
    assert_ne!(
        worktree.comparison.head.as_ref().unwrap().inventory_id,
        staged.comparison.head.as_ref().unwrap().inventory_id
    );
}

#[test]
fn capture_unborn_head_uses_an_empty_base() {
    let fixture = Fixture::new();
    fixture.write("first.txt", b"first\n");
    fixture.git(&["add", "first.txt"]);

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let captured = fixture.capture(comparison);
        assert_eq!(captured.outcome, Outcome::Completed, "{:?}", captured.findings);
        let base = captured.comparison.base.as_ref().unwrap();
        assert_eq!((base.kind, base.commit.as_ref(), base.complete), (SideKind::Empty, None, true));
        assert_eq!(base.inventory_id, Some(super::identity::empty_side()));
        assert_eq!(captured.comparison.head.as_ref().unwrap().index_head, None);
        assert_eq!(row(&captured, "first.txt").kind, FileKind::Added);
    }
}

#[test]
fn capture_conflicted_index_fails() {
    let fixture = Fixture::new();
    let mut stream = commit_stream("refs/heads/main", &[&[("100644", b"f.txt", b"base\n")]], 1, None);
    stream.extend(commit_stream("refs/heads/main", &[&[("100644", b"f.txt", b"ours\n")]], 2, None));
    stream.extend(commit_stream("refs/heads/other", &[&[("100644", b"f.txt", b"theirs\n")]], 3, Some(1)));
    fixture.import_stream(&stream);
    fixture.git(&["reset", "-q", "--hard"]);
    let mut merge = git_command(&fixture.base, &fixture.root);
    merge.args(["merge", "-q", "other"]);
    assert!(!run(merge, None).status.success(), "the merge conflicts");

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let captured = fixture.capture(comparison);
        assert_eq!(captured.outcome, Outcome::Failed);
        assert_eq!(codes(&captured), [DiagnosticCode::IndexConflicted]);
        assert!(captured.files.is_empty() && captured.new.entries().is_empty());
        assert!(captured.comparison.base.as_ref().unwrap().complete);
    }
}

#[test]
fn capture_worktree_excludes_ignored_files_and_nested_repositories() {
    let fixture = Fixture::new();
    fixture.import(&[&[("100644", b".gitignore", b"*.log\n")]]);
    fixture.git(&["reset", "-q", "--hard"]);
    fixture.write("debug.log", b"ignored\n");
    fixture.write("kept/new.txt", b"kept\n");
    fixture.write("nested/inner.txt", b"inner\n");
    fixture.git_in(&fixture.root.join("nested"), &["init", "-q"]);

    let captured = fixture.capture(Comparison::Worktree);

    assert_eq!(captured.outcome, Outcome::Completed, "{:?}", captured.findings);
    let paths: Vec<_> = captured.files.iter().filter_map(|row| row.any_path()).collect();
    assert_eq!(paths, [&GitPath::from("kept/new.txt")]);
    assert!(captured.new.entries().keys().all(|path| !path.starts_with(b"nested/")));
}

#[test]
fn capture_never_runs_clean_filters_and_keeps_raw_bytes() {
    let fixture = Fixture::new();
    fixture.import(&[&[
        ("100644", b".gitattributes", b"*.txt filter=marker text\n"),
        ("100644", b"notes.txt", b"a\nb\n"),
    ]]);
    fixture.git(&["reset", "-q", "--hard"]);
    let marker = fixture.base.join("filter-ran");
    fixture.git(&["config", "filter.marker.clean", &format!("touch '{}'", marker.display())]);
    fixture.git(&["config", "core.autocrlf", "true"]);
    fixture.write("notes.txt", b"a\r\nb\r\n");

    let worktree = fixture.capture(Comparison::Worktree);
    let staged = fixture.capture(Comparison::Staged);

    assert!(!marker.exists(), "capture must not run the clean filter");
    assert_eq!(worktree.outcome, Outcome::Completed, "{:?}", worktree.findings);
    let notes = row(&worktree, "notes.txt");
    assert_eq!(notes.kind, FileKind::Modified, "raw CRLF bytes differ from the LF blob");
    assert_eq!(notes.new_entry, Some(blob(b"a\r\nb\r\n")));
    assert!(staged.files.is_empty());
    #[cfg(unix)]
    {
        // Control: the configured filter does run through Git itself.
        fixture.git(&["add", "notes.txt"]);
        assert!(marker.exists(), "the fixture filter is live");
    }
}

#[test]
fn capture_changed_during_read_is_partial() {
    let fixture = Fixture::new();
    fixture.import(&[&[
        ("100644", b"a.txt", b"one\n"),
        ("100644", b"b.txt", b"two\n"),
        ("100644", b"c.txt", b"three\n"),
    ]]);
    fixture.git(&["reset", "-q", "--hard"]);
    fixture.write("a.txt", b"one, edited\n");
    fixture.write("b.txt", b"two, edited\n");
    let hooks = CaptureHooks {
        after_read: Some(Arc::new(|root: &Path, path: &[u8]| {
            if path == b"a.txt" {
                std::fs::write(root.join("a.txt"), b"replaced while it was read\n").unwrap();
            }
        })),
        fail_reads: vec![b"c.txt".to_vec()],
        ..CaptureHooks::default()
    };

    let captured = fixture.capture_with(Comparison::Worktree, &hooks);

    assert_eq!(captured.outcome, Outcome::Partial);
    assert_eq!(codes(&captured), [DiagnosticCode::CaptureChanged, DiagnosticCode::CaptureFailed]);
    let changed = &captured.findings.diagnostics[0];
    assert_eq!((changed.side, changed.path.clone()), (Some(Side::New.into()), Some(GitPath::from("a.txt"))));
    assert!(rows_at(&captured, "a.txt").is_empty() && rows_at(&captured, "c.txt").is_empty());
    assert_eq!(row(&captured, "b.txt").kind, FileKind::Modified);
    let head = captured.comparison.head.as_ref().unwrap();
    assert!(!head.complete && head.inventory_id.is_none());
    assert!(captured.comparison.comparison_id.is_none());
    assert_eq!(
        captured.new.read(b"a.txt", u64::MAX).unwrap_err().code,
        DiagnosticCode::CaptureChanged
    );
}

#[test]
fn capture_reports_an_index_changed_after_inventory() {
    let fixture = Fixture::new();
    fixture.import(&[&[("100644", b"a.txt", b"one\n")]]);
    fixture.git(&["reset", "-q", "--hard"]);
    fixture.write("a.txt", b"one, edited\n");
    let base = fixture.base.clone();
    let hooks = CaptureHooks {
        after_inventory: Some(Arc::new(move |root: &Path| {
            let mut add = git_command(&base, root);
            add.args(["add", "a.txt"]);
            assert!(run(add, None).status.success());
        })),
        ..CaptureHooks::default()
    };

    let captured = fixture.capture_with(Comparison::Worktree, &hooks);

    assert_eq!(captured.outcome, Outcome::Partial);
    assert_eq!(codes(&captured), [DiagnosticCode::PinChanged]);
    assert_eq!(captured.findings.diagnostics[0].side, Some(Side::New.into()));
    let a = row(&captured, "a.txt");
    assert!(!a.staging.as_ref().unwrap().staged, "the pinned index, not the refreshed one");
}

#[test]
fn capture_reads_gitlink_checkout_heads_only() {
    let fixture = Fixture::new();
    fixture.import(&[&[
        ("160000", b"uninit", SUBMODULE_COMMIT.as_bytes()),
        ("160000", b"live", SUBMODULE_COMMIT.as_bytes()),
    ]]);
    fixture.git(&["reset", "-q", "--hard"]);
    let live = fixture.root.join("live");
    std::fs::create_dir_all(&live).unwrap();
    fixture.git_in(&live, &["init", "-q", "-b", "main"]);
    fixture.git_in(&live, &["commit", "-q", "--allow-empty", "-m", "inner"]);
    // Dirty content inside the checkout is never inspected.
    std::fs::write(live.join("dirty.txt"), b"dirty\n").unwrap();
    let inner_head = fixture.git_in(&live, &["rev-parse", "HEAD"]);

    let captured = fixture.capture(Comparison::Worktree);

    assert_eq!(captured.outcome, Outcome::Completed, "{:?}", captured.findings);
    assert!(rows_at(&captured, "uninit").is_empty(), "an uninitialized gitlink keeps its pointer");
    let moved = row(&captured, "live");
    assert_eq!(moved.kind, FileKind::Modified);
    assert_eq!(moved.new_entry, Some(Entry::Gitlink { commit: GitOid(inner_head) }));
    assert_eq!(captured.files.len(), 1);
}

#[cfg(unix)]
#[test]
fn capture_worktree_reads_links_and_modes_raw() {
    use std::os::unix::fs::PermissionsExt as _;
    let fixture = Fixture::new();
    fixture.import(&[&[("100644", b"run.sh", b"#!/bin/sh\n")]]);
    fixture.git(&["reset", "-q", "--hard"]);
    let script = fixture.root.join("run.sh");
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("../outside/target", fixture.root.join("lnk")).unwrap();

    let captured = fixture.capture(Comparison::Worktree);

    assert_eq!(captured.outcome, Outcome::Completed, "{:?}", captured.findings);
    let chmod = row(&captured, "run.sh");
    assert_eq!(
        (chmod.kind, chmod.content_changed, chmod.mode_changed),
        (FileKind::Modified, false, true)
    );
    let link = row(&captured, "lnk");
    assert_eq!(link.kind, FileKind::Added);
    assert_eq!(
        link.new_entry,
        Some(Entry::Symlink {
            digest: Digest::of_bytes(b"../outside/target")
        })
    );
    assert_eq!(read_bytes(captured.new.as_ref(), "lnk"), b"../outside/target");
}

