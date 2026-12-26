//! `failure-report`: the OS failure reports of `main`. `preview` is the
//! public, read-only evaluation of one head; `evaluate`, `check-publication`,
//! and `publish` are the steps of the trusted reporter workflow
//! (`.github/workflows/os-failure-reports.yml`). Their behavior is in
//! `evidence-client/docs/failure-reports.md`, their protocol and exit codes
//! in `evidence-client/docs/cli.md`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use async_trait::async_trait;
use clap::{Args, Subcommand};
use evidence_client::canonical::{Json, load_strict};
use evidence_client::contracts::Document as _;
use evidence_client::failure_reports::proposal::PROPOSAL_FILE;
use evidence_client::failure_reports::render::{ArtifactLink, RenderContext, job_summary, preview_files};
use evidence_client::failure_reports::{
    DeliveryOutcome, DeliveryRequest, DeliveryResult, EnvironmentReport, FailureReportRequest, Identities, ProposalArtifact,
    ProposalContext, PullState, ReportEnvironment, ReportForge, ReportProposal, Revalidate, RunAttempt, Step, Trigger,
    TriggerEvent, TriggerMode, deliver, load_state,
};
use evidence_client::git_inputs::{GitObjects as _, GixObjects, ObjectId};
use evidence_client::hosted::{ArtifactFacts, RunArtifacts, WORKFLOW_FILE, archive_members, list_artifacts, workflow_path};
use evidence_client::keys::Keys;
use evidence_client::run_records::contracts::{INGESTION_WORKFLOW_PATH, IngestionSource, SOURCE_ARTIFACT, SOURCE_MEMBER};
use evidence_client::storage::meter::{ReadCounts, ReadMeter};
use evidence_client::{EvidenceClient, EvidenceError, RepositoryContext, Services, SystemClock};
use renderable::tree::RenderNode;
use serde_json::{Value, json};

use crate::actions::GitHubActions;
use crate::forge::{GitHubReportForge, ReportForgeOptions, ReportForgeSettings};
use crate::support::{NoForge, OutputArgs, Rendered, env, heading, paragraph, reasons, require_live_r2, require_r2, run, store, strong};

/// The refs a fresh pin of `main` reads, in order.
const MAIN_REFS: [&str; 2] = ["refs/remotes/origin/main", "refs/heads/main"];

/// The run-level summary beside the per-environment directories.
const JOB_SUMMARY: &str = "summary.md";

/// The digest file beside `proposal.json`: the proposal's
/// `content_digest`, as `evaluate` wrote it.
pub const PROPOSAL_DIGEST: &str = "proposal.sha256";
/// `check-publication` and `publish`: publication must not proceed.
const EXIT_REFUSED: u8 = 1;
/// `check-publication` and `publish`: publication is disabled, so this run
/// is a read-only evaluation. A disabled resume is refused instead.
const EXIT_DISABLED: u8 = 3;

const ENABLED: &str = "OS_FAILURE_REPORTS_ENABLED";
const APP_TOKEN: &str = "OS_FAILURE_REPORTS_APP_TOKEN";
const BOT_LOGIN: &str = "OS_FAILURE_REPORTS_BOT_LOGIN";
/// The reporter's evaluation artifact, suffixed with the run attempt.
const REPORT_ARTIFACT: &str = "os-failure-report";
const EVENT_LIMIT: usize = 16 * 1024 * 1024;
const SOURCE_LIMIT: u64 = 1024 * 1024;
const DISPATCH_INPUTS: [&str; 4] = ["mode", "environment", "head", "closed_pr"];

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Evaluate the failure report of a `main` head and write its preview
    /// files; reads evidence only, never writes to R2, Git, or GitHub.
    Preview(PreviewArgs),
    /// The reporter workflow's evaluation: validate the event in
    /// `--event-file`, evaluate current `main`, and write the report files,
    /// plus `proposal.json` for a run that may publish.
    Evaluate(EvaluateArgs),
    /// Read-only: whether `--proposal` may be published now. Exit 0 yes, 1
    /// refused, 3 publication disabled.
    CheckPublication(ProposalArgs),
    /// Workflow only: publish `--proposal` as one draft pull request and
    /// comment per environment, rechecking before every write.
    Publish(ProposalArgs),
}

