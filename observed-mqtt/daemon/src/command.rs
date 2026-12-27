//! The command line of `mqttd`.

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum, ValueHint};
use observed_mqtt::config::PasswordWarnings;
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::locations::{self, DefaultDirs};
use observed_mqtt::service::{ServiceAction, ServiceReport, ServiceState};
use observed_mqtt::time::QueryDuration;
use observed_mqtt::wire::Envelope;
use observed_mqtt::{Client, Error, ErrorCode, ServiceProblem, Violation};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;

use crate::service::{self, Definition, Manager, Patience, Services};
use crate::{config, health, lifecycle, probe, reload};

/// Collect MQTT history from configured brokers
#[derive(Parser)]
#[command(name = "mqttd", bin_name = "mqttd", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validate a configuration without connecting or creating anything
    ///
    /// Reads the file and every password, certificate, and key file it names.
    /// Also counts password files that other users can read, and those that
    /// setup made and nothing uses.
    Check {
        /// The TOML configuration file
        ///
        /// Defaults to ~/.config/observed-mqtt/config.toml, or on Windows to
        /// %APPDATA%\observed-mqtt\config.toml.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        config: Option<PathBuf>,
    },
    /// Collect in the foreground until stopped by SIGTERM or Ctrl-C
    ///
    /// Starts whether or not the brokers can be reached. Exits with 1 when it
    /// cannot start, and when it stops without having saved everything.
    Run {
        /// The TOML configuration file
        ///
        /// Defaults to ~/.config/observed-mqtt/config.toml, or on Windows to
        /// %APPDATA%\observed-mqtt\config.toml.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        config: Option<PathBuf>,
        /// How long a stop may take before the rest is abandoned
        #[arg(long, value_name = "DURATION", default_value = "20s", value_parser = stop_timeout)]
        stop_timeout: Duration,
        /// What to log. Topics and payloads are never logged
        #[arg(long, value_name = "LEVEL", value_enum, default_value_t = LogLevel::Info)]
        log_level: LogLevel,
        #[command(flatten)]
        service: AsService,
    },
    /// Report whether a running mqttd is ready
    ///
    /// Ready means that at least one broker is enabled, that every enabled one
    /// accepted every subscription, and that the archive can be written. Exits
    /// with 1 when it is not.
    Health {
        /// The `runtime_dir` of the daemon's configuration
        ///
        /// Defaults to ~/.local/share/observed-mqtt/run, or on Windows to
        /// %LOCALAPPDATA%\observed-mqtt\run.
        #[arg(long, value_name = "DIR", env = "MQTT_RUNTIME_DIR", value_hint = ValueHint::DirPath)]
        runtime_dir: Option<PathBuf>,
        /// Only check that the process answers
        #[arg(long)]
        live: bool,
    },
    /// Have a running mqttd put its edited configuration into effect
    ///
    /// The daemon reads its own file again. Only the brokers that differ are
    /// reconnected. Exits with 1, and leaves everything as it was, when the file
    /// is not valid or when it changes `data_dir`, `runtime_dir`, `storage`, or
    /// `limits`, which take a restart.
    Reload {
        /// The `runtime_dir` that the daemon was started with
        ///
        /// Defaults to ~/.local/share/observed-mqtt/run, or on Windows to
        /// %LOCALAPPDATA%\observed-mqtt\run.
        #[arg(long, value_name = "DIR", env = "MQTT_RUNTIME_DIR", value_hint = ValueHint::DirPath)]
        runtime_dir: Option<PathBuf>,
    },
    /// Have the operating system run mqttd in the background for you
    ///
    /// Uses systemd on Linux, a launch agent on macOS, and a scheduled task on
    /// Windows, always for your user only and without administrator rights.
    /// Repeating a command that has nothing left to do succeeds.
    Service {
        #[command(subcommand)]
        action: ServiceCommand,
        /// Print the outcome for a program
        #[arg(long, global = true, hide = true)]
        json: bool,
    },
    /// Try out one broker for the program that asks. See `observed_mqtt::probe`
    #[command(hide = true)]
    Probe {
        /// Print the version of the protocol and read nothing
        #[arg(long)]
        version: bool,
    },
}

