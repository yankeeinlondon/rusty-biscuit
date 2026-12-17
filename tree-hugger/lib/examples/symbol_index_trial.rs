//! Disposable entry point for the symbol index design trial.
//!
//! ```text
//! symbol_index_trial pin <checkout> <revision> <sniff-structure.json> <out.json> [sample-package…]
//! symbol_index_trial fixtures <out-dir>
//! ```
//!
//! `pin` classifies every path of `revision`'s tree by Sniff's package table
//! (`sniff repo structure --json`) and captures each sample package from the
//! pinned blobs. `fixtures` writes the control fixtures and variants, one
//! directory each, with their expected outcomes as `expected.json`. Neither
//! writes to the checkout or opens a cache database.

use std::path::PathBuf;
use std::process::ExitCode;

use tree_hugger::symbol_index_trial::{expected, fixtures, pin};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("pin") if args.len() >= 5 => run_pin(&args[1..]),
        Some("fixtures") if args.len() == 2 => run_fixtures(&args[1]),
        _ => {
            eprintln!("usage: symbol_index_trial pin <checkout> <revision> <sniff.json> <out.json> [sample…]");
            eprintln!("       symbol_index_trial fixtures <out-dir>");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("symbol_index_trial: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run_pin(args: &[String]) -> Result<(), String> {
    let structure: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&args[2]).map_err(|error| format!("{}: {error}", args[2]))?,
    )
    .map_err(|error| format!("{}: {error}", args[2]))?;
    let rows = structure["packages"].as_array().ok_or("the Sniff structure has no `packages` array")?;
    let mut packages = Vec::new();
    for row in rows {
        let field = |name: &str| row[name].as_str().map(str::to_string).ok_or(format!("a package row has no string `{name}`: {row}"));
        packages.push(pin::PackageRow {
            relative: field("relative")?,
            name: field("name")?,
            // Sniff spells "no area" as an empty or absent value.
            area: row["package_area"].as_str().unwrap_or_default().to_string(),
        });
    }
    let started = std::time::Instant::now();
    let report = pin::pin(&pin::PinRequest {
        start: PathBuf::from(&args[0]),
        revision: args[1].clone(),
        packages,
        samples: args[4..].to_vec(),
    })
    .map_err(|error| error.to_string())?;
    let mut json = serde_json::to_value(&report).map_err(|error| error.to_string())?;
    json["elapsed_ms"] = serde_json::json!(started.elapsed().as_millis() as u64);
    std::fs::write(&args[3], serde_json::to_vec_pretty(&json).map_err(|error| error.to_string())?)
        .map_err(|error| format!("{}: {error}", args[3]))
}

fn run_fixtures(out: &str) -> Result<(), String> {
    let out = PathBuf::from(out);
    let mut outcomes = Vec::new();
    for variant in fixtures::RustVariant::ALL {
        let fixture = variant.fixture();
        fixture.write(&out.join(fixture.name)).map_err(|error| error.to_string())?;
        outcomes.push(expected::rust(variant));
    }
    for (fixture, outcome) in [
        (fixtures::rust_ownerless_control(), expected::rust_ownerless()),
        (fixtures::python_control(), expected::python()),
    ] {
        fixture.write(&out.join(fixture.name)).map_err(|error| error.to_string())?;
        outcomes.push(outcome);
    }
    let json = serde_json::to_vec_pretty(&outcomes).map_err(|error| error.to_string())?;
    std::fs::write(out.join("expected.json"), json).map_err(|error| error.to_string())
}