#[derive(Args, Debug)]
pub struct EvaluateArgs {
    /// The workflow's event payload (`$GITHUB_EVENT_PATH`).
    #[arg(long, value_name = "FILE")]
    event_file: PathBuf,
    /// The default-branch checkout whose object database holds `main`.
    #[arg(long, value_name = "PATH")]
    repo: PathBuf,
    /// The directory the report files and proposal are written to.
    #[arg(long, value_name = "DIR")]
    out: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct ProposalArgs {
    /// The `proposal.json` this run's `evaluate` wrote; `proposal.sha256`
    /// must be beside it.
    #[arg(long, value_name = "FILE")]
    proposal: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct PreviewArgs {
    /// The repository whose object database holds the head. Default: the
    /// repository containing the current directory.
    #[arg(long, value_name = "PATH")]
    repo: Option<PathBuf>,
    /// The `main` head to evaluate (40 hex). Default: a fresh pin of
    /// `refs/remotes/origin/main`, else `refs/heads/main`.
    #[arg(long, value_parser = parse_head)]
    head: Option<ObjectId>,
    /// `windows-latest`, `wsl2-ubuntu`, or the slug `windows` or `wsl2`.
    /// Default: both.
    #[arg(long, value_name = "ENV", value_parser = parse_environment)]
    environment: Option<ReportEnvironment>,
    /// The directory the preview files are written to.
    #[arg(long, value_name = "DIR")]
    out: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

fn parse_head(text: &str) -> Result<ObjectId, String> {
    if text.len() == 40 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        Ok(ObjectId(text.to_owned()))
    } else {
        Err(format!("`{text}` is not a commit ID: expected 40 lowercase hexadecimal characters"))
    }
}

fn parse_environment(text: &str) -> Result<ReportEnvironment, String> {
    ReportEnvironment::parse(text).ok_or_else(|| {
        format!("`{text}` is not a reported environment: expected windows-latest, wsl2-ubuntu, windows, or wsl2")
    })
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::Preview(args) => run(&args.output, preview(args)),
        Command::Evaluate(args) => run(&args.output, evaluate(args)),
        Command::CheckPublication(args) => run(&args.output, check_publication(args)),
        Command::Publish(args) => run(&args.output, publish(args)),
    }
}

async fn preview(args: &PreviewArgs) -> Result<(Rendered, u8), EvidenceError> {
    // The authority decides whether R2 holds the evidence at all; under
    // `notes` or `paused` no report is read.
    require_r2("failure-report preview").await?;
    let store = store()?;
    let repo = match &args.repo {
        Some(repo) => repo.clone(),
        None => discover_repo()?,
    };
    let (head, pinned_from) = match &args.head {
        Some(head) => (head.clone(), None),
        None => {
            let (head, name) = pin_main(&repo)?;
            (head, Some(name))
        }
    };
    let meter = Arc::new(ReadMeter::new(Arc::new(store)));
    let services = Services {
        store: meter.clone(),
        git: Arc::new(GixObjects::open(&repo)?),
        forge: Arc::new(NoForge),
        clock: Arc::new(SystemClock),
        local: Arc::new(evidence_client::recording::NativeFiles),
    };
    let client = EvidenceClient::new(RepositoryContext::rusty_biscuit(), services);
    let mut request = FailureReportRequest::new(head.clone());
    if let Some(environment) = args.environment {
        request.environments = vec![environment];
    }
    let evaluation = client.evaluate_failure_report(&request).await?;

    let ctx = RenderContext {
        repository: RepositoryContext::rusty_biscuit().full_name,
        date: today(),
        ..RenderContext::default()
    };
    let mut files: Vec<(String, String)> = evaluation.reports.iter().flat_map(|report| preview_files(report, &ctx)).collect();
    files.push((JOB_SUMMARY.to_owned(), job_summary(&evaluation.reports, &evaluation.events, &ctx)));
    for (path, contents) in &files {
        write(&args.out.join(path), contents)?;
    }

    let data = json!({
        "kind": "failure-report-preview",
        "head": head.0,
        "pinned_from": pinned_from,
        "complete": evaluation.complete,
        "rounds": evaluation.rounds,
        "environments": evaluation.reports.iter().map(environment_data).collect::<Vec<_>>(),
        "events": evaluation.events.iter().map(|event| json!({"subject": event.subject, "detail": event.detail})).collect::<Vec<_>>(),
        "reads": reads_data(meter.counts()),
        "files": files.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(),
        "out": args.out.display().to_string(),
    });
    let mut prose = prose(&evaluation.reports, &head, pinned_from, evaluation.complete, &evaluation.events, &args.out);
    prose.push(paragraph(vec![RenderNode::text(reads_line(meter.counts()))]));
    Ok((Rendered { data, prose }, 0))
}

/// The evaluation's evidence-bucket reads, for the JSON output. A report
/// never writes to the bucket, and the meter refuses any write, so there is
/// no write count to give.
fn reads_data(counts: ReadCounts) -> Value {
    json!({"gets": counts.gets, "heads": counts.heads, "list_pages": counts.list_pages, "bytes": counts.bytes})
}

/// The same reads as one sentence, for the prose output and the run summary.
fn reads_line(counts: ReadCounts) -> String {
    format!(
        "Evidence bucket: {} object reads ({} bytes), {} version checks, and {} listing pages; nothing was written to it.",
        counts.gets, counts.bytes, counts.heads, counts.list_pages
    )
}

/// The repository containing the current directory, by Sniff's discovery.
fn discover_repo() -> Result<PathBuf, EvidenceError> {
    let cwd = std::env::current_dir()
        .map_err(|error| EvidenceError::InvalidInput(format!("the current directory: {error}")))?;
    sniff::filesystem::git::api::repo_root(&cwd)
        .map_err(|error| EvidenceError::InvalidInput(format!("discovering the repository from {}: {error}", cwd.display())))?
        .ok_or_else(|| {
            EvidenceError::InvalidInput(format!("{} is not inside a Git working tree; pass --repo", cwd.display()))
        })
}

/// The commit `main` names now, and the ref it was read from.
fn pin_main(repo: &Path) -> Result<(ObjectId, &'static str), EvidenceError> {
    let git = GixObjects::open(repo)?;
    for name in MAIN_REFS {
        if let Some(head) = git.resolve(name)? {
            return Ok((head, name));
        }
    }
    Err(EvidenceError::InvalidInput(format!(
        "{}: neither {} resolves; fetch main or pass --head",
        repo.display(),
        MAIN_REFS.join(" nor ")
    )))
}

/// Today's date in UTC, `YYYY-MM-DD`.
fn today() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |elapsed| elapsed.as_secs_f64());
    evidence_client::inspection::format_recorded(seconds)[..10].to_owned()
}

fn write(path: &Path, contents: &str) -> Result<(), EvidenceError> {
    let failed = |error: std::io::Error| EvidenceError::Unavailable(format!("writing {}: {error}", path.display()));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(failed)?;
    }
    std::fs::write(path, contents).map_err(failed)
}

fn environment_data(report: &EnvironmentReport) -> Value {
    let count = |active: bool| report.findings.iter().filter(|finding| finding.status.is_active() == active).count();
    json!({
        "environment": report.environment.environment(),
        "verdict": report.verdict.as_str(),
        "active": count(true),
        "inactive": count(false),
        "unverified_work": report.unverified.len(),
        "required_cells": report.required_cells,
        "proven_cells": report.proven_cells,
        "accepted_gaps": report.accepted_gaps,
        "plan_digests": report.plan_digests,
    })
}

fn prose(
    reports: &[EnvironmentReport],
    head: &ObjectId,
    pinned_from: Option<&str>,
    complete: bool,
    events: &[evidence_client::failure_reports::RunEvent],
    out: &Path,
) -> Vec<RenderNode> {
    let text = RenderNode::text;
    let pinned = pinned_from.map_or_else(String::new, |name| format!(", pinned from {name}"));
    let mut nodes = vec![
        heading("Failure report preview".to_owned()),
        paragraph(vec![text(format!("Evaluated main head {}{pinned}.", head.0))]),
    ];
    for report in reports {
        let active = report.active().count();
        nodes.push(paragraph(vec![
            strong(report.environment.title()),
            text(format!(
                ": {}; {active} active finding{}, {} unverified work item{}; {} of {} required cells proven.",
                report.verdict.as_str(),
                if active == 1 { "" } else { "s" },
                report.unverified.len(),
                if report.unverified.len() == 1 { "" } else { "s" },
                report.proven_cells,
                report.required_cells,
            )),
        ]));
    }
    if !complete {
        nodes.push(paragraph(vec![strong("Incomplete"), text(": the evidence was not completely read; see the run events.".to_owned())]));
    }
    for event in events {
        nodes.push(paragraph(vec![strong(&event.subject), text(format!(": {}", event.detail))]));
    }
    nodes.push(paragraph(vec![text(format!("Preview files written to {}.", out.display()))]));
    nodes
}

// --- the reporter workflow ------------------------------------------------------

fn invalid(message: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(message.into())
}

/// A variable the workflow must set, non-empty.
fn required(name: &str) -> Result<String, EvidenceError> {
    env(name).filter(|value| !value.trim().is_empty()).ok_or_else(|| invalid(format!("{name} is not set")))
}

fn positive_decimal(text: &str) -> Option<u64> {
    let valid = !text.is_empty() && text.len() <= 19 && !text.starts_with('0') && text.bytes().all(|byte| byte.is_ascii_digit());
    valid.then(|| text.parse().ok()).flatten()
}

