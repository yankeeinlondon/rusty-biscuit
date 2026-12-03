//! Validation parity across a change to how prepared schemas store named
//! types (`2026-12-01-shared-type-copies`).
//!
//! Each case is one route through Claudine's shipped bundle: a composition
//! with lifecycle stacks and a `loop`, an inline composition by `prompt` and
//! by `sections`, a sequence, a task and a group reached through `sequence:`
//! and through an imported `$schema` type, and a standalone task and group
//! selected by `kind`. Every route has a valid document and a one-edit
//! invalid one, judged by every validation entry a host uses: the prepared
//! schema's strict and soft validation, Darkmatter's located raw and
//! converted reports, and the launch and completion phases.
//!
//! The assertions pin each verdict, the instance paths of the invalid edit's
//! problems, and that each route crosses named types stored since the
//! change (`newly_stored`). Each mode's report is built as one record whose
//! generated schema pointers are named by what they identify (keyword and
//! operand in that run's schema), never by pointer text, which may move into
//! `$defs`; a failure message shows the record. The before-and-after record
//! comparison itself was a one-time check, recorded in the fix's
//! implementation log.

use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::ComposeSource;
use darkmatter::markdown::schemas::{EffectiveSchema, ValidationReport};
use serde_json::{Value, json};
use simplified_schema::validate::build_position_map;
use simplified_schema::{AppliedDefault, Prepared, SchemaPhase, ValidationFailure, ValidationProblem};

use crate::claudine_schemas::{Discovered, SchemaRepo, frontmatter_json, shipped_bundle};

/// One route's document: its frontmatter, whether every mode accepts it,
/// and the instance paths the located converted report rejects it at.
struct Case {
    name: &'static str,
    frontmatter: &'static str,
    invalid_at: &'static [&'static str],
}

/// The keyword a generated schema pointer names and its operand in `schema`,
/// so two runs compare what the pointer identifies. A problem raised under a
/// root-union arm points into that arm.
fn identified(schema: &Value, segments: &[String], arm: Option<usize>) -> Value {
    let pointer: String = segments.iter().map(|segment| format!("/{}", segment.replace('~', "~0").replace('/', "~1"))).collect();
    let within = match arm {
        Some(arm) => &schema["anyOf"][arm],
        None => schema,
    };
    json!({
        "keyword": segments.last(),
        "operand": within.pointer(&pointer).or_else(|| schema.pointer(&pointer)).cloned(),
    })
}

fn default_record(schema: &Value, default: &AppliedDefault) -> Value {
    let segments: Vec<String> =
        default.pointer.split('/').skip(1).map(|segment| segment.replace("~1", "/").replace("~0", "~")).collect();
    json!({
        "path": default.path.to_string(),
        "value": default.value,
        "pointer": identified(schema, &segments, None),
        "origin": format!("{:?}", default.origin),
    })
}

fn problem_record(schema: &Value, problem: &ValidationProblem) -> Value {
    json!({
        "code": format!("{:?}", problem.code),
        "kind": format!("{:?}", problem.kind),
        "path": problem.path,
        "property": problem.property,
        "line": problem.line,
        "column": problem.column,
        "arm_index": problem.arm_index,
        "description": problem.description,
        "message": problem.message,
        "schema": problem.schema_path.as_ref().map(|pointer| identified(schema, pointer.segments(), problem.arm_index)),
        "evidence": problem.evidence.as_ref().map(|evidence| format!("{evidence:?}")),
        "offending_properties": problem.offending_properties,
        "hint": problem.hint,
        "default": problem.default.as_ref().map(|default| default_record(schema, default)),
        "file_reference": problem.file_reference.as_ref().map(|reference| format!("{reference:?}")),
    })
}

fn report_record(schema: &Value, report: &ValidationReport) -> Value {
    json!({
        "valid": report.valid,
        "problems": report.problems.iter().map(|problem| problem_record(schema, problem)).collect::<Vec<_>>(),
        "defaults": report.defaults.iter().map(|default| default_record(schema, default)).collect::<Vec<_>>(),
        "key_advice": report.key_advice.iter().map(|problem| problem_record(schema, problem)).collect::<Vec<_>>(),
        "deferred": report.deferred,
    })
}

