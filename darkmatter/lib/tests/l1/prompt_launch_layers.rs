//! Phase presence across every SimplifiedSchema layer of an effective
//! schema (`EffectiveSchema::validate_for_phase`): the baseline, a schema
//! trigger, a registered host's root union, and the document are each
//! projected to the phase before they are merged, so a requirement a lower
//! layer alone declares is deferred at launch unless it is `eager`, and is
//! required again at completion. A raw JSON Schema layer keeps its authored
//! constraints in both phases.
//!
//! Every file is written into the test's own temporary folder.

use std::collections::HashMap;
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema, ValidationReport};
use serde_json::{Value, json};
use simplified_schema::{SchemaPhase, ValidationProblemCode, parse_yaml_schema};

use crate::host_fixtures::*;

/// A top-level SimplifiedSchema body, as a baseline.
fn baseline(yaml: &str) -> simplified_schema::SchemaRoot {
    let value: serde_yaml_ng::Value = serde_yaml_ng::from_str(yaml).expect("baseline YAML");
    parse_yaml_schema(&value).expect("baseline schema")
}

/// The effective schema of `frontmatter` under `schemas`, in a temporary
/// folder that `schemas` was not built for (it reads no file).
fn effective_with(schemas: &DarkmatterSchemas, frontmatter: &str) -> EffectiveSchema {
    let source: Markdown = format!("---\n{frontmatter}---\nBody.\n").into();
    schemas.effective_for(&source).expect("the schema assembles").expect("a schema applies")
}

fn with_baseline(yaml: &str) -> DarkmatterSchemas {
    let dir = tempfile::tempdir().expect("temp dir");
    DarkmatterSchemas::new(FileResolutionContext::from_snapshot(dir.path(), None, HashMap::new()))
        .with_baseline(baseline(yaml))
        .expect("baseline accepted")
}

fn judge(effective: &EffectiveSchema, instance: &Value, phase: SchemaPhase) -> ValidationReport {
    effective.validate_for_phase(instance, phase).expect("the phase projection assembles")
}

/// The properties `report` says are missing, sorted.
fn missing(report: &ValidationReport) -> Vec<String> {
    let mut names: Vec<String> = report
        .problems
        .iter()
        .filter(|problem| problem.code == ValidationProblemCode::MissingRequired)
        .filter_map(|problem| problem.property.clone())
        .collect();
    names.sort();
    names
}

/// A schema trigger in `work/schemas/` matching `track`, declaring `payload`
/// (an indented `$schema` body), and the effective schema of the document
/// `work/doc.md` holding `frontmatter`.
fn with_trigger(payload: &str, frontmatter: &str) -> EffectiveSchema {
    let fixture = Fixture::new();
    fixture.write("work/schemas/track.yaml", &format!("kind: schema-trigger\nmatch:\n  track: string(required)\n$schema:\n{payload}"));
    with_trigger_in(&fixture, frontmatter)
}

fn with_trigger_in(fixture: &Fixture, frontmatter: &str) -> EffectiveSchema {
    let (markdown, context) = fixture.document(&fixture.repository(None), "work/doc.md", &format!("---\ntrack: x\n{frontmatter}---\nBody.\n"));
    DarkmatterSchemas::new(context)
        .with_trigger_discovery()
        .expect("discovery")
        .effective_for(&markdown)
        .expect("the schema assembles")
        .expect("a schema applies")
}

// ── baseline ────────────────────────────────────────────────────────────────

#[test]
fn prompt_launch_baseline_only_requirement_is_deferred_until_completion() {
    let schemas = with_baseline("owner: string(required)\nticket: string(required; eager)\n");
    for frontmatter in ["$schema:\n  title: string\n", "title: Plain\n"] {
        let effective = effective_with(&schemas, frontmatter);
        assert!(judge(&effective, &json!({ "ticket": "t" }), SchemaPhase::Launch).valid, "{frontmatter}");
        assert_eq!(missing(&judge(&effective, &json!({ "ticket": "t" }), SchemaPhase::Completion)), ["owner"], "{frontmatter}");
        assert_eq!(missing(&judge(&effective, &json!({}), SchemaPhase::Launch)), ["ticket"], "{frontmatter}: eager gates launch");
        assert!(judge(&effective, &json!({ "owner": "o", "ticket": "t" }), SchemaPhase::Completion).valid, "{frontmatter}");
    }
}

