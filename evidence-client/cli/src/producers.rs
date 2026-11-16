//! `record-cells`, `publish-receipt`, `retry-predecessor`, and
//! `retry-upload`: the host and rig producer commands. Their protocol is in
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
use std::sync::Arc;

use clap::{Args, Subcommand, ValueEnum};
use evidence_client::canonical::{Json, Object, canonical, load_strict};
use evidence_client::contracts::{
    AdapterOptions, COLLECTION_SCHEMA_VERSION, COMPLETIONS, ENVIRONMENTS, HostReportReader, MEMBER_LIMIT,
    adapt_receipt_with, validate_collection,
};
use evidence_client::git_inputs::{GitObjects, GixObjects, ObjectId};
use evidence_client::hosted::with_identity;
use evidence_client::keys::branch_digest;
use evidence_client::migration::{Authority, not_authoritative};
use evidence_client::pending::{self, BundleStatus, PendingStore, SourceContext, TargetState};
use evidence_client::qualification::{PLAN_SIZE_LIMIT, Plan};
use evidence_client::recording::staged::{self, CROSS_CHECK_HOSTS, ReceiptContext, ReceiptHost, RigRun};
use evidence_client::recording::{self, NativeFiles, RecordingRequest, TestOutcome};
use evidence_client::{CellKey, EvidenceClient, EvidenceError, RepositoryContext, Scope};

use crate::actions::GitHubActions;
use crate::support::{NoForge, authority, client, env, refuse_read_only, store};

const EXIT_NOTHING_RECORDED: u8 = 3;
const EXIT_RETAINED_LOCALLY: u8 = 4;

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Stage a finished run as a pending bundle.
    RecordCells(RecordCellsArgs),
    /// Record and publish a hook or rig run (exit 0 published, 3 nothing recorded, 4 retained locally).
    PublishReceipt(PublishReceiptArgs),
    /// Print the observation a retry of a cell supersedes, or an empty line.
    RetryPredecessor(RetryPredecessorArgs),
    /// Replay every pending bundle.
    RetryUpload(RetryUploadArgs),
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
    #[arg(long, default_value = "")]
    tested_tree: String,
    #[arg(long)]
    remote_dirty: bool,
    #[arg(long, default_value = "", allow_hyphen_values = true)]
    run_filters: String,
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
    #[arg(long, default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct RetryUploadArgs {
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
        Command::RetryPredecessor(args) => runtime.block_on(retry_predecessor(args)),
        Command::RetryUpload(args) => runtime.block_on(retry_upload(args)),
    }
}

