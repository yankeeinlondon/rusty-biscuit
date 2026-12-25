//! Launch placeholders of an agent prompt: a top-level `null` the document
//! itself wrote for a required SimplifiedSchema property whose type rejects
//! `null` is absent at launch (`EffectiveSchema::validate_prompt_launch`, and
//! compose under `ComposeOptions::with_prompt_launch_validation`), while the
//! completion contract still requires a value. A `null` a caller supplied
//! keeps its type check.
//!
//! Every file is written into the test's own temporary folder.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::setters::{SetterPlan, TokenClass, classify_token};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema, PromptLaunchReport};
use serde_json::{Value, json};
use simplified_schema::{PositionMap, SchemaPhase, ValidationProblem, ValidationProblemCode, ValidationProblemKind};
use tempfile::TempDir;

use crate::host_fixtures::Fixture;

fn keys(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

fn schemas_in(dir: &Path) -> DarkmatterSchemas {
    DarkmatterSchemas::new(FileResolutionContext::from_snapshot(dir, None, HashMap::new()))
}

/// The effective schema of a document holding `frontmatter`.
fn effective_with(schemas: &DarkmatterSchemas, frontmatter: &str) -> EffectiveSchema {
    let source: Markdown = format!("---\n{frontmatter}---\nBody.\n").into();
    schemas.effective_for(&source).expect("the schema assembles").expect("a schema applies")
}

fn effective(frontmatter: &str) -> EffectiveSchema {
    let dir = TempDir::new().expect("temp dir");
    effective_with(&schemas_in(dir.path()), frontmatter)
}

fn launch(effective: &EffectiveSchema, instance: &Value, authored: &[&str]) -> PromptLaunchReport {
    effective.validate_prompt_launch(instance, &keys(authored), &PositionMap::new()).expect("the launch projection assembles")
}

/// The problems at top-level `key` itself (a type failure of its value).
fn at<'r>(problems: &'r [ValidationProblem], key: &str) -> Vec<&'r ValidationProblem> {
    problems.iter().filter(|problem| problem.instance_path.segments() == [key]).collect()
}

fn missing(problems: &[ValidationProblem]) -> Vec<String> {
    problems
        .iter()
        .filter(|problem| problem.code == ValidationProblemCode::MissingRequired && problem.instance_path.is_empty())
        .filter_map(|problem| problem.property.clone())
        .collect()
}

// ── literal placeholders ────────────────────────────────────────────────────

#[test]
fn prompt_launch_literal_null_for_a_deferred_property_is_a_placeholder() {
    let effective = effective("$schema:\n  owner: string(required)\n");
    let instance = json!({ "owner": null });

    let judged = launch(&effective, &instance, &["owner"]);

    assert!(judged.report.valid, "{:?}", judged.report.problems);
    assert_eq!(judged.placeholders, keys(&["owner"]));
    assert_eq!(instance, json!({ "owner": null }), "the working value keeps its null");
    let completion = effective.validate_for_phase(&instance, SchemaPhase::Completion).expect("completion assembles");
    assert!(!completion.valid, "completion still requires a string");
    assert!(!at(&completion.problems, "owner").is_empty(), "{:?}", completion.problems);
}

#[test]
fn prompt_launch_eager_placeholder_is_reported_missing_not_mistyped() {
    let effective = effective("$schema:\n  owner: string(required; eager)\n");

    let judged = launch(&effective, &json!({ "owner": null }), &["owner"]);

    assert!(!judged.report.valid);
    assert_eq!(judged.placeholders, keys(&["owner"]));
    assert_eq!(missing(&judged.report.problems), ["owner"]);
    assert!(judged.report.problems.iter().all(|problem| problem.kind == ValidationProblemKind::Missing));
    assert!(at(&judged.report.problems, "owner").is_empty(), "no type failure: {:?}", judged.report.problems);
}

#[test]
fn prompt_launch_null_the_document_did_not_author_keeps_its_type_check() {
    let effective = effective("$schema:\n  owner: string(required)\n");

    let judged = launch(&effective, &json!({ "owner": null }), &[]);

    assert!(judged.placeholders.is_empty());
    assert!(!judged.report.valid);
    assert!(!at(&judged.report.problems, "owner").is_empty(), "{:?}", judged.report.problems);
}

#[test]
fn prompt_launch_pending_template_is_never_a_placeholder() {
    let effective = effective("$schema:\n  owner: string(required)\n");
    let instance = json!({ "owner": "{{ later }}" });

    let launch_view = effective.prompt_launch_instance(&instance, &keys(&["owner"]));

    assert!(launch_view.placeholders.is_empty());
    assert_eq!(launch_view.candidate, instance);
}

