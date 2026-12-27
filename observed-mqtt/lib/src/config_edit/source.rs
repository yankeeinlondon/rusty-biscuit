//! What a configuration is on disk: the links that lead to it, the file, and
//! its contents. Two equal observations mean that nobody changed it between
//! them.

use std::ffi::OsString;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use biscuit_file::canonicalize_simplified;
use sniff::filesystem::query::FileIdentity;
use uuid::Uuid;

use crate::config::{MAX_CONFIG_BYTES, read_bounded};
use crate::error::{ConfigError, Error, OutputProblem, PathProblem, Violation};
use crate::private_dir;

const MAX_LINKS: usize = 40;

/// How long to wait for another writer, which holds the lock only while it
/// saves.
const LOCK_PATIENCE: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Source {
    links: Vec<Link>,
    /// The file itself, with every link resolved.
    pub target: PathBuf,
    /// The directory that relative paths in the file resolve from, with every
    /// link resolved. It is the directory of the first link, not of `target`.
    pub base: PathBuf,
    /// `None` when the file does not exist.
    pub contents: Option<Contents>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Link {
    path: PathBuf,
    leads_to: PathBuf,
    identity: FileIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Contents {
    pub identity: FileIdentity,
    pub bytes: Vec<u8>,
}

impl Source {
    /// Look at the configuration that `selected`, an absolute path, names.
    pub fn observe(selected: &Path) -> Result<Self, Error> {
        let unusable = |path: &Path| Error::path(path, PathProblem::Unusable);
        let base = resolve(selected.parent().ok_or_else(|| unusable(selected))?)?;
        let mut links = Vec::new();
        let mut current = selected.to_path_buf();
        loop {
            let found = match fs::symlink_metadata(&current) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    if !links.is_empty() {
                        return Err(Error::path(selected, PathProblem::Dangling));
                    }
                    let name = current.file_name().ok_or_else(|| unusable(selected))?;
                    return Ok(Self { links, target: base.join(name), base, contents: None });
                }
                found => found.map_err(|_| unusable(&current))?,
            };
            if !found.file_type().is_symlink() {
                break;
            }
            if links.len() == MAX_LINKS {
                return Err(unusable(selected));
            }
            let leads_to = fs::read_link(&current).map_err(|_| unusable(&current))?;
            let identity = FileIdentity::of_path(&current, false).map_err(|_| unusable(&current))?;
            let next = current.parent().unwrap_or(&current).join(&leads_to);
            links.push(Link { path: current, leads_to, identity });
            current = next;
        }
        let target = canonicalize_simplified(&current).map_err(|_| unusable(&current))?;
        let refuse = |violation: Violation| ConfigError::new(selected, None, None, violation);
        let bytes = read_bounded(&target, MAX_CONFIG_BYTES).map_err(refuse)?;
        let identity = FileIdentity::of_path(&target, false).map_err(|_| unusable(&target))?;
        Ok(Self { links, target, base, contents: Some(Contents { identity, bytes }) })
    }

    pub fn directory(&self) -> &Path {
        self.target.parent().unwrap_or(&self.target)
    }

    /// Confirm that this user may replace the file and that nobody else can
    /// interfere.
    pub fn check_editable(&self) -> Result<(), Error> {
        let directory = self.directory();
        if directory.exists() {
            private_dir::verify_ancestors(directory)?;
            if !can_write(directory) {
                return Err(Error::path(directory, PathProblem::ReadOnly));
            }
        }
        if self.contents.is_some() {
            let refuse = |problem| Error::path(&self.target, problem);
            if fs::metadata(&self.target).is_ok_and(|found| found.permissions().readonly()) {
                return Err(refuse(PathProblem::ReadOnly));
            }
            let file = private_dir::open_file(&self.target).map_err(|error| refuse(write_problem(&error)))?;
            private_dir::check_file(&file).map_err(refuse)?;
        }
        Ok(())
    }

    /// Become the only cooperating writer. The lock file is never removed; only
    /// a held lock means anything.
    pub fn lock(&self) -> Result<File, Error> {
        let mut name = OsString::from(self.target.file_name().unwrap_or_default());
        name.push(".lock");
        let path = self.target.with_file_name(name);
        let refuse = |problem| Error::path(&path, problem);
        let opened = match private_dir::open_file(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => match private_dir::create_file(&path) {
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => private_dir::open_file(&path),
                created => created,
            },
            opened => opened,
        };
        let file = opened.map_err(|error| refuse(write_problem(&error)))?;
        private_dir::check_file(&file).map_err(refuse)?;
        let started = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(file),
                Err(TryLockError::WouldBlock) if started.elapsed() < LOCK_PATIENCE => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(TryLockError::WouldBlock) => return Err(refuse(PathProblem::Locked)),
                Err(TryLockError::Error(_)) => return Err(refuse(PathProblem::Unusable)),
            }
        }
    }

    /// Write `bytes` to a private file beside the target.
    pub fn stage(&self, bytes: &[u8]) -> Result<Staged, Error> {
        use std::io::Write as _;
        let path = self.directory().join(format!(".{}.tmp", Uuid::new_v4().simple()));
        let unwritten = |error: io::Error| match write_problem(&error) {
            PathProblem::ReadOnly => Error::path(self.directory(), PathProblem::ReadOnly),
            _ => Error::output(&self.target, OutputProblem::from(&error)),
        };
        let mut file = private_dir::create_file(&path).map_err(unwritten)?;
        // Removes the file unless it is installed.
        let staged = Staged { path };
        file.write_all(bytes).and_then(|()| file.sync_all()).map_err(unwritten)?;
        Ok(staged)
    }

    /// Give a staged file the name of the target in one step. This is the
    /// moment at which the change takes effect.
    pub fn install(&mut self, staged: Staged, bytes: Vec<u8>) -> Result<(), Error> {
        let unusable = |_| Error::path(&self.target, PathProblem::Unusable);
        // The identity stays with the file when it is renamed.
        let identity = FileIdentity::of_path(&staged.path, false).map_err(unusable)?;
        let installed = match self.contents {
            Some(_) => platform::replace(&staged.path, &self.target),
            None => platform::install_new(&staged.path, &self.target),
        };
        match installed {
            Ok(()) => {
                self.contents = Some(Contents { identity, bytes });
                Ok(())
            }
            Err(error) if self.contents.is_none() && error.kind() == io::ErrorKind::AlreadyExists => {
                Err(super::stale())
            }
            Err(error) => Err(match write_problem(&error) {
                PathProblem::ReadOnly => Error::path(&self.target, PathProblem::ReadOnly),
                _ => Error::output(&self.target, OutputProblem::from(&error)),
            }),
        }
    }
}

