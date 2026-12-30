//! The files `wt` keeps per repository in the user cache directory: where they
//! live, their locks, and their atomic replacement.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::WorktreeError;

/// Commits on a branch's own line (first-parent chain), and how many of them
/// are merges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineSteps {
    pub commits: usize,
    pub merges: usize,
}

pub(crate) fn main_worktree_path() -> Option<PathBuf> {
    let output = crate::git::worktree_list().ok()?;
    output
        .lines()
        .find_map(|line| line.strip_prefix("worktree "))
        .map(PathBuf::from)
}

/// A per-repository file in the user cache directory, named
/// `<repo hash>.<suffix>`.
///
/// Pass the main worktree's path so every worktree of a repository shares
/// the same files.
pub fn repo_cache_file(repo_root: &Path, suffix: &str) -> Result<PathBuf, WorktreeError> {
    let cache_dir = dirs::cache_dir().ok_or_else(|| {
        WorktreeError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "user cache directory unavailable",
        ))
    })?;
    let canonical = fs::canonicalize(repo_root)?;
    let hash = biscuit_hash::xx_hash(&canonical.to_string_lossy());
    Ok(cache_dir.join("worktree").join(format!("{hash:016x}.{suffix}")))
}

/// Locks the persistent sidecar at `path` without blocking: `None` when
/// another process holds it. Dropping the file releases the lock, and the OS
/// releases a crashed holder's. Never unlink a sidecar: a new process would
/// lock a different file while the old lock is still held.
pub(crate) fn try_lock_sidecar(path: &Path) -> std::io::Result<Option<fs::File>> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    if fs4::fs_std::FileExt::try_lock_exclusive(&file)? {
        Ok(Some(file))
    } else {
        Ok(None)
    }
}

/// Atomically replace `path` with `bytes`.
///
/// The replacement uses write-temp-then-rename, so concurrent writers have
/// last-rename-wins semantics without torn reads.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), WorktreeError> {
    atomic_write_with_mode(path, bytes, false)
}

/// Write a cache record with owner-only permissions before it becomes visible.
pub fn atomic_write_private(path: &Path, bytes: &[u8]) -> Result<(), WorktreeError> {
    atomic_write_with_mode(path, bytes, true)
}

fn atomic_write_with_mode(path: &Path, bytes: &[u8], private: bool) -> Result<(), WorktreeError> {
    let parent = path.parent().ok_or_else(|| {
        WorktreeError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "cache path has no parent",
        ))
    })?;
    let file_name = path.file_name().ok_or_else(|| {
        WorktreeError::Io(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "cache path has no file name",
        ))
    })?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let temp = parent.join(format!(
        ".{}.{}.{:?}.{nonce}.tmp",
        file_name.to_string_lossy(),
        std::process::id(),
        std::thread::current().id()
    ));
    let result = (|| {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut file = options.open(&temp)?;
        use std::io::Write;
        file.write_all(bytes)?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if result.is_err() { let _ = fs::remove_file(&temp); }
    result?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[cfg(unix)]
    #[test]
    fn repo_cache_file_uses_the_canonical_repo_root() {
        use std::os::unix::fs as unix_fs;

        let dir = tempfile::tempdir().expect("create temp dir");
        let repo = dir.path().join("repo");
        fs::create_dir(&repo).expect("create repo dir");
        let link = dir.path().join("repo-link");
        unix_fs::symlink(&repo, &link).expect("create symlink");

        assert_eq!(
            repo_cache_file(&repo, "json").expect("cache path for repo"),
            repo_cache_file(&link, "json").expect("cache path for symlink")
        );
    }

    #[test]
    fn atomic_write_concurrent_writers_last_rename_wins() {
        let dir = tempfile::tempdir().expect("create temp dir");
        let path = Arc::new(dir.path().join("cache.json"));
        let first = {
            let path = Arc::clone(&path);
            std::thread::spawn(move || atomic_write(&path, b"first").expect("first write"))
        };
        let second = {
            let path = Arc::clone(&path);
            std::thread::spawn(move || atomic_write(&path, b"second").expect("second write"))
        };

        first.join().expect("first thread");
        second.join().expect("second thread");

        let bytes = fs::read(&*path).expect("read final file");
        assert!(
            bytes == b"first" || bytes == b"second",
            "expected one complete writer, got {bytes:?}"
        );
    }
}
