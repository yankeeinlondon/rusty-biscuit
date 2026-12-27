//! `mqtt-mcp`: give an agent the history a running `mqttd` has collected.
//!
//! An MCP host starts this program and speaks to it over standard input and
//! output. It starts no daemon, contacts no broker itself, and does not open the
//! archive. It reads, and changes something only if it was started with
//! `--allow-control` and the user approves the change in the host.
//!
//! Standard output carries protocol frames and nothing else. Diagnostics go to
//! standard error, without topics, payloads, or argument values.

mod approval;
mod input;
mod results;
mod server;
mod tools;

use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::{PossibleValuesParser, TypedValueParser as _};
use clap::{Parser, ValueHint};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt as _;

use crate::server::Settings;

/// Serve MQTT history to an MCP host over standard input and output
///
/// An MCP host starts this program. The tools read what a running mqttd has
/// collected. They change nothing, unless --allow-control is given.
#[derive(Parser)]
#[command(name = "mqtt-mcp", bin_name = "mqtt-mcp", version)]
struct Cli {
    /// The `runtime_dir` of the mqttd to ask
    ///
    /// Defaults to ~/.local/share/observed-mqtt/run, or on Windows to
    /// %LOCALAPPDATA%\observed-mqtt\run.
    #[arg(long, value_name = "DIR", env = "MQTT_RUNTIME_DIR", value_hint = ValueHint::DirPath)]
    runtime_dir: Option<PathBuf>,

    /// Also offer tools that publish, delete retained messages, connect, and
    /// disconnect
    ///
    /// The host asks you to approve each call. In a host that cannot ask, these
    /// tools are not offered.
    #[arg(long)]
    allow_control: bool,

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
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("mqtt-mcp: cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let settings = Settings { runtime_dir: cli.runtime_dir, allow_control: cli.allow_control };
    let outcome = runtime.block_on(server::serve(settings));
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
