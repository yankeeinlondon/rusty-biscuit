//! `claudine blast-radius`: the repository blast-radius report for the
//! checkout containing the launch directory, and `select-tests`, which
//! matches its bracket 1 candidates to built nextest listings.
//!
//! `main.rs` dispatches it before Darkmatter's configuration is read and
//! before first-run setup: the report reads only the checkout, Git, and the
//! Tree Hugger cache, so neither a missing configuration nor setup may stop
//! or precede it. Everything comes from the launch snapshot (`request.rs`);
//! the process is not read again. Every local read is admitted: the CLI has
//! no read gate of its own, as an ordinary composition's `blast_radius()`
//! has none.
//!
//! The report itself starts no build or test. `select-tests` starts only
//! `just test-slice '<filter>' --list-json` in each launch directory, which
//! builds and lists but runs nothing.

mod render;
pub(crate) mod slices;

use std::io::{IsTerminal as _, Write as _};
use std::num::{NonZeroU32, NonZeroUsize};
use std::path::Path;

use clap::{Args, Subcommand};
use color_eyre::eyre::Result;
use darkmatter::blast_radius::{
    BlastRadiusError, BlastRadiusOptions, BlastRadiusReport, BlastRadiusRequest, InProcessProvider, blast_radius_with,
    error_diagnostic,
};
use darkmatter::markdown::compose::RequestSnapshot;
use sniff::filesystem::git::ChangedBase;

use crate::{log, request};

/// The variable that caps how many bracket 1 tests `select-tests` selects;
/// the same one, with the same rules, that `just test-slice` reads.
const SLICE_LIMIT_VARIABLE: &str = "BISCUIT_SLICE_MAX_TESTS";

/// Arguments for `claudine blast-radius`.
#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct BlastRadiusArgs {
    #[command(subcommand)]
    pub command: Option<BlastRadiusCommand>,
    #[command(flatten)]
    pub report: ReportArgs,
    /// Print the report as one JSON document (version 1).
    #[arg(long)]
    pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum BlastRadiusCommand {
    /// List the built tests bracket 1 selects, within the
    /// `BISCUIT_SLICE_MAX_TESTS` budget (default 200), as one JSON slice
    /// plan. Builds and lists through `just test-slice --list-json`; runs
    /// no test.
    SelectTests(ReportArgs),
}

/// What the report compares and searches.
#[derive(Debug, Clone, Args)]
pub struct ReportArgs {
    /// Compare against BASE: `head` (uncommitted changes), `upstream`,
    /// `default` (the merge base with `origin/HEAD`'s target), or any local
    /// ref, tag, or commit
    #[arg(long, value_name = "BASE", default_value = "default", value_parser = base_token)]
    pub base: String,
    /// Follow references up to N steps from each changed declaration
    #[arg(long, value_name = "N", default_value = "2")]
    pub depth: NonZeroUsize,
    /// Scan DIR for affected documents instead of the default roots
    /// (repeatable); `./x` is relative to the launch directory, `x` to the
    /// checkout root
    #[arg(long = "document-root", value_name = "DIR", value_hint = clap::ValueHint::DirPath)]
    pub roots: Vec<String>,
    /// Scan no documents
    #[arg(long, conflicts_with = "roots")]
    pub no_documents: bool,
}

fn base_token(value: &str) -> Result<String, String> {
    if value.is_empty() {
        Err("`--base` needs a value: head, upstream, default, or a local ref".to_owned())
    } else {
        Ok(value.to_owned())
    }
}

impl ReportArgs {
    fn options(&self) -> BlastRadiusOptions {
        let document_roots = if self.no_documents {
            Some(Vec::new())
        } else if self.roots.is_empty() {
            None
        } else {
            Some(self.roots.clone())
        };
        BlastRadiusOptions { base: ChangedBase::from_token(&self.base), depth: self.depth, document_roots }
    }
}

/// Runs the command; the exit status is `0` for a report or plan, `1` when
/// none could be produced (the registered error is on stderr), and `2` for
/// an unusable `BISCUIT_SLICE_MAX_TESTS`. A failed write to stdout is
/// returned as an error.
pub fn run(args: &BlastRadiusArgs) -> Result<i32> {
    let snapshot = request::snapshot();
    match &args.command {
        None => {
            let Some(report) = report(snapshot, &args.report) else {
                return Ok(1);
            };
            let text = if args.json {
                json_line(&report)?
            } else {
                // A finding names its document by file identity, so the root
                // it is shown relative to is spelled the same way.
                let checkout = sniff::filesystem::git::repo_root(snapshot.request_dir())
                    .ok()
                    .flatten()
                    .map(|root| biscuit_file::canonicalize_simplified(&root).unwrap_or(root));
                human(&report, checkout.as_deref())
            };
            write_stdout(&text)?;
            Ok(0)
        }
        Some(BlastRadiusCommand::SelectTests(report_args)) => select_tests(snapshot, report_args),
    }
}

/// The report for the checkout containing the launch directory, or `None`
/// after reporting why there is none on stderr.
fn report(snapshot: &RequestSnapshot, args: &ReportArgs) -> Option<BlastRadiusReport> {
    let launch = snapshot.request_dir().to_path_buf();
    let request = BlastRadiusRequest { checkout: launch.clone(), relative_roots_from: launch, options: args.options() };
    match blast_radius_with(&InProcessProvider::configured_from(snapshot), &request) {
        Ok(report) => Some(report),
        Err(error) => {
            report_error(&error);
            None
        }
    }
}

