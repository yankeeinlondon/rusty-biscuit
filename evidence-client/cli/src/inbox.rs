use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};
use evidence_client::git_inputs::GixObjects;
use evidence_client::inbox::{SubmissionState, SubmitReceipt};
use evidence_client::inbox_transport::{InboxRecovery, submit_saved, submit_saved_with_recovery};
use evidence_client::pending::{self, PendingBundle, PendingStore};
use evidence_client::plan_publication::{PublishOutcome, publish_submission_selection};
use evidence_client::provenance::{
    DiscoveryBudget, ReceiptSelection, acknowledge, lifetime_age, record_ingestion, record_refusal, record_selection_ingestion,
    refusal_due,
};
use evidence_client::qualification::persist_inbox;
use evidence_client::github::Discovery;
use evidence_client::{EvidenceError, Forge, RepositoryContext};
use renderable::tree::RenderNode;
use serde_json::{Value, json};

use crate::forge::GitHubForge;
use crate::support::{OutputArgs, Rendered, env, heading, paragraph, refuse_read_only, require_live_r2, run, store};

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Submit saved public proof through a create-only Git ref.
    Submit(SubmitArgs),
    /// Inspect attribution, source eligibility and proof.
    Inspect(ReadArgs),
    /// Persist verified inbox proof with the protected writer.
    Ingest(ReadArgs),
}

#[derive(Debug, Args)]
pub struct SubmitArgs {
    /// The ID of a saved pending bundle.
    #[arg(long)]
    bundle: String,
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    #[arg(long, default_value = "origin")]
    remote: String,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Debug, Args)]
pub struct ReadArgs {
    #[arg(long, default_value = ".")]
    repo: PathBuf,
    /// Inspect only this exact full inbox ref.
    #[arg(long)]
    reference: Option<String>,
    /// Exact canonical main revision required for manual recovery.
    #[arg(long)]
    expected_main: Option<String>,
    /// Close acknowledged refs with the protected inbox deletion credential.
    #[arg(long)]
    acknowledge: bool,
    #[command(flatten)]
    output: OutputArgs,
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::Submit(args) => run(&args.output, submit_command(args)),
        Command::Inspect(args) => run(&args.output, read_command(args, false)),
        Command::Ingest(args) => run(&args.output, read_command(args, true)),
    }
}

pub(crate) async fn submit_bundle(
    repo: &Path, remote: &str, bundle: &PendingBundle,
) -> Result<SubmitReceipt, EvidenceError> {
    submit_saved(repo, remote, bundle).await
}

async fn submit_command(args: &SubmitArgs) -> Result<(Rendered, u8), EvidenceError> {
    crate::support::require_r2("inbox submit").await?;
    let repository = RepositoryContext::rusty_biscuit();
    let directory = pending::evidence_dir(env, std::env::home_dir().as_deref())?;
    let bundle = PendingStore::open(&directory, &repository)?.bundle(&args.bundle)?
        .ok_or_else(|| EvidenceError::InvalidInput(format!("no pending bundle {}", args.bundle)))?;
    let receipt = match evidence_client::config::load(env, std::env::home_dir().as_deref())? {
        Some(config) => {
            let storage = evidence_client::storage::r2::R2Store::new(&config.settings)?;
            // The first create uses Git credentials. GitHub API and bucket
            // reads are needed only to recover a previously used, absent ref.
            match GitHubForge::for_inbox(&repository.full_name, env) {
                Ok(forge) => {
                    let recovery = InboxRecovery { context: &repository, forge: &forge, store: &storage };
                    submit_saved_with_recovery(&args.repo, &args.remote, &bundle, Some(recovery)).await?
                }
                Err(_) => submit_bundle(&args.repo, &args.remote, &bundle).await?,
            }
        }
        None => submit_bundle(&args.repo, &args.remote, &bundle).await?,
    };
    let (state, reference, commit) = (receipt.state.as_str(), &receipt.reference, &receipt.commit.0);
    let verb = match receipt.state {
        SubmissionState::Submitted => "Submitted",
        SubmissionState::Stored => "Stored",
    };
    Ok((Rendered {
        data: json!({"state": state, "ref": reference, "commit": commit}),
        prose: vec![heading(format!("{verb} {reference} at {commit}"))],
    }, 0))
}