/// This workflow run: `GITHUB_RUN_ID` and `GITHUB_RUN_ATTEMPT`.
fn this_run() -> Result<RunAttempt, EvidenceError> {
    let number = |name: &str| {
        let text = required(name)?;
        positive_decimal(&text).ok_or_else(|| invalid(format!("{name} is not a positive decimal number")))
    };
    Ok(RunAttempt { run_id: number("GITHUB_RUN_ID")?, attempt: number("GITHUB_RUN_ATTEMPT")? })
}

/// `GITHUB_REPOSITORY`, which must be the repository this client serves.
fn repository(context: &RepositoryContext) -> Result<String, EvidenceError> {
    let repository = required("GITHUB_REPOSITORY")?;
    if !repository.eq_ignore_ascii_case(&context.full_name) {
        return Err(invalid(format!("GITHUB_REPOSITORY is {repository}, not {}", context.full_name)));
    }
    Ok(context.full_name.clone())
}

/// What a validated event asks the reporter to do.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Invocation {
    /// `None` for a dispatched preview, which never publishes.
    trigger: Option<Trigger>,
    environments: Vec<ReportEnvironment>,
    /// A preview's `head` input.
    head: Option<ObjectId>,
}

/// A located view of the event payload; every problem names its pointer.
struct Event<'a> {
    value: &'a Json,
    pointer: String,
}

impl<'a> Event<'a> {
    fn member(&self, name: &str) -> Result<Event<'a>, EvidenceError> {
        let pointer = format!("{}/{name}", self.pointer);
        let value = self
            .value
            .as_object()
            .and_then(|object| object.get(name))
            .ok_or_else(|| invalid(format!("the event file: {pointer} is absent")))?;
        Ok(Event { value, pointer })
    }

    fn text(&self, name: &str) -> Result<String, EvidenceError> {
        let member = self.member(name)?;
        member.value.as_str().map(str::to_owned).ok_or_else(|| invalid(format!("the event file: {} must be a string", member.pointer)))
    }

    fn id(&self, name: &str) -> Result<u64, EvidenceError> {
        let member = self.member(name)?;
        member
            .value
            .as_u64()
            .filter(|id| *id > 0)
            .ok_or_else(|| invalid(format!("the event file: {} must be a positive integer", member.pointer)))
    }
}

/// Validates the event envelope GitHub handed the reporter. Refuses
/// anything but a completed `Evidence ingestion` run of this repository (no
/// fork) or a dispatch on `main` with valid inputs.
fn parse_invocation(event_name: &str, bytes: &[u8], context: &RepositoryContext) -> Result<Invocation, EvidenceError> {
    let value = load_strict(bytes, EVENT_LIMIT).map_err(|problem| invalid(format!("the event file is not strict JSON: {problem}")))?;
    let root = Event { value: &value, pointer: String::new() };
    let same_repository = |name: &str, pointer: &str| -> Result<(), EvidenceError> {
        if name.eq_ignore_ascii_case(&context.full_name) {
            Ok(())
        } else {
            Err(invalid(format!("the event file: {pointer} is {name}, not {}", context.full_name)))
        }
    };
    match event_name {
        "workflow_run" => {
            let run = root.member("workflow_run")?;
            if root.text("action")? != "completed" {
                return Err(invalid("the event file: /action must be completed"));
            }
            let path = run.text("path")?;
            if path != INGESTION_WORKFLOW_PATH {
                return Err(invalid(format!("the event file: /workflow_run/path is {path}, not {INGESTION_WORKFLOW_PATH}")));
            }
            let repository = run.member("repository")?;
            same_repository(&repository.text("full_name")?, "/workflow_run/repository/full_name")?;
            if repository.id("id")? != context.repository_id {
                return Err(invalid(format!("the event file: /workflow_run/repository/id is not {}", context.repository_id)));
            }
            same_repository(&run.member("head_repository")?.text("full_name")?, "/workflow_run/head_repository/full_name")?;
            let ingestion = RunAttempt { run_id: run.id("id")?, attempt: run.id("run_attempt")? };
            Ok(Invocation {
                trigger: Some(Trigger { event: TriggerEvent::WorkflowRun, mode: TriggerMode::Automatic, ingestion: Some(ingestion), closed_pr: None }),
                environments: ReportEnvironment::ALL.to_vec(),
                head: None,
            })
        }
        "workflow_dispatch" => {
            let reference = root.text("ref")?;
            if reference != "refs/heads/main" {
                return Err(invalid(format!("the event file: /ref is {reference}; the reporter is dispatched on refs/heads/main only")));
            }
            same_repository(&root.member("repository")?.text("full_name")?, "/repository/full_name")?;
            let inputs = root.member("inputs")?;
            let object = inputs.value.as_object().ok_or_else(|| invalid("the event file: /inputs must be an object"))?;
            for (name, _) in object.iter() {
                let name = name.to_string_lossy();
                if !DISPATCH_INPUTS.contains(&name.as_str()) {
                    return Err(invalid(format!("the event file: /inputs/{name} is not a reporter input")));
                }
            }
            let input = |name: &str| -> Result<Option<String>, EvidenceError> {
                match object.get(name) {
                    None | Some(Json::Null) => Ok(None),
                    Some(value) => value
                        .as_str()
                        .map(|text| Some(text.to_owned()).filter(|text| !text.is_empty()))
                        .ok_or_else(|| invalid(format!("the event file: /inputs/{name} must be a string"))),
                }
            };
            let mode = input("mode")?.ok_or_else(|| invalid("the event file: /inputs/mode is required"))?;
            let environments = match input("environment")?.as_deref().unwrap_or("all") {
                "all" => ReportEnvironment::ALL.to_vec(),
                "windows-latest" => vec![ReportEnvironment::Windows],
                "wsl2-ubuntu" => vec![ReportEnvironment::Wsl2],
                other => return Err(invalid(format!("--environment input {other:?} is not all, windows-latest, or wsl2-ubuntu"))),
            };
            let head = input("head")?
                .map(|head| parse_head(&head).map_err(|error| invalid(format!("the head input: {error}"))))
                .transpose()?;
            let closed_pr = input("closed_pr")?
                .map(|text| positive_decimal(&text).ok_or_else(|| invalid(format!("the closed_pr input {text:?} is not a positive decimal number"))))
                .transpose()?;
            let mode = match mode.as_str() {
                "preview" => None,
                "reconcile" => Some(TriggerMode::Reconcile),
                "resume" => Some(TriggerMode::Resume),
                other => return Err(invalid(format!("the mode input {other:?} is not preview, reconcile, or resume"))),
            };
            if head.is_some() && mode.is_some() {
                return Err(invalid("the head input is accepted by a preview only"));
            }
            if (mode == Some(TriggerMode::Resume)) != closed_pr.is_some() {
                return Err(invalid("the closed_pr input is required for a resume and accepted by a resume only"));
            }
            if mode == Some(TriggerMode::Resume) && environments.len() != 1 {
                return Err(invalid("a resume names one environment, not all"));
            }
            Ok(Invocation {
                trigger: mode.map(|mode| Trigger { event: TriggerEvent::WorkflowDispatch, mode, ingestion: None, closed_pr }),
                environments,
                head,
            })
        }
        other => Err(invalid(format!("GITHUB_EVENT_NAME is {other:?}; the reporter runs on workflow_run or workflow_dispatch"))),
    }
}

