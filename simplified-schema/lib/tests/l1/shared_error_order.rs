//! Which preparation error an author sees first now that every structured
//! named type a value reaches is stored, even when it is used once.
//!
//! Storing a type lowers and expands its body after the root, so an error
//! inside an early imported object could be reported after an error in a
//! later root property. Each preparation boundary (file resolution, embedded
//! preparation, and the `SimplifiedSchema` facade) reports the error the
//! author would have met first, the one the compatibility selection
//! (`resolve::presentation::with_legacy_sharing`) reports.

#[cfg(feature = "file")]
use std::path::Path;

#[cfg(feature = "file")]
use biscuit_file::FileResolutionContext;
use serde_yaml_ng::Value as YamlValue;
use simplified_schema::embedded::{EmbeddedDocument, ShippedSources};
use simplified_schema::resolve::presentation::with_legacy_sharing;
use simplified_schema::resolve::prepare_embedded_inline_schema;
#[cfg(feature = "file")]
use simplified_schema::resolve::{ResolvedSchema, resolve_yaml_schema};
use simplified_schema::{SchemaError, SimplifiedSchema, SimplifiedSchemaError};

const CALLABLE: &str = "function(parameters(x: string); returns(string))";

fn yaml(text: &str) -> YamlValue {
    serde_yaml_ng::from_str(text).expect("fixture YAML parses")
}

#[cfg(feature = "file")]
fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write fixture");
}

#[cfg(feature = "file")]
fn resolve(dir: &Path, schema: &str) -> Result<ResolvedSchema, SchemaError> {
    resolve_yaml_schema(&yaml(schema), dir, &FileResolutionContext::new(dir), ShippedSources::NONE)
}

/// A library whose `holder` object (used once, so newly stored) holds a
/// callable value.
#[cfg(feature = "file")]
fn callable_holder() -> String {
    format!("kind: schema\ntypes:\n  holder: \"{{ run: {CALLABLE} }}\"\n")
}

/// The property the first conversion error names (lowering may report
/// several at once, in authored order).
#[track_caller]
fn converted_property(error: &SchemaError) -> &str {
    match error {
        SchemaError::Convert { property, message, .. } => {
            assert!(message.contains("function"), "{message}");
            property
        }
        SchemaError::Aggregate { errors } if !errors.is_empty() => converted_property(&errors[0]),
        other => panic!("expected a conversion error, got {other:?}"),
    }
}

#[cfg(feature = "file")]
#[test]
fn file_resolution_reports_the_early_imported_callable_first() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", &callable_holder());
    let schema = format!("a: holder@./types.yaml\nb: \"{CALLABLE}\"\n");

    let error = resolve(dir.path(), &schema).expect_err("a function type cannot type a value");

    assert_eq!(converted_property(&error), "a.run", "{error}");
    let legacy = with_legacy_sharing(|| resolve(dir.path(), &schema)).expect_err("the same failure");
    assert_eq!(error.to_string(), legacy.to_string());
}

#[cfg(feature = "file")]
#[test]
fn a_constrained_alias_reports_the_inherited_bound_before_the_use_site_bound() {
    let dir = tempfile::tempdir().expect("tempdir");
    let library = "kind: schema\ntypes:\n  box: \"{ a: string, b: string, c: string }\"\n  big: box(min-keys(2))\n  holder: \"{ inner: big(max-keys(1)) }\"\n";
    write(dir.path(), "types.yaml", library);
    // `holder` is reached once, so its body is stored; the later root
    // property conflicts too.
    let schema = "first: holder@./types.yaml\nsecond: big(max-keys(0))@./types.yaml\n";

    let error = resolve(dir.path(), schema).expect_err("contradictory key bounds");

    let SchemaError::ConstraintConflict { name, constraints, .. } = &error else {
        panic!("expected a constraint conflict, got {error:?}");
    };
    assert_eq!(name, "big", "{error}");
    let authored: Vec<&str> = constraints
        .iter()
        .map(|participant| &library[participant.origin.span.clone().expect("an authored span")])
        .collect();
    assert_eq!(authored, ["min-keys(2)", "max-keys(1)"], "the inherited bound first, then the early use site's");
    let legacy = with_legacy_sharing(|| resolve(dir.path(), schema)).expect_err("the same failure");
    assert_eq!(error.to_string(), legacy.to_string());
}

