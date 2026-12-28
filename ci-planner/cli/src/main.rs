//! `ci-planner`: the command-line front end of the `ci-planner` library.
//!
//! Stdout carries exactly one JSON document per successful run, printed as
//! the retired Python planner printed it (`notes-helper` prints one per
//! request, and `select --candidate-plan`
//! nothing, instead); every diagnostic goes to stderr. A refused
//! request (a flag combination or argument the parser rejects) exits 2, and
//! any other failure (an unreadable or invalid input, a tool failure) exits 1,
//! as the reference's `SystemExit` and `RuntimeError` did.

mod output;
mod policy_date;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use ci_planner::PlanError;
use ci_planner::adapter::{self, BoundApply, ContextFlags, SplitArgs};
use ci_planner::doc::{Json, ObjectExt};
use ci_planner::host::{FsWorkspace, ProcessTools, Workspace};
use ci_planner::request::{FsInputs, Invocation, Request, Surface, parse_legacy_argv, wants_help};
use ci_planner::start::{Release, start_list, start_open_work, record_release};
use ci_planner::selection::test_code::shipped::{CANDIDATE_BUDGET, candidate_selection};
use evidence_client::contracts::Document;
use evidence_client::plan_contract::transport::{PlannerCompatibility, PlanningContext};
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
    /// Write a selection request's planning context and print its lookup key
    /// (`context --help` lists the flags).
    #[command(disable_help_flag = true)]
    Context {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<String>,
    },
    /// Reuse a looked-up selection or calculate one, writing the pristine
    /// selection and its claim (`resolve --help` lists the flags).
    #[command(disable_help_flag = true)]
    Resolve {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, num_args = 0..)]
        args: Vec<String>,
    },
    /// Write what one event starts of the lists already stored, computing no
    /// selection.
    Start(StartArgs),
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
    /// Answer gate-input identity requests, one JSON object per stdin line,
    /// until stdin ends.
    NotesHelper {
        /// The repository to read (default: the current directory).
        #[arg(long, value_name = "DIR")]
        repo: Option<String>,
    },
    /// Print the compatibility report an install check pins against.
    Compatibility {
        /// Print the report as JSON (the only format).
        #[arg(long)]
        json: bool,
    },
}

#[derive(clap::Args)]
#[command(group(clap::ArgGroup::new("stored").required(true).args(["list", "open_work"])))]
struct StartArgs {
    /// The stored list of a pull request's head (`evidence-client plan fetch`).
    #[arg(long, value_name = "FILE", requires = "event")]
    list: Option<String>,
    /// The event whose environments of --list start.
    #[arg(long, value_name = "EVENT", value_parser = ["pull_request"], conflicts_with = "open_work")]
    event: Option<String>,
    /// Start every environment of --list, not only the event's.
    #[arg(long, requires = "list")]
    all_environments: bool,
    /// What main still owes (`evidence-client open-work read`), started as a push.
    #[arg(long, value_name = "FILE")]
    open_work: Option<String>,
    /// The checkout of the head the plan is for (default: the current directory).
    #[arg(long, value_name = "DIR")]
    repo: Option<String>,
    /// Trusted release comparison document to record; selects nothing.
    #[arg(long, value_name = "FILE", requires = "release_guard")]
    release_comparison: Option<String>,
    /// Trusted release-guard executable.
    #[arg(long, value_name = "PATH", requires = "release_comparison")]
    release_guard: Option<String>,
    /// Print the resolved plan instead of the legacy scope document.
    #[arg(long)]
    resolved_plan: bool,
    /// Also write the canonical resolved plan here.
    #[arg(long, value_name = "FILE")]
    plan_out: Option<String>,
}

const SELECT_USAGE: &str = "usage: ci-planner select [OPTIONS] [--] [FILES]...";
const APPLY_USAGE: &str = "usage: ci-planner apply --selection FILE [--context FILE] [OPTIONS]";
const CONTEXT_USAGE: &str =
    "usage: ci-planner context --repository-id N --integration-ref REF --context-out FILE [SELECT OPTIONS] [--] [FILES]...";
