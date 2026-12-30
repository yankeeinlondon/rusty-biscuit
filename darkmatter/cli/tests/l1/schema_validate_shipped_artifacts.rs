//! `md schema validate` end to end against the real shipped artifacts migrated
//! by `2026-10-16-core-schema-types`: the Claudine side-effect partial and the
//! three dialect trigger fixtures, research contracts with imported named
//! types, and a test-owned schema for the presence of a `generated; required`
//! object.
//!
//! Each test copies the artifacts into an isolated fixture directory, validates
//! every document in one `md` run, and matches the JSON file records back to their
//! documents by file name. Validation is passive, so a second run must report
//! the same records and leave every document byte for byte unchanged.

use crate::common;

use common::{CliProcessFixture, write};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `(document name, frontmatter, expected validity, text a problem message
/// must contain)`.
type Case = (&'static str, String, bool, Option<&'static str>);

#[test]
fn classified_event_records_validate_through_the_shipped_partial() {
    let _ = include_str!("../../../registration/partials/classification.yaml");
    let _ = include_str!("../../../registration/partials/user-event.yaml");
    let process = CliProcessFixture::new();
    let valid = "\
$schema:
  event: user_event(required)@darkmatter:user-event
event:
  code: interpolate/undefined-untyped
  type: interpolate
  subtype: undefined-untyped
  severity: warn
  app: md
  at: '2026-12-03T10:04:56Z'
  origin: author
  disposition: correctable
  trail: []
  related: []
  detail: {name: nmae}
  title: Unknown property
  message: '`nmae` is undefined.'
";
    let cases: Vec<Case> = vec![
        ("valid.md", valid.into(), true, None),
        ("wrong-detail.md", valid.replace("detail: {name: nmae}", "detail: 123"), false, Some("object")),
        ("group-only.md", valid.replace("interpolate/undefined-untyped", "expression/arguments"), false, Some("expression/arguments")),
    ];
    let documents = write_cases(process.cwd(), &cases);
    assert_cases(&process, &[], &cases, &documents);
    let invalid = process.command().args(["schema", "validate", "wrong-detail.md"]).output().unwrap();
    assert_eq!(invalid.status.code(), Some(1));
    let output = String::from_utf8(invalid.stdout).unwrap();
    assert!(output.contains("wrong-detail.md"), "{output}");
    assert!(output.contains("event/detail"), "{output}");
    let (_, wrong_detail, ..) = &cases[1];
    common::assert_report_marks(&output, &format!("---\n{wrong_detail}---\n"), 15, 11);
}

#[test]
fn model_config_research_contract_enforces_required_and_nested_properties() {
    let process = CliProcessFixture::new();
    let dir = process.cwd();
    write(&dir.join("_schema.yaml"), include_str!("../../../../claudine/docs/research/providers/model-config/_schema.yaml"));
    let valid = "$schema: ./_schema.yaml\nlast_updated: 2026-10-29\nagent: codex\nmodel: gpt-6.1-sol\nhas_official_schema: none\nmerge_semantics: merge\nrequires_claudine_update: false\n";
    let cases: Vec<Case> = vec![
        ("valid.md", valid.into(), true, None),
        ("missing.md", valid.replace("last_updated: 2026-10-29\n", ""), false, Some("last_updated")),
        ("nested_valid.md", format!("{valid}model_config_paths:\n  - scope: user\n    path: config.json\n    format: json\n"), true, None),
        ("nested_invalid.md", format!("{valid}model_config_paths:\n  - scope: invalid\n    path: config.json\n    format: json\n"), false, Some("\"invalid\" is not one of")),
    ];
    let documents = write_cases(dir, &cases);
    assert_cases(&process, &["--disable", "schema-triggers"], &cases, &documents);
}

