//! The planner's only views of the outside world.
//!
//! [`Workspace`] is the checkout being planned, addressed by repository-relative
//! `/`-separated paths (`.` is the root). [`Tools`] is every external
//! process or service the reference planner consults. Production implements
//! both over the real filesystem and processes ([`FsWorkspace`],
//! [`ProcessTools`]); the corpus replay implements them from a recorded case,
//! so a read or call the case did not record fails the replay.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use evidence_client::EvidenceError;
use evidence_client::git_inputs::routes::Refinement;
use evidence_client::git_inputs::{GixObjects, ObjectId, read_now, refined_inputs};

use crate::error::{PlanError, Result};

/// What a path names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntryKind {
    File,
    Dir,
    Missing,
    /// A socket, device, or dangling link: neither a file nor a directory.
    Other,
}

/// One directory entry.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub name: String,
    /// What the entry names, following a symbolic link.
    pub kind: EntryKind,
    /// The entry is a symbolic link. The reference's directory walks
    /// (`os.walk`, `Path.rglob`) list a linked directory but never descend
    /// into it, so a walk skips a linked [`EntryKind::Dir`].
    pub link: bool,
}

impl Entry {
    /// An entry that is not a symbolic link.
    pub fn new(name: impl Into<String>, kind: EntryKind) -> Self {
        Self {
            name: name.into(),
            kind,
            link: false,
        }
    }
}

/// The checkout being planned.
///
/// Paths are repository-relative with `/` separators; `.` is the root. A
/// path that escapes the root is never passed.
pub trait Workspace {
    /// The checkout's absolute root, as Cargo reports `workspace_root`.
    fn root(&self) -> &Path;

    /// The file's bytes; `None` when it does not exist or is not a file.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>>;

    /// The directory's entries sorted by name; `None` when it is not a
    /// directory.
    fn list(&self, path: &str) -> Result<Option<Vec<Entry>>>;

    /// What `path` names.
    fn kind(&self, path: &str) -> Result<EntryKind>;

    /// A file outside the checkout (Cargo configuration above the root or
    /// under `CARGO_HOME`), by absolute path; `None` when unreadable.
    fn read_external(&self, path: &Path) -> Result<Option<Vec<u8>>>;

    /// The UTF-8 text of a file; `None` when absent.
    fn read_text(&self, path: &str) -> Result<Option<String>> {
        match self.read(path)? {
            None => Ok(None),
            Some(bytes) => String::from_utf8(bytes)
                .map(Some)
                .map_err(|_| PlanError::runtime(format!("{path}: not valid UTF-8"))),
        }
    }
}

/// One finished process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Every external tool the reference planner runs.
///
/// Each method mirrors one reference subprocess, so the corpus replay can
/// answer it from the case's tape and refuse anything untaped.
pub trait Tools {
    /// `cargo metadata --no-deps --offline --format-version 1` at `root`.
    fn cargo_metadata(&self, root: &Path) -> Result<Output>;

    /// `git diff --name-status -z <base> <head>` at `root`.
    fn git_name_status(&self, root: &Path, base: &str, head: &str) -> Result<Output>;

    /// Any other read-only `git` invocation (`rev-parse`, `ls-tree`,
    /// `cat-file`, `merge-base --is-ancestor`) at `root`, with `stdin`.
    fn git(&self, root: &Path, args: &[&str], stdin: &[u8]) -> Result<Output>;

    /// A trusted external verifier (`release-guard check …`,
    /// `evidence-client verify …`): `program` and its arguments, at `root`.
    fn run(&self, root: &Path, program: &str, args: &[String]) -> Result<Output>;

    /// How the closure `input_paths` of `package` is refined at `commit`;
    /// `None` when the commit is not available or its workspace cannot be
    /// read well enough, which is also what a host without a repository
    /// answers.
    fn refined_inputs(&self, root: &Path, commit: &str, package: &str, input_paths: &[String]) -> Result<Option<Refinement>> {
        let _ = (root, commit, package, input_paths);
        Ok(None)
    }

