//! `mqtt`: query the history a running `mqttd` has collected, and have it change
//! a broker where its policy allows that.
//!
//! Every command asks the daemon over its private local connection. None starts
//! a daemon, contacts a broker itself, or opens the archive.
//!
//! Exit codes: 0 for success, 1 for a failure, 2 for unusable arguments, and
//! 130 when interrupted.

mod args;
mod execute;
mod export;
mod output;

use std::process::ExitCode;

use clap::{CommandFactory as _, Parser as _};
use clap_complete::CompleteEnv;
use uuid::Uuid;

use args::{Cli, Command};

/// What shells use for a program that Ctrl-C ended.
const INTERRUPTED: u8 = 130;

fn main() -> ExitCode {
    CompleteEnv::with_factory(Cli::command).complete();
    let cli = Cli::parse();
    let Some(command) = cli.requested() else { return args::print_completions(cli.completions) };
    if let Command::Completions { shell } = command {
        return args::print_completions(Some(*shell));
    }
    let output = match output::Printer::new(&cli.output) {
        Ok(output) => output,
        Err(error) => args::usage_error(error),
    };
    let request = match execute::Plan::new(command) {
        Ok(request) => request,
        Err(error) => args::usage_error(error),
    };

    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("mqtt: cannot start: {error}");
            return ExitCode::FAILURE;
        }
    };
    let (id, is_change) = (Uuid::new_v4(), request.is_change());
    runtime.block_on(async {
        tokio::select! {
            // A signal wins over a result that arrives with it, and dropping the
            // other branch cancels the request and removes a partial export. It
            // does not stop a change that mqttd has begun.
            biased;
            () = interrupted() => {
                if is_change {
                    eprintln!("mqtt: interrupted. The change may have been made all the same.\n  {}", output::look_up(id));
                }
                ExitCode::from(INTERRUPTED)
            }
            code = request.run(id, cli.runtime_dir.as_deref(), &output) => code,
        }
    })
}

/// Resolves when the user or the system asks this program to stop.
async fn interrupted() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let kinds = [SignalKind::interrupt(), SignalKind::terminate(), SignalKind::hangup()];
        let [Ok(mut interrupt), Ok(mut terminate), Ok(mut hangup)] = kinds.map(signal) else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
            _ = hangup.recv() => {}
        }
    }
    #[cfg(windows)]
    {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
        let (Ok(mut c), Ok(mut brk), Ok(mut close)) = (ctrl_c(), ctrl_break(), ctrl_close()) else {
            return std::future::pending().await;
        };
        tokio::select! {
            _ = c.recv() => {}
            _ = brk.recv() => {}
            _ = close.recv() => {}
        }
    }
}