fn outcome_record(
    schema: &Value,
    outcome: Result<simplified_schema::ValidationSuccess<'_>, ValidationFailure>,
) -> Value {
    match outcome {
        Ok(success) => json!({
            "valid": true,
            "value": success.value.as_ref(),
            "defaults": success.defaults.iter().map(|default| default_record(schema, default)).collect::<Vec<_>>(),
            "key_advice": success.key_advice.iter().map(|problem| problem_record(schema, problem)).collect::<Vec<_>>(),
        }),
        Err(ValidationFailure::InvalidData { problems }) => json!({
            "valid": false,
            "failure": "InvalidData",
            "problems": problems.iter().map(|problem| problem_record(schema, problem)).collect::<Vec<_>>(),
        }),
        Err(ValidationFailure::UnavailableCheck { problems }) => json!({
            "valid": false,
            "failure": "UnavailableCheck",
            "problems": problems.iter().map(|problem| problem_record(schema, problem)).collect::<Vec<_>>(),
        }),
        Err(other) => json!({ "valid": false, "failure": format!("{other:?}") }),
    }
}

/// Every mode's record for `case`, keyed by mode, in a fixed order.
fn judge_all(repo: &SchemaRepo, discovered: &Discovered, case: &Case) -> Vec<(&'static str, Value)> {
    let (path, effective, mut data): (_, EffectiveSchema, _) = if case.frontmatter.starts_with("kind: sequence\n") {
        let text = format!("{}\n", case.frontmatter);
        let path = repo.write_document(&format!("{}.yaml", case.name), &text);
        let validation = crate::sequence_schema::yaml_contract(discovered, &path, &text);
        (path, validation.effective().as_ref().clone(), validation.document_json().clone())
    } else {
        let text = format!("---\n{}\n---\nBody.\n", case.frontmatter);
        let path = repo.write_document(&format!("{}.md", case.name), &text);
        let markdown = Markdown::try_from(path.as_path()).expect("document loads").with_source(ComposeSource::File(path.clone()));
        let effective = discovered.schemas.effective_for(&markdown).expect("the schema resolves").expect("a schema applies");
        (path, effective, frontmatter_json(&markdown))
    };
    let schema: &Value = &effective.json_schema;
    // The route crosses definitions ordinary preparation stores and the
    // pre-change selection (a single authored use each) inlined.
    let stored: std::collections::BTreeSet<&str> =
        effective.layered_definitions().iter().map(|(key, _)| key.name.as_str()).collect();
    for name in newly_stored(case.name) {
        assert!(stored.contains(name), "{}: `{name}` is stored: {stored:?}", case.name);
    }
    let positions = build_position_map(&format!("{}\n", case.frontmatter));
    if let Some(map) = data.as_object_mut() {
        map.remove("$schema");
    }
    let prepared = Prepared::new(
        Arc::clone(&effective.json_schema),
        path.parent().map(Path::to_path_buf),
        repo.context(),
    )
    .expect("the effective schema prepares");
    let mut records = vec![
        ("strict", outcome_record(schema, prepared.validate_strict(&data))),
        ("soft", outcome_record(schema, prepared.validate_soft(&data))),
        ("located-raw", report_record(schema, &effective.validate_raw_with_positions(&data, &positions))),
        ("located", report_record(schema, &effective.validate_with_positions(&data, &positions))),
    ];
    for (mode, phase) in [("launch", SchemaPhase::Launch), ("completion", SchemaPhase::Completion)] {
        let record = match effective.validate_for_phase_with_positions(&data, &positions, phase) {
            Ok(report) => report_record(schema, &report),
            Err(error) => json!({ "valid": false, "phase_error": format!("{error:?}") }),
        };
        records.push((mode, record));
    }
    let origins: Vec<Value> =
        effective.origins.iter().map(|(key, origin)| json!([key, format!("{origin:?}")])).collect();
    records.push(("origins", Value::Array(origins)));
    records
}

