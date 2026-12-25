//! `hosted emit`, `hosted command-proof`, `hosted ingest`, and `hosted
//! source-receipt`: a hosted cell's evidence artifacts, their protected
//! import, and the ingestion workflow's account of which attempt it read.
//! Their protocol is in `evidence-client/docs/cli.md` and
//! `evidence-client/docs/hosted.md`.

use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Args, Subcommand};
use evidence_client::anchors::attempt_jobs;
use evidence_client::canonical::{Json, Object, canonical, load_strict};
use evidence_client::git_inputs::{GitObjects, GixObjects};
use evidence_client::contracts::{ArchiveProof, ArchiveVerdict, AttemptProof, ToolVersion, Tools};
use evidence_client::hosted::{
    self, Captured, Collected, CommandProofRequest, EmitRequest, EnvelopeGeneration, HostedCapture, IngestFailure,
    RunArtifacts, RunContext, build_envelope_with, captured_command_proof, captured_test_proof, collect_run,
    proof_document, publish_collected, recent_runs, record_audit, workflow_path,
};
use evidence_client::plan_publication::{PublishOutcome, collect_run_selection, publish_selection};
use evidence_client::recording::capture::{ActualBuild, GitCheckout, cargo_config_identity};
use evidence_client::pending::{self, BundleStatus, PendingStore, TargetState};
use evidence_client::run_records::contracts::{IngestionRun, JOB_OUTCOMES, MemberReceipt, RECEIPT_MEMBERS, RunRecordReceipt};
use evidence_client::run_records::source::{SourceRequest, cite_receipt, source_receipt};
use evidence_client::run_records::storage::{MemberSource, StoreOutcome, ingest_attempt};
use evidence_client::contracts::Document;
use evidence_client::{EvidenceError, RepositoryContext, Scope};

use crate::actions::GitHubActions;
use crate::producers::{host_description, rev_parse};
use crate::support::{client, env, refuse_read_only, require_live_r2, store};

const EXIT_REFUSED: u8 = 1;
const EXIT_REJECTED: u8 = 3;
const EXIT_UNLISTED: u8 = 5;
const EXIT_UNAVAILABLE: u8 = 7;

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Write a hosted cell's observation artifact (no credential; never
    /// changes the cell's verdict).
    Emit(Box<EmitArgs>),
    /// Write a hosted lint or check cell's attempt proof from its capture,
    /// for its status artifact (no credential; never changes the verdict).
    #[command(name = "command-proof")]
    Proof(Box<CommandProofArgs>),
    /// Validate a workflow run's evidence artifacts against GitHub and write
    /// them to the bucket (protected default-branch jobs only).
    Ingest(IngestArgs),
    /// Write the ingestion workflow's `source.json`: which CI attempt this
    /// ingestion run read, from GitHub's facts alone (no bucket access).
    #[command(name = "source-receipt")]
    SourceReceipt(SourceReceiptArgs),
}

#[derive(Args, Debug)]
pub struct EmitArgs {
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// `package/environment/gate`.
    #[arg(long)]
    cell: String,
    /// The staged JUnit tree.
    #[arg(long, value_name = "DIR")]
    stage: PathBuf,
    /// The cell's completion record, if any.
    #[arg(long, default_value = "")]
    completion: String,
    /// The gate step's outcome.
    #[arg(long)]
    gate_outcome: String,
    #[arg(long)]
    run_id: String,
    #[arg(long)]
    attempt: u64,
    /// The workflow reference (`owner/repo/.github/workflows/ci.yml@ref`).
    #[arg(long)]
    workflow: String,
    #[arg(long, default_value = "")]
    host_os: String,
    #[arg(long, default_value = "")]
    host_kernel: String,
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    /// The checkout whose `HEAD` must be the plan's head.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// The envelope generation: 1 (the default, byte-identical to the
    /// Python emitter) or 2, which carries the attempt proof.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..=2))]
    envelope_version: u64,
    /// The cell's producer status, which a proof cites for companions.
    #[arg(long, default_value = "")]
    status: String,
    #[command(flatten)]
    capture: CaptureFacts,
}

/// The capture a version-2 producer finishes: the session `capture begin`
/// bound before the gate and the facts of the attempt as it ran. Every
/// field is `capture finish`'s. The Rust facts (`--rust`, `--target`,
/// `--profile`, `--linker`) travel together or not at all: a Bash-only row
/// runs no toolchain and passes none of them.
#[derive(Args, Debug)]
pub struct CaptureFacts {
    /// The staging directory `capture begin` created.
    #[arg(long, value_name = "DIR", requires = "capture_session")]
    capture_staging: Option<PathBuf>,
    /// The session identity `capture begin` printed.
    #[arg(long, value_name = "ID", requires = "capture_staging")]
    capture_session: Option<String>,
    #[arg(long, requires_all = ["capture_staging", "target", "profile", "linker"])]
    rust: Option<String>,
    #[arg(long, requires = "capture_staging")]
    nextest: Option<String>,
    /// Another runner tool as NAME=VERSION; repeat for each.
    #[arg(long = "tool", value_name = "NAME=VERSION", requires = "capture_staging")]
    tools: Vec<String>,
    #[arg(long, requires = "rust")]
    target: Option<String>,
    #[arg(long, requires = "rust")]
    profile: Option<String>,
    #[arg(long, default_value = "", allow_hyphen_values = true)]
    rustflags: String,
    #[arg(long, default_value = "[]")]
    cargo_config: String,
    #[arg(long, requires = "rust")]
    linker: Option<String>,
    #[arg(long, requires_all = ["archive_sha256", "archive_verdict", "capture_staging"])]
    archive_build_key: Option<String>,
    #[arg(long, requires_all = ["archive_build_key", "archive_verdict"])]
    archive_sha256: Option<String>,
    #[arg(long, value_parser = ["verified", "rejected"], requires_all = ["archive_build_key", "archive_sha256"])]
    archive_verdict: Option<String>,
}

