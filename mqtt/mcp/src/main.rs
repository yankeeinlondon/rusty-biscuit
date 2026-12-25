//! `mqtt-mcp`: give an agent the history a running `mqttd` has collected.
//!
//! The tools arrive with the daemon's private endpoint. Until then this binary
//! refuses to start a session, so a host never sees a server without tools.
//! Standard output is reserved for protocol frames.

use std::process::ExitCode;

use clap::Parser;

/// Serve MQTT history to an MCP host over stdio
#[derive(Parser)]
#[command(name = "mqtt-mcp", bin_name = "mqtt-mcp", version)]
struct Cli {}

fn main() -> ExitCode {
    Cli::parse();
    eprintln!("mqtt-mcp: serving tools is not available in this version");
    ExitCode::FAILURE
}
