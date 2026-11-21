//! `verify`, `inputs`, `scope-record`, `scope-verify`, and `inspect`: the
//! read-side commands. Their protocol is in `evidence-client/docs/cli.md`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use evidence_client::canonical::canonical;
use evidence_client::git_inputs::{GitObjects, GixObjects, ObjectId};
use evidence_client::inspection::{self, PendingRun, Run};
use evidence_client::keys::branch_digest;
use evidence_client::qualification::{
    AdvisoryBinding, DecisionBinding, InboxReader, InboxRound, Plan, PlanGeneration, SourceOutage, SourceState,
    VerificationRequest, VerificationResult, advisory_document, decision_document, evaluate_sources,
    input_descriptors, rejections_file_text,
};
use evidence_client::scope::{self, EVENTS, ScopeVerification};
use evidence_client::{CellKey, EvidenceError, Forge, RepositoryContext, Scope};
use renderable::tree::{ColumnAlign, RenderNode};

use crate::forge::GitHubForge;
use crate::support::{OutputArgs, Rendered, authority, configured_store, env, heading, paragraph, parse, read, require_r2, row, run, store, strong};

/// `scope-verify`'s exit when no receipt is reusable.
const EXIT_SCOPE_MISS: u8 = 3;

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Decide every planned cell against stored evidence (decision JSON).
    Verify(VerifyArgs),
    /// Print each planned cell's input keys at a head.
    Inputs(InputsArgs),
    /// Write a scope receipt for a reviewed plan (bytes as `local_evidence.py scope-record`).
    ScopeRecord(ScopeRecordArgs),
    /// Reuse a scope receipt or report the miss (exit 3).
    ScopeVerify(ScopeVerifyArgs),
    /// List local retained, pending, and unpublished runs.
    Inspect(InspectArgs),
}

