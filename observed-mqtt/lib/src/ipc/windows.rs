//! A named pipe that only this user can open.
//!
//! Pipe names are shared by the whole machine, so the name carries the user's
//! SID and a digest of the runtime directory. Any user may take a free name,
//! which is why a client checks who owns the pipe it opened.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions};
use windows::Win32::Foundation::{CloseHandle, ERROR_PIPE_BUSY, HANDLE};
use windows::Win32::Storage::FileSystem::READ_CONTROL;
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, ResetEvent, SYNCHRONIZATION_ACCESS_RIGHTS,
    SetEvent, WaitForSingleObject,
};
use windows::core::PCWSTR;

use super::no_daemon;
use crate::error::{Error, PathProblem};
use crate::private_dir::{Descriptor, current_user, owner_of};

pub type ClientStream = NamedPipeClient;
pub type ServerStream = NamedPipeServer;

/// Accepts clients. The name disappears when the listener and every accepted
/// connection are dropped.
pub struct Listener {
    name: OsString,
    descriptor: Descriptor,
    /// The instance that the next client gets. There must always be one, or a
    /// client would be told that no daemon exists.
    next: NamedPipeServer,
    runtime_dir: PathBuf,
}

impl Listener {
    pub(super) fn bind(runtime_dir: &Path) -> Result<Self, Error> {
        let user = current_user()?;
        let name = pipe_name(runtime_dir, &user)?;
        let unusable = |_: io::Error| Error::path(runtime_dir, PathProblem::Unusable);
        let descriptor = Descriptor::only(&user).map_err(unusable)?;
        // The caller holds the lock on the directory, so a name that is taken
        // was taken by a stranger.
        let next = instance(&name, &descriptor, true)
            .map_err(|_| Error::path(runtime_dir, PathProblem::ForeignOwner))?;
        Ok(Self { name, descriptor, next, runtime_dir: runtime_dir.to_path_buf() })
    }

    /// Wait for the next client. Safe to cancel. Windows has already refused
    /// other users and other machines.
    ///
    /// ## Errors
    ///
    /// `mqtt.path.unsafe` when Windows is out of resources. The listener stays
    /// usable.
    pub async fn accept(&mut self) -> Result<ServerStream, Error> {
        let unusable = |_: io::Error| Error::path(&self.runtime_dir, PathProblem::Unusable);
        let connected = self.next.connect().await;
        // A client that already left also needs a fresh instance.
        let next = instance(&self.name, &self.descriptor, false).map_err(unusable)?;
        let stream = std::mem::replace(&mut self.next, next);
        connected.map(|()| stream).map_err(unusable)
    }
}

impl Drop for Listener {
    /// A client may have connected without having been accepted yet. Tokio
    /// notices that only after the instance is dropped, and then keeps it open
    /// to read from it: the client would wait forever, and the name stay taken.
    fn drop(&mut self) {
        let _ = self.next.disconnect();
    }
}

/// `first` claims the name, and fails if it exists.
fn instance(name: &OsString, descriptor: &Descriptor, first: bool) -> io::Result<NamedPipeServer> {
    let mut attributes = descriptor.attributes();
    let mut options = ServerOptions::new();
    options.first_pipe_instance(first).reject_remote_clients(true);
    // SAFETY: `attributes` and the descriptor it points to outlive the call.
    unsafe { options.create_with_security_attributes_raw(name, (&raw mut attributes).cast()) }
}

/// Every spelling of one directory gives the same name.
fn pipe_name(runtime_dir: &Path, user: &str) -> Result<OsString, Error> {
    Ok(format!(r"\\.\pipe\rusty-biscuit-mqtt-{}", place(runtime_dir, user)?).into())
}

/// Names a runtime directory of a user where the whole machine shares names.
fn place(runtime_dir: &Path, user: &str) -> Result<String, Error> {
    let canonical = runtime_dir
        .canonicalize()
        .map_err(|_| Error::path(runtime_dir, PathProblem::Unusable))?;
    let bytes: Vec<u8> = canonical.as_os_str().encode_wide().flat_map(u16::to_le_bytes).collect();
    let digest = biscuit_hash::blake3_hash_bytes(&bytes);
    let digest: String = digest[..16].iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("{user}-{digest}"))
}