/// The reporting forge over the workflow token and, for publication, the
/// App token.
fn report_forge(repository: &str, context: &RepositoryContext, workflow_token: String, app_token: Option<String>) -> Result<GitHubReportForge, EvidenceError> {
    let settings = ReportForgeSettings {
        api: env("GITHUB_API_URL").unwrap_or_else(|| "https://api.github.com".to_owned()),
        repository: repository.to_owned(),
        repository_id: context.repository_id,
        workflow_token,
        app_token,
    };
    GitHubReportForge::new(settings, &ReportForgeOptions::default())
}

/// Values the rendered text must never contain.
fn secrets() -> Vec<String> {
    ["GITHUB_TOKEN", APP_TOKEN, "EVIDENCE_R2_READ_ACCESS_KEY_ID", "EVIDENCE_R2_READ_SECRET_ACCESS_KEY", "EVIDENCE_R2_SECRET_ACCESS_KEY"]
        .iter()
        .filter_map(|name| env(name))
        .filter(|value| value.len() >= 8)
        .collect()
}

fn single_line(text: &str) -> String {
    text.chars().map(|character| if character.is_control() { ' ' } else { character }).collect()
}

/// Checks that `ingestion` read a `push` or `recheck` attempt of `ci.yml`
/// on `main`, by the ingestion run's own source receipt. `Err` says why the
/// run is not attributed.
async fn attribute(repository: &str, context: &RepositoryContext, ingestion: RunAttempt) -> Result<(), String> {
    let actions = GitHubActions::from_env(repository, env).map_err(|error| error.to_string())?;
    let name = format!("{SOURCE_ARTIFACT}-{}", ingestion.attempt);
    let listed = list_artifacts(&actions, ingestion.run_id).await?;
    let artifact = source_artifact(&listed, ingestion)?;
    let archive = actions.download(artifact.id, SOURCE_LIMIT).await.map_err(|error| error.to_string())?;
    let members = archive_members(&archive, SOURCE_LIMIT as usize)?;
    let bytes = match (members.len(), members.get(SOURCE_MEMBER)) {
        (1, Some(bytes)) => bytes,
        _ => return Err(format!("{name} must hold exactly {SOURCE_MEMBER}")),
    };
    let source = IngestionSource::load(bytes).map_err(|error| format!("{name}: {error}"))?;
    attributed(&source, context, ingestion)
}

/// The ingestion run's one unexpired source receipt among `listed`.
fn source_artifact(listed: &[ArtifactFacts], ingestion: RunAttempt) -> Result<&ArtifactFacts, String> {
    let name = format!("{SOURCE_ARTIFACT}-{}", ingestion.attempt);
    let matching: Vec<&ArtifactFacts> = listed.iter().filter(|artifact| artifact.name == name).collect();
    match matching.as_slice() {
        [] => Err(format!("ingestion run {} has no {name} artifact", ingestion.run_id)),
        [one] if one.expired => Err(format!("{name} of ingestion run {} has expired", ingestion.run_id)),
        [one] if one.run_id == ingestion.run_id => Ok(*one),
        [_] => Err(format!("{name} is listed under another run")),
        _ => Err(format!("ingestion run {} has {} artifacts named {name}", ingestion.run_id, matching.len())),
    }
}

/// Whether `source`, the receipt of `ingestion`, read a proved `push` or
/// `recheck` attempt of `ci.yml` on `main`. `Err` says why not.
fn attributed(source: &IngestionSource, context: &RepositoryContext, ingestion: RunAttempt) -> Result<(), String> {
    let name = format!("{SOURCE_ARTIFACT}-{}", ingestion.attempt);
    let ci = format!(".github/workflows/{WORKFLOW_FILE}");
    let problems = [
        (source.repository_id != context.repository_id, format!("names repository {}", source.repository_id)),
        (
            (source.ingestion.run_id, source.ingestion.attempt) != (ingestion.run_id, ingestion.attempt),
            format!("was written by ingestion run {} attempt {}", source.ingestion.run_id, source.ingestion.attempt),
        ),
        (workflow_path(&source.source.workflow_path) != ci, format!("reads {}, not {ci}", source.source.workflow_path)),
        (source.source.head_branch != "main", format!("reads a run on {}, not main", source.source.head_branch)),
        (!matches!(source.source.event.as_str(), "push" | "workflow_dispatch"), format!("reads a {} run", source.source.event)),
        (
            !matches!(source.mode.as_str(), "push" | "recheck") || source.mode_proof.is_none(),
            format!("reads a run whose mode is {}, not a proved push or recheck", source.mode),
        ),
    ];
    match problems.into_iter().find(|(problem, _)| *problem) {
        Some((_, detail)) => Err(format!("{name} {detail}")),
        None => Ok(()),
    }
}

