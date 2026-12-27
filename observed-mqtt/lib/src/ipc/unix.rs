//! A Unix socket in the runtime directory.

use std::fs;
use std::io;
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _, PermissionsExt as _};
use std::os::unix::net::SocketAddr;
use std::path::{Path, PathBuf};

use tokio::net::{UnixListener, UnixStream};

use super::no_daemon;
use crate::error::{Error, ErrorCode, PathProblem};
use crate::private_dir::current_user;

const SOCKET_FILE: &str = "mqtt.sock";

pub type ClientStream = UnixStream;
pub type ServerStream = UnixStream;

/// Accepts clients. Dropping it removes the socket.
#[derive(Debug)]
pub struct Listener {
    listener: UnixListener,
    path: PathBuf,
    /// The device and inode of the socket.
    identity: (u64, u64),
    user: u32,
}

impl Listener {
    /// The caller holds the lock on `runtime_dir`, so a socket found there has
    /// no owner.
    pub(super) fn bind(runtime_dir: &Path) -> Result<Self, Error> {
        let user = current_user()?;
        let path = runtime_dir.join(SOCKET_FILE);
        let unusable = |_: io::Error| Error::path(&path, PathProblem::Unusable);
        if SocketAddr::from_pathname(&path).is_err() {
            return Err(Error::path(&path, PathProblem::TooLong));
        }
        if find_socket(&path, user)? {
            fs::remove_file(&path).map_err(unusable)?;
        }
        let listener = UnixListener::bind(&path).map_err(unusable)?;
        // No other user could reach the socket before this: the directory is
        // private.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(unusable)?;
        let identity = identity(&path).map_err(unusable)?;
        Ok(Self { listener, path, identity, user })
    }

    /// Wait for the next client. Safe to cancel.
    ///
    /// ## Errors
    ///
    /// `mqtt.path.unsafe` when another user connected, who is then
    /// disconnected, or when the operating system is out of resources. The
    /// listener stays usable.
    pub async fn accept(&mut self) -> Result<ServerStream, Error> {
        let accepted = self.listener.accept().await;
        let (stream, _) = accepted.map_err(|_| Error::path(&self.path, PathProblem::Unusable))?;
        check_peer(&stream, self.user, &self.path)?;
        Ok(stream)
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // A successor may already have put its own socket there.
        if identity(&self.path).is_ok_and(|found| found == self.identity) {
            let _ = fs::remove_file(&self.path);
        }
    }
}

fn identity(path: &Path) -> io::Result<(u64, u64)> {
    fs::symlink_metadata(path).map(|found| (found.dev(), found.ino()))
}

/// Whether `user`'s socket is at `path`. Anything else there is refused.
fn find_socket(path: &Path, user: u32) -> Result<bool, Error> {
    let found = match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        found => found.map_err(|_| Error::path(path, PathProblem::Unusable))?,
    };
    if !found.file_type().is_socket() {
        Err(Error::path(path, PathProblem::Occupied))
    } else if found.uid() != user {
        Err(Error::path(path, PathProblem::ForeignOwner))
    } else {
        Ok(true)
    }
}

/// The kernel recorded who opened the other end; it cannot be forged.
fn check_peer(stream: &UnixStream, user: u32, path: &Path) -> Result<(), Error> {
    match stream.peer_cred() {
        Ok(peer) if peer.uid() == user => Ok(()),
        _ => Err(Error::path(path, PathProblem::ForeignOwner)),
    }
}

pub(super) async fn connect(runtime_dir: &Path) -> Result<ClientStream, Error> {
    let user = current_user()?;
    let path = runtime_dir.join(SOCKET_FILE);
    if !find_socket(&path, user)? {
        return Err(no_daemon(runtime_dir));
    }
    let stream = UnixStream::connect(&path).await.map_err(|error| match error.kind() {
        // A crashed daemon leaves its socket behind.
        io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound => no_daemon(runtime_dir),
        // Linux says so when too many clients wait to be accepted.
        io::ErrorKind::WouldBlock => {
            Error::new(ErrorCode::DaemonBusy, "too many clients are waiting for the daemon")
        }
        _ => Error::path(&path, PathProblem::Unusable),
    })?;
    check_peer(&stream, user, &path)?;
    Ok(stream)
}

/// Hang up at once, dropping whatever the client has not read yet.
pub fn discard(stream: ServerStream) {
    drop(stream);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Another account cannot be used here, so the check is told to expect one.
    #[tokio::test]
    async fn a_peer_that_is_not_the_expected_user_is_disconnected() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(SOCKET_FILE);
        let user = current_user().unwrap();
        let mut listener = Listener::bind(directory.path()).unwrap();
        // macOS forgets who the peer was when it hangs up, so both ends stay open.
        let served = UnixStream::connect(&path).await.unwrap();
        let _server = listener.accept().await.unwrap();

        listener.user = user + 1;
        let client = UnixStream::connect(&path).await.unwrap();
        let refused = listener.accept().await.unwrap_err();
        assert_eq!(refused.code(), ErrorCode::PathUnsafe);
        client.readable().await.unwrap();
        assert_eq!(client.try_read(&mut [0; 1]).unwrap(), 0, "the connection is closed");

        assert!(check_peer(&served, user, &path).is_ok());
        assert_eq!(check_peer(&served, user + 1, &path).unwrap_err().code(), ErrorCode::PathUnsafe);
        assert_eq!(find_socket(&path, user + 1).unwrap_err().code(), ErrorCode::PathUnsafe);
    }
}
