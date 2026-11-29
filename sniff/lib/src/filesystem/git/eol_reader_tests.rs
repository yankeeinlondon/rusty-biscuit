//! L1 unit tests for [`GitRepo::eol_reader`] and [`EolReader::to_git`].
//!
//! Fixture repositories are created through the `git2` dev-dependency on an
//! explicit `main` branch, with no subprocess and no signing. Index blobs are
//! written straight into the object database, so no conversion happens while
//! staging. Every fixture repository pins `core.autocrlf=false` in its own
//! configuration, and a test that needs another value sets it after: Git for
//! Windows sets `core.autocrlf=true` system-wide, so relying on the unset
//! default would not be hermetic there.

use std::path::Path;

use tempfile::TempDir;

use super::eol_reader::{EolConversion, EolReader};
use super::git_path::GitPath;
use super::types::GitRepo;
use crate::SniffError;

const CRLF: &[u8] = b"one\r\ntwo\r\n";
const LF: &[u8] = b"one\ntwo\n";

fn init_repo(dir: &Path) -> git2::Repository {
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head("refs/heads/main");
    let repo = git2::Repository::init_opts(dir, &opts).unwrap();
    // Overrides the system default (true on Git for Windows); a later
    // assignment, `set_config` or `append_config`, still wins.
    repo.config().unwrap().set_bool("core.autocrlf", false).unwrap();
    repo
}

/// A repository whose index holds `files` as raw blobs (no conversion).
fn repo_with_index(files: &[(&str, &[u8])]) -> TempDir {
    let dir = TempDir::new().unwrap();
    let repo = init_repo(dir.path());
    let mut index = repo.index().unwrap();
    for (path, content) in files {
        let id = repo.blob(content).unwrap();
        index
            .add(&git2::IndexEntry {
                ctime: git2::IndexTime::new(0, 0),
                mtime: git2::IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: 0o100644,
                uid: 0,
                gid: 0,
                file_size: content.len() as u32,
                id,
                flags: 0,
                flags_extended: 0,
                path: path.as_bytes().to_vec(),
            })
            .unwrap();
    }
    index.write().unwrap();
    dir
}

fn set_config(dir: &Path, entries: &[(&str, &str)]) {
    let mut config = git2::Repository::open(dir).unwrap().config().unwrap();
    for (key, value) in entries {
        config.set_str(key, value).unwrap();
    }
}

/// Append `text` verbatim to `.git/config`, for spellings `git2` cannot
/// write (repeated keys, a key without `=`).
fn append_config(dir: &Path, text: &str) {
    use std::io::Write as _;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join(".git/config"))
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
}

fn write_attributes(dir: &Path, rules: &str) {
    std::fs::write(dir.join(".gitattributes"), rules).unwrap();
}

fn reader(dir: &Path) -> EolReader {
    try_reader(dir).unwrap()
}

fn try_reader(dir: &Path) -> crate::Result<EolReader> {
    GitRepo::discover(dir)
        .unwrap()
        .expect("fixture repository should be discoverable")
        .eol_reader()
}

fn to_git(reader: &EolReader, path: &str, bytes: &[u8]) -> EolConversion {
    reader.to_git(&GitPath::new(path).unwrap(), bytes).unwrap()
}

fn converted(bytes: &[u8]) -> EolConversion {
    EolConversion::Converted(bytes.to_vec())
}

#[test]
fn eol_autocrlf_true_converts_crlf_over_an_lf_blob() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    assert_eq!(to_git(&reader(dir.path()), "file.txt", CRLF), converted(LF));
}

#[test]
fn eol_autocrlf_input_converts_crlf() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "input")]);
    assert_eq!(to_git(&reader(dir.path()), "file.txt", CRLF), converted(LF));
}

#[test]
fn eol_autocrlf_false_leaves_crlf_unchanged() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "false")]);
    assert_eq!(
        to_git(&reader(dir.path()), "file.txt", CRLF),
        EolConversion::Unchanged
    );
}

#[test]
fn eol_ordinary_tracked_lf_is_unchanged_under_autocrlf() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    assert_eq!(
        to_git(&reader(dir.path()), "file.txt", LF),
        EolConversion::Unchanged
    );
}

