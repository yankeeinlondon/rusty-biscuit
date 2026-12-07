//! F2/L1: Claudine's `sequence/*` wrappers send a typed `reason` token and
//! only the facts the `claudine.sequence_facts` claim lists, and the shipped
//! templates render them without the fallback or the native message.

use std::path::{Path, PathBuf};

use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;

use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::composition::{CompositionError, ExecutableField, SequenceLoadCause, SequenceSite};

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The occurrence a report and a lifecycle handler both receive, proven
/// against the producer index and rendered from its template.
fn proven(error: &CompositionError, code: &str, reason: &str) -> (EventOccurrence, darkmatter::findings::Diagnostic) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error:?} has no occurrence"));
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}: {:#}", occurrence.facts().detail());
    check_occurrence("claudine.sequence_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code: {:#?}", event.facts());
    assert_ne!(event.message(), FALLBACK, "{error:?}: {:#?}", event.facts());
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    assert_eq!(LifecycleErrorInfo::from_composition_error(error).to_value()["detail"], serde_json::to_value(&record).unwrap()["detail"]);
    (occurrence, record)
}

fn message(occurrence: &EventOccurrence) -> String {
    occurrence.finished().message().to_string()
}

fn site(file: &Path, property: &str) -> Box<SequenceSite> {
    Box::new(SequenceSite::at(file, property))
}

#[test]
fn conflicts_name_the_executables_writers_and_cycle() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("seq.yaml");
    let forward = |path: &Path| biscuit_file::to_forward_slash_string(path);

    let error = CompositionError::SequenceExclusiveExecutable { index: 1, fields: vec!["shell".into(), "prompt".into()], site: site(&file, "sequence[1]") };
    let (occurrence, _) = proven(&error, "sequence/conflict", "exclusive_executable");
    assert_eq!(occurrence.facts().detail()["step"], 2);
    assert!(message(&occurrence).contains("Step 2 declares more than one executable: shell, prompt"), "{}", message(&occurrence));

    let target = directory.path().join("out.md");
    let error = CompositionError::SequenceWriteBackCollision {
        group: "fan".into(), target: target.clone(), first: "a".into(), second: "b".into(), site: site(&file, "sequence[0]"),
    };
    let (occurrence, _) = proven(&error, "sequence/conflict", "write_back_collision");
    assert_eq!(occurrence.facts().detail()["tasks"], serde_json::json!(["a", "b"]));
    assert!(message(&occurrence).contains(&forward(&target)), "{}", message(&occurrence));

    let chain = vec![file.clone(), directory.path().join("task.yaml"), file.clone()];
    let error = CompositionError::SequenceReferenceCycle { chain, site: site(&file, "sequence[0].task") };
    let (occurrence, _) = proven(&error, "sequence/conflict", "reference_cycle");
    assert!(message(&occurrence).contains(&forward(&directory.path().join("task.yaml"))), "{}", message(&occurrence));

    // The cycle variants hold no site; the native message named the file,
    // so the file stays the location.
    let error = CompositionError::LifecyclePrepCycle {
        source_path: file.clone(), property: "start[0].prep".into(), target: "./a.md".into(),
        chain: vec!["/w/a.md".into(), "/w/b.md".into()], limit: 8,
    };
    let (occurrence, record) = proven(&error, "sequence/conflict", "prep_cycle");
    assert_eq!(record.source.as_ref().and_then(|source| source.file.as_deref()), Some(file.as_path()));
    assert!(message(&occurrence).contains("more than 8 hops"), "{}", message(&occurrence));
    let error = CompositionError::LifecycleProxyCycle {
        source_path: file.clone(), target: "./a.md".into(), chain: vec!["/w/a.md".into()], limit: 4,
    };
    proven(&error, "sequence/conflict", "proxy_cycle");

    let error = CompositionError::SequenceGroupCatalogLookup {
        name: "review".into(), path: directory.path().join("groups.yaml"), problem: "is defined more than once".into(),
        failure: crate::composition::error::GroupCatalogFailure::Duplicate, available: vec!["review".into()], site: site(&file, "sequence[0].group"),
    };
    let (occurrence, _) = proven(&error, "sequence/conflict", "group_catalog_duplicate");
    assert!(occurrence.facts().detail().get("suggestions").is_none());
}

