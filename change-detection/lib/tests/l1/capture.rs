//! Capture contracts through the public `analyze` API: hermetic Git
//! fixtures for every comparison mode and capture boundary.
//!
//! Committed content that a host may not be able to materialize (symbolic
//! links, gitlinks, non-UTF-8 names, Windows-reserved names, mode bits) is
//! written straight into Git objects with `git fast-import`,
//! `git hash-object -w`, `git mktree`, or `git update-index --cacheinfo`,
//! never through the filesystem, so the `commits` assertions hold on every
//! host. Live symbolic-link and executable-bit behavior is asserted per
//! platform. Mutation during capture is injected through
//! `change_detection::testing::analyze_with_hooks`, never with sleeps.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use change_detection::report::{
    DependencyChange, DiagnosticCode, Digest, Entry, FileChange, FileKind, GitOid, GitPath, LimitCode, Origin, Outcome,
    RenameEvidence, Report, Side, SideKind, SideOrBoth,
};
use change_detection::testing::{CaptureHooks, analyze_with_hooks};
use change_detection::{AnalysisRequest, Comparison, SideTestInputFacts, TestInputFacts, TestInputReference, TestReader};

use crate::common::{Repo, assert_schema_valid};

const POINTER_A: &str = "0123456789abcdef0123456789abcdef01234567";
const POINTER_B: &str = "89abcdef0123456789abcdef0123456789abcdef";

// ---------------------------------------------------------------------------
// Fixture helpers

/// `(mode, path, content)` of one committed leaf; a `160000` leaf's content
/// is the commit id it points at.
type TreeFile<'a> = (&'a str, &'a [u8], &'a [u8]);