async fn evaluate(args: &EvaluateArgs) -> Result<(Rendered, u8), EvidenceError> {
    let context = RepositoryContext::rusty_biscuit();
    let repository = repository(&context)?;
    let event_name = required("GITHUB_EVENT_NAME")?;
    let invocation = parse_invocation(&event_name, &crate::support::read(&args.event_file)?, &context)?;
    // A run that may publish reads the delivery state, which only the App's
    // signed commits are trusted to hold.
    let publishing = match &invocation.trigger {
        Some(trigger) => Some((trigger.clone(), this_run()?, required(BOT_LOGIN)?, required("GITHUB_TOKEN")?)),
        None => None,
    };
    require_r2("failure-report evaluate").await?;
    let store = store()?;
    let git = GixObjects::open(&args.repo)?;
    let (main, pinned_from) = pin_main(&args.repo)?;
    let head = match &invocation.head {
        Some(head) => {
            if git.is_ancestor(head, &main).await? != Some(true) {
                return Err(invalid(format!("the head input {} is not main ({}) or an ancestor of it", head.0, main.0)));
            }
            head.clone()
        }
        None => main.clone(),
    };

    let mut withheld: Option<String> = None;
    let mut retained = Vec::new();
    if let Some((trigger, _, login, token)) = &publishing {
        if let Some(ingestion) = trigger.ingestion
            && let Err(reason) = attribute(&repository, &context, ingestion).await
        {
            withheld = Some(format!("the ingestion run is not attributed to a push or recheck of main: {reason}"));
        }
        if withheld.is_none() {
            let forge = report_forge(&repository, &context, token.clone(), None)?;
            let identities = Identities::new(login.clone());
            for environment in &invocation.environments {
                match load_state(&forge, &identities, *environment).await {
                    Ok(Some(state)) => retained.extend(state.retained()),
                    Ok(None) => {}
                    Err(reason) => {
                        withheld = Some(format!("the {environment} delivery state could not be read: {reason}"));
                        break;
                    }
                }
            }
        }
    }

    let meter = Arc::new(ReadMeter::new(Arc::new(store)));
    let services = Services {
        store: meter.clone(),
        git: Arc::new(git),
        forge: Arc::new(NoForge),
        clock: Arc::new(SystemClock),
        local: Arc::new(evidence_client::recording::NativeFiles),
    };
    let client = EvidenceClient::new(context.clone(), services);
    let mut request = FailureReportRequest::new(head.clone());
    request.environments = invocation.environments.clone();
    request.retained = retained;
    let evaluation = client.evaluate_failure_report(&request).await?;

    let date = today();
    let ctx = RenderContext { repository: repository.clone(), date: date.clone(), secrets: secrets(), ..RenderContext::default() };
    let mut files: Vec<(String, String)> = evaluation.reports.iter().flat_map(|report| preview_files(report, &ctx)).collect();
    let mut summary = job_summary(&evaluation.reports, &evaluation.events, &ctx);
    let notice = match (&publishing, &withheld) {
        (None, _) => Some("A preview: nothing is published.".to_owned()),
        (Some(_), Some(reason)) => Some(format!("Nothing is published: {}.", single_line(reason))),
        (Some(_), None) => None,
    };
    if let Some(notice) = &notice {
        summary = format!("> **OS failure reports:** {notice}\n\n{summary}");
    }
    summary = format!("{}\n\n{}\n", summary.trim_end(), reads_line(meter.counts()));
    files.push((JOB_SUMMARY.to_owned(), summary));

    let mut proposal_digest = None;
    if let (Some((trigger, evaluator, _, _)), None) = (&publishing, &withheld) {
        let keys = Keys::new(&context);
        let proposal_context = ProposalContext {
            repository: repository.clone(),
            repository_id: context.repository_id,
            trigger: trigger.clone(),
            evaluator: *evaluator,
            artifact: ProposalArtifact {
                run_id: evaluator.run_id,
                name: format!("{REPORT_ARTIFACT}-{}", evaluator.attempt),
                artifact_id: None,
                expires: None,
            },
            date,
            secrets: ctx.secrets.clone(),
            keys: &keys,
        };
        let proposal = ReportProposal::build(&evaluation, &proposal_context)
            .map_err(|error| EvidenceError::Unavailable(format!("the proposal does not validate: {error}")))?;
        let bytes = proposal.to_bytes().map_err(|error| EvidenceError::Unavailable(format!("the proposal: {error}")))?;
        let digest = proposal.content_digest().map_err(|error| EvidenceError::Unavailable(format!("the proposal: {error}")))?;
        files.push((PROPOSAL_FILE.to_owned(), String::from_utf8(bytes).map_err(|_| EvidenceError::Unavailable("the proposal is not UTF-8".to_owned()))?));
        files.push((PROPOSAL_DIGEST.to_owned(), format!("{digest}\n")));
        proposal_digest = Some(digest);
    }
    for (path, contents) in &files {
        write(&args.out.join(path), contents)?;
    }

    let data = json!({
        "kind": "failure-report-evaluation",
        "event": event_name,
        "mode": invocation.trigger.as_ref().map_or("preview", |trigger| trigger.mode.as_str()),
        "head": head.0,
        "pinned_from": pinned_from,
        "complete": evaluation.complete,
        "rounds": evaluation.rounds,
        "environments": evaluation.reports.iter().map(environment_data).collect::<Vec<_>>(),
        "proposal": proposal_digest.as_ref().map(|_| PROPOSAL_FILE),
        "proposal_sha256": proposal_digest,
        "withheld": withheld,
        "reads": reads_data(meter.counts()),
        "files": files.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(),
        "out": args.out.display().to_string(),
    });
    let mut prose = prose(&evaluation.reports, &head, Some(pinned_from), evaluation.complete, &evaluation.events, &args.out);
    prose[0] = heading("Failure report evaluation".to_owned());
    prose.push(paragraph(vec![RenderNode::text(reads_line(meter.counts()))]));
    prose.push(paragraph(vec![match (&proposal_digest, &notice) {
        (Some(digest), _) => RenderNode::text(format!("Wrote {PROPOSAL_FILE} (sha256 {digest}).")),
        (None, Some(notice)) => RenderNode::text(single_line(notice)),
        (None, None) => RenderNode::text("No proposal was written.".to_owned()),
    }]));
    Ok((Rendered { data, prose }, 0))
}

// --- publication ------------------------------------------------------------------

/// A proposal that passed every check `check-publication` makes, with what
/// publishing it needs.
struct Publication {
    proposal: ReportProposal,
    forge: GitHubReportForge,
    identities: Identities,
    /// Read-only: it rechecks the proposal's read set and refuses writes.
    store: ReadMeter,
    operation: &'static str,
}

/// Why publication must not proceed, and its exit code.
struct Refusal {
    code: u8,
    reasons: Vec<String>,
}

impl Refusal {
    fn new(reason: impl Into<String>) -> Self {
        Self { code: EXIT_REFUSED, reasons: vec![reason.into()] }
    }
}

