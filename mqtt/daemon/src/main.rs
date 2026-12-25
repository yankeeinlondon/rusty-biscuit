//! `mqttd`: the headless collector that owns the history archive.
//!
//! Exit codes: 0 for success, 1 for an operational failure, 2 for unusable
//! arguments. Diagnostics go to standard error.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueHint};
use mqtt::{Config, ConfigError};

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
    Check {
        /// The TOML configuration file
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        config: PathBuf,
    },
}

fn main() -> ExitCode {
    let Command::Check { config } = Cli::parse().command;
    match check(&config) {
        Ok(profiles) => {
            eprintln!("mqttd: configuration is valid ({profiles} profiles)");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("mqttd: {error}");
            ExitCode::FAILURE
        }
    }
}

fn check(path: &Path) -> Result<usize, ConfigError> {
    let config = Config::load(path)?;
    config.check_files()?;
    Ok(config.profiles.len())
}