pub(super) struct Staged {
    path: PathBuf,
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Resolve the links of the part of `directory` that exists. The rest is what
/// saving would create.
fn resolve(directory: &Path) -> Result<PathBuf, Error> {
    let unusable = || Error::path(directory, PathProblem::Unusable);
    for ancestor in directory.ancestors() {
        match canonicalize_simplified(ancestor) {
            Ok(found) => {
                let missing = directory.strip_prefix(ancestor).map_err(|_| unusable())?;
                // `..` below a missing directory leads nowhere yet.
                if missing.components().any(|part| !matches!(part, Component::Normal(_))) {
                    return Err(unusable());
                }
                return Ok(found.join(missing));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return Err(unusable()),
        }
    }
    Err(unusable())
}

fn write_problem(error: &io::Error) -> PathProblem {
    match error.kind() {
        io::ErrorKind::ReadOnlyFilesystem
        | io::ErrorKind::PermissionDenied
        // A single file mounted into a container cannot be replaced.
        | io::ErrorKind::ResourceBusy
        | io::ErrorKind::CrossesDevices => PathProblem::ReadOnly,
        _ => PathProblem::Unusable,
    }
}

pub(super) use platform::{can_write, sync_directory};

#[cfg(unix)]
mod platform {
    use std::fs::{self, File};
    use std::io;
    use std::path::Path;

    use rustix::fs::{Access, CWD, RenameFlags, access, renameat_with};
    use rustix::io::Errno;

    pub fn can_write(directory: &Path) -> bool {
        access(directory, Access::WRITE_OK | Access::EXEC_OK).is_ok()
    }

    pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    pub fn install_new(from: &Path, to: &Path) -> io::Result<()> {
        match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
            // Some file systems cannot rename this way but have hard links.
            Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
                fs::hard_link(from, to)?;
                fs::remove_file(from)
            }
            renamed => Ok(renamed?),
        }
    }

    pub fn sync_directory(directory: &Path) -> io::Result<()> {
        File::open(directory)?.sync_all()
    }
}

#[cfg(windows)]
mod platform {
    use std::io;
    use std::path::Path;

    use windows::Win32::Storage::FileSystem::{
        MOVE_FILE_FLAGS, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::HSTRING;

    use crate::private_dir::win32_error;

    /// Only an attempt can tell on Windows.
    pub fn can_write(_: &Path) -> bool {
        true
    }

    pub fn replace(from: &Path, to: &Path) -> io::Result<()> {
        rename(from, to, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH)
    }

    pub fn install_new(from: &Path, to: &Path) -> io::Result<()> {
        rename(from, to, MOVEFILE_WRITE_THROUGH)
    }

    /// `MoveFileExW` keeps the access list that the file was created with.
    fn rename(from: &Path, to: &Path, flags: MOVE_FILE_FLAGS) -> io::Result<()> {
        // SAFETY: both strings end with a NUL and outlive the call.
        unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to), flags) }
            .map_err(|error| win32_error(&error))
    }

    /// The renames above are written through already.
    pub fn sync_directory(_: &Path) -> io::Result<()> {
        Ok(())
    }
}