/// Every check before publication: the proposal file and its digest, the
/// repository, this run and its event, enablement, the authority, and the
/// live inputs (see [`live_reasons`]) and delivery state.
async fn prepare(args: &ProposalArgs, operation: &'static str, app: bool) -> Result<Result<Publication, Refusal>, EvidenceError> {
    let context = RepositoryContext::rusty_biscuit();
    let repository = repository(&context)?;
    let workflow_token = required("GITHUB_TOKEN")?;
    let login = required(BOT_LOGIN)?;
    let app_token = if app { Some(required(APP_TOKEN)?) } else { None };
    let evaluator = this_run()?;
    let event_name = required("GITHUB_EVENT_NAME")?;
    let event_path = PathBuf::from(required("GITHUB_EVENT_PATH")?);

    let bytes = crate::support::read(&args.proposal)?;
    let proposal = ReportProposal::parse(&bytes).map_err(|error| invalid(format!("{}: {error}", args.proposal.display())))?;
    let digest_path = args.proposal.with_file_name(PROPOSAL_DIGEST);
    let recorded = std::fs::read_to_string(&digest_path).map_err(|error| invalid(format!("{}: {error}", digest_path.display())))?;
    let digest = proposal.content_digest().map_err(|error| invalid(format!("{}: {error}", args.proposal.display())))?;
    let canonical = proposal.to_bytes().map_err(|error| invalid(format!("{}: {error}", args.proposal.display())))?;
    if canonical != bytes || recorded.strip_suffix('\n').unwrap_or(&recorded) != digest {
        return Ok(Err(Refusal::new(format!(
            "{} is not the proposal evaluation wrote: its canonical digest {digest} does not match {}",
            args.proposal.display(),
            digest_path.display()
        ))));
    }

    let mut reasons = Vec::new();
    if proposal.repository != repository || proposal.repository_id != context.repository_id {
        reasons.push(format!("the proposal is for {} ({}), not {repository}", proposal.repository, proposal.repository_id));
    }
    let artifact = format!("{REPORT_ARTIFACT}-{}", evaluator.attempt);
    if proposal.evaluator != evaluator || proposal.artifact.run_id != evaluator.run_id || proposal.artifact.name != artifact {
        reasons.push(format!(
            "the proposal was evaluated by run {} attempt {} ({}), not this run {} attempt {} ({artifact})",
            proposal.evaluator.run_id, proposal.evaluator.attempt, proposal.artifact.name, evaluator.run_id, evaluator.attempt
        ));
    }
    let invocation = parse_invocation(&event_name, &crate::support::read(&event_path)?, &context)?;
    match &invocation.trigger {
        None => reasons.push("a preview never publishes".to_owned()),
        Some(trigger) if *trigger != proposal.trigger => {
            reasons.push(format!("this run's event ({} {}) is not the proposal's ({} {})", trigger.event.as_str(), trigger.mode.as_str(), proposal.trigger.event.as_str(), proposal.trigger.mode.as_str()));
        }
        Some(_) => {}
    }
    let proposed: BTreeSet<ReportEnvironment> = proposal.reports.iter().map(|report| report.environment).collect();
    if proposed != invocation.environments.iter().copied().collect() {
        reasons.push("the proposal's environments are not the ones this run evaluates".to_owned());
    }
    if !reasons.is_empty() {
        return Ok(Err(Refusal { code: EXIT_REFUSED, reasons }));
    }
    if env(ENABLED).as_deref() != Some("true") {
        return Ok(Err(if proposal.trigger.mode == TriggerMode::Resume {
            Refusal::new(format!("{ENABLED} is not true, so the resume of #{} is refused rather than dropped", proposal.trigger.closed_pr.unwrap_or_default()))
        } else {
            Refusal { code: EXIT_DISABLED, reasons: vec![format!("{ENABLED} is not true; this run is a read-only evaluation")] }
        }));
    }

    require_live_r2(operation).await?;
    let publication = Publication {
        forge: report_forge(&repository, &context, workflow_token, app_token)?,
        identities: Identities::new(login),
        store: ReadMeter::new(Arc::new(store()?)),
        proposal,
        operation,
    };
    let mut reasons = live_reasons(&publication).await;
    for report in &publication.proposal.reports {
        if let Err(reason) = load_state(&publication.forge, &publication.identities, report.environment).await {
            reasons.push(format!("the {} delivery state: {reason}", report.environment));
        }
    }
    Ok(if reasons.is_empty() { Ok(publication) } else { Err(Refusal { code: EXIT_REFUSED, reasons }) })
}

/// The inputs a publication rechecks before every write: `main` is still
/// the evaluated head, every object and listing the evaluation read is
/// unchanged, and a resumed pull request is still closed without a merge.
async fn live_reasons(publication: &Publication) -> Vec<String> {
    let proposal = &publication.proposal;
    let mut reasons = Vec::new();
    match publication.forge.main_head().await {
        Ok(main) if main == proposal.evaluated_head => {}
        Ok(main) => reasons.push(format!(
            "main moved from the evaluated {} to {}; a later evaluation publishes it",
            proposal.evaluated_head.0, main.0
        )),
        Err(error) => reasons.push(format!("main could not be read: {error}")),
    }
    match proposal.read_set.unchanged(&publication.store).await {
        Ok(true) => {}
        Ok(false) => reasons.push("evidence the evaluation read has changed since; a later evaluation publishes it".to_owned()),
        Err(error) => reasons.push(format!("the evidence the evaluation read could not be rechecked: {error}")),
    }
    if let Some(number) = proposal.trigger.closed_pr {
        match publication.forge.pull_request(number).await {
            Ok(Some(pull)) if pull.state == PullState::Closed && !pull.merged => {}
            Ok(Some(_)) => reasons.push(format!("#{number} is not closed without a merge, so there is nothing to resume")),
            Ok(None) => reasons.push(format!("#{number} does not exist")),
            Err(error) => reasons.push(format!("#{number} could not be read: {error}")),
        }
    }
    reasons
}

/// [`Revalidate`] for `publish`: enablement, the live authority, and
/// [`live_reasons`], before every outward write.
struct Recheck<'a>(&'a Publication);

#[async_trait]
impl Revalidate for Recheck<'_> {
    async fn before(&self, _: ReportEnvironment, _: Step) -> Result<(), String> {
        if env(ENABLED).as_deref() != Some("true") {
            return Err(format!("{ENABLED} is no longer true"));
        }
        require_live_r2(self.0.operation).await.map_err(|error| error.to_string())?;
        let reasons = live_reasons(self.0).await;
        if reasons.is_empty() { Ok(()) } else { Err(reasons.join("; ")) }
    }
}

fn refusal_output(operation: &str, refusal: &Refusal) -> (Rendered, u8) {
    let data = json!({
        "kind": "failure-report-publication",
        "operation": operation,
        "may_publish": false,
        "disabled": refusal.code == EXIT_DISABLED,
        "reasons": refusal.reasons,
    });
    let title = if refusal.code == EXIT_DISABLED { "Publication is disabled" } else { "Publication refused" };
    let mut prose = vec![heading(format!("Failure report {operation}")), paragraph(vec![strong(title)])];
    prose.extend(reasons(&refusal.reasons));
    (Rendered { data, prose }, refusal.code)
}

async fn check_publication(args: &ProposalArgs) -> Result<(Rendered, u8), EvidenceError> {
    let publication = match prepare(args, "failure-report check-publication", false).await? {
        Ok(publication) => publication,
        Err(refusal) => return Ok(refusal_output("check-publication", &refusal)),
    };
    let proposal = &publication.proposal;
    let data = json!({
        "kind": "failure-report-publication",
        "operation": "check-publication",
        "may_publish": true,
        "disabled": false,
        "reasons": [],
        "evaluated_head": proposal.evaluated_head.0,
        "environments": proposal.reports.iter().map(|report| report.environment.environment()).collect::<Vec<_>>(),
    });
    let prose = vec![
        heading("Failure report check-publication".to_owned()),
        paragraph(vec![
            strong("Publication may proceed"),
            RenderNode::text(format!(": main is still {} and the evidence is unchanged.", proposal.evaluated_head.0)),
        ]),
    ];
    Ok((Rendered { data, prose }, 0))
}

