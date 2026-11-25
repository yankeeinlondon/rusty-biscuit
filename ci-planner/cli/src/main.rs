//! `ci-planner`: the command-line front end of the `ci-planner` library.
//!
//! Stdout carries exactly one JSON document per successful run, printed as
//! `affected_scope.py` prints it; every diagnostic goes to stderr. A refused
//! request (a flag combination or argument the parser rejects) exits 2, and
//! any other failure (an unreadable or invalid input, a tool failure) exits 1,
//! as the reference's `SystemExit` and `RuntimeError` do.

mod output;
mod policy_date;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use ci_planner::PlanError;
use ci_planner::doc::Json;
use ci_planner::host::{FsWorkspace, ProcessTools};
use ci_planner::request::{FsInputs, Invocation, Request, Surface, parse_legacy_argv, wants_help};
use evidence_client::plan_contract::{
    READABLE_PLAN_SCHEMA_VERSIONS, REPORTING_PLAN_SCHEMA_VERSION, RESOLVED_PLAN_SCHEMA_VERSION, load_plan,
};

#[derive(Parser)]
#[command(name = "ci-planner", version, about = "Selects the CI cells a change requires and projects them onto the workflow's dispatch rows.")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Resolve the cells a change, a full run, a seed, or a release-readiness
    /// request needs (`select --help` lists the flags).
    #[command(disable_help_flag = true)]
    Select {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<String>,
    },
    /// Apply verified evidence to a carried selection (`apply --help` lists
    /// the flags).
    #[command(disable_help_flag = true)]
    Apply {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<String>,
    },
    /// Validate an already-resolved plan and print its workflow projection.
    Project {
        /// The resolved plan to project.
        #[arg(long, value_name = "FILE")]
        plan: String,
        /// Print the recomputed plan instead of the legacy scope document.
        #[arg(long)]
        resolved_plan: bool,
        /// Also write the recomputed plan's canonical text here.
        #[arg(long, value_name = "FILE")]
        plan_out: Option<String>,
    },
    /// Print the compatibility report an install check pins against.
    Compatibility {
        /// Print the report as JSON (the only format).
        #[arg(long)]
        json: bool,
    },
}

const SELECT_USAGE: &str = "usage: ci-planner select [OPTIONS] [--] [FILES]...";
const APPLY_USAGE: &str = "usage: ci-planner apply --selection FILE [--context FILE] [OPTIONS]";

const SELECT_HELP: &str = "\
Resolve the CI cells a change requires.

usage: ci-planner select [OPTIONS] [--] [FILES]...

Prints the legacy scope document (or, with --resolved-plan or
--release-packages-file, the resolved plan) as one line of JSON.

Options:
  --repo DIR                     candidate checkout to plan (default: the current directory)
  --base REV                     base revision under test
  --head REV                     head revision under test
  --event EVENT                  the GitHub event this plan is for: pull_request, push,
                                 schedule, or workflow_dispatch
  --all                          select the full workspace
  --all-environments             plan every environment regardless of --event (ci:all-os)
  --environment NAME             plan exactly this environment; repeatable; requires --all
                                 and --resolved-plan
  --proven-event EVENT           an event whose run already validated this tree
  --anchors FILE                 per-environment comparison anchors
  --full-recovery-anchors REASON plan one full-scope fallback per scheduled environment
  --release-packages-file FILE   resolve a release-readiness plan for these candidates
  --release-comparison FILE      trusted release comparison document (with --release-guard)
  --release-guard PATH           trusted release-guard executable
  --constraints DIR              execution-constraint store; forbidden environments are
                                 resolved to prohibited cells
  --resolved-plan                print the resolved plan instead of the legacy document
  --plan-generation VERSION      resolved plan generation to write: 10 (default) or 11
  --plan-out FILE                also write the canonical resolved plan here
  --arguments-file FILE          read the diff's NUL-delimited argument tail from FILE
  --deleted PATH                 a path the diff reports as removed; repeatable
  --renamed-from PATH            the old name of a renamed path; repeatable
  -h, --help                     print this help
";

const APPLY_HELP: &str = "\
Apply verified evidence to a carried selection, reading no checkout.

usage: ci-planner apply --selection FILE [--context FILE] [OPTIONS]

