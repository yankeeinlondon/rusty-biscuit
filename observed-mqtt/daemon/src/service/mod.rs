//! `mqttd service`: having the operating system run `mqttd` for one user.
//!
//! Each system has a [`Manager`]: systemd, launchd, or the Windows task
//! scheduler. [`Services`] decides what to do with it. The rules are the same
//! everywhere: one service per user, for one configuration, that this program
//! recognizes as its own work before it touches it, and never a second daemon
//! beside one that already runs.

mod command;
pub mod launchd;
#[cfg(windows)]
mod scheduler;
pub mod systemd;
pub mod task;

use std::path::{Path, PathBuf};
use std::time::Duration;

use observed_mqtt::config_edit::binding_of;
use observed_mqtt::ipc::{Claim, Endpoint};
use observed_mqtt::locations::{self, DefaultDirs};
use observed_mqtt::model::ConfigBinding;
use observed_mqtt::service::{ServiceAction, ServiceReport, ServiceState};
use observed_mqtt::wire::ConfigIdentityQuery;
use observed_mqtt::{Client, Config, Error, ErrorCode, ErrorDetail, ServiceProblem};
use serde::{Deserialize, Serialize};
use tokio::time::{Instant, sleep, timeout_at};

/// What the service runs. Everything else about it is the same for everyone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    /// The program to start.
    pub program: PathBuf,
    pub config: PathBuf,
    /// The directories for a configuration that names none, as they were for
    /// the user who installed the service.
    pub data_dir: PathBuf,
    pub runtime_dir: PathBuf,
}

impl Definition {
    /// This program with the configuration at `config`, or with the one in the
    /// standard place.
    pub fn of_this_program(config: Option<PathBuf>) -> Result<Self, Error> {
        let missing = || Error::service(ServiceProblem::ProgramMissing);
        let mut program = std::env::current_exe().map_err(|_| missing())?;
        // The task scheduler would open a console window for `mqttd` itself.
        if cfg!(windows) {
            program.set_file_name("mqttd-service.exe");
        }
        if !program.is_file() {
            return Err(missing());
        }
        let config = config.or_else(locations::config_file).ok_or_else(crate::config::unnamed)?;
        let config = std::path::absolute(config).map_err(|_| Error::service(ServiceProblem::InvalidPath))?;
        let DefaultDirs { data_dir: Some(data_dir), runtime_dir: Some(runtime_dir) } = DefaultDirs::standard()
        else {
            return Err(Error::service(ServiceProblem::Unavailable));
        };
        let definition = Self { program, config, data_dir, runtime_dir };
        if definition.is_expressible() { Ok(definition) } else { Err(Error::service(ServiceProblem::InvalidPath)) }
    }

    /// Whether every service manager can be given these paths.
    fn is_expressible(&self) -> bool {
        let paths = [&self.program, &self.config, &self.data_dir, &self.runtime_dir];
        paths.iter().all(|path| {
            path.is_absolute() && path.to_str().is_some_and(|path| !path.contains(char::is_control))
        })
    }

    /// Where the service runs. Relative paths in the configuration do not
    /// depend on it.
    fn directory(&self) -> &Path {
        self.config.parent().unwrap_or(&self.config)
    }

    /// The arguments of the program. The paths are valid UTF-8.
    pub fn arguments(&self, log_level: &str) -> Vec<String> {
        let text = |path: &Path| path.to_string_lossy().into_owned();
        [
            "run", "--managed", "--log-level", log_level,
            "--config", &text(&self.config),
            "--default-data-dir", &text(&self.data_dir),
            "--default-runtime-dir", &text(&self.runtime_dir),
        ]
        .map(String::from)
        .to_vec()
    }

    fn defaults(&self) -> DefaultDirs {
        DefaultDirs { data_dir: Some(self.data_dir.clone()), runtime_dir: Some(self.runtime_dir.clone()) }
    }

    /// Where the daemon answers. A file that has become unusable since the
    /// daemon started cannot say, and then most likely never named a place.
    fn current_runtime_dir(&self) -> PathBuf {
        let config = Config::load_with(&self.config, &self.defaults());
        config.map_or_else(|_| self.runtime_dir.clone(), |config| config.runtime_dir)
    }
}