#[derive(Args, Debug)]
pub struct CommandProofArgs {
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// `package/environment/gate` of a lint or check cell.
    #[arg(long)]
    cell: String,
    /// The cell's producer status, exactly as it is uploaded.
    #[arg(long, value_name = "FILE")]
    status: PathBuf,
    /// The cell's completion record, if any; a passing command needs it.
    #[arg(long, default_value = "")]
    completion: String,
    /// The gate command's exact argv as a JSON list of strings.
    #[arg(long, value_name = "JSON", allow_hyphen_values = true)]
    command_argv: String,
    #[arg(long)]
    run_id: String,
    #[arg(long)]
    attempt: u64,
    /// The workflow reference (`owner/repo/.github/workflows/ci.yml@ref`).
    #[arg(long)]
    workflow: String,
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    /// The checkout whose `HEAD` must be the plan's head.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    capture: CaptureFacts,
}

#[derive(Args, Debug)]
pub struct IngestArgs {
    /// `owner/name`; `GITHUB_REPOSITORY` by default. Must be this client's
    /// repository.
    #[arg(long)]
    repository: Option<String>,
    /// Import this run's evidence artifacts.
    #[arg(long, value_name = "N", conflicts_with = "recent", required_unless_present = "recent")]
    run_id: Option<u64>,
    /// With `--run-id`: the attempt to import (default: the run's latest).
    #[arg(long, value_name = "N", requires = "run_id", conflicts_with = "recent")]
    attempt: Option<u64>,
    /// Recovery: import the newest N completed `ci.yml` runs that are
    /// pull-request runs or `main`'s push, schedule, and dispatch runs.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..=100))]
    recent: Option<u64>,
    /// Refuse manual recovery unless canonical main matches this exact SHA.
    #[arg(long)]
    expected_main: Option<String>,
    /// Exact-attempt ingestion only: also store the attempt's run records
    /// under `rb/runs/` and write their receipt (`ci_run_record_receipt`)
    /// here, whatever else fails.
    #[arg(long, value_name = "FILE", requires_all = ["run_id", "attempt"], conflicts_with = "recent")]
    source_receipt_out: Option<PathBuf>,
    /// The default-branch checkout whose object database answers gate-input
    /// identities (fetch the pull request head into it for identity keys)
    /// and verifies a `main` run's head as `main`'s history (it needs
    /// `main`'s full history).
    #[arg(long, default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct SourceReceiptArgs {
    /// `owner/name`; `GITHUB_REPOSITORY` by default. Must be this client's
    /// repository.
    #[arg(long)]
    repository: Option<String>,
    /// The CI run the ingestion read.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    source_run_id: u64,
    /// Its exact attempt.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    source_attempt: u64,
    /// This ingestion run (`GITHUB_RUN_ID`).
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    ingestion_run_id: u64,
    /// Its attempt (`GITHUB_RUN_ATTEMPT`).
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    ingestion_attempt: u64,
    /// The event that started it (`GITHUB_EVENT_NAME`).
    #[arg(long, value_parser = ["workflow_run", "workflow_dispatch"])]
    ingestion_event: String,
    /// The protected `ingest` job's result.
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(JOB_OUTCOMES))]
    ingest_outcome: String,
    /// The protected `certify` job's result.
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(JOB_OUTCOMES))]
    certify_outcome: String,
    /// The run-record receipt `hosted ingest --source-receipt-out` wrote.
    #[arg(long, value_name = "FILE")]
    receipt: Option<PathBuf>,
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
}

pub fn dispatch(command: &Command) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "error: the async runtime: {error}");
            return ExitCode::from(EXIT_UNAVAILABLE);
        }
    };
    match command {
        Command::Emit(args) => runtime.block_on(emit(args)),
        Command::Proof(args) => runtime.block_on(command_proof(args)),
        Command::Ingest(args) => runtime.block_on(ingest(args)),
        Command::SourceReceipt(args) => runtime.block_on(write_source_receipt(args)),
    }
}

// --- emit --------------------------------------------------------------------

