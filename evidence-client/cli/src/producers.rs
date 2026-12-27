//! `record-cells`, `publish-receipt`, and `retry-predecessor`: the host and rig producer commands. Their protocol is in
//! `evidence-client/docs/cli.md`.
//!
//! Each command validates its flags first (exit 2), then reads the evidence
//! authority if it writes or reuses bucket evidence, and only then records.
//! The producer exits the launchers map (`0` published, `3` nothing
//! recorded, `4` retained locally) are the ones `observation_notes.py`
//! returned, and so are the `publish-receipt:` and `cross-check:` message
//! prefixes the launchers print.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand, ValueEnum};
use evidence_client::canonical::{Json, Object, canonical, load_strict};
use evidence_client::contracts::{
    AdapterOptions, ArchiveProof, ArchiveVerdict, COLLECTION_SCHEMA_VERSION, COMPLETIONS, ENVIRONMENTS, ExecutionMode,
    HostReportReader, MEMBER_LIMIT, ProofCell, TestFilter, Tools, adapt_receipt_with, validate_collection,
};
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::hosted::with_identity;
use evidence_client::keys::branch_digest;
use evidence_client::migration::{Authority, not_authoritative};
use evidence_client::pending::{self, PendingStore, SourceContext};
use evidence_client::qualification::{PLAN_SIZE_LIMIT, Plan};
use evidence_client::recording::capture::{
    self, ActualBuild, AttemptOutcome, CheckoutFacts, CheckoutInspector, FinishRequest, ProofWrites, Session,
    SessionDocument, SmokeCode,
};
use evidence_client::recording::observe;
use evidence_client::recording::staged::{self, CROSS_CHECK_HOSTS, ReceiptContext, ReceiptHost, RigRun};
use evidence_client::recording::{self, NativeFiles, RecordingRequest, TestOutcome, public_staging};
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};

use renderable::tree::RenderNode;

use crate::actions::GitHubActions;
use crate::support::{OutputArgs, Rendered, authority, env, store};

const EXIT_NOTHING_RECORDED: u8 = 3;
const EXIT_RETAINED_LOCALLY: u8 = 4;

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Stage a finished run as a pending bundle.
    RecordCells(RecordCellsArgs),
    /// Record and publish a hook or rig run (exit 0 published, 3 nothing recorded, 4 retained locally).
    PublishReceipt(Box<PublishReceiptArgs>),
    /// Store a run's saved results directly in the bucket, with this machine's
    /// writer key. The retry of a `publish-receipt` that could not.
    PublishBundle(PublishBundleArgs),
    /// Print the observation a retry of a cell supersedes, or an empty line.
    RetryPredecessor(RetryPredecessorArgs),
}

#[derive(Args, Debug)]
pub struct PublishBundleArgs {
    /// The saved bundle's ID.
    #[arg(long, value_name = "ID")]
    bundle: String,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct RecordCellsArgs {
    /// The resolved plan the run executed.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// The JUnit staging directory (`manifest.jsonl` and the reports).
    #[arg(long, value_name = "DIR")]
    stage: PathBuf,
    #[arg(long)]
    base: String,
    #[arg(long)]
    head: String,
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(ENVIRONMENTS))]
    environment: String,
    #[arg(long, default_value = "complete", value_parser = clap::builder::PossibleValuesParser::new(COMPLETIONS))]
    completion: String,
    /// The durable directory the staged reports were copied to.
    #[arg(long, value_name = "DIR")]
    report_dir: String,
    /// A compatible same-head receipt whose unexecuted cells are carried.
    #[arg(long, value_name = "FILE", default_value = "")]
    prior_receipt: String,
    /// Record under this same-repository pull request, verified on GitHub.
    #[arg(long, value_name = "N", conflicts_with = "branch", required_unless_present = "branch")]
    pull_request: Option<u64>,
    /// Record under this branch of this repository (`refs/heads/<name>`).
    #[arg(long, value_name = "REF")]
    branch: Option<String>,
    /// The repository the revisions resolve in.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hook,
    Rig,
}

#[derive(Args, Debug)]
pub struct PublishReceiptArgs {
    #[arg(long, value_enum, default_value = "hook")]
    kind: Kind,
    /// Kind hook: the file holding `record-cells`' stdout.
    #[arg(long, value_name = "FILE")]
    receipt: Option<PathBuf>,
    #[arg(long)]
    head: String,
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(ENVIRONMENTS))]
    environment: String,
    /// Kind hook: print `{local, published, attempts, error}`.
    #[arg(long)]
    json: bool,
    /// The resolved plan the run or leg ran under.
    #[arg(long, value_name = "FILE")]
    plan: Option<PathBuf>,
    #[arg(long)]
    package: Option<String>,
    /// Kind rig: the leg's fetched staging directory.
    #[arg(long, value_name = "DIR")]
    reports_dir: Option<PathBuf>,
    /// Kind rig: where the per-run proof directory is created.
    #[arg(long, value_name = "DIR")]
    evidence_dir: Option<PathBuf>,
    #[arg(long)]
    run_id: Option<String>,
    #[arg(long)]
    base: Option<String>,
    /// Kind rig: the fetched capture directory, holding the `before` and
    /// `after` sessions `capture begin` wrote at the remote.
    #[arg(long, value_name = "DIR")]
    capture: Option<PathBuf>,
    /// Kind rig: the session ID the remote printed before its tests.
    #[arg(long, value_name = "ID")]
    capture_session: Option<String>,
    /// Kind rig: the session ID the remote printed after its tests.
    #[arg(long, value_name = "ID")]
    capture_after: Option<String>,
    /// Kind rig: the remote's Rust toolchain version.
    #[arg(long)]
    rust: Option<String>,
    /// Kind rig: the JSON `capture observe` printed at the remote: a native
    /// run's compiler and effective build settings, and the runner tools.
    #[arg(long, value_name = "JSON")]
    observed: Option<String>,
    /// Kind rig: the archive verdict the remote recorded past `ci-build`'s verifier.
    #[arg(long, value_enum)]
    archive_verdict: Option<crate::capture::VerdictArg>,
    /// Kind rig: the SHA-256 of the archive the remote consumed.
    #[arg(long)]
    archive_sha256: Option<String>,
    /// Kind rig: which cell-record generation to stage.
    #[arg(long, value_enum, default_value_t = crate::capture::WritesArg::Legacy)]
    proof_writes: crate::capture::WritesArg,
    #[arg(long, allow_negative_numbers = true)]
    exit_code: Option<i64>,
    #[arg(long, default_value_t = 0)]
    duration: u64,
    #[arg(long, default_value = "")]
    host_label: String,
    #[arg(long, default_value = "")]
    build_key: String,
    #[arg(long, default_value = "")]
    build_digest: String,
    /// Kind rig: the observation this leg retries, as `retry-predecessor`
    /// printed it when the leg started.
    #[arg(long)]
    retry_of: Option<String>,
    /// Kind rig: the branch of this repository the leg tested
    /// (`refs/heads/<name>`), whose scope it records under when
    /// `origin/main` does not reach its head.
    #[arg(long, value_name = "REF")]
    branch: Option<String>,
    /// The repository the revisions resolve in, and whose
    /// `scripts/ci/completion.py` certifies a rig leg.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct RetryPredecessorArgs {
    #[arg(long)]
    head: String,
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(ENVIRONMENTS))]
    environment: String,
    #[arg(long)]
    package: String,
    #[arg(long, default_value = "L1")]
    gate: String,
    /// The branch the leg tests (`refs/heads/<name>`), as `publish-receipt`
    /// is given it: the predecessor is read in the scope the retry records under.
    #[arg(long, value_name = "REF")]
    branch: Option<String>,
    #[arg(long, default_value = ".")]
    repo: PathBuf,
}

