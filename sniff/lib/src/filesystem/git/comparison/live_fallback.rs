//! Whether the merge in memory can stand in for Git in a live checkout.
//!
//! Live Git takes attributes from the checkout, the index and files outside
//! the repository. The merge in memory reads those of the destination commit
//! alone, so it is used only where all of these say the same.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, ErrorKind};
use std::path::Path;

use gix::ObjectId;
use gix::bstr::{BString, ByteSlice as _};
use gix::index::entry::{Mode, Stage};
use gix::objs::Kind;

use super::attributes::is_attribute_file;
use super::session::Session;
use super::snapshot::RepositorySnapshot;
use crate::filesystem::git::GitPath;
use crate::filesystem::git::merge_conflicts::PreparedMerge;
use crate::filesystem::git::open::guard_index_read;
use crate::{Result, SniffError};

const OPERATION: &str = "merge without Git";

impl Session<'_> {
    /// The merge of `theirs` into `ours` ready to run in memory, for a session
    /// whose [`Session::prepare_merge`] returned none.
    ///
    /// ## Errors
    ///
    /// When the result could differ from that of the Git which is missing.
    pub(super) fn prepare_without_git(
        &self,
        ours: ObjectId,
        theirs: ObjectId,
        bases: &[ObjectId],
    ) -> Result<PreparedMerge> {
        let snapshot = &*self.context.snapshot;
        if snapshot.alters_history() {
            return Err(refuse("only Git reads replaced, grafted or shallow history".into()));
        }
        // The caller's `git -c`, which gix does not read.
        if std::env::var_os("GIT_CONFIG_PARAMETERS").is_some() {
            return Err(refuse("GIT_CONFIG_PARAMETERS is set".into()));
        }
        let repo = snapshot.repository();
        let prepared = PreparedMerge::new(&repo, ours, theirs, bases)?;
        prepared.reject_unsafe_configuration(&snapshot.config, snapshot.merge_settings()?)?;
        reject_outside_attributes(&repo, snapshot)?;
        reject_changed_attributes(snapshot, &prepared)?;
        Ok(prepared)
    }
}

fn refuse(reason: String) -> SniffError {
    SniffError::git(OPERATION, Error::other(reason))
}

/// Refuses system, personal and `info/attributes` rules.
fn reject_outside_attributes(repo: &gix::Repository, snapshot: &RepositorySnapshot) -> Result<()> {
    let mut files = repo.attribute_global_paths().map_err(|error| SniffError::git(OPERATION, error))?;
    files.push(snapshot.common_dir.join("info").join("attributes"));
    for file in files {
        match std::fs::read(&file) {
            Ok(content) if content.is_empty() => {}
            Ok(_) => return Err(refuse(format!("{} is not empty", file.display()))),
            Err(error) if is_absent(&error) => {}
            Err(error) => return Err(refuse(format!("{}: {error}", file.display()))),
        }
    }
    Ok(())
}

/// Refuses a `.gitattributes` file that is not the same in the destination
/// commit, the index and the checkout. In a checkout even an untracked one
/// counts where it reaches a path of the merge.
fn reject_changed_attributes(snapshot: &RepositorySnapshot, prepared: &PreparedMerge) -> Result<()> {
    let index_path = snapshot.git_dir.join("index");
    let index = guard_index_read(|| {
        gix::index::File::at_or_default(&index_path, gix::hash::Kind::Sha1, false, Default::default())
            .map_err(|error| SniffError::git(OPERATION, error))
    })?;
    if index.is_sparse() {
        return Err(refuse(format!("{} is a sparse index", index_path.display())));
    }
    let committed = attribute_blobs(prepared.ours_index())?;
    let staged = attribute_blobs(&index)?;

    let mut files: BTreeSet<BString> = committed.keys().chain(staged.keys()).cloned().collect();
    files.insert(".gitattributes".into());
    for path in prepared.participating_paths() {
        files.extend(path.find_iter("/").map(|end| [&path[..end], b"/.gitattributes"].concat().into()));
    }
    for file in files {
        let on_disk = snapshot.work_tree.as_deref().map(|root| blob_on_disk(root, &file)).transpose()?.flatten();
        let expected = committed.get(&file);
        if staged.get(&file) != expected || on_disk.as_ref() != expected {
            return Err(refuse(format!("{file} differs between the merge's destination and the checkout")));
        }
    }
    Ok(())
}

fn attribute_blobs(index: &gix::index::State) -> Result<BTreeMap<BString, ObjectId>> {
    let files = index.entries().iter().map(|entry| (entry.path(index), entry));
    let files = files.filter(|(path, _)| is_attribute_file(path)).map(|(path, entry)| {
        let regular = entry.mode == Mode::FILE || entry.mode == Mode::FILE_EXECUTABLE;
        if !regular || entry.stage() != Stage::Unconflicted {
            return Err(refuse(format!("{path} is not a regular, merged file")));
        }
        Ok((path.to_owned(), entry.id))
    });
    files.collect()
}

/// The ID that `file` below `root` has as it is, without conversion.
fn blob_on_disk(root: &Path, file: &BString) -> Result<Option<ObjectId>> {
    let path = root.join(GitPath::new(file.to_vec())?.to_native_path()?);
    let unreadable = |error: Error| refuse(format!("{}: {error}", path.display()));
    match std::fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return Err(refuse(format!("{} is not a regular file", path.display()))),
        Err(error) if is_absent(&error) => return Ok(None),
        Err(error) => return Err(unreadable(error)),
    }
    let content = std::fs::read(&path).map_err(unreadable)?;
    let id = gix::objs::compute_hash(gix::hash::Kind::Sha1, Kind::Blob, &content);
    id.map(Some).map_err(|error| SniffError::git(OPERATION, error))
}

/// Including below a path that is a file here.
fn is_absent(error: &Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}