async fn emit(args: &EmitArgs) -> ExitCode {
    match envelope(args).await {
        Ok(bytes) => match write_atomic(&args.out, &bytes) {
            Ok(()) => {
                let summary = load_strict(&bytes, hosted::ENVELOPE_LIMIT).ok().and_then(|envelope| {
                    let observation = envelope.as_object()?.get("observation")?.as_object()?.clone();
                    let id = observation.get("observation_id")?.as_str()?.chars().take(12).collect::<String>();
                    let outcome = observation.get("cell")?.as_object()?.get("outcome")?.as_str()?.to_owned();
                    Some((outcome, id))
                });
                let (outcome, id) = summary.unwrap_or_default();
                println!("hosted emit: recorded {outcome} observation {id} for {}", args.cell);
                ExitCode::SUCCESS
            }
            Err(error) => refuse_emit(args, &error.to_string()),
        },
        Err(error) => {
            let reason = match error {
                EvidenceError::InvalidInput(reason) => reason,
                other => other.to_string(),
            };
            refuse_emit(args, &reason)
        }
    }
}

/// Exit 1 with nothing at `--out`, as `hosted_observations.py` refused.
fn refuse_emit(args: &EmitArgs, reason: &str) -> ExitCode {
    let _ = std::fs::remove_file(&args.out);
    let message = format!("no observation for {}: {reason}", args.cell);
    let _ = writeln!(std::io::stderr(), "hosted emit: {message}");
    if env("GITHUB_ACTIONS").is_some() {
        println!("::warning title=no observation recorded::{message}");
    }
    ExitCode::from(EXIT_REFUSED)
}

fn invalid(message: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(message.into())
}

