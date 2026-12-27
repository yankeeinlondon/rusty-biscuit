//! `mqttd`: the headless collector that owns the history archive.
//!
//! Exit codes: 0 for success, 1 for an operational failure, 2 for unusable
//! arguments. Diagnostics and logs go to standard error.

mod config;
mod health;
mod lifecycle;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, Subcommand, ValueEnum, ValueHint};
use observed_mqtt::config::PasswordWarnings;
use observed_mqtt::time::QueryDuration;
use observed_mqtt::{Error, Violation};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;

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
    },
    /// Report whether a running mqttd is ready
    ///
    /// Ready means that every configured broker accepted every subscription
    /// and that the archive can be written. Exits with 1 when it is not.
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

fn main() -> ExitCode {
    let command = Cli::parse().command;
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
                config::load(config).map(|config| {
                    eprintln!("mqttd: configuration is valid ({} profiles)", config.profiles.len());
                    warn_about_passwords(config.password_warnings());
                    true
                })
            }
            Command::Run { config, stop_timeout, log_level } => {
                start_logging(log_level.into());
                lifecycle::run(config::load(config)?, stop_timeout).await
            }
            Command::Health { runtime_dir, live } => health::check(runtime_dir, live).await,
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

/// Log only what this program and its library say. The MQTT clients and the
/// database driver can put payloads and SQL in their messages.
fn start_logging(level: LevelFilter) {
    let filter = Targets::new().with_target("observed_mqtt", level).with_target("mqttd", level);
    let lines = tracing_subscriber::fmt::layer().with_ansi(false).with_writer(io::stderr);
    // Installed without `init`, which would also collect the `log` crate's
    // messages wherever another package enables that.
    let subscriber = tracing_subscriber::registry().with(filter).with(lines);
    tracing::subscriber::set_global_default(subscriber).expect("logging starts once");
}

type Outcome = Result<bool, Error>;
