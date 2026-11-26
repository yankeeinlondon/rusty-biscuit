//! `plan candidates`: collect what a reader can see for one planning
//! context into the lookup snapshot file (`ci_planner_lookup_snapshot`)
//! that `ci-planner resolve --candidates` admits from. The protocol is in
//! `evidence-client/docs/cli.md`; the snapshot format in
//! `evidence-client/docs/plan-transport.md`.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use evidence_client::contracts::Document;
use evidence_client::git_inputs::GixObjects;
use evidence_client::plan_contract::transport::PlanningContext;
use evidence_client::plan_publication::collect_candidates;
use evidence_client::provenance::DiscoveryBudget;
use evidence_client::keys::Keys;
use evidence_client::{EvidenceError, RepositoryContext};
use renderable::tree::RenderNode;

use crate::forge::GitHubForge;
use crate::support::{OutputArgs, Rendered, configured_store, env, paragraph, read, run, strong};

#[derive(Args, Debug)]
pub struct CandidatesArgs {
    /// The request's `ci_planning_context` document (`ci-planner context
    /// --context-out`); candidates are collected for its key.
    #[arg(long, value_name = "FILE")]
    context: PathBuf,
    /// Where to write the `ci_planner_lookup_snapshot` file.
    #[arg(long, value_name = "FILE")]
    snapshot_out: PathBuf,
    /// The repository whose object database inbox submissions are read from.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

pub fn candidates(args: &CandidatesArgs) -> ExitCode {
    run(&args.output, collect(args))
}

/// Reads the context, collects from every source this host can read, and
/// writes the snapshot. A source that cannot be read is an `unavailable`
/// line of the snapshot, never an error: admission then recalculates.
async fn collect(args: &CandidatesArgs) -> Result<(Rendered, u8), EvidenceError> {
    let repository = RepositoryContext::rusty_biscuit();
    let source = args.context.display().to_string();
    let context = PlanningContext::load(&read(&args.context)?).map_err(|error| error.into_input_error(&source))?;
    if context.repository_id != repository.repository_id {
        return Err(EvidenceError::InvalidInput(format!(
            "{source}: the context is for repository {}, not {} ({})",
            context.repository_id, repository.repository_id, repository.full_name
        )));
    }
    let context_sha256 = context.sha256().map_err(|error| error.into_input_error(&source))?;
    let keys = Keys::new(&repository);

    let mut unavailable = Vec::new();
    let store = match configured_store() {
        Ok(store) => store,
        Err(error) => {
            unavailable.push(format!("store: {error}"));
            None
        }
    };
    let git = GixObjects::open(&args.repo)?;
    let open = match GitHubForge::for_inbox(&repository.full_name, env) {
        Ok(forge) => {
            let discovery = evidence_client::github::Discovery { forge: &forge, git: &git, repository_id: repository.repository_id };
            let round = discovery.visit(None, &mut DiscoveryBudget::default()).await;
            if round.unavailable.is_some() {
                let detail = round.diagnostics.iter().find(|line| line.starts_with("inbox-unavailable:"));
                unavailable.push(format!("inbox: {}", detail.map_or("the listing is incomplete", String::as_str)));
            }
            round.verified
        }
        Err(error) => {
            unavailable.push(format!("inbox: {error}"));
            Vec::new()
        }
    };

    let mut snapshot =
        collect_candidates(store.as_ref().map(|store| store as &dyn evidence_client::ObjectStore), &keys, &context_sha256, &open)
            .await;
    snapshot.unavailable.extend(unavailable);
    let text = snapshot.to_canonical(&context_sha256).map_err(|error| error.into_input_error("the lookup snapshot"))?;
    write_atomic(&args.snapshot_out, text.as_bytes())
        .map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", args.snapshot_out.display())))?;

    let data = serde_json::json!({
        "context_sha256": context_sha256,
        "candidates": snapshot.candidates.len(),
        "conflict": snapshot.conflict.is_some(),
        "unavailable": snapshot.unavailable,
    });
    let mut prose = vec![paragraph(vec![
        strong("Lookup snapshot "),
        RenderNode::text(format!(
            "for context {context_sha256}: {} candidate(s){}",
            snapshot.candidates.len(),
            if snapshot.conflict.is_some() { ", conflict marker present" } else { "" }
        )),
    ])];
    prose.extend(crate::support::reasons(&snapshot.unavailable));
    Ok((Rendered { data, prose }, 0))
}

/// The snapshot replaces `path` whole, so a reader never sees a partial file.
fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)
}