/// How the background service is asked to stop. Unlike a program in a console,
/// it cannot be sent Ctrl-C, and the task scheduler can only kill it.
///
/// It is an event that only this user can use, with a name made like that of the
/// pipe.
pub struct StopSignal(HANDLE);

// SAFETY: a handle to an event can be used from every thread.
unsafe impl Send for StopSignal {}

impl StopSignal {
    /// Be ready to be asked. Call this only while holding the
    /// [claim](super::Claim) on the runtime directory.
    pub fn listen(runtime_dir: &Path) -> Result<Self, Error> {
        let user = current_user()?;
        let name = Self::name(runtime_dir, &user)?;
        let unusable = || Error::path(runtime_dir, PathProblem::Unusable);
        let descriptor = Descriptor::only(&user).map_err(|_| unusable())?;
        let attributes = descriptor.attributes();
        // SAFETY: the name ends with a NUL, and it and the attributes outlive
        // the call.
        let event = unsafe { CreateEventW(Some(&raw const attributes), true, false, PCWSTR(name.as_ptr())) };
        // An event that exists is opened. This user's own programs may hold one.
        let signal = Self(event.map_err(|_| Error::path(runtime_dir, PathProblem::ForeignOwner))?);
        signal.verify(runtime_dir, &user)?;
        // SAFETY: the handle is open.
        unsafe { ResetEvent(signal.0) }.map_err(|_| unusable())?;
        Ok(signal)
    }

    /// Block this thread until someone asks.
    pub fn wait(&self) {
        // SAFETY: the handle stays open for as long as `self` is borrowed.
        unsafe { WaitForSingleObject(self.0, INFINITE) };
    }

    /// Ask the daemon of this runtime directory to stop.
    ///
    /// ## Errors
    ///
    /// `mqtt.daemon.unavailable` when none listens for that.
    pub fn send(runtime_dir: &Path) -> Result<(), Error> {
        let user = current_user()?;
        let name = Self::name(runtime_dir, &user)?;
        let access = EVENT_MODIFY_STATE | SYNCHRONIZATION_ACCESS_RIGHTS(READ_CONTROL.0);
        // SAFETY: the name ends with a NUL and outlives the call.
        let event = unsafe { OpenEventW(access, false, PCWSTR(name.as_ptr())) };
        let signal = Self(event.map_err(|_| no_daemon(runtime_dir))?);
        signal.verify(runtime_dir, &user)?;
        // SAFETY: the handle is open.
        unsafe { SetEvent(signal.0) }.map_err(|_| Error::path(runtime_dir, PathProblem::Unusable))
    }

    /// Every user may take a free name.
    fn verify(&self, runtime_dir: &Path, user: &str) -> Result<(), Error> {
        if owner_of(self.0).as_deref() == Some(user) {
            Ok(())
        } else {
            Err(Error::path(runtime_dir, PathProblem::ForeignOwner))
        }
    }

    fn name(runtime_dir: &Path, user: &str) -> Result<Vec<u16>, Error> {
        let name = format!(r"Global\rusty-biscuit-mqtt-stop-{}", place(runtime_dir, user)?);
        Ok(name.encode_utf16().chain(Some(0)).collect())
    }
}

