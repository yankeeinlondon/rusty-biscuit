use std::collections::HashMap;
use biscuit_file::FileResolutionContext;
use darkmatter::markdown::{Markdown, schemas::DarkmatterSchemas};

#[test]
fn matched_template_keeps_declarations_passive_and_reports_detail_location() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::create_dir(dir.path().join("schemas")).unwrap();
    let file = dir.path().join("user-events/interpolate/undefined-untyped/event.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(dir.path().join("schemas/user-event-template.trigger.yaml"), trigger).unwrap();
    std::fs::write(&file, source).unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), None, HashMap::new()).with_repository_root(dir.path());
    let api = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap();
    assert!(api.discovery_findings().is_empty(), "{:?}", api.discovery_findings());
    let md = Markdown::try_from(file.as_path()).unwrap();
    assert_eq!(api.user_event_template_prefix(&md).as_deref(), Some("interpolate/undefined-untyped"));
    assert!(api.pending_templates_for(&md).is_empty());
    let (report, summary) = api.validate_summarized(&md).unwrap();
    assert!(report.valid, "{:?}", report.problems);
    assert!(!summary.layers.document, "detail declaration must not become the document contract");
    assert_eq!(summary.layers.triggers.len(), 1);
    let invalid = source.replace("name: nmae", "name: 123");
    assert_ne!(invalid, source, "the example name is load-bearing");
    std::fs::write(&file, &invalid).unwrap();
    let report = api.validate(&Markdown::try_from(file.as_path()).unwrap()).unwrap();
    assert!(!report.valid);
    assert!(report.problems.iter().any(|problem| problem.path.contains("detail") && problem.line.is_some()), "{:?}", report.problems);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), invalid);
}

#[test]
fn ordinary_document_does_not_activate_template_route() {
    let source = "---\n$schema:\n  title: string(required)\n---\nBody\n";
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), None, HashMap::new());
    let api = DarkmatterSchemas::new(context);
    let md = Markdown::from(source);
    assert!(api.user_event_template_prefix(&md).is_none());
    assert!(api.prepare_user_event_template(&md).unwrap().is_none());
    assert!(!api.validate(&md).unwrap().valid);
}

#[test]
fn event_template_trigger_refuses_null_wrong_type_and_empty_path_matchers() {
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::create_dir(dir.path().join("schemas")).unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), None, HashMap::new()).with_repository_root(dir.path());
    let file = dir.path().join("schemas/user-event-template.trigger.yaml");
    for value in ["null", "123", "''"] {
        let edited = trigger.replace("'./user-events/**/event.md'", value);
        assert_ne!(edited, trigger);
        std::fs::write(&file, edited).unwrap();
        let api = DarkmatterSchemas::new(context.clone()).with_trigger_discovery().unwrap();
        assert_eq!(api.discovery_findings().len(), 1, "{value}: {:?}", api.discovery_findings());
        let finding = &api.discovery_findings()[0];
        assert!(finding.message().contains("path"), "{finding:?}");
    }
}

#[test]
fn unregistered_template_path_still_blocks_document_schema_reads() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::create_dir(dir.path().join("schemas")).unwrap();
    let path = dir.path().join("user-events/not-registered/event.md");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, source.replace("name: string(required)", "name: Secret@./must-not-read.yaml")).unwrap();
    std::fs::write(dir.path().join("schemas/user-event-template.trigger.yaml"), trigger).unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), None, HashMap::new()).with_repository_root(dir.path());
    let api = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap();
    let md = Markdown::try_from(path.as_path()).unwrap();
    assert_eq!(api.user_event_template_prefix(&md).as_deref(), Some("not-registered"));
    assert!(api.pending_templates_for(&md).is_empty());
    let effective = api.effective_for(&md).unwrap().unwrap();
    assert!(!effective.layers().document);
    assert!(!effective.dependencies().iter().any(|path| path.ends_with("must-not-read.yaml")));
    let report = api.validate(&md).unwrap();
    assert!(!report.valid);
    assert!(report.problems.iter().any(|problem| problem.message.contains("not-registered")), "{:?}", report.problems);
}

const STRICT_RESUME: &str = "---
title: Resume refused
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        reason: string(required)
        event: string
detail-usage:
    event: lifecycle
example:
    code: lifecycle/not-allowed/resume
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: resume_incompatible
        event: start
---
Refused: {{ err.detail.reason }}.
";