const RESOLVE_USAGE: &str =
    "usage: ci-planner resolve --repository-id N --integration-ref REF --context FILE --plan-out FILE [OPTIONS] [--] [FILES]...";

const SELECT_HELP: &str = "\
Resolve the CI cells a change requires.

usage: ci-planner select [OPTIONS] [--] [FILES]...

Prints the legacy scope document (or, with --resolved-plan or
--release-packages-file, the resolved plan) as one line of JSON. `ci-planner
resolve` takes the same options and may reuse a published selection instead
of calculating one.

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
  --proven-event EVENT           an event whose run already validated this tree; excludes
                                 --anchors
  --anchors FILE                 per-environment comparison anchors
  --full-recovery-anchors REASON plan one full-scope fallback per scheduled environment
  --release-packages-file FILE   resolve a release-readiness plan for these candidates
  --release-comparison FILE      trusted release comparison document (with --release-guard)
  --release-guard PATH           trusted release-guard executable
  --constraints DIR              execution-constraint store; forbidden environments are
                                 resolved to prohibited cells
  --resolved-plan                print the resolved plan instead of the legacy document
  --plan-generation VERSION      resolved plan generation to write: 14 (default), 15, or 10 to 13
  --plan-out FILE                also write the canonical resolved plan here
  --candidate-out FILE           also write the tests a pull request's change to shipped code
                                 reaches (a candidate-selection document). Advisory: the plan
                                 is the same with it, and a failure to write it is a warning
  --candidate-plan FILE          with --candidate-out: describe FILE, the plan this request
                                 already resolved to, and select and print nothing
  --arguments-file FILE          read the diff's NUL-delimited argument tail from FILE
  --deleted PATH                 a path the diff reports as removed; repeatable
  --renamed-from PATH            the old name of a renamed path; repeatable
  -h, --help                     print this help
";

const APPLY_HELP: &str = "\
Apply verified evidence to a carried selection, reading no checkout.

usage: ci-planner apply --selection FILE [--context FILE] [OPTIONS]
       ci-planner apply --selection FILE [--context FILE] --verification FILE --scope SCOPE [OPTIONS]

With --verification the evidence is bound: the planner checks that the
`evidence-client verify` decision is for this selection's bytes, the
context's head and tree (without --context, the selection's own head), the
requested scope, and the selection's cells in
order, under the current gate-input policy, before reusing any cell. It
cannot be combined with --accepted-cells, --accepted-environment,
--evidence-rejections, --failure-decision, or --blocking-evidence, which the
verification supplies.

Options:
  --selection FILE               the carried resolved plan (required)
  --context FILE                 the selection's planning context (a ci_planning_context
                                 document); a selection that contradicts it is refused. A
                                 selection `start` wrote has none
  --verification FILE            the `evidence-client verify --output json` decision
  --scope SCOPE                  the scope the decision was read at: main, prs/<N>, or
                                 branches/<digest> (required with --verification)
  --overlay-failures             also apply the decision's known failures and blocking
                                 dispositions (a main-scope post-merge selection only);
                                 without it those cells execute
  --accepted-cells FILE          verified {package, environment, gate} cells; `-` reads stdin
  --accepted-environment NAME    accept every cell of this environment; repeatable
  --evidence-rejections FILE     coded reasons published evidence was refused
  --failure-decision FILE        verified post-merge failures of this exact plan's decision
  --blocking-evidence FILE       the verifier's sorted blocking dispositions
  --resolved-plan                print the resolved plan instead of the legacy document
  --plan-generation VERSION      the generation the carried plan must be: 10 to 15
  --plan-out FILE                also write the canonical resolved plan here
  -h, --help                     print this help
";

const CONTEXT_HELP: &str = "\
Write the planning context of a selection request and print its lookup key.

usage: ci-planner context --repository-id N --integration-ref REF --context-out FILE
                          [SELECT OPTIONS] [--] [FILES]...