async fn publish(args: &ProposalArgs) -> Result<(Rendered, u8), EvidenceError> {
    let publication = match prepare(args, "failure-report publish", true).await? {
        Ok(publication) => publication,
        Err(refusal) => return Ok(refusal_output("publish", &refusal)),
    };
    let link = preview_link(&publication.proposal.repository, &publication.proposal.artifact).await;
    let recheck = Recheck(&publication);
    let date = today();
    let mut outcomes = Vec::new();
    for report in &publication.proposal.reports {
        let request = DeliveryRequest {
            proposal: &publication.proposal,
            environment: report.environment,
            identities: &publication.identities,
            date: date.clone(),
            artifact: link.as_ref().ok().cloned(),
        };
        outcomes.push(deliver(&publication.forge, &recheck, &request).await);
    }
    let stopped = outcomes.iter().any(|outcome| outcome.result == DeliveryResult::Stopped);
    let data = json!({
        "kind": "failure-report-publication",
        "operation": "publish",
        "evaluated_head": publication.proposal.evaluated_head.0,
        "preview_artifact": link.as_ref().ok().map(|link| json!({"run_id": link.run_id, "artifact_id": link.artifact_id, "expires": link.expires})),
        "preview_artifact_problem": link.as_ref().err(),
        "outcomes": outcomes.iter().map(outcome_data).collect::<Vec<_>>(),
    });
    let mut prose = vec![heading("OS failure report publication".to_owned())];
    if let Err(problem) = &link {
        prose.push(paragraph(vec![strong("Preview artifact"), RenderNode::text(format!(": not linked ({}).", single_line(problem)))]));
    }
    prose.extend(outcomes.iter().map(outcome_prose));
    Ok((Rendered { data, prose }, if stopped { EXIT_REFUSED } else { 0 }))
}

fn result_name(result: DeliveryResult) -> &'static str {
    match result {
        DeliveryResult::Delivered => "delivered",
        DeliveryResult::Unchanged => "unchanged",
        DeliveryResult::SummaryOnly => "summary-only",
        DeliveryResult::Stopped => "stopped",
    }
}

fn outcome_data(outcome: &DeliveryOutcome) -> Value {
    json!({
        "environment": outcome.environment.environment(),
        "result": result_name(outcome.result),
        "stage": outcome.stage.map(|stage| stage.as_str()),
        "branch": outcome.branch,
        "pull_request": outcome.pull_request,
        "comment": outcome.comment,
        "handoff": outcome.handoff,
        "suppressed_by": outcome.suppressed_by,
        "failed_step": outcome.failed_step.map(|step| step.to_string()),
        "reason": outcome.reason,
        "writes": outcome.writes.total(),
        "rounds": outcome.rounds,
    })
}

fn outcome_prose(outcome: &DeliveryOutcome) -> RenderNode {
    let mut text = format!(": {}", result_name(outcome.result));
    if let Some(number) = outcome.pull_request {
        text.push_str(&format!(", pull request #{number}"));
    }
    if let Some(branch) = &outcome.branch {
        text.push_str(&format!(", branch {branch}"));
    }
    if let Some(stage) = outcome.stage {
        text.push_str(&format!(", stage {}", stage.as_str()));
    }
    text.push_str(&format!(", {} write{}", outcome.writes.total(), if outcome.writes.total() == 1 { "" } else { "s" }));
    if let Some(number) = outcome.suppressed_by {
        text.push_str(&format!("; suppressed since #{number} was closed"));
    }
    if let Some(handoff) = &outcome.handoff {
        text.push_str(&format!("; handed off: {}", single_line(handoff)));
    }
    if let Some(step) = outcome.failed_step {
        text.push_str(&format!("; failed to {step}"));
    }
    if let Some(reason) = &outcome.reason {
        text.push_str(&format!("; {}", single_line(reason)));
    }
    paragraph(vec![strong(outcome.environment.title()), RenderNode::text(format!("{text}."))])
}

/// The link to this run's uploaded preview artifact, with GitHub's own
/// expiration; `Err` says why the comment keeps its no-link line.
async fn preview_link(repository: &str, artifact: &ProposalArtifact) -> Result<ArtifactLink, String> {
    let actions = GitHubActions::from_env(repository, env).map_err(|error| error.to_string())?;
    let mut found: Vec<ArtifactLink> = Vec::new();
    for page in 1..=evidence_client::hosted::ARTIFACT_MAX_PAGES {
        let label = format!("/actions/runs/{}/artifacts page {page}", artifact.run_id);
        let body = actions.artifact_page(artifact.run_id, page).await.map_err(|error| error.to_string())?;
        let listed = body
            .as_object()
            .and_then(|object| object.get("artifacts"))
            .and_then(Json::as_array)
            .ok_or_else(|| format!("GitHub {label}: /artifacts must be a list"))?;
        for (index, item) in listed.iter().enumerate() {
            let facts = ArtifactFacts::parse(item, &label, &format!("/artifacts/{index}"))?;
            if facts.name != artifact.name || facts.run_id != artifact.run_id || facts.expired {
                continue;
            }
            let expires = item
                .as_object()
                .and_then(|object| object.get("expires_at"))
                .and_then(Json::as_str)
                .and_then(expiration)
                .ok_or_else(|| format!("GitHub {label}: /artifacts/{index}/expires_at is not a UTC timestamp"))?;
            found.push(ArtifactLink { run_id: facts.run_id, artifact_id: facts.id, expires });
        }
        if listed.len() < evidence_client::hosted::PAGE_SIZE {
            break;
        }
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!("run {} has no {} artifact", artifact.run_id, artifact.name)),
        count => Err(format!("run {} has {count} artifacts named {}", artifact.run_id, artifact.name)),
    }
}

/// `2026-12-23T10:00:00Z` as `2026-12-23 10:00 UTC`.
fn expiration(timestamp: &str) -> Option<String> {
    let bytes = timestamp.as_bytes();
    let digits = |range: std::ops::Range<usize>| bytes.get(range).is_some_and(|part| part.iter().all(u8::is_ascii_digit));
    let shaped = bytes.len() == 20
        && digits(0..4)
        && bytes[4] == b'-'
        && digits(5..7)
        && bytes[7] == b'-'
        && digits(8..10)
        && bytes[10] == b'T'
        && digits(11..13)
        && bytes[13] == b':'
        && digits(14..16)
        && bytes[16] == b':'
        && digits(17..19)
        && bytes[19] == b'Z';
    shaped.then(|| format!("{} {} UTC", &timestamp[..10], &timestamp[11..16]))
}

#[cfg(test)]
mod tests {
    use evidence_client::run_records::contracts::{IngestionRun, SourceRun};

    use super::*;

