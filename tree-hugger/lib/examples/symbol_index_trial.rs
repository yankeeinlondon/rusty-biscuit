//! Disposable entry point for the symbol index design trial.
//!
//! ```text
//! symbol_index_trial pin <checkout> <revision> <sniff-structure.json> <out.json> [sample-package…]
//! symbol_index_trial fixtures <out-dir>
//! symbol_index_trial size <checkout> <revision> <package> <private.db> <out.json>
//! symbol_index_trial upkeep <checkout> <revision> <package> <private-dir> <out.json> [--budget <s>]
//! symbol_index_trial suggestions <checkout> <revision> <private.db> <out.json> <first> [package…] [--residual <dir>]
//! ```
//!
//! `pin` classifies every path of `revision`'s tree by Sniff's package table
//! (`sniff repo structure --json`) and captures each sample package from the
//! pinned blobs. `fixtures` writes the control fixtures and variants, one
//! directory each, with their expected outcomes as `expected.json`. Neither
//! writes to the checkout or opens a cache database.
//!
//! `size`, `upkeep` and `suggestions` run the three measurements on the
//! pinned commit's bytes, writing only to the private database paths given.
//! Each has a budget (300 s, 180 s, 90 s); the upkeep budget covers its
//! paired comparison, after a separately allowed control setup. At the
//! deadline the completed measurements are written with `deadline_reached`
//! and the process exits 3.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tree_hugger::symbol_index_trial::{expected, fixtures, measure, pin};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--budget <s>` overrides the upkeep budget, for an equivalence-only
    // run whose timings are not the recorded sample.
    let mut args = args;
    let budget = args.iter().position(|arg| arg == "--budget").map(|at| {
        let value = args.get(at + 1).and_then(|value| value.parse::<u64>().ok());
        args.drain(at..(at + 2).min(args.len()));
        value.unwrap_or(180)
    });
    let owned = args.clone();
    let result = match args.first().map(String::as_str) {
        Some("pin") if args.len() >= 5 => run_pin(&args[1..]),
        Some("fixtures") if args.len() == 2 => run_fixtures(&args[1]),
        Some("size") if args.len() == 6 => timed(&args[5], 300, false, move |report| {
            let args = owned;
            let tree = measure::open_pinned(Path::new(&args[1]), &args[2]).map_err(|error| error.to_string())?;
            measure::measure_size(&tree, &args[3], Path::new(&args[4]), report)
        }),
        Some("upkeep") if args.len() == 6 => timed(&args[5], budget.unwrap_or(180), true, move |report| {
            let args = owned;
            let tree = measure::open_pinned(Path::new(&args[1]), &args[2]).map_err(|error| error.to_string())?;
            measure::measure_upkeep(&tree, &args[3], Path::new(&args[4]), report)
        }),
        Some("suggestions") if args.len() >= 6 => {
            let mut packages: Vec<String> = args[5..].to_vec();
            let residual = packages.iter().position(|arg| arg == "--residual").map(|at| {
                let dir = packages.get(at + 1).cloned().unwrap_or_default();
                packages.truncate(at);
                dir
            });
            timed(&args[4], 90, false, move |report| {
                let args = owned;
                let tree = measure::open_pinned(Path::new(&args[1]), &args[2]).map_err(|error| error.to_string())?;
                measure::measure_suggestions(&tree, &packages[0], &packages[1..], residual.as_deref(), Path::new(&args[3]), report)
            })
        }
        _ => {
            eprintln!("usage: symbol_index_trial pin <checkout> <revision> <sniff.json> <out.json> [sample…]");
            eprintln!("       symbol_index_trial fixtures <out-dir>");
            eprintln!("       symbol_index_trial size|upkeep <checkout> <revision> <package> <private-db|dir> <out.json>");
            eprintln!("       symbol_index_trial suggestions <checkout> <revision> <private.db> <out.json> <first> [package…] [--residual <dir>]");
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

/// The allowance for a measurement's untimed setup (the upkeep control).
const SETUP_ALLOWANCE: Duration = Duration::from_secs(300);

/// Runs `measurement` on a worker thread with a `budget_s` deadline. The
/// report is written when it finishes or, at the deadline, with what it had
/// completed and `deadline_reached`, in which case the process exits 3.
fn timed(
    out: &str,
    budget_s: u64,
    setup: bool,
    measurement: impl FnOnce(&Mutex<Value>) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let report = Arc::new(Mutex::new(json!({ "budget_s": budget_s })));
    let shared = Arc::clone(&report);
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = measurement(&shared);
        let _ = done.send(result);
    });
    let write = |report: &Value| -> Result<(), String> {
        std::fs::write(out, serde_json::to_vec_pretty(report).map_err(|error| error.to_string())?).map_err(|error| format!("{out}: {error}"))
    };
    // A measurement with setup marks `paired_clock_ms`; its budget then
    // counts from that mark, and its setup has `SETUP_ALLOWANCE` of its own.
    let started = std::time::Instant::now();
    let deadline = || {
        let mark = report.lock().ok().and_then(|report| report["paired_clock_ms"].as_f64());
        match mark {
            Some(mark) => Duration::from_millis(mark as u64) + Duration::from_secs(budget_s),
            None if setup => SETUP_ALLOWANCE + Duration::from_secs(budget_s),
            None => Duration::from_secs(budget_s),
        }
    };
    let outcome = loop {
        match finished.recv_timeout(Duration::from_millis(100)) {
            Ok(result) => break Ok(result),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if started.elapsed() < deadline() => {}
            Err(_) => break Err(()),
        }
    };
    match outcome {
        Ok(result) => {
            let mut report = report.lock().map_err(|error| error.to_string())?.clone();
            if let Err(message) = &result {
                report["error"] = json!(message);
            }
            write(&report)?;
            result
        }
        Err(_) => {
            let mut report = report.lock().map_err(|error| error.to_string())?.clone();
            report["deadline_reached"] = json!(true);
            report["deadline_after_ms"] = json!(started.elapsed().as_millis() as u64);
            write(&report)?;
            eprintln!("symbol_index_trial: the {budget_s} s budget ran out; completed measurements are in {out}");
            std::process::exit(3);
        }
    }
}