#[test]
fn prompt_launch_baseline_supplied_value_is_still_type_checked() {
    let effective = effective_with(&with_baseline("owner: string(required)\n"), "title: Plain\n");
    for phase in [SchemaPhase::Launch, SchemaPhase::Completion] {
        assert!(!judge(&effective, &json!({ "owner": [1] }), phase).valid, "{phase:?}");
    }
}

// ── trigger ─────────────────────────────────────────────────────────────────

#[test]
fn prompt_launch_trigger_only_requirement_is_deferred_until_completion() {
    let effective = with_trigger("  owner: string(required)\n  ticket: string(required; eager)\n", "");
    let supplied = json!({ "track": "x", "ticket": "t" });
    assert!(judge(&effective, &supplied, SchemaPhase::Launch).valid);
    assert_eq!(missing(&judge(&effective, &supplied, SchemaPhase::Completion)), ["owner"]);
    assert_eq!(missing(&judge(&effective, &json!({ "track": "x" }), SchemaPhase::Launch)), ["ticket"]);
}

// ── precedence ──────────────────────────────────────────────────────────────

#[test]
fn prompt_launch_higher_layer_redeclaration_wins() {
    let schemas = with_baseline("owner: string(required)\nticket: string(required; eager)\n");
    let effective = effective_with(&schemas, "$schema:\n  owner: string(required; eager)\n  ticket: string\n");
    assert_eq!(missing(&judge(&effective, &json!({}), SchemaPhase::Launch)), ["owner"], "the document makes `owner` eager");
    assert!(judge(&effective, &json!({ "owner": "o" }), SchemaPhase::Completion).valid, "the document makes `ticket` optional");

    let effective = with_trigger("  owner: string(required; eager)\n", "$schema:\n  owner: string(required)\n");
    assert!(judge(&effective, &json!({ "track": "x" }), SchemaPhase::Launch).valid, "the document's non-eager `owner` wins");
    assert_eq!(missing(&judge(&effective, &json!({ "track": "x" }), SchemaPhase::Completion)), ["owner"]);
}

// ── eager files and defaults ────────────────────────────────────────────────

#[test]
fn prompt_launch_eager_file_from_a_trigger_keeps_its_phase_behavior() {
    let fixture = Fixture::new();
    fixture.write("work/spec.md", "# Spec\n");
    fixture.write("work/schemas/track.yaml", "kind: schema-trigger\nmatch:\n  track: string(required)\n$schema:\n  spec: file(required; eager)\n");
    let effective = with_trigger_in(&fixture, "");
    assert_eq!(missing(&judge(&effective, &json!({ "track": "x" }), SchemaPhase::Launch)), ["spec"]);
    assert!(judge(&effective, &json!({ "track": "x", "spec": "spec.md" }), SchemaPhase::Launch).valid);
    let absent_file = json!({ "track": "x", "spec": "missing.md" });
    assert!(!effective.validate(&absent_file).valid, "unphased validation probes the file");
    assert!(judge(&effective, &absent_file, SchemaPhase::Launch).valid, "phase validation stays passive");
}

#[test]
fn prompt_launch_baseline_defaults_still_apply() {
    let effective = effective_with(&with_baseline("mode: string(required; default(fast))\n"), "title: Plain\n");
    for phase in [SchemaPhase::Launch, SchemaPhase::Completion] {
        let report = judge(&effective, &json!({}), phase);
        assert!(report.valid, "{phase:?}: {:?}", report.problems);
        assert_eq!(
            report.defaults.iter().map(|applied| (applied.path.to_string(), applied.value.clone())).collect::<Vec<_>>(),
            [("mode".to_string(), json!("fast"))],
            "{phase:?}",
        );
    }
}

// ── generated ───────────────────────────────────────────────────────────────

#[test]
fn prompt_launch_generated_eager_requirement_is_exempt_until_completion() {
    let declaration = "stamp: string(generated; eager; required)\n";
    let from_document = effective_with(&with_baseline("title: string\n"), &format!("$schema:\n  {declaration}"));
    let from_baseline = effective_with(&with_baseline(declaration), "title: Plain\n");
    for effective in [from_document, from_baseline] {
        assert!(judge(&effective, &json!({}), SchemaPhase::Launch).valid);
        assert_eq!(missing(&judge(&effective, &json!({}), SchemaPhase::Completion)), ["stamp"]);
    }
}