#[test]
fn wrong_shapes_name_the_value_and_its_type() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("seq.yaml");
    let cases: Vec<(CompositionError, &str, &str)> = vec![
        (CompositionError::SequenceOperationMismatch {
            executable: ExecutableField::Compose, reference: "./p.md".into(), target: directory.path().join("p.md"),
            class: Some(crate::composition::DocumentClass::InlineCompose), site: site(&file, "sequence[0].compose"),
        }, "operation_mismatch", "Run it with `inline-compose:`"),
        (CompositionError::SequenceSourceShape { actual_type: "number", list_only: false, site: site(&file, "sequence") },
            "source_shape", "`sequence` is number"),
        (CompositionError::SequenceSourceShape { actual_type: "object", list_only: true, site: site(&file, "sequence") },
            "source_not_a_list", "is object"),
        (CompositionError::SequenceExternalWrongType { path: file.clone(), problem: "the `list:` shape was removed".into(), site: site(&file, "list") },
            "retired_list_key", "Rename `list:` to `sequence:`"),
        (CompositionError::SequenceExternalWrongType { path: file.clone(), problem: "wrong root".into(), site: Box::new(SequenceSite::file(&file)) },
            "external_wrong_type", "does not have the structure of a sequence file"),
        (CompositionError::SequenceStepNameWrongType { index: 0, found: "number".into(), site: site(&file, "sequence[0].name") },
            "step_name_wrong_type", "Step 1 has a `name` of type number"),
        (CompositionError::SequenceDefaultValuesInvalid { key: None, problem: "must be a mapping, got list".into(), site: site(&file, "sequence[0].default-values") },
            "default_values_not_mapping", "is not a mapping"),
        (CompositionError::SequenceOffsetNotAList { path: "a.b".into(), found: "object".into(), site: site(&file, "sequence") },
            "offset_not_a_list", "`a.b` selects object"),
        (CompositionError::SequenceOperatorItemNotObject { operator: "map".into(), index: 2, found: "string".into(), site: site(&file, "sequence") },
            "operator_item_not_object", "item 3 is string"),
        (CompositionError::SequenceNullItem { index: 0, site: site(&file, "sequence[0]") }, "null_item", "item 1 is `null`"),
        (CompositionError::SequenceGroupInvalid { fault: crate::composition::Fault::of(crate::composition::SequenceRule::GroupLegType).item(1).actual_type("string"), group: "fan".into(), origin: file.clone(), problem: "task 1 must be an object".into(), site: site(&file, "sequence[0].group") },
            "group_invalid", "Task 1 of the group is string. Write each entry of the group's `tasks:` as an object.\n\nThe group is `fan`."),
        (CompositionError::SequenceTaskInvalidSideEffect { fault: crate::composition::Fault::of(crate::composition::SequenceRule::SideEffectCommunication).subject("say"), task: "step 1 (`notify`)".into(), problem: "`say` is a communication action".into(), site: site(&file, "sequence[0].side_effect") },
            "side_effect_not_effect", "The `side_effect` of step 1 (\\`notify\\`) is `say`, a communication action."),
        (CompositionError::sequence_invalid(crate::composition::Fault::of(crate::composition::SequenceRule::StepType).item(1).actual_type("number"), "a step must be a string or an object", SequenceSite::at(&file, "sequence[0]")),
            "sequence_invalid", "Step 1 is number. Write each step as a string or an object."),
        (CompositionError::SequenceGroupCatalogLookup {
            name: "review".into(), path: directory.path().join("groups.yaml"), problem: "is not an object".into(),
            failure: crate::composition::error::GroupCatalogFailure::NotObject, available: Vec::new(), site: site(&file, "sequence[0].group"),
        }, "group_catalog_not_object", "but it is not a group object"),
    ];
    for (error, reason, sentence) in cases {
        let (occurrence, _) = proven(&error, "sequence/invalid-type", reason);
        assert!(message(&occurrence).contains(sentence), "{reason}: {}", message(&occurrence));
    }

    // A declaration's file is the location the native message named.
    let error = CompositionError::SequenceDeclarationShape { fault: crate::composition::Fault::of(crate::composition::SequenceRule::DeclarationNull), source_path: file.clone(), property: "$state".into(), message: "`$state` cannot be null".into() };
    let (occurrence, record) = proven(&error, "sequence/invalid-type", "declaration_shape");
    assert_eq!(record.source.as_ref().and_then(|source| source.file.as_deref()), Some(file.as_path()));
    assert!(message(&occurrence).contains("`$state` is `null`. Give it a value"), "{}", message(&occurrence));
}

