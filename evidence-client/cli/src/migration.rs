//! `import-notes` and `export-notes`: the one-way import of the Git-note
//! evidence and its rollback. Their protocol is in
//! `evidence-client/docs/cli.md`; the procedure is in
//! `evidence-client/docs/cutover.md`.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Subcommand};
use evidence_client::canonical::identity;
use evidence_client::contracts::{DISPOSITIONS, Document, HostReportReader, MigrationJournal};
use evidence_client::git_inputs::{GixObjects, ObjectId};
use evidence_client::migration::{AuthoritySource,
    ArtifactReader, ExportAction, ExportedNote, GitNotes, HostedArtifacts, ImportMode, ImportOutcome, ImportRequest,
    ImportSources, NoArtifacts, export_notes, import_notes,
};
use evidence_client::pending::{self, PendingStore};
use evidence_client::qualification::Plan;
use evidence_client::{EvidenceError, ObjectStore, RepositoryContext};
use renderable::tree::RenderNode;
use serde_json::{Value, json};

use crate::actions::GitHubActions;
use crate::support::{authority, OutputArgs, Rendered, configured_store, env, heading, paragraph, parse, read, refuse_read_only, run, store};

/// `export-notes`' exit when a post-cutover note could not be exported.
const EXIT_SKIPPED: u8 = 1;

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Import the per-environment Git-note evidence into main records.
    ImportNotes(ImportNotesArgs),
    /// Write main records made after cutover back to notes (the rollback).
    ExportNotes(ExportNotesArgs),
}

#[derive(Args, Debug)]
pub struct ImportNotesArgs {
    /// The pinned resolved plan at main's tip; its `head` is the tip.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// The repository holding the note refs and main's history.
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    /// The evidence directory: its pending bundles are reconciled, and the
    /// import stages under `<dir>/migration`. Default:
    /// `BISCUIT_CI_EVIDENCE_DIR`, else `~/.rusty-biscuit/ci-evidence`.
    #[arg(long, value_name = "DIR")]
    evidence_dir: Option<PathBuf>,
    /// The pre-cutover inventory: plan and report, write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Require the journal from this exact dry-run inventory before a bucket write.
    #[arg(long, value_name = "FILE", conflicts_with = "dry_run")]
    inventory: Option<PathBuf>,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct ExportNotesArgs {
    /// The repository whose `refs/notes/ci-local/<environment>` refs
    /// receive the exported notes.
    #[arg(long, value_name = "PATH")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::ImportNotes(args) => run(&args.output, import(args)),
        Command::ExportNotes(args) => run(&args.output, export(args)),
    }
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn invalid(detail: String) -> EvidenceError {
    EvidenceError::InvalidInput(detail)
}

/// The plan, its SHA-256, and its `head`.
fn pinned_plan(args: &ImportNotesArgs) -> Result<(Plan, String, ObjectId), EvidenceError> {
    let bytes = read(&args.plan)?;
    let source = args.plan.display().to_string();
    let plan = Plan::from_bytes(&bytes, &source)?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|error| invalid(format!("{source}: {error}")))?;
    let head = match value.get("head").and_then(Value::as_str) {
        Some(head) if head.len() == 40 && head.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) => head,
        _ => return Err(invalid(format!("{source}: /head must be main's tip, a full lowercase commit ID"))),
    };
    let text = std::str::from_utf8(&bytes).map_err(|error| invalid(format!("{source}: {error}")))?;
    Ok((plan, identity(text), ObjectId(head.to_owned())))
}