/// The capture `facts` name, or `None` when none was given.
fn hosted_capture(facts: &CaptureFacts) -> Result<Option<HostedCapture>, EvidenceError> {
    let (Some(staging), Some(session)) = (&facts.capture_staging, &facts.capture_session) else {
        return Ok(None);
    };
    let mut others = facts
        .tools
        .iter()
        .map(|tool| match tool.split_once('=') {
            Some((name, version)) if !name.is_empty() && !version.is_empty() => {
                Ok(ToolVersion { name: name.to_owned(), version: version.to_owned() })
            }
            _ => Err(invalid(format!("--tool {tool:?} is not NAME=VERSION"))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    others.sort();
    let config = load_strict(facts.cargo_config.as_bytes(), 1024 * 1024)
        .map_err(|problem| invalid(format!("--cargo-config: {problem}")))?;
    let text = |value: &Option<String>| value.clone().unwrap_or_default();
    let archive = match (&facts.archive_build_key, &facts.archive_sha256, facts.archive_verdict.as_deref()) {
        (Some(build_key), Some(archive_sha256), Some(verdict)) => Some(ArchiveProof {
            verdict: if verdict == "verified" { ArchiveVerdict::Verified } else { ArchiveVerdict::Rejected },
            build_key: build_key.clone(),
            archive_sha256: archive_sha256.clone(),
        }),
        _ => None,
    };
    Ok(Some(HostedCapture {
        staging: staging.clone(),
        session: session.clone(),
        tools: Tools { rust: facts.rust.clone().filter(|rust| !rust.is_empty()), nextest: facts.nextest.clone(), others },
        build: ActualBuild {
            target: text(&facts.target),
            profile: text(&facts.profile),
            flags: facts.rustflags.split_whitespace().map(str::to_owned).collect(),
            config_sha256: cargo_config_identity(&config)?,
            linker: text(&facts.linker),
        },
        archive,
    }))
}

fn run_context(run_id: &str, attempt: u64, workflow: &str, host_os: &str, host_kernel: &str) -> RunContext {
    let (os, kernel) = host_description();
    RunContext {
        run_id: run_id.to_owned(),
        attempt,
        workflow: workflow_path(workflow),
        host_os: if host_os.is_empty() { os } else { host_os.to_owned() },
        host_kernel: if host_kernel.is_empty() { kernel } else { host_kernel.to_owned() },
    }
}

/// Reports what capture found; a proof's absence never refuses the
/// observation it would have supplemented.
fn report_capture(cell: &str, captured: &Result<Captured, EvidenceError>) -> Option<AttemptProof> {
    match captured {
        Ok(captured) => {
            for line in captured.after_failures.iter().map(|line| format!("after: {line}")).chain(captured.unproved.iter().map(|line| format!("unproved: {line}"))) {
                let _ = writeln!(std::io::stderr(), "hosted capture: {cell}: {line}");
            }
            captured.proof.clone()
        }
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "hosted capture: {cell}: no attempt proof: {error}");
            if env("GITHUB_ACTIONS").is_some() {
                println!("::warning title=no attempt proof recorded::{cell}: {error}");
            }
            None
        }
    }
}

async fn envelope(args: &EmitArgs) -> Result<Vec<u8>, EvidenceError> {
    let capture = hosted_capture(&args.capture)?;
    if args.envelope_version == 1 && capture.is_some() {
        return Err(invalid("a capture's proof travels only in --envelope-version 2"));
    }
    let plan = std::fs::read(&args.plan)
        .map_err(|error| EvidenceError::InvalidInput(format!("{}: {error}", args.plan.display())))?;
    let checkout = rev_parse(&args.repo, "HEAD", "commit")?;
    let git = GixObjects::open(&args.repo)?;
    let run = run_context(&args.run_id, args.attempt, &args.workflow, &args.host_os, &args.host_kernel);
    let completion = (!args.completion.is_empty()).then(|| PathBuf::from(&args.completion));
    let status = (!args.status.is_empty()).then(|| PathBuf::from(&args.status));
    let request = EmitRequest {
        plan: &plan,
        cell: &args.cell,
        stage: &args.stage,
        completion: completion.as_deref(),
        status: status.as_deref(),
        gate_outcome: &args.gate_outcome,
        run: &run,
        checkout: &checkout,
    };
    if args.envelope_version == 1 {
        return build_envelope_with(&request, &git, EnvelopeGeneration::V1).await;
    }
    let proof = match &capture {
        Some(capture) => report_capture(&args.cell, &captured_test_proof(&request, &git, capture, &GitCheckout).await),
        None => None,
    };
    match build_envelope_with(&request, &git, EnvelopeGeneration::V2 { attempt_proof: proof.as_ref() }).await {
        Err(error) if proof.is_some() => {
            let _ = writeln!(std::io::stderr(), "hosted capture: {}: the proof is not carried: {error}", args.cell);
            build_envelope_with(&request, &git, EnvelopeGeneration::V2 { attempt_proof: None }).await
        }
        result => result,
    }
}

// --- command-proof -----------------------------------------------------------

async fn command_proof(args: &CommandProofArgs) -> ExitCode {
    let refuse = |reason: &str| {
        let _ = std::fs::remove_file(&args.out);
        let message = format!("no attempt proof for {}: {reason}", args.cell);
        let _ = writeln!(std::io::stderr(), "hosted command-proof: {message}");
        if env("GITHUB_ACTIONS").is_some() {
            println!("::warning title=no attempt proof recorded::{message}");
        }
        ExitCode::from(EXIT_REFUSED)
    };
    let proof = async {
        let Some(capture) = hosted_capture(&args.capture)? else {
            return Err(invalid("a command proof needs --capture-staging and --capture-session"));
        };
        let argv = load_strict(args.command_argv.as_bytes(), 64 * 1024)
            .ok()
            .and_then(|value| value.as_array().and_then(|items| items.iter().map(|item| item.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>()))
            .ok_or_else(|| invalid("--command-argv must be a JSON list of strings"))?;
        let plan = std::fs::read(&args.plan).map_err(|error| invalid(format!("{}: {error}", args.plan.display())))?;
        let checkout = rev_parse(&args.repo, "HEAD", "commit")?;
        let git = GixObjects::open(&args.repo)?;
        let run = run_context(&args.run_id, args.attempt, &args.workflow, "", "");
        let completion = (!args.completion.is_empty()).then(|| PathBuf::from(&args.completion));
        let request = CommandProofRequest {
            plan: &plan,
            cell: &args.cell,
            status: &args.status,
            completion: completion.as_deref(),
            argv,
            run: &run,
            checkout: &checkout,
        };
        let captured = captured_command_proof(&request, &git, &capture, &GitCheckout).await;
        if let Err(error) = &captured {
            return Err(invalid(error.to_string()));
        }
        report_capture(&args.cell, &captured).ok_or_else(|| invalid("capture recorded no proof of the command"))
    }
    .await;
    match proof {
        Ok(proof) => match write_atomic(&args.out, &proof_document(&proof)) {
            Ok(()) => {
                println!("hosted command-proof: recorded the attempt proof of {}", args.cell);
                ExitCode::SUCCESS
            }
            Err(error) => refuse(&error.to_string()),
        },
        Err(EvidenceError::InvalidInput(reason)) => refuse(&reason),
        Err(error) => refuse(&error.to_string()),
    }
}

fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}

// --- ingest ------------------------------------------------------------------

/// One run's line in the summary, and its exit status.
struct RunSummary {
    document: Object,
    code: u8,
}

async fn ingest(args: &IngestArgs) -> ExitCode {
    let context = RepositoryContext::rusty_biscuit();
    let repository = args.repository.clone().or_else(|| env("GITHUB_REPOSITORY")).unwrap_or_default();
    if repository != context.full_name {
        let reason = format!("--repository (or GITHUB_REPOSITORY) must be {}, not '{repository}'", context.full_name);
        let _ = writeln!(std::io::stderr(), "error: invalid input: {reason}");
        refused_receipt(args, &context, &reason);
        return ExitCode::from(2);
    }
    let prepared = async {
        refuse_read_only("hosted ingest")?;
        require_live_r2("hosted ingest").await?;
        let git = GixObjects::open(&args.repo)?;
        let forge = crate::forge::GitHubForge::from_env(&repository, env)?;
        let client = client(&args.repo, Arc::new(forge))?;
        let directory = pending::evidence_dir(env, std::env::home_dir().as_deref())?;
        let pending = PendingStore::open(&directory, &context)?;
        let github = GitHubActions::from_env(&repository, env)?;
        verify_expected_main(&github, args.expected_main.as_deref()).await?;
        Ok::<_, EvidenceError>((git, client, pending, github, directory.join("hosted-ingest")))
    }
    .await;
    let (git, client, pending, github, scratch) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "error: {error}");
            refused_receipt(args, &context, &error.to_string());
            return ExitCode::from(error.exit_code() as u8);
        }
    };

    let runs: Vec<(u64, Option<u64>)> = match (args.run_id, args.recent) {
        (Some(run), _) => vec![(run, args.attempt)],
        (None, Some(limit)) => match recent_runs(&github, &context, limit as usize).await {
            Ok(runs) => {
                let _ = writeln!(std::io::stderr(), "hosted ingest: recovering {} completed run(s)", runs.len());
                runs.into_iter().map(|run| (run, None)).collect()
            }
            Err(reason) => {
                let _ = writeln!(std::io::stderr(), "hosted ingest: cannot list recent runs: {reason}");
                return ExitCode::from(EXIT_UNLISTED);
            }
        },
        (None, None) => unreachable!("clap requires --run-id or --recent"),
    };
    let recovering = args.recent.is_some();
    let mut summaries = Vec::new();
    for (run, attempt) in runs {
        let (mut summary, collected) =
            ingest_run(&github, &context, &git, &client, &pending, &scratch, run, attempt, args.expected_main.as_deref()).await;
        if let (Some(path), Some(attempt)) = (&args.source_receipt_out, attempt) {
            let outcome = store_run_records(&github, &context, &git, collected.as_ref(), run, attempt, args.expected_main.as_deref()).await;
            let written = write_receipt(path, &outcome.receipt);
            summary.document.insert("run_records", run_records_status(&outcome, written.as_ref().ok()));
            if !outcome.store_failures.is_empty() || written.is_err() {
                summary.code = EXIT_UNAVAILABLE;
            }
        }
        // In recovery a run that cannot be collected is reported without
        // withholding the others, and counts as a rejection, as `--recent` did.
        let code = if recovering && summary.code == EXIT_UNLISTED { EXIT_REJECTED } else { summary.code };
        summaries.push(RunSummary { code, ..summary });
    }
    let code = [EXIT_UNAVAILABLE, EXIT_UNLISTED, EXIT_REJECTED, EXIT_REFUSED]
        .into_iter()
        .find(|code| summaries.iter().any(|summary| summary.code == *code))
        .unwrap_or(0);
    let mut document = Object::new();
    document
        .insert("kind", "hosted_ingest")
        .insert("runs", Json::Array(summaries.into_iter().map(|summary| Json::Object(summary.document)).collect()));
    println!("{}", canonical(&Json::Object(document)));
    ExitCode::from(code)
}

