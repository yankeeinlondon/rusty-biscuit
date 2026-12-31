//! `release ready`, `release authorize`, `release record-result`,
//! `release reconcile`, `release distribution-proof`, `release comparison`,
//! and `plan put` (`plan candidates` is `plan_candidates.rs`): thin
//! wrappers over the library's release API. The document shapes and exit
//! codes are in `evidence-client/docs/release.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use clap::{Args, Subcommand, ValueEnum};
use evidence_client::contracts::Document;
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::release::comparison::{
    Comparison, ComparisonEvent, ComparisonRequest, ComparisonServices, GitFetch, TokioPause, compare,
};
use evidence_client::keys::Keys;
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::CommitPlan;
use evidence_client::plan_publication::publish_commit_plan;
use evidence_client::release::{
    DistributionProof, PreparedPublication, ProofState, PublicationRecord, ReadinessReport, RecordedState,
    Reconciliation, ReleaseCellState, ReleaseProposal, ReleaseRequest,
};
use evidence_client::storage::plans::get_commit_plan;
use evidence_client::{Clock, EvidenceError, RepositoryContext, SystemClock};
use renderable::tree::{ColumnAlign, RenderNode};

use crate::forge::GitHubForge;
use crate::support::{
    NoForge, OutputArgs, Rendered, client, env, heading, paragraph, parse, read, reasons, refuse_read_only, row, run,
    require_live_r2, store, strong,
};

const EXIT_NOT_AUTHORIZED: u8 = 1;

/// The inputs of a release decision.
#[derive(Args, Debug, Clone)]
pub struct DecisionArgs {
    /// The `release_request` document: the head and its publication
    /// inventory's candidates.
    #[arg(long, value_name = "FILE")]
    request: PathBuf,
    /// The canonical all-environment resolved plan.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// Trusted planner output for a reviewed H-to-A comparison.
    #[arg(long, value_name = "FILE")]
    accepted_plan: Option<PathBuf>,
    /// The repository whose object database holds the head.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

/// The event a comparison classifies.
#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum EventArg {
    #[value(name = "pull_request")]
    PullRequest,
    Push,
}

