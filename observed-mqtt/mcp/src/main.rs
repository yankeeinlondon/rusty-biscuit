//! `mqtt-mcp`: give an agent the history a running `mqttd` has collected.
//!
//! An MCP host starts this program and speaks to it over standard input and
//! output. It starts no daemon, contacts no broker itself, and does not open the
//! archive. It only reads, unless the host's configuration allows control and
//! names a token that `mqttd` accepts.
//!
//! Standard output carries protocol frames and nothing else. Diagnostics go to
//! standard error, without topics, payloads, or argument values.

mod results;
mod server;
mod tools;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::{PossibleValuesParser, TypedValueParser as _};
use clap::{Parser, ValueHint};
use observed_mqtt::control::policy::read_token;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;

/// Serve MQTT history to an MCP host over standard input and output
///
/// An MCP host starts this program. The tools read what a running mqttd has
/// collected, and change nothing unless --allow-control is given.
#[derive(Parser)]
#[command(name = "mqtt-mcp", bin_name = "mqtt-mcp", version)]
struct Cli {
    /// The `runtime_dir` of the mqttd to ask
    ///
    /// Defaults to ~/.local/share/observed-mqtt/run, or on Windows to
    /// %LOCALAPPDATA%\observed-mqtt\run.
    #[arg(long, value_name = "DIR", env = "MQTT_RUNTIME_DIR", value_hint = ValueHint::DirPath)]
    runtime_dir: Option<PathBuf>,

    /// Also offer the tools that change a broker or a connection, as far as the
    /// control token allows them
    #[arg(long, requires = "control_token_file")]
    allow_control: bool,

    /// A file with the control token to act with
    #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath, requires = "allow_control")]
    control_token_file: Option<PathBuf>,

    /// What to log on standard error. Topics and payloads are never logged
    #[arg(
        long, value_name = "LEVEL", default_value = "warn",
        value_parser = PossibleValuesParser::new(["off", "error", "warn", "info", "debug"])
            .try_map(|level| level.parse::<LevelFilter>())
    )]
    log_level: LevelFilter,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    start_logging(cli.log_level);
    let token = match cli.control_token_file.as_deref().map(read_token).transpose() {
        Ok(token) => token,
        Err(violation) => {
            eprintln!("mqtt-mcp: --control-token-file {violation}");
            return ExitCode::FAILURE;
        }
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("mqtt-mcp: cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = runtime.block_on(server::serve(cli.runtime_dir, token));
    // A read of standard input cannot be interrupted, so do not wait for one.
    runtime.shutdown_background();
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("mqtt-mcp: {reason}");
            ExitCode::FAILURE
        }
    }
}

/// Log only what this program and its library say. The MCP library puts whole
/// requests and results in its messages.
fn start_logging(level: LevelFilter) {
    let filter = Targets::new().with_target("observed_mqtt", level).with_target("mqtt_mcp", level);
    let lines = tracing_subscriber::fmt::layer().with_ansi(false).with_writer(io::stderr);
    // Installed without `init`, which would also collect the `log` crate's
    // messages wherever another package enables that.
    let subscriber = tracing_subscriber::registry().with(filter).with(lines);
    tracing::subscriber::set_global_default(subscriber).expect("logging starts once");
}