fn strings(items: impl IntoIterator<Item = String>) -> Json {
    Json::Array(items.into_iter().map(|item| Json::string(&item)).collect())
}

#[allow(clippy::too_many_arguments)]
async fn ingest_run(
    github: &GitHubActions,
    context: &RepositoryContext,
    git: &dyn GitObjects,
    client: &evidence_client::EvidenceClient,
    pending: &PendingStore,
    scratch: &std::path::Path,
    run: u64,
    attempt: Option<u64>,
    expected_main: Option<&str>,
) -> (RunSummary, Option<Collected>) {
    let mut document = Object::new();
    document.insert("run_id", Json::uint(run));
    let failure = |mut document: Object, code: u8, reason: String| {
        let _ = writeln!(std::io::stderr(), "hosted ingest: {reason}");
        document.insert("error", Json::string(&reason));
        RunSummary { document, code }
    };
    let collected: Collected = match collect_run(github, context, git, run, attempt).await {
        Ok(collected) => collected,
        Err(IngestFailure::Unlisted(reason)) => return (failure(document, EXIT_UNLISTED, format!("cannot read run {run}: {reason}")), None),
        Err(IngestFailure::Refused(reason)) => return (failure(document, EXIT_REFUSED, format!("not imported: {reason}")), None),
        Err(IngestFailure::Git(error)) => return (failure(document, EXIT_UNAVAILABLE, error.to_string()), None),
    };
    for reason in &collected.rejected {
        let _ = writeln!(std::io::stderr(), "hosted ingest: rejected {reason}");
    }
    if let Err(error) = require_live_r2("hosted ingest").await {
        return (failure(document, EXIT_UNAVAILABLE, error.to_string()), Some(collected));
    }
    if let Err(error) = verify_expected_main(github, expected_main).await {
        return (failure(document, EXIT_UNAVAILABLE, error.to_string()), Some(collected));
    }
    let outcomes = publish_collected(&collected, client, git, pending, scratch).await;
    let mut code = if collected.rejected.is_empty() { 0 } else { EXIT_REJECTED };
    let mut written = Vec::new();
    let mut commands = Vec::new();
    let mut errors = Vec::new();
    for outcome in outcomes {
        match &outcome.result {
            Ok(result) if result.status == BundleStatus::Published => {
                written.extend(outcome.observation_ids);
                commands.extend(outcome.command_ids);
            }
            Ok(result) => {
                code = EXIT_UNAVAILABLE;
                let reason = result.targets.iter().find_map(|target| match &target.state {
                    TargetState::Failed(error) => Some(error.to_string()),
                    _ => None,
                });
                errors.push(format!(
                    "{}: bundle {} stays pending for protected ingestion replay: {}",
                    outcome.environment,
                    result.bundle_id,
                    reason.unwrap_or_else(|| "another replay holds it".to_owned())
                ));
            }
            Err(EvidenceError::InvalidInput(reason)) => {
                code = code.max(EXIT_REJECTED);
                errors.push(format!("{}: rejected: {reason}", outcome.environment));
            }
            Err(error) => {
                code = EXIT_UNAVAILABLE;
                errors.push(format!("{}: {error}", outcome.environment));
            }
        }
    }
    if (!written.is_empty() || !commands.is_empty()) && matches!(collected.scope, Scope::PullRequest(_)) {
        let reconciled = async {
            require_live_r2("reconcile late hosted evidence").await?;
            client.reconcile_late(&collected.scope, &evidence_client::git_inputs::ObjectId(collected.head.clone()), &collected.head_ref).await
        }.await;
        if let Err(error) = reconciled {
            code = EXIT_UNAVAILABLE;
            errors.push(format!("late promotion: {error}"));
        }
    }
    match publish_run_selection(github, context, git, &collected).await {
        Ok(None) => {}
        Ok(Some(selection)) => {
            document.insert("selection", selection);
        }
        Err((failure, reason)) => {
            code = code.max(failure);
            errors.push(format!("selection: {reason}"));
        }
    }
    for error in &errors {
        let _ = writeln!(std::io::stderr(), "hosted ingest: {error}");
    }
    let _ = writeln!(
        std::io::stderr(),
        "hosted ingest: run {run} attempt {}: wrote {} observation(s) and {} command observation(s) to {}",
        collected.run.attempt,
        written.len(),
        commands.len(),
        collected.scope.label()
    );
    let archives = collected
        .digests
        .iter()
        .map(|digest| {
            let mut object = Object::new();
            object
                .insert("artifact", Json::string(&digest.artifact))
                .insert("sha256", Json::string(&digest.sha256))
                .insert("verified_by_github", Json::Bool(digest.verified_by_github));
            Json::Object(object)
        })
        .collect();
    document.insert("attempt", Json::uint(collected.run.attempt)).insert("scope", Json::string(&collected.scope.label()));
    if let Scope::PullRequest(number) = collected.scope {
        document.insert("pull_request", Json::uint(number));
    }
    document
        .insert("written", strings(written))
        .insert("commands", strings(commands))
        .insert("rejected", strings(collected.rejected.iter().cloned().chain(errors)))
        .insert("archives", Json::Array(archives));
    let audit = async {
        let jobs = attempt_jobs(github, &context.full_name, run, collected.run.attempt).await?;
        let jobs = summarize_jobs(github, &jobs).await?;
        verify_expected_main(github, expected_main).await?;
        require_live_r2("record hosted audit").await?;
        record_audit(&store()?, context, &collected, &jobs, &document).await
    }.await;
    match audit {
        Ok(key) => { document.insert("audit_receipt", Json::string(&key.0)); }
        Err(error) => {
            code = EXIT_UNAVAILABLE;
            document.insert("audit_error", Json::string(&error.to_string()));
        }
    }
    (RunSummary { document, code }, Some(collected))
}