// ── nested definitions ──────────────────────────────────────────────────────

#[test]
fn prompt_launch_nested_definition_requirement_in_a_trigger_follows_the_phase() {
    let fixture = Fixture::new();
    fixture.write("work/lib/types.yaml", "kind: schema\ntypes:\n  Meta:\n    id: string(required; eager)\n    note: string(required)\n");
    fixture.write(
        "work/schemas/track.yaml",
        "kind: schema-trigger\nmatch:\n  track: string(required)\n$schema:\n  meta: Meta@../lib/types.yaml\n",
    );
    let effective = with_trigger_in(&fixture, "");
    let partial = json!({ "track": "x", "meta": { "id": "i" } });
    assert!(judge(&effective, &partial, SchemaPhase::Launch).valid, "{:?}", judge(&effective, &partial, SchemaPhase::Launch).problems);
    assert_eq!(missing(&judge(&effective, &partial, SchemaPhase::Completion)), ["note"]);
    assert_eq!(missing(&judge(&effective, &json!({ "track": "x", "meta": {} }), SchemaPhase::Launch)), ["id"]);
}

// ── registered root unions ──────────────────────────────────────────────────

#[test]
fn prompt_launch_registered_root_union_and_document_union_follow_the_phase() {
    let union = "kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n    - prompt: string(required)\n      sections: null\n    - sections: object(required)\n      prompt: null\n";
    let fixture = Fixture::new();
    fixture.install_bundle("host", &Bundle::acme().with_file("schemas/a.yaml", union));
    let hosts = fixture.hosts(&["../host/darkmatter-host.yaml"]);
    assert!(hosts.diagnostics().is_empty(), "the bundle loads: {:#?}", hosts.diagnostics());
    let document = "---\nteam: core\n$schema:\n  - x: string(required; eager)\n  - y: number(required)\n---\nBody.\n";
    let (markdown, context) = fixture.document(&fixture.context(), "work/doc.md", document);
    let effective = DarkmatterSchemas::new(context)
        .with_registered_hosts(Arc::clone(&hosts))
        .effective_for(&markdown)
        .expect("the schema assembles")
        .expect("a schema applies");
    assert_eq!(effective.json_schema["anyOf"].as_array().map(Vec::len), Some(4), "host arm × document arm");

    let bare = json!({ "team": "core" });
    assert!(judge(&effective, &bare, SchemaPhase::Launch).valid, "{:?}", judge(&effective, &bare, SchemaPhase::Launch).problems);
    assert!(!judge(&effective, &bare, SchemaPhase::Completion).valid);
    assert!(!judge(&effective, &json!({ "team": "core", "y": "three" }), SchemaPhase::Launch).valid, "a supplied `y` is typed");
    assert!(judge(&effective, &json!({ "team": "core", "prompt": "hi", "y": 3 }), SchemaPhase::Completion).valid);
}

// ── raw JSON Schema ─────────────────────────────────────────────────────────

#[test]
fn prompt_launch_raw_baseline_keeps_its_requirement() {
    let dir = tempfile::tempdir().expect("temp dir");
    let schemas = DarkmatterSchemas::new(FileResolutionContext::from_snapshot(dir.path(), None, HashMap::new()))
        .with_baseline_json_schema(json!({
            "type": "object",
            "required": ["legacy"],
            "properties": { "legacy": { "type": "string" } },
        }))
        .expect("raw baseline accepted");
    let effective = effective_with(&schemas, "$schema:\n  title: string(required)\n");
    assert_eq!(missing(&judge(&effective, &json!({}), SchemaPhase::Launch)), ["legacy"]);
    assert_eq!(missing(&judge(&effective, &json!({}), SchemaPhase::Completion)), ["legacy", "title"]);
}

// ── identities ──────────────────────────────────────────────────────────────