#[derive(Subcommand)]
enum ServiceCommand {
    /// Start mqttd now and whenever you log in
    ///
    /// Waits up to 10 seconds until the daemon answers. Whether its brokers can be
    /// reached does not matter. Install again after moving or updating mqttd.
    Install {
        /// The TOML configuration file
        ///
        /// Defaults to ~/.config/observed-mqtt/config.toml, or on Windows to
        /// %APPDATA%\observed-mqtt\config.toml.
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        config: Option<PathBuf>,
    },
    /// Stop mqttd and no longer start it. Keeps the configuration and history
    Uninstall,
    /// Start the installed service
    Start,
    /// Stop the service until you log in again or start it
    Stop,
    /// Show whether the service is installed and running
    Status,
}

/// What the definition of a service passes along.
#[derive(clap::Args)]
struct AsService {
    #[arg(long, hide = true)]
    managed: bool,
    /// In place of the standard directory, which depends on variables that a
    /// service manager does not set.
    #[arg(long, hide = true, value_parser = absolute)]
    default_data_dir: Option<PathBuf>,
    #[arg(long, hide = true, value_parser = absolute)]
    default_runtime_dir: Option<PathBuf>,
}

impl AsService {
    fn defaults(&self) -> DefaultDirs {
        DefaultDirs {
            data_dir: self.default_data_dir.clone().or_else(locations::data_dir),
            runtime_dir: self.default_runtime_dir.clone().or_else(locations::runtime_dir),
        }
    }
}

fn absolute(text: &str) -> Result<PathBuf, Violation> {
    let path = PathBuf::from(text);
    if path.is_absolute() { Ok(path) } else { Err(Violation::NeedsAbsolutePath) }
}

/// From `1s` to `1h`.
fn stop_timeout(text: &str) -> Result<Duration, Violation> {
    match text.parse::<QueryDuration>()?.as_secs() {
        seconds @ 1..=3600 => Ok(Duration::from_secs(seconds.unsigned_abs())),
        _ => Err(Violation::OutOfRange { min: 1, max: 3600 }),
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum LogLevel {
    Off,
    Error,
    Warn,
    Info,
    Debug,
}

impl From<LogLevel> for LevelFilter {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Off => Self::OFF,
            LogLevel::Error => Self::ERROR,
            LogLevel::Warn => Self::WARN,
            LogLevel::Info => Self::INFO,
            LogLevel::Debug => Self::DEBUG,
        }
    }
}

/// Run `mqttd` with the arguments of this process.
#[must_use]
pub fn main() -> ExitCode {
    main_managing_with(service::native)
}

/// Like [`main`], for a program that Windows starts without a console. What
/// would appear there goes to a file.
#[cfg(windows)]
pub fn main_without_console() -> ExitCode {
    let cli = Cli::parse();
    if let Command::Run { service: AsService { default_data_dir: Some(data), .. }, .. } = &cli.command {
        // Collecting matters more than its log.
        let _ = service::log_to_file(&data.with_file_name("service.log"));
    }
    run(cli, service::native)
}

/// Like [`main`], with another service manager than that of this system. Tests
/// use it, because they must leave the services of whoever runs them alone.
#[must_use]
pub fn main_managing_with<M: Manager>(manager: impl FnOnce() -> Result<M, Error>) -> ExitCode {
    run(Cli::parse(), manager)
}