pub fn dispatch(command: &Command) -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => return failed(&EvidenceError::Unavailable(format!("the async runtime: {error}"))),
    };
    match command {
        Command::RecordCells(args) => runtime.block_on(record_cells(args)),
        Command::PublishReceipt(args) if args.kind == Kind::Hook => runtime.block_on(publish_hook(args)),
        Command::PublishReceipt(args) => runtime.block_on(publish_rig(args)),
        Command::PublishBundle(args) => publish_bundle(args),
        Command::RetryPredecessor(args) => runtime.block_on(retry_predecessor(args)),
    }
}

pub(crate) fn failed(error: &EvidenceError) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "error: {error}");
    ExitCode::from(error.exit_code() as u8)
}

fn invalid(message: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(message.into())
}

/// `git rev-parse --verify <name>^{commit}` (or `^{tree}`) in `repo`.
pub(crate) fn rev_parse(repo: &Path, name: &str, kind: &str) -> Result<ObjectId, EvidenceError> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["rev-parse", "--verify", "--quiet", &format!("{name}^{{{kind}}}")])
        .output()
        .map_err(|error| EvidenceError::Unavailable(format!("git could not run: {error}")))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !output.status.success() || text.len() != 40 {
        return Err(invalid(format!("{name} does not resolve to a {kind} in {}", repo.display())));
    }
    Ok(ObjectId(text))
}

pub(crate) use evidence_client::recording::staged::host_description;

fn home() -> Option<PathBuf> {
    std::env::home_dir()
}

/// `Path.expanduser` for `~` and `~/…`, then required absolute.
fn absolute_dir(text: &str, flag: &str) -> Result<PathBuf, EvidenceError> {
    let path = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') || rest.starts_with('\\') => {
            let home = home().ok_or_else(|| invalid(format!("{flag} names ~ and there is no home directory")))?;
            home.join(rest.trim_start_matches(['/', '\\']))
        }
        _ => PathBuf::from(text),
    };
    if !path.is_absolute() {
        return Err(invalid(format!("{flag} {} is not an absolute directory", path.display())));
    }
    Ok(path)
}

fn plan_of(path: &Path) -> Result<(Json, Plan), EvidenceError> {
    let bytes = std::fs::read(path).map_err(|error| invalid(format!("{}: {error}", path.display())))?;
    let value = load_strict(&bytes, PLAN_SIZE_LIMIT).map_err(|problem| invalid(format!("{}: {problem}", path.display())))?;
    let plan = Plan::from_value(&value, &path.display().to_string())?;
    Ok((value, plan))
}

/// `observation_notes.hook_features`: each package's `test_args`.
fn hook_features(plan: &Json) -> Vec<(String, String)> {
    let packages = plan.as_object().and_then(|plan| plan.get("packages")).and_then(Json::as_array).unwrap_or_default();
    packages
        .iter()
        .filter_map(Json::as_object)
        .filter_map(|package| {
            let name = package.get("package")?.as_str()?.to_owned();
            let args = package.get("test_args").and_then(Json::as_str).unwrap_or_default().to_owned();
            Some((name, args))
        })
        .collect()
}

pub(crate) fn pending_store(context: &RepositoryContext) -> Result<PendingStore, EvidenceError> {
    let directory = pending::evidence_dir(env, home().as_deref())?;
    PendingStore::open(&directory, context)
}

// --- record-cells ------------------------------------------------------------

async fn record_cells(args: &RecordCellsArgs) -> ExitCode {
    match recorded(args).await {
        Ok(recorded) => {
            let test = match recorded.test {
                TestOutcome::Passed => "passed",
                TestOutcome::Failed => "failed",
                TestOutcome::Incomplete => "incomplete",
            };
            let outside_plan: Vec<String> = recorded.outside_plan.iter().map(crate::capture::spelled).collect();
            for cell in &outside_plan {
                let _ = writeln!(std::io::stderr(), "record-cells: not recorded: {cell} is evidence of no cell of the plan");
            }
            let mut document = Object::new();
            document
                .insert("bundle", Json::string(recorded.bundle.id()))
                .insert("outside_plan", Json::Array(outside_plan.iter().map(|cell| Json::string(cell)).collect()))
                .insert("test", test);
            println!("{}", canonical(&Json::Object(document)));
            ExitCode::SUCCESS
        }
        Err(error) => failed(&error),
    }
}

async fn recorded(args: &RecordCellsArgs) -> Result<recording::Recorded, EvidenceError> {
    let context = RepositoryContext::rusty_biscuit();
    if args.report_dir.trim().is_empty() {
        return Err(invalid(
            "record-cells needs --report-dir: the receipt names where the reports are retained, and the staging directory does not outlive the hook",
        ));
    }
    let report_dir = absolute_dir(&args.report_dir, "--report-dir")?;
    let branch = branch_of(args.branch.as_deref())?;
    let (plan_value, plan) = plan_of(&args.plan)?;
    let prior = if args.prior_receipt.is_empty() {
        None
    } else {
        Some(std::fs::read(&args.prior_receipt).map_err(|error| invalid(format!("{}: {error}", args.prior_receipt)))?)
    };
    let head = rev_parse(&args.repo, &args.head, "commit")?;
    let base = rev_parse(&args.repo, &args.base, "commit")?;
    let tree = rev_parse(&args.repo, &head.0, "tree")?;
    let git = GixObjects::open(&args.repo)?;

    let (scope, reference) = recording_scope(&context, branch, args.pull_request).await?;

    let (os, kernel) = host_description();
    let receipt_context = ReceiptContext {
        plan_value: &plan_value,
        plan: &plan,
        environment: &args.environment,
        base: &base,
        head: &head,
        tree: &tree,
        completion: &args.completion,
    };
    let host = ReceiptHost { os, kernel, report_dir: report_dir.display().to_string() };
    let receipt = staged::record_cells(&git, &receipt_context, &host, &args.stage, prior.as_deref()).await?;
    let options = AdapterOptions { package_features: hook_features(&plan_value), ..AdapterOptions::default() };
    let public = report_dir.join("public");
    let projection = public_staging::project_hook(&receipt, &report_dir, &public);
    let private_reader = HostReportReader::new(home().unwrap_or_default());
    let public_reader = public_staging::PublicReports(public.clone());
    let (receipt, reader, run_root, listings) = match &projection {
        Ok((receipt, listings)) => (receipt, &public_reader as &dyn evidence_client::contracts::ReportReader, public, Some(listings)),
        Err(error) => {
            let _ = writeln!(std::io::stderr(), "record-cells: public proof could not be staged ({error}); private proof is retained");
            (&receipt, &private_reader as &dyn evidence_client::contracts::ReportReader, report_dir, None)
        }
    };
    let adapted = adapt_receipt_with(receipt, reader, &options).map_err(|problems| {
        let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
        invalid(format!("the receipt: {}", joined.join("; ")))
    })?;
    let request = RecordingRequest {
        context: context.clone(),
        scope,
        source: SourceContext { repository_id: context.repository_id, reference, head, tree },
        plan,
        collection: adapted.canonical.into_bytes(),
        run_root,
    };
    let recorded = recording::record(&request, &git, &NativeFiles, &pending_store(&context)?).await?;
    if let Some(listings) = listings {
        public_staging::save_listings(recorded.bundle.path(), listings)?;
    }
    Ok(recorded)
}