/// Two baselines (and two trigger payloads) whose JSON Schema is identical,
/// since `eager` changes no keyword of a string, differ only in their launch
/// projection. Judged alternately in one process, each keeps its own
/// launch verdict: the projected layers are part of the identity.
#[test]
fn prompt_launch_identities_include_the_projected_layers() {
    let deferred = effective_with(&with_baseline("owner: string(required)\n"), "title: Plain\n");
    let gated = effective_with(&with_baseline("owner: string(required; eager)\n"), "title: Plain\n");
    assert_eq!(deferred.json_schema, gated.json_schema, "the unphased schemas are equal");
    let deferred_trigger = with_trigger("  owner: string(required)\n", "");
    let gated_trigger = with_trigger("  owner: string(required; eager)\n", "");
    for _ in 0..2 {
        assert!(judge(&deferred, &json!({}), SchemaPhase::Launch).valid);
        assert!(!judge(&gated, &json!({}), SchemaPhase::Launch).valid);
        assert!(!judge(&deferred, &json!({}), SchemaPhase::Completion).valid, "completion differs from launch");
        assert!(judge(&deferred_trigger, &json!({ "track": "x" }), SchemaPhase::Launch).valid);
        assert!(!judge(&gated_trigger, &json!({ "track": "x" }), SchemaPhase::Launch).valid);
    }
}

// ── document roots beyond a simple object ───────────────────────────────────

/// The near-miss keys `report` advises on, sorted.
fn advised(report: &ValidationReport) -> Vec<String> {
    let mut keys: Vec<String> = report.key_advice.iter().filter_map(|advice| advice.offending_property.clone()).collect();
    keys.sort();
    keys
}

/// A document root with a pattern key and `$advise-unknown-keys` (a
/// schema-valued `additionalProperties` once lowered) projects at every
/// phase: its declared presence follows the phase, and the pattern governs
/// the keys it does not declare as it does unphased.
#[test]
fn prompt_launch_document_pattern_key_root_projects_at_every_phase() {
    let schemas = with_baseline("owner: string(required)\n");
    let open = effective_with(
        &schemas,
        "$schema:\n  prompt: string(required)\n  \"<string>\": unknown\n  $advise-unknown-keys: [agent]\n",
    );
    let instance = json!({ "promt": "x", "agent": "goose", "colour": "blue" });
    let unphased = open.validate(&instance);
    assert_eq!(missing(&unphased), ["owner", "prompt"], "unphased: {:?}", unphased.problems);
    assert_eq!(advised(&unphased), ["promt"], "unphased");
    let launch = judge(&open, &instance, SchemaPhase::Launch);
    assert!(launch.valid, "{:?}", launch.problems);
    assert_eq!(advised(&launch), ["promt"], "the same advice at launch");
    assert_eq!(missing(&judge(&open, &instance, SchemaPhase::Completion)), ["owner", "prompt"]);

    let typed = effective_with(&schemas, "$schema:\n  prompt: string(required; eager)\n  \"<string>\": number\n");
    let stray = json!({ "prompt": "p", "count": "three" });
    assert!(!typed.validate(&stray).valid, "unphased, the pattern types an undeclared key");
    for phase in [SchemaPhase::Launch, SchemaPhase::Completion] {
        assert!(!judge(&typed, &stray, phase).valid, "{phase:?}: the pattern still types an undeclared key");
        assert!(judge(&typed, &json!({ "prompt": "p", "owner": "o", "count": 3 }), phase).valid, "{phase:?}");
    }
    assert_eq!(missing(&judge(&typed, &json!({ "count": 3 }), SchemaPhase::Launch)), ["prompt"]);
}

/// The same pattern-key root with no baseline, so the document is the only
/// layer.
#[test]
fn prompt_launch_lone_document_pattern_key_root_projects() {
    let dir = tempfile::tempdir().expect("temp dir");
    let schemas = DarkmatterSchemas::new(FileResolutionContext::from_snapshot(dir.path(), None, HashMap::new()));
    let effective = effective_with(&schemas, "$schema:\n  prompt: string(required)\n  \"<string>\": unknown\n");
    assert!(judge(&effective, &json!({ "colour": "blue" }), SchemaPhase::Launch).valid);
    assert_eq!(missing(&judge(&effective, &json!({ "colour": "blue" }), SchemaPhase::Completion)), ["prompt"]);
}