#[test]
fn missing_values_name_what_is_missing() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("seq.yaml");
    let cases: Vec<(CompositionError, &str, &str)> = vec![
        (CompositionError::SequenceEmpty { site: site(&file, "sequence") }, "empty", "The sequence list is empty"),
        (CompositionError::SequenceStepNameMissing { index: 1, site: site(&file, "sequence[1]") }, "step_name_missing", "Step 2 has no `name`"),
        (CompositionError::SequenceOffsetMissing { path: "a.b".into(), failed_at: "a.b".into(), found: "object".into(), site: site(&file, "sequence") },
            "offset_missing", "`a.b` is not present in the object"),
        (CompositionError::SequenceOperatorMissingField { operator: "map".into(), field: "title".into(), index: 0, site: site(&file, "sequence") },
            "operator_missing_field", "reads `title`, but item 1 does not have it"),
        (CompositionError::SequenceOperatorEmptyName { index: 0, expression: "item.id".into(), site: site(&file, "sequence") },
            "operator_empty_name", "`template(item.id)` produced an empty name for item 1"),
        (CompositionError::sequence_undefined(&file), "sequence_undefined", "it is not a sequence document"),
        (CompositionError::SequenceStepNotExecutable { step: 1, name: "check".into(), path: file.clone(), site: site(&file, "sequence[0]") },
            "step_not_executable", "Step 1 (`check`) has nothing to run"),
        (CompositionError::MarkdownSequenceWithoutAction { site: site(&file, "sequence") },
            "markdown_sequence_without_action", "has nothing to run for its rows"),
        (CompositionError::SequenceGroupCatalogLookup {
            name: "reveiw".into(), path: directory.path().join("groups.yaml"), problem: "is not defined".into(),
            failure: crate::composition::error::GroupCatalogFailure::Missing, available: vec!["review".into()], site: site(&file, "sequence[0].group"),
        }, "group_catalog_missing", "- `review`"),
    ];
    for (error, reason, sentence) in cases {
        let (occurrence, _) = proven(&error, "sequence/missing", reason);
        assert!(message(&occurrence).contains(sentence), "{reason}: {}", message(&occurrence));
    }
}

#[test]
fn a_missing_target_names_its_reference_and_the_file_looked_for() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("seq.yaml");
    let context = biscuit_file::FileResolutionContext::new(directory.path());
    let resolution = biscuit_file::FileReference::new("./draft.md").unwrap().resolve_detailed(&context);
    let error = CompositionError::SequenceReferenceResolution {
        field: ExecutableField::Prompt, reference: "./draft.md".into(),
        resolution: Some(Box::new(crate::harness::ResolutionDetail::from_detailed(&resolution))),
        site: site(&file, "sequence[0].prompt"), source: SequenceLoadCause::NotFound { glob_hint: None },
    };
    let (occurrence, _) = proven(&error, "sequence/missing-file", "reference_not_found");
    let resolved = biscuit_file::to_forward_slash_string(&directory.path().join("./draft.md"));
    assert_eq!(occurrence.facts().detail()["resolved"], resolved.as_str());
    assert!(message(&occurrence).contains("names no file. Create the file, or correct the reference."), "{}", message(&occurrence));

    let error = CompositionError::SequenceReferenceResolution {
        field: ExecutableField::Task, reference: "./t*.yaml".into(), resolution: None, site: site(&file, "sequence[0].task"),
        source: SequenceLoadCause::NotFound { glob_hint: biscuit_file::ResolutionFailure::NoMatch.glob_hint("./t*.yaml") },
    };
    let (occurrence, _) = proven(&error, "sequence/missing-file", "reference_not_found");
    assert_eq!(occurrence.facts().detail()["literal_glob"], true);
    assert!(message(&occurrence).contains("reads `*`, `?`, and `[` literally"), "{}", message(&occurrence));

    let document = directory.path().join("doc.md");
    let source = crate::harness::resolve::resolve_harness_path("./missing.md", &document, &context).unwrap_err();
    let error = CompositionError::InvalidFileReference {
        context: Box::new(crate::composition::FileReferenceContext {
            source_path: document.clone(), event: Some("initialize".into()),
            property: "initialize[0].proxy".into(), reference: "./missing.md".into(), hint: "Create the target first".into(),
        }),
        source,
    };
    let (occurrence, _) = proven(&error, "sequence/missing-file", "invalid_file_reference");
    assert_eq!(occurrence.facts().detail()["event"], "initialize");
    assert!(message(&occurrence).contains("`initialize[0].proxy` names `./missing.md`"), "{}", message(&occurrence));
}