/// The inputs of `release comparison`.
#[derive(Args, Debug, Clone)]
pub struct ComparisonArgs {
    /// The CI event being classified.
    #[arg(long, value_enum)]
    event: EventArg,
    /// The event head: the pull request head, or the admitted `main` commit.
    #[arg(long, value_name = "SHA")]
    head: String,
    /// The pull request number; required for, and only accepted with,
    /// `--event pull_request`.
    #[arg(long, value_name = "NUMBER", value_parser = clap::value_parser!(u64).range(1..))]
    pr: Option<u64>,
    /// The candidate repository whose object database holds the commits.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Subcommand, Debug)]
pub enum ReleaseCommand {
    /// Read-only: whether a pull request or an admitted main commit is the
    /// release App's recorded draft. Exit 0 for every outcome document.
    Comparison(ComparisonArgs),
    /// Decide whether every required cell of a release request has passing
    /// main evidence on all four environments (read-only; exit 0 whether or
    /// not it is ready).
    Ready(DecisionArgs),
    /// Pin the evidence of a ready request and create its release manifests;
    /// exit 1 when publication may not proceed.
    Authorize(DecisionArgs),
    /// Append what GitHub shows of an authorized tag to its publication
    /// result; exit 1 when the tag is absent or conflicts.
    RecordResult {
        /// The tag of a prepared batch.
        #[arg(long)]
        tag: String,
        #[arg(long, value_name = "PATH", default_value = ".")]
        repo: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Record what GitHub shows of every tag of the prepared batches the
    /// request names, and classify each batch; never tags anything. Exit 1
    /// when a batch or candidate needs publication or an operator.
    Reconcile(DecisionArgs),
    /// Read the immutable provenance of a release draft.
    ProposalGet {
        #[arg(long)]
        pr: u64,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Record a release App draft using the protected writer.
    ProposalPut {
        file: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Read the selected immutable manifest that names a release tag.
    Prepared {
        #[arg(long)]
        tag: String,
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Read-only: prove a tag's Release was published under its immutable
    /// release manifest (the `r2-authorization` proof distribution reads).
    /// Exit 1 when it is not proven.
    DistributionProof {
        #[arg(long)]
        tag: String,
        #[arg(long, value_name = "PATH", default_value = ".")]
        repo: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
}

#[derive(Subcommand, Debug)]
pub enum PlanCommand {
    /// Store a resolved plan under its SHA-256 (create-only).
    Put {
        file: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Store the one list of tests of the commit it plans, with this
    /// machine's writer key. A different list for the same commit is refused.
    Publish {
        file: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Write the list of tests stored for a commit to a file.
    Fetch {
        #[arg(long, value_name = "SHA")]
        commit: String,
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Collect every shared selection for a planning context into the
    /// lookup snapshot file `ci-planner resolve --candidates` reads.
    Candidates(crate::plan_candidates::CandidatesArgs),
}

pub fn ready(args: &DecisionArgs) -> ExitCode {
    run(&args.output, async {
        let request = load_request(args)?;
        let client = client(&args.repo, Arc::new(NoForge))?;
        let report = client.release_ready(&request).await?;
        let code = if report.unavailable.is_some() { EvidenceError::Unavailable(String::new()).exit_code() } else { 0 };
        Ok((readiness_output(client.context(), &report)?, code as u8))
    })
}

pub fn release(command: &ReleaseCommand) -> ExitCode {
    match command {
        ReleaseCommand::Ready(args) => ready(args),
        ReleaseCommand::Comparison(args) => comparison(args),
        ReleaseCommand::Authorize(args) => run(&args.output, async {
            let mut request = load_request(args)?;
            let accepted = args.accepted_plan.as_deref().map(read).transpose()?;
            request.require_review(accepted.as_deref())?;
            if let Some(comparison) = accepted {
                let plan: serde_json::Value = serde_json::from_slice(&comparison)
                    .map_err(|error| EvidenceError::InvalidInput(error.to_string()))?;
                let verdict = &plan["release_comparison"]["verdict"];
                let base = verdict["base"].as_str()
                    .ok_or_else(|| EvidenceError::InvalidInput("release comparison does not name its base".into()))?;
                let verified = ::release::check(&args.repo, base, &request.main_head.0)
                    .map_err(|error| EvidenceError::InvalidInput(error.to_string()))?;
                if serde_json::to_value(verified).map_err(|error| EvidenceError::InvalidInput(error.to_string()))? != *verdict {
                    return Err(EvidenceError::Integrity("trusted guard does not reproduce the comparison verdict".into()));
                }
            }
            if !request.candidates().is_empty() {
                refuse_read_only("release authorize")?;
                require_live_r2("release authorize").await?;
            }
            let context = RepositoryContext::rusty_biscuit();
            let forge = GitHubForge::from_env(&context.full_name, env)?;
            let client = client(&args.repo, Arc::new(forge))?;
            let prepared = client.authorize_release(&request).await?;
            let proceed = prepared.is_authorized()
                || matches!(prepared.outcome, evidence_client::release::AuthorizationOutcome::NothingToRelease);
            Ok((authorization_output(client.context(), &prepared)?, if proceed { 0 } else { EXIT_NOT_AUTHORIZED }))
        }),
        ReleaseCommand::RecordResult { tag, repo, output } => run(output, async {
            refuse_read_only("release record-result")?;
            require_live_r2("release record-result").await?;
            let context = RepositoryContext::rusty_biscuit();
            let forge = GitHubForge::from_env(&context.full_name, env)?;
            let client = client(repo, Arc::new(forge))?;
            let record = client.record_publication(tag).await?;
            let recorded = matches!(record.state, RecordedState::Tagged | RecordedState::Published);
            Ok((record_output(&record)?, if recorded { 0 } else { EXIT_NOT_AUTHORIZED }))
        }),
        ReleaseCommand::Reconcile(args) => run(&args.output, async {
            let request = load_request(args)?;
            let context = RepositoryContext::rusty_biscuit();
            let forge = GitHubForge::from_env(&context.full_name, env)?;
            refuse_read_only("release reconcile")?;
            require_live_r2("release reconcile").await?;
            let client = client(&args.repo, Arc::new(forge))?;
            let reconciliation = client.reconcile_publication(&request).await?;
            let code = if reconciliation.is_consistent() { 0 } else { EXIT_NOT_AUTHORIZED };
            Ok((reconciliation_output(client.context(), &reconciliation)?, code))
        }),
        ReleaseCommand::ProposalGet { pr, output } => run(output, async {
            let context = RepositoryContext::rusty_biscuit();
            let store = store()?;
            let data = match ReleaseProposal::get(&store, &context, *pr).await? {
                Some(proposal) => parse(&evidence_client::canonical::canonical(&proposal.to_json()))?,
                None => serde_json::Value::Null,
            };
            Ok((Rendered { data, prose: vec![] }, 0))
        }),
        ReleaseCommand::ProposalPut { file, output } => run(output, async {
            refuse_read_only("release proposal-put")?;
            require_live_r2("release proposal-put").await?;
            let proposal = ReleaseProposal::load(&read(file)?)
                .map_err(|error| error.into_input_error(&file.display().to_string()))?;
            let context = RepositoryContext::rusty_biscuit();
            proposal.put(&store()?, &context).await?;
            let data = parse(&evidence_client::canonical::canonical(&proposal.to_json()))?;
            Ok((Rendered { data, prose: vec![] }, 0))
        }),
        ReleaseCommand::Prepared { tag, repo, output } => run(output, async {
            let client = client(repo, Arc::new(NoForge))?;
            let manifest = client.prepared_release(tag).await?;
            let data = match manifest {
                Some(manifest) => parse(&evidence_client::canonical::canonical(&manifest.to_json()))?,
                None => serde_json::Value::Null,
            };
            Ok((Rendered { data, prose: vec![] }, 0))
        }),
        ReleaseCommand::DistributionProof { tag, repo, output } => run(output, async {
            if tag.is_empty() {
                return Err(EvidenceError::InvalidInput("--tag must not be empty".to_owned()));
            }
            let context = RepositoryContext::rusty_biscuit();
            let forge = GitHubForge::from_env(&context.full_name, env)?;
            let client = client(repo, Arc::new(forge))?;
            let proof = client.distribution_proof(tag).await?;
            let code = if proof.state == ProofState::Proven { 0 } else { EXIT_NOT_AUTHORIZED };
            Ok((proof_output(client.context(), &proof)?, code))
        }),
    }
}

pub fn plan(command: &PlanCommand) -> ExitCode {
    let (file, output) = match command {
        PlanCommand::Put { file, output } => (file, output),
        PlanCommand::Publish { file, output } => return publish_plan(file, output),
        PlanCommand::Fetch { commit, out, output } => return fetch_plan(commit, out, output),
        PlanCommand::Candidates(args) => return crate::plan_candidates::candidates(args),
    };
    run(output, async {
        let bytes = read(file)?;
        let context = RepositoryContext::rusty_biscuit();
        let store = store()?;
        let keys = Keys::new(&context);
        let sha256 = evidence_client::storage::plans::put_plan(&store, &keys, &bytes).await?;
        let key = keys.plan(&sha256)?;
        let data = serde_json::json!({"sha256": sha256, "bytes": bytes.len(), "key": key.0});
        let prose = vec![paragraph(vec![strong("Stored plan "), RenderNode::text(format!("{} ({} bytes)", key.0, bytes.len()))])];
        Ok((Rendered { data, prose }, 0))
    })
}

fn list_output(record: &CommitPlan, action: &str, detail: String) -> Rendered {
    let data = serde_json::json!({"commit": record.head.0, "sha256": record.plan_sha256, "recorded_at": record.recorded_at});
    Rendered { data, prose: vec![paragraph(vec![strong(action), RenderNode::text(detail)])] }
}

fn publish_plan(file: &Path, output: &OutputArgs) -> ExitCode {
    run(output, async {
        let bytes = read(file)?;
        crate::support::refuse_paused("plan publish").await?;
        let today = PolicyDate::parse(&crate::support::today()).expect("today is a date");
        let now = SystemClock.now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
        let keys = Keys::new(&RepositoryContext::rusty_biscuit());
        let record = publish_commit_plan(&crate::support::writer_store()?, &keys, &bytes, today, now).await?;
        let detail = format!("the list of commit {}", record.head.0);
        Ok((list_output(&record, "Stored ", detail), 0))
    })
}

fn fetch_plan(commit: &str, out: &Path, output: &OutputArgs) -> ExitCode {
    run(output, async {
        let keys = Keys::new(&RepositoryContext::rusty_biscuit());
        let found = get_commit_plan(&store()?, &keys, &ObjectId(commit.to_owned())).await?;
        let Some((record, bytes)) = found else {
            return Err(EvidenceError::Missing(format!(
                "list of tests for commit {commit}: nothing can be started without one; check out {commit} and run `just store-list`, then run this workflow again"
            )));
        };
        std::fs::write(out, bytes).map_err(|error| EvidenceError::Unavailable(format!("writing {}: {error}", out.display())))?;
        let detail = format!("the list of commit {commit} to {}", out.display());
        Ok((list_output(&record, "Wrote ", detail), 0))
    })
}

fn comparison(args: &ComparisonArgs) -> ExitCode {
    run(&args.output, async {
        let head = ObjectId(args.head.clone());
        if head.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!("--head {:?} is not a 40-digit lowercase commit ID", args.head)));
        }
        let event = match (args.event, args.pr) {
            (EventArg::PullRequest, Some(_)) => ComparisonEvent::PullRequest,
            (EventArg::Push, None) => ComparisonEvent::Push,
            (EventArg::PullRequest, None) => {
                return Err(EvidenceError::InvalidInput("--event pull_request requires --pr".to_owned()));
            }
            (EventArg::Push, Some(_)) => {
                return Err(EvidenceError::InvalidInput("--event push takes no --pr; its pull request is the forge's".to_owned()));
            }
        };
        let git = GixObjects::open(&args.repo)?;
        let request = ComparisonRequest { event, head, pr: args.pr, bot_login: env("RELEASE_APP_BOT_LOGIN") };
        let context = RepositoryContext::rusty_biscuit();
        let result = match GitHubForge::from_env(&context.full_name, env) {
            Ok(forge) => {
                let store = store();
                let services = ComparisonServices {
                    context: &context,
                    store: store.as_ref().map(|store| store as &dyn evidence_client::ObjectStore),
                    git: &git,
                    forge: &forge,
                    fetch: &GitFetch { repo: args.repo.clone() },
                    pause: &TokioPause,
                };
                compare(&services, &request).await
            }
            Err(error) => Comparison::unknown(request.head.clone(), args.pr, format!("the GitHub client: {error}")),
        };
        if let Some(warning) = &result.warning {
            eprintln!("warning: release comparison: {warning}");
        }
        let mut prose = vec![heading(format!("Release comparison: {} ({})", result.outcome.as_str(), result.reason.as_str()))];
        prose.push(paragraph(vec![strong("Head "), RenderNode::text(result.head.0.clone())]));
        if let Some(pr) = result.pr {
            prose.push(paragraph(vec![strong("Pull request "), RenderNode::text(format!("#{pr}"))]));
        }
        Ok((Rendered { data: result.to_document(), prose }, 0))
    })
}

fn load_request(args: &DecisionArgs) -> Result<ReleaseRequest, EvidenceError> {
    let request = read(&args.request)?;
    let plan = read(&args.plan)?;
    ReleaseRequest::from_documents(
        RepositoryContext::rusty_biscuit(),
        &request,
        &args.request.display().to_string(),
        plan,
        &args.plan.display().to_string(),
    )
}

fn readiness_output(context: &RepositoryContext, report: &ReadinessReport) -> Result<Rendered, EvidenceError> {
    let data = parse(&evidence_client::canonical::canonical(&report.to_document(context)))?;
    let mut prose = vec![
        heading(format!("Release readiness: {}", report.verdict.as_str())),
        paragraph(vec![strong("Head "), RenderNode::text(report.head.0.clone())]),
    ];
    if let Some(why) = &report.unavailable {
        prose.push(paragraph(vec![strong("Unavailable: "), RenderNode::text(why.clone())]));
    }
    if !report.environments.is_empty() {
        let mut rows = vec![row(&["Package", "Environment", "State", "Cells"])];
        rows.extend(report.environments.iter().map(|environment| {
            let state = if environment.no_required_cells { "no required cells" } else { environment.state.as_str() };
            row(&[&environment.package, &environment.environment, state, &environment.cells.to_string()])
        }));
        prose.push(RenderNode::table(vec![ColumnAlign::Left; 4], rows));
    }
    let blocking: Vec<RenderNode> = report
        .cells
        .iter()
        .filter(|cell| cell.state != ReleaseCellState::Pass)
        .map(|cell| {
            let name = format!("{}/{}/{} {}", cell.cell.package, cell.cell.environment, cell.cell.gate, cell.state.as_str());
            let mut text = vec![strong(&name)];
            if !cell.reasons.is_empty() {
                text.push(RenderNode::text(format!(": {}", cell.reasons.join("; "))));
            }
            RenderNode::list_item(None, vec![paragraph(text)])
        })
        .collect();
    if !blocking.is_empty() {
        prose.push(RenderNode::list(false, None, blocking));
    }
    Ok(Rendered { data, prose })
}

fn authorization_output(context: &RepositoryContext, prepared: &PreparedPublication) -> Result<Rendered, EvidenceError> {
    let document = prepared.to_document(context);
    let text = document
        .to_canonical()
        .map_err(|error| EvidenceError::Integrity(format!("the authorization does not validate: {error}")))?;
    let mut prose = vec![
        heading(format!("Release authorization: {}", document.outcome)),
        paragraph(vec![strong("Head "), RenderNode::text(prepared.head.0.clone())]),
    ];
    if !prepared.candidates.is_empty() {
        let mut rows = vec![row(&["Tag", "State"])];
        rows.extend(prepared.candidates.iter().map(|entry| row(&[&entry.candidate.tag, entry.state.as_str()])));
        prose.push(RenderNode::table(vec![ColumnAlign::Left; 2], rows));
    }
    prose.extend(reasons(&prepared.reasons));
    Ok(Rendered { data: parse(&text)?, prose })
}

fn record_output(record: &PublicationRecord) -> Result<Rendered, EvidenceError> {
    let result = match &record.result {
        Some(result) => Some(parse(
            &result.to_canonical().map_err(|error| EvidenceError::Integrity(format!("the result does not validate: {error}")))?,
        )?),
        None => None,
    };
    let mut data = serde_json::json!({
        "kind": "publication_record",
        "schema_version": 1,
        "tag": record.tag,
        "state": record.state.as_str(),
        "appended": record.appended,
        "reasons": record.reasons,
    });
    if let Some(result) = result {
        data["result"] = result;
    }
    let mut prose = vec![heading(format!("{}: {}", record.tag, record.state.as_str()))];
    if record.appended {
        prose.push(paragraph(vec![RenderNode::text("Appended a publication entry.")]));
    }
    prose.extend(reasons(&record.reasons));
    Ok(Rendered { data, prose })
}

fn reconciliation_output(context: &RepositoryContext, reconciliation: &Reconciliation) -> Result<Rendered, EvidenceError> {
    let data = parse(&evidence_client::canonical::canonical(&reconciliation.to_document(context)))?;
    let verdict = if reconciliation.is_consistent() { "consistent" } else { "needs publication or attention" };
    let mut prose = vec![
        heading(format!("Release reconciliation: {verdict}")),
        paragraph(vec![strong("Main "), RenderNode::text(reconciliation.main_tip.0.clone())]),
    ];
    if !reconciliation.batches.is_empty() {
        let mut rows = vec![row(&["Batch", "Head", "State"])];
        rows.extend(
            reconciliation.batches.iter().map(|batch| row(&[&batch.lead_tag, &batch.head.0, batch.state.as_str()])),
        );
        prose.push(RenderNode::table(vec![ColumnAlign::Left; 3], rows));
    }
    let mut why: Vec<String> = reconciliation
        .batches
        .iter()
        .flat_map(|batch| batch.records.iter().flat_map(|record| record.reasons.iter().cloned()))
        .collect();
    why.extend(reconciliation.unprepared.iter().map(|tag| format!("unprepared: no release manifest names {tag}")));
    prose.extend(reasons(&why));
    Ok(Rendered { data, prose })
}

fn proof_output(context: &RepositoryContext, proof: &DistributionProof) -> Result<Rendered, EvidenceError> {
    let data = parse(&evidence_client::canonical::canonical(&proof.to_document(context)))?;
    let mut prose = vec![heading(format!("{}: {}", proof.tag, proof.state.as_str()))];
    if let Some(head) = &proof.head {
        prose.push(paragraph(vec![strong("Authorized head "), RenderNode::text(head.0.clone())]));
    }
    prose.extend(reasons(&proof.reasons));
    Ok(Rendered { data, prose })
}