#[test]
fn reasoning_level_research_contract_enforces_local_and_shared_types() {
    let process = CliProcessFixture::new();
    let dir = process.cwd().join("providers/reasoning-level");
    write(&dir.join("_schema.yaml"), include_str!("../../../../claudine/docs/research/providers/reasoning-level/_schema.yaml"));
    write(&process.cwd().join("_types.yaml"), include_str!("../../../../claudine/docs/research/_types.yaml"));
    let valid = "\
$schema: ./_schema.yaml
schema_revision: 2
provider: claude
created: 2026-10-29
last_updated: 2026-10-29
agent: codex
model: gpt-6.1-sol
reasoning_effort: high
versions_examined: []
evidence: []
support: none
levels: []
default_level: { decided_by: provider, evidence_ids: [] }
controls: []
precedence: []
models: []
invalid_level: { behavior: unknown, warns: unknown, evidence_ids: [] }
reporting: { source: nowhere, evidence_ids: [] }
reasoning_output: { reaches_caller: hidden, evidence_ids: [] }
gaps: []
changes: []
requires_claudine_update: false
reason: Test contract validation.
";
    let cases: Vec<Case> = vec![
        ("valid.md", valid.into(), true, None),
        ("missing.md", valid.replace("support: none\n", ""), false, Some("support")),
        ("shared_invalid.md", valid.replace("provider: claude", "provider: INVALID"), false, Some("\"INVALID\" does not match")),
        ("local_invalid.md", valid.replace("decided_by: provider", "decided_by: invalid"), false, Some("\"invalid\" is not one of")),
    ];
    let documents = write_cases(&dir, &cases);
    assert_cases(&process, &["--disable", "schema-triggers"], &cases, &documents);
}

/// Writes each case under `dir` and returns the written paths.
fn write_cases(dir: &Path, cases: &[Case]) -> Vec<PathBuf> {
    cases
        .iter()
        .map(|(name, frontmatter, ..)| {
            let path = dir.join(name);
            write(&path, &format!("---\n{frontmatter}---\nBody\n"));
            path
        })
        .collect()
}

/// One `md schema validate --output json` run over `documents`, keyed by the
/// record's `file`.
fn validate(process: &CliProcessFixture, extra: &[&str], documents: &[PathBuf]) -> BTreeMap<String, Value> {
    let output = process
        .command()
        .args(["schema", "validate", "--output", "json"])
        .args(extra)
        .args(documents)
        .output()
        .expect("md runs");
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "md schema validate must validate, not fail to load: {output:?}"
    );
    common::schema_validate_records(&output.stdout)
        .into_iter()
        .map(|record| {
            let file = record["file"].as_str().expect("file").replace('\\', "/");
            let name = file.rsplit('/').next().expect("file name").to_string();
            (name, record)
        })
        .collect()
}