    /// An environment variable the reference reads
    /// (`BISCUIT_CI_EVIDENCE_AUTHORITY`, `CARGO_HOME`, `HOME`).
    fn env(&self, name: &str) -> Option<String>;
}

/// A checkout on the real filesystem.
#[derive(Debug, Clone)]
pub struct FsWorkspace {
    root: PathBuf,
}

impl FsWorkspace {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, relative: &str) -> PathBuf {
        if relative == "." || relative.is_empty() {
            self.root.clone()
        } else {
            relative
                .split('/')
                .fold(self.root.clone(), |path, part| path.join(part))
        }
    }
}

impl Workspace for FsWorkspace {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let full = self.path(path);
        if !full.is_file() {
            return Ok(None);
        }
        std::fs::read(&full)
            .map(Some)
            .map_err(|error| PlanError::runtime(format!("{path}: {error}")))
    }

    fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        let full = self.path(path);
        if !full.is_dir() {
            return Ok(None);
        }
        let mut entries = Vec::new();
        let reader =
            std::fs::read_dir(&full).map_err(|error| PlanError::runtime(format!("{path}: {error}")))?;
        for entry in reader {
            let entry = entry.map_err(|error| PlanError::runtime(format!("{path}: {error}")))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
            entries.push(Entry {
                kind: kind_of(&entry.path()),
                name,
                link,
            });
        }
        entries.sort();
        Ok(Some(entries))
    }

    fn kind(&self, path: &str) -> Result<EntryKind> {
        Ok(kind_of(&self.path(path)))
    }

    fn read_external(&self, path: &Path) -> Result<Option<Vec<u8>>> {
        Ok(std::fs::read(path).ok())
    }
}

fn kind_of(path: &Path) -> EntryKind {
    match std::fs::metadata(path) {
        Err(_) => EntryKind::Missing,
        Ok(metadata) if metadata.is_dir() => EntryKind::Dir,
        Ok(metadata) if metadata.is_file() => EntryKind::File,
        Ok(_) => EntryKind::Other,
    }
}

/// The real processes, found on `PATH`.
#[derive(Debug, Clone, Default)]
pub struct ProcessTools;

impl ProcessTools {
    fn spawn(program: &str, args: &[&str], cwd: &Path, stdin: &[u8]) -> Result<Output> {
        use std::io::Write;
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| PlanError::runtime(format!("could not run {program}: {error}")))?;
        if let Some(mut input) = child.stdin.take() {
            input
                .write_all(stdin)
                .map_err(|error| PlanError::runtime(format!("could not write to {program}: {error}")))?;
        }
        let output = child
            .wait_with_output()
            .map_err(|error| PlanError::runtime(format!("could not run {program}: {error}")))?;
        Ok(Output {
            status: output.status.code().unwrap_or(-1),
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }
}

impl Tools for ProcessTools {
    fn cargo_metadata(&self, root: &Path) -> Result<Output> {
        Self::spawn(
            "cargo",
            &["metadata", "--no-deps", "--offline", "--format-version", "1"],
            root,
            b"",
        )
    }

    fn git_name_status(&self, root: &Path, base: &str, head: &str) -> Result<Output> {
        Self::spawn("git", &["diff", "--name-status", "-z", base, head], root, b"")
    }

    fn git(&self, root: &Path, args: &[&str], stdin: &[u8]) -> Result<Output> {
        Self::spawn("git", args, root, stdin)
    }

    fn run(&self, root: &Path, program: &str, args: &[String]) -> Result<Output> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Self::spawn(program, &args, root, b"")
    }

    fn refined_inputs(&self, root: &Path, commit: &str, package: &str, input_paths: &[String]) -> Result<Option<Refinement>> {
        let failed = |error: EvidenceError| PlanError::runtime(error.to_string());
        let git = GixObjects::open(root).map_err(failed)?;
        let refined = read_now(refined_inputs(&git, &ObjectId(commit.to_owned()), package, input_paths)).map_err(failed)?;
        Ok(refined.ok().flatten())
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}