/// A document root union whose arms hold pattern keys projects arm by arm.
#[test]
fn prompt_launch_document_union_with_pattern_keys_projects() {
    let schemas = with_baseline("owner: string\n");
    let effective = effective_with(
        &schemas,
        "$schema:\n  - x: string(required; eager)\n    \"<string>\": unknown\n  - y: number(required)\n    \"<string>\": string\n",
    );
    assert!(judge(&effective, &json!({ "z": 1 }), SchemaPhase::Launch).valid, "the second arm defers `y`, and `z` is unknown to the first");
    assert!(!judge(&effective, &json!({ "z": 1 }), SchemaPhase::Completion).valid);
    assert!(judge(&effective, &json!({ "x": "a", "z": 1 }), SchemaPhase::Completion).valid);
    assert!(judge(&effective, &json!({ "y": 2, "z": "s" }), SchemaPhase::Completion).valid);
}

/// A document root composed with `$extends` from a type with a pattern key
/// projects the composed declarations.
#[test]
fn prompt_launch_extended_document_root_projects() {
    let fixture = Fixture::new();
    fixture.write("work/types.yaml", "kind: schema\ntypes:\n  base:\n    owner: string(required)\n    \"<string>\": unknown\n");
    let (markdown, context) = fixture.document(
        &fixture.repository(None),
        "work/doc.md",
        "---\n$schema:\n  $extends: base@./types.yaml\n  prompt: string(required; eager)\n---\nBody.\n",
    );
    let effective = DarkmatterSchemas::new(context).effective_for(&markdown).expect("the schema assembles").expect("a schema applies");
    assert_eq!(missing(&judge(&effective, &json!({ "extra": 1 }), SchemaPhase::Launch)), ["prompt"]);
    assert_eq!(missing(&judge(&effective, &json!({ "extra": 1 }), SchemaPhase::Completion)), ["owner", "prompt"]);
}

/// A closed document root with a prefix pattern key (`patternProperties`)
/// keeps its unphased verdict on undeclared keys at every phase.
#[test]
fn prompt_launch_closed_document_root_with_pattern_keys_projects() {
    let effective = effective_with(
        &with_baseline("owner: string\n"),
        "$schema:\n  prompt: string(required)\n  \"<starting::x->\": number\n  $constraints: { closed: true }\n",
    );
    for instance in [
        json!({ "prompt": "p", "x-count": 3 }),
        json!({ "prompt": "p", "x-count": "three" }),
        json!({ "prompt": "p", "stray": 1 }),
        json!({ "prompt": "p", "owner": "o" }),
    ] {
        let unphased = effective.validate(&instance).valid;
        for phase in [SchemaPhase::Launch, SchemaPhase::Completion] {
            assert_eq!(judge(&effective, &instance, phase).valid, unphased, "{phase:?}: {instance}");
        }
    }
    assert!(judge(&effective, &json!({}), SchemaPhase::Launch).valid);
    assert_eq!(missing(&judge(&effective, &json!({}), SchemaPhase::Completion)), ["prompt"]);
}

/// A root pattern key reaches a phase projection only through the document:
/// a baseline or schema trigger declaring one is refused before any phase,
/// unphased included, since a lower layer must be a simple object.
#[test]
fn prompt_launch_lower_layer_pattern_key_root_is_refused_before_any_phase() {
    let dir = tempfile::tempdir().expect("temp dir");
    let refused = DarkmatterSchemas::new(FileResolutionContext::from_snapshot(dir.path(), None, HashMap::new()))
        .with_baseline(baseline("owner: string(required)\n\"<string>\": unknown\n"));
    assert!(refused.is_err(), "a pattern-key baseline is refused");

    let fixture = Fixture::new();
    fixture.write(
        "work/schemas/track.yaml",
        "kind: schema-trigger\nmatch:\n  track: string(required)\n$schema:\n  owner: string(required)\n  \"<string>\": unknown\n",
    );
    let (markdown, context) = fixture.document(&fixture.repository(None), "work/doc.md", "---\ntrack: x\n---\nBody.\n");
    let effective = DarkmatterSchemas::new(context).with_trigger_discovery().expect("discovery").effective_for(&markdown);
    assert!(matches!(effective, Ok(None)), "a pattern-key trigger is skipped, so no layer applies");
}
