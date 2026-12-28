//! `open-work read`, `open-work advance`, and `open-work start-at`: what
//! `main` still owes, and the commit each system is complete through. See
//! `evidence-client/docs/open-work.md`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::{Args, Subcommand};
use evidence_client::contracts::{Document, ENVIRONMENTS, EVENTS};
use evidence_client::git_inputs::ObjectId;
use evidence_client::open_work::{CompleteThrough, OpenWork};
use evidence_client::{EvidenceError, RepositoryContext};
use renderable::tree::RenderNode;

use crate::forge::GitHubForge;
use crate::maintenance::environment_table;
use crate::support::{OutputArgs, Rendered, client, client_over, env, heading, paragraph, refuse_paused, refuse_read_only, require_r2, run, writer_store};

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Write the open entries at a head of main, with the lists they come
    /// from, for `ci-planner start --open-work`.
    Read(ReadArgs),
    /// Promote the landed lists' results and move each system's complete
    /// commit up to the first entry still open.
    Advance(AdvanceArgs),
    /// Set the commit of main a system starts from.
    StartAt(StartArgs),
}

#[derive(Args, Debug)]
struct HeadArgs {
    /// The admitted main head.
    #[arg(long, value_name = "SHA")]
    head: String,
    /// The systems this event runs, from the head's environment table.
    #[arg(long, default_value = "push")]
    event: String,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
}

#[derive(Args, Debug)]
pub struct ReadArgs {
    #[command(flatten)]
    at: HeadArgs,
    /// Where to write the `open_work` document.
    #[arg(long, value_name = "FILE")]
    out: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct AdvanceArgs {
    #[command(flatten)]
    at: HeadArgs,
    #[command(flatten)]
    output: OutputArgs,
}

#[derive(Args, Debug)]
pub struct StartArgs {
    #[arg(long, value_name = "NAME", value_parser = clap::builder::PossibleValuesParser::new(ENVIRONMENTS))]
    environment: String,
    #[arg(long, value_name = "SHA")]
    commit: String,
    #[arg(long, value_name = "PATH", default_value = ".")]
    repo: PathBuf,
    #[command(flatten)]
    output: OutputArgs,
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::Read(args) => run(&args.output, open_read(args)),
        Command::Advance(args) => run(&args.output, advance(args)),
        Command::StartAt(args) => run(&args.output, start_at(args)),
    }
}

fn commit(option: &str, text: &str) -> Result<ObjectId, EvidenceError> {
    let id = ObjectId(text.to_owned());
    match id.to_raw() {
        Some(_) => Ok(id),
        None => Err(EvidenceError::InvalidInput(format!("{option} {text:?} is not a 40-digit lowercase commit ID"))),
    }
}

/// The systems `event` runs, in table order.
fn systems(args: &HeadArgs) -> Result<Vec<String>, EvidenceError> {
    if !EVENTS.contains(&args.event.as_str()) {
        return Err(EvidenceError::InvalidInput(format!(
            "--event {:?} is not one of {}",
            args.event,
            EVENTS.join(", ")
        )));
    }
    let table = environment_table(&args.repo)?;
    Ok(table.into_iter().filter(|row| row.plans_for(&args.event)).map(|row| row.name).collect())
}

fn github_forge() -> Result<GitHubForge, EvidenceError> {
    GitHubForge::from_env(&RepositoryContext::rusty_biscuit().full_name, env)
}

fn github(repo: &Path) -> Result<evidence_client::EvidenceClient, EvidenceError> {
    client(repo, Arc::new(github_forge()?))
}

async fn open_read(args: &ReadArgs) -> Result<(Rendered, u8), EvidenceError> {
    let head = commit("--head", &args.at.head)?;
    let systems = systems(&args.at)?;
    let systems: Vec<&str> = systems.iter().map(String::as_str).collect();
    require_r2("open-work read").await?;
    let open = github(&args.at.repo)?.open_work(&head, &systems).await?;
    let text = open.to_canonical()?;
    std::fs::write(&args.out, text)
        .map_err(|error| EvidenceError::Unavailable(format!("writing {}: {error}", args.out.display())))?;
    Ok((open_output(&open), 0))
}

fn open_output(open: &OpenWork) -> Rendered {
    let per_system = |environment: &str| open.open.iter().filter(|entry| entry.cell.environment == environment).count();
    let systems: Vec<serde_json::Value> = open
        .complete
        .iter()
        .map(|(environment, commit)| {
            serde_json::json!({"environment": environment, "complete": commit.0, "open": per_system(environment)})
        })
        .collect();
    let lines = open.complete.iter().map(|(environment, commit)| {
        format!("{environment}: {} open since {}", per_system(environment), commit.0)
    });
    let mut prose = vec![heading(format!("Open at {}", open.head.0))];
    prose.extend(lines.map(|line| paragraph(vec![RenderNode::text(line)])));
    Rendered { data: serde_json::json!({"head": open.head.0, "lists": open.lists.len(), "systems": systems}), prose }
}

async fn advance(args: &AdvanceArgs) -> Result<(Rendered, u8), EvidenceError> {
    let head = commit("--head", &args.at.head)?;
    let systems = systems(&args.at)?;
    let systems: Vec<&str> = systems.iter().map(String::as_str).collect();
    refuse_read_only("open-work advance")?;
    require_r2("open-work advance").await?;
    let stored = github(&args.at.repo)?.advance_complete(&head, &systems).await?;
    Ok((complete_output(&stored), 0))
}

async fn start_at(args: &StartArgs) -> Result<(Rendered, u8), EvidenceError> {
    let start = commit("--commit", &args.commit)?;
    refuse_paused("open-work start-at").await?;
    let client = client_over(writer_store()?, &args.repo, Arc::new(github_forge()?))?;
    let stored = client.start_complete_at(&args.environment, &start).await?;
    Ok((complete_output(&[stored]), 0))
}

fn complete_output(stored: &[CompleteThrough]) -> Rendered {
    let rows: Vec<serde_json::Value> =
        stored.iter().map(|record| serde_json::json!({"environment": record.environment, "complete": record.commit.0})).collect();
    let prose = stored
        .iter()
        .map(|record| {
            paragraph(vec![RenderNode::text(format!(
                "{} has nothing open at or before {}",
                record.environment, record.commit.0
            ))])
        })
        .collect();
    Rendered { data: serde_json::json!({"systems": rows}), prose }
}
