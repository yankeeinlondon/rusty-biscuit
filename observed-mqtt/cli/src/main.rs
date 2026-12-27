//! `mqtt`: query the history a running `mqttd` has collected, and have it change
//! a broker.
//!
//! Every query asks the daemon over its private local connection. Setting up
//! brokers edits the configuration, has `mqttd` try a broker, and has the running
//! daemon apply the change. This program contacts no broker itself and never
//! opens the archive.
//!
//! Exit codes: 0 for success, 1 for a failure or an interruption, and 2 for
//! unusable arguments.

mod args;
mod execute;
mod export;
mod output;
mod setup;

use std::process::ExitCode;

use clap::{CommandFactory as _, Parser as _};
use clap_complete::CompleteEnv;
use uuid::Uuid;

use args::{Cli, Command};
use execute::Plan;
use observed_mqtt::model::ControlReceipt;
use observed_mqtt::wire::Envelope;
use observed_mqtt::{Error, ErrorCode};
use output::Printer;

fn main() -> ExitCode {
    CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();
    let Some(command) = cli.requested() else { return args::print_completions(cli.completions) };
    if let Command::Completions { shell } = command {
        return args::print_completions(Some(*shell));
    }
    let output = match Printer::new(&cli.output, cli.config.clone()) {
        Ok(output) => output,
        Err(error) => args::usage_error(error),
    };
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            let error = Error::new(ErrorCode::DaemonUnavailable, format!("cannot start: {error}"));
            return fail(&output, Uuid::new_v4(), error);
        }
    };
    let code = runtime.block_on(run(cli, &output));
    // An interrupted read of standard input never ends, so do not wait for it.
    runtime.shutdown_background();
    code
}

async fn run(cli: Cli, output: &Printer) -> ExitCode {
    let id = Uuid::new_v4();
    let mut interrupted = std::pin::pin!(interruptions());
    if let Some(Command::Connect(connect)) = cli.requested()
        && connect.action.profile.is_none()
    {
        return setup::run(&cli, connect, id, output, interrupted).await;
    }
    let (runtime_dir, config) = (cli.runtime_dir.clone(), cli.config.clone());
    // This may read a payload from standard input, which can take any time.
    let planning = tokio::task::spawn_blocking(move || cli.requested().map(Plan::new));
    let plan = tokio::select! {
        biased;
        () = &mut interrupted => {
            let message = "interrupted before anything was asked";
            return fail(output, id, Error::new(ErrorCode::RequestCanceled, message));
        }
        planned = planning => match planned {
            Ok(Some(Ok(plan))) => plan,
            Ok(Some(Err(error))) => args::usage_error(error),
            Ok(None) => unreachable!("main prints completions"),
            Err(panic) => std::panic::resume_unwind(panic.into_panic()),
        },
    };
    let interruption = plan.interruption(id);
    tokio::select! {
        // A signal wins over a result that arrives with it, and dropping the
        // other branch cancels the request and removes a partial export. It
        // does not stop a change that mqttd has begun.
        biased;
        () = interrupted => {}
        code = plan.run(id, runtime_dir.as_deref(), config.as_deref(), output) => return code,
    }
    fail(output, id, interruption)
}

/// Report a failure that no request returned.
fn fail(output: &Printer, id: Uuid, error: Error) -> ExitCode {
    let outcome: Result<ControlReceipt, Error> = Err(error);
    output.print(&Envelope { request_id: id, outcome, warnings: Vec::new() })
}

/// Start listening for a request to stop this program, from the user or the
/// system. The result resolves when there is one.
fn interruptions() -> impl Future<Output = ()> {
    #[cfg(unix)]
    let signals = {
        use tokio::signal::unix::{SignalKind, signal};
        [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()].map(signal)
    };
    #[cfg(windows)]
    let signals = {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
        (ctrl_c(), ctrl_break(), ctrl_close())
    };
    async move {
        #[cfg(unix)]
        let [Ok(mut first), Ok(mut second), Ok(mut third)] = signals else {
            return std::future::pending().await;
        };
        #[cfg(windows)]
        let (Ok(mut first), Ok(mut second), Ok(mut third)) = signals else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = first.recv() => {}
            _ = second.recv() => {}
            _ = third.recv() => {}
        }
    }
}