// ── nullable declarations and root unions ───────────────────────────────────

#[test]
fn prompt_launch_null_a_required_type_accepts_is_kept_as_a_value() {
    let effective = effective("$schema:\n  owner: unknown(required)\n");

    let judged = launch(&effective, &json!({ "owner": null }), &["owner"]);

    assert!(judged.placeholders.is_empty());
    assert!(judged.report.valid, "{:?}", judged.report.problems);
}

const UNION: &str = "$schema:\n  - kind: literal(a)\n    owner: string(required)\n  - kind: literal(b)\n    owner: unknown(required)\n";

#[test]
fn prompt_launch_unknown_discriminator_keeps_a_null_an_arm_accepts() {
    let effective = effective(UNION);

    let judged = launch(&effective, &json!({ "owner": null }), &["owner"]);

    assert!(judged.placeholders.is_empty(), "arm `b` admits the null");
    assert!(judged.report.valid, "{:?}", judged.report.problems);
}

#[test]
fn prompt_launch_unknown_discriminator_makes_a_placeholder_every_arm_rejects() {
    let effective =
        effective("$schema:\n  - kind: literal(a)\n    owner: string(required)\n  - kind: literal(b)\n    owner: number(required)\n");

    let judged = launch(&effective, &json!({ "owner": null }), &["owner"]);

    assert_eq!(judged.placeholders, keys(&["owner"]));
    assert!(judged.report.valid, "{:?}", judged.report.problems);
}

#[test]
fn prompt_launch_known_discriminator_excludes_the_other_arms() {
    let effective = effective(UNION);

    let selected_a = launch(&effective, &json!({ "kind": "a", "owner": null }), &["kind", "owner"]);
    assert_eq!(selected_a.placeholders, keys(&["owner"]), "arm `b` no longer applies");
    assert!(selected_a.report.valid, "{:?}", selected_a.report.problems);

    let selected_b = launch(&effective, &json!({ "kind": "b", "owner": null }), &["kind", "owner"]);
    assert!(selected_b.placeholders.is_empty(), "arm `b` admits the null");
    assert!(selected_b.report.valid, "{:?}", selected_b.report.problems);
}

#[test]
fn prompt_launch_placeholder_discriminator_does_not_exclude_an_arm() {
    let effective = effective(
        "$schema:\n  - kind: literal(a; required)\n    owner: string(required)\n  - kind: literal(b; required)\n    owner: unknown(required)\n",
    );

    let launch_view = effective.prompt_launch_instance(&json!({ "kind": null, "owner": null }), &keys(&["kind", "owner"]));

    assert!(!launch_view.placeholders.contains("owner"), "arm `b` still applies and admits the null");
}

// ── defaults, nesting, raw layers ───────────────────────────────────────────

#[test]
fn prompt_launch_default_fills_the_null_before_placeholders_are_found() {
    let effective = effective("$schema:\n  owner: string(required; default(alice))\n");

    let judged = launch(&effective, &json!({ "owner": null }), &["owner"]);

    assert!(judged.placeholders.is_empty());
    assert!(judged.report.valid, "{:?}", judged.report.problems);
    assert_eq!(
        judged.report.defaults.iter().map(|applied| (applied.path.to_string(), applied.value.clone())).collect::<Vec<_>>(),
        [("owner".to_string(), json!("alice"))],
    );
}

#[test]
fn prompt_launch_nested_null_remains_a_type_failure() {
    let effective = effective("$schema:\n  meta:\n    id: string(required)\n");

    let judged = launch(&effective, &json!({ "meta": { "id": null } }), &["meta"]);

    assert!(judged.placeholders.is_empty());
    assert!(!judged.report.valid);
    assert!(
        judged.report.problems.iter().any(|problem| problem.instance_path.segments() == ["meta", "id"]),
        "{:?}",
        judged.report.problems
    );
}

#[test]
fn prompt_launch_raw_json_schema_declaration_has_no_placeholder() {
    let dir = TempDir::new().expect("temp dir");
    let schemas = schemas_in(dir.path())
        .with_baseline_json_schema(json!({
            "type": "object",
            "required": ["owner"],
            "properties": { "owner": { "type": "string" } },
        }))
        .expect("raw baseline accepted");
    let effective = effective_with(&schemas, "title: Plain\n");

    let judged = launch(&effective, &json!({ "owner": null }), &["owner"]);

    assert!(judged.placeholders.is_empty());
    assert!(!judged.report.valid);
    assert!(!at(&judged.report.problems, "owner").is_empty(), "{:?}", judged.report.problems);
}