/// `--branch REF` as its full ref and branch name, validated before
/// anything is read.
pub(crate) fn branch_of(branch: Option<&str>) -> Result<Option<(String, String)>, EvidenceError> {
    match branch {
        Some(branch) => match branch.strip_prefix("refs/heads/") {
            Some(name) if !name.is_empty() => Ok(Some((branch.to_owned(), name.to_owned()))),
            _ => Err(invalid(format!("--branch {branch} is not a full refs/heads/<name> ref"))),
        },
        None => Ok(None),
    }
}

/// The scope and source ref a run records under: a branch, or a
/// same-repository pull request verified on GitHub.
pub(crate) async fn recording_scope(
    context: &RepositoryContext,
    branch: Option<(String, String)>,
    pull_request: Option<u64>,
) -> Result<(Scope, String), EvidenceError> {
    match (branch, pull_request) {
        (Some((reference, name)), _) => {
            Ok((Scope::Branch { digest: branch_digest(context.repository_id, &name) }, reference))
        }
        (None, Some(number)) => {
            let github = GitHubActions::from_env(&context.full_name, env)?;
            let label = format!("/pulls/{number}");
            let facts = evidence_client::hosted::PullFacts::parse(&github.get(&label).await?, &label)
                .map_err(EvidenceError::Unavailable)?;
            if facts.number != number
                || facts.head_repository_id != context.repository_id
                || facts.base_repository_id != context.repository_id
            {
                return Err(invalid(format!(
                    "pull request #{number} is not a same-repository pull request of {}",
                    context.full_name
                )));
            }
            Ok((Scope::PullRequest(number), format!("refs/heads/{}", facts.head_ref)))
        }
        (None, None) => Err(invalid("a recording needs --pull-request N or --branch REF")),
    }
}

// --- publish-receipt ---------------------------------------------------------

async fn publish_hook(args: &PublishReceiptArgs) -> ExitCode {
    let (Some(receipt), Some(_plan)) = (&args.receipt, &args.plan) else {
        return failed(&invalid("--kind hook needs --receipt and --plan"));
    };
    if args.retry_of.is_some() {
        return failed(&invalid(
            "--retry-of names one cell's predecessor; a hook receipt retries nothing (a deliberate retry is a `just cross-check` leg)",
        ));
    }
    let bundle_id = match bundle_of(receipt) {
        Ok(id) => id,
        Err(error) => return failed(&error),
    };
    let head = match rev_parse(&args.repo, &args.head, "commit") {
        Ok(head) => head,
        Err(error) => return failed(&error),
    };
    let reading = match authority().await {
        Ok(reading) => reading,
        Err(error) => return failed(&error),
    };
    if reading.authority == Authority::Notes {
        return failed(&not_authoritative(&reading, "publish-receipt"));
    }
    let context = RepositoryContext::rusty_biscuit();
    let bundle = match pending_store(&context).and_then(|pending| pending.bundle(&bundle_id)) {
        Ok(Some(bundle)) => bundle,
        Ok(None) => return nothing_recorded(&format!("bundle {bundle_id} is not pending on this host")),
        Err(error) => return nothing_recorded(&error.to_string()),
    };
    let manifest = bundle.manifest();
    if manifest.source.head != head || manifest.targets.iter().any(|target| target.cell.environment != args.environment) {
        return failed(&invalid(format!(
            "bundle {bundle_id} was recorded at another head or environment than --head {} --environment {}",
            head.0, args.environment
        )));
    }
    let outcome = if reading.authority == Authority::Paused {
        Err(not_authoritative(&reading, "publish-receipt").to_string())
    } else {
        store_once(&args.repo, &bundle).await
    };
    if args.json {
        let error = outcome.as_ref().err().map_or(Json::Null, |error| Json::string(error));
        let mut document = Object::new();
        document
            .insert("local", Json::Bool(true))
            .insert("published", Json::Bool(outcome.is_ok()))
            .insert("attempts", Json::uint(u64::from(reading.authority == Authority::R2)))
            .insert("error", error);
        println!("{}", canonical(&Json::Object(document)));
    }
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // A paused authority refuses the retry too, so only a failed
            // write names it.
            let retry = if reading.authority == Authority::Paused {
                String::new()
            } else {
                format!("; retry with `evidence-client publish-bundle --bundle {bundle_id}`")
            };
            let _ = writeln!(std::io::stderr(), "publish-receipt: local only - {error}{retry}");
            ExitCode::from(EXIT_RETAINED_LOCALLY)
        }
    }
}

fn nothing_recorded(reason: &str) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "publish-receipt: no observation recorded - {reason}");
    ExitCode::from(EXIT_NOTHING_RECORDED)
}

/// The bundle ID of a `record-cells` stdout document.
fn bundle_of(path: &Path) -> Result<String, EvidenceError> {
    let bytes = std::fs::read(path).map_err(|error| invalid(format!("{}: {error}", path.display())))?;
    let value = load_strict(&bytes, MEMBER_LIMIT).map_err(|problem| invalid(format!("{}: {problem}", path.display())))?;
    let bundle = value.as_object().and_then(|object| object.get("bundle")).and_then(Json::as_str);
    match bundle {
        Some(id) if id.len() == 64 && id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) => Ok(id.to_owned()),
        _ => Err(invalid(format!(
            "{}: is not record-cells output; /bundle must be a 64-digit bundle ID",
            path.display()
        ))),
    }
}

fn publish_bundle(args: &PublishBundleArgs) -> ExitCode {
    crate::support::run(&args.output, async {
        crate::support::require_r2("publish-bundle").await?;
        let bundle = pending_store(&RepositoryContext::rusty_biscuit())?
            .bundle(&args.bundle)?
            .ok_or_else(|| EvidenceError::InvalidInput(format!("no pending bundle {}", args.bundle)))?;
        let stored = crate::support::store_bundle(&args.repo, &bundle).await?;
        let cells: Vec<String> = stored
            .targets
            .iter()
            .map(|target| format!("{}/{}/{}", target.cell.package, target.cell.environment, target.cell.gate))
            .collect();
        let prose = vec![crate::support::paragraph(vec![
            crate::support::strong("Stored "),
            RenderNode::text(cells.join(", ")),
        ])];
        Ok((Rendered { data: serde_json::json!({"bundle": stored.bundle_id, "cells": cells}), prose }, 0))
    })
}

async fn store_once(repo: &Path, bundle: &pending::PendingBundle) -> Result<(), String> {
    crate::support::store_bundle(repo, bundle).await.map(|_| ()).map_err(|error| error.to_string())
}

/// A rig leg that must publish nothing, with the reason to print.
struct Declined(String);

impl From<EvidenceError> for Declined {
    fn from(error: EvidenceError) -> Self {
        Self(match error {
            EvidenceError::InvalidInput(reason) => reason,
            other => other.to_string(),
        })
    }
}

struct RigInputs<'a> {
    plan: &'a Path,
    package: &'a str,
    reports: &'a Path,
    evidence_dir: &'a Path,
    run_id: &'a str,
    base: &'a str,
    exit_code: i64,
}

