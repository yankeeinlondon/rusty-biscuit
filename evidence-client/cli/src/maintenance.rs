//! `promote`, `anchors`, `reuse`, and `retention`: the protected post-merge
//! and maintenance commands. Their protocol is in
//! `evidence-client/docs/cli.md`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::{ArgGroup, Args, Subcommand};
use evidence_client::anchors::{
    AdvanceOutcome, AdvanceRefusal, AnchorAdvance, AnchorResolution, AttemptRefusal, AttemptReport,
    CERTIFICATION_EVENTS, EnvironmentPolicy, RunFacts, anchor_input_document, certify_run, run_jobs,
};
use evidence_client::canonical::{Json, canonical};
use evidence_client::contracts::{CertifiedRequest, Document, EVENTS};
use evidence_client::git_inputs::{GitObjects, ObjectId};
use evidence_client::keys::CellKey;
use evidence_client::promotion::PromotionRequest;
use evidence_client::qualification::Plan;
use evidence_client::retention::{RetentionCertificate, RetentionRequest};
use evidence_client::reuse::{BoundedWait, CheckoutRevisions, POLL_INTERVAL, Validation, check_validation, receipt_name};
use evidence_client::{EvidenceError, RepositoryContext, SystemClock};
use renderable::tree::RenderNode;

use crate::forge::GitHubForge;
use crate::reuse_actions::{GitCheckout, GitHubActions};
use crate::support::{
    NoForge, OutputArgs, Rendered, client, env, heading, paragraph, parse, read, reasons, refuse_read_only, require_r2,
    run, strong,
};

/// Where the environment table is read, relative to `--repo`.
const ENVIRONMENTS_PATH: &str = ".github/ci/environments.json";

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Promote merged pull requests' evidence into main at an admitted head.
    Promote(PromoteArgs),
}

#[derive(Args, Debug)]
pub struct PromoteArgs {
    /// The admitted main head to promote up to.
    #[arg(long, value_name = "SHA")]
    head: String,
    /// The head's canonical resolved plan.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// A cell to promote, `package/environment/gate`; repeat for more. Every
    /// plan cell when absent.
    #[arg(long = "cell", value_name = "CELL")]
    cells: Vec<String>,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Subcommand, Debug)]
