//! `mqttd-service`: what the Windows task scheduler starts instead of `mqttd`.
//!
//! Windows opens a console window for a program like `mqttd`. This one is the
//! same program without a console.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
    #[cfg(windows)]
    return observed_mqtt_daemon::command::main_without_console();
    #[cfg(not(windows))]
    {
        eprintln!("mqttd-service: only the Windows task scheduler needs this program; use mqttd");
        ExitCode::FAILURE
    }
}