/// `value` serialized with the fixture's temporary root replaced by `<tmp>`.
fn normalized(value: &Value, root: &Path) -> String {
    let text = serde_json::to_string(value).expect("serializes");
    let root = serde_json::to_string(&root.display().to_string()).expect("serializes");
    text.replace(root.trim_matches('"'), "<tmp>")
}

const CASES: &[Case] = &[
    Case {
        name: "composition-lifecycle",
        frontmatter: "agent: claude\nloop:\n  max: 2\n  gate:\n    - info: checked\nstart:\n  - info: starting\n    warn: careful\n    no_error: false\n  - stop",
        invalid_at: &[],
    },
    Case {
        name: "composition-lifecycle-invalid",
        frontmatter: "agent: claude\nloop:\n  max: [bad]\n  gate:\n    - info: checked\nstart:\n  - info: starting\n    warn: careful\n    no_error: false\n  - stop",
        invalid_at: &["/loop/max"],
    },
    Case {
        name: "inline-prompt",
        frontmatter: "prompt: hello\nloop:\n  max: 2\nstart:\n  - info: starting",
        invalid_at: &[],
    },
    Case {
        name: "inline-prompt-invalid",
        frontmatter: "prompt: hello\nloop:\n  max: 0\nstart:\n  - info: starting",
        invalid_at: &["/loop/max"],
    },
    Case {
        name: "inline-sections",
        frontmatter: "sections:\n  Goal: ship it\nloop:\n  until: done",
        invalid_at: &[],
    },
    Case {
        name: "inline-sections-invalid",
        frontmatter: "sections:\n  Goal: ship it\nprompt: also\nloop:\n  until: done",
        invalid_at: &["/sections"],
    },
    Case {
        name: "sequence-level1-valid",
        frontmatter: "kind: sequence\nsequence:\n    - name: one\n      prompt: \"@prompts/one.md\"\n      with: { topic: parsing }\n      when: \"ready\"\n    - group:\n          name: pair\n          max_parallel: 2\n          loop: { until: \"done\", max: 3 }\n          cancelled: [stop]\n          tasks:\n              - { name: left, shell: just left }\n              - { name: right, shell: just right }",
        invalid_at: &[],
    },
    Case {
        name: "sequence-malformed-with",
        frontmatter: "kind: sequence\nagent: claude\nstart: [{ info: starting }]\nsequence:\n    - name: one\n      prompt: \"@prompts/one.md\"\n      with: \"{{ payload }}\"",
        invalid_at: &["/sequence/0/with"],
    },
    Case {
        name: "task-in-sequence",
        frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - name: child\n    sequence: []\n    cancelled: [stop]",
        invalid_at: &[],
    },
    Case {
        name: "task-in-sequence-invalid",
        frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - name: child\n    sequence: []\n    cancelled: [{ retry: 2 }]",
        invalid_at: &["/sequence/0/cancelled/0"],
    },
    Case {
        name: "group-in-sequence",
        frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - group:\n      tasks: [{ name: leg, shell: 'echo done' }]\n      cancelled: [stop]",
        invalid_at: &[],
    },
    Case {
        name: "group-in-sequence-invalid",
        frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - group:\n      tasks: [{ name: leg, shell: 'echo done' }]\n      cancelled: [{ retry: 2 }]",
        invalid_at: &["/sequence/0/group/cancelled/0"],
    },
    Case {
        name: "imported-task",
        frontmatter: "$schema:\n  nested: task@../registration/sequence.yaml\nnested:\n  name: child\n  sequence: []\n  cancelled: [stop]",
        invalid_at: &[],
    },
    Case {
        name: "imported-task-invalid",
        frontmatter: "$schema:\n  nested: task@../registration/sequence.yaml\nnested:\n  name: child\n  sequence: []\n  cancelled: [{ retry: 2 }]",
        invalid_at: &["/nested/cancelled/0"],
    },
    Case {
        name: "imported-group",
        frontmatter: "$schema:\n  nested: group@../registration/sequence.yaml\nnested:\n  tasks: [{ name: leg, shell: 'echo done' }]\n  cancelled: [stop]",
        invalid_at: &[],
    },
    Case {
        name: "imported-group-invalid",
        frontmatter: "$schema:\n  nested: group@../registration/sequence.yaml\nnested:\n  tasks: [{ name: leg, shell: 'echo done' }]\n  cancelled: [{ retry: 2 }]",
        invalid_at: &["/nested/cancelled/0"],
    },
    Case {
        name: "standalone-task",
        frontmatter: "kind: task\nname: child\nsequence: []",
        invalid_at: &[],
    },
    Case {
        name: "standalone-task-invalid",
        frontmatter: "kind: task\nname: child\nsequence: []\ncancelled: [{ retry: 2 }]",
        invalid_at: &["/cancelled/0"],
    },
    Case {
        name: "standalone-group",
        frontmatter: "kind: group\ntasks: [{ name: leg, shell: 'echo done' }]",
        invalid_at: &[],
    },
    Case {
        name: "standalone-group-invalid",
        frontmatter: "kind: group\ntasks: [{ name: leg, shell: 'echo done' }]\ncancelled: [{ retry: 2 }]",
        invalid_at: &["/cancelled/0"],
    },
];

