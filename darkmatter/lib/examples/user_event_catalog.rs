//! Required semantic verifier and classification schema generator.

use std::process::ExitCode;

use darkmatter::user_events::Classification;
use darkmatter::user_events::catalog::{ACTIVE_CLASSIFICATIONS, embedded_catalog};

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    if arguments.len() != 1 || !matches!(arguments[0].as_str(), "--check" | "--write") {
        eprintln!("usage: user_event_catalog (--check | --write)");
        return ExitCode::from(2);
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../registration/partials/classification.yaml");
    let schema = Classification::as_schema();
    if arguments[0] == "--write" {
        // The compiled partial may be stale; the recipe rebuilds before checking it.
        if !std::fs::read_to_string(&path).is_ok_and(|current| current == schema)
            && let Err(error) = std::fs::write(&path, schema) {
            eprintln!("{}: {error}", path.display());
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    let catalog = match embedded_catalog() {
        Ok(catalog) => catalog,
        Err(error) => { eprintln!("{error}"); return ExitCode::FAILURE; }
    };
    if let Err(error) = catalog.verify(ACTIVE_CLASSIFICATIONS) {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    let result = std::fs::read_to_string(&path).map_err(|error| error.to_string()).and_then(|committed| {
        if committed == schema { Ok(()) } else { Err("classification schema is stale; run `just user-event-catalog --write`".to_owned()) }
    });
    match result {
        Ok(()) => {
            println!("Verified {} embedded user-event templates and {} active classifications.", catalog.templates().len(), ACTIVE_CLASSIFICATIONS.len());
            ExitCode::SUCCESS
        }
        Err(error) => { eprintln!("{}: {error}", path.display()); ExitCode::FAILURE }
    }
}