impl Drop for StopSignal {
    fn drop(&mut self) {
        // SAFETY: this is the only owner of the handle.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Waits for as long as every instance is taken; the caller sets the limit.
pub(super) async fn connect(runtime_dir: &Path) -> Result<ClientStream, Error> {
    let user = current_user()?;
    let name = pipe_name(runtime_dir, &user)?;
    let pipe = loop {
        match ClientOptions::new().open(&name) {
            Ok(pipe) => break pipe,
            Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY.0.cast_signed()) => {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(no_daemon(runtime_dir)),
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(Error::path(runtime_dir, PathProblem::ForeignOwner));
            }
            Err(_) => return Err(Error::path(runtime_dir, PathProblem::Unusable)),
        }
    };
    if owner_of(HANDLE(pipe.as_raw_handle())).as_ref() == Some(&user) {
        Ok(pipe)
    } else {
        Err(Error::path(runtime_dir, PathProblem::ForeignOwner))
    }
}

/// Hang up at once, dropping whatever the client has not read yet. Closing the
/// pipe alone would keep those bytes in memory for as long as the client likes.
pub fn discard(stream: ServerStream) {
    let _ = stream.disconnect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[tokio::test]
    async fn a_pipe_is_named_after_the_directory_and_belongs_to_its_user() {
        let directory = tempfile::tempdir().unwrap();
        let run = directory.path().join("Run");
        crate::private_dir::ensure(&run).unwrap();
        let user = current_user().unwrap();
        let name = pipe_name(&run, &user).unwrap();
        assert_eq!(pipe_name(&directory.path().join("rUN"), &user).unwrap(), name);
        assert_ne!(pipe_name(directory.path(), &user).unwrap(), name);

        let mut listener = Listener::bind(&run).unwrap();
        let (client, server) = tokio::join!(connect(&run), listener.accept());
        assert_eq!(owner_of(HANDLE(client.unwrap().as_raw_handle())), Some(user));
        server.unwrap();

        // The first instance of a name is exclusive, whoever holds it.
        let refused = Listener::bind(&run).err().unwrap();
        assert_eq!(refused.code(), ErrorCode::PathUnsafe);
    }

    #[test]
    fn the_stop_signal_reaches_the_daemon_of_its_directory_only() {
        let directory = tempfile::tempdir().unwrap();
        let [run, other] = ["run", "other"].map(|name| directory.path().join(name));
        for place in [&run, &other] {
            crate::private_dir::ensure(place).unwrap();
        }
        assert_eq!(StopSignal::send(&run).unwrap_err().code(), ErrorCode::DaemonUnavailable);
        let signal = StopSignal::listen(&run).unwrap();
        let bystander = StopSignal::listen(&other).unwrap();
        StopSignal::send(&run).unwrap();
        signal.wait();
        // SAFETY: the handle is open.
        let waited = unsafe { WaitForSingleObject(bystander.0, 0) };
        assert_eq!(waited, windows::Win32::Foundation::WAIT_TIMEOUT);
        // What an earlier daemon was asked does not stop the next one.
        let next = StopSignal::listen(&run).unwrap();
        // SAFETY: the handle is open.
        assert_eq!(unsafe { WaitForSingleObject(next.0, 0) }, windows::Win32::Foundation::WAIT_TIMEOUT);
    }

    #[tokio::test]
    async fn a_client_that_was_not_accepted_is_hung_up_on() {
        let directory = tempfile::tempdir().unwrap();
        let run = directory.path().join("run");
        crate::private_dir::ensure(&run).unwrap();
        let mut listener = Listener::bind(&run).unwrap();
        // Waiting has begun, but nothing looks at the outcome any more.
        let waiting = tokio::time::timeout(Duration::ZERO, listener.accept()).await;
        assert!(waiting.is_err());
        let mut client = connect(&run).await.unwrap();
        drop(listener);
        let limit = Duration::from_secs(4);
        let read = tokio::time::timeout(limit, crate::ipc::read_frame(&mut client)).await;
        assert_eq!(read, Ok(Err(crate::ipc::ReadError::Closed)));
        drop(client);
        let gone = tokio::time::timeout(limit, connect(&run)).await.unwrap().err().unwrap();
        assert_eq!(gone.code(), ErrorCode::DaemonUnavailable);
    }

    /// Another machine reaches a pipe through its network name, and so does
    /// this one, which is how remote clients can be tested on one host.
    #[tokio::test]
    async fn a_remote_client_is_refused() {
        let directory = tempfile::tempdir().unwrap();
        let run = directory.path().join("run");
        crate::private_dir::ensure(&run).unwrap();
        let _listener = Listener::bind(&run).unwrap();
        let name = pipe_name(&run, &current_user().unwrap()).unwrap();
        let local = name.to_str().unwrap();
        let host = std::env::var("COMPUTERNAME").unwrap();
        let remote = local.replacen(r"\\.\", &format!(r"\\{host}\"), 1);
        assert!(ClientOptions::new().open(&remote).is_err(), "{remote} was opened");
        ClientOptions::new().open(local).unwrap();
    }
}