/// What a service manager knows about the service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// There is no service manager for this user.
    Unavailable,
    Absent,
    /// The name is taken by something that differs from what [`Manager::register`]
    /// makes.
    Foreign,
    Installed {
        definition: Definition,
        /// Also while it starts, stops, or waits to be started again.
        running: bool,
    },
}

/// The part of an operating system that runs services for a user.
///
/// Errors are `mqtt.service.failed`. They name the command that failed, and
/// never repeat what it printed.
#[allow(async_fn_in_trait)] // Nothing sends these futures to another thread.
pub trait Manager {
    async fn find(&self) -> Result<Found, Error>;

    /// Have the service start at every login, in place of an earlier definition
    /// of ours. On failure everything is as it was. Does not start it.
    async fn register(&self, definition: &Definition) -> Result<(), Error>;

    async fn start(&self) -> Result<(), Error>;

    /// Ask the service to stop until the next login. It can still be running
    /// when this returns. `runtime_dir` is where the daemon answers.
    async fn stop(&self, runtime_dir: &Path) -> Result<(), Error>;

    /// Undo [`register`](Self::register) for a stopped service.
    async fn remove(&self) -> Result<(), Error>;

    /// How a person reads the log of the service.
    fn log_advice(&self) -> String;

    /// When the service starts by itself.
    fn start_advice(&self) -> &str;
}

/// How long to wait for what.
#[derive(Debug, Clone, Copy)]
pub struct Patience {
    /// For another program to finish changing the service.
    pub turn: Duration,
    /// For the daemon to answer after its start.
    pub start: Duration,
    /// For the daemon to stop.
    pub stop: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            turn: Duration::from_secs(5),
            start: Duration::from_secs(10),
            stop: Duration::from_secs(30),
        }
    }
}

const POLL: Duration = Duration::from_millis(100);

/// The background service of this user.
pub struct Services<M> {
    pub manager: M,
    /// Whoever holds the lock in this directory may change the service.
    pub lock_dir: PathBuf,
    pub patience: Patience,
}

impl<M: Manager> Services<M> {
    /// Carry out `action`. Only [`ServiceAction::Install`] needs `wanted`; the
    /// others use what is installed. Asking for what is already so succeeds.
    pub async fn act(
        &self,
        action: ServiceAction,
        wanted: Option<&Definition>,
    ) -> Result<ServiceReport, Error> {
        // Without a manager there is nothing to lock, nor a reason to create
        // the directory for it.
        if action != ServiceAction::Status {
            if self.manager.find().await? == Found::Unavailable {
                return Err(unavailable());
            }
            let _turn = self.take_turn().await?;
            match (action, wanted) {
                (ServiceAction::Install, Some(wanted)) => self.install(wanted).await?,
                (ServiceAction::Install, None) => return Err(crate::config::unnamed()),
                (ServiceAction::Start, _) => self.start().await?,
                (ServiceAction::Stop, _) => {
                    self.stop().await?;
                }
                (ServiceAction::Uninstall, _) => {
                    if self.stop().await? {
                        self.manager.remove().await?;
                    }
                }
                (ServiceAction::Status, _) => {}
            }
        }
        self.report().await
    }

    async fn report(&self) -> Result<ServiceReport, Error> {
        let bare = |state| ServiceReport { state, config: None, hint: None };
        Ok(match self.manager.find().await? {
            Found::Unavailable => {
                let hint = Some(format!("You can {}.", OTHERWISE));
                ServiceReport { hint, ..bare(ServiceState::Unavailable) }
            }
            Found::Absent => bare(ServiceState::Absent),
            Found::Foreign => return Err(Error::service(ServiceProblem::Foreign)),
            Found::Installed { definition, running } => ServiceReport {
                state: if running { ServiceState::Running } else { ServiceState::Stopped },
                config: Some(definition.config),
                hint: Some(format!("{} {}.", self.manager.start_advice(), self.manager.log_advice())),
            },
        })
    }

