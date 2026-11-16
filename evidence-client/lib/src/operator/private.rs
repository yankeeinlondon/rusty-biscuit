//! Owner-restricted files: created secret values and the operations
//! journal. Each file is created owner-only (mode 0600 on Unix; a protected
//! DACL for the user, `SYSTEM`, and `Administrators` on Windows) and then
//! held to the host configuration's protection rules
//! (`crate::config::check_private`), so a file on a WSL drvfs volume, or an
//! existing journal others can read, is refused; a secret file this client
//! just created is removed when refused.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::Path;

use crate::config::{check_private, restrict_to_owner};
use crate::error::EvidenceError;

fn unavailable(path: &Path) -> impl Fn(std::io::Error) -> EvidenceError + '_ {
    move |error| EvidenceError::Unavailable(format!("{}: {error}", path.display()))
}

/// Creates `directory` and its missing parents, owner-only on Unix.
pub(crate) fn directory(directory: &Path) -> Result<(), EvidenceError> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(directory).map_err(unavailable(directory))
}

fn options(append: bool) -> OpenOptions {
    let mut options = OpenOptions::new();
    if append {
        options.append(true).create(true);
    } else {
        options.write(true).create_new(true);
    }
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
}

/// Writes `bytes` to a new file at `path`, which must not exist.
///
/// # Errors
///
/// `InvalidInput` when something is already at `path` or the written file
/// is not protected (it is removed first); `Unavailable` for an I/O error.
pub(crate) fn create(path: &Path, bytes: &[u8]) -> Result<(), EvidenceError> {
    if let Some(parent) = path.parent() {
        directory(parent)?;
    }
    let mut file = match options(false).open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(EvidenceError::InvalidInput(format!(
                "{} already exists; move it away first, nothing overwrites a secret file",
                path.display()
            )));
        }
        Err(error) => return Err(unavailable(path)(error)),
    };
    // Restricted before the first byte, so a secret is never readable by
    // anyone else even for a moment.
    let written = restrict_to_owner(path)
        .and_then(|()| file.write_all(bytes).and_then(|()| file.sync_all()).map_err(unavailable(path)));
    drop(file);
    let verified = written.and_then(|()| check_private(path));
    match verified {
        Ok(true) => Ok(()),
        Ok(false) => Err(EvidenceError::Unavailable(format!("{} vanished after it was written", path.display()))),
        Err(error) => {
            let _ = std::fs::remove_file(path);
            Err(error)
        }
    }
}

/// Proves `directory` holds protected files before anything depends on
/// it, by creating, checking, and removing an empty probe file.
///
/// # Errors
///
/// As [`create`].
pub(crate) fn probe(directory: &Path) -> Result<(), EvidenceError> {
    let probe = directory.join(format!(".evidence-client-probe-{}", std::process::id()));
    let _ = std::fs::remove_file(&probe);
    create(&probe, b"")?;
    std::fs::remove_file(&probe).map_err(unavailable(&probe))
}

/// Opens `path` for appending, creating it owner-only, and refuses it
/// unless it is protected. Nothing is written.
///
/// # Errors
///
/// `InvalidInput` for an unprotected file; `Unavailable` for an I/O error.
pub(crate) fn open_append(path: &Path) -> Result<std::fs::File, EvidenceError> {
    if let Some(parent) = path.parent() {
        directory(parent)?;
    }
    let created = std::fs::symlink_metadata(path).is_err();
    let file = options(true).open(path).map_err(unavailable(path))?;
    if created {
        restrict_to_owner(path)?;
    }
    if !check_private(path)? {
        return Err(EvidenceError::Unavailable(format!("{} vanished after it was opened", path.display())));
    }
    Ok(file)
}