async fn publish_rig(args: &PublishReceiptArgs) -> ExitCode {
    let missing: Vec<&str> = [
        ("--plan", args.plan.is_none()),
        ("--package", args.package.is_none()),
        ("--reports-dir", args.reports_dir.is_none()),
        ("--evidence-dir", args.evidence_dir.is_none()),
        ("--run-id", args.run_id.is_none()),
        ("--base", args.base.is_none()),
        ("--exit-code", args.exit_code.is_none()),
    ]
    .into_iter()
    .filter_map(|(flag, absent)| absent.then_some(flag))
    .collect();
    if !missing.is_empty() {
        return failed(&invalid(format!("--kind rig needs {}", missing.join(", "))));
    }
    let inputs = RigInputs {
        plan: args.plan.as_deref().expect("checked"),
        package: args.package.as_deref().expect("checked"),
        reports: args.reports_dir.as_deref().expect("checked"),
        evidence_dir: args.evidence_dir.as_deref().expect("checked"),
        run_id: args.run_id.as_deref().expect("checked"),
        base: args.base.as_deref().expect("checked"),
        exit_code: args.exit_code.expect("checked"),
    };
    if inputs.run_id.is_empty() || inputs.run_id.len() > 128 || !inputs.run_id.bytes().all(|byte|
        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return failed(&invalid("--run-id must be a bounded identifier"));
    }
    if let Err(error) = branch_of(args.branch.as_deref()) {
        return failed(&error);
    }
    if let Some(retry) = &args.retry_of
        && !(retry.len() == 64 && retry.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
    {
        return failed(&invalid(format!("--retry-of {retry} is not an observation ID")));
    }
    let environment = &args.environment;
    match rig(args, &inputs).await {
        Ok(Ok((outcome, head))) => {
            let label = if outcome == "pass" { "a passing" } else { "a FAILING" };
            println!(
                "cross-check: published {label} {environment} observation for {} at {}.",
                inputs.package,
                &head.0[..9]
            );
            ExitCode::SUCCESS
        }
        Ok(Err((outcome, reason))) => {
            let label = if outcome == "pass" { "a passing" } else { "a FAILING" };
            let _ = writeln!(
                std::io::stderr(),
                "cross-check: recorded {label} {environment} observation for {} locally; it could not be stored ({reason})",
                inputs.package
            );
            ExitCode::from(EXIT_RETAINED_LOCALLY)
        }
        Err(Rig::Declined(Declined(reason))) => {
            let _ = writeln!(std::io::stderr(), "cross-check: publishing no {environment} observation - {reason}");
            ExitCode::from(EXIT_NOTHING_RECORDED)
        }
        Err(Rig::Refused(error)) => failed(&error),
    }
}

enum Rig {
    Declined(Declined),
    /// The authority is `notes`, or its reading failed: nothing recorded.
    Refused(EvidenceError),
}

impl From<Declined> for Rig {
    fn from(declined: Declined) -> Self {
        Self::Declined(declined)
    }
}

type Published = Result<(String, ObjectId), (String, String)>;

/// A rig leg's captured facts, judged before anything is read from the
/// authority: the session bound before the tests, re-read by its ID.
struct Captured {
    staging: PathBuf,
    session: String,
    document: SessionDocument,
    before: Session,
}

fn short(text: &str) -> &str {
    text.get(..9).unwrap_or(text)
}

/// The facts a rig leg's remote capture recorded, in place of trusting the
/// leg's producer: a before session that can earn reuse for exactly this
/// cell, head, tree, and plan, and an after session of the same capture whose
/// checks still pass. Every refusal is the reason the leg publishes nothing.
fn captured_facts(
    args: &PublishReceiptArgs,
    inputs: &RigInputs<'_>,
    cell: &CellKey,
    head: &ObjectId,
    tree: &ObjectId,
) -> Result<Captured, Declined> {
    let (Some(directory), Some(session)) = (&args.capture, &args.capture_session) else {
        return Err(Declined(
            "the remote captured no facts before its tests (no capture session), so nothing says where and how it ran".to_owned(),
        ));
    };
    let unusable = |what: &str, error: EvidenceError| Declined(format!("the remote's {what} capture is unusable: {}", Declined::from(error).0));
    let before = Session::open(&directory.join("before"), session).map_err(|error| unusable("before", error))?;
    let Some(after_id) = &args.capture_after else {
        return Err(Declined(
            "the remote recorded no facts after its tests (no after session), so nothing says its checkout was unchanged".to_owned(),
        ));
    };
    let after = Session::open(&directory.join("after"), after_id).map_err(|error| unusable("after", error))?;
    let (document, later) = (before.document(), after.document());

    let spell = |cell: &CellKey| format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    if document.cells != [cell.clone()] {
        let selected: Vec<String> = document.cells.iter().map(spell).collect();
        return Err(Declined(format!("the remote captured {}, not {}", selected.join(", "), spell(cell))));
    }
    let plan = std::fs::read(inputs.plan).map_err(|error| Declined(format!("{}: {error}", inputs.plan.display())))?;
    if pending::MemberRef::of(&plan).sha256 != document.plan_sha256 {
        return Err(Declined("the remote captured its run under another plan than the one this leg shipped".to_owned()));
    }
    if document.head != head.0 || document.tree != tree.0 {
        return Err(Declined(format!(
            "the remote tested tree {} is not this head's tree {}; a patched or older tree is not evidence for this head",
            short(&document.tree),
            short(&tree.0)
        )));
    }
    let same_capture = (&later.plan_sha256, &later.head, &later.tree, &later.cells, later.mode, &later.filters)
        == (&document.plan_sha256, &document.head, &document.tree, &document.cells, document.mode, &document.filters)
        && (&later.features, &later.predecessors, later.isolation, &later.checkout, &later.outputs, &later.host)
            == (&document.features, &document.predecessors, document.isolation, &document.checkout, &document.outputs, &document.host);
    if !same_capture {
        return Err(Declined("the remote's after session is not of the same capture as its before session".to_owned()));
    }
    if !document.smoke.is_empty() {
        let reasons: Vec<String> = document.smoke.iter().map(ToString::to_string).collect();
        return Err(Declined(format!("the run was smoke and proves nothing: {}", reasons.join("; "))));
    }
    if !later.before.all_pass() {
        let changed: Vec<String> = later
            .smoke
            .iter()
            .filter(|reason| reason.code == SmokeCode::DirtyCheckout)
            .map(|reason| reason.detail.clone())
            .collect();
        return Err(Declined(format!("the remote checkout changed during the run: {}", changed.join("; "))));
    }
    if document.mode == ExecutionMode::Archive
        && (!matches!(args.archive_verdict, Some(crate::capture::VerdictArg::Verified))
            || args.build_key.is_empty()
            || args.build_digest.is_empty()
            || args.archive_sha256.is_none())
    {
        return Err(Declined(
            "the remote recorded no verified archive (verdict, build key, digest, and SHA-256), so the archive it ran is unknown".to_owned(),
        ));
    }
    let (staging, document) = (before.staging().to_path_buf(), document.clone());
    Ok(Captured { staging, session: session.clone(), document, before })
}

/// The fetched staging directory's companion results, where `cross-check.sh`
/// has the remote write them, as the hook stages its own.
const RIG_COMPANIONS_DIRECTORY: &str = "companions";

/// The companion activities the remote recorded for `cell`
/// (`companion_suites.py --out` under [`RIG_COMPANIONS_DIRECTORY`]), with
/// their public record placed in `run_root`. Results that cannot be
/// recorded are reported and dropped, so the cell's planned suites stay
/// unproved rather than the leg going unrecorded.
fn rig_companions(before: &Session, cell: &CellKey, reports: &Path, run_root: &Path) -> Vec<capture::CompanionOutcome> {
    let results = reports.join(RIG_COMPANIONS_DIRECTORY).join(format!("{}-{}.json", cell.package, cell.gate));
    capture::staged_companions(before, cell, &results, run_root).unwrap_or_else(|error| {
        let _ = writeln!(
            std::io::stderr(),
            "cross-check: the companion suites of {}/{}/{} are not recorded: {error}",
            cell.package, cell.environment, cell.gate
        );
        Vec::new()
    })
}

/// The checkout facts `finish` re-inspects, as the remote's after session
/// recorded them. [`captured_facts`] admits only an after session whose six
/// checks all passed at the bound head and tree, so a clean checkout at that
/// head is exactly what the remote saw; the remote checkout itself is gone.
struct UnchangedCheckout {
    head: ObjectId,
    tree: ObjectId,
}

impl CheckoutInspector for UnchangedCheckout {
    fn inspect(&self, _checkout: &Path, _expected_head: &ObjectId) -> Result<CheckoutFacts, EvidenceError> {
        Ok(CheckoutFacts {
            head: Some(self.head.clone()),
            tree: Some(self.tree.clone()),
            expected_tree: Some(self.tree.clone()),
            linked: true,
            ..CheckoutFacts::default()
        })
    }
}

/// What the remote's `capture observe` printed, or `None` when it observed
/// nothing.
fn observation(args: &PublishReceiptArgs) -> Result<Option<observe::Observation>, Declined> {
    let Some(text) = args.observed.as_deref() else { return Ok(None) };
    let value = load_strict(text.as_bytes(), MEMBER_LIMIT)
        .map_err(|problem| Declined(format!("the remote's observation is not JSON: {problem}")))?;
    observe::Observation::from_json(&value)
        .map(Some)
        .map_err(|problem| Declined(format!("the remote's observation is unusable: {problem}")))
}

/// The build settings the leg actually used: the verified archive's own
/// identity in archive mode; in native mode what the remote's `capture
/// observe` established in the checkout the tests built in, which must be
/// the build of the expected listing's `target`. A leg written under
/// [`ProofWrites::Legacy`] stages no proof, so a native leg whose remote
/// withheld its settings is still recorded, with settings that match no
/// contract.
fn actual_build(
    captured: &Captured,
    directory: &Path,
    args: &PublishReceiptArgs,
    observed: Option<&observe::Observation>,
    target: &str,
    writes: ProofWrites,
) -> Result<ActualBuild, Declined> {
    if captured.document.mode == ExecutionMode::Native {
        let Some((_, observed)) = observed.and_then(|observation| observation.native.as_ref()) else {
            if writes == ProofWrites::Legacy {
                return Ok(ActualBuild {
                    target: target.to_owned(),
                    profile: "test".to_owned(),
                    flags: Vec::new(),
                    config_sha256: capture::cargo_config_identity(&Json::Array(Vec::new())).map_err(Declined::from)?,
                    linker: "withheld".to_owned(),
                });
            }
            return Err(Declined(
                "the remote established no build settings (`capture observe` withheld or did not run), so the run's build is unknown"
                    .to_owned(),
            ));
        };
        if observed.build.target != target {
            return Err(Declined(format!(
                "the remote observed a build of {}, and its tests ran {target} binaries",
                observed.build.target
            )));
        }
        return Ok(observed.build.clone());
    }
    let path = directory.join("build-manifest.json");
    let unusable = |problem: String| Declined(format!("the verified build manifest {}: {problem}", path.display()));
    let bytes = std::fs::read(&path).map_err(|error| unusable(error.to_string()))?;
    let manifest = load_strict(&bytes, MEMBER_LIMIT).map_err(|problem| unusable(problem.to_string()))?;
    let member = |object: Option<&Json>, name: &str| object.and_then(Json::as_object).and_then(|object| object.get(name)).cloned();
    let text = |object: Option<&Json>, name: &str| member(object, name).and_then(|value| value.as_str().map(str::to_owned));
    if text(Some(&manifest), "key").as_deref() != Some(args.build_key.as_str())
        || text(Some(&manifest), "digest").as_deref() != Some(args.build_digest.as_str())
    {
        return Err(unusable(format!("is not the build {} the remote verified", args.build_key)));
    }
    let identity = member(Some(&manifest), "identity");
    let field = |name: &str| text(identity.as_ref(), name).ok_or_else(|| unusable(format!("names no identity.{name}")));
    let config = member(identity.as_ref(), "cargo_config").ok_or_else(|| unusable("names no identity.cargo_config".to_owned()))?;
    Ok(ActualBuild {
        target: field("target")?,
        profile: field("profile")?,
        flags: field("rustflags")?.split_whitespace().map(str::to_owned).collect(),
        config_sha256: capture::cargo_config_identity(&config).map_err(Declined::from)?,
        linker: field("linker")?,
    })
}

/// The scope a remote leg records under, decided by where its head is
/// ([`recording::tested_scope`]): `main` when this checkout's `origin/main`
/// reaches it, otherwise the `--branch` it names. The producer and the
/// rig it ran on decide nothing; ingestion verifies the scope again
/// against the forge before anything is stored.
async fn leg_scope(
    context: &RepositoryContext,
    repo: &Path,
    git: &GixObjects,
    head: &ObjectId,
    branch: Option<&str>,
) -> Result<(Scope, String), EvidenceError> {
    let branch = branch_of(branch)?;
    let main = rev_parse(repo, "refs/remotes/origin/main", "commit").ok();
    recording::tested_scope(context, git, head, main.as_ref(), branch.as_ref().map(|(_, name)| name.as_str())).await
}

/// `observation_notes.publish_rig_cell`, judged by the leg's captured facts.
/// The outer `Ok` is the recorded outcome: published (`Ok`) or retained
/// locally (`Err` with the reason).
async fn rig(args: &PublishReceiptArgs, inputs: &RigInputs<'_>) -> Result<Published, Rig> {
    let environment = args.environment.as_str();
    let package = inputs.package;
    let gate = "L1";
    let context = RepositoryContext::rusty_biscuit();
    let writes = match args.proof_writes {
        crate::capture::WritesArg::Legacy => ProofWrites::Legacy,
        crate::capture::WritesArg::AttemptProof => ProofWrites::AttemptProof,
    };
    // A version-1 record carries no proof of where it ran, and its readers
    // have only ever credited rig records of these two environments.
    if writes == ProofWrites::Legacy && !CROSS_CHECK_HOSTS.iter().any(|(name, _, _)| *name == environment) {
        return Err(Declined(format!(
            "{environment} is not a rig environment for a version-1 record; a WSL2 result is never filed as native Windows, nor the reverse"
        ))
        .into());
    }
    let head = rev_parse(&args.repo, &args.head, "commit").map_err(Declined::from)?;
    let tree = rev_parse(&args.repo, &head.0, "tree").map_err(Declined::from)?;
    let base = rev_parse(&args.repo, inputs.base, "commit").map_err(Declined::from)?;
    let cell = CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() };
    let captured = captured_facts(args, inputs, &cell, &head, &tree)?;
    let (plan_value, plan) = plan_of(inputs.plan).map_err(|error| Declined(format!("the resolved plan is invalid: {error}")))?;
    let Some(planned) = plan.cell(&cell) else {
        return Err(Declined(format!(
            "the resolved plan has no {package}/{environment}/{gate} cell for this head, so the run proves nothing the plan asked for"
        ))
        .into());
    };
    let git = GixObjects::open(&args.repo).map_err(Declined::from)?;
    let (scope, reference) = leg_scope(&context, &args.repo, &git, &head, args.branch.as_deref()).await.map_err(Declined::from)?;
    let report_source = inputs.reports.join(gate).join(format!("{package}.xml"));
    if !report_source.is_file() {
        return Err(Declined("the remote run produced no JUnit report".to_owned()).into());
    }
    let Some(rust) = args.rust.clone().filter(|rust| !rust.trim().is_empty()) else {
        return Err(Declined("the remote recorded no Rust toolchain version".to_owned()).into());
    };

    let reading = authority().await.map_err(Rig::Refused)?;
    if reading.authority == Authority::Notes {
        return Err(Rig::Refused(not_authoritative(&reading, "publish-receipt")));
    }

    let chain = match &args.retry_of {
        Some(predecessor) => {
            carried_chain(&context, &scope, &cell, &head, &tree, predecessor, captured.document.filter(&cell)).await
        }
        None => None,
    };

    let evidence_dir = absolute_dir(&inputs.evidence_dir.display().to_string(), "--evidence-dir").map_err(Declined::from)?;
    let retained = evidence_dir.join(&head.0).join(environment).join(format!("{package}-{gate}-{}", inputs.run_id));
    // A run ID names one run: replacing its directory never touches the
    // documents another run's digests depend on.
    let _ = std::fs::remove_dir_all(&retained);
    let finished = async {
        std::fs::create_dir_all(&retained).map_err(|error| Declined(format!("{}: {error}", retained.display())))?;
        let stage = RigStage { plan_value: &plan_value, plan: &plan, planned, git: &git, head: &head, base: &base, tree: &tree, retained: &retained };
        let staged = stage_rig(args, inputs, &stage, captured.document.filter(&cell), chain.as_ref()).await?;
        let Some(nextest) = staged.nextest.clone() else {
            return Err(Declined("the expected manifest names no nextest version, so the run's tools are unknown".to_owned()));
        };
        let directory = args.capture.as_deref().expect("captured_facts checked the capture directory");
        let observed = observation(args)?;
        let build = actual_build(&captured, directory, args, observed.as_ref(), &staged.target, writes)?;
        let archive = (captured.document.mode == ExecutionMode::Archive).then(|| ArchiveProof {
            verdict: ArchiveVerdict::Verified,
            build_key: args.build_key.clone(),
            archive_sha256: args.archive_sha256.clone().unwrap_or_default(),
        });
        let public = retained.join("public");
        let run_root = if public.is_dir() { public } else { retained.clone() };
        let companions = rig_companions(&captured.before, &cell, inputs.reports, &run_root);
        let request = FinishRequest {
            staging: captured.staging.clone(),
            session: captured.session.clone(),
            context: context.clone(),
            scope,
            reference,
            collection: Some(staged.collection),
            commands: Vec::new(),
            run_root,
            outcome: AttemptOutcome::Completed,
            tools: Tools { rust: Some(rust), nextest: Some(nextest), others: observed.map(|observation| observation.tools).unwrap_or_default() },
            build,
            archive,
            companions,
            writes,
            retried: chain.iter().cloned().collect(),
        };
        let inspector = UnchangedCheckout { head: head.clone(), tree: tree.clone() };
        let pending = pending_store(&context).map_err(Declined::from)?;
        let finished = capture::finish(&request, &inspector, &git, &NativeFiles, &pending).await.map_err(Declined::from)?;
        // A planned companion suite the remote did not run, or that failed,
        // leaves the cell recorded but not reusable; say why.
        for line in &finished.unproved {
            let _ = writeln!(std::io::stderr(), "cross-check: unproved: {line}");
        }
        Ok((finished, staged.outcome))
    }
    .await;
    let (finished, outcome) = match finished {
        Ok(finished) => finished,
        Err(declined) => {
            let _ = std::fs::remove_dir_all(&retained);
            return Err(declined.into());
        }
    };
    if reading.authority == Authority::Paused {
        return Ok(Err((outcome, not_authoritative(&reading, "publish-receipt").to_string())));
    }
    Ok(match store_once(&args.repo, &finished.bundle).await {
        Ok(()) => Ok((outcome, head)),
        Err(reason) => Err((outcome, reason)),
    })
}

