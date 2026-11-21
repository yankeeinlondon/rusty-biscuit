//! `promote`, `anchors`, `reuse`, and `retention`: the protected post-merge
//! and maintenance commands. Their protocol is in
//! `evidence-client/docs/cli.md`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::{Args, Subcommand};
use evidence_client::anchors::{
    AdvanceOutcome, AdvanceRefusal, AnchorAdvance, AnchorResolution, CERTIFICATION_EVENTS, EnvironmentPolicy,
    RunFacts, anchor_input_document, certify_run, run_jobs,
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

#[derive(Args, Debug)]
pub struct AnchorsCertifyArgs {
    /// The run's resolved plan.
    #[arg(long, value_name = "FILE")]
    plan: Option<PathBuf>,
    /// Validate the resolved plan from this exact completed CI run.
    #[arg(long, conflicts_with = "plan", required_unless_present = "plan", requires = "source_attempt")]
    source_run: Option<u64>,
    #[arg(long, requires = "source_run")]
    source_attempt: Option<u64>,
    /// Directory the certification artifacts are written under.
    #[arg(long, value_name = "DIR")]
    out: PathBuf,
    /// The final gate's result; only `success` can certify.
    #[arg(long, default_value = "failure")]
    gate_result: String,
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

fn environment_table(repo: &Path) -> Result<Vec<EnvironmentPolicy>, EvidenceError> {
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
    let table;
    let plan;
    let artifacts;
    let git = evidence_client::git_inputs::GixObjects::open(&args.repo)?;
    let repository = required_env("GITHUB_REPOSITORY")?;
    if let Some(run_id) = args.source_run {
        let attempt = args.source_attempt.expect("required by clap");
        let context = context();
        if repository != context.full_name {
            return Err(invalid("the source run must belong to the canonical repository".to_owned()));
        }
        refuse_read_only("anchors certify")?;
        crate::support::require_live_r2("anchors certify").await?;
        let actions = crate::actions::GitHubActions::from_env(&repository, env)?;
        let collected = evidence_client::hosted::collect_run(&actions, &context, &git, run_id, Some(attempt)).await
            .map_err(|error| EvidenceError::Unavailable(format!("cannot certify run {run_id}/{attempt}: {error:?}")))?;
        if collected.scope != evidence_client::Scope::Main {
            return Err(invalid("only verified main runs certify coverage".to_owned()));
        }
        let witnessed = collected.observed_passes()?;
        let Some(verified_plan) = collected.plan_bytes else { return Ok(0) };
        plan = verified_plan;
        let head = ObjectId(collected.head);
        let entry = git.tree_entry(&head, ENVIRONMENTS_PATH).await?
            .filter(|entry| entry.mode.starts_with("100"))
            .ok_or_else(|| invalid(format!("{}:{ENVIRONMENTS_PATH} is absent", head.0)))?;
        let policy = git.blob(&entry.id).await?
            .ok_or_else(|| invalid(format!("{}:{ENVIRONMENTS_PATH} is unreadable", head.0)))?;
        table = EnvironmentPolicy::table(&policy, ENVIRONMENTS_PATH)?;
        let jobs = evidence_client::anchors::attempt_jobs(&actions, &repository, run_id, attempt).await?;
        let run = RunFacts { run_id, attempt, head: head.0, tree: collected.tree.0 };
        artifacts = evidence_client::anchors::certify_protected_run(&plan, "ci-resolved-plan", &run, &collected.run.event, &table, &jobs, &witnessed)?;
    } else {
        let path = args.plan.as_ref().expect("required by clap");
        plan = read(path)?;
        let source = path.display().to_string();
        let head = plan_head(&plan, &source)?;
        table = environment_table(&args.repo)?;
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
        artifacts = certify_run(&plan, &source, &run, &event, &table, &jobs, args.gate_result == "success")?;
    }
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
        let outcome =
            client.advance_anchor(&AnchorAdvance { environment, certification: artifact.bytes, plan: plan.clone() }).await?;
        lines.push(format!("- `{}`: {}", artifact.environment, advance_summary(&outcome)));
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
    let data = serde_json::json!({
        "kind": "retention_run",
        "schema_version": 1,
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