#[derive(Args, Debug)]
pub struct VerifyArgs {
    /// The resolved plan.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// The comparison base (recorded in the decision; all zeros for none).
    #[arg(long)]
    base: String,
    /// The head every cell is decided at.
    #[arg(long)]
    head: String,
    /// Accepted for `local_evidence.py verify --cells` callers; always on.
    #[arg(long)]
    cells: bool,
    /// Also write the coded rejection reasons here, as the Python did.
    #[arg(long, value_name = "FILE")]
    rejections: Option<PathBuf>,
    /// The repository whose object database holds the head.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    /// Also read this same-repository pull request's evidence, verified
    /// with GitHub.
    #[arg(long, value_name = "N", conflicts_with = "branch")]
    pull_request: Option<u64>,
    /// Also read this branch's evidence (`refs/heads/<name>`).
    #[arg(long, value_name = "REF")]
    branch: Option<String>,
    /// Compare staged main evidence during a paused cutover, without inbox reuse.
    #[arg(long, conflicts_with_all = ["pull_request", "branch"])]
    migration_comparison: bool,
    /// Also write the `ci-evidence-advisory` document of the same
    /// evaluation here (a version-9 plan only). Failing to write it is a
    /// warning; the decision and exit status do not change.
    #[arg(long, value_name = "FILE", conflicts_with = "migration_comparison")]
    advisory: Option<PathBuf>,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct InputsArgs {
    /// The resolved plan.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// The head the keys are computed at.
    #[arg(long)]
    head: String,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    /// A plan cell, `package/environment/gate`; repeatable. Default: every
    /// cell, in plan order.
    #[arg(long = "cell", value_name = "CELL")]
    cells: Vec<String>,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct ScopeRecordArgs {
    /// The resolved plan.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// The legacy scope projection.
    #[arg(long, value_name = "FILE")]
    scope: PathBuf,
    #[arg(long)]
    base: String,
    #[arg(long)]
    head: String,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct ScopeVerifyArgs {
    #[arg(long)]
    base: String,
    #[arg(long)]
    head: String,
    /// Where a hit writes the carried plan.
    #[arg(long, value_name = "FILE")]
    plan_out: PathBuf,
    /// Where a hit writes the carried scope projection.
    #[arg(long, value_name = "FILE")]
    scope_out: PathBuf,
    /// Where a miss writes its coded reason.
    #[arg(long, value_name = "FILE")]
    reason_out: Option<PathBuf>,
    /// The GitHub event this run is for; a receipt planned for another misses.
    #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(EVENTS))]
    event: Option<String>,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct InspectArgs {
    /// Show only the N most recent runs (0 or less: all).
    #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
    limit: i64,
    /// Print `evidence_index.py --json`'s document, plus `pending`.
    #[arg(long)]
    json: bool,
    /// The clone whose Git history names the commits.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::Verify(args) => run(&args.output, verify(args)),
        Command::Inputs(args) => run(&args.output, inputs(args)),
        Command::ScopeRecord(args) => scope_record(args),
        Command::ScopeVerify(args) => scope_verify(args),
        Command::Inspect(args) => inspect(args),
    }
}

fn commit_id(text: &str, what: &str) -> Result<ObjectId, EvidenceError> {
    let id = ObjectId(text.to_owned());
    if id.to_raw().is_none() {
        return Err(EvidenceError::InvalidInput(format!("--{what} {text:?} is not a 40-digit lowercase commit ID")));
    }
    Ok(id)
}

async fn head_tree(git: &GixObjects, head: &ObjectId) -> Result<ObjectId, EvidenceError> {
    git.commit_tree(head)
        .await?
        .ok_or_else(|| EvidenceError::InvalidInput(format!("the head {} is not a commit in this repository", head.0)))
}

async fn verify(args: &VerifyArgs) -> Result<(Rendered, u8), EvidenceError> {
    let context = RepositoryContext::rusty_biscuit();
    let plan_bytes = read(&args.plan)?;
    let base = commit_id(&args.base, "base")?;
    let base = base.0.bytes().any(|byte| byte != b'0').then_some(base);
    let head = commit_id(&args.head, "head")?;
    let scope = match (&args.pull_request, &args.branch) {
        (Some(0), _) => return Err(EvidenceError::InvalidInput("--pull-request must be a positive number".to_owned())),
        (Some(number), _) => Scope::PullRequest(*number),
        (None, Some(reference)) => match reference.strip_prefix("refs/heads/").filter(|name| !name.is_empty()) {
            Some(name) => Scope::Branch { digest: branch_digest(context.repository_id, name) },
            None => {
                return Err(EvidenceError::InvalidInput(format!("--branch {reference:?} is not a refs/heads/<name> ref")));
            }
        },
        (None, None) => Scope::Main,
    };
    let plan = Plan::from_bytes(&plan_bytes, &args.plan.display().to_string())?;
    if args.advisory.is_some() && plan.generation() != PlanGeneration::V9 {
        return Err(EvidenceError::InvalidInput(format!(
            "{}: --advisory needs a version 9 plan, which states its reporting requirements; this is version {}",
            args.plan.display(),
            plan.generation().number()
        )));
    }
    let request = VerificationRequest::every_cell(context.clone(), scope, head.clone(), plan)?;
    let git = GixObjects::open(&args.repo)?;
    let tree = head_tree(&git, &head).await?;

    let result = if args.migration_comparison {
        use evidence_client::migration::{Authority, AuthoritySource};
        let reading = authority().await?;
        if reading.authority != Authority::Paused
            || !matches!(reading.source, AuthoritySource::CanonicalMain(_))
            || reading.commit.as_ref() != Some(&head)
        {
            return Err(EvidenceError::InvalidInput(
                "migration comparison requires live paused authority at the requested main head".to_owned(),
            ));
        }
        let storage = store()?;
        let forge = GitHubForge::from_env(&context.full_name, env)?;
        evaluate_sources(&context, &git, &forge, Some(&storage), &request, None).await?
    } else {
        require_r2("verify").await?;
        verify_authoritative(args, &context, &git, &head, &request).await?
    };
    if let Some(path) = &args.rejections {
        std::fs::write(path, rejections_file_text(&result))
            .map_err(|error| EvidenceError::InvalidInput(format!("{}: {error}", path.display())))?;
    }
    let plan_text = String::from_utf8_lossy(&plan_bytes);
    let plan_sha256 = evidence_client::canonical::identity(&plan_text);
    if let Some(path) = &args.advisory {
        let binding = AdvisoryBinding { plan_sha256: plan_sha256.clone(), head: head.clone() };
        let written = advisory_document(&result, request.plan(), binding).and_then(|document| {
            std::fs::write(path, format!("{}\n", canonical(&document)))
                .map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display())))
        });
        if let Err(error) = written {
            let _ = writeln!(std::io::stderr(), "warning: advisory-unavailable: {error}");
        }
    }
    let binding = DecisionBinding { plan_sha256, base, tree };
    let document = decision_document(&context, &request, &result, &binding);
    Ok((Rendered { data: parse(&canonical(&document))?, prose: decision_prose(&result) }, 0))
}

