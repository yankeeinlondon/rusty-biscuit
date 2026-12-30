//! Repositories made by the real Git for the comparison tests.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use gix::ObjectId;

use super::{ComparisonContext, MergePolicy};

/// `git <args>` in `dir`, reading no configuration but the repository's.
pub(in crate::filesystem::git) fn git_command(dir: &Path, args: &[&str]) -> Command {
    let mut command = crate::programs::git_program::command();
    command
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", dir.join("no-such-config"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    command
}

pub(in crate::filesystem::git) fn fixture_git(dir: &Path, args: &[&str], stdin: &str) -> String {
    let mut child = git_command(dir, args).spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// One entry of a new commit's tree, relative to its first parent.
#[derive(Clone, Copy)]
pub(in crate::filesystem::git) enum Change<'a> {
    Write(&'a str, &'a str),
    Link(&'a str, &'a str),
    /// A submodule that pins this commit.
    Pin(&'a str, &'a str),
    Delete(&'a str),
}

/// A commit by name, the names of its parents, and its changes.
pub(in crate::filesystem::git) type Commit<'a> = (&'a str, &'a [&'a str], &'a [Change<'a>]);

pub(in crate::filesystem::git) struct Repo {
    _top: tempfile::TempDir,
    pub(in crate::filesystem::git) root: PathBuf,
}

impl Repo {
    pub(in crate::filesystem::git) fn new() -> Self {
        Self::init(&[])
    }

    pub(in crate::filesystem::git) fn init(options: &[&str]) -> Self {
        let top = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(top.path()).unwrap().join("source");
        fs::create_dir(&root).unwrap();
        fixture_git(&root, &[&["init", "--quiet", "--template="], options, &["."]].concat(), "");
        Self { _top: top, root }
    }

    /// Creates `commits` in order, each with a branch of its name.
    pub(in crate::filesystem::git) fn import(&self, commits: &[Commit<'_>]) -> BTreeMap<String, ObjectId> {
        let mut stream = String::new();
        for (index, (name, parents, changes)) in commits.iter().enumerate() {
            // Its own time, so that equal trees give different commits.
            stream += &format!(
                "commit refs/heads/{name}\nmark :{}\ncommitter T <t@example.com> {} +0000\ndata 0\n",
                index + 1,
                1_700_000_000 + index
            );
            for (position, parent) in parents.iter().enumerate() {
                let mark = 1 + commits.iter().position(|(name, ..)| name == parent).expect("a known parent");
                stream += &format!("{} :{mark}\n", if position == 0 { "from" } else { "merge" });
            }
            for change in *changes {
                stream += &match change {
                    Change::Write(path, text) => {
                        format!("M 100644 inline {path}\ndata {}\n{text}\n", text.len())
                    }
                    Change::Link(path, target) => {
                        format!("M 120000 inline {path}\ndata {}\n{target}\n", target.len())
                    }
                    Change::Pin(path, commit) => format!("M 160000 {commit} {path}\n"),
                    Change::Delete(path) => format!("D {path}\n"),
                };
            }
            stream += "\n";
        }
        let marks = self.git_dir().join("test-marks");
        let export = format!("--export-marks={}", marks.display());
        fixture_git(&self.root, &["fast-import", "--quiet", &export], &stream);
        let marks = fs::read_to_string(marks).unwrap();
        let ids = marks.lines().map(|line| {
            let (mark, id) = line[1..].split_once(' ').unwrap();
            let index: usize = mark.parse().unwrap();
            (commits[index - 1].0.to_string(), ObjectId::from_hex(id.as_bytes()).unwrap())
        });
        ids.collect()
    }

    pub(in crate::filesystem::git) fn git_dir(&self) -> PathBuf {
        self.root.join(".git")
    }

    pub(in crate::filesystem::git) fn git(&self, args: &[&str]) -> String {
        fixture_git(&self.root, args, "").trim_end().to_string()
    }

    /// For commands whose exit status is the question.
    pub(in crate::filesystem::git) fn try_git(&self, args: &[&str]) -> Output {
        git_command(&self.root, args).stdin(Stdio::null()).stderr(Stdio::piped()).output().unwrap()
    }

    /// Appends to the repository's configuration file.
    pub(in crate::filesystem::git) fn configure(&self, text: &str) {
        let mut file = fs::OpenOptions::new().append(true).open(self.git_dir().join("config")).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    /// Writes a file below the Git directory.
    pub(in crate::filesystem::git) fn write_git_file(&self, path: &str, content: impl AsRef<[u8]>) {
        let path = self.git_dir().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    pub(in crate::filesystem::git) fn object_id(&self, revision: &str) -> ObjectId {
        ObjectId::from_hex(self.git(&["rev-parse", revision]).as_bytes()).unwrap()
    }

    pub(in crate::filesystem::git) fn capture(&self, policy: MergePolicy) -> crate::Result<ComparisonContext> {
        capture_at(&self.root, policy)
    }
}

/// Captures the repository at `root` without the host's own Git configuration.
pub(in crate::filesystem::git) fn capture_at(root: &Path, policy: MergePolicy) -> crate::Result<ComparisonContext> {
    ComparisonContext::capture_from(&gix::open_opts(root, gix::open::Options::isolated()).unwrap(), policy)
}