fn run<M: Manager>(cli: Cli, manager: impl FnOnce() -> Result<M, Error>) -> ExitCode {
    let command = cli.command;
    let runtime = match tokio::runtime::Runtime::new() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("mqttd: cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = runtime.block_on(async {
        match command {
            Command::Check { config } => {
                config::load(config, &DefaultDirs::standard()).map(|config| {
                    eprintln!("mqttd: configuration is valid ({} profiles)", config.profiles.len());
                    warn_about_passwords(config.password_warnings());
                    true
                })
            }
            Command::Run { config, stop_timeout, log_level, service } => {
                start_logging(log_level.into());
                let config = config::load(config, &service.defaults())?;
                lifecycle::run(config, stop_timeout, service.managed).await
            }
            Command::Health { runtime_dir, live } => health::check(runtime_dir, live).await,
            Command::Reload { runtime_dir } => reload::reload(runtime_dir).await,
            Command::Service { action, json } => manage(action, json, manager).await,
            Command::Probe { version: true } => probe::version(),
            Command::Probe { version: false } => probe::probe().await,
        }
    });
    // Do not wait for file system calls that are stuck on a dead disk.
    runtime.shutdown_background();
    match outcome {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("mqttd: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn manage<M: Manager>(
    command: ServiceCommand,
    json: bool,
    manager: impl FnOnce() -> Result<M, Error>,
) -> Outcome {
    let action = match &command {
        ServiceCommand::Install { .. } => ServiceAction::Install,
        ServiceCommand::Uninstall => ServiceAction::Uninstall,
        ServiceCommand::Start => ServiceAction::Start,
        ServiceCommand::Stop => ServiceAction::Stop,
        ServiceCommand::Status => ServiceAction::Status,
    };
    let work = async {
        let wanted = match command {
            ServiceCommand::Install { config } => Some(Definition::of_this_program(config)?),
            _ => None,
        };
        let lock_dir = locations::service_dir().ok_or_else(|| Error::service(ServiceProblem::Unavailable))?;
        let services = Services { manager: manager()?, lock_dir, patience: Patience::default() };
        services.act(action, wanted.as_ref()).await
    };
    let outcome = work.await;
    if json {
        let reply = Envelope { request_id: uuid::Uuid::new_v4(), outcome, warnings: Vec::new() };
        return probe::answer(&reply.encode()?);
    }
    describe(&outcome?);
    Ok(true)
}

fn describe(report: &ServiceReport) {
    let state = match report.state {
        ServiceState::Unavailable => "this system has no service manager for your user",
        ServiceState::Absent => "the service is not installed",
        ServiceState::Stopped => "the service is installed, but not running",
        ServiceState::Running => "the service is running",
    };
    eprintln!("mqttd: {state}");
    if let Some(config) = &report.config {
        eprintln!("  configuration: {}", config.display());
    }
    if let Some(hint) = &report.hint {
        eprintln!("  {hint}");
    }
}

/// A client for the daemon that serves this directory, or the standard one.
pub(crate) fn client(runtime_dir: Option<PathBuf>) -> Result<Client, Error> {
    let runtime_dir = runtime_dir.or_else(locations::runtime_dir).ok_or_else(|| {
        Error::new(ErrorCode::DaemonUnavailable, "name the runtime directory with --runtime-dir")
    })?;
    Ok(Client::new(Endpoint::new(&runtime_dir)?))
}

/// Say how many files, and never which: a path can end up in a public log.
fn warn_about_passwords(found: PasswordWarnings) {
    let files = |count| if count == 1 { "1 password file".into() } else { format!("{count} password files") };
    if found.shared > 0 {
        eprintln!("mqttd: warning: {} can be read by other users", files(found.shared));
    }
    if found.unused > 0 {
        let verb = if found.unused == 1 { "is" } else { "are" };
        let files = files(found.unused);
        eprintln!("mqttd: warning: {files} in the secrets directory {verb} not used by this configuration");
    }
}

/// Log only what this program and its library say, both of whose names begin
/// alike. The MQTT clients and the database driver can put payloads and SQL in
/// their messages.
fn start_logging(level: LevelFilter) {
    let filter = Targets::new().with_target("observed_mqtt", level);
    let lines = tracing_subscriber::fmt::layer().with_ansi(false).with_writer(io::stderr);
    // Installed without `init`, which would also collect the `log` crate's
    // messages wherever another package enables that.
    let subscriber = tracing_subscriber::registry().with(filter).with(lines);
    tracing::subscriber::set_global_default(subscriber).expect("logging starts once");
}

pub(crate) type Outcome = Result<bool, Error>;

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
    }

    /// As `Helper::service` of the library writes it.
    #[test]
    fn another_program_can_name_the_configuration_after_the_switch() {
        let cli = Cli::parse_from(["mqttd", "service", "install", "--json", "--config", "a b.toml"]);
        let Command::Service { action: ServiceCommand::Install { config }, json: true } = cli.command else {
            panic!("it was understood as something else");
        };
        assert_eq!(config, Some("a b.toml".into()));
    }

    #[test]
    fn a_service_does_not_accept_directories_that_depend_on_where_it_starts() {
        for option in ["--default-data-dir", "--default-runtime-dir"] {
            assert!(Cli::try_parse_from(["mqttd", "run", option, "data"]).is_err(), "{option}");
        }
    }
}
