//! The `secrets` directory beside a configuration, where setup keeps one file
//! per password.
//!
//! The directory and its files belong to this user and admit nobody else. It is
//! opened once and checked as opened. On Unix every file is then reached
//! through that descriptor, and on Windows the open handle keeps the directory
//! in place, so swapping it afterwards has no effect. No link inside it is
//! followed.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use biscuit_file::canonicalize_simplified;
use sniff::filesystem::query::FileIdentity;
use uuid::Uuid;

use crate::error::{Error, OutputProblem, PathProblem};
use crate::private_dir;

const DIRECTORY: &str = "secrets";
const IGNORE: &str = ".gitignore";
const PREFIX: &str = "mqtt-";

/// A new, unused name for a password file.
pub(crate) fn new_name() -> String {
    format!("{PREFIX}{}", Uuid::new_v4().simple())
}

/// How the configuration refers to a password file of this name.
pub(crate) fn reference(name: &str) -> String {
    format!("./{DIRECTORY}/{name}")
}

/// Whether [`new_name`] could have made this name.
fn is_generated(name: &str) -> bool {
    let digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    name.strip_prefix(PREFIX).is_some_and(|id| id.len() == 32 && id.bytes().all(digit))
}

fn generated(name: Option<&OsStr>) -> Option<&str> {
    name?.to_str().filter(|name| is_generated(name))
}

/// The name of `file` when setup made it in the directory beside `base`.
pub(crate) fn managed_name(base: &Path, file: &Path) -> Option<String> {
    let name = generated(file.file_name())?;
    let parent = canonicalize_simplified(file.parent()?).ok()?;
    let managed = canonicalize_simplified(&base.join(DIRECTORY)).ok()?;
    (parent == managed).then(|| name.to_string())
}

/// How many files setup made beside `base` that none of `used` is.
pub(crate) fn unused(base: &Path, used: &[&Path]) -> usize {
    let Ok(entries) = fs::read_dir(base.join(DIRECTORY)) else { return 0 };
    let identity = |path: &Path, follow| FileIdentity::of_path(path, follow).ok();
    let used: Vec<FileIdentity> = used.iter().filter_map(|file| identity(file, true)).collect();
    entries
        .filter_map(Result::ok)
        .filter(|entry| generated(Some(&entry.file_name())).is_some())
        .filter(|entry| identity(&entry.path(), false).is_none_or(|found| !used.contains(&found)))
        .count()
}

/// The open directory.
pub(crate) struct Secrets {
    path: PathBuf,
    directory: File,
}