/// Asserts each case's validity and expected problem text, twice, and that
/// validation left every document unchanged.
fn assert_cases(process: &CliProcessFixture, extra: &[&str], cases: &[Case], documents: &[PathBuf]) {
    let before: Vec<Vec<u8>> = documents.iter().map(|path| std::fs::read(path).expect("readable")).collect();
    let records = validate(process, extra, documents);

    let mut mismatches = Vec::new();
    for (name, frontmatter, valid, problem) in cases {
        let Some(record) = records.get(*name) else {
            mismatches.push(format!("{name}: no record"));
            continue;
        };
        if record["valid"].as_bool() != Some(*valid) {
            mismatches.push(format!("{name}: expected valid={valid}\n{frontmatter}{record}"));
        }
        let messages: Vec<&str> = record["problems"]
            .as_array()
            .map(|problems| problems.iter().filter_map(|problem| problem["message"].as_str()).collect())
            .unwrap_or_default();
        if let Some(problem) = problem
            && !messages.iter().any(|message| message.contains(problem))
        {
            mismatches.push(format!("{name}: no problem names `{problem}`\n{record}"));
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n\n"));

    assert_eq!(validate(process, extra, documents), records, "a repeated validation must agree");
    let after: Vec<Vec<u8>> = documents.iter().map(|path| std::fs::read(path).expect("readable")).collect();
    assert!(before == after, "md schema validate must not modify a document");
}

/// The migrated side-effect partial: `set_frontmatter.value` admits null and
/// every native value, `merge_frontmatter` takes an object `obj` and no
/// `prop`, and a leftover `prop` is an unexpected key.
#[test]
fn side_effect_partial_validates_set_and_merge_actions() {
    let process = CliProcessFixture::new();
    let dir = process.cwd();
    write(
        &dir.join("side-effect.yaml"),
        include_str!("../../../../claudine/docs/schemas/partials/side-effect.yaml"),
    );
    write(&dir.join("target.md"), "---\ntitle: Target\n---\nBody\n");
    let effect = |action: &str, body: &str| {
        format!("$schema:\n  effect: side_effect@./side-effect.yaml\neffect:\n  {action}:\n    file: ./target.md\n{body}")
    };
    let set = |value: &str| effect("set_frontmatter", &format!("    prop: title\n    value: {value}\n"));
    let merge = |body: &str| effect("merge_frontmatter", body);

    let cases: Vec<Case> = vec![
        ("set_string.md", set("hello"), true, None),
        ("set_null.md", set("null"), true, None),
        ("set_value_omitted.md", effect("set_frontmatter", "    prop: title\n"), true, None),
        ("set_object.md", set("{ a: 1, b: { c: null } }"), true, None),
        ("set_array.md", set("[1, a, true, null]"), true, None),
        ("set_prop_omitted.md", effect("set_frontmatter", "    value: hello\n"), false, Some("prop")),
        ("merge_obj.md", merge("    obj: { title: New, tags: [a, null] }\n"), true, None),
        ("merge_empty_obj.md", merge("    obj: {}\n"), true, None),
        ("merge_obj_omitted.md", merge(""), false, Some("obj")),
        ("merge_obj_null.md", merge("    obj: null\n"), false, Some("null")),
        ("merge_obj_scalar.md", merge("    obj: title\n"), false, Some("object")),
        ("merge_leftover_prop.md", merge("    obj: { a: 1 }\n    prop: title\n"), false, Some("'prop' was unexpected")),
    ];
    let documents = write_cases(dir, &cases);

    assert_cases(&process, &[], &cases, &documents);
}

/// Each shipped dialect trigger selects its document and the document is then
/// validated against that trigger's target: a valid document passes, and a
/// document missing the target's required key fails naming it. Without
/// trigger discovery the same documents validate against nothing.
#[test]
fn each_migrated_trigger_selects_and_validates_its_target() {
    let process = CliProcessFixture::new();
    assert!(process.initialize_repository(), "git init");
    let schemas = process.cwd().join("schemas");
    for (name, content) in [
        (
            "claudine.trigger.yaml",
            include_str!("../../../tests/fixtures/schema-triggers/schemas/claudine.trigger.yaml"),
        ),
        (
            "claudine.yaml",
            include_str!("../../../tests/fixtures/schema-triggers/schemas/claudine.yaml"),
        ),
        (
            "inline-compose.trigger.yaml",
            include_str!("../../../tests/fixtures/schema-triggers/schemas/inline-compose.trigger.yaml"),
        ),
        (
            "inline-compose.yaml",
            include_str!("../../../tests/fixtures/schema-triggers/schemas/inline-compose.yaml"),
        ),
        (
            "sequence.trigger.yaml",
            include_str!("../../../tests/fixtures/schema-triggers/schemas/sequence.trigger.yaml"),
        ),
        (
            "sequence.yaml",
            include_str!("../../../tests/fixtures/schema-triggers/schemas/sequence.yaml"),
        ),
    ] {
        write(&schemas.join(name), content);
    }
    let docs = process.cwd().join("docs");

    let cases: Vec<Case> = vec![
        ("claudine_valid.md", "kind: claudine\nprovider: claude\n".into(), true, None),
        ("claudine_invalid.md", "kind: claudine\n".into(), false, Some("\"provider\" is a required property")),
        ("inline_valid.md", "prompt: Explain.\noutput: out.md\n".into(), true, None),
        ("inline_invalid.md", "prompt: Explain.\n".into(), false, Some("\"output\" is a required property")),
        ("sequence_valid.md", "steps: []\nsequence_name: nightly\n".into(), true, None),
        ("sequence_items_valid.md", "steps: [1, a, null]\nsequence_name: nightly\n".into(), true, None),
        ("sequence_invalid.md", "steps: [build]\n".into(), false, Some("\"sequence_name\" is a required property")),
        // A null `steps` is absent, so no dialect is selected.
        ("steps_null.md", "steps: null\n".into(), true, None),
    ];
    let documents = write_cases(&docs, &cases);
    assert_cases(&process, &[], &cases, &documents);

    let untriggered: Vec<Case> = cases.iter().map(|(name, frontmatter, ..)| (*name, frontmatter.clone(), true, None)).collect();
    assert_cases(&process, &["--disable", "schema-triggers"], &untriggered, &documents);
}

/// A `state: object(generated; required)` property: authored documents may
/// omit it, but a present value must be an object and never null, while the
/// optional `previous_state`/`next_state` (`any`) admit null.
#[test]
fn generated_required_object_state_stays_an_object() {
    let process = CliProcessFixture::new();
    let dir = process.cwd();
    write(
        &dir.join("sequence-state.yaml"),
        "$schema:\n  state: object(generated; required)\n  previous_state: any\n  next_state: any\n",
    );
    let schema = |values: &str| format!("$schema: ./sequence-state.yaml\n{values}");

    let cases: Vec<Case> = vec![
        ("state_omitted.md", schema(""), true, None),
        ("state_object.md", schema("state:\n  phase: draft\n"), true, None),
        ("state_null.md", schema("state: null\n"), false, Some("null is not of type \"object\"")),
        ("state_number.md", schema("state: 5\n"), false, Some("5 is not of type \"object\"")),
        ("state_list.md", schema("state: [1]\n"), false, Some("is not of type \"object\"")),
        ("neighbor_states.md", schema("previous_state: null\nnext_state: { step: 2 }\n"), true, None),
    ];
    let documents = write_cases(dir, &cases);

    assert_cases(&process, &["--disable", "schema-triggers"], &cases, &documents);
}

/// Shipped schemas are compiled in: their reserved names, and the shipped
/// `kind: list`, need no checkout.
#[test]
fn shipped_schemas_resolve_outside_any_checkout() {
    let process = CliProcessFixture::new();
    let cases: Vec<Case> = vec![
        ("config.md", "$schema:\n  p: permissions@darkmatter:config\np: {network: ask}\n".into(), true, None),
        ("config_invalid.md", "$schema:\n  p: permissions@darkmatter:config\np: {network: maybe}\n".into(), false, Some("maybe")),
        ("host.md", "$schema:\n  d: detail-field@darkmatter:host\nd: 5\n".into(), false, Some("5")),
        ("partial.md", "$schema:\n  t: timing@darkmatter:timing\nt: {total_ms: 5}\n".into(), true, None),
        ("partial_invalid.md", "$schema:\n  t: timing@darkmatter:timing\nt: {total_ms: soon}\n".into(), false, Some("soon")),
    ];
    let documents = write_cases(process.cwd(), &cases);
    assert_cases(&process, &[], &cases, &documents);

    let list = process.cwd().join("list.yaml");
    for (text, valid) in [("kind: list\nlist: [a]\n", true), ("kind: list\nlist: 5\n", false)] {
        write(&list, text);
        let record = &validate(&process, &[], std::slice::from_ref(&list))["list.yaml"];
        assert_eq!(record["valid"], valid, "{text}: {record}");
    }
}

/// `md` reads Darkmatter's own namespace files as it reads any host's.
#[test]
fn each_built_in_namespace_file_validates_in_a_checkout() {
    let process = CliProcessFixture::new();
    let folder = process.cwd().join("darkmatter/registration");
    for (name, text) in [
        ("classification", include_str!("../../../registration/partials/classification.yaml")),
        ("context-variables", include_str!("../../../registration/partials/context-variables.yaml")),
        ("error", include_str!("../../../registration/partials/error.yaml")),
        ("fm", include_str!("../../../registration/partials/fm.yaml")),
        ("functions", include_str!("../../../registration/partials/functions.yaml")),
        ("lifecycle", include_str!("../../../registration/partials/lifecycle.yaml")),
        ("mutations", include_str!("../../../registration/partials/mutations.yaml")),
        ("md-lifecycle", include_str!("../../../registration/partials/md-lifecycle.yaml")),
        ("style", include_str!("../../../registration/partials/style.yaml")),
        ("timing", include_str!("../../../registration/partials/timing.yaml")),
        ("user-event", include_str!("../../../registration/partials/user-event.yaml")),
    ] {
        write(&folder.join(format!("partials/{name}.yaml")), text);
    }
    write(
        &process.cwd().join("content-policy/schemas/content-policy.yaml"),
        include_str!("../../../../content-policy/schemas/content-policy.yaml"),
    );
    let files = [
        ("fm.yaml", include_str!("../../../registration/fm.yaml")),
        ("ctx.yaml", include_str!("../../../registration/ctx.yaml")),
        ("current.yaml", include_str!("../../../registration/current.yaml")),
        ("env.yaml", include_str!("../../../registration/env.yaml")),
        ("err.yaml", include_str!("../../../registration/err.yaml")),
        ("timing.yaml", include_str!("../../../registration/timing.yaml")),
        ("broken.yaml", "kind: namespace-schema\nnamespace: broken\n$schema:\n    $extends: nothing@./partials/timing.yaml\n"),
    ];
    let documents: Vec<PathBuf> = files.iter().map(|(name, _)| folder.join(name)).collect();
    for ((_, text), path) in files.iter().zip(&documents) {
        write(path, text);
    }
    let records = validate(&process, &[], &documents);
    for (name, _) in files {
        assert_eq!(records[name]["valid"], name != "broken.yaml", "{}", records[name]);
    }
}

#[test]
fn event_template_authoring_uses_the_shipped_passive_contract() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let process = CliProcessFixture::new();
    assert!(process.initialize_repository());
    write(&process.cwd().join("schemas/user-event-template.trigger.yaml"), trigger);
    let path = process.cwd().join("user-events/interpolate/undefined-untyped/event.md");
    for (text, valid, field) in [
        (source.to_string(), true, ""),
        (source.replace("name: nmae", "name: 123"), false, "detail"),
        (source.replace("detail.name", "env.SECRET"), false, "title"),
    ] {
        write(&path, &text);
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&path).output().unwrap();
        assert_eq!(output.status.code(), Some(if valid { 0 } else { 1 }), "{output:?}");
        assert!(output.stderr.is_empty(), "data validation is stdout-only: {output:?}");
        let records = common::schema_validate_records(&output.stdout);
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!(record["valid"], valid, "{record}");
        if !valid {
            let problems = record["problems"].as_array().unwrap();
            assert!(problems.iter().any(|p| p["path"].as_str().is_some_and(|p| p.contains(field)) && p["line"].is_number()), "{record}");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    }

    // Declaration-reader wiring: a control and two refusals through the
    // shipped contract. A body sentinel that only evaluation could join
    // proves a refused template is never evaluated.
    let sentinel = format!("{source}\nSentinel {{{{ 'EVALUATED' + '-SENTINEL' }}}}\n");
    let (schema_at, example_at) = (sentinel.find("$schema:\n").unwrap(), sentinel.find("example:\n").unwrap());
    let null_detail = format!("{}$schema:\n    detail:\n{}", &sentinel[..schema_at], &sentinel[example_at..]);
    let duplicate = sentinel.replacen("        member: string", "        name: string\n        member: string", 1);
    assert_ne!(duplicate, sentinel, "the duplicated declaration line must exist");
    let detail_line = sentinel[..schema_at].matches('\n').count() + 2;
    let mut records = Vec::new();
    for (text, valid) in [(&sentinel, true), (&null_detail, false), (&duplicate, false)] {
        write(&path, text);
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&path).output().unwrap();
        assert_eq!(output.status.code(), Some(if valid { 0 } else { 1 }), "{output:?}");
        let printed = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        assert!(!printed.contains("EVALUATED-SENTINEL"), "{printed}");
        let mut parsed = common::schema_validate_records(&output.stdout);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0]["valid"], valid, "{}", parsed[0]);
        records.push(parsed.remove(0));
    }
    let problem = &records[1]["problems"].as_array().unwrap()[0];
    assert_eq!((problem["path"].as_str(), problem["line"].as_u64(), problem["column"].as_u64()),
        (Some("/$schema/detail"), Some(detail_line as u64), Some(5)), "{}", records[1]);
    // A duplicate key fails the frontmatter loader before any schema is
    // applied; the loader names the key. (The line it reports is relative
    // to the nested mapping, so it is not asserted here.)
    let record = &records[2];
    assert_eq!(record["error"], "frontmatter_parse", "{record}");
    assert!(record["message"].as_str().unwrap().contains("$schema.detail: duplicate entry with key \"name\""), "{record}");
}