pub enum AnchorsCommand {
    /// Resolve every environment's coverage anchor (the planner's
    /// `--anchors` input, as `reuse_validation.py nightly-anchors` printed).
    Read(AnchorsReadArgs),
    /// Report prior scheduled runs without treating them as durable coverage.
    Historical { #[arg(long, default_value = ".")] repo: PathBuf },
    /// Certify a run's per-environment coverage and advance its anchors.
    Certify(AnchorsCertifyArgs),
}

#[derive(Args, Debug)]
pub struct AnchorsReadArgs {
    /// A resolved plan whose `head` is the head to anchor; the checkout's
    /// `HEAD` when absent.
    #[arg(long, value_name = "FILE")]
    plan: Option<PathBuf>,
    /// Anchor the environments this event plans cells for.
    #[arg(long, default_value = "push")]
    event: String,
    /// The checkout whose environment table and `HEAD` are read.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

/// Two mutually exclusive input forms. The active form names one exact
/// attempt of a scoped `main` request, whose admission and plan are read
/// from GitHub (`--run-id`, `--attempt`). The legacy fixture form certifies
/// a plan file against the current run's environment and its final gate
/// result (`--plan`, `--gate-result`), for the frozen parity tests.
#[derive(Args, Debug)]
#[command(group(ArgGroup::new("input").required(true).args(["plan", "run_id"])))]
pub struct AnchorsCertifyArgs {
    /// Legacy fixture form: the run's resolved plan.
    #[arg(long, value_name = "FILE", requires = "gate_result", conflicts_with_all = ["run_id", "attempt"])]
    plan: Option<PathBuf>,
    /// Legacy fixture form: the final gate's result; only `success` can
    /// certify.
    #[arg(long, value_name = "RESULT", requires = "plan")]
    gate_result: Option<String>,
    /// The completed CI run to certify.
    #[arg(long, value_name = "ID", requires = "attempt", value_parser = clap::value_parser!(u64).range(1..))]
    run_id: Option<u64>,
    /// The exact attempt of `--run-id` to certify.
    #[arg(long, value_name = "N", requires = "run_id", value_parser = clap::value_parser!(u64).range(1..))]
    attempt: Option<u64>,
    /// Directory the certification artifacts (and, for an attempt,
    /// `outcome.json`) are written under.
    #[arg(long, value_name = "DIR")]
    out: PathBuf,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

#[derive(Subcommand, Debug)]
pub enum ReuseCommand {
    /// Decide whether a push may reuse its pull request's whole run.
    Check(ReuseCheckArgs),
    /// Write a pull request run's whole-run validation receipt.
    Record(ReuseRecordArgs),
}

#[derive(Args, Debug)]
pub struct ReuseCheckArgs {
    /// How long to wait for an unfinished pull request run of the merged head.
    #[arg(long, default_value = "0")]
    wait_minutes: f64,
    /// The checkout of the pushed commit.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct ReuseRecordArgs {
    /// The checkout of the pull request head.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

#[derive(Subcommand, Debug)]
pub enum RetentionCommand {
    /// Classify and certify retention for one closed pull request.
    Certify(RetentionCertifyArgs),
    /// Run a full maintenance sweep.
    Sweep(RetentionSweepArgs),
}

#[derive(Args, Debug)]
pub struct RetentionCertifyArgs {
    /// The closed pull request.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    pull_request: u64,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct RetentionSweepArgs {
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

pub fn dispatch(command: &Command) -> ExitCode {
    let Command::Promote(args) = command;
    run(&args.output, promote(args))
}

pub fn anchors(command: &AnchorsCommand) -> ExitCode {
    match command {
        AnchorsCommand::Read(args) => raw(anchors_read(args)),
        AnchorsCommand::Historical { repo } => raw(anchors_historical(repo)),
        AnchorsCommand::Certify(args) => raw(anchors_certify(args)),
    }
}

pub fn reuse(command: &ReuseCommand) -> ExitCode {
    match command {
        ReuseCommand::Check(args) => raw(reuse_check(args)),
        ReuseCommand::Record(args) => raw(reuse_record(args)),
    }
}

pub fn retention(command: &RetentionCommand) -> ExitCode {
    match command {
        RetentionCommand::Certify(args) => {
            run(&args.output, retain(&args.repo, RetentionRequest::pull_request_closed(context(), args.pull_request)))
        }
        RetentionCommand::Sweep(args) => run(&args.output, retain(&args.repo, RetentionRequest::sweep(context()))),
    }
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn invalid(detail: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(detail.into())
}

/// Runs a command whose stdout is written by the command itself, as the
/// Python it ports wrote it; an error goes to stderr only.
fn raw(work: impl Future<Output = Result<u8, EvidenceError>>) -> ExitCode {
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| EvidenceError::Unavailable(format!("the async runtime: {error}")))
        .and_then(|runtime| runtime.block_on(work));
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "error: {error}");
            ExitCode::from(error.exit_code() as u8)
        }
    }
}

fn required_env(name: &str) -> Result<String, EvidenceError> {
    env(name).filter(|value| !value.is_empty()).ok_or_else(|| invalid(format!("{name} is not set")))
}

/// Python's `json.dumps(value, separators=(",", ":"))`: members in their
/// order, scalars as the canonical writer spells them (ASCII-escaped).
fn compact(value: &Json) -> String {
    match value {
        Json::Array(items) => format!("[{}]", items.iter().map(compact).collect::<Vec<_>>().join(",")),
        Json::Object(object) => {
            let members: Vec<String> = object
                .iter()
                .map(|(name, member)| format!("{}:{}", canonical(&Json::String(name.clone())), compact(member)))
                .collect();
            format!("{{{}}}", members.join(","))
        }
        scalar => canonical(scalar),
    }
}

fn print_line(text: &str) -> Result<(), EvidenceError> {
    let mut stdout = std::io::stdout().lock();
    writeln!(stdout, "{text}")
        .and_then(|()| stdout.flush())
        .map_err(|error| EvidenceError::Unavailable(format!("writing the output: {error}")))
}

fn append(path: &str, text: &str) -> Result<(), EvidenceError> {
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|error| EvidenceError::Unavailable(format!("appending to {path}: {error}")))
}

fn step_summary(text: &str) -> Result<(), EvidenceError> {
    match env("GITHUB_STEP_SUMMARY").filter(|path| !path.is_empty()) {
        Some(path) => append(&path, text),
        None => Ok(()),
    }
}

fn full_sha(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn environment_table(repo: &Path) -> Result<Vec<EnvironmentPolicy>, EvidenceError> {
    let path = repo.join(ENVIRONMENTS_PATH);
    EnvironmentPolicy::table(&read(&path)?, &path.display().to_string())
}

/// The `head` member of a resolved plan file, which must also validate as a
/// plan.
fn plan_head(bytes: &[u8], source: &str) -> Result<ObjectId, EvidenceError> {
    Plan::from_bytes(bytes, source)?;
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|error| invalid(format!("{source}: {error}")))?;
    match value.get("head").and_then(serde_json::Value::as_str) {
        Some(head) if full_sha(head) => Ok(ObjectId(head.to_owned())),
        _ => Err(invalid(format!("{source}: /head must be a full lowercase commit ID"))),
    }
}

// --- promote -----------------------------------------------------------------

fn parse_cell(text: &str) -> Result<CellKey, EvidenceError> {
    match text.split('/').collect::<Vec<_>>()[..] {
        [package, environment, gate] if [package, environment, gate].iter().all(|part| !part.is_empty()) => {
            Ok(CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() })
        }
        _ => Err(invalid(format!("--cell {text:?} is not package/environment/gate"))),
    }
}