async fn verify_authoritative(
    args: &VerifyArgs, context: &RepositoryContext, git: &GixObjects, head: &ObjectId,
    request: &VerificationRequest,
) -> Result<evidence_client::qualification::VerificationResult, EvidenceError> {
    let runtime_forge = GitHubForge::for_inbox(&context.full_name, env);
    let forge = GitHubForge::from_env(&context.full_name, env)?;
    if let Some(number) = args.pull_request {
        verify_pull_request(&forge, context, number, head).await?;
    }
    let (discovery, unavailable);
    let (reader, scope_forge): (&dyn InboxReader, &dyn Forge) = match &runtime_forge {
        Ok(runtime_forge) => {
            discovery = evidence_client::github::Discovery {
                forge: runtime_forge, git, repository_id: context.repository_id,
            };
            (&discovery, runtime_forge)
        }
        Err(error) => {
            unavailable = UnavailableInbox(format!("inbox-unavailable: {error}"));
            (&unavailable, &forge)
        }
    };
    let configured = configured_store();
    let storage = configured.as_ref().ok().and_then(Option::as_ref)
        .map(|store| store as &dyn evidence_client::ObjectStore);
    let mut result = evaluate_sources(context, git, scope_forge, storage, request, Some(reader)).await?;
    if let Err(error) = configured {
        result.rejections.push(format!("durable-evidence-unavailable: {error}"));
        result.availability.durable = SourceState::Unavailable(SourceOutage::ReadFailed);
    }
    Ok(result)
}

struct UnavailableInbox(String);

#[async_trait::async_trait]
impl InboxReader for UnavailableInbox {
    async fn discover(&self, _: &mut evidence_client::provenance::DiscoveryBudget) -> InboxRound {
        InboxRound {
            diagnostics: vec![self.0.clone()],
            unavailable: Some(SourceOutage::NotConfigured),
            ..InboxRound::default()
        }
    }
}

/// A pull request scope is read only for a same-repository pull request
/// whose head on GitHub is the head being decided.
async fn verify_pull_request(
    forge: &dyn Forge,
    context: &RepositoryContext,
    number: u64,
    head: &ObjectId,
) -> Result<(), EvidenceError> {
    let facts = forge
        .pull_request(number)
        .await?
        .ok_or_else(|| EvidenceError::InvalidInput(format!("pull request {number} is unknown to GitHub")))?;
    if facts.head_repository_id != context.repository_id {
        return Err(EvidenceError::InvalidInput(format!(
            "pull request {number} comes from repository {}; evidence is read only for same-repository pull requests",
            facts.head_repository_id
        )));
    }
    if &facts.head_sha != head {
        return Err(EvidenceError::InvalidInput(format!(
            "pull request {number}'s head is {}, not {}",
            facts.head_sha.0, head.0
        )));
    }
    Ok(())
}

fn decision_prose(result: &VerificationResult) -> Vec<RenderNode> {
    let accepted = result.accepted().count();
    let mut prose = vec![heading(format!("{accepted} of {} cells accepted", result.decisions.len()))];
    if !result.decisions.is_empty() {
        let mut rows = vec![row(&["Cell", "State", "Why"])];
        rows.extend(result.decisions.iter().map(|decision| {
            let cell = format!("{}/{}/{}", decision.cell.package, decision.cell.environment, decision.cell.gate);
            let why = decision.blocker.as_deref().or(decision.reasons.first().map(String::as_str)).unwrap_or("");
            row(&[&cell, decision.state.as_str(), why])
        }));
        prose.push(RenderNode::table(vec![ColumnAlign::Left; 3], rows));
    }
    prose
}

fn cell_key(text: &str) -> Result<CellKey, EvidenceError> {
    match text.split('/').collect::<Vec<_>>().as_slice() {
        [package, environment, gate] if !package.is_empty() && !environment.is_empty() && !gate.is_empty() => {
            Ok(CellKey { package: (*package).to_owned(), environment: (*environment).to_owned(), gate: (*gate).to_owned() })
        }
        _ => Err(EvidenceError::InvalidInput(format!("--cell {text:?} is not package/environment/gate"))),
    }
}