/// The recorded chain of the predecessor the leg named before it ran, which
/// its collection must carry for the retry link to resolve
/// ([`recording::recorded_retry_chain`]). `None`, with the reason on stderr,
/// when the chain cannot be read or carried: the leg is then recorded
/// without a retry link, so it supersedes nothing and its predecessor stays
/// visible, rather than as an attempt no reader can accept.
async fn carried_chain(
    context: &RepositoryContext,
    scope: &Scope,
    cell: &CellKey,
    head: &ObjectId,
    tree: &ObjectId,
    predecessor: &str,
    filter: Option<&TestFilter>,
) -> Option<recording::RetryChain> {
    let found = match store() {
        Ok(store) => recording::recorded_retry_chain(&store, context, scope, cell, head, tree, predecessor, filter).await,
        Err(error) => Err(error),
    };
    found
        .inspect_err(|error| {
            let _ = writeln!(
                std::io::stderr(),
                "cross-check: unlinked: the leg named predecessor {} before it ran, but its recorded evidence cannot be carried ({error}); it is recorded without a retry link and clears nothing",
                short(predecessor)
            );
        })
        .ok()
}

struct RigStage<'a> {
    plan_value: &'a Json,
    plan: &'a Plan,
    planned: &'a evidence_client::qualification::PlannedCell,
    git: &'a GixObjects,
    head: &'a ObjectId,
    base: &'a ObjectId,
    tree: &'a ObjectId,
    retained: &'a Path,
}

