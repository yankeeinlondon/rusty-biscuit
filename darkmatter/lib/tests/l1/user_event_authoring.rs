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
    std::fs::write(dir.path().join("schemas/user-event-template.trigger.yaml"), trigger.replace("user_event_template@./partials/user-event-template.yaml", "user_event_template@darkmatter:user-event-template")).unwrap();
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
    std::fs::write(dir.path().join("schemas/user-event-template.trigger.yaml"), trigger.replace("user_event_template@./partials/user-event-template.yaml", "user_event_template@darkmatter:user-event-template")).unwrap();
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