    const HEAD: &str = "3333333333333333333333333333333333333333";
    const INGESTION: RunAttempt = RunAttempt { run_id: 700, attempt: 2 };

    #[test]
    fn the_read_account_names_every_counted_class_and_no_write() {
        let counts = ReadCounts { gets: 12, heads: 3, list_pages: 4, bytes: 20_480 };

        assert_eq!(reads_data(counts), json!({"gets": 12, "heads": 3, "list_pages": 4, "bytes": 20_480}));
        let line = reads_line(counts);
        for part in ["12 object reads", "20480 bytes", "3 version checks", "4 listing pages", "nothing was written"] {
            assert!(line.contains(part), "{line}");
        }
    }

    fn context() -> RepositoryContext {
        RepositoryContext::rusty_biscuit()
    }

    fn completed(conclusion: &str) -> Vec<u8> {
        let context = context();
        json!({
            "action": "completed",
            "workflow_run": {
                "id": INGESTION.run_id, "run_attempt": INGESTION.attempt, "path": INGESTION_WORKFLOW_PATH, "conclusion": conclusion,
                "repository": {"id": context.repository_id, "full_name": context.full_name},
                "head_repository": {"full_name": context.full_name},
            },
        })
        .to_string()
        .into_bytes()
    }

    #[test]
    fn every_ingestion_conclusion_wakes_an_automatic_evaluation_of_both_environments() {
        let expected = Invocation {
            trigger: Some(Trigger { event: TriggerEvent::WorkflowRun, mode: TriggerMode::Automatic, ingestion: Some(INGESTION), closed_pr: None }),
            environments: ReportEnvironment::ALL.to_vec(),
            head: None,
        };
        for conclusion in ["success", "failure", "cancelled"] {
            let invocation = parse_invocation("workflow_run", &completed(conclusion), &context()).expect(conclusion);
            assert_eq!(invocation, expected, "{conclusion}");
        }
    }

    #[test]
    fn a_pinned_preview_never_carries_a_publishing_trigger() {
        let context = context();
        let event = json!({
            "ref": "refs/heads/main", "repository": {"full_name": context.full_name},
            "inputs": {"mode": "preview", "environment": "wsl2-ubuntu", "head": HEAD, "closed_pr": ""},
        });

        let invocation = parse_invocation("workflow_dispatch", event.to_string().as_bytes(), &context).expect("a valid preview");

        assert_eq!(invocation, Invocation { trigger: None, environments: vec![ReportEnvironment::Wsl2], head: Some(ObjectId(HEAD.into())) });
    }

    fn artifact(name: &str, run_id: u64, expired: bool) -> ArtifactFacts {
        ArtifactFacts { id: 81, name: name.into(), size: 512, expired, digest: None, run_id, head_sha: HEAD.into() }
    }

    #[test]
    fn a_missing_expired_misplaced_or_duplicated_receipt_is_not_attributed() {
        let name = "ci-ingestion-source-2";
        let cases: [(Vec<ArtifactFacts>, &str); 5] = [
            (Vec::new(), "has no ci-ingestion-source-2 artifact"),
            (vec![artifact("ci-ingestion-source-1", INGESTION.run_id, false)], "has no ci-ingestion-source-2 artifact"),
            (vec![artifact(name, INGESTION.run_id, true)], "has expired"),
            (vec![artifact(name, 699, false)], "listed under another run"),
            (vec![artifact(name, INGESTION.run_id, false), artifact(name, INGESTION.run_id, false)], "2 artifacts named"),
        ];
        for (listed, expected) in cases {
            let refused = source_artifact(&listed, INGESTION).expect_err(expected);
            assert!(refused.contains(expected), "{refused}");
        }
        let listed = [artifact("ci-ingestion-source-1", INGESTION.run_id, false), artifact(name, INGESTION.run_id, false)];
        assert_eq!(source_artifact(&listed, INGESTION).map(|found| found.name.as_str()), Ok(name));
    }

    /// The receipt of ingestion attempt 2 reading attempt 1 of a `push` run
    /// of `ci.yml` on `main`.
    fn receipt() -> IngestionSource {
        let context = context();
        IngestionSource {
            repository_id: context.repository_id,
            repository: context.full_name.clone(),
            ingestion: IngestionRun {
                run_id: INGESTION.run_id,
                attempt: INGESTION.attempt,
                workflow_path: INGESTION_WORKFLOW_PATH.into(),
                event: "workflow_run".into(),
            },
            source: SourceRun {
                workflow_path: format!("{}/.github/workflows/ci.yml@refs/heads/main", context.full_name),
                run_id: 650,
                attempt: 1,
                event: "push".into(),
                head_sha: HEAD.into(),
                head_branch: "main".into(),
            },
            mode: "push".into(),
            mode_proof: Some("admission".into()),
            admission_state: "admitted".into(),
            admitted_head: Some(HEAD.into()),
            ingest_outcome: "success".into(),
            certify_outcome: "success".into(),
            receipt: None,
        }
    }

    #[test]
    fn a_spoofed_or_unscoped_receipt_is_not_attributed() {
        type Edit = fn(&mut IngestionSource);
        let cases: [(&str, Edit, &str); 7] = [
            ("another repository", |source| source.repository_id += 1, "names repository"),
            ("another ingestion attempt", |source| source.ingestion.attempt = 1, "written by ingestion run 700 attempt 1"),
            ("another workflow", |source| source.source.workflow_path = ".github/workflows/nightly.yml".into(), "reads .github/workflows/nightly.yml"),
            ("a feature branch", |source| source.source.head_branch = "feature".into(), "not main"),
            ("a pull request", |source| source.source.event = "pull_request".into(), "reads a pull_request run"),
            ("a schedule", |source| source.source.event = "schedule".into(), "reads a schedule run"),
            (
                "a full-mode dispatch",
                |source| {
                    source.source.event = "workflow_dispatch".into();
                    source.mode = "unknown".into();
                    source.mode_proof = None;
                    source.admission_state = "absent".into();
                    source.admitted_head = None;
                },
                "not a proved push or recheck",
            ),
        ];
        for (case, edit, expected) in cases {
            let mut source = receipt();
            edit(&mut source);
            let refused = attributed(&source, &context(), INGESTION).expect_err(case);
            assert!(refused.starts_with("ci-ingestion-source-2 ") && refused.contains(expected), "{case}: {refused}");
        }
    }

    #[test]
    fn a_push_or_a_recheck_replaying_an_older_attempt_is_attributed() {
        let push = receipt();
        let mut recheck = receipt();
        recheck.ingestion.event = "workflow_dispatch".into();
        recheck.source.event = "workflow_dispatch".into();
        recheck.source.attempt = 1;
        recheck.mode = "recheck".into();
        recheck.mode_proof = Some("job-marker".into());

        for source in [push, recheck] {
            assert_eq!(attributed(&source, &context(), INGESTION), Ok(()), "{source:?}");
        }
    }
}