async fn import(args: &ImportNotesArgs) -> Result<(Rendered, u8), EvidenceError> {
    let (plan, plan_sha256, main_tip) = pinned_plan(args)?;
    let inventory = args.inventory.as_ref().map(|path| {
        MigrationJournal::load(&read(path)?).map_err(|error| error.into_input_error(&path.display().to_string()))
    }).transpose()?;
    if !args.dry_run {
        refuse_read_only("import-notes")?;
    }
    let git = GixObjects::open(&args.repo)?;
    let reading = if args.dry_run { None } else { Some(authority().await?) };
    if let Some(reading) = &reading
        && (!matches!(reading.source, AuthoritySource::CanonicalMain(_))
        || reading.commit.as_ref() != Some(&main_tip))
    {
        return Err(EvidenceError::Unavailable("import-notes requires live canonical authority at the plan's main commit".to_owned()));
    }
    let evidence_dir = match &args.evidence_dir {
        Some(directory) if directory.is_absolute() => directory.clone(),
        Some(directory) => return Err(invalid(format!("--evidence-dir {} is not absolute", directory.display()))),
        None => pending::evidence_dir(env, std::env::home_dir().as_deref())?,
    };
    let configured = if args.dry_run {
        configured_store()?
    } else {
        Some(store()?)
    };
    let staging = if args.dry_run { None } else { Some(PendingStore::open(&evidence_dir.join("migration"), &context())?) };
    // A dry run lists the host's bundles without creating their directory.
    let host_pending = evidence_dir.join("pending-upload");
    let host = if args.dry_run && !host_pending.is_dir() { None } else { Some(PendingStore::open(&evidence_dir, &context())?) };
    let home = std::env::home_dir()
        .ok_or_else(|| invalid("there is no home directory to expand a report directory's ~ against".to_owned()))?;
    let reports = HostReportReader::new(home);
    let token = env("GITHUB_TOKEN").or_else(|| env("GH_TOKEN")).filter(|token| !token.is_empty());
    let github = match token {
        Some(_) => Some(GitHubActions::from_env(&context().full_name, env)?),
        None => None,
    };
    let hosted = github.as_ref().map(|github| HostedArtifacts::new(github));
    let artifacts: &dyn ArtifactReader = match &hosted {
        Some(hosted) => hosted,
        None => &NoArtifacts,
    };
    let sources = ImportSources { git: &git, revisions: &git, reports: &reports, artifacts, pending: host.as_ref() };
    let request = ImportRequest { context: context(), plan, plan_sha256, main_tip };
    let configured = configured.as_ref().map(|store| store as &dyn ObjectStore);
    let mode = match (&staging, configured) {
        (Some(staging), Some(store)) => ImportMode::Import {
            store, staging, authority: reading.as_ref().expect("writer has checked authority").authority,
            inventory: inventory.as_ref(),
        },
        _ => ImportMode::DryRun { store: configured },
    };
    let outcome = import_notes(&request, &sources, mode).await?;
    Ok((import_rendered(&outcome)?, 0))
}

fn counts(journal: &MigrationJournal) -> Value {
    Value::Object(DISPOSITIONS.iter().map(|disposition| ((*disposition).to_owned(), journal.count(disposition).into())).collect())
}

fn import_rendered(outcome: &ImportOutcome) -> Result<Rendered, EvidenceError> {
    let journal = &outcome.journal;
    let text = journal
        .to_canonical()
        .map_err(|error| EvidenceError::Integrity(format!("the migration journal does not validate: {error}")))?;
    let data = json!({
        "kind": "migration_import",
        "dry_run": outcome.dry_run,
        "completed": outcome.completed,
        "state": journal.state,
        "dispositions": counts(journal),
        "journal": parse(&text)?,
    });
    let title = if outcome.dry_run { "Note import inventory (nothing written)" } else { "Note import" };
    let summary: Vec<String> = DISPOSITIONS
        .iter()
        .map(|disposition| format!("{} {disposition}", journal.count(disposition)))
        .collect();
    let prose = vec![
        heading(format!("{title} at {}", journal.main_tip)),
        paragraph(vec![RenderNode::text(format!(
            "{}: {} records ({}), {} writes ({} completed by this run), {} pending bundles on this host.",
            journal.state,
            journal.records.len(),
            summary.join(", "),
            journal.writes.len(),
            outcome.completed,
            journal.pending.len()
        ))]),
    ];
    Ok(Rendered { data, prose })
}

async fn export(args: &ExportNotesArgs) -> Result<(Rendered, u8), EvidenceError> {
    let notes = GitNotes::open(&args.repo)?;
    let store = store()?;
    let reading = authority().await?;
    if !matches!(reading.source, AuthoritySource::CanonicalMain(_)) {
        return Err(EvidenceError::Unavailable("export-notes requires live canonical authority".to_owned()));
    }
    let exported = export_notes(&context(), &store, &notes).await?;
    let skipped = exported.iter().any(|note| matches!(note.action, ExportAction::Skipped(_)));
    Ok((export_rendered(&exported), if skipped { EXIT_SKIPPED } else { 0 }))
}

fn export_rendered(exported: &[ExportedNote]) -> Rendered {
    let notes: Vec<Value> = exported
        .iter()
        .map(|note| {
            let (action, reason) = match &note.action {
                ExportAction::Written => ("written", None),
                ExportAction::Unchanged => ("unchanged", None),
                ExportAction::Skipped(reason) => ("skipped", Some(reason.clone())),
            };
            let mut entry = json!({"ref": note.reference, "commit": note.commit.0, "observations": note.observations, "action": action});
            if let Some(reason) = reason {
                entry["reason"] = json!(reason);
            }
            entry
        })
        .collect();
    let lines: Vec<RenderNode> = exported
        .iter()
        .map(|note| {
            let action = match &note.action {
                ExportAction::Written => "written".to_owned(),
                ExportAction::Unchanged => "unchanged".to_owned(),
                ExportAction::Skipped(reason) => format!("skipped: {reason}"),
            };
            paragraph(vec![RenderNode::text(format!(
                "{} on {}: {} observations, {action}",
                note.reference,
                note.commit.0,
                note.observations.len()
            ))])
        })
        .collect();
    let mut prose = vec![heading(format!("Exported {} notes", exported.len()))];
    prose.extend(lines);
    Rendered { data: json!({"kind": "migration_export", "notes": notes}), prose }
}