async fn promote(args: &PromoteArgs) -> Result<(Rendered, u8), EvidenceError> {
    let plan = read(&args.plan)?;
    let source = args.plan.display().to_string();
    let head = ObjectId(args.head.clone());
    let request = if args.cells.is_empty() {
        PromotionRequest::every_cell(context(), head, &plan, &source)?
    } else {
        let cells = args.cells.iter().map(|cell| parse_cell(cell)).collect::<Result<Vec<_>, _>>()?;
        PromotionRequest::new(context(), head, &plan, &source, cells)?
    };
    let forge = GitHubForge::from_env(&context().full_name, env)?;
    refuse_read_only("promote")?;
    require_r2("promote").await?;
    let client = client(&args.repo, Arc::new(forge))?;
    let boundary = client.promote(&request).await?;
    let text = boundary
        .to_canonical()
        .map_err(|error| EvidenceError::Integrity(format!("the promotion boundary does not validate: {error}")))?;
    let missed = boundary.missed().count();
    let prose = vec![
        heading(format!("Promotion boundary at {}", boundary.head)),
        paragraph(vec![RenderNode::text(format!(
            "{} merged pull requests, {} cells, {} with nothing promoted.",
            boundary.pull_requests.len(),
            boundary.cells.len(),
            missed
        ))]),
    ];
    Ok((Rendered { data: parse(&text)?, prose }, 0))
}

// --- anchors -------------------------------------------------------------------

async fn anchors_historical(repo: &Path) -> Result<u8, EvidenceError> {
    let repository = context();
    let actions = crate::actions::GitHubActions::from_env(&repository.full_name, env)?;
    let git = evidence_client::git_inputs::GixObjects::open(repo)?;
    let head = GitCheckout { repo: repo.to_path_buf() }.revision("HEAD").await?;
    let anchors = evidence_client::anchors::historical_anchors(&actions, &actions, &git, &repository, &head).await?;
    let report: Vec<_> = anchors.into_iter().map(|anchor| serde_json::json!({
        "head": anchor.head.0, "run_id": anchor.run_id, "environments": anchor.environments, "covered_cells": null,
    })).collect();
    print_line(&serde_json::Value::Array(report).to_string())?;
    Ok(0)
}