#[test]
fn eol_auto_text_keeps_crlf_when_the_index_blob_has_crlf() {
    let dir = repo_with_index(&[("auto.txt", CRLF), ("attr.txt", CRLF), ("lf.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    write_attributes(dir.path(), "attr.txt text=auto\n");
    let reader = reader(dir.path());

    assert_eq!(to_git(&reader, "auto.txt", CRLF), EolConversion::Unchanged);
    assert_eq!(to_git(&reader, "attr.txt", CRLF), EolConversion::Unchanged);
    assert_eq!(
        to_git(&reader, "lf.txt", CRLF),
        converted(LF),
        "control: an LF blob converts"
    );
}

#[test]
fn eol_auto_text_leaves_binary_content_unchanged() {
    let dir = repo_with_index(&[("data.bin", b"x")]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    assert_eq!(
        to_git(&reader(dir.path()), "data.bin", b"a\0b\r\n"),
        EolConversion::Unchanged
    );
}

#[test]
fn eol_explicit_text_ignores_the_index_blob_and_autocrlf() {
    let dir = repo_with_index(&[("lf.txt", CRLF), ("crlf.txt", CRLF), ("text.txt", CRLF)]);
    set_config(dir.path(), &[("core.autocrlf", "false")]);
    write_attributes(
        dir.path(),
        "lf.txt text eol=lf\ncrlf.txt eol=crlf\ntext.txt text\n",
    );
    let reader = reader(dir.path());

    // Git stores LF whatever the checkout's `eol`, and explicit `text` does
    // not consult the index blob's line endings.
    for path in ["lf.txt", "crlf.txt", "text.txt"] {
        assert_eq!(to_git(&reader, path, CRLF), converted(LF), "{path}");
    }
}

#[test]
fn eol_unset_text_is_unchanged() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    write_attributes(dir.path(), "* -text eol=lf\n");
    assert_eq!(
        to_git(&reader(dir.path()), "file.txt", CRLF),
        EolConversion::Unchanged
    );
}

#[test]
fn eol_legacy_crlf_attribute_applies_and_text_wins_over_it() {
    let dir = repo_with_index(&[("set.txt", LF), ("unset.txt", LF), ("both.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    write_attributes(
        dir.path(),
        "set.txt crlf\nunset.txt -crlf\nboth.txt -text crlf\n",
    );
    let reader = reader(dir.path());

    assert_eq!(to_git(&reader, "set.txt", CRLF), converted(LF));
    assert_eq!(to_git(&reader, "unset.txt", CRLF), EolConversion::Unchanged);
    assert_eq!(to_git(&reader, "both.txt", CRLF), EolConversion::Unchanged);
}

#[test]
fn eol_lone_carriage_returns_survive_conversion() {
    let dir = repo_with_index(&[]);
    write_attributes(dir.path(), "* text\n");
    assert_eq!(
        to_git(&reader(dir.path()), "file.txt", b"a\r\nb\rc\r\r\n"),
        converted(b"a\nb\rc\r\n")
    );
}

#[test]
fn eol_repeated_config_assignment_takes_the_last_value() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    append_config(
        dir.path(),
        "[core]\n\tautocrlf = false\n[core]\n\tautocrlf = true\n",
    );
    assert_eq!(to_git(&reader(dir.path()), "file.txt", CRLF), converted(LF));

    let dir = repo_with_index(&[("file.txt", LF)]);
    append_config(
        dir.path(),
        "[core]\n\tautocrlf = true\n\tautocrlf = false\n",
    );
    assert_eq!(
        to_git(&reader(dir.path()), "file.txt", CRLF),
        EolConversion::Unchanged
    );
}

#[test]
fn eol_autocrlf_without_a_value_is_true() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    append_config(dir.path(), "[core]\n\tautocrlf\n");
    assert_eq!(to_git(&reader(dir.path()), "file.txt", CRLF), converted(LF));
}

#[test]
fn eol_malformed_autocrlf_is_a_typed_error() {
    let dir = repo_with_index(&[]);
    append_config(dir.path(), "[core]\n\tautocrlf = bogus\n");
    let error = try_reader(dir.path()).unwrap_err();
    assert!(
        matches!(
            &error,
            SniffError::InvalidGitConfig { key: "core.autocrlf", value, .. } if value == "'bogus'"
        ),
        "{error:?}"
    );
}

#[test]
fn eol_core_eol_accepts_git_spellings_and_rejects_others() {
    for accepted in ["lf", "CRLF", "Native"] {
        let dir = repo_with_index(&[]);
        set_config(dir.path(), &[("core.eol", accepted)]);
        assert!(try_reader(dir.path()).is_ok(), "{accepted}");
    }

    let dir = repo_with_index(&[]);
    set_config(dir.path(), &[("core.eol", "bogus")]);
    let error = try_reader(dir.path()).unwrap_err();
    assert!(
        matches!(
            &error,
            SniffError::InvalidGitConfig { key: "core.eol", value, .. } if value == "'bogus'"
        ),
        "{error:?}"
    );
}

#[test]
fn eol_untracked_path_without_an_index_gets_attribute_conversion() {
    let dir = TempDir::new().unwrap();
    init_repo(dir.path());
    assert!(!dir.path().join(".git/index").exists());
    write_attributes(dir.path(), "*.txt text\n");
    let reader = reader(dir.path());

    assert_eq!(to_git(&reader, "nested/new.txt", CRLF), converted(LF));
    assert_eq!(to_git(&reader, "new.md", CRLF), EolConversion::Unchanged);
}

#[test]
fn eol_attributes_come_from_the_index_when_the_worktree_file_is_absent() {
    let dir = repo_with_index(&[(".gitattributes", b"*.txt text\n"), ("file.txt", LF)]);
    assert!(!dir.path().join(".gitattributes").exists());
    assert_eq!(to_git(&reader(dir.path()), "file.txt", CRLF), converted(LF));
}

#[test]
fn eol_ident_attribute_is_not_applied() {
    let dir = repo_with_index(&[("file.txt", b"$Id$\n")]);
    write_attributes(dir.path(), "* ident text\n");
    let reader = reader(dir.path());

    let expanded = b"$Id: 0123456789abcdef0123456789abcdef01234567 $\n";
    assert_eq!(
        to_git(&reader, "file.txt", expanded),
        EolConversion::Unchanged
    );
    assert_eq!(
        to_git(&reader, "file.txt", b"$Id: abc $\r\n"),
        converted(b"$Id: abc $\n")
    );
}

/// The driver would write the sentinel if it ran; `to_git` converts line
/// endings and never starts it.
#[cfg(unix)]
#[test]
fn eol_configured_filter_driver_never_runs() {
    let sentinel_dir = TempDir::new().unwrap();
    let sentinel = sentinel_dir.path().join("driver-ran");
    let dir = repo_with_index(&[("file.txt", LF)]);
    write_attributes(dir.path(), "* filter=probe text\n");
    let command = format!("touch '{}'; cat", sentinel.display());
    set_config(
        dir.path(),
        &[
            ("filter.probe.clean", command.as_str()),
            ("filter.probe.smudge", command.as_str()),
            ("filter.probe.process", command.as_str()),
            ("filter.probe.required", "true"),
        ],
    );
    let reader = reader(dir.path());

    assert_eq!(to_git(&reader, "file.txt", CRLF), converted(LF));
    assert_eq!(to_git(&reader, "file.txt", LF), EolConversion::Unchanged);
    assert!(!sentinel.exists(), "the reader ran the filter driver");
}

#[test]
fn eol_reader_refuses_a_bare_repository() {
    let dir = TempDir::new().unwrap();
    let mut opts = git2::RepositoryInitOptions::new();
    opts.bare(true);
    git2::Repository::init_opts(dir.path(), &opts).unwrap();
    let error = try_reader(dir.path()).unwrap_err();
    assert!(
        matches!(error, SniffError::BareRepository { .. }),
        "{error:?}"
    );
}

#[test]
fn eol_reader_answers_from_its_capture() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    let reader = reader(dir.path());
    set_config(dir.path(), &[("core.autocrlf", "false")]);
    assert_eq!(to_git(&reader, "file.txt", CRLF), converted(LF));
}

#[test]
fn eol_reader_is_shareable_across_threads() {
    let dir = repo_with_index(&[("file.txt", LF)]);
    set_config(dir.path(), &[("core.autocrlf", "true")]);
    let reader = reader(dir.path());
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| scope.spawn(|| to_git(&reader, "file.txt", CRLF)))
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap(), converted(LF));
        }
    });
}
