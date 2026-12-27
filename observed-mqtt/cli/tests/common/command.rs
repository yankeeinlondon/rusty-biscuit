//! Running `mqtt` with none of the caller's settings.

use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

pub fn command(runtime_dir: Option<&Path>, arguments: &[&str]) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("mqtt"));
    command.args(arguments).stdin(Stdio::null()).current_dir(std::env::temp_dir());
    for name in ["MQTT_RUNTIME_DIR", "OUTPUT_COLUMNS", "COLUMNS", "COMPLETE", "FORCE_COLOR", "CLICOLOR_FORCE"] {
        command.env_remove(name);
    }
    if let Some(runtime_dir) = runtime_dir {
        command.env("MQTT_RUNTIME_DIR", runtime_dir);
    }
    command
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Ran {
    /// The one value a data format prints, whatever the outcome.
    pub fn json(&self) -> Value {
        assert_eq!(self.stderr, "", "a data format leaves standard error empty");
        serde_json::from_str(&self.stdout).unwrap_or_else(|error| panic!("{error}: {self:?}"))
    }
}

pub fn finish(mut command: Command) -> Ran {
    let output = command.output().unwrap();
    Ran {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

/// Run without a daemon, or beside one that needs no attention.
pub fn mqtt(runtime_dir: Option<&Path>, arguments: &[&str]) -> Ran {
    finish(command(runtime_dir, arguments))
}

/// Run while the daemon in this test keeps answering.
pub async fn ask(runtime_dir: &Path, arguments: &[&str]) -> Ran {
    let command = command(Some(runtime_dir), arguments);
    tokio::task::spawn_blocking(move || finish(command)).await.unwrap()
}
