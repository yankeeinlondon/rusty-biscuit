//! `evidence-client`: the command-line front end of the library.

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
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Compatibility => {
            println!("{}", compatibility_document());
            ExitCode::SUCCESS
        }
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