#[test]
fn document_event_template_uses_the_shipped_contract_and_reports_invalid_detail() {
    let source = include_str!("../../../user-events/schema/malformed/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let process = CliProcessFixture::new();
    assert!(process.initialize_repository());
    write(&process.cwd().join("schemas/user-event-template.trigger.yaml"), trigger);
    let path = process.cwd().join("user-events/schema/malformed/event.md");
    let invalid = source.replace("        reason: grammar\n", "        reason: 123\n");
    assert_ne!(invalid, source, "the example's reason must be load-bearing");
    for (text, valid) in [(source.to_string(), true), (invalid, false)] {
        write(&path, &text);
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&path).output().unwrap();
        assert_eq!(output.status.code(), Some(if valid { 0 } else { 1 }), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let records = common::schema_validate_records(&output.stdout);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["valid"], valid);
        if !valid {
            assert!(records[0]["problems"].as_array().unwrap().iter().any(|problem| {
                problem["path"].as_str().is_some_and(|path| path.contains("detail")) && problem["line"].is_number()
            }), "{records:?}");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "validation must remain passive");
    }
}

#[test]
fn execution_template_round_trip_uses_the_shipped_authoring_path() {
    let source = include_str!("../../../user-events/agent/plan-capped/weekly/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let process = CliProcessFixture::new();
    assert!(process.initialize_repository());
    write(&process.cwd().join("schemas/user-event-template.trigger.yaml"), trigger);
    let path = process.cwd().join("user-events/agent/plan-capped/weekly/event.md");
    let invalid = source.replace("provider: example-provider", "provider: 123");
    assert_ne!(invalid, source, "the example's provider must be load-bearing");
    for (text, valid) in [(source, true), (invalid.as_str(), false), (source, true)] {
        write(&path, text);
        let before = std::fs::read_to_string(&path).unwrap();
        let output = process.command().args(["schema", "validate", "--output", "json"]).arg(&path).output().unwrap();
        assert_eq!(output.status.code(), Some(if valid { 0 } else { 1 }), "{output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let records = common::schema_validate_records(&output.stdout);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0]["valid"], valid, "{records:?}");
        if !valid {
            assert!(records[0]["problems"].as_array().unwrap().iter().any(|problem| {
                problem["path"] == "/example/detail/provider" && problem["line"].is_number()
            }), "{records:?}");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    }
}
