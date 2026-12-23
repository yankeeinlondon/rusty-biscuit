//! What Darkmatter's built-in schema sources prepare to, pinned so that
//! moving or rewriting those sources cannot change it unnoticed: the document
//! baseline, every global's declaration, and the verdicts they give.
//!
//! Each golden under `tests/fixtures/registration_baseline/` is
//! pretty-printed JSON, compared as text so declaration order counts. A
//! golden never names a source file, and holds a very large lowering as a
//! digest. The permission defaults' golden,
//! `permission_defaults.json`, is compared beside the checker that resolves
//! them (`src/config/widening.rs`).
//!
//! `DARKMATTER_BLESS_REGISTRATION_BASELINE=1` rewrites the goldens instead of
//! comparing. That is legitimate only for an intended change to what a
//! declaration accepts or says, never for a change of layout.

use std::path::Path;

use darkmatter::lifecycle::md_host;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{Availability, RootClass};
use darkmatter::markdown::schemas::catalog::{GlobalCatalog, GlobalDeclaration};
use darkmatter::markdown::schemas::{DarkmatterSchemas, darkmatter_base_json_schema, darkmatter_base_schema};
use serde_json::{Value, json};
use simplified_schema::resolve::substitute_acyclic_definitions;
use simplified_schema::{SchemaRoot, SchemaShape, to_json_schema, to_json_schema_with_definitions};

use crate::request_support::context_at;

const BLESS_VARIABLE: &str = "DARKMATTER_BLESS_REGISTRATION_BASELINE";

/// The largest compact lowering a golden holds in full.
const FULL_LIMIT: usize = 128 * 1024;

fn check_golden(path: &Path, value: &Value) {
    let mut actual = serde_json::to_string_pretty(value).expect("a JSON value serializes");
    actual.push('\n');
    for source in ["darkmatter/schemas", "darkmatter/registration", "partials/"] {
        assert!(!actual.contains(source), "the golden `{}` would name a source file: {source}", path.display());
    }
    if std::env::var(BLESS_VARIABLE).is_ok_and(|value| value == "1") {
        std::fs::create_dir_all(path.parent().expect("a golden's directory")).expect("golden directory");
        std::fs::write(path, actual).expect("bless the golden");
        return;
    }
    let golden = std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{}: {error}; {BLESS_VARIABLE}=1 writes it", path.display()));
    if let Some((line, (golden, actual))) =
        golden.lines().zip(actual.lines()).enumerate().find(|(_, (golden, actual))| golden != actual)
    {
        panic!("{} changed at line {}:\n golden: {golden}\n actual: {actual}", path.display(), line + 1);
    }
    assert_eq!(golden.len(), actual.len(), "{} changed length", path.display());
}

/// `lowered`, or its length and digest when it is too large to commit. The
/// expanded `fm` is megabytes; `document_baseline.json` holds the same
/// declarations in full with their shared types stored once.
fn pinned(lowered: Value) -> Value {
    let compact = serde_json::to_string(&lowered).expect("a JSON value serializes");
    if compact.len() <= FULL_LIMIT {
        return lowered;
    }
    json!({ "compact-bytes": compact.len(), "compact-blake3": biscuit_hash::blake3_hash(&compact) })
}

fn single_property(declaration: &GlobalDeclaration) -> SchemaRoot {
    // Expanded, so the golden does not pin which shared types the resolver
    // chooses to store.
    let definition = substitute_acyclic_definitions(declaration.definition(), declaration.definitions());
    let mut shape = SchemaShape::default();
    shape.properties.insert(declaration.name().to_string(), definition);
    SchemaRoot::Single(shape)
}

/// `name`'s declaration and which of `md`'s events may read it.
fn global(name: &str) -> Value {
    let catalog = GlobalCatalog::darkmatter();
    let declaration = catalog.global(name).unwrap_or_else(|| panic!("`{name}` is declared"));
    let lowered =
        to_json_schema_with_definitions(&single_property(declaration), declaration.definitions()).expect("lowers");
    let registry = md_host::registry();
    let availability: serde_json::Map<String, Value> = registry
        .authored_event_keys()
        .into_iter()
        .map(|event| {
            let id = registry.id(event).expect("a listed event key names an event");
            let class = match registry.globals(id).classify_root(name) {
                RootClass::Namespace => "namespace".to_string(),
                RootClass::Global(Availability::Unavailable(reason)) => format!("unavailable: {reason}"),
                RootClass::Global(availability) => availability.to_string(),
                RootClass::Document => "document".to_string(),
            };
            (event.to_string(), Value::String(class))
        })
        .collect();
    json!({
        "name": declaration.name(),
        "description": declaration.description(),
        "definition": pinned(lowered),
        "availability": availability,
    })
}