impl Secrets {
    /// Open the directory beside `base`, which must be canonical, or create it.
    /// It has a `.gitignore` that covers everything before this returns.
    pub fn create(base: &Path) -> Result<Self, Error> {
        private_dir::verify_ancestors(base)?;
        let path = base.join(DIRECTORY);
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                private_dir::create(&path).map_err(|error| Error::output(&path, (&error).into()))?;
            }
            _ => {}
        }
        let secrets = Self::open(base)?;
        secrets.ignore_everything()?;
        Ok(secrets)
    }

    /// Open the existing directory beside `base`, which must be canonical.
    pub fn open(base: &Path) -> Result<Self, Error> {
        let path = base.join(DIRECTORY);
        // Tells a link apart from something that is no directory.
        private_dir::verify(&path)?;
        let refuse = |problem| Error::path(&path, problem);
        let directory = platform::open_directory(&path).map_err(|_| refuse(PathProblem::Unusable))?;
        platform::check_directory(&directory).map_err(refuse)?;
        Ok(Self { path, directory })
    }

    fn ignore_everything(&self) -> Result<(), Error> {
        let path = self.path.join(IGNORE);
        let unwritten = |error: io::Error| Error::output(&path, OutputProblem::from(&error));
        let mut file = match self.create_file(IGNORE) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                let refuse = |problem| Error::path(&path, problem);
                let file = self.open_file(IGNORE).map_err(|_| refuse(PathProblem::Unusable))?;
                private_dir::check_file(&file).map_err(refuse)?;
                let mut text = String::new();
                (&file).take(64 * 1024).read_to_string(&mut text).map_err(|_| refuse(PathProblem::Unusable))?;
                if text.lines().any(|line| line.trim_end() == "*") {
                    return Ok(());
                }
                // An empty one is what an interrupted setup leaves.
                if !text.is_empty() {
                    return Err(refuse(PathProblem::NotIgnored));
                }
                file
            }
            created => created.map_err(unwritten)?,
        };
        file.write_all(b"*\n").and_then(|()| file.sync_all()).map_err(unwritten)
    }

    /// Store `contents` in a new file. It is on disk when this returns.
    pub fn add(&self, name: &str, contents: &[u8]) -> Result<(), Error> {
        let unwritten = |error: io::Error| Error::output(&self.path, OutputProblem::from(&error));
        let mut file = self.create_file(name).map_err(unwritten)?;
        file.write_all(contents).and_then(|()| file.sync_all()).map_err(|error| {
            let _ = self.remove(name);
            unwritten(error)
        })
    }

    /// Delete a file, unless it is something else than one that setup made, or
    /// it is one of `used` under another name. Returns whether it is gone.
    pub fn remove_unused(&self, name: &str, used: &[FileIdentity]) -> bool {
        let checked = self.open_file(name).is_ok_and(|file| private_dir::check_file(&file).is_ok());
        let identity = FileIdentity::of_path(&self.path.join(name), false);
        let unused = identity.is_ok_and(|identity| !used.contains(&identity));
        checked && unused && self.remove(name).is_ok()
    }
}

#[cfg(unix)]
impl Secrets {
    fn open_file(&self, name: &str) -> io::Result<File> {
        use rustix::fs::{Mode, OFlags, openat};
        let flags = OFlags::RDWR | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        Ok(openat(&self.directory, name, flags, Mode::empty())?.into())
    }

    fn create_file(&self, name: &str) -> io::Result<File> {
        use rustix::fs::{Mode, OFlags, openat};
        let flags = OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        Ok(openat(&self.directory, name, flags, Mode::RUSR | Mode::WUSR)?.into())
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        Ok(rustix::fs::unlinkat(&self.directory, name, rustix::fs::AtFlags::empty())?)
    }

    /// Put the names of new files on disk.
    pub fn sync(&self) -> io::Result<()> {
        self.directory.sync_all()
    }
}

#[cfg(windows)]
impl Secrets {
    fn open_file(&self, name: &str) -> io::Result<File> {
        private_dir::open_file(&self.path.join(name))
    }

    fn create_file(&self, name: &str) -> io::Result<File> {
        private_dir::create_file(&self.path.join(name))
    }

    pub fn remove(&self, name: &str) -> io::Result<()> {
        fs::remove_file(self.path.join(name))
    }

    /// Windows writes the names with the files.
    pub fn sync(&self) -> io::Result<()> {
        let _ = &self.directory;
        Ok(())
    }
}

#[cfg(windows)]
use private_dir as platform;

#[cfg(unix)]
mod platform {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
    use std::path::Path;

    use rustix::fs::OFlags;

    use crate::error::PathProblem;
    use crate::private_dir::current_user;

    pub fn open_directory(path: &Path) -> io::Result<File> {
        let flags = OFlags::NOFOLLOW | OFlags::DIRECTORY;
        OpenOptions::new().read(true).custom_flags(flags.bits() as i32).open(path)
    }

    pub fn check_directory(directory: &File) -> Result<(), PathProblem> {
        let user = current_user().map_err(|_| PathProblem::Unusable)?;
        let found = directory.metadata().map_err(|_| PathProblem::Unusable)?;
        if found.uid() != user {
            Err(PathProblem::ForeignOwner)
        } else if found.mode() & 0o077 != 0 {
            Err(PathProblem::Shared)
        } else {
            Ok(())
        }
    }
}