// ── eager files ─────────────────────────────────────────────────────────────

#[test]
fn prompt_launch_missing_eager_file_still_fails_the_canonical_candidate() {
    let fixture = Fixture::new();
    fixture.write("work/spec.md", "# Spec\n");
    let (markdown, context) =
        fixture.document(&fixture.repository(None), "work/doc.md", "---\n$schema:\n  spec: file(eager)\n---\nBody.\n");
    let effective = DarkmatterSchemas::new(context)
        .effective_for(&markdown)
        .expect("the schema assembles")
        .expect("a schema applies");
    let absent = json!({ "spec": "missing.md" });

    assert!(!launch(&effective, &absent, &["spec"]).report.valid, "the launch candidate probes the file");
    assert!(launch(&effective, &json!({ "spec": "spec.md" }), &["spec"]).report.valid);
    assert!(
        effective.validate_for_phase(&absent, SchemaPhase::Launch).expect("launch assembles").valid,
        "the passive phase candidate does not"
    );
}

// ── compose ─────────────────────────────────────────────────────────────────

const DEFERRED: &str = "$schema:\n  owner: string(required)\n";

fn compose(
    dir: &TempDir,
    document: &str,
    options: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> Result<Markdown, MarkdownError> {
    let path = dir.path().join("doc.md");
    std::fs::write(&path, document).unwrap();
    let base = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), "")).with_source_file(&path);
    let request = crate::request_support::request(options(base));
    Markdown::try_from(path.as_path()).unwrap().compose_with(&request).map(|(composed, _)| composed)
}

type Configure = fn(ComposeOptions) -> ComposeOptions;

fn setter_plan(token: &str) -> SetterPlan {
    match classify_token(token) {
        TokenClass::Setter(setter) => SetterPlan::new([setter]).expect("the plan settles"),
        other => panic!("`{token}` is not a setter: {other:?}"),
    }
}

fn prompt_launch(options: ComposeOptions) -> ComposeOptions {
    options.with_schema_phase(Some(SchemaPhase::Launch)).with_prompt_launch_validation(true)
}

fn schema_problems(result: Result<Markdown, MarkdownError>) -> Vec<ValidationProblem> {
    match result {
        Err(MarkdownError::SchemaValidationFailed { problems, .. }) => problems,
        Err(other) => panic!("expected a schema failure, got {other:?}"),
        Ok(composed) => panic!("expected a schema failure, composed {:?}", composed.frontmatter().as_map()),
    }
}

#[test]
fn prompt_launch_compose_keeps_the_document_placeholder_in_its_frontmatter() {
    let dir = TempDir::new().unwrap();

    let composed = compose(&dir, &format!("---\n{DEFERRED}owner: null\n---\nBody.\n"), prompt_launch).expect("launch passes");

    assert_eq!(composed.frontmatter().as_map().get("owner"), Some(&Value::Null));
}

#[test]
fn prompt_launch_compose_expression_resolving_to_null_is_a_placeholder() {
    let dir = TempDir::new().unwrap();
    let document = "---\n$schema:\n  spec: string\n  owner: string(required)\nowner: \"{{ spec ? spec : null }}\"\n---\nBody.\n";

    let composed = compose(&dir, document, prompt_launch).expect("launch passes");

    assert_eq!(composed.frontmatter().as_map().get("owner"), Some(&Value::Null));
    let problems = schema_problems(compose(&dir, document, |options| options.with_schema_phase(Some(SchemaPhase::Launch))));
    assert!(!at(&problems, "owner").is_empty(), "without the policy the null is judged: {problems:?}");
}

#[test]
fn prompt_launch_compose_eager_placeholder_is_missing() {
    let dir = TempDir::new().unwrap();

    let problems =
        schema_problems(compose(&dir, "---\n$schema:\n  owner: string(required; eager)\nowner: null\n---\nBody.\n", prompt_launch));

    assert_eq!(missing(&problems), ["owner"]);
    assert!(at(&problems, "owner").is_empty(), "{problems:?}");
}