/// A staged rig leg: the collection, the cell's outcome, and what the
/// remote's expected manifest says ran it.
struct RigStaged {
    collection: Vec<u8>,
    outcome: String,
    nextest: Option<String>,
    target: String,
}

/// `observation_notes.record_rig_cell` from the copy into the proof
/// directory on. `filter` is the captured run's filter, which only a
/// reusable capture of the planner's narrowing reaches here with; each
/// observation records it as the cell's `test_filter`, as a narrowed hook
/// cell does, so the record never claims the whole tier. With `retry`, each
/// new observation names its predecessor and the collection carries the
/// recorded chain unchanged beside them.
async fn stage_rig(
    args: &PublishReceiptArgs,
    inputs: &RigInputs<'_>,
    stage: &RigStage<'_>,
    filter: Option<&TestFilter>,
    retry: Option<&recording::RetryChain>,
) -> Result<RigStaged, Declined> {
    let (package, gate, environment) = (inputs.package, "L1", args.environment.as_str());
    let copy = |from: &Path, to: &Path| {
        std::fs::copy(from, to).map(|_| ()).map_err(|error| Declined(format!("{}: {error}", from.display())))
    };
    let report = stage.retained.join(format!("{package}-{gate}.xml"));
    copy(&inputs.reports.join(gate).join(format!("{package}.xml")), &report)?;
    let expected = stage.retained.join(format!("{package}-{gate}.expected.json"));
    let manifest_source = inputs.reports.join(format!("expected-{gate}.json"));
    let manifest = if manifest_source.is_file() {
        copy(&manifest_source, &expected)?;
        let unusable = |problem: String| Declined(format!("{}: {problem}", manifest_source.display()));
        let bytes = std::fs::read(&expected).map_err(|error| unusable(error.to_string()))?;
        match load_strict(&bytes, MEMBER_LIMIT).map_err(|problem| unusable(problem.to_string()))? {
            Json::Object(object) => Some(object),
            _ => return Err(unusable("is not a JSON object".to_owned())),
        }
    } else {
        None
    };
    let target = manifest.as_ref().and_then(|manifest| manifest.get("target")).and_then(Json::as_str).unwrap_or_default().to_owned();
    let completion_file = stage.retained.join(format!("{package}-{gate}.completion.json"));
    let proven = match certify(args, inputs, manifest.is_some().then_some(expected.as_path()), &target, &completion_file)? {
        Certified::Proven => true,
        Certified::Refused { codes, problems, infrastructure } => {
            let mut failed_only = !infrastructure && !codes.is_empty() && codes.iter().all(|code| code == "completion-test-failed");
            if manifest.is_none() && codes == ["completion-manifest-missing"] {
                failed_only = inputs.exit_code != 0;
            }
            if !failed_only {
                return Err(Declined(format!("the run is incomplete and proves nothing: {}", problems.join("; "))));
            }
            false
        }
    };
    if proven && inputs.exit_code != 0 {
        return Err(Declined(format!(
            "the run exited {} although its report shows every expected test passing, so the outcome is not attributable",
            inputs.exit_code
        )));
    }
    if !proven && inputs.exit_code == 0 {
        return Err(Declined(
            "the run exited 0 although its report shows a failing test, so the outcome is not attributable".to_owned(),
        ));
    }

    let binding = ProofCell {
        package: package.to_owned(), gate: gate.to_owned(), environment: environment.to_owned(),
        head: stage.head.0.clone(), target: target.clone(), producer_kind: "rig".to_owned(),
        run_id: Some(inputs.run_id.to_owned()), attempt: None,
    };
    let public = stage.retained.join("public");
    let (report, expected, completion_file) = if manifest.is_some() {
        let listing = staged::project_public_listing(&public_staging::read_member(&expected)?, &binding)?;
        let xml = staged::project_public_junit(&public_staging::read_member(&report)?, &listing, package)?;
        let public_report = public.join(format!("{package}-{gate}.xml"));
        let public_listing = public.join(format!("{package}-{gate}.expected.json"));
        let public_completion = public.join(format!("{package}-{gate}.completion.json"));
        public_staging::write_member(&public_report, &xml)?;
        public_staging::write_member(&public_listing, &listing)?;
        if proven {
            let projected = staged::project_public_completion(&public_staging::read_member(&completion_file)?, &binding)?;
            let mut body = load_strict(&projected, MEMBER_LIMIT)
                .map_err(|error| Declined(error.to_string()))?.as_object().expect("projected completion").clone();
            body.insert("reports", Json::Array(vec![Json::string(&format!("{package}-{gate}.xml"))]));
            public_staging::write_member(&public_completion, canonical(&Json::Object(body)).as_bytes())?;
        }
        (public_report, public_listing, public_completion)
    } else {
        (report, expected, completion_file)
    };
    let receipt_context = ReceiptContext {
        plan_value: stage.plan_value,
        plan: stage.plan,
        environment,
        base: stage.base,
        head: stage.head,
        tree: stage.tree,
        completion: "complete",
    };
    let run = RigRun {
        package,
        report: &report,
        exit_code: inputs.exit_code,
        duration_s: args.duration,
        host_label: &args.host_label,
        build_key: &args.build_key,
        build_digest: &args.build_digest,
    };
    let receipt = staged::rig_receipt(stage.git, &receipt_context, &run).await?;
    let (receipt, reader): (Json, Box<dyn evidence_client::contracts::ReportReader>) = if manifest.is_some() {
        let mut receipt = receipt.as_object().expect("rig receipt").clone();
        receipt.insert("host", public_staging::public_host(environment));
        (Json::Object(receipt), Box::new(public_staging::PublicReports(public)))
    } else {
        (receipt, Box::new(HostReportReader::new(home().unwrap_or_default())))
    };
    let nonempty = |name: &str| {
        manifest.as_ref().and_then(|manifest| manifest.get(name)).and_then(Json::as_str).filter(|text| !text.trim().is_empty())
    };
    let digest = |path: &Path| std::fs::read(path).map(|bytes| pending::MemberRef::of(&bytes).sha256);
    let mut proof = None;
    if let (Some(version), Some(_)) = (nonempty("nextest_version"), nonempty("target")) {
        let mut object = Object::new();
        object
            .insert("nextest_version", Json::string(version))
            .insert("target", Json::string(&target))
            .insert("expected_listing_digest", Json::string(&digest(&expected).map_err(|error| Declined(error.to_string()))?));
        if proven {
            object.insert(
                "completion_record_digest",
                Json::string(&digest(&completion_file).map_err(|error| Declined(error.to_string()))?),
            );
        }
        proof = Some(object);
    }
    if proven && proof.is_none() {
        return Err(Declined("the passing run's expected manifest names no nextest version or target".to_owned()));
    }
    let options = AdapterOptions {
        kind: "rig".to_owned(),
        proof,
        features: stage.plan.planned_features(stage.planned).to_owned(),
        package_features: Vec::new(),
        run_id: inputs.run_id.to_owned(),
    };
    let adapted = adapt_receipt_with(&receipt, reader.as_ref(), &options).map_err(|problems| {
        Declined(problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))
    })?;
    let mut observations: Vec<Json> = adapted
        .collection
        .as_object()
        .and_then(|collection| collection.get("observations"))
        .and_then(Json::as_array)
        .unwrap_or_default()
        .to_vec();
    if retry.is_some() || filter.is_some() {
        observations = observations
            .iter()
            .map(|observation| {
                let mut body = observation.as_object().cloned().unwrap_or_default();
                if let Some(retry) = retry {
                    body.insert("retry_of", Json::string(retry.predecessor()));
                }
                if let Some(filter) = filter {
                    let mut cell = body.get("cell").and_then(Json::as_object).cloned().unwrap_or_default();
                    filter.write(&mut cell);
                    body.insert("cell", Json::Object(cell));
                }
                with_identity(&body)
            })
            .collect();
    }
    let outcome = observations
        .first()
        .and_then(Json::as_object)
        .and_then(|observation| observation.get("cell"))
        .and_then(Json::as_object)
        .and_then(|cell| cell.get("outcome"))
        .and_then(Json::as_str)
        .unwrap_or("fail")
        .to_owned();
    let carried = retry.map_or(&[][..], recording::RetryChain::observations);
    observations.extend(carried.iter().map(|observation| Json::Object(observation.value().clone())));
    Ok(RigStaged {
        collection: collection_of(environment, stage.head, stage.tree, observations)?,
        outcome,
        nextest: nonempty("nextest_version").map(str::to_owned),
        target,
    })
}