fn failed(error: &EvidenceError) -> ExitCode {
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

/// `platform.system()` and `f"{system} {release}"`, as the Python hosts
/// described themselves. Windows reports no release here.
pub(crate) fn host_description() -> (String, String) {
    let system = match std::env::consts::OS {
        "macos" => "Darwin",
        "linux" => "Linux",
        "windows" => "Windows",
        other => other,
    }
    .to_owned();
    let release = if cfg!(windows) {
        None
    } else {
        std::process::Command::new("uname")
            .arg("-r")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    };
    let kernel = match release {
        Some(release) if !release.is_empty() => format!("{system} {release}"),
        _ => system.clone(),
    };
    (system, kernel)
}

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

fn pending_store(context: &RepositoryContext) -> Result<PendingStore, EvidenceError> {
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
            let mut document = Object::new();
            document.insert("bundle", Json::string(recorded.bundle.id())).insert("test", test);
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
    let branch = match &args.branch {
        Some(branch) => match branch.strip_prefix("refs/heads/") {
            Some(name) if !name.is_empty() => Some((branch.clone(), name.to_owned())),
            _ => return Err(invalid(format!("--branch {branch} is not a full refs/heads/<name> ref"))),
        },
        None => None,
    };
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

    let (scope, reference) = match (&branch, args.pull_request) {
        (Some((reference, name)), _) => {
            (Scope::Branch { digest: branch_digest(context.repository_id, name) }, reference.clone())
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
            (Scope::PullRequest(number), format!("refs/heads/{}", facts.head_ref))
        }
        (None, None) => unreachable!("clap requires --pull-request or --branch"),
    };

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
    let reader = HostReportReader::new(home().unwrap_or_default());
    let adapted = adapt_receipt_with(&receipt, &reader, &options).map_err(|problems| {
        let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
        invalid(format!("the receipt: {}", joined.join("; ")))
    })?;
    let request = RecordingRequest {
        context: context.clone(),
        scope,
        source: SourceContext { repository_id: context.repository_id, reference, head, tree },
        plan,
        collection: adapted.canonical.into_bytes(),
        run_root: report_dir,
    };
    recording::record(&request, &git, &NativeFiles, &pending_store(&context)?).await
}

// --- publish-receipt ---------------------------------------------------------

async fn publish_hook(args: &PublishReceiptArgs) -> ExitCode {
    let (Some(receipt), Some(_plan)) = (&args.receipt, &args.plan) else {
        return failed(&invalid("--kind hook needs --receipt and --plan"));
    };
    if args.retry_of.is_some() {
        return failed(&invalid("--retry-of names one cell's predecessor; a hook receipt retries nothing"));
    }
    let bundle_id = match bundle_of(receipt) {
        Ok(id) => id,
        Err(error) => return failed(&error),
    };
    let head = match rev_parse(&args.repo, &args.head, "commit") {
        Ok(head) => head,
        Err(error) => return failed(&error),
    };
    if let Err(error) = refuse_read_only("publish-receipt") {
        return failed(&error);
    }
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
        append_once(&args.repo, &bundle).await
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
            let _ = writeln!(std::io::stderr(), "publish-receipt: local only - {error}");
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

/// One append of `bundle`; `Err` with the reason when any target stays
/// pending.
async fn append_once(repo: &Path, bundle: &pending::PendingBundle) -> Result<(), String> {
    let client = client(repo, Arc::new(NoForge)).map_err(|error| error.to_string())?;
    match client.append(bundle).await {
        Ok(result) if result.status == BundleStatus::Published => Ok(()),
        Ok(result) if result.status == BundleStatus::Busy => Err("another replay holds the bundle".to_owned()),
        Ok(result) => Err(result
            .targets
            .iter()
            .find_map(|target| match &target.state {
                TargetState::Failed(error) => Some(error.to_string()),
                _ => None,
            })
            .unwrap_or_else(|| "a target was not acknowledged".to_owned())),
        Err(error) => Err(error.to_string()),
    }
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
    if let Some(retry) = &args.retry_of
        && !(retry.len() == 64 && retry.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
    {
        return failed(&invalid(format!("--retry-of {retry} is not an observation ID")));
    }
    if let Err(error) = refuse_read_only("publish-receipt") {
        return failed(&error);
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
                "cross-check: recorded {label} {environment} observation for {} locally; it could not be pushed ({reason})",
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

/// `observation_notes.publish_rig_cell`. The outer `Ok` is the recorded
/// outcome: published (`Ok`) or retained locally (`Err` with the reason).
async fn rig(args: &PublishReceiptArgs, inputs: &RigInputs<'_>) -> Result<Published, Rig> {
    let environment = args.environment.as_str();
    let package = inputs.package;
    let gate = "L1";
    let context = RepositoryContext::rusty_biscuit();
    if !CROSS_CHECK_HOSTS.iter().any(|(name, _, _)| *name == environment) {
        return Err(Declined(format!(
            "{environment} is not a rig environment; a WSL2 result is never filed as native Windows, nor the reverse"
        ))
        .into());
    }
    let head = rev_parse(&args.repo, &args.head, "commit").map_err(Declined::from)?;
    let tree = rev_parse(&args.repo, &head.0, "tree").map_err(Declined::from)?;
    let base = rev_parse(&args.repo, inputs.base, "commit").map_err(Declined::from)?;
    if let Some(refusal) = staged::cross_check_rejection(&args.tested_tree, &tree.0, args.remote_dirty, &args.run_filters) {
        return Err(Declined(refusal).into());
    }
    let (plan_value, plan) = plan_of(inputs.plan).map_err(|error| Declined(format!("the resolved plan is invalid: {error}")))?;
    let cell = CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() };
    let Some(planned) = plan.cell(&cell) else {
        return Err(Declined(format!(
            "the resolved plan has no {package}/{environment}/{gate} cell for this head, so the run proves nothing the plan asked for"
        ))
        .into());
    };
    let git = GixObjects::open(&args.repo).map_err(Declined::from)?;
    let main = rev_parse(&args.repo, "refs/remotes/origin/main", "commit").map_err(|_| {
        Declined("origin/main does not resolve, so the head cannot be verified as main's history".to_owned())
    })?;
    if git.is_ancestor(&head, &main).await.map_err(Declined::from)? != Some(true) {
        return Err(Declined(format!(
            "{} is not a verified ancestor of origin/main; a rig records main evidence only for main's history",
            &head.0[..9]
        ))
        .into());
    }
    let report_source = inputs.reports.join(gate).join(format!("{package}.xml"));
    if !report_source.is_file() {
        return Err(Declined("the remote run produced no JUnit report".to_owned()).into());
    }

    let reading = authority().await.map_err(Rig::Refused)?;
    if reading.authority == Authority::Notes {
        return Err(Rig::Refused(not_authoritative(&reading, "publish-receipt")));
    }

    let evidence_dir = absolute_dir(&inputs.evidence_dir.display().to_string(), "--evidence-dir").map_err(Declined::from)?;
    let retained = evidence_dir.join(&head.0).join(environment).join(format!("{package}-{gate}-{}", inputs.run_id));
    // A run ID names one run: replacing its directory never touches the
    // documents another run's digests depend on.
    let _ = std::fs::remove_dir_all(&retained);
    let staged = async {
        std::fs::create_dir_all(&retained).map_err(|error| Declined(format!("{}: {error}", retained.display())))?;
        stage_rig(args, inputs, &RigStage { plan_value: &plan_value, plan: &plan, planned, git: &git, head: &head, base: &base, tree: &tree, retained: &retained }).await
    }
    .await;
    let (collection, outcome) = match staged {
        Ok(staged) => staged,
        Err(declined) => {
            let _ = std::fs::remove_dir_all(&retained);
            return Err(declined.into());
        }
    };
    let request = RecordingRequest {
        context: context.clone(),
        scope: Scope::Main,
        source: SourceContext { repository_id: context.repository_id, reference: "refs/heads/main".to_owned(), head: head.clone(), tree },
        plan,
        collection,
        run_root: retained.clone(),
    };
    let recorded = match pending_store(&context) {
        Ok(pending) => recording::record(&request, &git, &NativeFiles, &pending).await,
        Err(error) => Err(error),
    };
    let recorded = match recorded {
        Ok(recorded) => recorded,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&retained);
            return Err(Declined::from(error).into());
        }
    };
    if reading.authority == Authority::Paused {
        return Ok(Err((outcome, not_authoritative(&reading, "publish-receipt").to_string())));
    }
    Ok(match append_once(&args.repo, &recorded.bundle).await {
        Ok(()) => Ok((outcome, head)),
        Err(reason) => Err((outcome, reason)),
    })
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

/// `observation_notes.record_rig_cell` from the copy into the proof
/// directory on: the collection bytes and the cell's outcome.
async fn stage_rig(args: &PublishReceiptArgs, inputs: &RigInputs<'_>, stage: &RigStage<'_>) -> Result<(Vec<u8>, String), Declined> {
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
    let reader = HostReportReader::new(home().unwrap_or_default());
    let adapted = adapt_receipt_with(&receipt, &reader, &options).map_err(|problems| {
        Declined(problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))
    })?;
    let mut observations: Vec<Json> = adapted
        .collection
        .as_object()
        .and_then(|collection| collection.get("observations"))
        .and_then(Json::as_array)
        .unwrap_or_default()
        .to_vec();
    if let Some(retry) = &args.retry_of {
        observations = observations
            .iter()
            .map(|observation| {
                let mut body = observation.as_object().cloned().unwrap_or_default();
                body.insert("retry_of", Json::string(retry));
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
    Ok((collection_of(environment, stage.head, stage.tree, observations)?, outcome))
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

// --- retry-predecessor and retry-upload ---------------------------------------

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
        let cell = CellKey { package: args.package.clone(), environment: args.environment.clone(), gate: args.gate.clone() };
        recording::main_retry_predecessor(&store, &RepositoryContext::rusty_biscuit(), &cell, &head, &tree).await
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

async fn retry_upload(args: &RetryUploadArgs) -> ExitCode {
    let replayed = async {
        refuse_read_only("retry-upload")?;
        crate::support::require_r2("retry-upload").await?;
        let context = RepositoryContext::rusty_biscuit();
        let client: EvidenceClient = client(&args.repo, Arc::new(NoForge))?;
        pending::replay_all(&client, &pending_store(&context)?).await
    }
    .await;
    let results = match replayed {
        Ok(results) => results,
        Err(error) => return failed(&error),
    };
    let mut lists: [Vec<Json>; 4] = Default::default();
    for (id, result) in results {
        match result {
            Ok(result) if result.status == BundleStatus::Published => lists[0].push(Json::string(&id)),
            Ok(result) if result.status == BundleStatus::Busy => lists[2].push(Json::string(&id)),
            Ok(result) => {
                let reason = result.targets.iter().find_map(|target| match &target.state {
                    TargetState::Failed(error) => Some(error.to_string()),
                    _ => None,
                });
                let _ = writeln!(std::io::stderr(), "retry-upload: {id} stays pending: {}", reason.unwrap_or_default());
                lists[1].push(Json::string(&id));
            }
            Err(error) => {
                let _ = writeln!(std::io::stderr(), "retry-upload: {id} could not be replayed: {error}");
                let mut failure = Object::new();
                failure.insert("bundle", Json::string(&id)).insert("error", Json::string(&error.to_string()));
                lists[3].push(Json::Object(failure));
            }
        }
    }
    let settled = lists[1].is_empty() && lists[2].is_empty() && lists[3].is_empty();
    let [published, retained, busy, failures] = lists;
    let mut document = Object::new();
    document
        .insert("published", Json::Array(published))
        .insert("retained", Json::Array(retained))
        .insert("busy", Json::Array(busy))
        .insert("failed", Json::Array(failures));
    println!("{}", canonical(&Json::Object(document)));
    if settled { ExitCode::SUCCESS } else { ExitCode::from(EXIT_RETAINED_LOCALLY) }
}