async fn inputs(args: &InputsArgs) -> Result<(Rendered, u8), EvidenceError> {
    let head = commit_id(&args.head, "head")?;
    let source = args.plan.display().to_string();
    let plan = Plan::from_bytes(&read(&args.plan)?, &source)?;
    let wanted = args.cells.iter().map(|text| cell_key(text)).collect::<Result<Vec<_>, _>>()?;
    let planned: Vec<_> = if wanted.is_empty() {
        plan.cells().iter().collect()
    } else {
        wanted
            .iter()
            .map(|cell| {
                plan.cell(cell).ok_or_else(|| {
                    EvidenceError::InvalidInput(format!(
                        "{source}: {}/{}/{} is not a cell of the plan",
                        cell.package, cell.environment, cell.gate
                    ))
                })
            })
            .collect::<Result<_, _>>()?
    };
    let git = GixObjects::open(&args.repo)?;
    let tree = head_tree(&git, &head).await?;
    let mut cells = Vec::new();
    let mut rows = vec![row(&["Cell", "Input keys"])];
    for planned in planned {
        let descriptors = input_descriptors(&git, &plan, planned, &head, &tree).await?;
        let keys = descriptors
            .iter()
            .map(|descriptor| descriptor.segments().map(|segments| segments.join("/")))
            .collect::<Result<Vec<_>, _>>()?;
        let cell = &planned.cell;
        rows.push(row(&[&format!("{}/{}/{}", cell.package, cell.environment, cell.gate), &keys.join(", ")]));
        cells.push(serde_json::json!({
            "package": cell.package, "environment": cell.environment, "gate": cell.gate, "inputs": keys,
        }));
    }
    let data = serde_json::json!({"head": head.0, "tree": tree.0, "cells": cells});
    let prose = vec![
        paragraph(vec![strong("Head "), RenderNode::text(format!("{} (tree {})", head.0, tree.0))]),
        RenderNode::table(vec![ColumnAlign::Left; 2], rows),
    ];
    Ok((Rendered { data, prose }, 0))
}

fn block_on<T>(work: impl Future<Output = T>) -> Result<T, EvidenceError> {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .map(|runtime| runtime.block_on(work))
        .map_err(|error| EvidenceError::Unavailable(format!("the async runtime: {error}")))
}

fn refuse(error: &EvidenceError) -> ExitCode {
    let _ = writeln!(std::io::stderr(), "error: {error}");
    ExitCode::from(error.exit_code() as u8)
}

fn write_file(path: &Path, text: &str) -> Result<(), EvidenceError> {
    std::fs::write(path, text).map_err(|error| EvidenceError::InvalidInput(format!("{}: {error}", path.display())))
}

fn scope_record(args: &ScopeRecordArgs) -> ExitCode {
    let work = async {
        let plan = read(&args.plan)?;
        let projection = read(&args.scope)?;
        let git = GixObjects::open(&args.repo)?;
        scope::record_scope(
            &git,
            &git,
            &plan,
            &args.plan.display().to_string(),
            &projection,
            &args.scope.display().to_string(),
            &args.base,
            &args.head,
        )
        .await
    };
    match block_on(work).and_then(|result| result) {
        Ok(receipt) => {
            let mut stdout = std::io::stdout().lock();
            match writeln!(stdout, "{receipt}").and_then(|()| stdout.flush()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => refuse(&EvidenceError::Unavailable(format!("writing the output: {error}"))),
            }
        }
        Err(error) => refuse(&error),
    }
}