    async fn take_turn(&self) -> Result<Claim, Error> {
        let place = Endpoint::new(&self.lock_dir)?;
        let deadline = Instant::now() + self.patience.turn;
        loop {
            match place.claim() {
                Err(error) if error.code() == ErrorCode::EndpointOwned => {
                    if Instant::now() >= deadline {
                        return Err(Error::service(ServiceProblem::Busy));
                    }
                }
                claimed => return claimed,
            }
            sleep(POLL).await;
        }
    }

    async fn install(&self, wanted: &Definition) -> Result<(), Error> {
        let daemon = Daemon::of(wanted)?;
        let installed = match self.manager.find().await? {
            Found::Unavailable => return Err(unavailable()),
            Found::Foreign => return Err(Error::service(ServiceProblem::Foreign)),
            Found::Absent => None,
            Found::Installed { definition, running } => {
                if binding_of(&definition.config)? != daemon.binding {
                    return Err(Error::service(ServiceProblem::OtherConfig));
                }
                Some((definition, running))
            }
        };
        let running = match installed {
            Some((definition, running)) if definition == *wanted => running,
            // The program or a directory has another place now.
            Some((definition, running)) => {
                if running {
                    self.stop_and_wait(&definition).await?;
                }
                let registered = match daemon.refuse_another().await {
                    Ok(()) => self.manager.register(wanted).await,
                    refused => refused,
                };
                if registered.is_err() && running {
                    // The earlier definition is still there.
                    let _ = self.manager.start().await;
                }
                registered?;
                false
            }
            None => {
                daemon.refuse_another().await?;
                self.manager.register(wanted).await?;
                false
            }
        };
        self.start_and_wait(&daemon, running).await
    }

    async fn start(&self) -> Result<(), Error> {
        match self.manager.find().await? {
            Found::Unavailable => Err(unavailable()),
            Found::Foreign => Err(Error::service(ServiceProblem::Foreign)),
            Found::Absent => {
                Err(Error::service_with(ServiceProblem::NotInstalled, "`mqttd service install` does that"))
            }
            Found::Installed { definition, running } => {
                self.start_and_wait(&Daemon::of(&definition)?, running).await
            }
        }
    }

    /// Whether there is a service.
    async fn stop(&self) -> Result<bool, Error> {
        match self.manager.find().await? {
            Found::Unavailable => Err(unavailable()),
            Found::Foreign => Err(Error::service(ServiceProblem::Foreign)),
            Found::Absent => Ok(false),
            Found::Installed { definition, running } => {
                if running {
                    self.stop_and_wait(&definition).await?;
                }
                Ok(true)
            }
        }
    }

    async fn stop_and_wait(&self, definition: &Definition) -> Result<(), Error> {
        let deadline = Instant::now() + self.patience.stop;
        loop {
            // Again each time: a daemon that is only just starting may have
            // missed it.
            self.manager.stop(&definition.current_runtime_dir()).await?;
            if !matches!(self.manager.find().await?, Found::Installed { running: true, .. }) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(Error::service_with(ServiceProblem::StillRunning, &self.manager.log_advice()));
            }
            sleep(POLL).await;
        }
    }

    /// Wait until the daemon answers. Whether its brokers do is another matter.
    async fn start_and_wait(&self, daemon: &Daemon, running: bool) -> Result<(), Error> {
        if !running {
            daemon.refuse_another().await?;
            self.manager.start().await?;
        }
        let deadline = Instant::now() + self.patience.start;
        loop {
            let identity = daemon.client.config_identity(&ConfigIdentityQuery {});
            if let Ok(Ok(identity)) = timeout_at(deadline, identity).await {
                let identity = identity.data;
                let ours = identity.managed && identity.binding == daemon.binding;
                return if ours { Ok(()) } else { Err(Error::service(ServiceProblem::AlreadyRunning)) };
            }
            // The definition stays, so that the user can repair the cause and
            // start the service again.
            if Instant::now() >= deadline {
                return Err(Error::service_with(ServiceProblem::NoAnswer, &self.manager.log_advice()));
            }
            sleep(POLL).await;
        }
    }
}

const OTHERWISE: &str = "run `mqttd run --config FILE` yourself, or have something else keep it running";

