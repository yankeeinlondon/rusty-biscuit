//! The private local connection between the daemon and its clients.
//!
//! The daemon listens on a Unix socket, or on a named pipe on Windows. There
//! is no network port. Both sides find it from the runtime directory alone, and
//! each checks that the other runs as the same user before it sends anything.
//!
//! Every request uses a connection of its own: the client sends one
//! [frame](codec), the daemon answers with one, and the client hangs up. A
//! client that hangs up early cancels its request.

mod codec;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
use windows as platform;

use crate::error::{Error, ErrorCode, PathProblem};
use crate::private_dir;

pub use codec::{ReadError, read_frame, write_frame};
pub use platform::{ClientStream, Listener, ServerStream, discard};

/// The ownership lock, inside the runtime directory. The file is never
/// removed; only a held lock means anything.
const LOCK_FILE: &str = "mqtt.lock";

/// Where a daemon can be reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    runtime_dir: PathBuf,
}

impl Endpoint {
    /// The endpoint of the daemon whose runtime directory this is. A relative
    /// path resolves from the launch directory.
    ///
    /// Nothing is opened, so the directory need not exist.
    pub fn new(runtime_dir: &Path) -> Result<Self, Error> {
        let runtime_dir = std::path::absolute(runtime_dir)
            .map_err(|_| Error::path(runtime_dir, PathProblem::Unusable))?;
        Ok(Self { runtime_dir })
    }

    /// The runtime directory a client uses when it was not told one:
    /// `rusty-biscuit/mqtt/run` in this user's local data directory. `None`
    /// when the operating system reports no such directory.
    #[must_use]
    pub fn default_runtime_dir() -> Option<PathBuf> {
        Some(dirs::data_local_dir()?.join("rusty-biscuit").join("mqtt").join("run"))
    }

    #[must_use]
    pub fn runtime_dir(&self) -> &Path {
        &self.runtime_dir
    }

    /// Become the one daemon that serves this endpoint.
    ///
    /// ## Errors
    ///
    /// `mqtt.endpoint.owned` when another daemon does, and `mqtt.path.unsafe`
    /// when the runtime directory is not private.
    pub fn claim(&self) -> Result<Claim, Error> {
        private_dir::ensure(&self.runtime_dir)?;
        let path = self.runtime_dir.join(LOCK_FILE);
        let unusable = || Error::path(&path, PathProblem::Unusable);
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(false);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let lock = options.open(&path).map_err(|_| unusable())?;
        match lock.try_lock() {
            Ok(()) => Ok(Claim { runtime_dir: self.runtime_dir.clone(), _lock: lock }),
            Err(TryLockError::WouldBlock) => {
                let owned = "another daemon serves the runtime directory";
                Err(Error::new(ErrorCode::EndpointOwned, owned))
            }
            Err(TryLockError::Error(_)) => Err(unusable()),
        }
    }

    /// Connect to the daemon and confirm that this user runs it.
    ///
    /// [`Client`](crate::Client) does this for every request. Use the bare
    /// connection only to send frames of your own.
    pub async fn connect(&self) -> Result<ClientStream, Error> {
        if !self.runtime_dir.exists() {
            return Err(no_daemon());
        }
        private_dir::verify(&self.runtime_dir)?;
        platform::connect(&self.runtime_dir).await
    }
}

fn no_daemon() -> Error {
    Error::new(ErrorCode::DaemonUnavailable, "no daemon is running for this runtime directory")
}

/// The right to serve an endpoint. Keep it until everything else the daemon
/// owns has been released, so that a successor does not start too early.
#[derive(Debug)]
pub struct Claim {
    runtime_dir: PathBuf,
    _lock: File,
}

impl Claim {
    /// Start listening. Needs a Tokio runtime.
    ///
    /// What a crashed daemon left behind is replaced; anything else in the way
    /// is refused as `mqtt.path.unsafe`.
    pub fn listen(&self) -> Result<Listener, Error> {
        Listener::bind(&self.runtime_dir)
    }
}
