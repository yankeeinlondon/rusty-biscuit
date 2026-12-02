//! The Markdown sequence trigger and the YAML sequence kind, judged through
//! the same validation DMLS and `md schema validate` use.
//!
//! Every fixture under `tests/fixtures/sequence-schema/` is named by exactly
//! one test (the `containers-depth4-*` controls by
//! `container_schema_recursion.rs`); `sequence_schema_fixtures_are_all_named`
//! keeps that true. The
//! embedded copy the `claudine` launch verdict judges is covered in
//! `claudine_schemas_embedded.rs`.

use std::collections::BTreeSet;
use std::path::Path;

use claudine::composition::{
    CompositionError, ResolvedCompositionSource, load_yaml_document, registration::RegistrationInventory,
    resolve_composition_source_in_context, resolve_sequence_plan,
};
use darkmatter::markdown::schemas::{Route, YamlOutcome};

use crate::claudine_schemas::{Discovered, SchemaRepo, problems, shipped_bundle};

/// What the schema must decide for one fixture.
enum Expect {
    Valid,
    /// Invalid, with a problem at each `(instance path, text in its message)`.
    Invalid(&'static [(&'static str, &'static str)]),
}

use Expect::{Invalid, Valid};

/// Judges each `(fixture name, text, expectation)` row: the sequence trigger
/// selects it, and the verdict is the expected one.
fn assert_sequence_rows(rows: &[(&str, &str, Expect)]) {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    for (name, text, expect) in rows {
        assert_row(&repo, &discovered, name, text, expect);
    }
}

fn assert_row(repo: &SchemaRepo, discovered: &Discovered, name: &str, text: &str, expect: &Expect) {
    let path = repo.write_document(&format!("{name}.md"), text);
    assert!(
        discovered.selects(&path, include_str!("../../../registration/sequence-document.yaml")),
        "{name}: selects sequence-document.yaml"
    );
    let report = discovered
        .judge(
            &path,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
        .expect("judged")
        .report;
    assert_verdict(name, report.valid, &problems(&report), expect);
}

pub(super) fn yaml_sequence(path: &Path) -> ResolvedCompositionSource {
    ResolvedCompositionSource {
        original_ref: path.display().to_string(),
        resolved_path: path.to_path_buf(),
        original_text: std::fs::read_to_string(path).expect("read YAML sequence"),
        markdown: load_yaml_document(path).expect("YAML sequence mapping"),
    }
}

pub(super) fn yaml_contract(discovered: &Discovered, path: &Path, text: &str) -> darkmatter::markdown::schemas::YamlValidation {
    let YamlOutcome::Validated(validation) = discovered.schemas.validate_yaml_document(text, path).expect("judged") else {
        panic!("{} must select the registered sequence kind", path.display());
    };
    assert_eq!(validation.route, Route::Kind("sequence".into()));
    validation
}

fn assert_task_rows(rows: &[(&str, &str, Expect)]) {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    for (name, text, expect) in rows {
        let path = repo.write_document(&format!("{name}.yaml"), text);
        let validation = yaml_contract(&discovered, &path, text);
        assert_verdict(name, validation.report.valid, &problems(&validation.report), expect);
    }
}

fn assert_verdict(name: &str, valid: bool, found: &[(String, String)], expect: &Expect) {
    match expect {
        Valid => assert!(valid, "{name}: {found:?}"),
        Invalid(expected) => {
            assert!(!valid, "{name} is invalid");
            for (pointer, needle) in *expected {
                assert!(
                    found.iter().any(|(path, message)| path == pointer && message.contains(needle)),
                    "{name}: expected a problem at `{pointer}` naming `{needle}`, got {found:?}"
                );
            }
            assert_eq!(found.len(), expected.len(), "{name}: no other problem: {found:?}");
        }
    }
}

#[test]
fn shipped_markdown_state_schema_accepts_open_rows_and_keeps_native_types() {
    assert_sequence_rows(&[
        ("open-state", "---\nsequence: [draft, {name: '12', status: null}]\n---\nReview.\n", Valid),
        ("empty-state", "---\nsequence: []\n---\nReview.\n", Valid),
        ("native-source", "---\nsequence: 12\n---\nReview.\n", Invalid(&[("/sequence", "anyOf")])),
        ("native-row", "---\nsequence: [12]\n---\nReview.\n", Invalid(&[("/sequence/0", "anyOf")])),
    ]);
}

#[test]
fn every_sequence_example_of_the_container_and_loop_specs_is_valid() {
    assert_task_rows(&[
        ("example-containers-kinds", include_str!("../fixtures/sequence-schema/example-containers-kinds.yaml"), Valid),
        (
            "example-containers-tolerant-group",
            include_str!("../fixtures/sequence-schema/example-containers-tolerant-group.yaml"),
            Valid,
        ),
        (
            "example-containers-sibling-cancellation",
            include_str!("../fixtures/sequence-schema/example-containers-sibling-cancellation.yaml"),
            Valid,
        ),
        (
            "example-containers-teardown-migration",
            include_str!("../fixtures/sequence-schema/example-containers-teardown-migration.yaml"),
            Valid,
        ),
        (
            "example-containers-published-outputs",
            include_str!("../fixtures/sequence-schema/example-containers-published-outputs.yaml"),
            Valid,
        ),
        (
            "example-loops-looping-prompt-step",
            include_str!("../fixtures/sequence-schema/example-loops-looping-prompt-step.yaml"),
            Valid,
        ),
        ("example-loops-task-guard", include_str!("../fixtures/sequence-schema/example-loops-task-guard.yaml"), Valid),
        ("example-loops-review-loop", include_str!("../fixtures/sequence-schema/example-loops-review-loop.yaml"), Valid),
    ]);
}

/// Every container level accepts a well-formed task and group and rejects a
/// malformed one at its own path: the container types recurse, so the fourth
/// and fifth levels are judged like the first.
#[test]
fn every_container_level_is_typed() {
    assert_task_rows(&[
        ("level1-valid", include_str!("../fixtures/sequence-schema/level1-valid.yaml"), Valid),
        (
            "level1-invalid",
            include_str!("../fixtures/sequence-schema/level1-invalid.yaml"),
            Invalid(&[("/sequence/0/with", "not of type \"object\"")]),
        ),
        ("level2-valid", include_str!("../fixtures/sequence-schema/level2-valid.yaml"), Valid),
        (
            "level2-invalid",
            include_str!("../fixtures/sequence-schema/level2-invalid.yaml"),
            Invalid(&[("/sequence/0/sequence/0/group", "key `execution` has been removed")]),
        ),
        ("level3-valid", include_str!("../fixtures/sequence-schema/level3-valid.yaml"), Valid),
        (
            "level3-invalid",
            include_str!("../fixtures/sequence-schema/level3-invalid.yaml"),
            Invalid(&[
                ("/sequence/0/sequence/0/sequence/0/with", "not of type \"object\""),
                ("/sequence/0/sequence/0/sequence/1/group", "key `execution` has been removed"),
            ]),
        ),
        (
            "level4-invalid",
            include_str!("../fixtures/sequence-schema/level4-invalid.yaml"),
            Invalid(&[
                ("/sequence/0/sequence/0/sequence/0/sequence/0/with", "not of type \"object\""),
                ("/sequence/0/sequence/0/sequence/0/sequence/0/sequence/0/group", "key `execution` has been removed"),
            ]),
        ),
    ]);
}

/// A group's `execution` and the root's `fail_fast` are declared
/// `removed(…)`: each is reported at its owner (the group, the root) with the
/// key named, whatever its value, an explicit `null` included, and the
/// sequence parser refuses both too. A misspelled group key is an unknown
/// key at the group (a group is a union of an object and a file reference,
/// so the problem is the union's).
#[test]
fn removed_and_misspelled_keys_are_reported_by_name() {
    const ROOT_FAIL_FAST_NULL: &str = "kind: sequence\nfail_fast: null\nsequence:\n    - name: one\n      shell: just one\n";
    assert_task_rows(&[
        (
            "group-execution",
            include_str!("../fixtures/sequence-schema/group-execution.yaml"),
            Invalid(&[("/sequence/0/group", "key `execution` has been removed")]),
        ),
        (
            "group-misspelled-max-parallel",
            include_str!("../fixtures/sequence-schema/group-misspelled-max-parallel.yaml"),
            Invalid(&[("/sequence/0/group", "'max_paralel' was unexpected")]),
        ),
        (
            "root-fail-fast",
            include_str!("../fixtures/sequence-schema/root-fail-fast.yaml"),
            Invalid(&[("", "key `fail_fast` has been removed")]),
        ),
        ("root-fail-fast-null", ROOT_FAIL_FAST_NULL, Invalid(&[("", "key `fail_fast` has been removed")])),
    ]);

    let repo = SchemaRepo::new(&[]);
    let path = repo.write_document("root-fail-fast.yaml", include_str!("../fixtures/sequence-schema/root-fail-fast.yaml"));
    let error = sequence_rejection(&repo, &path).expect("the parser rejects root fail_fast");
    assert!(error.to_string().contains("fail_fast"), "{error}");
    let path = repo.write_document("root-fail-fast-null.yaml", ROOT_FAIL_FAST_NULL);
    let error = sequence_rejection(&repo, &path).expect("the parser rejects root `fail_fast: null`");
    assert!(error.to_string().contains("fail_fast"), "{error}");
}

/// A task object is open: `params` and any other undeclared key are authored
/// step data, never a schema error.
#[test]
fn undeclared_step_keys_are_step_data() {
    assert_task_rows(&[("step-data", include_str!("../fixtures/sequence-schema/step-data.yaml"), Valid)]);
}

/// Every non-null `sequence` selects the trigger; a mapping then fails the
/// payload. A native number or boolean is selected too and fails it as well:
/// the reference arm is `string(no-coerce)`, so neither becomes reference
/// text, and the sequence parser refuses both on its own. Written text, a
/// quoted `"42"` included, is a reference. A null or absent `sequence`
/// selects nothing.
#[test]
fn sequence_trigger_activation_follows_the_value_shape() {
    assert_sequence_rows(&[
        (
            "sequence-mapping",
            include_str!("../fixtures/sequence-schema/sequence-mapping.md"),
            Invalid(&[("/sequence", "\"tasks\"")]),
        ),
        ("sequence-number", include_str!("../fixtures/sequence-schema/sequence-number.md"), Invalid(&[("/sequence", "42 is not valid")])),
        ("sequence-boolean", "---\nsequence: true\n---\n", Invalid(&[("/sequence", "true is not valid")])),
        ("sequence-reference", "---\nsequence: ./steps.yaml\n---\n", Valid),
        ("sequence-quoted-number", "---\nsequence: \"42\"\n---\n", Valid),
        // An empty list activates and is valid; a list is judged per item,
        // so one malformed item is reported at its own index.
        ("sequence-empty", "---\nsequence: []\n---\n", Valid),
        ("sequence-one-bad-item", "---\nsequence: [a, [b]]\n---\n", Invalid(&[("/sequence/1", "[\"b\"]")])),
        ("sequence-every-bad-item", "---\nsequence: [[a], [b]]\n---\n", Invalid(&[("/sequence/0", "[\"a\"]"), ("/sequence/1", "[\"b\"]")])),
    ]);

    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let number = repo.write_document("sequence-number.md", include_str!("../fixtures/sequence-schema/sequence-number.md"));
    let error = sequence_rejection(&repo, &number).expect("the parser rejects `sequence: 42`");
    assert!(matches!(&error, CompositionError::SequenceSourceShape { actual_type: "number", site, .. }
        if site.property.as_deref() == Some("sequence")), "{error}");
    let boolean = repo.write_document("sequence-boolean.md", "---\nsequence: true\n---\n");
    let error = sequence_rejection(&repo, &boolean).expect("the parser rejects `sequence: true`");
    assert!(matches!(&error, CompositionError::SequenceSourceShape { actual_type: "boolean", site, .. }
        if site.property.as_deref() == Some("sequence")), "{error}");

    for (name, text) in [
        ("sequence-null", include_str!("../fixtures/sequence-schema/sequence-null.md")),
        ("sequence-absent", include_str!("../fixtures/sequence-schema/sequence-absent.md")),
    ] {
        let path = repo.write_document(&format!("{name}.md"), text);
        assert!(!discovered.selects(&path, include_str!("../../../registration/sequence-document.yaml")), "{name}: not selected");
        let judged = discovered
            .judge(
                &path,
                include_str!("../../../registration/composition.yaml"),
                include_str!("../../../registration/inline-composition.yaml"),
            )
            .expect("judged");
        assert!(!judged.properties.contains("sequence"), "{name}: no sequence declaration applies");
        assert!(judged.report.valid, "{name}: {:?}", problems(&judged.report));
    }
}

/// A task's `prompt`, `group`, and nested `sequence` references refuse a
/// native number or boolean, as the task parser does; the written reference
/// beside each is accepted.
#[test]
fn task_references_refuse_a_scalar_and_accept_reference_text() {
    assert_task_rows(&[
        (
            "task-malformed-with",
            "kind: sequence\nagent: claude\nstart: [{ info: starting }]\nsequence:\n    - name: one\n      prompt: \"@prompts/one.md\"\n      with: \"{{ payload }}\"\n",
            Invalid(&[("/sequence/0/with", "not of type \"object\"")]),
        ),
        ("task-prompt-reference", "kind: sequence\nsequence:\n    - name: a\n      prompt: ./p.md\n", Valid),
        ("task-prompt-number", "kind: sequence\nsequence:\n    - name: a\n      prompt: 42\n", Invalid(&[("/sequence/0/prompt", "42")])),
        ("task-group-reference", "kind: sequence\nsequence:\n    - name: a\n      group: ./g.yaml\n", Valid),
        ("task-group-boolean", "kind: sequence\nsequence:\n    - name: a\n      group: true\n", Invalid(&[("/sequence/0/group", "true")])),
        ("task-sequence-reference", "kind: sequence\nsequence:\n    - name: a\n      sequence: ./s.yaml\n", Valid),
        ("task-sequence-number", "kind: sequence\nsequence:\n    - name: a\n      sequence: 7\n", Invalid(&[("/sequence/0/sequence", "7")])),
    ]);
}

/// The Markdown triggers select an open state schema. The sequence authoring
/// check still refuses the original executable row.
#[test]
fn a_markdown_row_action_is_refused_when_both_claudine_triggers_apply() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let path = repo.write_document(
        "both-triggers-malformed-with.md",
        include_str!("../fixtures/sequence-schema/both-triggers-malformed-with.md"),
    );
    assert!(discovered.selects(&path, include_str!("../../../registration/sequence-document.yaml")));
    let judged = discovered
        .judge(
            &path,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
        .expect("judged");
    assert!(judged.claudine, "composition.yaml applies too");
    assert!(judged.report.valid, "state fields are open: {:?}", problems(&judged.report));
    let error = sequence_rejection(&repo, &path).expect("Markdown refuses the task action");
    assert!(matches!(error, CompositionError::MarkdownRowAction { property, .. } if property == "prompt"));
}

#[test]
fn sequence_schema_fixtures_are_all_named() {
    let named: BTreeSet<&str> = [
        "example-containers-kinds",
        "example-containers-tolerant-group",
        "example-containers-sibling-cancellation",
        "example-containers-teardown-migration",
        "example-containers-published-outputs",
        "example-loops-looping-prompt-step",
        "example-loops-task-guard",
        "example-loops-review-loop",
        "level1-valid",
        "level1-invalid",
        "level2-valid",
        "level2-invalid",
        "level3-valid",
        "level3-invalid",
        "level4-invalid",
        "containers-depth4-seq-seq",
        "containers-depth4-seq-group",
        "containers-depth4-group-seq",
        "containers-depth4-group-group",
        "group-execution",
        "group-misspelled-max-parallel",
        "root-fail-fast",
        "step-data",
        "sequence-mapping",
        "sequence-number",
        "sequence-null",
        "sequence-absent",
        "both-triggers-malformed-with",
    ]
    .into_iter()
    .collect();
    let fixtures: BTreeSet<String> =
        std::fs::read_dir(biscuit_test_harness::manifest_dir!().join("tests/fixtures/sequence-schema"))
            .expect("fixture directory")
            .map(|entry| entry.expect("entry").path().file_stem().expect("stem").to_string_lossy().into_owned())
            .collect();
    assert_eq!(fixtures.iter().map(String::as_str).collect::<BTreeSet<_>>(), named);
}

/// The sequence parser's rejection of the document at `path`, or `None` when
/// it accepts the document.
fn sequence_rejection(repo: &SchemaRepo, path: &std::path::Path) -> Option<CompositionError> {
    let context = repo.context();
    let source = if claudine::composition::is_yaml_source(path) {
        yaml_sequence(path)
    } else {
        resolve_composition_source_in_context(path.to_str().expect("UTF-8 path"), &context)
            .expect("the document resolves")
    };
    resolve_sequence_plan(&source, &context).err()
}

/// The declarations a sequence document and an inline container own:
/// `$state` and an inline task's `$schema` are typed with the shared
/// `schema` meta-type, `template` with `object`. The installed registration
/// and the copy compiled into the binary give every row the same verdict.
#[test]
fn sequence_declarations_are_typed_alike_on_disk_and_embedded() {
    const VALID: &str = "kind: sequence\n$schema:\n    spec: string\n$state:\n    color: string(required)\ntemplate:\n    desc: \"{{ color }}\"\nsequence:\n    - name: outer\n      $schema:\n          spec: string\n      $state: ./state.schema.yaml\n      template:\n          rank: 3\n      sequence:\n          - name: inner\n            shell: just inner\n";
    const ROOT_STATE_NUMBER: &str = "kind: sequence\n$state: 42\nsequence:\n    - one\n";
    const TASK_TEMPLATE_NUMBER: &str = "kind: sequence\nsequence:\n    - name: outer\n      template: 3\n      sequence:\n          - one\n";
    let rows: [(&str, &str, Expect); 3] = [
        ("declarations-valid", VALID, Valid),
        ("root-state-number", ROOT_STATE_NUMBER, Invalid(&[("/$state", "`$state` must be a schema mapping")])),
        ("task-template-number", TASK_TEMPLATE_NUMBER, Invalid(&[("/sequence/0/template", "object")])),
    ];

    let shipped = shipped_bundle!();
    let disk = SchemaRepo::new(&shipped);
    let embedded = SchemaRepo::new(&shipped);
    let verdicts = |repo: &SchemaRepo, discovered: &Discovered| -> Vec<(bool, Vec<(String, String)>)> {
        repo.write_document("state.schema.yaml", "kind: schema\n$schema:\n    rank: number\n");
        rows.iter()
            .map(|(name, text, expect)| {
                let path = repo.write_document(&format!("{name}.yaml"), text);
                let validation = yaml_contract(discovered, &path, text);
                let mut found = problems(&validation.report);
                found.extend(validation.list_findings.iter().map(|finding| {
                    (finding.property().to_string(), finding.message().to_string())
                }));
                assert_verdict(name, validation.report.valid, &found, expect);
                (validation.report.valid, found)
            })
            .collect()
    };
    let on_disk = verdicts(
        &disk,
        &disk.discover_installed_inventory(RegistrationInventory::claudine_lists()).expect("the installed format 4 bundle loads"),
    );
    let compiled = std::sync::Arc::clone(claudine::composition::schema::bundle::claudine_hosts());
    let in_binary = verdicts(&embedded, &embedded.discover_with_hosts(compiled).expect("the compiled format 4 bundle loads"));
    assert_eq!(on_disk, in_binary, "installed and compiled verdicts agree");
}

/// The keys the shared attributes leave inheritable: a sequence's provider
/// and model choice reaches its tasks.
const INHERITABLE: [&str; 2] = ["agent", "model"];

/// A removed key's declaration takes no constraint; a document writing one is
/// refused before any value passes on.
const REMOVED: [&str; 1] = ["fail_fast"];

/// Every key a Claudine trigger declares is `isolated` but `agent` and
/// `model`, for each document class, including the composition and
/// sequence-document overlap: the two co-matching triggers declare no key
/// twice (no host conflict), and the isolated set equals the declared set
/// less `agent`, `model`, and the removed `fail_fast`. The set found without assembling the schema
/// is the same one.
#[test]
fn every_claudine_control_is_isolated_but_agent_and_model() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let sequence_controls = ["sequence", "template", "$state", "kind", "replace", "tags", "draft"];
    let rows: [(&str, &str, &[&str]); 4] = [
        ("isolation-compose", "---\nagent: claude\ntopic: auth\n---\nBody.\n", &[]),
        ("isolation-inline", "---\nprompt: hello\ntopic: auth\n---\n", &["prompt", "sections"]),
        ("isolation-sequence", "---\ntopic: auth\nsequence:\n    - name: one\n---\nBody.\n", &sequence_controls),
        (
            "isolation-inline-sequence",
            "---\nprompt: hello\ntopic: auth\nsequence:\n    - name: one\n---\n",
            &sequence_controls,
        ),
    ];
    for (name, text, specific) in rows {
        let path = repo.write_document(&format!("{name}.md"), text);
        let judged = discovered
            .judge(
                &path,
                include_str!("../../../registration/composition.yaml"),
                include_str!("../../../registration/inline-composition.yaml"),
            )
            .unwrap_or_else(|error| panic!("{name}: the triggers layer as one: {error}"));
        assert!(judged.report.valid, "{name}: {:?}", problems(&judged.report));
        let expected: BTreeSet<String> =
            judged.properties.iter().filter(|key| !INHERITABLE.contains(&key.as_str()) && !REMOVED.contains(&key.as_str())).cloned().collect();
        assert_eq!(judged.isolated, expected, "{name}: every declared control but agent and model");
        for key in ["title", "description", "metadata", "name", "hash", "last_updated", "default-values", "start", "loop"]
            .iter()
            .chain(specific)
        {
            assert!(judged.isolated.contains(*key), "{name}: `{key}` is isolated");
        }
        for key in INHERITABLE.iter().chain(["topic"].iter()) {
            assert!(!judged.isolated.contains(*key), "{name}: `{key}` passes down");
        }
        assert_eq!(judged.isolated_unassembled, judged.isolated, "{name}: both readings agree");
    }
}

/// A YAML sequence file is judged by `formal-sequence-file.yaml` alone, so it
/// carries the shared attributes itself: every control it declares is
/// `isolated` but `agent` and `model`, and it accepts `default-values`.
#[test]
fn a_yaml_sequence_root_isolates_its_controls_and_accepts_default_values() {
    let kind = claudine::composition::schema::shipped::formal_sequence_kind();
    let json = kind.json_schema.as_ref();
    let declared: BTreeSet<String> =
        json["properties"].as_object().expect("an object schema").keys().cloned().collect();
    let isolated = darkmatter::markdown::schemas::isolated_keys_in_json(json);
    let expected: BTreeSet<String> =
        declared.iter().filter(|key| !INHERITABLE.contains(&key.as_str()) && !REMOVED.contains(&key.as_str())).cloned().collect();
    assert_eq!(isolated, expected, "every control but agent and model (and the removed fail_fast)");
    for key in ["sequence", "template", "$state", "$schema", "kind", "default-values", "description", "start", "loop", "timeout"] {
        assert!(isolated.contains(key), "`{key}` is isolated on a YAML root");
    }
    for key in INHERITABLE {
        assert!(declared.contains(key) && !isolated.contains(key), "`{key}` is declared and passes down");
    }

    let base = tempfile::tempdir().expect("tempdir");
    let context = biscuit_file::FileResolutionContext::from_snapshot(base.path().to_path_buf(), None, Default::default());
    let prepared = simplified_schema::Prepared::new(std::sync::Arc::clone(&kind.json_schema), Some(base.path().to_path_buf()), context)
        .expect("the formal kind compiles");
    let control = serde_json::json!({
        "kind": "sequence",
        "default-values": { "agent": "claude", "model": "sonnet" },
        "sequence": [{ "compose": "./a.md" }],
    });
    assert!(prepared.validate_strict(&control).is_ok(), "a mapping of fallbacks is accepted");
    let mut wrong = control.clone();
    wrong["default-values"] = serde_json::json!(["claude"]);
    assert!(prepared.validate_strict(&wrong).is_err(), "a list is not a mapping of fallbacks");
}