fn scope_verify(args: &ScopeVerifyArgs) -> ExitCode {
    let work = async {
        match GixObjects::open(&args.repo) {
            Ok(git) => scope::verify_scope(&git, &git, &args.base, &args.head, args.event.as_deref()).await,
            // The Python's `git rev-parse` failed the same way outside a repository.
            Err(_) => ScopeVerification::Miss("scope-missing: the base/head pair does not resolve in this repository".to_owned()),
        }
    };
    let verification = match block_on(work) {
        Ok(verification) => verification,
        Err(error) => return refuse(&error),
    };
    // The workflow replays the dispatch view only; a historical generation
    // misses and the planner resolves the plan afresh.
    match scope::current_scope(verification, scope::PlanNeed::Dispatch) {
        scope::CurrentScope::Replay(receipt) => {
            match write_file(&args.plan_out, &receipt.plan_text()).and_then(|()| write_file(&args.scope_out, &receipt.scope_text())) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => refuse(&error),
            }
        }
        scope::CurrentScope::Recalculate { reason, .. } | scope::CurrentScope::Miss(reason) => {
            if let Some(path) = &args.reason_out
                && let Err(error) = write_file(path, &format!("{reason}\n"))
            {
                return refuse(&error);
            }
            let _ = writeln!(std::io::stderr(), "scope-verify: {reason}");
            ExitCode::from(EXIT_SCOPE_MISS)
        }
    }
}

fn inspect(args: &InspectArgs) -> ExitCode {
    let home = std::env::home_dir();
    let Some(root) = inspection::evidence_root(env, home.as_deref()) else {
        return refuse(&EvidenceError::InvalidInput(
            "BISCUIT_CI_EVIDENCE_DIR is unset and there is no home directory for its default".to_owned(),
        ));
    };
    let history = GixObjects::open(&args.repo).ok();
    let mut runs = inspection::collect(&root, history.as_ref().map(|git| git as &dyn inspection::CommitHistory));
    if let Ok(limit) = usize::try_from(args.limit)
        && limit > 0
    {
        runs.truncate(limit);
    }
    let pending = inspection::pending(&root, &RepositoryContext::rusty_biscuit());
    let document = inspection::listing_json(&root, &runs, &pending);
    if args.json {
        let mut stdout = std::io::stdout().lock();
        return match writeln!(stdout, "{}", inspection::indented_text(&document)).and_then(|()| stdout.flush()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => refuse(&EvidenceError::Unavailable(format!("writing the output: {error}"))),
        };
    }
    run(&args.output, async move {
        let data = parse(&canonical(&document))?;
        Ok((Rendered { data, prose: inspection_prose(&root, &runs, &pending) }, 0))
    })
}

fn inspection_prose(root: &Path, runs: &[Run], pending: &Result<Vec<PendingRun>, EvidenceError>) -> Vec<RenderNode> {
    let mut prose = vec![paragraph(vec![strong("Evidence root: "), RenderNode::text(root.display().to_string())])];
    if runs.is_empty() {
        prose.push(paragraph(vec![RenderNode::text("No evidence recorded.")]));
    } else {
        let mut rows = vec![row(&["Recorded (UTC)", "Commit", "Branch", "Env", "Cells", "Result", "Time", "Subject"])];
        rows.extend(runs.iter().map(|run| {
            let commit: String = run.sha.chars().take(10).collect();
            let environments: Vec<&str> = run.environments.iter().map(|environment| environment.environment.as_str()).collect();
            let environments = if environments.is_empty() { "-".to_owned() } else { environments.join(",") };
            row(&[
                &inspection::format_recorded(run.recorded),
                &commit,
                run.branch.as_deref().unwrap_or("?"),
                &environments,
                &run.cells.to_string(),
                run.result.as_str(),
                &inspection::format_duration(run.duration_s),
                run.subject.as_deref().unwrap_or("(commit not in this clone)"),
            ])
        }));
        prose.push(RenderNode::table(vec![ColumnAlign::Left; 8], rows));
    }
    match pending {
        Ok(pending) if pending.is_empty() => {}
        Ok(pending) => {
            prose.push(heading("Pending upload".to_owned()));
            let mut rows = vec![row(&["Bundle", "Scope", "Ref", "Head", "Acknowledged"])];
            rows.extend(pending.iter().map(|run| {
                let acknowledged = run.targets.iter().filter(|target| target.acknowledged).count();
                row(&[
                    &run.bundle[..12.min(run.bundle.len())],
                    &run.scope,
                    &run.reference,
                    &run.head.0[..10.min(run.head.0.len())],
                    &format!("{acknowledged} of {}", run.targets.len()),
                ])
            }));
            prose.push(RenderNode::table(vec![ColumnAlign::Left; 5], rows));
        }
        Err(error) => prose.push(paragraph(vec![strong("Pending uploads unreadable: "), RenderNode::text(error.to_string())])),
    }
    prose
}
