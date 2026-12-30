//! The temporary repository a comparison's Git children work in.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gix::ObjectId;

/// One comparison's private Git directory, work tree and home, deleted when
/// this value is dropped.
///
/// It starts with no template, configuration, hooks, attributes, index or
/// refs. `HEAD` and `MERGE_HEAD` hold the two captured commits, so a merge can
/// name them and Git labels displaced files `~HEAD` and `~MERGE_HEAD`. What
/// the source repository contributes is written into it from captured values
/// before the first command runs; nothing here points back at the source.
///
/// Every Git child borrows this value until it is reaped and its output is
/// read, so the directories cannot be deleted under a running process.
#[derive(Debug)]
pub(crate) struct PrivateRepository {
    root: tempfile::TempDir,
}

impl PrivateRepository {
    /// `ours` is the merge's destination and `theirs` the incoming commit.
    pub(crate) fn create(ours: ObjectId, theirs: ObjectId) -> io::Result<Self> {
        let created = Self { root: tempfile::Builder::new().prefix("sniff-compare-").tempdir()? };
        for dir in [created.work_tree(), created.home(), created.temp(), created.hooks(), created.objects()] {
            fs::create_dir_all(dir)?;
        }
        fs::create_dir(created.git_dir().join("refs"))?;
        fs::write(created.empty_file(), "")?;
        fs::write(created.git_dir().join("HEAD"), format!("{ours}\n"))?;
        fs::write(created.git_dir().join("MERGE_HEAD"), format!("{theirs}\n"))?;
        Ok(created)
    }

    pub(crate) fn git_dir(&self) -> PathBuf {
        self.root().join("git")
    }

    pub(crate) fn work_tree(&self) -> PathBuf {
        self.root().join("work")
    }

    /// Where Git writes every object it makes.
    pub(crate) fn objects(&self) -> PathBuf {
        self.git_dir().join("objects")
    }

    pub(crate) fn hooks(&self) -> PathBuf {
        self.root().join("hooks")
    }

    pub(crate) fn home(&self) -> PathBuf {
        self.root().join("home")
    }

    pub(crate) fn temp(&self) -> PathBuf {
        self.root().join("tmp")
    }

    /// An empty file that stands in for user and system Git files.
    pub(crate) fn empty_file(&self) -> PathBuf {
        self.root().join("empty")
    }

    fn root(&self) -> &Path {
        self.root.path()
    }
}