/// Publishes the attempt's pristine selection, when it uploaded one, after
/// the same fence as every other write. `Ok(Some)` is the summary's
/// `selection` member; an error is its exit status and reason. A refused
/// artifact (for example a pull-request run's) is a rejection; a
/// publication that could not be made durable is unavailable.
async fn publish_run_selection(
    github: &GitHubActions, context: &RepositoryContext, git: &dyn GitObjects, collected: &Collected,
) -> Result<Option<Json>, (u8, String)> {
    let run = &collected.run;
    let selection = match collect_run_selection(github, context, git, run.id, run.attempt).await {
        Ok(None) => return Ok(None),
        Ok(Some(selection)) => selection,
        Err(IngestFailure::Refused(reason)) => return Err((EXIT_REJECTED, format!("not a shared selection: {reason}"))),
        Err(IngestFailure::Unlisted(reason)) => return Err((EXIT_UNLISTED, format!("cannot read the pristine selection: {reason}"))),
        Err(IngestFailure::Git(error)) => return Err((EXIT_UNAVAILABLE, error.to_string())),
    };
    let unavailable = |error: EvidenceError| (EXIT_UNAVAILABLE, format!("not published: {error}"));
    let context_sha256 = selection.claim.context_sha256().map_err(|error| unavailable(error.into_input_error("selection claim")))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| unavailable(EvidenceError::Unavailable(error.to_string())))?
        .as_secs();
    require_live_r2("publish selection").await.map_err(unavailable)?;
    let store = store().map_err(unavailable)?;
    let keys = evidence_client::keys::Keys::new(context);
    let outcome = publish_selection(&store, &keys, &selection.claim, &selection.selection, selection.producer.clone(), now)
        .await
        .map_err(unavailable)?;
    let mut summary = Object::new();
    summary
        .insert("context_sha256", Json::string(&context_sha256))
        .insert("selection_sha256", Json::string(&selection.claim.selection_sha256))
        .insert("producer", Json::string(&selection.producer.id))
        .insert("outcome", outcome.as_str());
    if let PublishOutcome::Conflicted(marker) = &outcome {
        let _ = writeln!(
            std::io::stderr(),
            "hosted ingest: selection conflict for context {context_sha256}: {} ({}) is published; {} ({}) is recorded in the marker",
            marker.published.selection_sha256,
            marker.published.producer.id,
            marker.conflicting.selection_sha256,
            marker.conflicting.producer.id
        );
    }
    Ok(Some(Json::Object(summary)))
}

