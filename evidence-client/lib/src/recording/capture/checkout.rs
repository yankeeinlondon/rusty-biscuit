//! The checkout a capture runs in: what Git reports about it, the six
//! checks an attempt proof records from that report, and the private
//! detached snapshot a standalone run uses.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use crate::contracts::{CheckOutcome, CheckoutChecks};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;

/// What Git reports about one checkout. Paths are relative to its top
/// level, with `/` separators; an ignored directory ends in `/`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckoutFacts {
    /// `None` when `HEAD` does not resolve.
    pub head: Option<ObjectId>,
    pub tree: Option<ObjectId>,
    /// The tree of the commit the plan names, when this repository has it.
    pub expected_tree: Option<ObjectId>,
    /// Whether the checkout is a linked worktree (what
    /// [`snapshot`] creates) rather than a repository's main one.
    pub linked: bool,
    /// Index entries that differ from `HEAD`.
    pub staged: Vec<String>,
    /// Tracked files that differ from the index.
    pub modified: Vec<String>,
    pub untracked: Vec<String>,
    pub ignored: Vec<String>,
}

/// Reads [`CheckoutFacts`]; injectable so tests need no repository.
pub trait CheckoutInspector: Send + Sync {
    /// The facts of the checkout whose top level is `checkout`, with
    /// `expected_head`'s tree resolved in its repository.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when `checkout` is not the top level of a Git
    /// checkout; `Unavailable` when Git cannot answer.
    fn inspect(&self, checkout: &Path, expected_head: &ObjectId) -> Result<CheckoutFacts, EvidenceError>;
}

/// [`CheckoutInspector`] over the `git` executable. Every call is
/// read-only (`--no-optional-locks`, so not even the index stat cache is
/// refreshed) and ignores any `GIT_DIR`-style variable of the caller.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitCheckout;

fn git(directory: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(directory)
        .arg("--no-optional-locks")
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_COMMON_DIR");
    command
}

fn run(command: &mut Command, what: &str) -> Result<Output, EvidenceError> {
    command.output().map_err(|error| EvidenceError::Unavailable(format!("git could not run for {what}: {error}")))
}

fn object_ids(output: &Output) -> Vec<Option<ObjectId>> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| {
            let line = line.trim();
            (line.len() == 40 && line.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
                .then(|| ObjectId(line.to_owned()))
        })
        .collect()
}