const EMBEDDED_LIBRARY: &str = "kind: schema\ntypes:\n  holder: \"{ run: function(parameters(x: string); returns(string)) }\"\n";
const EMBEDDED: &[EmbeddedDocument<'static>] = &[EmbeddedDocument { path: "host/types.yaml", text: EMBEDDED_LIBRARY }];

#[test]
fn embedded_preparation_reports_the_early_imported_callable_first() {
    let value = yaml(&format!("a: holder@./types.yaml\nb: \"{CALLABLE}\"\n"));
    let prepare = || prepare_embedded_inline_schema(&value, "host/doc.yaml", EMBEDDED, "host", ShippedSources::NONE);

    let error = prepare().expect_err("a function type cannot type a value");

    assert_eq!(converted_property(&error), "a.run", "{error}");
    assert_eq!(error.to_string(), with_legacy_sharing(prepare).expect_err("the same failure").to_string());
}

/// The facade keeps a lowering failure on the schema and reports it when the
/// schema is prepared.
#[track_caller]
fn unprepared(schema: &SimplifiedSchema) -> std::sync::Arc<SchemaError> {
    match schema.to_json_schema() {
        Err(SimplifiedSchemaError::Unprepared(error)) => error,
        other => panic!("expected the lowering error, got {other:?}"),
    }
}

#[test]
fn the_facade_reports_the_early_local_callable_first() {
    let text = format!("$schema:\n  a: holder\n  b: \"{CALLABLE}\"\ntypes:\n  holder: \"{{ run: {CALLABLE} }}\"\n");

    let schema = SimplifiedSchema::try_from(text.as_str()).expect("the definition loads");

    assert_eq!(converted_property(&unprepared(&schema)), "a.run");
}

#[test]
fn a_facade_selection_reports_the_early_local_callable_first() {
    let text = format!(
        "$schema:\n  x: string\ntypes:\n  holder: \"{{ run: {CALLABLE} }}\"\n  pair: \"{{ first: holder, second: {CALLABLE} }}\"\n"
    );
    let catalog = SimplifiedSchema::try_from(text.as_str()).expect("the definition loads");

    let pair = catalog.select("pair").expect("an object type");

    assert_eq!(converted_property(&unprepared(&pair)), "first.run");
}

#[cfg(feature = "file")]
#[test]
fn a_successful_preparation_is_unchanged() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", "kind: schema\ntypes:\n  thing:\n    a: string\n");

    let resolved = resolve(dir.path(), "x: thing@./types.yaml\n").expect("the schema resolves");

    assert_eq!(resolved.json_schema["properties"]["x"]["anyOf"][1]["$ref"], "#/$defs/thing");
    assert!(resolved.json_schema["$defs"]["thing"].is_object(), "{}", resolved.json_schema);
}

/// Replays are counted, so a success and a failure without a stored
/// candidate are shown to run once.
#[cfg(all(feature = "work-counters", feature = "file"))]
mod replays {
    use simplified_schema::work_counters::{Work, snapshot, source_opens};

    use super::*;

    fn replays_during<T>(run: impl FnOnce() -> T) -> (T, u64) {
        let before = snapshot();
        let outcome = run();
        (outcome, snapshot().since(&before).get(Work::ErrorOrderReplay))
    }

    #[test]
    fn a_successful_preparation_runs_once() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(dir.path(), "types.yaml", "kind: schema\ntypes:\n  thing:\n    a: string\n");

        let (resolved, replays) = replays_during(|| resolve(dir.path(), "x: thing@./types.yaml\n"));

        assert!(resolved.is_ok());
        assert_eq!(replays, 0);
    }

    #[test]
    fn a_failure_without_a_stored_candidate_runs_once() {
        let dir = tempfile::tempdir().expect("tempdir");

        let (error, replays) = replays_during(|| resolve(dir.path(), &format!("a: \"{CALLABLE}\"\n")));

        assert!(error.is_err());
        assert_eq!(replays, 0);
    }

    #[test]
    fn a_failure_with_a_stored_candidate_replays_once_from_the_texts_already_read() {
        let dir = tempfile::tempdir().expect("tempdir");
        write(dir.path(), "types.yaml", &callable_holder());
        let schema = format!("a: holder@./types.yaml\nb: \"{CALLABLE}\"\n");

        let (error, replays) = replays_during(|| resolve(dir.path(), &schema));

        assert_eq!(converted_property(&error.expect_err("a function type")), "a.run");
        assert_eq!(replays, 1);
        assert_eq!(source_opens(&dir.path().join("types.yaml")), 1, "the replay reads the retained text");
    }
}

/// R3-F1.11: the error-order replay reads the file each reference selected
/// in the attempt it replays, so a closer recursive match created after the
/// first selection never decides which error is reported.
#[cfg(feature = "file")]
#[test]
fn the_error_order_replay_keeps_the_recursive_match_the_attempt_selected() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("nested")).expect("nested folder");
    let nested = dir.path().join("nested").join("types.yaml");
    std::fs::write(&nested, callable_holder()).expect("write the nested match");
    let closer = dir.path().join("types.yaml");
    crate::template_replay::create_at_first_open(
        &nested,
        &closer,
        &format!("kind: schema\ntypes:\n  holder: \"{{ other: {CALLABLE} }}\"\n"),
    );
    let schema = format!("a: holder@%types.yaml\nb: \"{CALLABLE}\"\n");

    let error = resolve(dir.path(), &schema).expect_err("a function type cannot type a value");

    assert!(crate::template_replay::created() && closer.is_file(), "the closer match appeared during the attempt");
    assert_eq!(converted_property(&error), "a.run", "{error}");
    // A fresh resolution selects afresh and finds the closer match.
    assert_eq!(converted_property(&resolve(dir.path(), &schema).expect_err("the same failure")), "a.other");
}