Options:
  --selection FILE               the carried resolved plan (required)
  --context FILE                 the selection's request context; accepted and not yet
                                 read (planned: the bound context verification)
  --accepted-cells FILE          verified {package, environment, gate} cells; `-` reads stdin
  --accepted-environment NAME    accept every cell of this environment; repeatable
  --evidence-rejections FILE     coded reasons published evidence was refused
  --failure-decision FILE        verified post-merge failures of this exact plan's decision
  --blocking-evidence FILE       the verifier's sorted blocking dispositions
  --resolved-plan                print the resolved plan instead of the legacy document
  --plan-generation VERSION      the generation the carried plan must be: 10 or 11
  --plan-out FILE                also write the canonical resolved plan here
  -h, --help                     print this help
";

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (result, usage) = match cli.command {
        Command::Select { args } if wants_help(&args) => return help(SELECT_HELP),
        Command::Apply { args } if wants_help(&args) => return help(APPLY_HELP),
        Command::Select { args } => (run_request(&args, Surface::Select), SELECT_USAGE),
        Command::Apply { args } => (run_request(&args, Surface::Apply), APPLY_USAGE),
        Command::Project { plan, resolved_plan, plan_out } => {
            (project(&plan, resolved_plan, plan_out.as_deref()), "usage: ci-planner project --plan FILE")
        }
        Command::Compatibility { json } => (compatibility(json), "usage: ci-planner compatibility --json"),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            output::report(&error, usage);
            ExitCode::from(error.exit_code() as u8)
        }
    }
}

fn help(text: &str) -> ExitCode {
    print!("{text}");
    ExitCode::SUCCESS
}

/// `select` and `apply`: one parse, one library call, the plan file, then
/// stdout, in the reference's order.
fn run_request(args: &[String], surface: Surface) -> Result<(), PlanError> {
    let today = policy_date::today_utc();
    let Invocation { repo, plan_out, context: _, request } = parse_legacy_argv(args, surface, today, &FsInputs)?;
    let outcome = match request {
        Request::Select(request) => {
            let workspace = FsWorkspace::new(checkout_root(repo.as_deref())?);
            ci_planner::select(&request, &workspace, &ProcessTools)?
        }
        Request::Apply(request) => ci_planner::apply_evidence(&request)?,
    };
    for line in &outcome.diagnostics {
        eprintln!("{line}");
    }
    if let Some(path) = plan_out.as_deref() {
        output::write_plan(path, &outcome.plan)?;
    }
    output::print_document(&outcome.stdout)
}

/// `Path(repo).resolve()`: absolute, with links resolved where the path
/// exists, and spelled without a verbatim prefix. The default is the current
/// directory (the reference defaults to its own repository).
fn checkout_root(repo: Option<&str>) -> Result<PathBuf, PlanError> {
    let given = Path::new(repo.unwrap_or("."));
    if let Ok(resolved) = biscuit_file::canonicalize_simplified(given) {
        return Ok(resolved);
    }
    std::env::current_dir()
        .map(|directory| directory.join(given))
        .map_err(|error| PlanError::runtime(format!("could not resolve the checkout {}: {error}", given.display())))
}

fn project(path: &str, resolved_plan: bool, plan_out: Option<&str>) -> Result<(), PlanError> {
    let bytes = std::fs::read(path).map_err(|error| {
        PlanError::runtime(ci_planner::selection::readers::os_error(&error, path))
    })?;
    let plan = load_plan(&bytes, READABLE_PLAN_SCHEMA_VERSIONS)
        .map_err(|problem| PlanError::runtime(format!("{path}: {problem}")))?;
    let outcome = ci_planner::project_workflow(&plan, policy_date::today_utc())?;
    if let Some(out) = plan_out {
        output::write_plan(out, &outcome.plan)?;
    }
    output::print_document(if resolved_plan { &outcome.plan } else { &outcome.stdout })
}

/// The version-1 compatibility report. It names what an install check pins:
/// the plan generations this build reads and writes, the build-key version,
/// and the crate version. Planned to grow with the pinned-install contract.
fn compatibility(json: bool) -> Result<(), PlanError> {
    if !json {
        return Err(PlanError::usage("compatibility prints only JSON: pass --json"));
    }
    let versions = |versions: &[u32]| Json::Array(versions.iter().map(|version| Json::uint(u64::from(*version))).collect());
    let report = ci_planner::obj! {
        "kind" => "ci-planner-compatibility",
        "schema_version" => 1u64,
        "version" => env!("CARGO_PKG_VERSION"),
        "plan" => ci_planner::obj! {
            "read" => versions(READABLE_PLAN_SCHEMA_VERSIONS),
            "write" => versions(&[RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION]),
            "default_write" => u64::from(RESOLVED_PLAN_SCHEMA_VERSION),
        },
        "build_key" => ci_planner::obj! { "version" => 1u64 },
    };
    output::print_document(&Json::Object(report))
}