// --- run records -------------------------------------------------------------

/// Stores the attempt's run records after the same fences ingestion passed:
/// a live R2 authority and, for manual recovery, `main` still at
/// `expected_main`. The plan is the one collection validated, if any.
async fn store_run_records(
    github: &GitHubActions,
    context: &RepositoryContext,
    git: &dyn GitObjects,
    collected: Option<&Collected>,
    run: u64,
    attempt: u64,
    expected_main: Option<&str>,
) -> StoreOutcome {
    let fenced = async {
        require_live_r2("store run records").await?;
        verify_expected_main(github, expected_main).await?;
        store()
    }
    .await;
    let store = match fenced {
        Ok(store) => store,
        Err(error) => {
            let reason = format!("run records not stored: {error}");
            let _ = writeln!(std::io::stderr(), "hosted ingest: {reason}");
            return StoreOutcome { receipt: refused(context, run, attempt, &reason), store_failures: vec![reason] };
        }
    };
    let plan = match collected {
        Some(collected) => match &collected.plan_member {
            Some(bytes) => MemberSource::Bytes(bytes.clone()),
            None => MemberSource::Missing(match collected.rejected.first() {
                Some(reason) => format!("collection read no valid plan: {reason}"),
                None => "collection found no plan artifact".to_owned(),
            }),
        },
        None => MemberSource::Unavailable("the run was not collected".to_owned()),
    };
    let outcome = ingest_attempt(github, git, context, &store, run, attempt, plan).await;
    let _ = writeln!(
        std::io::stderr(),
        "hosted ingest: run {run} attempt {attempt}: run records {}",
        outcome.receipt.state
    );
    for reason in outcome.receipt.members.iter().filter_map(|member| member.reason.as_ref().map(|reason| (member, reason))).filter(|(member, _)| member.state != "absent") {
        let _ = writeln!(std::io::stderr(), "hosted ingest: run records: {} {}: {}", reason.0.member, reason.0.state, reason.1);
    }
    outcome
}

/// A `refused` receipt naming only `reason`.
fn refused(context: &RepositoryContext, run: u64, attempt: u64, reason: &str) -> RunRecordReceipt {
    RunRecordReceipt {
        repository_id: context.repository_id,
        run_id: run,
        attempt,
        state: "refused".to_owned(),
        admitted_head: None,
        members: RECEIPT_MEMBERS
            .iter()
            .map(|member| MemberReceipt {
                member: (*member).to_owned(),
                state: "missing".to_owned(),
                sha256: None,
                reason: Some("not written: the attempt was not stored".to_owned()),
            })
            .collect(),
        reasons: vec![reason.to_owned()],
    }
}

/// Writes a `refused` receipt when `--source-receipt-out` was asked for and
/// ingestion could not start.
fn refused_receipt(args: &IngestArgs, context: &RepositoryContext, reason: &str) {
    if let (Some(path), Some(run), Some(attempt)) = (&args.source_receipt_out, args.run_id, args.attempt) {
        let _ = write_receipt(path, &refused(context, run, attempt, reason));
    }
}

/// Writes `receipt` atomically; its SHA-256.
fn write_receipt(path: &std::path::Path, receipt: &RunRecordReceipt) -> Result<String, String> {
    let written = receipt.to_canonical().map_err(|error| error.to_string()).and_then(|text| {
        let (digest, _) = receipt.digest().map_err(|error| error.to_string())?;
        write_atomic(path, text.as_bytes()).map(|()| digest).map_err(|error| error.to_string())
    });
    if let Err(error) = &written {
        let _ = writeln!(std::io::stderr(), "hosted ingest: the run-record receipt {}: {error}", path.display());
    }
    written
}

/// The `run_records` member of a run's summary.
fn run_records_status(outcome: &StoreOutcome, receipt_sha256: Option<&String>) -> Json {
    let mut status = Object::new();
    let receipt = &outcome.receipt;
    status
        .insert("state", Json::string(&receipt.state))
        .insert("admitted_head", receipt.admitted_head.as_deref().map_or(Json::Null, Json::string))
        .insert("receipt_sha256", receipt_sha256.map_or(Json::Null, |digest| Json::string(digest)))
        .insert(
            "members",
            Json::Object(receipt.members.iter().map(|member| (member.member.clone(), Json::string(&member.state))).collect()),
        )
        .insert("reasons", strings(receipt.reasons.iter().cloned()));
    Json::Object(status)
}

// --- source-receipt ----------------------------------------------------------