/// `observation_notes.collection_of`, as canonical bytes.
fn collection_of(environment: &str, head: &ObjectId, tree: &ObjectId, mut observations: Vec<Json>) -> Result<Vec<u8>, Declined> {
    let id = |observation: &Json| {
        observation.as_object().and_then(|object| object.get("observation_id")).and_then(Json::as_str).unwrap_or_default().to_owned()
    };
    observations.sort_by_key(id);
    let mut document = Object::new();
    document
        .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
        .insert("environment", Json::string(environment))
        .insert("head", Json::string(&head.0))
        .insert("tree", Json::string(&tree.0))
        .insert("observations", Json::Array(observations));
    let document = Json::Object(document);
    if let Some(problem) = validate_collection(&document).first() {
        return Err(Declined(format!("the collection would be invalid: {problem}")));
    }
    Ok(canonical(&document).into_bytes())
}

enum Certified {
    Proven,
    Refused { codes: Vec<String>, problems: Vec<String>, infrastructure: bool },
}

/// `completion.validate` for the leg, by running the repository's own
/// `scripts/ci/completion.py` (the certifier CI's producers run), which
/// writes the record to `out` only when the cell is proven. Its exit `1`
/// is a coverage refusal and `2` an unreadable input; each problem is one
/// `  <code>: <message>` line on its stderr.
fn certify(
    args: &PublishReceiptArgs,
    inputs: &RigInputs<'_>,
    expected: Option<&Path>,
    target: &str,
    out: &Path,
) -> Result<Certified, Declined> {
    let script = args.repo.join("scripts").join("ci").join("completion.py");
    let python = env("BISCUIT_PYTHON").unwrap_or_else(|| if cfg!(windows) { "python".to_owned() } else { "python3".to_owned() });
    let mut command = std::process::Command::new(&python);
    command
        .arg(&script)
        .arg("--plan")
        .arg(inputs.plan)
        .args(["--cell", &format!("{}/{}/L1", inputs.package, args.environment)])
        .arg("--artifacts")
        .arg(inputs.reports)
        .args(["--target", target, "--run", inputs.run_id, "--attempt", "1"])
        .arg("--out")
        .arg(out)
        .arg("--root")
        .arg(&args.repo);
    if let Some(expected) = expected {
        command.arg("--expected-manifest").arg(expected);
    }
    let proofs = inputs.reports.join("backend-proofs.json");
    if proofs.is_file() {
        command.arg("--backend-proofs").arg(&proofs);
    }
    let output = command
        .output()
        .map_err(|error| Declined(format!("the completion certifier ({python} {}) could not run: {error}", script.display())))?;
    let problems: Vec<String> = String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter_map(|line| line.strip_prefix("  ").map(str::to_owned))
        .collect();
    let codes = problems.iter().map(|problem| problem.split(':').next().unwrap_or_default().to_owned()).collect();
    match output.status.code() {
        Some(0) => Ok(Certified::Proven),
        Some(1) => Ok(Certified::Refused { codes, problems, infrastructure: false }),
        Some(2) => Ok(Certified::Refused { codes, problems, infrastructure: true }),
        other => Err(Declined(format!("the completion certifier exited {other:?}"))),
    }
}

