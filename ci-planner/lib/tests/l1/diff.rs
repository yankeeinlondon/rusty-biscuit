//! L1 tests for `ci_planner::diff`.
//!
//! The NUL framing of `diff_scope.py` and `expand_arguments_file`, the
//! argparse reading of the argument tail, `git_changes` over a stubbed Git,
//! and the gix committed diff held equal to `git diff --name-status -z` on
//! the parity cases of `scripts/ci-push/tests/git.rs`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;

use ci_planner::diff::{
    ChangedPaths, committed_changes, expand_arguments_file, git_changes, parse_argument_tail, parse_name_status,
    split_argument_tail,
};
use ci_planner::error::{PlanError, Result};
use ci_planner::host::{Output, Tools};
use test_toolkit::{Level, expect_level};

fn paths(changed: &[&str], deleted: &[&str], renamed_from: &[&str]) -> ChangedPaths {
    let owned = |items: &[&str]| items.iter().map(|item| (*item).to_owned()).collect();
    ChangedPaths { changed: owned(changed), deleted: owned(deleted), renamed_from: owned(renamed_from) }
}

fn tokens(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn runtime(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(PlanError::Runtime(message)) => message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

fn usage(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(PlanError::Usage(message)) => message,
        other => panic!("expected a usage error, got {other:?}"),
    }
}

// --- parse_name_status

#[test]
fn every_status_lands_in_its_lists_in_git_order() {
    let stream = b"M\0kept.rs\0A\0new.rs\0D\0gone.rs\0R100\0old.md\0new.md\0C075\0source.txt\0copy.txt\0T\0link\0";
    assert_eq!(
        parse_name_status(stream).unwrap(),
        paths(&["kept.rs", "new.rs", "gone.rs", "new.md", "copy.txt", "link"], &["gone.rs"], &["old.md"])
    );
}

#[test]
fn the_trailing_terminator_is_optional_and_an_empty_stream_is_no_change() {
    assert_eq!(parse_name_status(b"M\0a\0").unwrap(), parse_name_status(b"M\0a").unwrap());
    assert_eq!(parse_name_status(b"").unwrap(), ChangedPaths::default());
}

#[test]
fn paths_with_spaces_newlines_and_leading_hyphens_survive() {
    let stream = b"A\0dir with space/x.rs\0A\0line\nbreak.txt\0D\0--deleted\0";
    assert_eq!(
        parse_name_status(stream).unwrap(),
        paths(&["dir with space/x.rs", "line\nbreak.txt", "--deleted"], &["--deleted"], &[])
    );
}

#[test]
fn a_truncated_stream_is_an_error_not_an_empty_change_set() {
    assert_eq!(runtime(parse_name_status(b"M\0")), "status 'M' has no path; the diff stream is truncated");
    assert_eq!(runtime(parse_name_status(b"M\0a\0D")), "status 'D' has no path; the diff stream is truncated");
    assert_eq!(runtime(parse_name_status(b"R100\0old\0")), "status 'R100' names 'old' but has no destination");
    assert_eq!(runtime(parse_name_status(b"C050\0old")), "status 'C050' names 'old' but has no destination");
}

#[test]
fn a_path_that_is_not_utf8_is_refused() {
    assert!(runtime(parse_name_status(b"A\0raw-\xff\0")).contains("not valid UTF-8"));
}

// --- the argument tail

#[test]
fn an_empty_diff_still_ends_its_arguments() {
    assert_eq!(ChangedPaths::default().arguments_file(), b"--\0");
}

#[test]
fn the_arguments_file_carries_every_list_in_diff_scope_order() {
    let changed = paths(&["gone.rs", "new.md"], &["gone.rs"], &["old.md"]);
    assert_eq!(changed.arguments_file(), b"--deleted\0gone.rs\0--renamed-from\0old.md\0--\0gone.rs\0new.md\0");
}

#[test]
fn the_tail_round_trips_through_its_file() {
    let original = paths(&["-leading", "with space", "--", "gone"], &["gone"], &["old dir/x"]);
    let tokens = split_argument_tail(&original.arguments_file()).unwrap();
    assert_eq!(parse_argument_tail(&tokens).unwrap(), original);
}

#[test]
fn an_operand_spelled_like_a_flag_cannot_cross_the_tail() {
    // argparse reads it as an option, so `diff_scope.py`'s protocol cannot
    // carry a renamed path named `--deleted`; the planner refuses rather
    // than misreads it.
    let original = paths(&["x"], &[], &["--deleted"]);
    let tokens = split_argument_tail(&original.arguments_file()).unwrap();
    assert!(usage(parse_argument_tail(&tokens)).starts_with("argument --renamed-from"));
}

#[test]
fn split_allows_exactly_one_trailing_terminator() {
    assert_eq!(split_argument_tail(b"a\0b\0").unwrap(), ["a", "b"]);
    assert_eq!(split_argument_tail(b"a\0b").unwrap(), ["a", "b"]);
    assert_eq!(split_argument_tail(b"a\0\0").unwrap(), ["a", ""]);
    assert_eq!(split_argument_tail(b"").unwrap(), Vec::<String>::new());
}

#[test]
fn split_refuses_a_token_that_is_not_utf8() {
    assert!(runtime(split_argument_tail(b"--\0bad-\xff\0")).contains("token 2 is not valid UTF-8"));
}

#[test]
fn expansion_appends_the_files_tokens_after_every_other_argument() {
    let argv = tokens(&["--head", "h", "--arguments-file", "tail.bin", "--event", "push"]);
    let expanded = expand_arguments_file(&argv, |path| {
        assert_eq!(path, "tail.bin");
        Ok(b"--deleted\0x\0--\0x\0".to_vec())
    })
    .unwrap();
    assert_eq!(expanded, tokens(&["--head", "h", "--event", "push", "--deleted", "x", "--", "x"]));
}

#[test]
fn expansion_leaves_argv_alone_without_the_exact_flag() {
    let argv = tokens(&["--arguments-file=tail.bin", "a"]);
    assert_eq!(expand_arguments_file(&argv, |_| panic!("nothing to read")).unwrap(), argv);
}

#[test]
fn expansion_refuses_a_missing_operand_and_an_unreadable_file() {
    let missing = expand_arguments_file(&tokens(&["--arguments-file"]), |_| panic!("nothing to read"));
    assert_eq!(runtime(missing), "affected_scope: --arguments-file needs a path");
    let unreadable = expand_arguments_file(&tokens(&["--arguments-file", "gone"]), |_| {
        Err(std::io::Error::new(std::io::ErrorKind::NotFound, "absent"))
    });
    assert!(runtime(unreadable).contains("gone"));
}

#[test]
fn the_separator_alone_is_an_empty_change_set() {
    assert_eq!(parse_argument_tail(&tokens(&["--"])).unwrap(), ChangedPaths::default());
    assert_eq!(parse_argument_tail(&[]).unwrap(), ChangedPaths::default());
}

#[test]
fn flags_take_inline_operands_and_hyphenated_operands_argparse_accepts() {
    let tail = tokens(&["--deleted=a", "--deleted", "-1", "--renamed-from", "-x y", "--", "a"]);
    assert_eq!(parse_argument_tail(&tail).unwrap(), paths(&["a"], &["a", "-1"], &["-x y"]));
}

#[test]
fn positionals_before_the_separator_are_files() {
    assert_eq!(parse_argument_tail(&tokens(&["a", "--", "b"])).unwrap(), paths(&["a", "b"], &[], &[]));
    assert_eq!(parse_argument_tail(&tokens(&["--deleted", "a", "a", "b"])).unwrap(), paths(&["a", "b"], &["a"], &[]));
}

#[test]
fn a_flag_without_an_operand_is_a_usage_error() {
    for tail in [&["--deleted"][..], &["--deleted", "--"], &["--renamed-from", "--deleted", "x"]] {
        let message = usage(parse_argument_tail(&tokens(tail)));
        assert!(message.ends_with(": expected one argument"), "{tail:?}: {message}");
    }
    assert_eq!(usage(parse_argument_tail(&tokens(&["--deleted"]))), "argument --deleted: expected one argument");
}

#[test]
fn unrecognized_tokens_are_a_usage_error() {
    assert_eq!(usage(parse_argument_tail(&tokens(&["--bogus", "--", "a"]))), "unrecognized arguments: --bogus");
    // `files` is consumed once: a second run of positionals is left over.
    assert_eq!(
        usage(parse_argument_tail(&tokens(&["a", "--deleted", "x", "b"]))),
        "unrecognized arguments: b"
    );
}

// --- git_changes

struct StubGit {
    output: Output,
    calls: RefCell<Vec<(String, String)>>,
}

impl Tools for StubGit {
    fn cargo_metadata(&self, _root: &Path) -> Result<Output> {
        panic!("diff never runs cargo")
    }

    fn git_name_status(&self, _root: &Path, base: &str, head: &str) -> Result<Output> {
        self.calls.borrow_mut().push((base.to_owned(), head.to_owned()));
        Ok(self.output.clone())
    }

    fn git(&self, _root: &Path, _args: &[&str], _stdin: &[u8]) -> Result<Output> {
        panic!("diff uses git_name_status")
    }

    fn run(&self, _root: &Path, _program: &str, _args: &[String]) -> Result<Output> {
        panic!("diff runs no verifier")
    }

    fn env(&self, _name: &str) -> Option<String> {
        None
    }
}

fn stub(status: i32, stdout: &[u8], stderr: &[u8]) -> StubGit {
    StubGit {
        output: Output { status, stdout: stdout.to_vec(), stderr: stderr.to_vec() },
        calls: RefCell::new(Vec::new()),
    }
}

#[test]
fn git_changes_parses_the_name_status_stream_of_the_range() {
    let tools = stub(0, b"D\0gone\0", b"");
    let changes = git_changes("anchor", "head", Path::new("/r"), &tools).unwrap();
    assert_eq!(changes, paths(&["gone"], &["gone"], &[]));
    assert_eq!(*tools.calls.borrow(), [("anchor".to_owned(), "head".to_owned())]);
}

#[test]
fn a_failed_diff_names_both_revisions_and_gits_message() {
    let tools = stub(128, b"", b"fatal: bad object 0123456789\n");
    let message = runtime(git_changes(&"0123456789".repeat(4), &"abcdef0123".repeat(4), Path::new("/r"), &tools));
    assert_eq!(message, "git diff 012345678..abcdef012 failed: fatal: bad object 0123456789");
}

#[test]
fn a_truncated_stream_from_git_is_an_error() {
    let tools = stub(0, b"M\0", b"");
    assert!(runtime(git_changes("a", "b", Path::new("/r"), &tools)).contains("truncated"));
}

// --- committed_changes against the Git CLI

pub(crate) fn git_available() -> bool {
    Command::new("git").arg("--version").output().is_ok_and(|output| output.status.success())
}

/// A repository in a temporary directory, with the Git CLI isolated from
/// the host's configuration. The CLI is setup and oracle only.
pub(crate) struct Fixture {
    dir: tempfile::TempDir,
    pub(crate) root: PathBuf,
}

impl Fixture {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("gitconfig"), "").unwrap();
        let root = dir.path().join("work");
        let fixture = Fixture { dir, root };
        fixture.git_at(fixture.dir.path(), &["init", "-q", "work"]);
        fixture
    }

    fn git_at(&self, cwd: &Path, args: &[&str]) -> Vec<u8> {
        let output = Command::new("git")
            .current_dir(cwd)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.dir.path().join("gitconfig"))
            .env("HOME", self.dir.path())
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_AUTHOR_NAME", "Fixture")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.com")
            .env("GIT_COMMITTER_NAME", "Fixture")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.com")
            .args(["-c", "init.defaultBranch=main", "-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    }

    pub(crate) fn git(&self, args: &[&str]) -> Vec<u8> {
        self.git_at(&self.root, args)
    }

    pub(crate) fn write(&self, path: &str, contents: &str) {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    pub(crate) fn remove(&self, path: &str) {
        std::fs::remove_file(self.root.join(path)).unwrap();
    }

    fn rename(&self, from: &str, to: &str) {
        std::fs::rename(self.root.join(from), self.root.join(to)).unwrap();
    }

    pub(crate) fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        String::from_utf8(self.git(&["rev-parse", "HEAD"])).unwrap().trim().to_owned()
    }

    /// The gix diff, asserted equal to Git's own stream for the range.
    fn assert_parity(&self, base: &str, head: &str) -> ChangedPaths {
        let ours = committed_changes(&self.root, base, head).unwrap();
        let stream = self.git(&["diff", "--name-status", "-z", base, head, "--"]);
        assert_eq!(ours, parse_name_status(&stream).unwrap(), "git's stream: {:?}", String::from_utf8_lossy(&stream));
        ours
    }
}

/// Ten distinct lines, so a one-line edit stays well above the 50% rename
/// threshold.
fn body(tag: &str) -> String {
    (0..10).map(|line| format!("{tag} line {line}\n")).collect()
}

#[test]
fn renames_with_and_without_edits_match_git() {
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("src/exact.rs", &body("exact"));
    fixture.write("src/edited.rs", &body("edited"));
    fixture.write("zz.txt", &body("zz"));
    let base = fixture.commit("base");
    fixture.rename("src/exact.rs", "a-moved.rs");
    fixture.remove("src/edited.rs");
    fixture.write("src/renamed.rs", &body("edited").replace("line 3", "line three"));
    fixture.write("zz.txt", "rewritten\n");
    let head = fixture.commit("head");

    let changes = fixture.assert_parity(&base, &head);

    assert_eq!(changes, paths(&["a-moved.rs", "src/renamed.rs", "zz.txt"], &[], &["src/exact.rs", "src/edited.rs"]));
}

#[test]
fn a_copy_is_an_addition_and_a_deletion_is_changed_and_deleted() {
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("original.txt", &body("copy"));
    fixture.write("gone.txt", &body("gone"));
    let base = fixture.commit("base");
    fixture.write("copy.txt", &body("copy"));
    fixture.remove("gone.txt");
    let head = fixture.commit("head");

    let changes = fixture.assert_parity(&base, &head);

    assert_eq!(changes, paths(&["copy.txt", "gone.txt"], &["gone.txt"], &[]));
}

#[test]
fn an_empty_file_is_renamed_by_identity_as_git_renames_it() {
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("pkg/__init__.py", "");
    let base = fixture.commit("base");
    fixture.rename("pkg", "moved");
    let head = fixture.commit("head");

    let changes = fixture.assert_parity(&base, &head);

    assert_eq!(changes.renamed_from, ["pkg/__init__.py"]);
    assert!(changes.deleted.is_empty());
}

#[test]
fn a_renamed_directory_reports_each_file_and_a_file_replaced_by_a_directory_is_deleted() {
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("old/a.txt", &body("a"));
    fixture.write("old/b.txt", &body("b"));
    fixture.write("node", &body("node"));
    let base = fixture.commit("base");
    fixture.rename("old", "new");
    fixture.remove("node");
    fixture.write("node/inner.txt", "different\n");
    let head = fixture.commit("head");

    let changes = fixture.assert_parity(&base, &head);

    assert_eq!(changes.renamed_from, ["old/a.txt", "old/b.txt"]);
    assert_eq!(changes.deleted, ["node"]);
}

#[test]
fn spaces_and_unicode_survive_verbatim() {
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("docs/with space.md", &body("space"));
    fixture.write("docs/naïve café.md", &body("unicode"));
    let base = fixture.commit("base");
    fixture.rename("docs/with space.md", "docs/still spaced.md");
    fixture.write("docs/naïve café.md", "changed\n");
    fixture.write("日本語/ファイル.txt", "new\n");
    let head = fixture.commit("head");

    let changes = fixture.assert_parity(&base, &head);

    assert_eq!(changes.changed, ["docs/naïve café.md", "docs/still spaced.md", "日本語/ファイル.txt"]);
}

#[test]
fn an_unknown_revision_is_a_located_error() {
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("f", "1\n");
    let head = fixture.commit("only");
    let missing = "0123456789abcdef0123456789abcdef01234567";

    let message = runtime(committed_changes(&fixture.root, missing, &head));

    assert!(message.starts_with("git diff 012345678.."), "{message}");
}

#[cfg(unix)]
#[test]
fn a_type_change_and_a_mode_change_are_changes() {
    use std::os::unix::fs::PermissionsExt;
    expect_level!(Level::L1, git_available(), "git");
    let fixture = Fixture::new();
    fixture.write("target.txt", &body("target"));
    fixture.write("becomes-link", &body("link"));
    fixture.write("script.sh", "#!/bin/sh\n");
    let base = fixture.commit("base");
    fixture.remove("becomes-link");
    std::os::unix::fs::symlink("target.txt", fixture.root.join("becomes-link")).unwrap();
    std::fs::set_permissions(fixture.root.join("script.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let head = fixture.commit("head");

    let changes = fixture.assert_parity(&base, &head);

    assert_eq!(changes, paths(&["becomes-link", "script.sh"], &[], &[]));
}