/// The definitions the route named `name` reaches that ordinary preparation
/// stores and the pre-change selection inlined (each is used at one
/// authored site; measured against `with_legacy_sharing` over a discovery
/// run inside it).
fn newly_stored(name: &str) -> &'static [&'static str] {
    if name.starts_with("composition") || name.starts_with("inline") {
        &["bundle", "initialize-bundle", "cancelled-bundle", "loop"]
    } else {
        &["bundle", "initialize-bundle", "cancelled-bundle"]
    }
}

/// Judges the case named `name` in every mode and asserts its verdict in
/// every mode and where the located converted report places an invalid
/// edit.
fn assert_route(name: &str) {
    let case = CASES.iter().find(|case| case.name == name).unwrap_or_else(|| panic!("no case `{name}`"));
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let probe = repo.write_document("probe.md", "");
    let root = probe.ancestors().nth(3).expect("the fixture root").to_path_buf();
    let records = judge_all(&repo, &discovered, case);
    for (mode, record) in records.iter().filter(|(mode, _)| *mode != "origins") {
        assert_eq!(record["valid"], json!(case.invalid_at.is_empty()), "{} ({mode}): {}", case.name, normalized(record, &root));
    }
    let located = &records.iter().find(|(mode, _)| *mode == "located").expect("a located report").1;
    let mut paths: Vec<&str> = located["problems"]
        .as_array()
        .map(|problems| problems.iter().map(|problem| problem["path"].as_str().expect("a path")).collect())
        .unwrap_or_default();
    paths.dedup();
    assert_eq!(paths, case.invalid_at, "{}: {}", case.name, normalized(located, &root));
}

/// One test per case, so the routes are judged in parallel.
macro_rules! route_tests {
    ($($test:ident => $name:literal,)*) => {
        mod shipped_routes {
            $(
                #[test]
                fn $test() {
                    super::assert_route($name);
                }
            )*

            #[test]
            fn every_case_has_a_test() {
                let named: Vec<&str> = vec![$($name),*];
                let cases: Vec<&str> = super::CASES.iter().map(|case| case.name).collect();
                assert_eq!(named, cases);
            }
        }
    };
}

route_tests! {
    composition_lifecycle => "composition-lifecycle",
    composition_lifecycle_invalid => "composition-lifecycle-invalid",
    inline_prompt => "inline-prompt",
    inline_prompt_invalid => "inline-prompt-invalid",
    inline_sections => "inline-sections",
    inline_sections_invalid => "inline-sections-invalid",
    sequence_level1_valid => "sequence-level1-valid",
    sequence_malformed_with => "sequence-malformed-with",
    task_in_sequence => "task-in-sequence",
    task_in_sequence_invalid => "task-in-sequence-invalid",
    group_in_sequence => "group-in-sequence",
    group_in_sequence_invalid => "group-in-sequence-invalid",
    imported_task => "imported-task",
    imported_task_invalid => "imported-task-invalid",
    imported_group => "imported-group",
    imported_group_invalid => "imported-group-invalid",
    standalone_task => "standalone-task",
    standalone_task_invalid => "standalone-task-invalid",
    standalone_group => "standalone-group",
    standalone_group_invalid => "standalone-group-invalid",
}