// --- retry-predecessor ---------------------------------------

async fn retry_predecessor(args: &RetryPredecessorArgs) -> ExitCode {
    let resolved = rev_parse(&args.repo, &args.head, "commit")
        .and_then(|head| rev_parse(&args.repo, &head.0, "tree").map(|tree| (head, tree)));
    let (head, tree) = match resolved {
        Ok(resolved) => resolved,
        Err(error) => return failed(&error),
    };
    let found = async {
        crate::support::require_r2("retry-predecessor").await?;
        let store = store()?;
        let context = RepositoryContext::rusty_biscuit();
        let git = GixObjects::open(&args.repo)?;
        let (scope, _) = leg_scope(&context, &args.repo, &git, &head, args.branch.as_deref()).await?;
        let cell = CellKey { package: args.package.clone(), environment: args.environment.clone(), gate: args.gate.clone() };
        let Some(predecessor) = recording::recorded_retry_predecessor(&store, &context, &scope, &cell, &head, &tree).await? else {
            return Ok(None);
        };
        // Named only when the leg's publication can carry it; otherwise
        // the leg runs unlinked rather than as an unrecordable retry.
        match recording::recorded_retry_chain(&store, &context, &scope, &cell, &head, &tree, &predecessor, None).await {
            Ok(_) => Ok(Some(predecessor)),
            Err(error) => {
                let _ = writeln!(
                    std::io::stderr(),
                    "retry-predecessor: naming no predecessor: observation {} cannot be carried by a retry ({error}), so the leg is recorded without a retry link",
                    short(&predecessor)
                );
                Ok(None)
            }
        }
    }
    .await;
    match found {
        Ok(predecessor) => {
            println!("{}", predecessor.unwrap_or_default());
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!();
            failed(&error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use evidence_client::contracts::Isolation;
    use evidence_client::recording::capture::{BeginRequest, HostFacts, HostPlatform};

    struct Linux;

    impl HostFacts for Linux {
        fn platform(&self) -> Result<HostPlatform, EvidenceError> {
            HostPlatform::new("linux", false, "amd64")
        }
    }

    /// A before session of a Linux rig leg whose plan attaches the
    /// registry's two `test-audit-*` suites to the cell.
    fn session(temp: &Path) -> (Session, CellKey) {
        let (head, tree) = ("a".repeat(40), "b".repeat(40));
        let cell = CellKey { package: "alpha".into(), environment: "ubuntu-latest".into(), gate: "L1".into() };
        let plan = serde_json::json!({
            "schema_version": 8, "head": head,
            "cells": [{"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true, "companions": [
                {"name": "test-audit-typecheck", "environment": "ubuntu-latest", "recipe": "pnpm --dir tools/test-audit typecheck",
                 "counts": null, "counts_reason": "typecheck gate reports no test counts"},
                {"name": "test-audit-vitest", "environment": "ubuntu-latest", "recipe": "pnpm --dir tools/test-audit test",
                 "counts": "vitest", "counts_args": "--reporter=json --outputFile={out}"},
            ]}],
        });
        std::fs::create_dir_all(temp.join("checkout")).expect("checkout");
        let request = BeginRequest {
            plan: plan.to_string().into_bytes(),
            cells: vec![cell.clone()],
            native_environment: None,
            mode: ExecutionMode::Archive,
            checkout: temp.join("checkout"),
            isolation: Isolation::DisposableCheckout,
            predecessors: Vec::new(),
            filters: Default::default(),
            features: None,
            outputs: vec!["target".into()],
            staging: temp.join("capture"),
        };
        let inspector = UnchangedCheckout { head: ObjectId(head), tree: ObjectId(tree) };
        (capture::begin(&request, &inspector, &Linux).expect("begun"), cell)
    }

    #[test]
    fn a_rig_leg_carries_the_companion_results_its_remote_staged() {
        let temp = tempfile::tempdir().expect("temp");
        let (before, cell) = session(temp.path());
        let (reports, run_root) = (temp.path().join("reports"), temp.path().join("run"));
        std::fs::create_dir_all(reports.join(RIG_COMPANIONS_DIRECTORY)).expect("reports");
        std::fs::create_dir_all(&run_root).expect("run root");

        assert!(rig_companions(&before, &cell, &reports, &run_root).is_empty(), "nothing staged, nothing carried");

        let staged = reports.join(RIG_COMPANIONS_DIRECTORY).join("alpha-L1.json");
        std::fs::write(&staged, "not json").expect("garbage");
        assert!(rig_companions(&before, &cell, &reports, &run_root).is_empty(), "unusable results are dropped");

        let results = serde_json::json!({
            "test-audit-typecheck": {"outcome": "success", "duration_s": 4.2, "reason": "typecheck gate reports no test counts"},
            "test-audit-vitest": {"outcome": "failure", "duration_s": 0.0, "reason": "pnpm is not on PATH"},
        });
        std::fs::write(&staged, results.to_string()).expect("results");
        let carried = rig_companions(&before, &cell, &reports, &run_root);
        let outcomes: Vec<(&str, &str)> = carried.iter().map(|activity| (activity.name.as_str(), activity.outcome.as_str())).collect();
        assert_eq!(outcomes, [("test-audit-typecheck", "pass"), ("test-audit-vitest", "fail")]);
        for activity in &carried {
            assert_eq!(activity.reports.len(), 1);
            assert!(run_root.join(&activity.reports[0]).is_file(), "the cited record is in the run root: {:?}", activity.reports);
        }
    }
}
