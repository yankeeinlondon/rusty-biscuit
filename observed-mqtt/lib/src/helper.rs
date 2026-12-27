//! Runs `mqttd` to try out a broker.
//!
//! [`Helper::find`] picks one program and confirms that it speaks the
//! [probe protocol](crate::probe). Every trial of a setup then uses that same
//! program. A failure here is `mqtt.setup.probe_failed`: it says nothing about
//! the broker, so it never justifies saving settings that were not tried.
//!
//! The same program manages the background service, for [`Helper::service`].

use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use biscuit_file::canonicalize_simplified;
use sniff::filesystem::query::FileIdentity;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::process::{Child, Command};
use tokio::sync::oneshot;
use tokio::time::Instant;
use zeroize::Zeroizing;

use crate::error::{Error, ProbeProblem, ServiceProblem};
use crate::probe::{MAX_PROBE_BYTES, ProbeReply, ProbeRequest, ProbeVersion};
use crate::service::{ServiceAction, ServiceReport};
use crate::wire::Envelope;

/// How long one attempt may take, from starting the program to its answer.
pub const PROBE_DEADLINE: Duration = Duration::from_secs(10);

/// How long a change of the service may take. A daemon that stops may use 20
/// seconds, and one that starts has 10 to answer.
const SERVICE_DEADLINE: Duration = Duration::from_secs(90);

/// A program that can try out brokers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helper {
    program: PathBuf,
    deadline: Duration,
}

impl Helper {
    /// Find `mqttd` beside this program, or else in `PATH`.
    pub async fn find() -> Result<Self, Error> {
        let own = env::current_exe().ok();
        let launch = env::current_dir().ok();
        let path = env::var_os("PATH");
        let program = locate(own.as_deref(), path.as_deref(), launch.as_deref())?;
        Self::open(program, PROBE_DEADLINE).await
    }

    /// Use the `mqttd` at `program`, an absolute path. `deadline` bounds this
    /// check and each trial.
    pub async fn open(program: PathBuf, deadline: Duration) -> Result<Self, Error> {
        if !program.is_absolute() {
            return Err(Error::probe(ProbeProblem::NotFound));
        }
        let helper = Self { program, deadline };
        // Whatever an unsuitable program does with an unknown argument, it was
        // told nothing.
        let output = helper.run(&["probe", "--version"], Zeroizing::default(), deadline).await;
        let output = output.map_err(|problem| match problem {
            ProbeProblem::Failed | ProbeProblem::Malformed => ProbeProblem::Incompatible,
            other => other,
        });
        let compatible = ProbeVersion::decode(&output.map_err(Error::probe)?) == Ok(ProbeVersion::CURRENT);
        if compatible { Ok(helper) } else { Err(Error::probe(ProbeProblem::Incompatible)) }
    }

    #[must_use]
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Try to connect and subscribe once.
    ///
    /// Dropping the future stops the program.
    ///
    /// ## Errors
    ///
    /// `mqtt.setup.probe_failed` when there is no usable answer. An unreachable
    /// broker is an answer.
    pub async fn probe(&self, request: &ProbeRequest) -> Result<ProbeReply, Error> {
        let input = request.encode()?;
        let output = self.run(&["probe"], input, self.deadline).await.map_err(Error::probe)?;
        // Which part of the answer is wrong is of no use to anyone but us.
        ProbeReply::decode(&output, request).map_err(|_| Error::probe(ProbeProblem::Malformed))
    }

    /// Have the same program manage the background service. `config` names the
    /// configuration to install it for; the other actions find out themselves.
    ///
    /// Dropping the future stops the program, which can leave the action half
    /// done. Repeating it is safe.
    ///
    /// ## Errors
    ///
    /// `mqtt.service.failed`, or whatever else kept the program from it.
    pub async fn service(
        &self,
        action: ServiceAction,
        config: Option<&Path>,
    ) -> Result<ServiceReport, Error> {
        let mut arguments = vec![OsStr::new("service"), OsStr::new(action.as_str()), OsStr::new("--json")];
        if let Some(config) = config {
            arguments.extend([OsStr::new("--config"), config.as_os_str()]);
        }
        let output = self.run(&arguments, Zeroizing::default(), SERVICE_DEADLINE).await;
        let no_answer = || Error::service(ServiceProblem::HelperFailed);
        let output = output.map_err(|_| no_answer())?;
        Envelope::<ServiceReport>::decode(&output).map_err(|_| no_answer())?.outcome
    }

