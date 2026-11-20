use std::{
    fs,
    io::{self, BufReader},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

use biscuit_hash::blake3_hash_reader;
use color_eyre::eyre::{Report, Result, WrapErr, bail, eyre};
use serde::{Deserialize, Serialize};
use sniff::filesystem::git::{CommittedEntry, GitRepo};

use super::document::Document;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Head {
    pub id: String,
    #[serde(deserialize_with = "super::required_option")]
    pub branch: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    pub index: String,
    pub dirty: Vec<DirtyPath>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DirtyPath {
    path: String,
    status: String,
    blob: Blob,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", deny_unknown_fields)]
enum Blob {
    Absent,
    File { mode: u32, id: String },
    Link { id: String },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Staged {
    pub tree: String,
    pub index: String,
}

pub(super) struct Git {
    pub root: PathBuf,
    pub dir: PathBuf,
    pub common_dir: PathBuf,
    #[cfg(test)]
    pub test_signing: TestSigning,
}

#[cfg(test)]
#[derive(Default)]
pub(super) enum TestSigning {
    #[default]
    Refuse,
    Accept,
}

impl Git {
    pub fn discover(cwd: &Path) -> Result<Self> {
        let repo = GitRepo::discover(cwd)?.ok_or_else(|| eyre!("{}: expected a Git worktree", cwd.display()))?;
        if repo.is_bare() {
            bail!("{}: expected a Git worktree", cwd.display());
        }
        let canonical = biscuit_file::canonicalize_simplified;
        Ok(Self {
            root: canonical(repo.repo_root())?,
            dir: canonical(repo.git_dir())?,
            common_dir: canonical(repo.common_dir())?,
            #[cfg(test)]
            test_signing: TestSigning::Refuse,
        })
    }

    fn repo(&self) -> Result<GitRepo> {
        GitRepo::discover(&self.root)?.ok_or_else(|| eyre!("{}: Git worktree disappeared", self.root.display()))
    }

    pub fn head(&self) -> Result<Head> {
        let repo = self.repo()?;
        Ok(Head {
            id: repo.head_id().ok_or_else(|| eyre!("{}: cannot resolve Git HEAD", self.root.display()))?,
            branch: repo.try_current_branch()?,
        })
    }

    fn command(&self, index: Option<&Path>) -> Result<Command> {
        #[cfg(not(test))]
        let mut command = claudine::child_environment::command("git")?;
        #[cfg(test)]
        let mut command = Command::new("git");
        command.current_dir(&self.root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .args(["-c", "core.fsmonitor=false"])
            .stdin(Stdio::null());
        if let Some(index) = index {
            command.env("GIT_INDEX_FILE", index)
                .args(["-c", "core.splitIndex=false"]);
        }
        #[cfg(test)]
        command.env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" });
        Ok(command)
    }

    fn output(&self, index: Option<&Path>, args: &[&str]) -> Result<Output> {
        self.command(index)?.args(args).output().wrap_err_with(|| {
            format!("{}: could not run git {}", self.root.display(), args[0])
        })
    }

    fn checked(&self, index: Option<&Path>, args: &[&str]) -> Result<Vec<u8>> {
        let output = self.output(index, args)?;
        if !output.status.success() {
            bail!("{}: git {} failed ({})", self.root.display(), args[0], output.status);
        }
        Ok(output.stdout)
    }

    fn index_entries(&self, index: Option<&Path>) -> Result<Vec<u8>> {
        self.checked(index, &["ls-files", "-v", "--stage", "-z"])
    }

    pub fn index_id(&self, index: Option<&Path>) -> Result<String> {
        Ok(blake3_hash_reader(&mut self.index_entries(index)?.as_slice())?)
    }

    pub fn clean_index(&self, expected: Option<&str>) -> Result<()> {
        let status = self.output(None, &["diff", "--cached", "--quiet", "--no-ext-diff", "HEAD", "--"])?;
        if !status.status.success() {
            bail!("{}: commit mode requires the original clean Git index", self.root.display());
        }
        let entries = self.index_entries(None)?;
        // Staging from HEAD would see files that these flags hide from
        // the caller's worktree status.
        if entries.split(|byte| *byte == 0).filter_map(|entry| entry.first())
            .any(|mode| *mode == b'S' || mode.is_ascii_lowercase())
        {
            bail!("{}: Git index flags hide worktree paths. Prerequisite: clear skip-worktree and assume-unchanged flags", self.dir.display());
        }
        if let Some(id) = expected
            && blake3_hash_reader(&mut entries.as_slice())? != id
        {
            bail!("{}: the Git index changed during this attempt", self.root.display());
        }
        for state in ["MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply", "sequencer"] {
            if self.dir.join(state).try_exists()? {
                bail!("{}: finish the Git operation ({state}) before committing an implementation phase", self.dir.display());
            }
        }
        Ok(())
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        let status = self.checked(None, &[
            "status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames", "--ignore-submodules=none",
        ])?;
        let mut dirty = Vec::new();
        for entry in status.split(|byte| *byte == 0).filter(|entry| !entry.is_empty()) {
            let entry = std::str::from_utf8(entry)
                .map_err(|_| eyre!("{}: Git status contains a filename that is not UTF-8", self.root.display()))?;
            let Some((status, relative)) = entry.split_at_checked(2)
                .and_then(|(status, tail)| Some((status, tail.strip_prefix(' ')?)))
                .filter(|(_, relative)| !relative.is_empty()) else {
                bail!("{}: malformed Git status entry", self.root.display());
            };
            let path = self.root.join(relative);
            let blob = match fs::symlink_metadata(&path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Blob::Absent,
                Err(e) => return Err(Report::new(e).wrap_err(format!("{}: failed to read retained path", path.display()))),
                Ok(meta) if meta.is_symlink() => Blob::Link {
                    id: blake3_hash_reader(&mut fs::read_link(&path)?.as_os_str().as_encoded_bytes())?,
                },
                Ok(meta) if meta.is_file() => Blob::File {
                    mode: file_mode(&meta),
                    id: blake3_hash_reader(&mut BufReader::new(fs::File::open(&path)?))?,
                },
                Ok(_) => bail!("{}: cannot snapshot a dirty submodule, nested repository or special file", path.display()),
            };
            dirty.push(DirtyPath { path: relative.into(), status: status.into(), blob });
        }
        dirty.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(Snapshot { index: self.index_id(None)?, dirty })
    }

    pub fn stage(&self, index: &Path) -> Result<Staged> {
        // A private index gives hooks the same staged content as a normal
        // commit while leaving the caller's index intact until HEAD advances.
        self.checked(Some(index), &["read-tree", "HEAD"])?;
        self.checked(Some(index), &["add", "-A", "--", "."])?;
        let tree = String::from_utf8(self.checked(Some(index), &["write-tree"])?)?;
        Ok(Staged { tree: tree.trim().into(), index: self.index_id(Some(index))? })
    }

    pub fn staged_document(&self, index: &Path, relative: &str) -> Result<Document> {
        let output = self.checked(Some(index), &["show", &format!(":{relative}")])?;
        let path = self.root.join(relative);
        let text = String::from_utf8(output).wrap_err_with(|| format!("{}: staged Markdown is not UTF-8", path.display()))?;
        Document::parse(&path, text)
    }

    pub fn sign(&self, index: &Path, message: &str) -> Result<bool> {
        let mut command = self.command(Some(index))?;
        #[cfg(not(test))]
        command.args(["commit", "-S", "-m", message]);
        #[cfg(test)]
        {
            if matches!(self.test_signing, TestSigning::Refuse) {
                return Ok(false);
            }
            command.args(["commit", "-m", message]);
        }
        // Hook and signer output may contain credentials. Report only a
        // bounded diagnosis from the outcome, even when a hook fails.
        Ok(command.stdout(Stdio::null()).stderr(Stdio::null()).status()?.success())
    }

    pub fn prove_commit(&self, head: &Head, prior: &Head, staged: &Staged) -> Result<()> {
        let parents = self.checked(None, &["rev-list", "--parents", "-n", "1", &head.id])?;
        let parents = std::str::from_utf8(&parents)?.split_ascii_whitespace();
        if !parents.eq([head.id.as_str(), prior.id.as_str()])
            || self.repo()?.committed_tree_at(&head.id)?.tree_id().as_deref() != Some(&staged.tree)
        {
            bail!("{}: Git HEAD does not match the prepared commit's parent and tree", self.root.display());
        }
        #[cfg(test)]
        if matches!(self.test_signing, TestSigning::Accept) {
            return Ok(());
        }
        self.checked(None, &["verify-commit", &head.id]).wrap_err_with(|| {
            format!("{}: Git HEAD signature verification failed. Prerequisite: restore the configured signature verifier", self.root.display())
        })?;
        Ok(())
    }

    pub fn committed_document(&self, head: &Head, relative: &str) -> Result<Document> {
        let path = self.root.join(relative);
        let CommittedEntry::Blob { bytes, .. } = self.repo()?.committed_tree_at(&head.id)?.read_file(relative)? else {
            bail!("{}: committed implementation document is missing or not a regular blob", path.display());
        };
        let text = String::from_utf8(bytes).wrap_err_with(|| format!("{}: committed Markdown is not UTF-8", path.display()))?;
        Document::parse(&path, text)
    }

    pub fn publish_index(&self, old: &str, staged: &Staged, head: &Head) -> Result<()> {
        let current = self.index_id(None)?;
        if current == staged.index {
            return Ok(());
        }
        if current != old {
            bail!("{}: Git index changed independently. Prerequisite: restore the original index before recovery", self.dir.display());
        }
        self.checked(None, &["read-tree", "--reset", &head.id])?;
        if self.index_id(None)? != staged.index {
            bail!("{}: Git index does not match the verified commit", self.dir.display());
        }
        Ok(())
    }
}

#[cfg(unix)]
fn file_mode(meta: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode()
}

#[cfg(not(unix))]
fn file_mode(meta: &fs::Metadata) -> u32 {
    u32::from(meta.permissions().readonly())
}