/// Run `git` in `cwd` with the same hermetic environment as `Repo::git`,
/// plus `core.protectNTFS=false` so Git for Windows accepts tree names NTFS
/// cannot hold (they are never checked out).
fn git_raw(repo: &Repo, cwd: &Path, args: &[&str], stdin: Option<&[u8]>) -> Output {
    let mut command = Command::new("git");
    command
        .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.autocrlf=false", "-c", "core.protectNTFS=false"])
        .args(args)
        .current_dir(cwd)
        .env("HOME", &repo.home)
        .env("XDG_CONFIG_HOME", &repo.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", repo.home.join(".gitconfig"))
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().expect("`git` is on PATH");
    if let Some(bytes) = stdin {
        use std::io::Write as _;
        child.stdin.take().expect("piped stdin").write_all(bytes).expect("write git stdin");
    }
    child.wait_with_output().expect("wait for git")
}

fn git_ok(repo: &Repo, cwd: &Path, args: &[&str], stdin: Option<&[u8]>) -> String {
    let output = git_raw(repo, cwd, args, stdin);
    assert!(output.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn fast_import(repo: &Repo, cwd: &Path, stream: &[u8]) {
    git_ok(repo, cwd, &["fast-import", "--quiet"], Some(stream));
}

/// Write `commits` onto `refs/heads/main` of the repository at `repo.root`.
fn import(repo: &Repo, commits: &[&[TreeFile<'_>]]) {
    fast_import(repo, &repo.root, &commit_stream("refs/heads/main", commits, 1, None));
}

/// Import `commits` and check the last one out.
/// One raw tree entry: name, octal mode and hex object ID.
type RawEntry<'a> = (Vec<u8>, &'a str, String);

/// A commit of regular files whose trees are written with
/// `hash-object --literally`, so no Git path validation sees their names.
/// Paths hold at most one directory level.
fn literal_commit(repo: &Repo, files: &[(&[u8], &[u8])], parent: Option<&str>) -> String {
    let write = |kind: &str, bytes: &[u8]| {
        git_ok(repo, &repo.root, &["hash-object", "-w", "--literally", "-t", kind, "--stdin"], Some(bytes))
    };
    let raw_id = |hex: &str| -> Vec<u8> { (0..hex.len()).step_by(2).map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap()).collect() };
    // Git orders tree entries by name, a directory sorting as `name/`.
    let tree = |entries: &mut Vec<RawEntry<'_>>| {
        entries.sort_by_key(|(name, mode, _)| if *mode == "40000" { [name.as_slice(), b"/"].concat() } else { name.clone() });
        let mut bytes = Vec::new();
        for (name, mode, id) in entries.iter() {
            bytes.extend_from_slice(format!("{mode} ").as_bytes());
            bytes.extend_from_slice(name);
            bytes.push(0);
            bytes.extend_from_slice(&raw_id(id));
        }
        write("tree", &bytes)
    };
    let mut root: Vec<RawEntry<'_>> = Vec::new();
    let mut directories: std::collections::BTreeMap<Vec<u8>, Vec<RawEntry<'_>>> = Default::default();
    for (path, content) in files {
        let blob = write("blob", content);
        match path.iter().position(|byte| *byte == b'/') {
            Some(slash) => directories.entry(path[..slash].to_vec()).or_default().push((path[slash + 1..].to_vec(), "100644", blob)),
            None => root.push((path.to_vec(), "100644", blob)),
        }
    }
    for (name, mut entries) in directories {
        root.push((name, "40000", tree(&mut entries)));
    }
    let root = tree(&mut root);
    let mut args = vec!["commit-tree", root.as_str(), "-m", "fixture"];
    if let Some(parent) = parent {
        args.extend(["-p", parent]);
    }
    git_ok(repo, &repo.root, &args, None)
}

fn import_checked_out(repo: &Repo, commits: &[&[TreeFile<'_>]]) {
    import(repo, commits);
    repo.git(&["reset", "-q", "--hard"]);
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

/// A fast-import stream with fixed identities and dates. Each commit lists
/// its whole tree; `from` names the mark the first commit descends from.
fn commit_stream(reference: &str, commits: &[&[TreeFile<'_>]], first_mark: usize, from: Option<usize>) -> Vec<u8> {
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

fn analyze_at(start: &Path, comparison: Comparison) -> Report {
    let report = change_detection::analyze(&AnalysisRequest::new(start, comparison));
    assert_schema_valid(&report);
    report
}

fn analyze(repo: &Repo, comparison: Comparison) -> Report {
    let report = repo.analyze(comparison);
    assert_schema_valid(&report);
    report
}

fn analyze_hooked(repo: &Repo, comparison: Comparison, hooks: &CaptureHooks) -> Report {
    let report = analyze_with_hooks(&AnalysisRequest::new(&repo.root, comparison), hooks);
    assert_schema_valid(&report);
    report
}

fn commits(base: &str, head: &str) -> Comparison {
    Comparison::Commits {
        base: base.into(),
        head: head.into(),
    }
}

fn rows_at<'a>(report: &'a Report, path: &[u8]) -> Vec<&'a FileChange> {
    let path = GitPath::new(path.to_vec());
    report
        .files
        .iter()
        .filter(|row| row.old_path.as_ref() == Some(&path) || row.new_path.as_ref() == Some(&path))
        .collect()
}

fn row<'a>(report: &'a Report, path: &[u8]) -> &'a FileChange {
    let rows = rows_at(report, path);
    assert_eq!(rows.len(), 1, "{}: expected one row in {:#?}", String::from_utf8_lossy(path), report.files);
    rows[0]
}

/// `(kind, content_changed, mode_changed, type_changed)` of one row.
fn flags(row: &FileChange) -> (FileKind, bool, bool, bool) {
    (row.kind, row.content_changed, row.mode_changed, row.type_changed)
}

fn codes(report: &Report) -> Vec<DiagnosticCode> {
    report.diagnostics.iter().map(|diagnostic| diagnostic.code).collect()
}

/// `(code, side, path)` of every diagnostic.
fn located(report: &Report) -> Vec<(DiagnosticCode, Option<SideOrBoth>, Option<GitPath>)> {
    report
        .diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code, diagnostic.side, diagnostic.path.clone()))
        .collect()
}

fn blob(content: &[u8]) -> Entry {
    Entry::Blob {
        executable: false,
        digest: Digest::of_bytes(content),
    }
}

fn executable(content: &[u8]) -> Entry {
    Entry::Blob {
        executable: true,
        digest: Digest::of_bytes(content),
    }
}

fn symlink(target: &[u8]) -> Entry {
    Entry::Symlink {
        digest: Digest::of_bytes(target),
    }
}

fn gitlink(commit: &str) -> Entry {
    Entry::Gitlink {
        commit: GitOid(commit.into()),
    }
}

fn assert_failed(report: &Report) {
    assert_eq!(report.outcome, Outcome::Failed, "{report:#?}");
    assert!(report.files.is_empty(), "a failed comparison lists no rows");
    assert!(report.comparison.comparison_id.is_none());
}

fn assert_partial(report: &Report) {
    assert_eq!(report.outcome, Outcome::Partial, "{report:#?}");
    let head = report.comparison.head.as_ref().unwrap();
    assert!(!head.complete && head.inventory_id.is_none());
    assert!(report.comparison.comparison_id.is_none());
}

fn assert_completed(report: &Report) {
    assert_eq!(report.outcome, Outcome::Completed, "{:#?}", report.diagnostics);
    assert!(report.diagnostics.is_empty(), "{:#?}", report.diagnostics);
    assert!(report.comparison.comparison_id.is_some());
}

fn assert_source_input_rejections(report: &Report, rejected: &[(SideOrBoth, u32, u32)]) {
    assert_eq!(report.outcome, Outcome::Completed, "{:#?}", report.diagnostics);
    assert!(report.comparison.comparison_id.is_some());
    let observed: Vec<_> = report.diagnostics.iter().map(|d| {
        assert_eq!(d.path.as_ref().and_then(GitPath::as_utf8), Some("app/Cargo.toml"));
        assert_eq!(d.code, DiagnosticCode::InvalidElement);
        assert_eq!(d.field.as_deref().unwrap(), ["package", "metadata", "ci", "tests", "source-inputs"]);
        (d.side.unwrap(), d.index.unwrap(), d.location.unwrap().start.line)
    }).collect();
    assert_eq!(observed, rejected);
}

fn json_bytes(report: &Report) -> Vec<u8> {
    serde_json::to_vec(report).expect("report serializes")
}

/// The loose-object file of `id` under `git_dir`, made writable so it can
/// be removed or overwritten (Git writes loose objects read-only).
fn loose_object(git_dir: &Path, id: &str) -> PathBuf {
    let path = git_dir.join("objects").join(&id[..2]).join(&id[2..]);
    let mut permissions = std::fs::metadata(&path).expect("loose object exists").permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).unwrap();
    path
}

/// Loose objects: a commit with `keep.txt`, then one adding `doomed.txt`.
/// Returns `(base commit, head commit, doomed blob id, head tree id)`.
fn loose_history(repo: &Repo) -> (String, String, String, String) {
    let root = &repo.root;
    let keep = git_ok(repo, root, &["hash-object", "-w", "--stdin"], Some(b"keep\n"));
    let doomed = git_ok(repo, root, &["hash-object", "-w", "--stdin"], Some(b"doomed\n"));
    let base_tree = git_ok(repo, root, &["mktree"], Some(format!("100644 blob {keep}\tkeep.txt\n").as_bytes()));
    let head_tree = git_ok(
        repo,
        root,
        &["mktree"],
        Some(format!("100644 blob {doomed}\tdoomed.txt\n100644 blob {keep}\tkeep.txt\n").as_bytes()),
    );
    let base = git_ok(repo, root, &["commit-tree", &base_tree, "-m", "base"], None);
    let head = git_ok(repo, root, &["commit-tree", &head_tree, "-p", &base, "-m", "head"], None);
    (base, head, doomed, head_tree)
}

/// Every file, link, and directory below `root` (the `.git` directory
/// included) with its bytes or link target.
fn tree_snapshot(root: &Path) -> BTreeMap<PathBuf, (char, Vec<u8>)> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_path_buf();
            let metadata = std::fs::symlink_metadata(&path).unwrap();
            if metadata.is_symlink() {
                let target = std::fs::read_link(&path).unwrap();
                out.insert(relative, ('l', target.to_string_lossy().into_owned().into_bytes()));
            } else if metadata.is_dir() {
                out.insert(relative, ('d', Vec::new()));
                stack.push(path);
            } else {
                out.insert(relative, ('f', std::fs::read(&path).unwrap()));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Committed objects, identical on every host

/// One fixed history whose objects, and therefore whose identities, are
/// the same on every host.
fn exact_fixture(repo: &Repo) {
    import(
        repo,
        &[
            &[
                ("100644", b"notes.txt", b"one\r\ntwo\n"),
                ("100644", b"run.sh", b"#!/bin/sh\n"),
                ("120000", b"link", b"../outside/target"),
                ("160000", b"vendor/dep", POINTER_A.as_bytes()),
            ],
            &[
                ("100644", b"notes.txt", b"one\r\ntwo, edited\n"),
                ("100755", b"run.sh", b"#!/bin/sh\n"),
                ("120000", b"link", b"../outside/elsewhere"),
                ("160000", b"vendor/dep", POINTER_B.as_bytes()),
            ],
        ],
    );
}

#[test]
fn capture_exact_committed_fixture_has_host_independent_identities() {
    let repo = Repo::new();
    exact_fixture(&repo);

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    let base = report.comparison.base.as_ref().unwrap();
    let head = report.comparison.head.as_ref().unwrap();
    assert_eq!(
        (base.kind, base.revision.as_deref(), base.commit.as_ref().map(|id| id.0.as_str())),
        (SideKind::Commit, Some("main~1"), Some("59a4442c2203503b797926880b9eea650c5daf5b"))
    );
    assert_eq!(base.tree.as_ref().map(|id| id.0.as_str()), Some("2b286d048f8323a9671abecbd89434f913fb19fb"));
    assert_eq!(head.commit.as_ref().map(|id| id.0.as_str()), Some("5db32f5357961b03fbe3dcd5e1006fe24ac4ea72"));
    assert_eq!(head.tree.as_ref().map(|id| id.0.as_str()), Some("b48b983ba009bdbd0c31aef8faa7b32e231d79de"));
    // `docs/report.md`, "Identity generation 1": a commit side digests its
    // commit and tree ids only.
    for side in [base, head] {
        let expected = Digest::of_json(&serde_json::json!({
            "generation": 1,
            "kind": "commit",
            "commit": side.commit.as_ref().unwrap().0,
            "tree": side.tree.as_ref().unwrap().0,
        }));
        assert_eq!(side.inventory_id.as_ref(), Some(&expected));
    }
    assert_eq!(base.inventory_id.as_ref().map(|id| id.0.as_str()), Some("97558ae9f028cbe0ff8b6a3c3018f41dddbdfd1e6ddfb1e5295f2928c2ab1ca6"));
    assert_eq!(head.inventory_id.as_ref().map(|id| id.0.as_str()), Some("291dfa173081b77f5f4745cc7581edd9030aeea94ba510f4c2c55d1d9f58d571"));

    // Raw bytes, never end-of-line converted.
    assert_eq!(row(&report, b"notes.txt").new_entry, Some(blob(b"one\r\ntwo, edited\n")));
    assert_eq!(row(&report, b"run.sh").new_entry, Some(executable(b"#!/bin/sh\n")));
    assert_eq!(row(&report, b"link").new_entry, Some(symlink(b"../outside/elsewhere")));
    assert_eq!(row(&report, b"vendor/dep").new_entry, Some(gitlink(POINTER_B)));

    let again = analyze(&repo, commits("main~1", "main"));
    assert_eq!(json_bytes(&again), json_bytes(&report), "a commits report is byte-for-byte reproducible");
}

#[test]
fn capture_commits_reports_byte_and_windows_reserved_names() {
    let repo = Repo::new();
    // Git for Windows' fast-import rejects `a:b` even with
    // `core.protectNTFS=false`, so these trees are written as raw objects.
    let base = literal_commit(
        &repo,
        &[
            (b"caf\x80.txt", b"old\n"),
            (b"aux.txt", b"device name\n"),
            (b"a:b", b"colon\n"),
            (b"trailing.", b"dot\n"),
        ],
        None,
    );
    let head = literal_commit(
        &repo,
        &[
            (b"caf\x80.txt", b"new\n"),
            (b"aux.txt", b"device name, edited\n"),
            (b"trailing.", b"dot\n"),
            (b"con/inner.txt", b"reserved directory\n"),
        ],
        Some(&base),
    );
    git_ok(&repo, &repo.root, &["update-ref", "refs/heads/main", &head], None);

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    assert_eq!(flags(row(&report, b"caf\x80.txt")), (FileKind::Modified, true, false, false));
    assert_eq!(row(&report, b"aux.txt").kind, FileKind::Modified);
    assert_eq!(row(&report, b"a:b").kind, FileKind::Deleted);
    assert_eq!(row(&report, b"con/inner.txt").kind, FileKind::Added);
    assert!(rows_at(&report, b"trailing.").is_empty(), "an unchanged unmaterializable leaf has no row");
    assert_eq!(report.files.len(), 4);
    let json = serde_json::to_value(&report).unwrap();
    let byte_row = json["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["new_path"].get("hex").is_some())
        .expect("a non-UTF-8 path is spelled in hex");
    assert_eq!(byte_row["new_path"], serde_json::json!({"hex": "636166802e747874"}));
}

#[test]
fn capture_commits_treats_symlinks_and_gitlinks_as_entry_data() {
    let repo = Repo::new();
    import(
        &repo,
        &[
            &[
                ("120000", b"link", b"/nonexistent/old"),
                ("160000", b"sub", POINTER_A.as_bytes()),
                ("160000", b"vendor/a", POINTER_A.as_bytes()),
            ],
            &[
                ("120000", b"link", b"/nonexistent/new"),
                ("160000", b"sub", POINTER_B.as_bytes()),
                ("160000", b"vendor/b", POINTER_A.as_bytes()),
            ],
        ],
    );

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    let link = row(&report, b"link");
    assert_eq!(flags(link), (FileKind::Modified, true, false, false));
    assert_eq!(
        (link.old_entry.clone(), link.new_entry.clone()),
        (Some(symlink(b"/nonexistent/old")), Some(symlink(b"/nonexistent/new")))
    );
    let sub = row(&report, b"sub");
    assert_eq!(flags(sub), (FileKind::Modified, true, false, false));
    assert_eq!(sub.new_entry, Some(gitlink(POINTER_B)));
    let moved = row(&report, b"vendor/b");
    assert_eq!((moved.kind, moved.rename_evidence), (FileKind::Renamed, Some(RenameEvidence::IdenticalPointer)));
    assert_eq!(moved.old_path, Some(GitPath::from("vendor/a")));
}

#[test]
fn capture_source_inputs_require_regular_leaves_and_use_planner_suffixes() {
    let repo = Repo::new();
    let script = "tools/script.KT";
    let manifest = "[package]\nname = 'app'\n[package.metadata.ci.tests]\nsource-inputs = [\n  'tools/link.rs',\n  'tools/sub.rs',\n  'tools/script.KT',\n]\n".as_bytes();
    import(&repo, &[
        &[("100644", b"app/Cargo.toml", manifest), ("100644", script.as_bytes(), b"fun old() {}\n")],
        &[
            ("100644", b"app/Cargo.toml", manifest),
            ("120000", b"tools/link.rs", b"../outside/never-opened.rs"),
            ("160000", b"tools/sub.rs", POINTER_A.as_bytes()),
            ("100644", script.as_bytes(), b"fun new() {}\n"),
        ],
    ]);
    let report = analyze(&repo, commits("main~1", "main"));
    assert_source_input_rejections(&report, &[(SideOrBoth::Old, 0, 5), (SideOrBoth::Old, 1, 6), (SideOrBoth::New, 0, 5), (SideOrBoth::New, 1, 6)]);
    assert_eq!(row(&report, b"tools/link.rs").new_entry, Some(symlink(b"../outside/never-opened.rs")));
    assert_eq!(row(&report, b"tools/sub.rs").new_entry, Some(gitlink(POINTER_A)));
    let candidates: Vec<_> = report.relationships.iter().filter(|r| r.origin == Origin::Candidate)
        .map(|r| (r.side, r.from.path.as_ref().and_then(GitPath::as_utf8).unwrap(), r.to.package.as_deref().unwrap()))
        .collect();
    assert_eq!(candidates, [(Side::Old, script, "app"), (Side::New, script, "app")]);
}

#[test]
fn capture_commits_pairs_a_move_with_unique_identical_content() {
    let repo = Repo::new();
    import(
        &repo,
        &[
            &[("100644", b"old/name.txt", b"unique moved content\n"), ("100644", b"stay.txt", b"x\n")],
            &[("100644", b"new/name.txt", b"unique moved content\n"), ("100644", b"stay.txt", b"x\n")],
        ],
    );

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    assert_eq!(report.files.len(), 1, "{:#?}", report.files);
    let moved = &report.files[0];
    assert_eq!(flags(moved), (FileKind::Renamed, false, false, false));
    assert_eq!(moved.rename_evidence, Some(RenameEvidence::IdenticalContent));
    assert_eq!(
        (moved.old_path.clone(), moved.new_path.clone()),
        (Some(GitPath::from("old/name.txt")), Some(GitPath::from("new/name.txt")))
    );
}

#[test]
fn capture_commits_keeps_an_ambiguous_move_as_removals_and_additions() {
    let repo = Repo::new();
    import(
        &repo,
        &[
            &[("100644", b"one.txt", b"same\n"), ("100644", b"two.txt", b"same\n")],
            &[("100644", b"three.txt", b"same\n")],
        ],
    );

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    assert_eq!(row(&report, b"one.txt").kind, FileKind::Deleted);
    assert_eq!(row(&report, b"two.txt").kind, FileKind::Deleted);
    let added = row(&report, b"three.txt");
    assert_eq!((added.kind, added.old_path.as_ref(), added.rename_evidence), (FileKind::Added, None, None));
}

#[test]
fn capture_commits_reports_a_chmod_only_change() {
    let repo = Repo::new();
    import(
        &repo,
        &[&[("100644", b"tool", b"#!/bin/sh\n")], &[("100755", b"tool", b"#!/bin/sh\n")]],
    );

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    let tool = row(&report, b"tool");
    assert_eq!(flags(tool), (FileKind::Modified, false, true, false));
    assert_eq!(
        (tool.old_entry.clone(), tool.new_entry.clone()),
        (Some(blob(b"#!/bin/sh\n")), Some(executable(b"#!/bin/sh\n")))
    );
}

#[test]
fn capture_commits_reports_type_replacements() {
    let repo = Repo::new();
    import(
        &repo,
        &[
            &[("100644", b"to-link", b"target"), ("100644", b"to-gitlink", b"file\n"), ("100644", b"to-dir", b"file\n")],
            &[
                ("120000", b"to-link", b"target"),
                ("160000", b"to-gitlink", POINTER_A.as_bytes()),
                ("100644", b"to-dir/inner.txt", b"inner\n"),
            ],
        ],
    );

    let report = analyze(&repo, commits("main~1", "main"));

    assert_completed(&report);
    let link = row(&report, b"to-link");
    // Same bytes, different entry type: not a content change.
    assert_eq!(flags(link), (FileKind::TypeChanged, false, true, true));
    assert_eq!(link.new_entry, Some(symlink(b"target")));
    let pointer = row(&report, b"to-gitlink");
    assert_eq!((pointer.kind, pointer.type_changed), (FileKind::TypeChanged, true));
    assert_eq!(pointer.new_entry, Some(gitlink(POINTER_A)));
    // A file replaced by a directory is the old leaf's deletion plus the new
    // leaves' additions.
    assert_eq!(row(&report, b"to-dir").kind, FileKind::Deleted);
    assert_eq!(row(&report, b"to-dir/inner.txt").kind, FileKind::Added);
}

#[test]
fn capture_commits_compares_diverged_commits_directly() {
    let repo = Repo::new();
    let mut stream = commit_stream("refs/heads/main", &[&[("100644", b"shared.txt", b"ancestor\n")]], 1, None);
    stream.extend(commit_stream(
        "refs/heads/main",
        &[&[("100644", b"shared.txt", b"ancestor\n"), ("100644", b"main-only.txt", b"main\n")]],
        2,
        None,
    ));
    stream.extend(commit_stream(
        "refs/heads/topic",
        &[&[("100644", b"shared.txt", b"topic edit\n"), ("100644", b"topic-only.txt", b"topic\n")]],
        3,
        Some(1),
    ));
    fast_import(&repo, &repo.root, &stream);

    let report = analyze(&repo, commits("main", "topic"));

    assert_completed(&report);
    // Tree to tree: `main`'s own addition is visible as a deletion, which a
    // merge-base comparison would hide.
    let mut rows: Vec<(&str, FileKind)> = report
        .files
        .iter()
        .map(|row| (row.any_path().and_then(GitPath::as_utf8).unwrap(), row.kind))
        .collect();
    rows.sort();
    assert_eq!(
        rows,
        [
            ("main-only.txt", FileKind::Deleted),
            ("shared.txt", FileKind::Modified),
            ("topic-only.txt", FileKind::Added),
        ]
    );
    let head = report.comparison.head.as_ref().unwrap();
    assert_eq!(head.commit.as_ref().map(|id| id.0.clone()), Some(repo.git(&["rev-parse", "topic"])));
}

#[test]
fn capture_commits_json_is_identical_under_clean_and_dirty_local_state() {
    let repo = Repo::new();
    repo.write("a.txt", "a1\n");
    repo.write("b.txt", "b1\n");
    let base = repo.commit_all("base");
    repo.write("a.txt", "a2\n");
    let head = repo.commit_all("head");
    let clean = analyze(&repo, commits(&base, &head));
    assert_completed(&clean);

    repo.write("a.txt", "unstaged edit\n");
    repo.write("b.txt", "staged edit\n");
    repo.git(&["add", "b.txt"]);
    repo.write("ita.txt", "intent\n");
    repo.git(&["add", "-N", "ita.txt"]);
    repo.write("untracked.txt", "untracked\n");
    let dirty = analyze(&repo, commits(&base, &head));

    assert_eq!(
        clean.comparison.repository, dirty.comparison.repository,
        "the captured context is identical"
    );
    assert_eq!(String::from_utf8(json_bytes(&dirty)).unwrap(), String::from_utf8(json_bytes(&clean)).unwrap());
}

#[test]
fn capture_commits_rejects_an_unknown_revision() {
    let repo = Repo::new();
    import(&repo, &[&[("100644", b"a.txt", b"a\n")]]);

    let report = analyze(&repo, commits("main", "no-such-branch"));

    assert_failed(&report);
    assert_eq!(located(&report), [(DiagnosticCode::RevisionNotFound, Some(SideOrBoth::New), None)]);
    let head = report.comparison.head.as_ref().unwrap();
    assert_eq!((head.revision.as_deref(), head.complete, head.commit.as_ref()), (Some("no-such-branch"), false, None));
    assert!(report.comparison.base.as_ref().unwrap().complete, "the resolvable side is still recorded");
}

#[test]
fn capture_commits_rejects_a_malformed_revision() {
    let repo = Repo::new();
    import(&repo, &[&[("100644", b"a.txt", b"a\n")]]);

    let report = analyze(&repo, commits("main..@{", "main"));

    assert_failed(&report);
    assert_eq!(located(&report), [(DiagnosticCode::RevisionNotFound, Some(SideOrBoth::Old), None)]);
}

#[test]
fn capture_commits_rejects_tree_and_blob_revisions() {
    let repo = Repo::new();
    import(&repo, &[&[("100644", b"a.txt", b"a\n")]]);

    let report = analyze(&repo, commits("main^{tree}", "main:a.txt"));

    assert_failed(&report);
    assert_eq!(
        located(&report),
        [
            (DiagnosticCode::RevisionNotCommit, Some(SideOrBoth::Old), None),
            (DiagnosticCode::RevisionNotCommit, Some(SideOrBoth::New), None),
        ]
    );
}

#[test]
fn capture_commits_reports_a_missing_blob() {
    let repo = Repo::new();
    let (base, head, doomed, _) = loose_history(&repo);
    std::fs::remove_file(loose_object(&repo.root.join(".git"), &doomed)).unwrap();

    let report = analyze(&repo, commits(&base, &head));

    assert_failed(&report);
    assert_eq!(
        located(&report),
        [(DiagnosticCode::ObjectMissing, Some(SideOrBoth::New), Some(GitPath::from("doomed.txt")))]
    );
}

#[test]
fn capture_commits_reports_a_corrupt_blob() {
    let repo = Repo::new();
    let (base, head, doomed, _) = loose_history(&repo);
    std::fs::write(loose_object(&repo.root.join(".git"), &doomed), b"not a zlib stream").unwrap();

    let report = analyze(&repo, commits(&base, &head));

    assert_failed(&report);
    assert_eq!(
        located(&report),
        [(DiagnosticCode::ObjectUnreadable, Some(SideOrBoth::New), Some(GitPath::from("doomed.txt")))]
    );
}

#[test]
fn capture_local_modes_report_a_missing_head_tree() {
    let repo = Repo::new();
    let (_, head, _, head_tree) = loose_history(&repo);
    repo.git(&["update-ref", "refs/heads/main", &head]);
    std::fs::remove_file(loose_object(&repo.root.join(".git"), &head_tree)).unwrap();

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let report = analyze(&repo, comparison);
        assert_failed(&report);
        assert_eq!(located(&report), [(DiagnosticCode::ObjectMissing, Some(SideOrBoth::Old), None)]);
    }
}

#[test]
fn capture_staged_mode_reports_a_missing_index_blob() {
    let repo = Repo::new();
    repo.git(&["update-index", "--add", "--cacheinfo", &format!("100644,{POINTER_A},ghost.txt")]);

    let report = analyze(&repo, Comparison::Staged);

    assert_failed(&report);
    assert_eq!(
        located(&report),
        [(DiagnosticCode::ObjectMissing, Some(SideOrBoth::New), Some(GitPath::from("ghost.txt")))]
    );
}

#[test]
fn capture_bare_repository_compares_commits_and_refuses_local_modes() {
    let repo = Repo::new();
    let bare = repo.root.parent().unwrap().join("bare.git");
    git_ok(&repo, &repo.root, &["init", "-q", "--bare", "-b", "main", bare.to_str().unwrap()], None);
    fast_import(
        &repo,
        &bare,
        &commit_stream(
            "refs/heads/main",
            &[&[("100644", b"a.txt", b"one\n")], &[("100644", b"a.txt", b"two\n"), ("160000", b"sub", POINTER_A.as_bytes())]],
            1,
            None,
        ),
    );

    let report = analyze_at(&bare, commits("main~1", "main"));
    assert_completed(&report);
    assert_eq!(row(&report, b"a.txt").kind, FileKind::Modified);
    assert_eq!(row(&report, b"sub").new_entry, Some(gitlink(POINTER_A)));

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let report = analyze_at(&bare, comparison);
        assert_failed(&report);
        assert_eq!(located(&report), [(DiagnosticCode::WorktreeRequired, None, None)]);
    }
}

// ---------------------------------------------------------------------------
// Local modes: HEAD, the index, and final disk bytes

#[test]
fn capture_staged_mode_reads_the_index_not_disk() {
    let repo = Repo::new();
    repo.write("a.txt", "v1\n");
    repo.commit_all("base");
    repo.write("a.txt", "v2 staged\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "v3 on disk\n");
    repo.write("untracked.txt", "untracked\n");

    let report = analyze(&repo, Comparison::Staged);

    assert_completed(&report);
    assert_eq!(report.comparison.head.as_ref().unwrap().kind, SideKind::Index);
    assert_eq!(report.files.len(), 1, "untracked and unstaged content is not read: {:#?}", report.files);
    let a = row(&report, b"a.txt");
    assert_eq!((a.kind, a.new_entry.clone()), (FileKind::Modified, Some(blob(b"v2 staged\n"))));
    let staging = a.staging.as_ref().unwrap();
    assert_eq!((staging.staged, staging.unstaged, staging.untracked), (true, false, false));
}

#[test]
fn capture_worktree_mode_compares_final_disk_bytes_with_staging_facts() {
    let repo = Repo::new();
    repo.write("a.txt", "v1\n");
    repo.commit_all("base");
    repo.write("a.txt", "v2 staged\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "v3 on disk\n");
    repo.write("untracked.txt", "untracked\n");

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    assert_eq!(report.comparison.head.as_ref().unwrap().kind, SideKind::Worktree);
    let a = row(&report, b"a.txt");
    assert_eq!((a.kind, a.new_entry.clone()), (FileKind::Modified, Some(blob(b"v3 on disk\n"))));
    let staging = a.staging.as_ref().unwrap();
    assert_eq!((staging.staged, staging.unstaged, staging.untracked), (true, true, false));
    assert_eq!(staging.staged_entry, Some(blob(b"v2 staged\n")));
    let untracked = row(&report, b"untracked.txt");
    assert_eq!(untracked.kind, FileKind::Added);
    assert!(untracked.staging.as_ref().unwrap().untracked);
}

#[test]
fn capture_worktree_mode_reports_a_restored_staged_edit_as_unchanged_on_disk() {
    let repo = Repo::new();
    repo.write("a.txt", "v1\n");
    repo.commit_all("base");
    repo.write("a.txt", "staged\n");
    repo.git(&["add", "a.txt"]);
    repo.write("a.txt", "v1\n");

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let a = row(&report, b"a.txt");
    assert_eq!(flags(a), (FileKind::UnchangedOnDisk, false, false, false));
    assert_eq!((a.old_entry.clone(), a.new_entry.clone()), (Some(blob(b"v1\n")), Some(blob(b"v1\n"))));
    let staging = a.staging.as_ref().unwrap();
    assert_eq!((staging.staged, staging.unstaged), (true, true));
    assert_eq!(staging.staged_entry, Some(blob(b"staged\n")));
    assert!(report.declarations.is_empty() && report.config_changes.is_empty());
}

#[test]
fn capture_worktree_mode_reports_a_restored_staged_addition_as_unchanged_on_disk() {
    let repo = Repo::new();
    repo.write("keep.txt", "keep\n");
    repo.commit_all("base");
    repo.write("added.txt", "staged addition\n");
    repo.git(&["add", "added.txt"]);
    std::fs::remove_file(repo.root.join("added.txt")).unwrap();

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let added = row(&report, b"added.txt");
    assert_eq!(added.kind, FileKind::UnchangedOnDisk);
    assert_eq!((added.old_entry.as_ref(), added.new_entry.as_ref()), (None, None));
    assert_eq!(added.staging.as_ref().unwrap().staged_entry, Some(blob(b"staged addition\n")));

    let staged = analyze(&repo, Comparison::Staged);
    assert_eq!(row(&staged, b"added.txt").kind, FileKind::Added, "the index still holds the addition");
}

#[test]
fn capture_worktree_staging_only_paths_trigger_no_effects_and_keep_doc_limits() {
    let repo = Repo::new();
    repo.write("Cargo.toml", "[workspace]\nmembers = [\"core\", \"app\"]\nresolver = \"2\"\n");
    repo.write("core/Cargo.toml", "[package]\nname = \"core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    repo.write(
        "core/src/lib.rs",
        "pub fn helper() -> u32 { 1 }\n\n#[test]\nfn uses_helper() {\n    assert_eq!(helper(), 1);\n}\n",
    );
    repo.write(
        "app/Cargo.toml",
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [dependencies]\ncore = { path = \"../core\" }\n\n\
         [package.metadata.ci.tests]\nsource-inputs = [\"core/src/lib.rs\", \"core/src/added.rs\"]\n",
    );
    repo.write("app/src/lib.rs", "pub fn call() -> u32 { core::helper() }\n");
    repo.write("app/tests/reads.rs", "#[test]\nfn reads_input() {}\n");
    repo.write(
        "docs/guide.md",
        "---\nblast_radius:\n  - core/src/lib.rs\n  - core/src/added.rs\n---\n# Guide\n",
    );
    repo.commit_all("base");

    // Stage an edit and an addition, then restore the edit and delete the addition on disk.
    repo.write(
        "core/src/lib.rs",
        "pub fn helper() -> u32 { 2 }\n\n#[test]\nfn uses_helper() {\n    assert_eq!(helper(), 1);\n}\n",
    );
    repo.write("core/src/added.rs", "pub fn extra() -> u32 { 3 }\n");
    repo.git(&["add", "core/src/lib.rs", "core/src/added.rs"]);
    repo.write(
        "core/src/lib.rs",
        "pub fn helper() -> u32 { 1 }\n\n#[test]\nfn uses_helper() {\n    assert_eq!(helper(), 1);\n}\n",
    );
    std::fs::remove_file(repo.root.join("core/src/added.rs")).unwrap();

    // Worktree comparison: both staging-only rows stay in `files` with staging
    // metadata, but neither triggers any effect and the absent addition keeps
    // its `blast_radius_unresolved` limit.
    let worktree = analyze(&repo, Comparison::Worktree);
    let absent_on_both = [(SideOrBoth::Old, 1, 10), (SideOrBoth::New, 1, 10)];
    assert_source_input_rejections(&worktree, &absent_on_both);
    assert_eq!(worktree.files.len(), 2, "{:#?}", worktree.files);
    let lib_row = row(&worktree, b"core/src/lib.rs");
    let added_row = row(&worktree, b"core/src/added.rs");
    assert_eq!(flags(lib_row), (FileKind::UnchangedOnDisk, false, false, false));
    assert_eq!(flags(added_row), (FileKind::UnchangedOnDisk, false, false, false));
    assert!(lib_row.staging.as_ref().is_some_and(|s| s.staged && s.staged_entry.is_some()));
    assert!(added_row.staging.as_ref().is_some_and(|s| s.staged && s.staged_entry.is_some()));
    assert_eq!((added_row.old_entry.as_ref(), added_row.new_entry.as_ref()), (None, None));
    assert!(worktree.declarations.is_empty(), "{:#?}", worktree.declarations);
    assert!(worktree.relationships.is_empty(), "{:#?}", worktree.relationships);
    assert!(
        worktree.limits.iter().any(|limit| {
            limit.code == LimitCode::BlastRadiusUnresolved
                && limit.side == Some(SideOrBoth::Both)
                && limit.path == Some(GitPath::from("docs/guide.md"))
        }),
        "absent staged addition must remain unresolved in worktree mode: {:#?}",
        worktree.limits
    );

    // Worktree comparison with supplied test-input facts: staging-only paths
    // need no coverage and never produce test_input effects.
    let old_id = worktree.comparison.base.as_ref().unwrap().inventory_id.as_ref().unwrap().0.clone();
    let new_id = worktree.comparison.head.as_ref().unwrap().inventory_id.as_ref().unwrap().0.clone();
    let make_ref = |changed: &str| TestInputReference {
        changed_path: changed.as_bytes().to_vec(),
        reader_path: b"app/tests/reads.rs".to_vec(),
        line: 2,
        package: "app".to_owned(),
        reader: TestReader::Test {
            target: "reads".to_owned(),
            name: "reads_input".to_owned(),
        },
        transclusion: Vec::new(),
    };
    let make_side_facts = |id: &str, covered: &[&str], refs: Vec<TestInputReference>| SideTestInputFacts {
        inventory_id: id.to_owned(),
        rule: "ci-test-inputs-v1".to_owned(),
        producer: "fixture".to_owned(),
        covered_paths: covered.iter().map(|p| p.as_bytes().to_vec()).collect(),
        references: refs,
    };

    let mut req_empty = AnalysisRequest::new(&repo.root, Comparison::Worktree);
    req_empty.test_input_facts = Some(TestInputFacts {
        sides: vec![make_side_facts(&old_id, &[], vec![]), make_side_facts(&new_id, &[], vec![])],
    });
    let with_empty = change_detection::analyze(&req_empty);
    assert_source_input_rejections(&with_empty, &absent_on_both);
    assert!(with_empty.relationships.is_empty(), "{:#?}", with_empty.relationships);
    assert!(
        !with_empty.limits.iter().any(|l| l.code == LimitCode::TestInputFactsIncomplete),
        "staging-only paths require no test-input coverage: {:#?}",
        with_empty.limits
    );

    let mut req_covered = AnalysisRequest::new(&repo.root, Comparison::Worktree);
    req_covered.test_input_facts = Some(TestInputFacts {
        sides: vec![
            make_side_facts(
                &old_id,
                &["core/src/lib.rs", "core/src/added.rs"],
                vec![make_ref("core/src/lib.rs"), make_ref("core/src/added.rs")],
            ),
            make_side_facts(
                &new_id,
                &["core/src/lib.rs", "core/src/added.rs"],
                vec![make_ref("core/src/lib.rs"), make_ref("core/src/added.rs")],
            ),
        ],
    });
    let with_covered = change_detection::analyze(&req_covered);
    assert_source_input_rejections(&with_covered, &absent_on_both);
    assert!(with_covered.relationships.is_empty(), "{:#?}", with_covered.relationships);
    assert!(
        !with_covered.limits.iter().any(|l| l.code == LimitCode::TestInputFactsIncomplete),
        "{:#?}",
        with_covered.limits
    );

    // Positive control: staged comparison sees both changes and reports every
    // expected effect on the sides where each path exists.
    let staged = analyze(&repo, Comparison::Staged);
    assert_source_input_rejections(&staged, &[(SideOrBoth::Old, 1, 10)]);
    assert_eq!(row(&staged, b"core/src/lib.rs").kind, FileKind::Modified);
    assert_eq!(row(&staged, b"core/src/added.rs").kind, FileKind::Added);
    let doc_effects: Vec<(Side, &str)> = staged
        .relationships
        .iter()
        .filter(|r| r.origin == Origin::DocumentationDeclared)
        .map(|r| (r.side, r.from.path.as_ref().unwrap().as_utf8().unwrap()))
        .collect();
    assert_eq!(
        doc_effects,
        vec![(Side::Old, "core/src/lib.rs"), (Side::New, "core/src/added.rs"), (Side::New, "core/src/lib.rs")]
    );
    assert!(
        !staged.limits.iter().any(|l| l.code == LimitCode::BlastRadiusUnresolved),
        "core/src/added.rs exists on the staged side: {:#?}",
        staged.limits
    );
    let candidate_effects: Vec<(Side, &str)> = staged
        .relationships
        .iter()
        .filter(|r| r.origin == Origin::Candidate)
        .map(|r| (r.side, r.from.path.as_ref().unwrap().as_utf8().unwrap()))
        .collect();
    assert_eq!(
        candidate_effects,
        vec![(Side::Old, "core/src/lib.rs"), (Side::New, "core/src/added.rs"), (Side::New, "core/src/lib.rs")]
    );
    assert!(staged.relationships.iter().any(|r| r.origin == Origin::CargoDeclared && r.side == Side::Old));
    assert!(staged.relationships.iter().any(|r| r.origin == Origin::CargoDeclared && r.side == Side::New));
    assert!(staged.relationships.iter().any(|r| r.origin == Origin::FileLocal));

    let staged_old_id = staged.comparison.base.as_ref().unwrap().inventory_id.as_ref().unwrap().0.clone();
    let staged_new_id = staged.comparison.head.as_ref().unwrap().inventory_id.as_ref().unwrap().0.clone();
    let mut staged_empty_req = AnalysisRequest::new(&repo.root, Comparison::Staged);
    staged_empty_req.test_input_facts = Some(TestInputFacts {
        sides: vec![make_side_facts(&staged_old_id, &[], vec![]), make_side_facts(&staged_new_id, &[], vec![])],
    });
    let staged_empty = change_detection::analyze(&staged_empty_req);
    let incomplete: Vec<(Option<SideOrBoth>, Option<&str>)> = staged_empty
        .limits
        .iter()
        .filter(|l| l.code == LimitCode::TestInputFactsIncomplete)
        .map(|l| (l.side, l.path.as_ref().and_then(GitPath::as_utf8)))
        .collect();
    assert_eq!(
        incomplete,
        vec![
            (Some(SideOrBoth::Old), Some("core/src/lib.rs")),
            (Some(SideOrBoth::New), Some("core/src/added.rs")),
            (Some(SideOrBoth::New), Some("core/src/lib.rs")),
        ]
    );

    let mut staged_cov_req = AnalysisRequest::new(&repo.root, Comparison::Staged);
    staged_cov_req.test_input_facts = Some(TestInputFacts {
        sides: vec![
            make_side_facts(&staged_old_id, &["core/src/lib.rs"], vec![make_ref("core/src/lib.rs")]),
            make_side_facts(
                &staged_new_id,
                &["core/src/lib.rs", "core/src/added.rs"],
                vec![make_ref("core/src/lib.rs"), make_ref("core/src/added.rs")],
            ),
        ],
    });
    let staged_cov = change_detection::analyze(&staged_cov_req);
    let test_inputs: Vec<(Side, &str)> = staged_cov
        .relationships
        .iter()
        .filter(|r| r.origin == Origin::TestInput)
        .map(|r| (r.side, r.from.path.as_ref().unwrap().as_utf8().unwrap()))
        .collect();
    assert_eq!(
        test_inputs,
        vec![(Side::Old, "core/src/lib.rs"), (Side::New, "core/src/added.rs"), (Side::New, "core/src/lib.rs")]
    );
}

#[test]
fn capture_intent_to_add_is_unstaged_on_disk_and_absent_from_the_index_side() {
    let repo = Repo::new();
    repo.write("keep.txt", "keep\n");
    repo.commit_all("base");
    repo.write("ita.txt", "intent\n");
    repo.git(&["add", "-N", "ita.txt"]);

    let worktree = analyze(&repo, Comparison::Worktree);
    let staged = analyze(&repo, Comparison::Staged);

    assert_completed(&worktree);
    let intent = row(&worktree, b"ita.txt");
    assert_eq!((intent.kind, intent.new_entry.clone()), (FileKind::Added, Some(blob(b"intent\n"))));
    let staging = intent.staging.as_ref().unwrap();
    assert_eq!(
        (staging.intent_to_add, staging.staged, staging.unstaged, staging.untracked),
        (Some(true), false, true, false)
    );
    assert_completed(&staged);
    assert!(staged.files.is_empty(), "intent-to-add stages nothing: {:#?}", staged.files);
}

/// `docs/report.md`, "Identity generation 1": the index side's published
/// formula. An intent-to-add row and an ordinary staged empty file share
/// path, mode, and object ID; only the fourth `"intent_to_add"` element
/// separates them.
fn index_formula(head: &str, rows: &[serde_json::Value]) -> Digest {
    Digest::of_json(&serde_json::json!({
        "generation": 1,
        "kind": "index",
        "head": head,
        "entries": rows,
    }))
}

#[test]
fn capture_local_side_identities_follow_the_published_formula_for_intent_to_add() {
    let repo = Repo::new();
    repo.write("keep.txt", "keep\n");
    let head = repo.commit_all("base");
    let keep_oid = repo.git(&["rev-parse", "HEAD:keep.txt"]);
    let keep_row = serde_json::json!([{"utf8": "keep.txt"}, "100644", keep_oid]);
    repo.write("draft.md", "");
    repo.git(&["add", "-N", "draft.md"]);
    let empty_blob = repo.git(&["hash-object", "draft.md"]);

    let staged = analyze(&repo, Comparison::Staged);
    assert_completed(&staged);
    assert!(staged.files.is_empty(), "intent-to-add stages nothing: {:#?}", staged.files);
    let intent_id = staged.comparison.head.as_ref().unwrap().inventory_id.clone().unwrap();
    // Entries are byte-sorted by path, so `draft.md` precedes `keep.txt`.
    let three_value = index_formula(&head, &[serde_json::json!([{"utf8": "draft.md"}, "100644", empty_blob]), keep_row.clone()]);
    let marked = index_formula(
        &head,
        &[serde_json::json!([{"utf8": "draft.md"}, "100644", empty_blob, "intent_to_add"]), keep_row],
    );
    assert_eq!(intent_id, marked, "the intent-to-add row carries the fourth element");
    assert_ne!(intent_id, three_value);

    // The worktree side digests the same index ID, plus one
    // `[path, entry, staging]` row for every path in `HEAD`, the index, or
    // the nonignored untracked files, unchanged ones included. A changed
    // path's row repeats its report row's `new_entry` and `staging`.
    let worktree = analyze(&repo, Comparison::Worktree);
    assert_completed(&worktree);
    let draft = row(&worktree, b"draft.md");
    assert_eq!(draft.staging.as_ref().and_then(|staging| staging.intent_to_add), Some(true));
    assert!(worktree.files.iter().all(|file| file.new_path.as_ref().and_then(|path| path.as_utf8()) != Some("keep.txt")));
    let worktree_rows = serde_json::json!([
        [{"utf8": "draft.md"}, draft.new_entry, draft.staging],
        [
            {"utf8": "keep.txt"},
            {"type": "blob", "mode": "100644", "digest": Digest::of_bytes(b"keep\n")},
            {"staged": false, "unstaged": false, "untracked": false},
        ],
    ]);
    let expected_worktree = Digest::of_json(&serde_json::json!({
        "generation": 1,
        "kind": "worktree",
        "head": head,
        "index": marked,
        "entries": worktree_rows,
    }));
    assert_eq!(worktree.comparison.head.as_ref().unwrap().inventory_id.as_ref(), Some(&expected_worktree));

    // The options and comparison rows of the same table.
    let options = Digest::of_json(&serde_json::json!({
        "generation": 1,
        "limits": {"file_bytes": 8_388_608, "frontmatter_bytes": 1_048_576, "relationships_per_origin": 10_000},
    }));
    assert_eq!(worktree.comparison.options_digest.as_ref(), Some(&options));
    let expected_comparison = Digest::of_json(&serde_json::json!({
        "generation": 1,
        "mode": "worktree",
        "analyzer_version": worktree.analyzer_version,
        "base": worktree.comparison.base.as_ref().unwrap().inventory_id,
        "head": expected_worktree,
        "options": options,
        "facts": null,
    }));
    assert_eq!(worktree.comparison.comparison_id.as_ref(), Some(&expected_comparison));

    // Fully staged, the same path, mode, and object ID hash as three values.
    repo.git(&["add", "draft.md"]);
    let staged = analyze(&repo, Comparison::Staged);
    assert_completed(&staged);
    assert_eq!(staged.files.len(), 1, "the empty file is now staged: {:#?}", staged.files);
    assert_eq!(staged.comparison.head.as_ref().unwrap().inventory_id.as_ref(), Some(&three_value));
}

#[test]
fn capture_unborn_head_uses_an_empty_base_in_local_modes() {
    let repo = Repo::new();
    repo.write("first.txt", "first\n");
    repo.git(&["add", "first.txt"]);

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let report = analyze(&repo, comparison);
        assert_completed(&report);
        let base = report.comparison.base.as_ref().unwrap();
        assert_eq!((base.kind, base.commit.as_ref(), base.complete), (SideKind::Empty, None, true));
        assert_eq!(
            base.inventory_id,
            Some(Digest::of_json(&serde_json::json!({"generation": 1, "kind": "empty"})))
        );
        assert_eq!(report.comparison.head.as_ref().unwrap().index_head, None);
        assert_eq!(row(&report, b"first.txt").kind, FileKind::Added);
    }

    // Explicit revisions must resolve, even in an unborn repository.
    let report = analyze(&repo, commits("HEAD", "HEAD"));
    assert_failed(&report);
    assert_eq!(codes(&report), [DiagnosticCode::RevisionNotFound, DiagnosticCode::RevisionNotFound]);
}

#[test]
fn capture_sparse_index_matches_the_full_index_and_invents_no_deletions() {
    let repo = Repo::new();
    import_checked_out(&repo, &[&[("100644", b"in/a.txt", b"a\n"), ("100644", b"out/b.txt", b"b\n")]]);
    let full_staged = analyze(&repo, Comparison::Staged);
    let full_worktree = analyze(&repo, Comparison::Worktree);

    repo.git(&["sparse-checkout", "set", "--cone", "--sparse-index", "in"]);
    assert!(!repo.root.join("out").exists(), "the sparse directory is not materialized");
    assert!(
        repo.git(&["ls-files", "--sparse"]).lines().any(|line| line == "out/"),
        "the index holds a sparse directory entry"
    );
    let sparse_staged = analyze(&repo, Comparison::Staged);
    let sparse_worktree = analyze(&repo, Comparison::Worktree);

    for (full, sparse) in [(&full_staged, &sparse_staged), (&full_worktree, &sparse_worktree)] {
        assert_completed(sparse);
        assert!(sparse.files.is_empty(), "{:#?}", sparse.files);
        assert_eq!(
            sparse.comparison.head.as_ref().unwrap().inventory_id,
            full.comparison.head.as_ref().unwrap().inventory_id,
            "a sparse directory expands to the same leaves"
        );
        assert_eq!(sparse.comparison.comparison_id, full.comparison.comparison_id);
    }

    // `docs/report.md`, "Identity generation 1": the absent `out/b.txt`
    // contributes its indexed entry, not `null`.
    let head = repo.git(&["rev-parse", "HEAD"]);
    let oid = |path: &str| repo.git(&["rev-parse", &format!("HEAD:{path}")]);
    let index_id = index_formula(
        &head,
        &[
            serde_json::json!([{"utf8": "in/a.txt"}, "100644", oid("in/a.txt")]),
            serde_json::json!([{"utf8": "out/b.txt"}, "100644", oid("out/b.txt")]),
        ],
    );
    assert_eq!(sparse_staged.comparison.head.as_ref().unwrap().inventory_id.as_ref(), Some(&index_id));
    let unchanged = serde_json::json!({"staged": false, "unstaged": false, "untracked": false});
    let worktree_id = |out_entry: serde_json::Value| {
        Digest::of_json(&serde_json::json!({
            "generation": 1,
            "kind": "worktree",
            "head": head,
            "index": index_id,
            "entries": [
                [{"utf8": "in/a.txt"}, {"type": "blob", "mode": "100644", "digest": Digest::of_bytes(b"a\n")}, unchanged],
                [{"utf8": "out/b.txt"}, out_entry, unchanged],
            ],
        }))
    };
    let reported = sparse_worktree.comparison.head.as_ref().unwrap().inventory_id.clone();
    assert_eq!(reported, Some(worktree_id(serde_json::json!({"type": "blob", "mode": "100644", "digest": Digest::of_bytes(b"b\n")}))));
    assert_ne!(reported, Some(worktree_id(serde_json::Value::Null)), "absence under skip-worktree is no deletion");
}

/// How the tracked `out/` tree of [`sparse_consumer_fixture`] is checked out.
#[derive(Debug, Clone, Copy)]
enum OutLayout {
    Full,
    /// `git sparse-checkout set --cone --no-sparse-index in`: one
    /// skip-worktree entry per excluded file.
    SparseEntries,
    /// `git sparse-checkout set --cone --sparse-index in`: one sparse
    /// directory entry for `out/`.
    SparseDirectory,
}

const SPARSE_SETTINGS_TOML: &str = "timeout = 10\n";
const SPARSE_OUT_LIB: &str = "pub fn outer() -> u32 {\n    1\n}\n\n#[test]\nfn probe() {\n    assert_eq!(super::outer(), 1);\n}\n";
const SPARSE_OUT_LOCK: &str = "version = 3\n\n[[package]]\nname = \"itoa\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"outer\"\nversion = \"0.1.0\"\n";

/// A workspace whose `in` package depends on `out`, declares
/// `out/src/lib.rs` as a source input, and holds a guide naming
/// `out/settings.toml`. `out/` holds configuration in each format, its own
/// lockfile, a library with the test `probe`, and a guide naming `root.txt`.
/// Returns the clean worktree report taken before `layout` is applied.
fn sparse_consumer_fixture(layout: OutLayout) -> (Repo, Report) {
    let repo = Repo::new();
    // The case-sensitive index lookup (Linux's default) is the one that
    // treats an excluded directory as unread; use it on every host.
    repo.git(&["config", "core.ignorecase", "false"]);
    repo.write("Cargo.toml", "[workspace]\nmembers = [\"in\", \"out\"]\nresolver = \"2\"\n");
    repo.write(
        "in/Cargo.toml",
        "[package]\nname = \"inner\"\nversion = \"0.1.0\"\n\n[dependencies]\nouter = { path = \"../out\" }\n\n[package.metadata.ci.tests]\nsource-inputs = [\"out/src/lib.rs\"]\n",
    );
    repo.write("in/src/lib.rs", "#[test]\nfn reads() {\n    let _ = include_str!(\"../../out/settings.toml\");\n}\n");
    repo.write("in/guide.md", "---\nblast_radius:\n  - out/settings.toml\n---\n# Guide\n");
    repo.write("root.txt", "root v1\n");
    repo.write("another.txt", "another\n");
    repo.write("out/Cargo.toml", "[package]\nname = \"outer\"\nversion = \"0.1.0\"\n");
    repo.write("out/Cargo.lock", SPARSE_OUT_LOCK);
    repo.write("out/src/lib.rs", SPARSE_OUT_LIB);
    repo.write("out/settings.toml", SPARSE_SETTINGS_TOML);
    repo.write("out/settings.json", "{\"timeout\": 10}\n");
    repo.write("out/settings.yaml", "timeout: 10\n");
    repo.write("out/guide.md", "---\nblast_radius:\n  - root.txt\n---\n# Out\n");
    repo.commit_all("base");
    let clean = analyze(&repo, Comparison::Worktree);
    assert_completed(&clean);
    assert!(clean.files.is_empty(), "{:#?}", clean.files);
    let index_layout = match layout {
        OutLayout::Full => return (repo, clean),
        OutLayout::SparseEntries => "--no-sparse-index",
        OutLayout::SparseDirectory => "--sparse-index",
    };
    repo.git(&["sparse-checkout", "set", "--cone", index_layout, "in"]);
    assert!(!repo.root.join("out").exists(), "the excluded directory is not materialized");
    let sparse_entry = repo.git(&["ls-files", "--sparse"]).lines().any(|line| line == "out/");
    assert_eq!(sparse_entry, matches!(layout, OutLayout::SparseDirectory), "{layout:?}");
    (repo, clean)
}

/// Recreate the excluded files with one edit each, add an untracked file
/// beside them, and make a real edit to the always-materialized `root.txt`.
fn edit_sparse_consumer_fixture(repo: &Repo) {
    repo.write("out/Cargo.toml", "[package]\nname = \"outer\"\nversion = \"0.1.0\"\n\n[dependencies]\nitoa = \"1\"\n");
    repo.write("out/Cargo.lock", &SPARSE_OUT_LOCK.replace("1.0.0", "1.0.1"));
    repo.write("out/src/lib.rs", &SPARSE_OUT_LIB.replace("assert_eq!(super::outer(), 1);", "assert_eq!(super::outer(), 2 - 1);"));
    repo.write("out/settings.toml", "timeout = 20\n");
    repo.write("out/settings.json", "{\"timeout\": 20}\n");
    repo.write("out/settings.yaml", "timeout: 20\n");
    repo.write("out/guide.md", "---\nblast_radius:\n  - another.txt\n---\n# Out\n");
    repo.write("out/untracked.txt", "new\n");
    repo.write("root.txt", "root v2\n");
}

/// Worktree analysis with facts saying `in::reads` reads
/// `out/settings.toml`, computed for the worktree identity `inventory_id`.
fn analyze_with_settings_facts(repo: &Repo, inventory_id: &Digest, covered: &[Vec<u8>]) -> Report {
    let mut request = AnalysisRequest::new(&repo.root, Comparison::Worktree);
    request.test_input_facts = Some(TestInputFacts {
        sides: vec![SideTestInputFacts {
            inventory_id: inventory_id.0.clone(),
            rule: "ci-test-inputs-v1".to_owned(),
            producer: "fixture".to_owned(),
            covered_paths: covered.to_vec(),
            references: vec![TestInputReference {
                changed_path: b"out/settings.toml".to_vec(),
                reader_path: b"in/src/lib.rs".to_vec(),
                line: 3,
                package: "inner".to_owned(),
                reader: TestReader::Test { target: "inner".to_owned(), name: "reads".to_owned() },
                transclusion: Vec::new(),
            }],
        }],
    });
    let report = change_detection::analyze(&request);
    assert_schema_valid(&report);
    report
}

/// A report's JSON without the local repository ID, which is derived from
/// each fixture's own Git directory.
fn json_elsewhere(report: &Report) -> Vec<u8> {
    let mut report = report.clone();
    report.comparison.repository = None;
    json_bytes(&report)
}

fn head_id(report: &Report) -> Digest {
    report.comparison.head.as_ref().unwrap().inventory_id.clone().expect("a complete worktree side")
}

/// The full-checkout reports a sparse layout must reproduce.
struct FullCheckout {
    clean: Report,
    edited: Report,
    stale: Report,
    fresh: Report,
    covered: Vec<Vec<u8>>,
}

/// The full checkout of [`sparse_consumer_fixture`] with the edits applied.
/// The assertions show the reports reach every consumer, so a sparse
/// layout's equality with them is not an agreement between empty reports.
fn full_checkout() -> FullCheckout {
    let (full, clean) = sparse_consumer_fixture(OutLayout::Full);
    edit_sparse_consumer_fixture(&full);
    let expected = analyze(&full, Comparison::Worktree);
    assert_completed(&expected);

    // The full-checkout control reaches every consumer, so equality below
    // is not an agreement between two empty reports.
    let paths: Vec<&str> = expected.files.iter().map(|file| file.new_path.as_ref().unwrap().as_utf8().unwrap()).collect();
    assert_eq!(
        paths,
        [
            // An addition has no old path, so it sorts first.
            "out/untracked.txt",
            "out/Cargo.lock",
            "out/Cargo.toml",
            "out/guide.md",
            "out/settings.json",
            "out/settings.toml",
            "out/settings.yaml",
            "out/src/lib.rs",
            "root.txt",
        ]
    );
    let settings = row(&expected, b"out/settings.toml");
    let staging = settings.staging.as_ref().unwrap();
    assert_eq!(
        (settings.kind, settings.new_entry.clone(), staging.staged, staging.unstaged, staging.untracked),
        (FileKind::Modified, Some(blob(b"timeout = 20\n")), false, true, false)
    );
    let config: Vec<(&str, &[String])> = expected
        .config_changes
        .iter()
        .map(|change| (change.new_path.as_ref().unwrap().as_utf8().unwrap(), change.key.as_slice()))
        .filter(|(path, _)| path.starts_with("out/settings."))
        .collect();
    let timeout = ["timeout".to_owned()];
    assert_eq!(
        config,
        [("out/settings.json", &timeout[..]), ("out/settings.toml", &timeout[..]), ("out/settings.yaml", &timeout[..])]
    );
    let dependency_kinds: Vec<&str> = expected
        .dependency_changes
        .iter()
        .map(|change| match change {
            DependencyChange::Manifest(_) => "manifest",
            DependencyChange::Lock(_) => "lock",
        })
        .collect();
    assert!(dependency_kinds.contains(&"manifest") && dependency_kinds.contains(&"lock"), "{:#?}", expected.dependency_changes);
    let tests: Vec<&str> = expected.test_changes.iter().map(|test| test.name.as_str()).collect();
    assert_eq!(tests, ["probe"]);
    assert!(
        expected.declarations.iter().any(|declaration| declaration.name == "probe"),
        "{:#?}",
        expected.declarations
    );
    let origins: Vec<Origin> = expected.relationships.iter().map(|rel| rel.origin).collect();
    assert!(origins.contains(&Origin::CargoDeclared), "{:#?}", expected.relationships);
    assert!(
        expected.relationships.iter().any(|rel| rel.origin == Origin::Candidate
            && rel.from.path.as_ref().and_then(GitPath::as_utf8) == Some("out/src/lib.rs")),
        "the declared source input is a candidate: {:#?}",
        expected.relationships
    );
    let documents: Vec<(Side, &str, &str)> = expected
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::DocumentationDeclared)
        .map(|rel| {
            (rel.side, rel.from.path.as_ref().unwrap().as_utf8().unwrap(), rel.to.path.as_ref().unwrap().as_utf8().unwrap())
        })
        .collect();
    assert_eq!(
        documents,
        [
            (Side::Old, "out/settings.toml", "in/guide.md"),
            (Side::Old, "root.txt", "out/guide.md"),
            (Side::New, "out/settings.toml", "in/guide.md"),
        ],
        "the recreated guide's new declaration names the unchanged another.txt"
    );
    let covered: Vec<Vec<u8>> = expected.files.iter().map(|file| file.new_path.as_ref().unwrap().as_bytes().to_vec()).collect();
    let edited_id = head_id(&expected);
    assert_ne!(edited_id, head_id(&clean));
    let stale = analyze_with_settings_facts(&full, &head_id(&clean), &covered);
    assert!(stale.limits.iter().any(|limit| limit.code == LimitCode::TestInputFactsStale), "{:#?}", stale.limits);
    assert!(!stale.relationships.iter().any(|rel| rel.origin == Origin::TestInput));
    let fresh = analyze_with_settings_facts(&full, &edited_id, &covered);
    assert!(fresh.relationships.iter().any(|rel| rel.origin == Origin::TestInput), "{:#?}", fresh.relationships);
    FullCheckout { clean, edited: expected, stale, fresh, covered }
}

#[test]
fn capture_full_checkout_control_reaches_every_sparse_consumer() {
    full_checkout();
}

/// Review 19, R19-F1: a file recreated outside a sparse checkout's selected
/// directories is current worktree content. Every consumer of the captured
/// side reports the same results as in a full checkout with the same edit,
/// and the absent state keeps the indexed entries.
fn sparse_layout_matches_the_full_checkout(layout: OutLayout) {
    let FullCheckout { clean, edited: expected, stale, fresh, covered } = full_checkout();
    let edited_id = head_id(&expected);
    {
        let (repo, sparse_clean) = sparse_consumer_fixture(layout);
        assert_eq!(head_id(&sparse_clean), head_id(&clean), "{layout:?}: one fixture, one identity");

        // R19-F1.12: the absent excluded files keep their indexed entries.
        let absent = analyze(&repo, Comparison::Worktree);
        assert_completed(&absent);
        assert!(absent.files.is_empty(), "{layout:?}: absence is no deletion: {:#?}", absent.files);
        assert_eq!(head_id(&absent), head_id(&clean), "{layout:?}");
        assert_eq!(absent.comparison.comparison_id, clean.comparison.comparison_id, "{layout:?}");

        edit_sparse_consumer_fixture(&repo);
        let sparse = analyze(&repo, Comparison::Worktree);
        assert_eq!(json_elsewhere(&sparse), json_elsewhere(&expected), "{layout:?}: the same report as the full checkout");
        assert_eq!(
            json_elsewhere(&analyze_with_settings_facts(&repo, &head_id(&clean), &covered)),
            json_elsewhere(&stale),
            "{layout:?}: facts for the pre-edit identity are stale"
        );
        assert_eq!(
            json_elsewhere(&analyze_with_settings_facts(&repo, &edited_id, &covered)),
            json_elsewhere(&fresh),
            "{layout:?}: fresh facts bind to the recreated input"
        );

        // R19-F1.13: the staged and committed sides still read Git.
        for comparison in [Comparison::Staged, commits("HEAD", "HEAD")] {
            let report = analyze(&repo, comparison.clone());
            assert_completed(&report);
            assert!(report.files.is_empty(), "{layout:?} {comparison:?}: {:#?}", report.files);
        }
    }
}

#[test]
fn capture_sparse_entries_read_recreated_excluded_files_like_a_full_checkout() {
    sparse_layout_matches_the_full_checkout(OutLayout::SparseEntries);
}

#[test]
fn capture_sparse_directory_reads_recreated_excluded_files_like_a_full_checkout() {
    sparse_layout_matches_the_full_checkout(OutLayout::SparseDirectory);
}

/// A skip-worktree flag set by hand on a full checkout gets the same
/// treatment: verified absence keeps the indexed entry, and a present file,
/// mode, or link is observed on disk.
#[test]
fn capture_skip_worktree_entries_are_observed_on_disk() {
    let repo = Repo::new();
    repo.write("notes.txt", "notes v1\n");
    repo.write("gone.txt", "gone\n");
    repo.write("run.sh", "#!/bin/sh\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("notes.txt", repo.root.join("link")).unwrap();
    let head = repo.commit_all("base");
    let clean = analyze(&repo, Comparison::Worktree);
    assert_completed(&clean);
    let mut skipped = vec!["notes.txt", "gone.txt", "run.sh"];
    if cfg!(unix) {
        skipped.push("link");
    }
    repo.git(&[&["update-index", "--skip-worktree"][..], &skipped].concat());

    repo.write("notes.txt", "notes v2\n");
    std::fs::remove_file(repo.root.join("gone.txt")).unwrap();
    let report = analyze(&repo, Comparison::Worktree);
    assert_completed(&report);
    let notes = row(&report, b"notes.txt");
    let staging = notes.staging.as_ref().unwrap();
    assert_eq!(
        (notes.kind, notes.new_entry.clone(), staging.staged, staging.unstaged),
        (FileKind::Modified, Some(blob(b"notes v2\n")), false, true)
    );
    assert!(rows_at(&report, b"gone.txt").is_empty(), "an absent skip-worktree file keeps its indexed entry");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(repo.root.join("run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_file(repo.root.join("link")).unwrap();
        std::os::unix::fs::symlink("gone.txt", repo.root.join("link")).unwrap();
        let report = analyze(&repo, Comparison::Worktree);
        assert_completed(&report);
        let script = row(&report, b"run.sh");
        assert_eq!(
            (script.kind, script.mode_changed, script.new_entry.clone()),
            (FileKind::Modified, true, Some(executable(b"#!/bin/sh\n")))
        );
        assert_eq!(row(&report, b"link").new_entry, Some(symlink(b"gone.txt")));

        // R19-F1.14: a present skip-worktree file that cannot be read is a
        // scoped capture failure, never the indexed content.
        std::fs::set_permissions(repo.root.join("notes.txt"), std::fs::Permissions::from_mode(0o000)).unwrap();
        let readable = std::fs::File::open(repo.root.join("notes.txt")).is_ok();
        let report = analyze(&repo, Comparison::Worktree);
        std::fs::set_permissions(repo.root.join("notes.txt"), std::fs::Permissions::from_mode(0o644)).unwrap();
        if !readable {
            assert_partial(&report);
            assert_eq!(
                located(&report),
                [(DiagnosticCode::CaptureFailed, Some(SideOrBoth::New), Some(GitPath::from("notes.txt")))]
            );
        }
    }

    // A skip-worktree gitlink: an initialized checkout's commit is read,
    // and without a directory the indexed pointer stands.
    repo.git(&["update-index", "--add", "--cacheinfo", &format!("160000,{POINTER_A},sub")]);
    repo.git(&["update-index", "--skip-worktree", "sub"]);
    // `git add -A` would skip the flagged entries; commit the index as is.
    repo.git(&["commit", "-q", "-m", "pointer"]);
    assert_ne!(repo.git(&["rev-parse", "HEAD"]), head);
    let without = analyze(&repo, Comparison::Worktree);
    assert!(rows_at(&without, b"sub").is_empty(), "{:#?}", without.files);
    let sub = repo.root.join("sub");
    std::fs::create_dir_all(&sub).unwrap();
    git_ok(&repo, &sub, &["init", "-q", "-b", "main"], None);
    git_ok(&repo, &sub, &["commit", "-q", "--allow-empty", "-m", "inner"], None);
    let inner = git_ok(&repo, &sub, &["rev-parse", "HEAD"], None);
    let with = analyze(&repo, Comparison::Worktree);
    let moved = row(&with, b"sub");
    assert_eq!((moved.kind, moved.new_entry.clone()), (FileKind::Modified, Some(gitlink(&inner))));
}

/// With `core.ignorecase`, two tracked names that fold together cannot be
/// told apart on disk. Skip-worktree entries take part: when nothing is
/// there they keep their indexed entries, and when a file is there neither
/// name can claim it.
#[test]
fn capture_case_folded_names_are_ambiguous_unless_skipped_and_absent() {
    let repo = Repo::new();
    // Git itself folds the two names together while it builds the fixture.
    repo.git(&["config", "core.ignorecase", "false"]);
    import(&repo, &[&[("100644", b"Dup.txt", b"upper\n"), ("100644", b"dup.txt", b"lower\n")]]);
    repo.git(&["reset", "-q"]);
    repo.git(&["update-index", "--skip-worktree", "Dup.txt", "dup.txt"]);
    repo.git(&["config", "core.ignorecase", "true"]);
    let ambiguous = [
        (DiagnosticCode::PathAmbiguous, Some(SideOrBoth::New), Some(GitPath::from("Dup.txt"))),
        (DiagnosticCode::PathAmbiguous, Some(SideOrBoth::New), Some(GitPath::from("dup.txt"))),
    ];

    let absent = analyze(&repo, Comparison::Worktree);
    assert_completed(&absent);
    assert!(absent.files.is_empty(), "{:#?}", absent.files);

    repo.write("dup.txt", "lower\n");
    // A case-sensitive filesystem (Linux, with the setting forced) shows
    // nothing at `Dup.txt`, which then keeps its indexed entry.
    let folds = repo.root.join("Dup.txt").exists();
    let present = analyze(&repo, Comparison::Worktree);
    assert_partial(&present);
    assert_eq!(located(&present), if folds { &ambiguous[..] } else { &ambiguous[1..] });

    // Control: tracked entries without the flag are ambiguous whether or
    // not a file is present.
    repo.git(&["-c", "core.ignorecase=false", "update-index", "--no-skip-worktree", "Dup.txt", "dup.txt"]);
    std::fs::remove_file(repo.root.join("dup.txt")).unwrap();
    let unflagged = analyze(&repo, Comparison::Worktree);
    assert_partial(&unflagged);
    assert_eq!(located(&unflagged), ambiguous);
}

#[test]
fn capture_conflicted_index_fails_both_local_modes() {
    let repo = Repo::new();
    let mut stream = commit_stream("refs/heads/main", &[&[("100644", b"f.txt", b"base\n")]], 1, None);
    stream.extend(commit_stream("refs/heads/main", &[&[("100644", b"f.txt", b"ours\n")]], 2, None));
    stream.extend(commit_stream("refs/heads/other", &[&[("100644", b"f.txt", b"theirs\n")]], 3, Some(1)));
    fast_import(&repo, &repo.root, &stream);
    repo.git(&["reset", "-q", "--hard"]);
    assert!(!git_raw(&repo, &repo.root, &["merge", "-q", "other"], None).status.success(), "the merge conflicts");

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let report = analyze(&repo, comparison);
        assert_failed(&report);
        assert_eq!(located(&report), [(DiagnosticCode::IndexConflicted, Some(SideOrBoth::New), None)]);
    }
}

#[test]
fn capture_corrupt_index_fails_both_local_modes() {
    let repo = Repo::new();
    repo.write("a.txt", "a\n");
    repo.commit_all("base");
    std::fs::write(repo.root.join(".git/index"), b"DIRC garbage that is not an index").unwrap();

    for comparison in [Comparison::Staged, Comparison::Worktree] {
        let report = analyze(&repo, comparison);
        assert_failed(&report);
        assert_eq!(located(&report), [(DiagnosticCode::IndexUnreadable, Some(SideOrBoth::New), None)]);
    }
}

#[test]
fn capture_worktree_mode_pairs_a_moved_file_with_unique_content() {
    let repo = Repo::new();
    repo.write("old.txt", "unique moved content\n");
    repo.write("dup-a.txt", "dup\n");
    repo.commit_all("base");
    std::fs::rename(repo.root.join("old.txt"), repo.root.join("new.txt")).unwrap();
    // A second identical copy makes this addition ambiguous.
    repo.write("dup-b.txt", "dup\n");
    std::fs::remove_file(repo.root.join("dup-a.txt")).unwrap();
    repo.write("dup-c.txt", "dup\n");

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let moved = row(&report, b"new.txt");
    assert_eq!((moved.kind, moved.rename_evidence), (FileKind::Renamed, Some(RenameEvidence::IdenticalContent)));
    assert_eq!(moved.old_path, Some(GitPath::from("old.txt")));
    let moved_staging = moved.staging.as_ref().unwrap();
    assert!(moved_staging.unstaged || moved_staging.untracked);
    assert_eq!(row(&report, b"dup-a.txt").kind, FileKind::Deleted);
    assert_eq!(row(&report, b"dup-b.txt").kind, FileKind::Added);
    assert_eq!(row(&report, b"dup-c.txt").kind, FileKind::Added);
}

#[test]
fn capture_worktree_mode_excludes_ignored_paths() {
    let repo = Repo::new();
    repo.write(".gitignore", "*.log\nbuild/\n");
    repo.commit_all("base");
    repo.write("debug.log", "ignored\n");
    repo.write("build/out.txt", "ignored directory\n");
    repo.write("kept.txt", "kept\n");

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let paths: Vec<&GitPath> = report.files.iter().filter_map(FileChange::any_path).collect();
    assert_eq!(paths, [&GitPath::from("kept.txt")]);
}

#[test]
fn capture_worktree_mode_excludes_nested_repositories() {
    let repo = Repo::new();
    repo.write("keep.txt", "keep\n");
    repo.commit_all("base");
    repo.write("nested/inner.txt", "inner\n");
    git_ok(&repo, &repo.root.join("nested"), &["init", "-q"], None);
    repo.write("plain/new.txt", "plain\n");

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let paths: Vec<&GitPath> = report.files.iter().filter_map(FileChange::any_path).collect();
    assert_eq!(paths, [&GitPath::from("plain/new.txt")], "an independent nested repository is not scanned");
}

/// A leaf whose name the host cannot create, present only in the index.
#[test]
fn capture_local_modes_with_an_unmaterializable_index_path() {
    let repo = Repo::new();
    repo.write("keep.txt", "keep\n");
    repo.commit_all("base");
    let id = git_ok(&repo, &repo.root, &["hash-object", "-w", "--stdin"], Some(b"device\n"));
    git_ok(&repo, &repo.root, &["update-index", "--add", "--cacheinfo", &format!("100644,{id},aux.txt")], None);

    let staged = analyze(&repo, Comparison::Staged);
    assert_completed(&staged);
    assert_eq!(row(&staged, b"aux.txt").new_entry, Some(blob(b"device\n")), "the index side needs no materialization");

    let worktree = analyze(&repo, Comparison::Worktree);
    #[cfg(windows)]
    {
        assert_partial(&worktree);
        assert_eq!(
            located(&worktree),
            [(DiagnosticCode::PathNotMaterializable, Some(SideOrBoth::New), Some(GitPath::from("aux.txt")))]
        );
        assert!(rows_at(&worktree, b"aux.txt").is_empty());
    }
    #[cfg(not(windows))]
    {
        // An ordinary name here: the staged addition is simply absent on disk.
        assert_completed(&worktree);
        let aux = row(&worktree, b"aux.txt");
        assert_eq!((aux.kind, aux.new_entry.as_ref()), (FileKind::UnchangedOnDisk, None));
        assert_eq!(aux.staging.as_ref().unwrap().staged_entry, Some(blob(b"device\n")));
    }
}

// ---------------------------------------------------------------------------
// Live symbolic links and executable bits

#[test]
fn capture_worktree_mode_records_a_live_symlink_without_following_it() {
    let repo = Repo::new();
    repo.write("target.txt", "destination v1\n");
    repo.commit_all("base");
    let link = repo.root.join("link");
    #[cfg(unix)]
    std::os::unix::fs::symlink("target.txt", &link).unwrap();
    #[cfg(windows)]
    if let Err(error) = std::os::windows::fs::symlink_file("target.txt", &link) {
        // Without the symlink privilege the host cannot create a link at
        // all (ERROR_PRIVILEGE_NOT_HELD); the committed-link tests cover the
        // entry data on this host.
        assert_eq!(error.raw_os_error(), Some(1314), "{error}");
        return;
    }
    // The destination changes too; only the link text is captured.
    repo.write("target.txt", "destination v2\n");

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let row = row(&report, b"link");
    assert_eq!((row.kind, row.new_entry.clone()), (FileKind::Added, Some(symlink(b"target.txt"))));
    assert!(row.staging.as_ref().unwrap().untracked);
    assert_eq!(rows_at(&report, b"target.txt")[0].new_entry, Some(blob(b"destination v2\n")));
}

/// With `core.symlinks=false` Git checks a committed link out as a plain
/// file holding the link text, on every host.
#[test]
fn capture_worktree_mode_reads_link_text_when_core_symlinks_is_false() {
    let repo = Repo::new();
    import(&repo, &[&[("120000", b"link", b"target-one"), ("100644", b"keep.txt", b"keep\n")]]);
    let config = repo.root.join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("[core]\n\tsymlinks = false\n");
    std::fs::write(&config, text).unwrap();
    repo.git(&["reset", "-q", "--hard"]);
    assert!(std::fs::symlink_metadata(repo.root.join("link")).unwrap().is_file());

    let clean = analyze(&repo, Comparison::Worktree);
    assert_completed(&clean);
    assert!(clean.files.is_empty(), "the link text matches the committed link: {:#?}", clean.files);

    repo.write("link", "target-two");
    let edited = analyze(&repo, Comparison::Worktree);
    assert_completed(&edited);
    let link = row(&edited, b"link");
    assert_eq!(flags(link), (FileKind::Modified, true, false, false));
    assert_eq!(link.new_entry, Some(symlink(b"target-two")));
}

#[cfg(unix)]
#[test]
fn capture_worktree_mode_records_a_live_chmod() {
    use std::os::unix::fs::PermissionsExt as _;
    let repo = Repo::new();
    repo.write("tool", "#!/bin/sh\n");
    repo.commit_all("base");
    std::fs::set_permissions(repo.root.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();

    let report = analyze(&repo, Comparison::Worktree);

    assert_completed(&report);
    let tool = row(&report, b"tool");
    assert_eq!(flags(tool), (FileKind::Modified, false, true, false));
    assert_eq!(tool.new_entry, Some(executable(b"#!/bin/sh\n")));
    assert!(tool.staging.as_ref().unwrap().unstaged);
}

/// A staged `--chmod=+x` is a mode-only change in the index on every host;
/// whether the final disk entry carries it depends on whether the host
/// tracks the executable bit.
#[test]
fn capture_staged_chmod_is_mode_only_and_disk_follows_the_host() {
    let repo = Repo::new();
    repo.write("tool", "#!/bin/sh\n");
    repo.commit_all("base");
    repo.git(&["update-index", "--chmod=+x", "tool"]);

    let staged = analyze(&repo, Comparison::Staged);
    assert_completed(&staged);
    let tool = row(&staged, b"tool");
    assert_eq!(flags(tool), (FileKind::Modified, false, true, false));
    assert_eq!(tool.new_entry, Some(executable(b"#!/bin/sh\n")));

    let worktree = analyze(&repo, Comparison::Worktree);
    assert_completed(&worktree);
    let tool = row(&worktree, b"tool");
    let staging = tool.staging.as_ref().unwrap();
    assert_eq!(staging.staged_entry, Some(executable(b"#!/bin/sh\n")));
    #[cfg(unix)]
    {
        // `core.fileMode` is on and the file on disk is not executable, so
        // the final entry equals HEAD.
        assert_eq!(flags(tool), (FileKind::UnchangedOnDisk, false, false, false));
        assert!(staging.staged && staging.unstaged);
    }
    #[cfg(windows)]
    {
        // The host has no executable bit (`core.fileMode=false`): the index
        // mode stands for the disk entry.
        assert_eq!(flags(tool), (FileKind::Modified, false, true, false));
        assert_eq!(tool.new_entry, Some(executable(b"#!/bin/sh\n")));
        assert!(staging.staged && !staging.unstaged);
    }
}

// ---------------------------------------------------------------------------
// Capture is read-only

#[test]
fn capture_never_runs_hooks_or_filters_and_mutates_nothing() {
    let repo = Repo::new();
    import_checked_out(
        &repo,
        &[&[("100644", b".gitattributes", b"*.txt filter=marker\n"), ("100644", b"notes.txt", b"a\n")]],
    );
    repo.write("notes.txt", "a, edited\n");
    repo.write("staged.txt", "staged\n");
    repo.git(&["add", "staged.txt"]);
    repo.write("untracked.txt", "untracked\n");

    let marker = repo.root.parent().unwrap().join("marker");
    let marker_spelling = marker.to_string_lossy().replace('\\', "/");
    let script = format!("#!/bin/sh\necho ran >> '{marker_spelling}'\ncat\n");
    let hooks = repo.root.join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    for name in ["post-index-change", "reference-transaction", "post-checkout", "pre-commit", "fsmonitor-watchman"] {
        let path = hooks.join(name);
        std::fs::write(&path, &script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let config = repo.root.join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    let command = format!("sh '{}'", hooks.join("pre-commit").to_string_lossy().replace('\\', "/"));
    text.push_str(&format!(
        "[filter \"marker\"]\n\tclean = {command}\n\tsmudge = {command}\n\trequired = true\n\
         [core]\n\tfsmonitor = {command}\n"
    ));
    std::fs::write(&config, text).unwrap();
    let before = tree_snapshot(&repo.root);

    let worktree = analyze(&repo, Comparison::Worktree);
    let staged = analyze(&repo, Comparison::Staged);
    let committed = analyze(&repo, commits("HEAD", "HEAD"));

    assert!(!marker.exists(), "capture ran a hook, filter, or fsmonitor command");
    assert_eq!(tree_snapshot(&repo.root), before, "capture changed the worktree, index, refs, or objects");
    assert_completed(&worktree);
    assert_eq!(row(&worktree, b"notes.txt").new_entry, Some(blob(b"a, edited\n")), "raw, unfiltered bytes");
    assert!(rows_at(&worktree, b"untracked.txt").len() == 1 && rows_at(&worktree, b"staged.txt").len() == 1);
    assert_completed(&staged);
    assert_eq!(staged.files.len(), 1);
    assert_completed(&committed);
    assert!(committed.files.is_empty());

    #[cfg(unix)]
    {
        // Control: the configured filter is live when Git itself runs.
        repo.git(&["add", "notes.txt"]);
        assert!(marker.exists(), "the fixture filter runs through Git");
    }
}

// ---------------------------------------------------------------------------
// Deterministic mutation injection

fn edited_pair() -> Repo {
    let repo = Repo::new();
    repo.write("a.txt", "one\n");
    repo.write("b.txt", "two\n");
    repo.commit_all("base");
    repo.write("a.txt", "one, edited\n");
    repo.write("b.txt", "two, edited\n");
    repo
}

#[test]
fn capture_a_leaf_changed_during_read_makes_the_report_partial() {
    let repo = edited_pair();
    let hooks = CaptureHooks {
        after_read: Some(Arc::new(|root: &Path, path: &[u8]| {
            if path == b"a.txt" {
                std::fs::write(root.join("a.txt"), b"replaced while it was read, longer\n").unwrap();
            }
        })),
        ..CaptureHooks::default()
    };

    let report = analyze_hooked(&repo, Comparison::Worktree, &hooks);

    assert_partial(&report);
    assert_eq!(
        located(&report),
        [(DiagnosticCode::CaptureChanged, Some(SideOrBoth::New), Some(GitPath::from("a.txt")))]
    );
    assert!(rows_at(&report, b"a.txt").is_empty(), "no row describes bytes that were not captured reliably");
    assert_eq!(row(&report, b"b.txt").new_entry, Some(blob(b"two, edited\n")));
}

#[test]
fn capture_a_leaf_removed_after_inventory_makes_the_report_partial() {
    let repo = edited_pair();
    let hooks = CaptureHooks {
        after_inventory: Some(Arc::new(|root: &Path| std::fs::remove_file(root.join("a.txt")).unwrap())),
        ..CaptureHooks::default()
    };

    let report = analyze_hooked(&repo, Comparison::Worktree, &hooks);

    assert_partial(&report);
    assert_eq!(
        located(&report),
        [(DiagnosticCode::CaptureChanged, Some(SideOrBoth::New), Some(GitPath::from("a.txt")))]
    );
    assert_eq!(row(&report, b"b.txt").kind, FileKind::Modified);
}

#[test]
fn capture_a_failed_read_makes_the_report_partial() {
    let repo = edited_pair();
    let hooks = CaptureHooks {
        fail_reads: vec![b"b.txt".to_vec()],
        ..CaptureHooks::default()
    };

    let report = analyze_hooked(&repo, Comparison::Worktree, &hooks);

    assert_partial(&report);
    assert_eq!(
        located(&report),
        [(DiagnosticCode::CaptureFailed, Some(SideOrBoth::New), Some(GitPath::from("b.txt")))]
    );
    assert_eq!(row(&report, b"a.txt").kind, FileKind::Modified);
    assert!(rows_at(&report, b"b.txt").is_empty());
}

#[test]
fn capture_an_index_changed_after_inventory_is_a_pin_change() {
    let repo = edited_pair();
    let home = repo.home.clone();
    let hooks = CaptureHooks {
        after_inventory: Some(Arc::new(move |root: &Path| {
            let status = Command::new("git")
                .args(["add", "a.txt"])
                .current_dir(root)
                .env("HOME", &home)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
                .stdin(Stdio::null())
                .status()
                .unwrap();
            assert!(status.success());
        })),
        ..CaptureHooks::default()
    };

    let report = analyze_hooked(&repo, Comparison::Worktree, &hooks);

    assert_partial(&report);
    assert_eq!(located(&report), [(DiagnosticCode::PinChanged, Some(SideOrBoth::New), None)]);
    assert!(!row(&report, b"a.txt").staging.as_ref().unwrap().staged, "the pinned index, not the refreshed one");
}

#[test]
fn capture_head_moved_after_inventory_is_a_pin_change() {
    let repo = edited_pair();
    let first = repo.git(&["rev-parse", "HEAD"]);
    let second = git_ok(&repo, &repo.root, &["commit-tree", "HEAD^{tree}", "-p", "HEAD", "-m", "moved"], None);
    let home = repo.home.clone();
    let hooks = CaptureHooks {
        after_inventory: Some(Arc::new(move |root: &Path| {
            let status = Command::new("git")
                .args(["update-ref", "refs/heads/main", &second])
                .current_dir(root)
                .env("HOME", &home)
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", home.join(".gitconfig"))
                .stdin(Stdio::null())
                .status()
                .unwrap();
            assert!(status.success());
        })),
        ..CaptureHooks::default()
    };

    let report = analyze_hooked(&repo, Comparison::Worktree, &hooks);

    assert_eq!(report.outcome, Outcome::Partial);
    assert_eq!(located(&report), [(DiagnosticCode::PinChanged, Some(SideOrBoth::Old), None)]);
    let base = report.comparison.base.as_ref().unwrap();
    assert_eq!(base.commit.as_ref().map(|id| id.0.as_str()), Some(first.as_str()), "the pinned HEAD");
    assert!(report.comparison.comparison_id.is_none());
}