async fn write_source_receipt(args: &SourceReceiptArgs) -> ExitCode {
    let context = RepositoryContext::rusty_biscuit();
    let fail = |code: u8, reason: &str| {
        let _ = std::fs::remove_file(&args.out);
        let _ = writeln!(std::io::stderr(), "hosted source-receipt: {reason}");
        ExitCode::from(code)
    };
    let repository = args.repository.clone().or_else(|| env("GITHUB_REPOSITORY")).unwrap_or_default();
    if repository != context.full_name {
        return fail(2, &format!("invalid input: --repository (or GITHUB_REPOSITORY) must be {}, not '{repository}'", context.full_name));
    }
    let receipt = match &args.receipt {
        Some(path) => match std::fs::metadata(path).map(|meta| meta.len()) {
            Ok(size) if size > RunRecordReceipt::MAX_BYTES as u64 => {
                return fail(2, &format!("invalid input: {}: {size} bytes is over the {}-byte receipt limit", path.display(), RunRecordReceipt::MAX_BYTES));
            }
            Ok(_) => match std::fs::read(path) {
                Ok(bytes) => Some(bytes),
                Err(error) => return fail(2, &format!("invalid input: {}: {error}", path.display())),
            },
            Err(error) => return fail(2, &format!("invalid input: {}: {error}", path.display())),
        },
        None => None,
    };
    if let Some(bytes) = &receipt
        && let Err(reason) = cite_receipt(bytes, &context, args.source_run_id, args.source_attempt)
    {
        return fail(2, &format!("invalid input: {}: {reason}", args.receipt.as_ref().map(|path| path.display().to_string()).unwrap_or_default()));
    }
    let github = match GitHubActions::from_env(&repository, env) {
        Ok(github) => github,
        Err(error) => return fail(error.exit_code() as u8, &error.to_string()),
    };
    let request = SourceRequest {
        ingestion: IngestionRun {
            run_id: args.ingestion_run_id,
            attempt: args.ingestion_attempt,
            workflow_path: evidence_client::run_records::contracts::INGESTION_WORKFLOW_PATH.to_owned(),
            event: args.ingestion_event.clone(),
        },
        run_id: args.source_run_id,
        attempt: args.source_attempt,
        ingest_outcome: &args.ingest_outcome,
        certify_outcome: &args.certify_outcome,
        receipt: receipt.as_deref(),
    };
    let source = match source_receipt(&github, &context, &request).await {
        Ok(source) => source,
        Err(IngestFailure::Unlisted(reason)) => return fail(EXIT_UNLISTED, &format!("cannot read run {}: {reason}", args.source_run_id)),
        Err(IngestFailure::Refused(reason)) => return fail(EXIT_REFUSED, &reason),
        Err(IngestFailure::Git(error)) => return fail(EXIT_UNAVAILABLE, &error.to_string()),
    };
    let text = match source.to_canonical() {
        Ok(text) => text,
        Err(error) => return fail(EXIT_REFUSED, &error.to_string()),
    };
    match write_atomic(&args.out, text.as_bytes()) {
        Ok(()) => {
            let _ = writeln!(
                std::io::stderr(),
                "hosted source-receipt: run {} attempt {}: mode {}, admission {}",
                args.source_run_id,
                args.source_attempt,
                source.mode,
                source.admission_state
            );
            ExitCode::SUCCESS
        }
        Err(error) => fail(EXIT_UNAVAILABLE, &format!("{}: {error}", args.out.display())),
    }
}

async fn verify_expected_main(github: &dyn RunArtifacts, expected: Option<&str>) -> Result<(), EvidenceError> {
    let Some(expected) = expected else { return Ok(()) };
    let head = github.branch_head("main").await?;
    if evidence_client::git_inputs::ObjectId(expected.to_owned()).to_raw().is_none()
        || head.as_object().and_then(|root| root.get("object")).and_then(Json::as_object)
            .and_then(|object| object.get("sha")).and_then(Json::as_str) != Some(expected)
    {
        return Err(EvidenceError::InvalidInput("expected-main is not the current canonical main revision".to_owned()));
    }
    Ok(())
}


async fn summarize_jobs(github: &GitHubActions, jobs: &[Json]) -> Result<Vec<Json>, EvidenceError> {
    let mut results = Vec::with_capacity(jobs.len());
    for (index, job) in jobs.iter().enumerate() {
        let invalid = |field: &str| EvidenceError::Malformed {
            key: format!("GitHub jobs /{index}/{field}"), reason: "missing or invalid job field".to_owned(),
        };
        let job = job.as_object().ok_or_else(|| invalid(""))?;
        let id = job.get("id").and_then(Json::as_u64).filter(|id| *id > 0).ok_or_else(|| invalid("id"))?;
        let name = job.get("name").and_then(Json::as_str).ok_or_else(|| invalid("name"))?;
        let conclusion = job.get("conclusion").and_then(Json::as_str).ok_or_else(|| invalid("conclusion"))?;
        let mut item = Object::new();
        item.insert("id", Json::uint(id)).insert("name", name).insert("conclusion", conclusion);
        if conclusion == "failure" {
            let path = format!("/check-runs/{id}/annotations");
            match github.get(&path).await {
                Ok(value) => {
                    let annotations = value.as_array().ok_or_else(|| invalid("annotations"))?;
                    if annotations.iter().filter_map(Json::as_object).any(|annotation| {
                        annotation.get("annotation_level").and_then(Json::as_str) == Some("failure")
                            && annotation.get("message").and_then(Json::as_str).is_some_and(|message| {
                                message.contains("The hosted runner lost communication with the server")
                            })
                    }) {
                        item.insert("reason", "lost-runner");
                    }
                }
                Err(_) => { item.insert("reason", "annotations-unavailable"); }
            }
        }
        results.push(Json::Object(item));
    }
    Ok(results)
}
