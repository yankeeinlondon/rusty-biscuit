//! Running the command of a service manager.

use std::ffi::OsStr;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use observed_mqtt::{Error, ServiceProblem};
use tokio::process::Command;

/// Longer than the service may take to stop, because `systemctl stop` waits
/// for that.
const LIMIT: Duration = Duration::from_secs(40);

pub struct Output {
    /// `None` when a signal ended the program.
    pub code: Option<i32>,
    pub stdout: String,
}

impl Output {
    pub fn succeeded(&self) -> bool {
        self.code == Some(0)
    }
}

/// Run `program`, an absolute path, and wait for it. Its messages are dropped,
/// since anything can be in them.
///
/// ## Errors
///
/// `None` when it cannot be started, or did not end in time.
pub async fn run(program: &Path, arguments: &[impl AsRef<OsStr>]) -> Option<Output> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(LIMIT, command.output()).await.ok()?.ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    Some(Output { code: output.status.code(), stdout })
}

/// Like [`run`], for a command that must succeed. `shown` is how a person would
/// type it.
pub async fn require(
    program: &Path,
    arguments: &[impl AsRef<OsStr>],
    shown: &str,
) -> Result<(), Error> {
    let how = match run(program, arguments).await {
        Some(output) if output.succeeded() => return Ok(()),
        Some(Output { code: Some(code), .. }) => format!("`{shown}` ended with exit code {code}"),
        _ => format!("`{shown}` did not finish"),
    };
    Err(Error::service_with(ServiceProblem::Refused, &how))
}