fn unavailable() -> Error {
    Error::service_with(ServiceProblem::Unavailable, OTHERWISE)
}

/// The daemon that a definition stands for.
struct Daemon {
    client: Client,
    binding: ConfigBinding,
}

impl Daemon {
    /// ## Errors
    ///
    /// `mqtt.config.invalid` when the daemon could not start with this
    /// configuration.
    fn of(definition: &Definition) -> Result<Self, Error> {
        let config = Config::load_with(&definition.config, &definition.defaults())?;
        config.check_files()?;
        let client = Client::new(Endpoint::new(&config.runtime_dir)?);
        Ok(Self { client, binding: binding_of(&definition.config)? })
    }

    /// Fail if any daemon serves the runtime directory, whatever its
    /// configuration: the new one could not.
    async fn refuse_another(&self) -> Result<(), Error> {
        match self.client.live().await {
            Err(error) if matches!(error.detail(), Some(ErrorDetail::NotRunning { .. })) => Ok(()),
            Err(error) if error.code() == ErrorCode::PathUnsafe => Err(error),
            _ => Err(Error::service(ServiceProblem::AlreadyRunning)),
        }
    }
}

/// The service manager of this system.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn native() -> Result<systemd::Systemd, Error> {
    systemd::Systemd::of_this_user()
}

#[cfg(target_os = "macos")]
pub fn native() -> Result<launchd::Launchd, Error> {
    launchd::Launchd::of_this_user()
}

#[cfg(windows)]
pub fn native() -> Result<scheduler::Scheduler, Error> {
    scheduler::Scheduler::of_this_user()
}

/// Replace `file` in one step. A link in its place is replaced, not followed.
#[cfg_attr(windows, allow(dead_code))]
fn write(file: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let directory = file.parent().unwrap_or(file);
    std::fs::create_dir_all(directory)?;
    // Not a name that a service manager would read.
    let temporary = directory.join(format!(".observed-mqtt-{}.tmp", uuid::Uuid::new_v4().simple()));
    let written = std::fs::File::create_new(&temporary).and_then(|mut new| {
        new.write_all(contents)?;
        new.sync_all()
    });
    let placed = written.and_then(|()| std::fs::rename(&temporary, file));
    if placed.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    placed
}

/// What is in the place of a definition file.
enum Contents {
    Nothing,
    /// Not a regular file of a plausible size.
    Unusable,
    Bytes(Vec<u8>),
}

fn read(file: &Path) -> Contents {
    const MAX: u64 = 256 * 1024;
    match std::fs::symlink_metadata(file) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Contents::Nothing,
        Ok(found) if found.is_file() && found.len() <= MAX => {
            std::fs::read(file).map_or(Contents::Unusable, Contents::Bytes)
        }
        _ => Contents::Unusable,
    }
}

/// Put back what was there before a registration that failed.
fn restore(file: &Path, before: &Contents) {
    let _ = match before {
        Contents::Bytes(bytes) => write(file, bytes),
        Contents::Nothing | Contents::Unusable => std::fs::remove_file(file),
    };
}

/// Have everything that this process prints on standard error go to `file`.
#[cfg(windows)]
pub(crate) fn log_to_file(file: &Path) -> std::io::Result<()> {
    use std::os::windows::io::IntoRawHandle as _;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Console::{STD_ERROR_HANDLE, SetStdHandle};
    /// A log that has grown to this size starts over with the next start.
    const MAX_BYTES: u64 = 1024 * 1024;
    if let Some(directory) = file.parent() {
        std::fs::create_dir_all(directory)?;
    }
    let is_full = std::fs::metadata(file).is_ok_and(|found| found.len() > MAX_BYTES);
    let mut options = std::fs::OpenOptions::new();
    let log = if is_full { options.write(true).truncate(true) } else { options.append(true).create(true) };
    let log = log.open(file)?;
    // SAFETY: the handle is valid, and nobody closes it before the process ends.
    unsafe { SetStdHandle(STD_ERROR_HANDLE, HANDLE(log.into_raw_handle())) }.map_err(std::io::Error::other)
}
