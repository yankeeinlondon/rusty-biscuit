//! `mqtt`: query the history a running `mqttd` has collected.
//!
//! The query commands arrive with the daemon's private endpoint. Until then
//! this binary only identifies itself.

use clap::Parser;

/// Query MQTT history collected by mqttd
#[derive(Parser)]
#[command(name = "mqtt", bin_name = "mqtt", version, arg_required_else_help = true)]
struct Cli {}

fn main() {
    Cli::parse();
}