async fn anchors_read(args: &AnchorsReadArgs) -> Result<u8, EvidenceError> {
    if !EVENTS.contains(&args.event.as_str()) {
        return Err(invalid(format!("--event {:?} is not one of {}", args.event, EVENTS.join(", "))));
    }
    let table = environment_table(&args.repo)?;
    let head = match &args.plan {
        Some(plan) => plan_head(&read(plan)?, &plan.display().to_string())?,
        None => GitCheckout { repo: args.repo.clone() }.revision("HEAD").await?,
    };
    let environments: Vec<EnvironmentPolicy> = table.into_iter().filter(|row| row.plans_for(&args.event)).collect();
    require_r2("anchors read").await?;
    let client = client(&args.repo, Arc::new(NoForge))?;
    let resolutions = client.resolve_anchors(&head, &environments).await?;
    print_line(&compact(&anchor_input_document(&resolutions)))?;
    let summary = anchors_summary(&resolutions);
    let _ = writeln!(std::io::stderr(), "{summary}");
    step_summary(&format!("## Coverage anchors\n\n{summary}\n"))?;
    Ok(0)
}

/// `nightly_anchors_summary`: one line per environment.
fn anchors_summary(resolutions: &[AnchorResolution]) -> String {
    resolutions
        .iter()
        .map(|resolution| match resolution {
            AnchorResolution::Anchored(anchored) => format!(
                "- `{}`: since {} (run {}) — certified-ancestor",
                anchored.environment,
                &anchored.head.0[..9],
                anchored.certification.run_id
            ),
            AnchorResolution::FullRecovery { environment, reason } => {
                format!("- `{environment}`: the full gated workspace — {}", reason.code())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn positive_env(name: &str) -> Result<u64, EvidenceError> {
    match required_env(name)?.parse::<u64>() {
        Ok(value) if value >= 1 => Ok(value),
        _ => Err(invalid(format!("{name} must be a positive integer"))),
    }
}

async fn anchors_certify(args: &AnchorsCertifyArgs) -> Result<u8, EvidenceError> {
    match (args.run_id, args.attempt, &args.plan, &args.gate_result) {
        (Some(run_id), Some(attempt), None, None) => anchors_certify_attempt(args, run_id, attempt).await,
        (None, None, Some(plan), Some(gate_result)) => anchors_certify_plan(args, plan, gate_result).await,
        _ => Err(invalid("anchors certify takes --run-id with --attempt, or --plan with --gate-result")),
    }
}

/// The file under `--out` describing every environment's outcome.
const OUTCOME_FILE: &str = "outcome.json";
/// Exit status of an attempt that is not a validated scoped request.
const EXIT_NOT_SCOPED: u8 = 1;

/// The active form: certify exactly `attempt` of run `run_id`.
///
/// A globally invalid attempt writes no certification and advances no
/// anchor; `outcome.json` still records `scoped_request: false` and why, so
/// the caller reads one document either way. The exit status is 0 once the
/// environments were evaluated (refusals and blocks included), 1 for an
/// attempt that is not a validated scoped request, and 7 when GitHub, Git, or
/// the store could not answer or any environment's evaluation or write failed
/// (after every environment was attempted).
async fn anchors_certify_attempt(args: &AnchorsCertifyArgs, run_id: u64, attempt: u64) -> Result<u8, EvidenceError> {
    let context = context();
    let repository = required_env("GITHUB_REPOSITORY")?;
    if repository != context.full_name {
        return Err(invalid(format!("GITHUB_REPOSITORY is {repository}; only {} certifies coverage", context.full_name)));
    }
    refuse_read_only("anchors certify")?;
    crate::support::require_live_r2("anchors certify").await?;
    let actions = crate::actions::GitHubActions::from_env(&repository, env)?;
    let git = evidence_client::git_inputs::GixObjects::open(&args.repo)?;
    let client = client(&args.repo, Arc::new(NoForge))?;
    let (report, code) = match client.validate_attempt(&actions, run_id, attempt).await {
        Err(refusal) => {
            let code = match refusal {
                AttemptRefusal::Refused(_) => EXIT_NOT_SCOPED,
                AttemptRefusal::Unavailable(_) => EvidenceError::Unavailable(String::new()).exit_code() as u8,
            };
            (AttemptReport::refused(run_id, attempt, &refusal), code)
        }
        Ok(validated) => match table_at(&git, &validated.head).await {
            Ok(table) => {
                let report = client.certify_attempt(&actions, &validated, &table).await;
                let code = if report.errored() { EvidenceError::Unavailable(String::new()).exit_code() as u8 } else { 0 };
                (report, code)
            }
            Err(error) => {
                let mut report = client.certify_attempt(&actions, &validated, &[]).await;
                report.reasons.push(error.to_string());
                (report, error.exit_code() as u8)
            }
        },
    };
    write_outcome(&args.out, &report)?;
    if let Some(path) = env("GITHUB_OUTPUT").filter(|path| !path.is_empty()) {
        append(&path, &format!("scoped_request={}\n", report.scoped_request))?;
    }
    print_line(&outcome_line(&report))?;
    let lines = outcome_lines(&report);
    let _ = writeln!(std::io::stderr(), "{lines}");
    step_summary(&format!("## Coverage anchors certified\n\n{lines}\n"))?;
    Ok(code)
}

/// The environment table at `head`, as committed there.
async fn table_at(git: &dyn GitObjects, head: &ObjectId) -> Result<Vec<EnvironmentPolicy>, EvidenceError> {
    let entry = git
        .tree_entry(head, ENVIRONMENTS_PATH)
        .await?
        .filter(|entry| entry.mode.starts_with("100"))
        .ok_or_else(|| invalid(format!("{}:{ENVIRONMENTS_PATH} is absent", head.0)))?;
    let policy = git.blob(&entry.id).await?.ok_or_else(|| invalid(format!("{}:{ENVIRONMENTS_PATH} is unreadable", head.0)))?;
    EnvironmentPolicy::table(&policy, ENVIRONMENTS_PATH)
}

/// Each environment's certification as `DIR/<name>/certification.json`,
/// then `DIR/outcome.json`.
fn write_outcome(out: &Path, report: &AttemptReport) -> Result<(), EvidenceError> {
    let unavailable = |path: &Path, error: std::io::Error| EvidenceError::Unavailable(format!("writing {}: {error}", path.display()));
    for artifact in report.environments.iter().filter_map(|environment| environment.certification.as_ref()) {
        let directory = out.join(&artifact.name);
        std::fs::create_dir_all(&directory)
            .and_then(|()| std::fs::write(directory.join("certification.json"), &artifact.bytes))
            .map_err(|error| unavailable(&directory, error))?;
    }
    std::fs::create_dir_all(out).map_err(|error| unavailable(out, error))?;
    let path = out.join(OUTCOME_FILE);
    std::fs::write(&path, canonical(&report.to_json())).map_err(|error| unavailable(&path, error))
}

/// One line: the request and each environment's outcome.
fn outcome_line(report: &AttemptReport) -> String {
    let request = if report.scoped_request { "validated scoped request" } else { "not a validated scoped request" };
    let environments: Vec<String> = report
        .environments
        .iter()
        .map(|environment| format!("{} {}", environment.environment, environment.outcome.as_str()))
        .collect();
    let detail = if environments.is_empty() { report.reasons.join("; ") } else { environments.join(", ") };
    format!("run {} attempt {}: {request}: {detail}", report.run_id, report.attempt)
}

fn outcome_lines(report: &AttemptReport) -> String {
    if report.environments.is_empty() {
        return format!("- not certified: {}", report.reasons.join("; "));
    }
    report
        .environments
        .iter()
        .map(|environment| {
            let why = if environment.reasons.is_empty() { String::new() } else { format!(" ({})", environment.reasons.join("; ")) };
            format!("- `{}`: {}{why}", environment.environment, environment.outcome.as_str())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The legacy fixture form: certify `path` for this run with `gate_result`.
async fn anchors_certify_plan(args: &AnchorsCertifyArgs, path: &Path, gate_result: &str) -> Result<u8, EvidenceError> {
    let git = evidence_client::git_inputs::GixObjects::open(&args.repo)?;
    let repository = required_env("GITHUB_REPOSITORY")?;
    let plan = read(path)?;
    let source = path.display().to_string();
    let head = plan_head(&plan, &source)?;
    let table = environment_table(&args.repo)?;
    let run_id = positive_env("GITHUB_RUN_ID")?;
    let attempt = positive_env("GITHUB_RUN_ATTEMPT")?;
    let event = required_env("GITHUB_EVENT_NAME")?;
    if !CERTIFICATION_EVENTS.contains(&event.as_str()) {
        return Err(invalid(format!(
            "GITHUB_EVENT_NAME is {event:?}; only {} runs certify coverage", CERTIFICATION_EVENTS.join(", ")
        )));
    }
    let actions = GitHubActions::from_env(env)?;
    refuse_read_only("anchors certify")?;
    crate::support::require_live_r2("anchors certify").await?;
    let tree = git.commit_tree(&head).await?
        .ok_or_else(|| invalid(format!("{source}: the head {} is not a commit of {}", head.0, args.repo.display())))?;
    let jobs = run_jobs(&actions, &repository, run_id).await?;
    let run = RunFacts { run_id, attempt, head: head.0, tree: tree.0 };
    let artifacts = certify_run(&plan, &source, &run, &event, &table, &jobs, gate_result == "success")?;
    let mut written = Vec::with_capacity(artifacts.len());
    for artifact in &artifacts {
        let directory = args.out.join(&artifact.name);
        std::fs::create_dir_all(&directory)
            .and_then(|()| std::fs::write(directory.join("certification.json"), &artifact.bytes))
            .map_err(|error| EvidenceError::Unavailable(format!("writing {}: {error}", directory.display())))?;
        written.push(format!(
            "{{\"environment\":{},\"name\":{},\"certified\":{}}}",
            canonical(&Json::string(&artifact.environment)),
            canonical(&Json::string(&artifact.name)),
            artifact.certified
        ));
    }
    print_line(&format!("[{}]", written.join(",")))?;

    let client = client(&args.repo, Arc::new(NoForge))?;
    let mut lines = Vec::with_capacity(artifacts.len());
    for artifact in artifacts {
        crate::support::require_live_r2("anchors certify").await?;
        let environment = table
            .iter()
            .find(|row| row.name == artifact.environment)
            .cloned()
            .ok_or_else(|| invalid(format!("{} is not in {ENVIRONMENTS_PATH}", artifact.environment)))?;
        let report =
            client.advance_anchor(&AnchorAdvance { environment, certification: artifact.bytes, plan: plan.clone() }).await?;
        lines.push(format!("- `{}`: {}", artifact.environment, advance_summary(&report.outcome)));
        lines.extend(report.history.iter().map(|interruption| format!("  - {interruption}")));
    }
    let summary = lines.join("\n");
    let _ = writeln!(std::io::stderr(), "{summary}");
    step_summary(&format!("## Coverage anchors advanced\n\n{summary}\n"))?;
    Ok(0)
}

fn advance_summary(outcome: &AdvanceOutcome) -> String {
    match outcome {
        AdvanceOutcome::Created { envelope, .. } => format!("created at {}", envelope.head),
        AdvanceOutcome::Advanced { previous: Some(previous), envelope, .. } => {
            format!("advanced from {} to {}", previous.0, envelope.head)
        }
        AdvanceOutcome::Advanced { previous: None, envelope, .. } => {
            format!("replaced an anchor that did not validate, at {}", envelope.head)
        }
        AdvanceOutcome::Unchanged { envelope, .. } => format!("unchanged at {}", envelope.head),
        AdvanceOutcome::Refused(refusal) => format!(
            "not advanced: {}",
            match refusal {
                AdvanceRefusal::NotCertified(why) => format!("not certified ({why})"),
                AdvanceRefusal::EvidenceNotQualified(cells) => format!(
                    "{} covered cells have no qualifying evidence on main: {}",
                    cells.len(),
                    cells
                        .iter()
                        .map(|decision| format!("{}/{}", decision.cell.package, decision.cell.gate))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                AdvanceRefusal::OlderHead { current } => format!("the anchor is already at the newer {}", current.0),
                AdvanceRefusal::Diverged { current } => format!("the anchor's {} is not an ancestor", current.0),
                AdvanceRefusal::AncestryUnknown { current } => {
                    format!("Git cannot order this head and the anchor's {}", current.0)
                }
            }
        ),
    }
}

// --- reuse ------------------------------------------------------------------------

/// The event payload at `GITHUB_EVENT_PATH`: a JSON object.
fn event_payload() -> Result<serde_json::Value, EvidenceError> {
    let path = required_env("GITHUB_EVENT_PATH")?;
    let bytes = read(Path::new(&path))?;
    match serde_json::from_slice::<serde_json::Value>(&bytes) {
        Ok(value) if value.is_object() => Ok(value),
        Ok(_) => Err(invalid(format!("{path}: the event payload is not an object"))),
        Err(error) => Err(invalid(format!("{path}: {error}"))),
    }
}

async fn reuse_check(args: &ReuseCheckArgs) -> Result<u8, EvidenceError> {
    if !(args.wait_minutes.is_finite() && args.wait_minutes >= 0.0) {
        return Err(invalid("--wait-minutes must be a non-negative number"));
    }
    let event = event_payload()?;
    let sha = required_env("GITHUB_SHA")?;
    let event_name = required_env("GITHUB_EVENT_NAME")?;
    let git_ref = required_env("GITHUB_REF")?;
    let repository = required_env("GITHUB_REPOSITORY")?;
    let output = required_env("GITHUB_OUTPUT")?;
    let actions = GitHubActions::from_env(env)?;
    let checkout = GitCheckout { repo: args.repo.clone() };
    let sleep: evidence_client::storage::r2::Sleeper = Arc::new(|duration| Box::pin(tokio::time::sleep(duration)));
    let mut wait = BoundedWait::new(
        Arc::new(SystemClock),
        sleep,
        Duration::from_secs_f64(args.wait_minutes * 60.0),
        POLL_INTERVAL,
    );
    // A `before` that is absent or not a string cannot match a receipt;
    // `check_validation` reads that as "verify nothing, run normal CI".
    let before = event.get("before").and_then(serde_json::Value::as_str);
    let Validation { run_id, reason } =
        check_validation(&event_name, &git_ref, before, &repository, &sha, &checkout, &actions, &mut wait).await;
    let id = run_id.map(|id| id.to_string()).unwrap_or_default();
    append(&output, &format!("reuse={}\nrun_id={id}\n", run_id.is_some()))?;
    let mut summary = format!("## PR validation reuse\n\n{}\n", reason.message());
    if run_id.is_some() {
        let server = env("GITHUB_SERVER_URL").unwrap_or_else(|| "https://github.com".to_owned());
        summary.push_str(&format!("\n[Original validation]({server}/{repository}/actions/runs/{id})\n"));
        if let Ok(tree) = checkout.revision("HEAD^{tree}").await {
            summary.push_str(&format!("\nGit tree: `{}`\n", tree.0));
        }
    }
    step_summary(&summary)?;
    Ok(0)
}

const EXIT_NOT_RECORDED: u8 = 1;

async fn reuse_record(args: &ReuseRecordArgs) -> Result<u8, EvidenceError> {
    let event = event_payload()?;
    let output = required_env("GITHUB_OUTPUT")?;
    let sha = |side: &str| {
        event
            .pointer(&format!("/pull_request/{side}/sha"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| invalid(format!("the event has no pull_request.{side}.sha; only a pull request run records a receipt")))
    };
    let (base, head) = (sha("base")?, sha("head")?);
    let checkout = GitCheckout { repo: args.repo.clone() };
    if checkout.revision("HEAD").await?.0 != head {
        let _ = writeln!(std::io::stderr(), "error: PR checkout does not match the pull request head");
        return Ok(EXIT_NOT_RECORDED);
    }
    let name = receipt_name(&checkout.revision("HEAD^{tree}").await?.0, &base, &head)?;
    std::fs::write("ci-validation.txt", format!("{name}\n"))
        .map_err(|error| EvidenceError::Unavailable(format!("writing ci-validation.txt: {error}")))?;
    append(&output, &format!("receipt={name}\n"))?;
    Ok(0)
}

// --- retention ----------------------------------------------------------------------

async fn retain(repo: &Path, request: RetentionRequest) -> Result<(Rendered, u8), EvidenceError> {
    let forge = GitHubForge::from_env(&context().full_name, env)?;
    let operation = match request.kind {
        evidence_client::retention::RetentionKind::Sweep => "retention sweep",
        evidence_client::retention::RetentionKind::PullRequestClosed { .. } => "retention certify",
    };
    refuse_read_only(operation)?;
    require_r2(operation).await?;
    let client = client(repo, Arc::new(forge))?;
    let certificate = client.certify_retention(&request).await?;
    Ok((retention_output(&certificate), 0))
}

fn retention_output(certificate: &RetentionCertificate) -> Rendered {
    let request = match certificate.request {
        CertifiedRequest::Sweep => serde_json::json!({"kind": "sweep"}),
        CertifiedRequest::PullRequestClosed { number, merged } => {
            serde_json::json!({"kind": "pull_request_closed", "number": number, "merged": merged})
        }
    };
    let plans = match &certificate.plans {
        None => serde_json::json!({"covered": false}),
        Some(plans) => serde_json::json!({
            "covered": true,
            "withheld": plans.withheld,
            "lookups": {
                "retained": plans.lookups.retained,
                "superseded": plans.lookups.superseded,
                "protected": plans.lookups.protected,
                "deleted": plans.lookups.deleted,
            },
            "bytes": {
                "cited": plans.bytes.cited,
                "unreferenced": plans.bytes.unreferenced,
                "protected": plans.bytes.protected,
                "deleted": plans.bytes.deleted,
            },
            "conflicts": plans.conflicts,
        }),
    };
    let data = serde_json::json!({
        "kind": "retention_run",
        "schema_version": 2,
        "certificate": certificate.key.0,
        "request": request,
        "time": certificate.time,
        "rounds": certificate.rounds,
        "complete": certificate.complete,
        "cancelled": certificate.cancelled,
        "counts": {
            "consulted": certificate.consulted.len(),
            "preserved": certificate.preserved.len(),
            "compacted": certificate.compacted.len(),
            "sealed": certificate.sealed.len(),
            "deleted": certificate.deleted.len(),
        },
        "sweep": certificate.sweep.as_ref().map(|key| key.0.clone()),
        "plans": plans,
    });
    let mut prose = vec![
        heading(format!("Retention certificate {}", certificate.key.0)),
        paragraph(vec![
            strong(if certificate.complete { "Complete. " } else { "Incomplete. " }),
            RenderNode::text(format!(
                "{} consulted, {} preserved, {} compacted, {} sealed, {} deleted.",
                certificate.consulted.len(),
                certificate.preserved.len(),
                certificate.compacted.len(),
                certificate.sealed.len(),
                certificate.deleted.len()
            )),
        ]),
    ];
    prose.extend(reasons(&certificate.cancelled));
    if let Some(plans) = &certificate.plans {
        prose.push(paragraph(vec![
            strong("Plans covered. "),
            RenderNode::text(format!(
                "Lookups: {} retained, {} superseded, {} protected, {} deleted. Plan bytes: {} cited, {} unreferenced, {} protected, {} deleted. {} conflict markers kept.",
                plans.lookups.retained,
                plans.lookups.superseded,
                plans.lookups.protected,
                plans.lookups.deleted,
                plans.bytes.cited,
                plans.bytes.unreferenced,
                plans.bytes.protected,
                plans.bytes.deleted,
                plans.conflicts
            )),
        ]));
        prose.extend(reasons(&plans.withheld));
    }
    Rendered { data, prose }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_keeps_member_order_and_escapes_like_python() {
        let value = evidence_client::canonical::load_strict("{\"b\":1,\"a\":[\"\u{e9}\",null,true]}".as_bytes(), 1024).expect("loads");
        assert_eq!(compact(&value), r#"{"b":1,"a":["\u00e9",null,true]}"#);
    }

    #[test]
    fn a_cell_is_package_environment_gate() {
        assert_eq!(parse_cell("alpha/ubuntu-latest/L1").expect("parses").gate, "L1");
        for bad in ["alpha/ubuntu-latest", "alpha//L1", "a/b/c/d"] {
            assert!(matches!(parse_cell(bad), Err(EvidenceError::InvalidInput(_))), "{bad}");
        }
    }
}