Takes every `select` option except --plan-out and the --candidate options. The
head's tree and the
committed diff are read from --repo's object database; a change list that is
not the committed diff makes the request unpublishable (partial-paths), and so
does a checkout that is not the clean committed tree of --head
(worktree-preview: HEAD elsewhere, or an uncommitted change to a planning
input, reported on stderr).
Prints {\"publishable\", \"context_sha256\", \"unpublishable\"} as one line of JSON.

Options:
  --repository-id N              the forge's numeric repository ID (required)
  --integration-ref REF          the full ref the change targets, refs/heads/<name> (required)
  --request-mode MODE            an admitted manual request's mode: recheck or full
  --whole-run-proof SHA256       digest of the verified whole-run proof; given exactly
                                 when --proven-event is
  --partial-paths                the change list is a partial list (never published)
  --context-out FILE             where to write the ci_planning_context document (required)
  -h, --help                     print this help
";

const RESOLVE_HELP: &str = "\
Reuse an admitted selection or calculate one.

usage: ci-planner resolve --repository-id N --integration-ref REF --context FILE
                          --plan-out FILE [OPTIONS] [--] [FILES]...

Takes every `select` option but the --candidate ones, and the context options of `ci-planner context`
(--repository-id, --integration-ref, --request-mode, --whole-run-proof,
--partial-paths), which must give the
context in --context exactly. Stdout is
what `select` prints for the same request; --plan-out receives the pristine
selection. One line on stderr says whether the selection was reused (and from
where) or calculated (and the miss reason). A checkout that is not the clean
committed tree of --head is a worktree preview: it reuses nothing and writes no
claim, and a checkout that changes while a publishable selection is
calculated fails the command before anything is written.

Options:
  --context FILE                 the request's ci_planning_context document (required)
  --candidates FILE              the ci_planner_lookup_snapshot collected for its key;
                                 without it the selection is calculated (miss: absent)
  --plan-out FILE                where to write the pristine selection (required)
  --claim-out FILE               where to write the plan_selection_claim of a calculated,
                                 publishable selection; nothing is written otherwise
  --status-out FILE              where to write the ci_planner_resolution status document
  -h, --help                     print this help
";

fn main() -> ExitCode {
    let cli = Cli::parse();
    let (result, usage) = match cli.command {
        Command::Select { args } if wants_help(&args) => return help(SELECT_HELP),
        Command::Apply { args } if wants_help(&args) => return help(APPLY_HELP),
        Command::Context { args } if wants_help(&args) => return help(CONTEXT_HELP),
        Command::Resolve { args } if wants_help(&args) => return help(RESOLVE_HELP),
        Command::Select { args } => (run_select(&args), SELECT_USAGE),
        Command::Apply { args } => (run_apply(&args), APPLY_USAGE),
        Command::Context { args } => (run_context(&args), CONTEXT_USAGE),
        Command::Resolve { args } => (run_resolve(&args), RESOLVE_USAGE),
        Command::Start(args) => (run_start(&args), "usage: ci-planner start (--list FILE --event EVENT | --open-work FILE) [OPTIONS]"),
        Command::Project { plan, resolved_plan, plan_out } => {
            (project(&plan, resolved_plan, plan_out.as_deref()), "usage: ci-planner project --plan FILE")
        }
        Command::NotesHelper { repo } => (notes_helper(repo.as_deref()), "usage: ci-planner notes-helper [--repo DIR]"),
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

/// `select`: the plan, then the document describing it when one is asked for,
/// or that document alone for a plan already in hand.
fn run_select(args: &[String]) -> Result<(), PlanError> {
    let split = adapter::split_options(args, &[adapter::CANDIDATE_OPTIONS])?;
    let out = split.value("--candidate-out");
    let Some(plan_path) = split.value("--candidate-plan") else {
        return run_request(&split.rest, Surface::Select, out);
    };
    let out = out.ok_or_else(|| PlanError::usage("argument --candidate-plan: requires --candidate-out"))?;
    if mentions(&split.rest, "--plan-out") {
        return Err(PlanError::usage("argument --plan-out: not allowed with argument --candidate-plan"));
    }
    let Invocation { repo, request, .. } =
        parse_legacy_argv(&split.rest, Surface::Select, policy_date::today_utc(), &FsInputs)?;
    let Request::Select(request) = request else {
        return Err(PlanError::runtime("the select options parsed as an apply request"));
    };
    let plan = load_plan(&read_file(plan_path)?, READABLE_PLAN_SCHEMA_VERSIONS)
        .map_err(|problem| PlanError::runtime(format!("{plan_path}: {problem}")))?;
    let stated = |name: &str| plan.as_object().and_then(|plan| plan.str_of(name)).unwrap_or_default();
    for (name, asked) in [("base", &request.base), ("head", &request.head)] {
        if stated(name) != asked {
            return Err(PlanError::runtime(format!("{plan_path}: /{name}: is {}, not the request's {asked}", stated(name))));
        }
    }
    write_candidates(out, &request, &plan, &checkout_root(repo.as_deref())?)
}

fn write_candidates(out: &str, request: &ci_planner::SelectRequest, plan: &Json, root: &Path) -> Result<(), PlanError> {
    let plan = plan.as_object().ok_or_else(|| PlanError::runtime("the resolved plan is not an object"))?;
    let text = candidate_selection(request, plan, root, &ProcessTools, CANDIDATE_BUDGET);
    output::write_text(out, "the candidate selection", &text)
}

/// `select` and `apply`: one parse, one library call, the plan file, then
/// stdout, in the reference's order. The document `candidate_out` asks for
/// comes last, so nothing about it can keep the plan from being published.
fn run_request(args: &[String], surface: Surface, candidate_out: Option<&str>) -> Result<(), PlanError> {
    let today = policy_date::today_utc();
    let Invocation { repo, plan_out, context, request } = parse_legacy_argv(args, surface, today, &FsInputs)?;
    let mut described = None;
    let outcome = match request {
        Request::Select(request) => {
            let workspace = FsWorkspace::new(checkout_root(repo.as_deref())?);
            let outcome = ci_planner::select(&request, &workspace, &ProcessTools)?;
            described = candidate_out.map(|out| (out, request, workspace));
            outcome
        }
        Request::Apply(request) => {
            if let Some(path) = context.as_deref() {
                check_context(path, &request.plan)?;
            }
            ci_planner::apply_carried_evidence(&request)?
        }
    };
    for line in &outcome.diagnostics {
        eprintln!("{line}");
    }
    if let Some(path) = plan_out.as_deref() {
        output::write_plan(path, &outcome.plan)?;
    }
    output::print_document(&outcome.stdout)?;
    if let Some((out, request, workspace)) = described
        && let Err(error) = write_candidates(out, &request, &outcome.plan, workspace.root())
    {
        eprintln!("ci-planner: warning: {error}");
    }
    Ok(())
}

/// `apply`: the bound path with `--verification`, otherwise the legacy
/// overlay with the argument vector untouched.
fn run_apply(args: &[String]) -> Result<(), PlanError> {
    let split = adapter::split_options(args, &[adapter::BOUND_APPLY_OPTIONS])?;
    let Some(verification_path) = split.value("--verification") else {
        if split.any_of(adapter::BOUND_APPLY_OPTIONS) {
            return Err(PlanError::usage("argument --scope/--overlay-failures: requires --verification"));
        }
        return run_request(args, Surface::Apply, None);
    };
    for name in ["--accepted-cells", "--accepted-environment", "--evidence-rejections", "--failure-decision", "--blocking-evidence"] {
        if mentions(&split.rest, name) {
            return Err(PlanError::usage(format!("argument {name}: not allowed with argument --verification")));
        }
    }
    let label = required(&split, "--scope")?;
    let scope = adapter::parse_scope(label).ok_or_else(|| {
        PlanError::usage(format!("argument --scope: invalid scope {label:?}: main, prs/<N>, or branches/<digest>"))
    })?;
    let today = policy_date::today_utc();
    let Invocation { plan_out, context, request, .. } = parse_legacy_argv(&split.rest, Surface::Apply, today, &FsInputs)?;
    let Request::Apply(request) = request else {
        return Err(PlanError::usage("argument --verification: requires --selection"));
    };
    let context = context
        .map(|path| adapter::read_context_file(&path, &read_file(&path)?))
        .transpose()?;
    let verification = adapter::read_verification(verification_path, &read_file(verification_path)?)?;
    let outcome = adapter::apply_bound(&BoundApply {
        selection: &request.plan,
        context: context.as_ref(),
        verification: &verification,
        scope: &scope,
        overlay_failures: split.flag("--overlay-failures"),
        plan_generation: request.plan_generation,
        resolved_plan: request.resolved_plan,
        today,
    })?;
    if let Some(path) = plan_out.as_deref() {
        output::write_plan(path, &outcome.plan)?;
    }
    output::print_document(&outcome.stdout)
}

/// `context`: the planning context file and its lookup key.
fn run_context(args: &[String]) -> Result<(), PlanError> {
    let split = adapter::split_options(args, &[adapter::CONTEXT_OPTIONS, adapter::CONTEXT_COMMAND_OPTIONS])?;
    let out = required(&split, "--context-out")?;
    let flags = ContextFlags::from_split(&split)?;
    let (root, request, plan_out) = parse_select(&split)?;
    if plan_out.is_some() {
        return Err(PlanError::usage("argument --plan-out: not allowed with context; resolve writes the plan"));
    }
    let facts = adapter::committed_facts(&root, &request)?;
    report_departure(&request, &facts);
    let prepared = adapter::prepare(&request, &flags, &facts, &FsWorkspace::new(root))?;
    output::write_text(out, "the planning context", &adapter::context_text(&prepared)?)?;
    output::print_document(&adapter::context_report(&prepared))
}

/// `resolve`: every input read and checked, then the selection, the plan
/// file, the claim and status files, then stdout.
fn run_resolve(args: &[String]) -> Result<(), PlanError> {
    let split = adapter::split_options(args, &[adapter::CONTEXT_OPTIONS, adapter::RESOLVE_COMMAND_OPTIONS])?;
    let context_path = required(&split, "--context")?;
    let flags = ContextFlags::from_split(&split)?;
    let (root, request, plan_out) = parse_select(&split)?;
    let plan_out = plan_out.ok_or_else(|| PlanError::usage("the following arguments are required: --plan-out"))?;
    let file_context = adapter::read_context_file(context_path, &read_file(context_path)?)?;
    let snapshot = match split.value("--candidates") {
        Some(path) => Some(adapter::read_lookup_snapshot(path, &read_file(path)?)?),
        None => None,
    };
    let facts = adapter::committed_facts(&root, &request)?;
    report_departure(&request, &facts);
    let workspace = FsWorkspace::new(root.clone());
    let prepared = adapter::prepare(&request, &flags, &facts, &workspace)?;
    adapter::check_context_file(&prepared, &file_context, context_path)?;
    let resolved = adapter::resolve(&request, &prepared, snapshot.as_ref(), &workspace, &ProcessTools)?;
    adapter::recheck_checkout(&resolved, &root, &request)?;
    for line in &resolved.outcome.diagnostics {
        eprintln!("{line}");
    }
    eprintln!("{}", resolved.report.line());
    output::write_plan(&plan_out, &resolved.outcome.plan)?;
    if let (Some(path), Some(claim)) = (split.value("--claim-out"), &resolved.claim) {
        let text = claim
            .to_canonical()
            .map_err(|error| PlanError::runtime(format!("the selection claim is invalid: {error}")))?;
        output::write_text(path, "the selection claim", &text)?;
    }
    if let Some(path) = split.value("--status-out") {
        output::write_text(path, "the resolution status", &ci_planner::doc::canonical(&resolved.report.to_json()))?;
    }
    output::print_document(&resolved.outcome.stdout)
}

/// One stderr line when the checkout is not the committed tree of the head,
/// which makes the request a worktree preview.
fn report_departure(request: &ci_planner::SelectRequest, facts: &adapter::CommittedFacts) {
    if let Some(why) = &facts.departure {
        eprintln!(
            "ci-planner: the checkout is not the committed tree of {} ({why}); planned as a worktree preview, which \
             shares and publishes nothing",
            request.head
        );
    }
}

/// The `select` request in `split`'s remaining arguments: the checkout, the
/// request, and `--plan-out`.
fn parse_select(
    split: &SplitArgs,
) -> Result<(PathBuf, ci_planner::SelectRequest, Option<String>), PlanError> {
    let Invocation { repo, plan_out, request, .. } =
        parse_legacy_argv(&split.rest, Surface::Select, policy_date::today_utc(), &FsInputs)?;
    let Request::Select(request) = request else {
        return Err(PlanError::runtime("the select options parsed as an apply request"));
    };
    Ok((checkout_root(repo.as_deref())?, request, plan_out))
}

fn required<'a>(split: &'a SplitArgs, name: &str) -> Result<&'a str, PlanError> {
    split
        .value(name)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| PlanError::usage(format!("the following arguments are required: {name}")))
}

