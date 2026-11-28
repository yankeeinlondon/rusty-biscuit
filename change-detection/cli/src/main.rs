//! The `change` command: describe what a Git change touched and what it may
//! affect. The report and exit-code contract is
//! `change-detection/docs/report.md`.

mod args;
mod render;

use std::process::ExitCode;

use change_detection::report::{
    self, Analysis, ComparisonMode, Diagnostic, DiagnosticCode, Outcome,
};
use change_detection::{AnalysisRequest, Comparison, Report, analyze};
use clap::CommandFactory as _;

use crate::args::Cli;

fn main() -> ExitCode {
    // Argument errors exit 2 and help/version exit 0, both inside Clap.
    let cli = Cli::try_parse_checked(std::env::args_os()).unwrap_or_else(|error| error.exit());
    let comparison = cli.comparison();

    // The captured working directory is a native discovery anchor, not a
    // user file reference.
    let report = match std::env::current_dir() {
        Ok(start_dir) => analyze(&AnalysisRequest::new(start_dir, comparison)),
        Err(_) => start_dir_unreadable(&comparison),
    };

    if cli.is_bare() && report.has_diagnostic(DiagnosticCode::NotARepository) {
        let mut help = Cli::command().render_help().to_string();
        if !help.ends_with('\n') {
            help.push('\n');
        }
        write_stream(&mut std::io::stdout().lock(), &help);
        return ExitCode::SUCCESS;
    }

    let rendered = render::render(&report, cli.output());
    write_stream(&mut std::io::stdout().lock(), &rendered.stdout);
    write_stream(&mut std::io::stderr().lock(), &rendered.stderr);
    ExitCode::from(u8::try_from(report.exit_code()).unwrap_or(1))
}

/// The report for a process whose current directory cannot be read, so a
/// `--json` caller still receives exactly one report.
fn start_dir_unreadable(comparison: &Comparison) -> Report {
    let mode = match comparison {
        Comparison::Worktree => ComparisonMode::Worktree,
        Comparison::Staged => ComparisonMode::Staged,
        Comparison::Commits { .. } => ComparisonMode::Commits,
    };
    let mut report = Report::empty(Outcome::Failed, report::Comparison::new(mode));
    report
        .diagnostics
        .push(Diagnostic::error(DiagnosticCode::CaptureFailed, Analysis::Capture));
    report
}

/// Write everything, ignoring a closed pipe (`change --json | head`).
fn write_stream(stream: &mut impl std::io::Write, text: &str) {
    if text.is_empty() {
        return;
    }
    let _ = stream.write_all(text.as_bytes()).and_then(|()| stream.flush());
}