fn same_directory(left: &Path, right: &Path) -> bool {
    match (std::fs::canonicalize(left), std::fs::canonicalize(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

impl CheckoutInspector for GitCheckout {
    fn inspect(&self, checkout: &Path, expected_head: &ObjectId) -> Result<CheckoutFacts, EvidenceError> {
        let layout = run(
            git(checkout).args(["rev-parse", "--show-toplevel", "--absolute-git-dir", "--git-common-dir"]),
            "the checkout layout",
        )?;
        let text = String::from_utf8_lossy(&layout.stdout).into_owned();
        let lines: Vec<&str> = text.lines().map(str::trim).collect();
        let (true, [top, git_dir, common_dir]) = (layout.status.success(), lines.as_slice()) else {
            return Err(EvidenceError::InvalidInput(format!("{} is not a Git checkout", checkout.display())));
        };
        if !same_directory(Path::new(top), checkout) {
            return Err(EvidenceError::InvalidInput(format!(
                "{} is not the top level of its Git checkout",
                checkout.display()
            )));
        }
        let common = checkout.join(common_dir);
        let linked = !same_directory(Path::new(git_dir), &common);

        let current = run(git(checkout).args(["rev-parse", "HEAD^{commit}", "HEAD^{tree}"]), "HEAD")?;
        let (head, tree) = match (current.status.success(), object_ids(&current).as_slice()) {
            (true, [head, tree]) => (head.clone(), tree.clone()),
            _ => (None, None),
        };
        let expected = run(
            git(checkout).args(["rev-parse", "--verify", "--quiet", &format!("{}^{{tree}}", expected_head.0)]),
            "the plan head",
        )?;
        let expected_tree = if expected.status.success() { object_ids(&expected).into_iter().next().flatten() } else { None };

        let status = run(
            git(checkout).args(["status", "--porcelain=v1", "-z", "--untracked-files=all", "--ignored=matching"]),
            "the checkout status",
        )?;
        if !status.status.success() {
            return Err(EvidenceError::Unavailable(format!(
                "git status failed in {}: {}",
                checkout.display(),
                String::from_utf8_lossy(&status.stderr).trim()
            )));
        }
        let mut facts = CheckoutFacts { head, tree, expected_tree, linked, ..CheckoutFacts::default() };
        parse_status(&status.stdout, &mut facts);

        // Status never compares a file whose index entry is flagged
        // assume-unchanged, or skip-worktree with the file present, so a
        // local edit hidden that way would pass every check. Such a file is
        // one status cannot vouch for, so it counts as differing from the
        // index. A sparse checkout's absent skip-worktree path is no edit.
        let flagged = run(git(checkout).args(["ls-files", "-v", "-z"]), "the index flags")?;
        if !flagged.status.success() {
            return Err(EvidenceError::Unavailable(format!(
                "git ls-files failed in {}: {}",
                checkout.display(),
                String::from_utf8_lossy(&flagged.stderr).trim()
            )));
        }
        for path in hidden_from_status(&flagged.stdout, checkout) {
            if !facts.modified.contains(&path) {
                facts.modified.push(path);
            }
        }
        Ok(facts)
    }
}

/// `git status --porcelain=v1 -z` entries into `facts`. A rename or copy
/// entry is followed by its source path, which is skipped.
fn parse_status(bytes: &[u8], facts: &mut CheckoutFacts) {
    let mut entries = bytes.split(|byte| *byte == 0).filter(|entry| !entry.is_empty());
    while let Some(entry) = entries.next() {
        if entry.len() < 4 {
            continue;
        }
        let (index, worktree) = (entry[0], entry[1]);
        let path = String::from_utf8_lossy(&entry[3..]).into_owned();
        match (index, worktree) {
            (b'?', b'?') => facts.untracked.push(path),
            (b'!', b'!') => facts.ignored.push(path),
            _ => {
                if index != b' ' {
                    facts.staged.push(path.clone());
                }
                if worktree != b' ' {
                    facts.modified.push(path);
                }
                if matches!(index, b'R' | b'C') {
                    entries.next();
                }
            }
        }
    }
}

/// The paths `git ls-files -v -z` tags as hidden from status: a lowercase
/// tag is assume-unchanged, `S` is skip-worktree (hidden only when its file
/// exists under `checkout`).
fn hidden_from_status(bytes: &[u8], checkout: &Path) -> Vec<String> {
    bytes
        .split(|byte| *byte == 0)
        .filter(|entry| entry.len() > 2 && entry[1] == b' ')
        .filter_map(|entry| {
            let path = String::from_utf8_lossy(&entry[2..]).into_owned();
            let hidden = entry[0].is_ascii_lowercase()
                || (entry[0] == b'S' && checkout.join(&path).symlink_metadata().is_ok());
            hidden.then_some(path)
        })
        .collect()
}

/// Whether `path` lies inside one of the declared output directories.
fn declared(path: &str, outputs: &[String]) -> bool {
    let path = path.trim_end_matches('/');
    outputs.iter().any(|output| path == output || path.strip_prefix(output.as_str()).is_some_and(|rest| rest.starts_with('/')))
}

/// The six checks of `facts` against the plan's head, and a line naming
/// each failure. An ignored path passes only inside a declared output
/// directory; an ignored parent of one does not.
pub fn evaluate(facts: &CheckoutFacts, expected_head: &ObjectId, outputs: &[String]) -> (CheckoutChecks, Vec<String>) {
    let mut failures = Vec::new();
    let mut check = |passed: bool, what: &str, paths: &[&String]| {
        if passed {
            return CheckOutcome::Pass;
        }
        let mut line = what.to_owned();
        if !paths.is_empty() {
            let shown: Vec<&str> = paths.iter().take(5).map(|path| path.as_str()).collect();
            let more = paths.len().saturating_sub(shown.len());
            line.push_str(&format!(": {}", shown.join(", ")));
            if more > 0 {
                line.push_str(&format!(" and {more} more"));
            }
        }
        failures.push(line);
        CheckOutcome::Fail
    };
    fn all(paths: &[String]) -> Vec<&String> {
        paths.iter().collect()
    }
    let head = check(facts.head.as_ref() == Some(expected_head), &format!("HEAD is not the plan head {}", expected_head.0), &[]);
    let tree = check(
        facts.tree.is_some() && facts.tree == facts.expected_tree,
        "the checkout's tree is not the plan head's tree",
        &[],
    );
    let index = check(facts.staged.is_empty(), "the index differs from HEAD", &all(&facts.staged));
    let tracked = check(facts.modified.is_empty(), "tracked files differ from the index", &all(&facts.modified));
    let untracked = check(facts.untracked.is_empty(), "untracked files are present", &all(&facts.untracked));
    let stray: Vec<&String> = facts.ignored.iter().filter(|path| !declared(path, outputs)).collect();
    let ignored = check(stray.is_empty(), "ignored paths lie outside the declared outputs", &stray);
    (CheckoutChecks { head, tree, index, tracked, untracked, ignored }, failures)
}

/// A private detached checkout of one commit: a linked worktree of the
/// repository, which [`Snapshot::remove`] deletes again.
#[derive(Debug)]
pub struct Snapshot {
    repo: PathBuf,
    path: PathBuf,
}

/// Checks out `commit` of `repo` at `dest` as a detached linked worktree,
/// so a run reads its own copy of the committed tree however the developer
/// checkout changes meanwhile. No checkout hook runs: the worktree is added
/// without a checkout and then populated with `reset --hard`.
///
/// # Errors
///
/// `InvalidInput` for a relative or existing `dest` or a commit `repo` does
/// not hold; `Unavailable` when Git cannot run.
pub fn snapshot(repo: &Path, commit: &ObjectId, dest: &Path) -> Result<Snapshot, EvidenceError> {
    if !dest.is_absolute() || dest.exists() {
        return Err(EvidenceError::InvalidInput(format!(
            "the snapshot directory {} must be an absolute path that does not exist yet",
            dest.display()
        )));
    }
    let added = run(
        git(repo).args(["worktree", "add", "--detach", "--no-checkout", "--quiet"]).arg(dest).arg(&commit.0),
        "the snapshot",
    )?;
    if !added.status.success() {
        return Err(EvidenceError::InvalidInput(format!(
            "cannot check out {} as a snapshot: {}",
            commit.0,
            String::from_utf8_lossy(&added.stderr).trim()
        )));
    }
    let snapshot = Snapshot { repo: repo.to_path_buf(), path: dest.to_path_buf() };
    let populated = run(git(dest).args(["reset", "--hard", "--quiet", &commit.0]), "the snapshot")?;
    if !populated.status.success() {
        let reason = String::from_utf8_lossy(&populated.stderr).trim().to_owned();
        let _ = snapshot.remove();
        return Err(EvidenceError::Unavailable(format!("cannot populate the snapshot of {}: {reason}", commit.0)));
    }
    Ok(snapshot)
}

impl Snapshot {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Removes exactly this worktree and its administrative record.
    ///
    /// # Errors
    ///
    /// `Unavailable` when Git cannot remove it; the directory is then left
    /// for inspection.
    pub fn remove(self) -> Result<(), EvidenceError> {
        let removed = run(git(&self.repo).args(["worktree", "remove", "--force"]).arg(&self.path), "the snapshot")?;
        if removed.status.success() {
            Ok(())
        } else {
            Err(EvidenceError::Unavailable(format!(
                "cannot remove the snapshot {}: {}",
                self.path.display(),
                String::from_utf8_lossy(&removed.stderr).trim()
            )))
        }
    }
}