/// One document's verdict. Sources and positions are left out: they are
/// about where a declaration is, not what it accepts.
fn verdict(api: &DarkmatterSchemas, frontmatter: &str) -> Value {
    let report = api
        .validate(&Markdown::from(format!("---\n{frontmatter}\n---\nBody\n").as_str()))
        .unwrap_or_else(|error| panic!("`{frontmatter}` validates: {error:?}"));
    let problems: Vec<Value> = report
        .problems
        .iter()
        .map(|problem| {
            json!({
                "path": problem.path,
                "code": format!("{:?}", problem.code),
                "property": problem.property,
                "message": problem.message,
                "description": problem.description,
            })
        })
        .collect();
    let defaults: Vec<Value> = report
        .defaults
        .iter()
        .map(|default| json!({ "path": default.path.segments(), "value": default.value }))
        .collect();
    json!({ "frontmatter": frontmatter, "valid": report.valid, "problems": problems, "defaults": defaults })
}

#[test]
fn the_catalog_declares_the_goldens_globals_in_order() {
    let names: Vec<_> = GlobalCatalog::darkmatter().globals().map(GlobalDeclaration::name).collect();
    assert_eq!(names, ["fm", "ctx", "current", "env", "err", "timing"]);
}

#[test]
fn the_document_baseline_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/document_baseline.json");
    check_golden(
        &path,
        &json!({
            "shared": darkmatter_base_json_schema(),
            "definition-free": pinned(to_json_schema(&darkmatter_base_schema()).expect("lowers")),
        }),
    );
}

#[test]
fn the_fm_global_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/fm.json");
    check_golden(&path, &global("fm"));
}

#[test]
fn the_ctx_global_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/ctx.json");
    check_golden(&path, &global("ctx"));
}

#[test]
fn the_current_global_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/current.json");
    check_golden(&path, &global("current"));
}

#[test]
fn the_env_global_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/env.json");
    check_golden(&path, &global("env"));
}

#[test]
fn the_err_global_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/err.json");
    check_golden(&path, &global("err"));
}

#[test]
fn the_timing_global_is_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/timing.json");
    check_golden(&path, &global("timing"));
}

/// Documents judged by the built-in baseline, and `env` values judged by the
/// `env` declaration alone (a document never supplies the global, so the
/// baseline says nothing about it).
#[test]
fn the_validation_verdicts_are_unchanged() {
    let dir = tempfile::tempdir().expect("temp dir");
    let baseline = DarkmatterSchemas::new(context_at(dir.path()))
        .with_darkmatter_baseline_json_schema()
        .expect("the built-in baseline");
    let documents = [
        "title: Plain",
        "unknown_key: kept",
        "title: 12",
        "title: null",
        "tags: [a, b]",
        "tags: [a, [b]]",
        "draft: maybe",
        "last_updated: 2026-12-05",
        "last_updated: yesterday",
        "content_policy: []",
        "content_policy: [Evergreen]",
        "metadata: { any: [1, { deep: true }] }",
        "metadata: text",
        // `hash.kind` defaults in the longhand form only.
        "hash: 0123456789abcdef-0123456789abcdef",
        "hash: { value: abc }",
        "hash: { kind: null, value: abc }",
        "hash: { kind: body, value: abc }",
        "hash: { kind: other, value: abc }",
        // `default(null)` never adds a key.
        "prologue: null",
        "prologue: ./intro.md",
        "epilogue: [./a.md, ./b.md]",
        "epilogue: { file: ./a.md }",
        "style: { page: 12 }",
        "style: {}",
        "ctx: { note: authored }",
        "initialize: [{ info: hello }]",
        "failed: [{ shell: 12 }]",
        "cancelled: text",
        // A document's own `env` is an ordinary undeclared property.
        "env: { ANY_NAME: 1 }",
        "env: text",
    ];
    let env = GlobalCatalog::darkmatter().global("env").expect("env");
    let env = DarkmatterSchemas::new(context_at(dir.path())).with_baseline(single_property(env)).expect("env lowers");
    let env_values = [
        "title: no env at all",
        "env: {}",
        "env: { HOME: /home/me, lower-case: text, 'with space': text }",
        "env: { NUMBER: 1, LIST: [1, two], NESTED: { deep: true }, NOTHING: null }",
        "env: null",
        "env: text",
        "env: [HOME]",
    ];
    let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/registration_baseline/verdicts.json");
    check_golden(
        &path,
        &json!({
            "baseline": documents.map(|document| verdict(&baseline, document)),
            "env": env_values.map(|document| verdict(&env, document)),
        }),
    );
}