async fn read_command(args: &ReadArgs, ingest: bool) -> Result<(Rendered, u8), EvidenceError> {
    if ingest {
        refuse_read_only("inbox ingest")?;
        require_live_r2("inbox ingest").await?;
    }
    let repository = RepositoryContext::rusty_biscuit();
    let forge = GitHubForge::for_inbox(&repository.full_name, env)?;
    if !ingest && (args.expected_main.is_some() || args.acknowledge) {
        return Err(EvidenceError::InvalidInput("acknowledgment and recovery require inbox ingest".to_owned()));
    }
    if let Some(expected) = &args.expected_main {
        verify_main(&forge, expected).await?;
    }
    let git = GixObjects::open(&args.repo)?;
    let discovery = Discovery { forge: &forge, git: &git, repository_id: repository.repository_id };
    let storage = ingest.then(store).transpose()?;
    let promotion = if ingest {
        let forge = GitHubForge::for_inbox(&repository.full_name, env)?;
        Some(crate::support::client(&args.repo, std::sync::Arc::new(forge))?)
    } else {
        None
    };
    let token = if args.acknowledge {
        Some(env("EVIDENCE_INBOX_ACK_TOKEN").filter(|token| !token.is_empty()).ok_or_else(|| {
            EvidenceError::InvalidInput("EVIDENCE_INBOX_ACK_TOKEN is required to delete acknowledged inbox refs".to_owned())
        })?)
    } else {
        None
    };
    let transport = evidence_client::inbox_transport::GitInboxTransport::new(
        &args.repo, "https://github.com/yankeeinlondon/rusty-biscuit.git",
    )?;
    let delete = |candidate: &evidence_client::provenance::InboxRef| {
        transport.delete_exact(&candidate.reference, &candidate.commit, token.as_deref())
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| EvidenceError::Unavailable(error.to_string()))?.as_secs();
    let batch = discovery.visit(args.reference.as_deref(), &mut DiscoveryBudget::default()).await;
    let mut entries = Vec::new();
    let mut diagnostics = batch.diagnostics;
    let mut old_pending_bytes = 0_u64;
    let mut old_pending = 0_usize;
    let mut failed = ingest && diagnostics.iter().any(|diagnostic| diagnostic.starts_with("inbox-unavailable:"));
    let mut refusals = batch.refused;
    for verified in batch.verified {
        let reference = verified.submission.reference();
        let provenance = &verified.provenance;
        let mut entry = json!({"state": "verified", "ref": reference, "commit": verified.submission.commit().0,
            "creation_activity_id": provenance.creation().id, "actor_id": provenance.actor_id()});
        let result = async {
            if let Some((claim, _)) = verified.submission.selection_claim() {
                // A selection-only submission is published once it is
                // verified, landed or not: a selection is most useful before
                // its source lands.
                let receipt = ReceiptSelection {
                    context_sha256: claim.context_sha256().map_err(|error| error.into_input_error("selection claim"))?,
                    selection_sha256: claim.selection_sha256.clone(),
                };
                entry["selection"] = json!({"context_sha256": receipt.context_sha256, "selection_sha256": receipt.selection_sha256});
                let Some(storage) = &storage else { return Ok(()) };
                if let Some(expected) = &args.expected_main {
                    verify_main(&forge, expected).await?;
                }
                require_live_r2("inbox publish selection").await?;
                let outcome = publish_submission_selection(storage, &repository, &forge, &verified, now).await?;
                entry["publication"] = json!(outcome.as_str());
                if let PublishOutcome::Conflicted(marker) = &outcome {
                    diagnostics.push(format!(
                        "inbox-conflict: {reference}: context {} already names selection {} ({} {}); this submission's {} is recorded in its conflict marker",
                        marker.context_sha256, marker.published.selection_sha256, marker.published.producer.kind.as_str(),
                        marker.published.producer.id, marker.conflicting.selection_sha256,
                    ));
                }
                require_live_r2("inbox ingest").await?;
                let ack = record_selection_ingestion(storage, &repository, provenance, receipt).await?;
                entry["state"] = json!("ingested");
                entry["receipt"] = json!(ack.0);
                if token.is_some() {
                    if let Some(expected) = &args.expected_main {
                        verify_main(&forge, expected).await?;
                    }
                    require_live_r2("inbox acknowledge").await?;
                    acknowledge(storage, &repository, &forge, provenance, &ack, delete).await?;
                    entry["state"] = json!("acknowledged");
                }
                return Ok(());
            }
            let Some(scope) = verified.landed_scope(&repository, &forge, &git).await? else {
                entry["state"] = json!("pending");
                entry["age_seconds"] = json!(lifetime_age(provenance, now as i64));
                if refusal_due(provenance, now as i64) {
                    let manifest = verified.submission.manifest();
                    if args.expected_main.is_some() && token.is_some() && forge.source_is_gone(&manifest.source.reference, manifest.source.repository_id, &manifest.source.head, &git).await? {
                        refusals.push((provenance.clone(), "the tested source did not land and no eligible pull request remains".to_owned()));
                    } else {
                        let bytes = manifest.collections.iter().chain(&manifest.attachments).map(|member| member.bytes).sum::<u64>();
                        old_pending += 1;
                        old_pending_bytes = old_pending_bytes.saturating_add(bytes);
                        entry["bytes"] = json!(bytes);
                    }
                }
                diagnostics.push(format!("inbox-pending: {reference}: tested source has not landed"));
                return Ok::<_, EvidenceError>(());
            };
            if let Some(storage) = &storage {
                if let Some(expected) = &args.expected_main {
                    verify_main(&forge, expected).await?;
                }
                require_live_r2("inbox ingest").await?;
                let cells = persist_inbox(&repository, storage, &scope, &verified).await?;
                let manifest = verified.submission.manifest();
                require_live_r2("reconcile late inbox evidence").await?;
                promotion.as_ref().expect("ingestion has a writer")
                    .reconcile_late(&scope, &manifest.source.head, &manifest.source.reference).await?;
                require_live_r2("inbox ingest").await?;
                let ack = record_ingestion(storage, &repository, provenance, &cells).await?;
                entry["state"] = json!("ingested");
                entry["receipt"] = json!(ack.0);
                if token.is_some() {
                    if let Some(expected) = &args.expected_main {
                        verify_main(&forge, expected).await?;
                    }
                    require_live_r2("inbox acknowledge").await?;
                    acknowledge(storage, &repository, &forge, provenance, &ack, delete).await?;
                    entry["state"] = json!("acknowledged");
                }
            }
            Ok(())
        }.await;
        if let Err(error) = result {
            failed = true;
            entry["error"] = Value::String(error.to_string());
            diagnostics.push(format!("inbox-unavailable: {reference}: {error}"));
        }
        entries.push(entry);
    }
    if let (Some(expected), Some(storage), Some(_)) = (&args.expected_main, &storage, &token) {
        for (provenance, reason) in refusals {
            if !refusal_due(&provenance, now as i64) {
                continue;
            }
            let result = async {
                verify_main(&forge, expected).await?;
                require_live_r2("inbox refusal").await?;
                let ack = record_refusal(storage, &repository, &provenance, now, &reason).await?;
                verify_main(&forge, expected).await?;
                require_live_r2("inbox acknowledge").await?;
                acknowledge(storage, &repository, &forge, &provenance, &ack, delete).await?;
                Ok::<_, EvidenceError>(ack)
            }.await;
            let reference = &provenance.candidate().reference;
            match result {
                Ok(ack) => entries.push(json!({"state": "refused", "ref": reference, "reason": reason, "receipt": ack.0})),
                Err(error) => {
                    failed = true;
                    diagnostics.push(format!("inbox-unavailable: {reference}: {error}"));
                }
            }
        }
    }
    let mut prose = vec![heading(format!("{} inbox entries, {old_pending} old pending ({old_pending_bytes} bytes)", entries.len()))];
    prose.extend(diagnostics.iter().map(|diagnostic| paragraph(vec![RenderNode::text(diagnostic.clone())])));
    Ok((Rendered { data: json!({"entries": entries, "diagnostics": diagnostics, "old_pending": old_pending,
        "old_pending_bytes": old_pending_bytes}), prose }, if failed { 7 } else { 0 }))
}

async fn verify_main(forge: &GitHubForge, expected: &str) -> Result<(), EvidenceError> {
    let expected = evidence_client::git_inputs::ObjectId(expected.to_owned());
    if expected.to_raw().is_none() || forge.branch_head("main").await?.as_ref() != Some(&expected) {
        return Err(EvidenceError::InvalidInput("expected-main is not the current canonical main revision".to_owned()));
    }
    Ok(())
}