#[test]
fn refusals_name_the_refused_construct() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("seq.yaml");
    let path = |name: &str| -> PathBuf { directory.path().join(name) };
    let cases: Vec<(CompositionError, &str, &str)> = vec![
        (CompositionError::SequenceDefaultValuesInvalid { key: Some("seq".into()), problem: "reserved".into(), site: site(&file, "sequence[0].default-values.seq") },
            "default_values_reserved_key", "Remove `seq` from `default-values`"),
        (CompositionError::SequenceReservedTemplateKey { key: "step".into(), site: site(&file, "template.step") },
            "reserved_template_key", "Remove `step` from `template`"),
        (CompositionError::SequenceTaskOptionInvalid { fault: crate::composition::Fault::of(crate::composition::SequenceRule::OptionNotRead),
            option: "with".into(), executable: Some(ExecutableField::Task), inline: false, hint: "move it".into(), site: site(&file, "sequence[0].with"),
        }, "task_option_invalid", "A `task:` task does not take `with`.\n\nMove it to a task whose executable reads it. This task takes"),
        (CompositionError::SequenceTaskOptionInvalid { fault: crate::composition::Fault::of(crate::composition::SequenceRule::LoopOnBodyStep),
            option: "loop".into(), executable: None, inline: false, hint: "move it".into(), site: site(&file, "sequence[0].loop"),
        }, "task_option_invalid", "A step that runs the document's body takes no `loop`.\n\nPut `loop:` at the sequence document's root"),
        (CompositionError::SequenceTaskTargetInvalid {
            executable: ExecutableField::Prompt, authored: "./p.md -> a".into(), problem: "offset".into(), site: site(&file, "sequence[0].prompt"),
        }, "task_target_invalid", "not `./p.md -> a`"),
        (CompositionError::SequenceReservedStateKey { index: 0, key: "seq".into(), site: site(&file, "sequence[0].seq") },
            "reserved_state_key", "Step 1 uses the reserved key `seq`"),
        (CompositionError::SequenceUnknownTaskField {
            key: "promt".into(), executable: ExecutableField::Prompt, allowed: vec!["prompt".into()], suggestion: Some("prompt".into()),
            site: site(&file, "sequence[0].promt"),
        }, "unknown_task_field", "Did you mean `prompt`?"),
        (CompositionError::SequenceSourceSyntax {
            authored: "t.yaml::name(a".into(), problem: crate::composition::error::SourceSyntaxProblem::UnclosedOperator { operator: "name".into() },
            site: site(&file, "sequence"),
        }, "source_unclosed_operator", "the operator `name` is missing its closing"),
        (CompositionError::SequenceSourceSyntax {
            authored: "t.yaml::name(a) x".into(), problem: crate::composition::error::SourceSyntaxProblem::TrailingText { text: "x".into() },
            site: site(&file, "sequence"),
        }, "source_trailing_text", "`x` follows the operator"),
        (CompositionError::SequenceUnknownOperator { operator: "sort".into(), site: site(&file, "sequence") },
            "unknown_operator", "`sort` is not a sequence source operator"),
        (CompositionError::SequenceOperatorArity { operator: "map".into(), expected: 2, found: 1, site: site(&file, "sequence") },
            "operator_arity", "takes 2 arguments, but 1 was given"),
        (CompositionError::SequenceOffsetUnsupported { path: path("d.jsonl"), format: "JSONL".into(), site: site(&file, "sequence") },
            "offset_unsupported", "it is a JSONL file"),
        (CompositionError::SequenceReferenceInvalid { fault: crate::composition::Fault::of(crate::composition::SequenceRule::KindMismatch).value("group").other("task"),
            context: "task file".into(), path: path("t.yaml"), problem: "it is not `kind: task`".into(), site: site(&file, "sequence[0].task"),
        }, "reference_invalid", "cannot be used: it declares `kind: group`, but it is referenced as a `kind: task` document"),
        (CompositionError::SequenceNestedSequence { path: path("inner.md"), referenced_from: file.clone(), site: site(&file, "sequence[0].prompt") },
            "nested_sequence", "runs it as a prompt task"),
        (CompositionError::MarkdownRowAction {
            document: path("rows.md"), source_path: path("rows.md"), property: "prompt".into(), row: Some(2), name: Some("b".into()),
            site: site(&path("rows.md"), "sequence[1].prompt"), related: None,
        }, "markdown_row_action", "Row 2 (b) of this Markdown sequence"),
        (CompositionError::ListNotRunnable { site: site(&path("list.yaml"), "kind"), related: Some(site(&file, "sequence[0].sequence")) },
            "list_not_runnable", "cannot run as an executable"),
        (CompositionError::SequenceUnsupportedConstruct { fault: crate::composition::Fault::of(crate::composition::SequenceRule::DirectTask).subject("task"),
            construct: "group `loop`".into(), detail: "its commit semantics are not settled".into(), site: site(&file, "sequence[0].group.loop"),
        }, "unsupported_construct", "A `kind: task` document cannot be run directly"),
        (CompositionError::SequenceTaskWithReserved { task: "t".into(), key: "seq".into(), site: site(&file, "sequence[0].with.seq") },
            "with_reserved_key", "`with.seq` in the task `t`"),
        (CompositionError::SequenceTaskUnsupported { fault: crate::composition::Fault::of(crate::composition::SequenceRule::ProxyTargetUnapproved).subject("./next.md"),
            task: "t".into(), construct: "container proxy".into(), detail: "the target was not approved".into(), site: site(&file, "sequence[0]"),
        }, "task_unsupported", "The task `t` proxies to `./next.md`, which was not approved"),
        (CompositionError::SequenceInteractiveRejected { path: file.clone(), site: site(&file, "interactive") },
            "interactive_rejected", "cannot set `interactive: true`"),
    ];
    for (error, reason, sentence) in cases {
        let (occurrence, _) = proven(&error, "sequence/not-allowed", reason);
        assert!(message(&occurrence).contains(sentence), "{reason}: {}", message(&occurrence));
    }

    let error = CompositionError::SequenceDeclarationMisplaced { fault: crate::composition::Fault::of(crate::composition::SequenceRule::DeclarationOnLeafTask),
        source_path: file.clone(), property: "sequence[0].$state".into(), hint: "declare it beside an inline `sequence:` list".into(),
    };
    let (_, record) = proven(&error, "sequence/not-allowed", "declaration_misplaced");
    assert_eq!(record.source.as_ref().and_then(|source| source.file.as_deref()), Some(file.as_path()));
}