/// Whether `name` is given among the options of `argv` (before `--`).
fn mentions(argv: &[String], name: &str) -> bool {
    argv.iter()
        .take_while(|argument| *argument != "--")
        .any(|argument| argument == name || argument.strip_prefix(name).is_some_and(|rest| rest.starts_with('=')))
}

fn read_file(path: &str) -> Result<Vec<u8>, PlanError> {
    std::fs::read(path).map_err(|error| PlanError::runtime(ci_planner::selection::readers::os_error(&error, path)))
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

/// `apply --context FILE`: the strict `ci_planning_context` document, and
/// the carried selection checked against it before anything is applied.
fn check_context(path: &str, selection: &[u8]) -> Result<(), PlanError> {
    let bytes = std::fs::read(path)
        .map_err(|error| PlanError::runtime(ci_planner::selection::readers::os_error(&error, path)))?;
    let context = PlanningContext::load(&bytes).map_err(|error| PlanError::runtime(format!("{path}: {error}")))?;
    let plan = load_plan(selection, READABLE_PLAN_SCHEMA_VERSIONS)
        .map_err(|problem| PlanError::runtime(format!("the selection is invalid: {}", problem.message)))?;
    ci_planner::admission::check_plan_against_context(&plan, &context)
        .map_err(|error| PlanError::runtime(format!("{path}: {error}")))
}

/// `start`: the plan of a stored list's event, or of what `main` owes.
fn run_start(args: &StartArgs) -> Result<(), PlanError> {
    let today = policy_date::today_utc();
    let comparison = args.release_comparison.as_deref().map(read_file).transpose()?;
    let release = comparison.as_deref().zip(args.release_guard.as_deref()).map(|(comparison, guard)| Release { comparison, guard });
    let workspace = || Ok::<_, PlanError>(FsWorkspace::new(checkout_root(args.repo.as_deref())?));
    let outcome = match (&args.list, &args.open_work) {
        (Some(path), _) => {
            let stored = read_file(path)?;
            let event = args.event.as_deref().unwrap_or_default();
            let started = start_list(&stored, event, args.all_environments, today, args.resolved_plan)?;
            match release {
                Some(release) => record_release(started, release, &workspace()?, &ProcessTools, today, args.resolved_plan)?,
                None => started,
            }
        }
        (None, Some(path)) => {
            start_open_work(path, &read_file(path)?, release, &workspace()?, &ProcessTools, today, args.resolved_plan)?
        }
        (None, None) => return Err(PlanError::usage("one of --list and --open-work is required")),
    };
    for line in &outcome.diagnostics {
        eprintln!("{line}");
    }
    if let Some(path) = args.plan_out.as_deref() {
        output::write_plan(path, &outcome.plan)?;
    }
    output::print_document(&outcome.stdout)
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

fn notes_helper(repo: Option<&str>) -> Result<(), PlanError> {
    ci_planner::notes::serve(&checkout_root(repo)?, std::io::stdin().lock(), std::io::stdout().lock())
}

/// The `ci_planner_compatibility` version-1 report a pinned install is
/// checked against, printed as its canonical text on one line.
fn compatibility(json: bool) -> Result<(), PlanError> {
    if !json {
        return Err(PlanError::usage("compatibility prints only JSON: pass --json"));
    }
    let report = PlannerCompatibility::current(
        env!("CARGO_PKG_VERSION"),
        &[RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION],
        RESOLVED_PLAN_SCHEMA_VERSION,
        ci_planner::context::IMPLEMENTATION_SHA256,
    );
    let text = report
        .to_canonical()
        .map_err(|error| PlanError::runtime(format!("the compatibility report is invalid: {error}")))?;
    output::print_line(&text)
}