#[test]
fn authoring_route_prepares_detail_usage_and_locates_its_refusals() {
    let trigger = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::create_dir(dir.path().join("schemas")).unwrap();
    std::fs::write(dir.path().join("schemas/user-event-template.trigger.yaml"), trigger).unwrap();
    let file = dir.path().join("user-events/lifecycle/not-allowed/resume/event.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), None, HashMap::new()).with_repository_root(dir.path());
    let api = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap();
    std::fs::write(&file, STRICT_RESUME).unwrap();
    let md = Markdown::try_from(file.as_path()).unwrap();
    let prepared = api.prepare_user_event_template(&md).unwrap().unwrap();
    assert_eq!(prepared.detail_usage().unwrap().len(), 1);
    assert!(api.validate(&md).unwrap().valid);
    let null = STRICT_RESUME.replace("detail-usage:\n    event: lifecycle", "detail-usage: null");
    assert_ne!(null, STRICT_RESUME);
    std::fs::write(&file, &null).unwrap();
    let error = api.prepare_user_event_template(&Markdown::try_from(file.as_path()).unwrap()).unwrap_err();
    assert_eq!(error.classification.as_str(), "schema/invalid-type", "{error}");
    assert_eq!(error.problem.as_ref().map(|problem| problem.reason.as_str()), Some("invalid_detail_usage_shape"));
    assert!(null[error.offset..].starts_with("detail-usage"), "{error} at {}", error.offset);
    // The document loader refuses a duplicate usage key before the template
    // route sees it, at the duplicate's line.
    let duplicate = STRICT_RESUME.replace("    event: lifecycle\n", "    event: lifecycle\n    event: report\n");
    std::fs::write(&file, &duplicate).unwrap();
    let error = Markdown::try_from(file.as_path()).unwrap_err().to_string();
    assert!(error.contains("duplicate entry with key \"event\""), "{error}");
    // The detail declaration reader on the same route: `detail: null` is
    // refused at its key with the declaration's path, and a duplicate detail
    // key is refused by the document loader before preparation.
    let null_detail = STRICT_RESUME.replace(
        "    detail:\n        $constraints: {closed: true}\n        reason: string(required)\n        event: string\n", "    detail: null\n");
    assert_ne!(null_detail, STRICT_RESUME);
    std::fs::write(&file, &null_detail).unwrap();
    let error = api.prepare_user_event_template(&Markdown::try_from(file.as_path()).unwrap()).unwrap_err();
    assert_eq!((error.classification.as_str(), error.path.as_str()), ("schema/malformed", "$schema.detail"), "{error}");
    assert!(null_detail[error.offset..].starts_with("detail: null"), "{error} at {}", error.offset);
    let duplicate_detail = STRICT_RESUME.replace("        event: string\n", "        event: string\n        reason: string\n");
    assert_ne!(duplicate_detail, STRICT_RESUME);
    std::fs::write(&file, &duplicate_detail).unwrap();
    let error = Markdown::try_from(file.as_path()).unwrap_err().to_string();
    assert!(error.contains("duplicate entry with key \"reason\""), "{error}");
}

/// The `darkmatter` area's `schemas/` folder is a schema root, so it holds
/// only what a document there may find by name. The registration sources sit
/// outside every root.
#[test]
fn the_package_area_schema_root_holds_the_trigger_and_no_registration_file() {
    let _ = include_str!("../../../schemas/user-event-template.trigger.yaml");
    let area = biscuit_test_harness::manifest_dir!().parent().unwrap().to_path_buf();
    let root = area.join("schemas");
    let context = FileResolutionContext::from_snapshot(area.clone(), None, HashMap::new())
        .with_repository_root(area.parent().unwrap())
        .with_package_area(&area);
    let roots = simplified_schema::roots::SchemaRoots::for_document(&context).unwrap();
    assert!(roots.search_paths().contains(&root), "{roots:?}");
    assert!(!roots.search_paths().iter().any(|path| path.starts_with(area.join("registration"))), "{roots:?}");
    let files = simplified_schema::triggers::enumerate_root_files(&root).unwrap();
    assert_eq!(files, [root.join("user-event-template.trigger.yaml")]);
    let api = DarkmatterSchemas::new(context).with_trigger_discovery().unwrap();
    assert!(api.discovery_findings().is_empty(), "{:?}", api.discovery_findings());
}
