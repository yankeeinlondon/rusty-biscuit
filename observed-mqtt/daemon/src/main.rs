//! `mqttd`: the headless collector that owns the history archive.
//!
//! Exit codes: 0 for success, 1 for an operational failure, 2 for unusable
//! arguments. Diagnostics and logs go to standard error.

use std::process::ExitCode;

fn main() -> ExitCode {
    observed_mqtt_daemon::command::main()
}
