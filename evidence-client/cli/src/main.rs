//! `evidence-client`: the command-line front end of the library. The command
//! surface, its machine protocol, and its exit codes are in
//! `evidence-client/docs/cli.md`.

mod actions;
mod activation;
mod capture;
mod failure_reports;
mod forge;
mod hosted;
mod inbox;

mod maintenance;
mod migration;
mod open_work;
mod operator;
mod plan_candidates;
mod producers;
mod readers;
mod release;
mod reuse_actions;
mod support;

use std::process::ExitCode;

use clap::{Parser, Subcommand};
use evidence_client::contracts::{self, Generation};

#[derive(Parser)]
#[command(name = "evidence-client", version, about = "Read, qualify, and record CI evidence")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print, as JSON, the document generations this binary reads and writes.
    Compatibility,
    /// Print, as JSON, whether canonical main's authority and pin enable the
    /// attempt-proof generations for this binary. Exit 0 for any decision.
    Activation(activation::ActivationArgs),
    #[command(flatten)]
    Readers(readers::Command),
    #[command(flatten)]
    Producers(producers::Command),
    /// Bind a run before launch and record it with its attempt proofs after.
    #[command(subcommand)]
    Capture(capture::Command),
    /// A hosted cell's evidence artifact and its protected import.
    #[command(subcommand)]
    Hosted(hosted::Command),
    /// Inspect, submit and ingest public Git evidence.
    #[command(subcommand)]
    Inbox(inbox::Command),

    #[command(flatten)]
    Maintenance(maintenance::Command),
    #[command(flatten)]
    Migration(migration::Command),
    /// Coverage anchors.
    #[command(subcommand)]
    Anchors(maintenance::AnchorsCommand),
    /// The tests `main` still owes, from the lists of what landed.
    #[command(subcommand)]
    OpenWork(open_work::Command),
    /// Whole-run reuse of a pull request's CI run by its merge push.
    #[command(subcommand)]
    Reuse(maintenance::ReuseCommand),
    /// Retention classification and sweeps.
    #[command(subcommand)]
    Retention(maintenance::RetentionCommand),
    /// Release readiness, authorization, and publication records.
    #[command(subcommand)]
    Release(release::ReleaseCommand),
    /// Store resolved plans and collect shared selections.
    #[command(subcommand)]
    Plan(release::PlanCommand),
    /// The evidence authority and operator commands.
    #[command(subcommand)]
    Operator(operator::Command),
    /// OS failure reports of `main`: the read-only preview and the reporter
    /// workflow's evaluation and publication.
    #[command(subcommand)]
    FailureReport(failure_reports::Command),
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Compatibility => {
            println!("{}", compatibility_document());
            ExitCode::SUCCESS
        }
        Command::Activation(args) => activation::dispatch(&args),
        Command::Readers(command) => readers::dispatch(&command),
        Command::Producers(command) => producers::dispatch(&command),
        Command::Capture(command) => capture::dispatch(&command),
        Command::Hosted(command) => hosted::dispatch(&command),
        Command::Inbox(command) => inbox::dispatch(&command),

        Command::Maintenance(command) => maintenance::dispatch(&command),
        Command::Migration(command) => migration::dispatch(&command),
        Command::Anchors(command) => maintenance::anchors(&command),
        Command::OpenWork(command) => open_work::dispatch(&command),
        Command::Reuse(command) => maintenance::reuse(&command),
        Command::Retention(command) => maintenance::retention(&command),
        Command::Release(command) => release::release(&command),
        Command::Plan(command) => release::plan(&command),
        Command::Operator(command) => operator::dispatch(&command),
        Command::FailureReport(command) => failure_reports::dispatch(&command),
    }
}

fn compatibility_document() -> serde_json::Value {
    let table = |generations: &[Generation]| {
        generations
            .iter()
            .map(|generation| (generation.kind.to_owned(), generation.version.into()))
            .collect::<serde_json::Map<_, _>>()
    };
    serde_json::json!({
        "kind": "compatibility",
        "schema_version": contracts::generation("compatibility").map(|generation| generation.version),
        "client_version": env!("CARGO_PKG_VERSION"),
        "existing": table(contracts::EXISTING),
        "introduced": table(contracts::INTRODUCED),
    })
}