    async fn run(
        &self,
        arguments: &[impl AsRef<OsStr>],
        input: Zeroizing<Vec<u8>>,
        limit: Duration,
    ) -> Result<Vec<u8>, ProbeProblem> {
        let deadline = Instant::now() + limit;
        let mut command = Command::new(&self.program);
        command
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        let mut child = command.spawn().map_err(|_| ProbeProblem::NotStarted)?;
        // The program runs in a task of its own, which stops and reaps it even
        // when nobody waits for this function any more.
        let (caller, gone) = oneshot::channel::<()>();
        let task = tokio::spawn(async move {
            let outcome = tokio::select! {
                outcome = tokio::time::timeout_at(deadline, exchange(&mut child, input)) => {
                    outcome.unwrap_or(Err(ProbeProblem::Timeout))
                }
                _ = gone => Err(ProbeProblem::Failed),
            };
            if outcome.is_err() {
                let _ = child.kill().await;
            }
            outcome
        });
        let outcome = task.await.unwrap_or(Err(ProbeProblem::Failed));
        drop(caller);
        outcome
    }
}

/// Write everything and read everything at the same time: either side may fill
/// its pipe before the other one is read.
async fn exchange(child: &mut Child, input: Zeroizing<Vec<u8>>) -> Result<Vec<u8>, ProbeProblem> {
    let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(ProbeProblem::NotStarted);
    };
    let write = async move {
        // A program that ends early explains itself by its exit code.
        let _ = stdin.write_all(&input).await;
        let _ = stdin.shutdown().await;
    };
    let read = async {
        let mut output = Vec::new();
        let limit = MAX_PROBE_BYTES as u64 + 1;
        let read = stdout.take(limit).read_to_end(&mut output).await;
        if read.is_err() || output.len() > MAX_PROBE_BYTES { Err(ProbeProblem::Malformed) } else { Ok(output) }
    };
    let (output, ()) = tokio::try_join!(read, async {
        write.await;
        Ok(())
    })?;
    match child.wait().await {
        Ok(status) if status.success() => Ok(output),
        _ => Err(ProbeProblem::Failed),
    }
}

/// Find `mqttd` beside the program `own`, or else in the absolute directories of
/// `path`, but never in `launch`: whoever fills a directory that a user
/// happens to work in must not get to see passwords.
pub fn locate(
    own: Option<&Path>,
    path: Option<&OsStr>,
    launch: Option<&Path>,
) -> Result<PathBuf, Error> {
    let name = format!("mqttd{}", env::consts::EXE_SUFFIX);
    // A link to this program does not have the others beside it.
    let installed = own.and_then(|program| canonicalize_simplified(program).ok());
    if let Some(program) = installed.and_then(|program| executable(&program.with_file_name(&name))) {
        return Ok(program);
    }
    let identity = |directory: &Path| FileIdentity::of_path(directory, true).ok();
    let launch = launch.and_then(identity);
    let is_launch = |directory: Option<&Path>| launch.is_some() && directory.and_then(identity) == launch;
    env::split_paths(path.unwrap_or_default())
        .filter(|directory| directory.is_absolute() && !is_launch(Some(directory)))
        .filter_map(|directory| executable(&directory.join(&name)))
        // The entry can be a link into the launch directory.
        .find(|program| !is_launch(program.parent()))
        .ok_or_else(|| Error::probe(ProbeProblem::NotFound))
}

/// `file` with its links resolved, if it can be run.
fn executable(file: &Path) -> Option<PathBuf> {
    let program = canonicalize_simplified(file).ok()?;
    let found = program.metadata().ok()?;
    #[cfg(unix)]
    let runs = std::os::unix::fs::PermissionsExt::mode(&found.permissions()) & 0o111 != 0;
    #[cfg(windows)]
    let runs = true;
    (found.is_file() && runs).then_some(program)
}