/// The registered event's message and code, on stderr.
fn report_error(error: &BlastRadiusError) {
    let diagnostic = error_diagnostic(error);
    let message = if diagnostic.message.is_empty() {
        biscuit_terminal::components::prose::Prose::escape_text_outside_code_spans(&error.to_string())
    } else {
        render::message_markup(&diagnostic)
    };
    log::error(&format!("{message} ({})", error.code()));
}

fn select_tests(snapshot: &RequestSnapshot, args: &ReportArgs) -> Result<i32> {
    // Refused before the report, so an unusable budget starts no `just`.
    let raw = snapshot.env().get(SLICE_LIMIT_VARIABLE).map(std::ffi::OsStr::new);
    let limit: NonZeroU32 = match slices::parse_slice_limit(raw) {
        Ok(limit) => limit,
        Err(error) => {
            log::error(&format!("{SLICE_LIMIT_VARIABLE} must be a positive decimal integer: {error}"));
            return Ok(crate::args::EXIT_USAGE);
        }
    };
    let Some(report) = report(snapshot, args) else {
        return Ok(1);
    };
    // The report resolved this checkout a moment ago; it names its manifests
    // relative to the same root.
    let Ok(Some(repo_root)) = sniff::filesystem::git::repo_root(snapshot.request_dir()) else {
        report_error(&BlastRadiusError::NoCheckout { path: snapshot.request_dir().to_path_buf() });
        return Ok(1);
    };
    let plan = slices::select(
        &mut slices::JustRunner { repo_root: repo_root.clone() },
        slices::SliceRequest { repo_root: &repo_root, entries: &report.brackets, limit },
    );
    write_stdout(&json_line(&plan)?)?;
    Ok(0)
}

fn json_line(value: &impl serde::Serialize) -> Result<String> {
    let mut json = serde_json::to_string_pretty(value)?;
    json.push('\n');
    Ok(json)
}

/// The human report; plain when stdout is not a terminal, as `--plain` is,
/// and then unwrapped unless a width is forced, so no filter is broken
/// across lines.
fn human(report: &BlastRadiusReport, checkout: Option<&Path>) -> String {
    let redirected = !std::io::stdout().is_terminal();
    if redirected {
        log::set_plain(true);
    }
    let term = if redirected {
        log::optimistic_terminal(Some(log::forced_width(u32::from(u16::MAX))))
    } else if log::is_plain() {
        log::optimistic_terminal(Some(log::forced_width(80)))
    } else {
        log::terminal()
    };
    render::render(report, checkout, &term)
}

fn write_stdout(text: &str) -> Result<()> {
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    fn parse(argv: &[&str]) -> Result<BlastRadiusArgs, clap::Error> {
        let mut full = vec!["claudine", "blast-radius"];
        full.extend_from_slice(argv);
        match crate::args::Cli::try_parse_from(full)?.command {
            Some(crate::args::Commands::BlastRadius(args)) => Ok(args),
            _ => panic!("parsed another command"),
        }
    }

    #[test]
    fn no_arguments_request_the_default_report() {
        let args = parse(&[]).unwrap();
        assert!(args.command.is_none() && !args.json);
        assert_eq!(args.report.options(), BlastRadiusOptions::default());
    }

    #[test]
    fn roots_are_kept_as_authored_and_no_documents_is_an_empty_list() {
        let roots = parse(&["--document-root", "./docs", "--document-root", "guides", "--base", "head", "--depth", "3"]).unwrap();
        let options = roots.report.options();
        assert_eq!(options.document_roots, Some(vec!["./docs".to_owned(), "guides".to_owned()]));
        assert_eq!((options.base, options.depth.get()), (ChangedBase::Head, 3));
        assert_eq!(parse(&["--no-documents"]).unwrap().report.options().document_roots, Some(Vec::new()));
    }

    #[test]
    fn select_tests_takes_the_report_arguments_after_it_only() {
        let args = parse(&["select-tests", "--base", "main", "--no-documents"]).unwrap();
        let Some(BlastRadiusCommand::SelectTests(report)) = args.command else { panic!("select-tests") };
        assert_eq!(report.options().base, ChangedBase::Reference("main".to_owned()));
        let args = parse(&["select-tests", "--document-root", "./docs", "--document-root", "guides"]).unwrap();
        let Some(BlastRadiusCommand::SelectTests(report)) = args.command else { panic!("select-tests") };
        assert_eq!(report.options().document_roots, Some(vec!["./docs".to_owned(), "guides".to_owned()]));
        for refused in [&["--json", "select-tests"][..], &["--base", "head", "select-tests"], &["select-tests", "--json"]] {
            assert!(parse(refused).is_err(), "{refused:?} must be a usage error");
        }
    }

    #[test]
    fn unusable_arguments_are_usage_errors() {
        for argv in [
            &["--depth", "0"][..],
            &["--depth", "-1"],
            &["--depth", "x"],
            &["--base", ""],
            &["--document-root", "docs", "--no-documents"],
            &["--root", "docs"],
        ] {
            let error = parse(argv).expect_err("usage error");
            assert_eq!(error.exit_code(), crate::args::EXIT_USAGE, "{argv:?}: {error}");
        }
    }
}