fn strings<'a>(value: &'a serde_json::Value, found: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::String(text) => found.push(text),
        serde_json::Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        serde_json::Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

/// Two refusals of one kind, written by the real grammar, differ in `rule`
/// and in their message, and neither sends the text the grammar composed.
#[test]
fn a_refused_sequence_sends_the_rule_it_breaks() {
    use crate::composition::sequence::declarations::reject_declaration_write;
    use crate::composition::sequence::grammar::validate_task_grammar;
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("seq.yaml");
    let task = |value: serde_json::Value| -> CompositionError {
        validate_task_grammar(value.as_object().unwrap(), &file, "sequence[0]").unwrap_err()
    };
    let cases: Vec<(CompositionError, &str, &str)> = vec![
        (task(serde_json::json!({"shell": "ls", "loop": {"until": "true"}})), "sequence/not-allowed", "loop_on_leaf_task"),
        (task(serde_json::json!({"task": "./t.yaml", "loop": {"until": "true"}})), "sequence/not-allowed", "loop_on_task_reference"),
        (task(serde_json::json!({"task": "./t.yaml", "timeout": "5s"})), "sequence/not-allowed", "option_on_task_reference"),
        (task(serde_json::json!({"group": {"tasks": [3]}})), "sequence/invalid-type", "group_leg_type"),
        (reject_declaration_write("template.desc", &file, "a setter").unwrap_err(), "sequence/not-allowed", "declaration_from_setter"),
    ];
    let mut seen: Vec<(String, String)> = Vec::new();
    for (error, code, rule) in cases {
        let reason = failure_diagnostics(&error, &ReportContext::default()).remove(0).event.occurrence().unwrap().facts().detail()["reason"]
            .as_str().unwrap().to_string();
        let (occurrence, _) = proven(&error, code, &reason);
        let detail = occurrence.facts().detail().clone();
        assert_eq!(detail["rule"], rule, "{error:?}: {detail:#}");
        let inner = match &error {
            CompositionError::SequenceTaskOptionInvalid { hint, .. } | CompositionError::SequenceDeclarationMisplaced { hint, .. } => hint.clone(),
            CompositionError::SequenceGroupInvalid { problem, .. } => problem.clone(),
            other => panic!("unexpected {other:?}"),
        };
        let text = message(&occurrence);
        assert!(!text.contains(&inner), "{rule}: the message repeats `{inner}`: {text}");
        let mut found = Vec::new();
        strings(&detail, &mut found);
        assert!(found.iter().all(|value| !value.contains(&inner)), "{rule}: detail carries `{inner}`: {detail:#}");
        assert!(seen.iter().all(|(other_rule, other_text)| other_rule != rule && *other_text != text), "{rule} repeats an earlier case: {text}");
        seen.push((rule.to_string(), text));
    }
}