#[test]
fn prompt_launch_compose_caller_null_keeps_its_type_check() {
    let document = format!("---\n{DEFERRED}owner: null\n---\nBody.\n");
    let cases: [(&str, Configure); 5] = [
        ("--set", |options| options.with_set_overrides(json!({ "owner": null }))),
        ("key=value setter", |options| options.with_setters(setter_plan("owner=null"))),
        ("with (data override)", |options| options.with_data_overrides(json!({ "owner": null }))),
        ("--state", |options| options.with_external_state(json!({ "owner": null }))),
        (
            "inherited live state",
            |options| {
                let values = serde_json::Map::from_iter([("owner".to_string(), Value::Null)]);
                options.with_inherited_frontmatter(std::sync::Arc::new(values), std::sync::Arc::default())
            },
        ),
    ];
    for (supplier, supply) in cases {
        let dir = TempDir::new().unwrap();
        let problems = schema_problems(compose(&dir, &document, |options| supply(prompt_launch(options))));
        let owner = at(&problems, "owner");
        assert!(!owner.is_empty(), "{supplier}: {problems:?}");
        assert!(missing(&problems).is_empty(), "{supplier}: {problems:?}");
        // An inherited `null` that met the document's `null` is recorded as
        // the caller's, so every supplier is named.
        assert!(owner.iter().all(|problem| problem.supplier.is_some()), "{supplier}: the supplier survives: {owner:?}");
    }
}

/// A caller layer beneath the document holding `owner`.
type Beneath = fn(ComposeOptions, Value) -> ComposeOptions;

fn inherited(options: ComposeOptions, owner: Value) -> ComposeOptions {
    let values = serde_json::Map::from_iter([("owner".to_string(), owner)]);
    prompt_launch(options).with_inherited_frontmatter(std::sync::Arc::new(values), std::sync::Arc::default())
}

fn external(options: ComposeOptions, owner: Value) -> ComposeOptions {
    prompt_launch(options).with_external_state(json!({ "owner": owner }))
}

const BENEATH: [(&str, Beneath); 2] = [("inherited", inherited), ("--state", external)];

/// The document's expression wins over a value a caller passes beneath it,
/// so the `null` it renders is the document's placeholder, whichever
/// caller layer also holds the key.
#[test]
fn prompt_launch_compose_document_expression_over_caller_state_is_a_placeholder() {
    let document = format!("---\n{DEFERRED}owner: \"{{{{ null }}}}\"\n---\nBody.\n");
    for (supplier, beneath) in BENEATH {
        for held in [json!("parent"), Value::Null] {
            let dir = TempDir::new().unwrap();
            let composed = compose(&dir, &document, |options| beneath(options, held.clone()))
                .unwrap_or_else(|error| panic!("{supplier} {held}: {error:?}"));
            assert_eq!(composed.frontmatter().as_map().get("owner"), Some(&Value::Null), "{supplier} {held}");
        }
    }
}

/// A caller value beneath the document's literal `null` wins it, as the
/// shared state rule says, and is judged as the caller's value.
#[test]
fn prompt_launch_compose_caller_state_beneath_a_literal_null_takes_its_place() {
    let document = format!("---\n{DEFERRED}owner: null\n---\nBody.\n");
    for (supplier, beneath) in BENEATH {
        let dir = TempDir::new().unwrap();
        let composed = compose(&dir, &document, |options| beneath(options, json!("parent")))
            .unwrap_or_else(|error| panic!("{supplier}: {error:?}"));
        assert_eq!(composed.frontmatter().as_map().get("owner"), Some(&json!("parent")), "{supplier}");
    }
}

#[test]
fn prompt_launch_compose_without_the_policy_is_unchanged() {
    let document = format!("---\n{DEFERRED}owner: null\n---\nBody.\n");
    for (label, configure) in [
        ("md compose", (|options| options) as Configure),
        ("launch phase only", |options| options.with_schema_phase(Some(SchemaPhase::Launch))),
        ("policy without the launch phase", |options| options.with_prompt_launch_validation(true)),
    ] {
        let dir = TempDir::new().unwrap();
        let problems = schema_problems(compose(&dir, &document, configure));
        assert!(!at(&problems, "owner").is_empty(), "{label}: {problems:?}");
    }
}

#[test]
fn prompt_launch_transcluded_child_does_not_inherit_the_policy() {
    let dir = TempDir::new().unwrap();
    let child = format!("---\n{DEFERRED}owner: null\n---\nChild.\n");
    std::fs::write(dir.path().join("child.md"), &child).unwrap();

    let parent = |options| prompt_launch(options).with_fail_fast(true);

    assert!(compose(&dir, &child, prompt_launch).is_ok(), "the same document passes as the launched prompt");
    let failed = compose(&dir, "Before\n\n::file ./child.md\n", parent).expect_err("the child judges its null");
    assert!(format!("{failed:?}").contains("owner"), "{failed:?}");

    std::fs::write(dir.path().join("child.md"), format!("---\n{DEFERRED}owner: someone\n---\nChild.\n")).unwrap();
    let composed = compose(&dir, "Before\n\n::file ./child.md\n", parent).expect("control: a typed child passes");
    assert!(composed.content().contains("Child."), "{}", composed.content());
}
