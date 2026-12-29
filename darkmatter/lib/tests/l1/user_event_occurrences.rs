//! F2/L1: authored documents cross the public compose and report projections.

use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::compose::policy::BlockingPolicy;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
use darkmatter::markdown::compose::{ComposeContext, ComposeFailure, ComposeOptions, ComposeReport, ComposeWarning};
use darkmatter::markdown::Markdown;
use darkmatter::user_events::EventSeverity;
use serde_json::json;
use tempfile::TempDir;

const ROOT_CODE: &str = "dm.expression.undeclared_property";
const MEMBER_CODE: &str = "dm.expression.undeclared_member";

fn compose(
    dir: &Path,
    text: &str,
    adjust: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> Result<(Markdown, ComposeReport), Box<ComposeFailure>> {
    let path = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let options = adjust(ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")).with_source_file(path.clone()));
    Markdown::try_from(path.as_path()).unwrap().compose_with_warnings(&crate::request_support::request_at(dir, options))
}

fn warning<'a>(warnings: &'a [ComposeWarning], code: &str) -> &'a ComposeWarning {
    let found: Vec<_> = warnings.iter().filter(|warning| warning.code.as_deref() == Some(code)).collect();
    assert_eq!(found.len(), 1, "{warnings:#?}");
    found[0]
}

#[test]
fn authored_typo_succeeds_with_one_shared_warning_and_optional_suggestion_absent() {
    let dir = TempDir::new().unwrap();
    let (composed, report) = compose(dir.path(), "Hello {{ nmae }}", |options| options).unwrap();
    assert_eq!(composed.content().trim_end(), "Hello");
    let warning = warning(&report.warnings, ROOT_CODE);
    let event = warning.user_event().expect("evaluated absent root has a classified occurrence");
    let projected = warning_diagnostic(warning);
    assert!(Arc::ptr_eq(&event, &projected.user_event().unwrap()));
    assert_eq!(event.severity(), EventSeverity::Warn);
    assert_eq!(event.facts().classification.as_str(), "interpolate/undefined-untyped");
    assert_eq!(event.title(), "Undefined Variable: nmae");
    assert_eq!(event.facts().detail()["name"], "nmae");
    assert_eq!(event.facts().detail()["site"], "interpolation");
    assert_eq!(event.facts().detail()["consequence"], "null");
    assert_eq!(event.facts().detail()["certain"], true);
    assert!(event.facts().detail().get("suggestion").is_none());
    assert!(event.facts().detail().get("member").is_none());
    assert!(event.message().contains("no value at run time"));
    assert!(!event.message().contains("or try"));
    assert_eq!(projected.code, ROOT_CODE, "the Rust adapter retains its internal producer identity");
    assert_eq!(projected.severity, darkmatter::findings::Severity::Warning);
}

#[test]
fn deny_all_keeps_the_stopping_warning_occurrence_and_producer_severity() {
    let dir = TempDir::new().unwrap();
    let failure = compose(dir.path(), "Hello {{ nmae }}", |options| {
        options.with_blocking_policy(BlockingPolicy::default().deny_all())
    }).expect_err("the warning is denied");
    let blocking = failure.error.blocked_diagnostics().expect("typed policy stop");
    let warning = warning(blocking, ROOT_CODE);
    let event = warning.user_event().unwrap();
    let records = error_diagnostics(&failure.error);
    let projected = records.iter().find(|record| record.code == ROOT_CODE).unwrap();
    let from_error = projected.user_event().unwrap();
    assert!(Arc::ptr_eq(&event, &from_error));
    assert_eq!(event.severity(), EventSeverity::Warn);
    assert_eq!(serde_json::to_value(&*event).unwrap(), serde_json::to_value(&*from_error).unwrap());
    let again = error_diagnostics(&failure.error);
    assert!(Arc::ptr_eq(&event, &again.iter().find(|record| record.code == ROOT_CODE).unwrap().user_event().unwrap()));
    assert_eq!(records.iter().filter(|record| record.code == ROOT_CODE).count(), 1);

    let lifecycle = darkmatter::lifecycle::LifecycleErrorInfo::from_error_or_action_with(
        &darkmatter::lifecycle::md_host::MdDiagnostics, "compose", &failure.error,
    );
    assert!(Arc::ptr_eq(&event, &lifecycle.user_event().unwrap()));
    let machine = serde_json::to_value(projected).unwrap();
    assert_eq!(machine, lifecycle.to_value(), "machine and selected lifecycle share every public field");
    for retired in ["msg", "variant", "category", "is_transient", "is_throttled", "is_correctable", "reset_at", "retry_after_ms", "source"] {
        assert!(machine.get(retired).is_none(), "retired public field: {retired}");
    }
    let lifecycle_records = darkmatter::markdown::compose::report_diagnostics::lifecycle_failure_diagnostics(&lifecycle);
    assert_eq!(lifecycle_records.len(), 1);
    let lifecycle_event = lifecycle_records[0].user_event().unwrap();
    assert!(Arc::ptr_eq(&event, &lifecycle_event));
    assert_eq!(serde_json::to_value(&*event).unwrap(), serde_json::to_value(&*lifecycle_event).unwrap());
    let evidence = warning.event.occurrence().unwrap().evidence();
    let projected_evidence = projected.event.occurrence().unwrap().evidence();
    assert_eq!(evidence.excerpt, projected_evidence.excerpt);
    assert_eq!(evidence.notes, projected_evidence.notes);
}

#[test]
fn a_reached_condition_is_classified_by_its_authored_site() {
    let dir = TempDir::new().unwrap();
    let (composed, report) = compose(dir.path(), "::block when=\"nmae\"\nhidden\n::end-block\nvisible\n", |options| options).unwrap();
    assert!(!composed.content().contains("hidden"));
    assert!(composed.content().contains("visible"));
    let event = warning(&report.warnings, ROOT_CODE).user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "condition/undefined-untyped");
    assert_eq!(event.facts().detail()["site"], "condition");
    assert_eq!(event.facts().detail()["consequence"], "null");
    assert_eq!(event.facts().detail()["certain"], true);
    assert_eq!(report.page_blocks_skipped, 1);
}

#[test]
fn member_evidence_and_proved_column_survive_the_report_projection() {
    let dir = TempDir::new().unwrap();
    let text = "---\n$schema:\n  server: \"{ name: string, port: number }\"\nserver: { name: web, port: 80 }\n---\nx {{ server.nmae }}\n";
    let (composed, report) = compose(dir.path(), text, |options| options).unwrap();
    assert_eq!(composed.content().trim_end(), "x");
    let warning = warning(&report.warnings, MEMBER_CODE);
    let projected = warning_diagnostic(warning);
    let event = projected.user_event().unwrap();
    assert_eq!(event.facts().detail()["member"], "nmae");
    assert_eq!(event.facts().detail()["name"], "server");
    assert_eq!(event.title(), "Undefined Member: nmae of server");
    assert!(event.message().contains("which has no such member"), "{}", event.message());
    assert!(event.facts().detail()["declared_type"].as_str().unwrap().contains("name"));
    let location = event.facts().location.as_ref().unwrap();
    assert_eq!(location.line.unwrap().get(), 6);
    assert_eq!(location.column.unwrap().get(), 13);
    assert_eq!(projected.source.as_ref().unwrap().column, Some(13));
    assert!(Arc::ptr_eq(&event, &warning.user_event().unwrap()));
    let evidence = projected.event.occurrence().unwrap().evidence();
    assert_eq!(evidence.excerpt.as_ref().unwrap().text(), "x {{ server.nmae }}");
}

#[test]
fn member_excerpt_uses_a_byte_caret_with_a_character_column() {
    let dir = TempDir::new().unwrap();
    let text = "---\n$schema:\n  server: \"{ name: string }\"\nserver: { name: web }\n---\n😀 {{ server.nmae }}\n";
    let (_, report) = compose(dir.path(), text, |options| options).unwrap();
    let warning = warning(&report.warnings, MEMBER_CODE);
    let record = warning_diagnostic(warning);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().location.as_ref().unwrap().column.unwrap().get(), 13);
    let excerpt = warning.event.occurrence().unwrap().evidence().excerpt.as_ref().unwrap();
    assert_eq!(excerpt.text(), "😀 {{ server.nmae }}");
    assert_eq!(excerpt.caret(), Some("😀 {{ server.".len()));
}

#[test]
fn handled_and_declared_absences_have_no_occurrence() {
    let dir = TempDir::new().unwrap();
    let (composed, report) = compose(dir.path(), "---\n$schema:\n  optional: string\n---\n[{{ optional }}][{{ nmae || 'fallback' }}]\n", |options| options).unwrap();
    assert_eq!(composed.content().trim_end(), "[][fallback]");
    assert!(!report.warnings.iter().any(|warning| warning.code.as_deref() == Some(ROOT_CODE)));
    assert!(!report.warnings.iter().any(|warning| warning.user_event().is_some()));
}

#[test]
fn repeated_reads_keep_warning_identity_and_legacy_record_equality() {
    let dir = TempDir::new().unwrap();
    let (_, report) = compose(dir.path(), "Hello {{ nmae }} and {{ nmae }}\n", |options| options).unwrap();
    let attached = warning(&report.warnings, ROOT_CODE);
    let mut legacy = attached.clone();
    legacy.event = Default::default();
    assert_eq!(&legacy, attached, "preparation metadata never participates in warning equality");
    let attached_record = warning_diagnostic(attached);
    let mut legacy_record = attached_record.clone();
    legacy_record.event = Default::default();
    assert_eq!(legacy_record, attached_record);
    assert_eq!(serde_json::to_value(&legacy_record).unwrap()["code"], ROOT_CODE);
    assert_eq!(serde_json::to_value(&attached_record).unwrap(), serde_json::to_value(&*attached_record.user_event().unwrap()).unwrap());
}

#[test]
fn a_finding_merge_takes_the_first_available_occurrence_even_when_upgrading_its_source() {
    use darkmatter::findings::{DiagnosticSource, FindingSink, Subject};
    use darkmatter::user_events::catalog::EventOccurrence;

    let dir = TempDir::new().unwrap();
    let (_, report) = compose(dir.path(), "Hello {{ nmae }}\n", |options| options).unwrap();
    let attached = warning_diagnostic(warning(&report.warnings, ROOT_CODE));
    let event = attached.user_event().unwrap();
    let later = EventOccurrence::new(event.facts().clone()).unwrap();
    let later_event = later.finished();
    assert!(!Arc::ptr_eq(&event, &later_event));

    for upgrade_source in [false, true] {
        let mut sink = FindingSink::new();
        let subject = sink.register_subject(Subject::document("doc.md", Some(dir.path().join("doc.md"))));
        let mut legacy = attached.clone();
        legacy.event = Default::default();
        if upgrade_source {
            legacy.source = Some(DiagnosticSource::file_only(Some(dir.path().join("doc.md"))));
        }
        let held = sink.push(subject, legacy);
        assert_eq!(sink.push(subject, attached.clone()), held);
        assert_eq!(sink.push(subject, attached.clone().with_event_occurrence(later.clone())), held);
        let report = sink.finish();
        assert_eq!(report.entries().len(), 1);
        let retained = report.entries()[0].diagnostic().user_event().unwrap();
        assert!(Arc::ptr_eq(&event, &retained), "the first attached occurrence wins, source upgrade={upgrade_source}");
        assert_eq!(report.entries()[0].diagnostic().source, attached.source);
    }
}

#[test]
fn a_finding_merge_adds_descriptions_without_replacing_a_prepared_event_or_its_location() {
    use darkmatter::findings::{DiagnosticSource, FindingSink, Subject};

    let dir = TempDir::new().unwrap();
    let failure = compose(dir.path(), "---\n$schema:\n  count: 'number(required) -> Worker count'\n---\nBody\n", |options| options)
        .expect_err("missing required count");
    let records = error_diagnostics(&failure.error);
    let [record] = records.as_slice() else { panic!("expected one schema problem: {records:?}"); };
    let authored = record.event.occurrence().unwrap();
    let event = authored.finished();
    assert_eq!(event.facts().classification.as_str(), "parameters/missing");
    assert_eq!(authored.evidence().descriptions, ["Worker count"]);
    assert!(event.facts().location.is_some());

    let path = dir.path().join("doc.md");
    for pin_source in [false, true] {
        let mut held = record.clone();
        if pin_source {
            held = held.with_event_occurrence(authored.pin_location());
            held.source = Some(DiagnosticSource::file_only(Some(dir.path().join("caller.md"))));
        }
        let mut added = held.clone();
        added.event = Default::default();
        added.display.descriptions.push("Description from later checking".into());

        let mut sink = FindingSink::new();
        let subject = sink.register_subject(Subject::document("doc.md", Some(path.clone())));
        let id = sink.push(subject, held);
        assert_eq!(sink.push(subject, added), id);
        let report = sink.finish();
        let [entry] = report.entries() else { panic!("the repeated finding must merge"); };
        let merged = entry.diagnostic().event.occurrence().unwrap();
        assert_eq!(merged.evidence().descriptions, ["Worker count", "Description from later checking"]);
        assert_eq!(merged.evidence().source, authored.evidence().source);
        assert_eq!(merged.evidence().excerpt, authored.evidence().excerpt);
        assert!(Arc::ptr_eq(&event, &merged.finished()), "display evidence must preserve the captured time and prepared message");
    }
}

#[test]
fn a_supplied_expression_has_no_invented_authored_line() {
    let dir = TempDir::new().unwrap();
    let (composed, report) = compose(dir.path(), "{{ title }}\n", |options| {
        options.with_set_overrides(json!({"title": "Hello {{ nmae }}"}))
    }).unwrap();
    assert_eq!(composed.content().trim_end(), "Hello");
    let event = warning(&report.warnings, ROOT_CODE).user_event().unwrap();
    assert_eq!(event.facts().detail()["name"], "nmae");
    let location = event.facts().location.as_ref().unwrap();
    assert_eq!(location.line, None);
    assert_eq!(location.column, None);
}

#[test]
fn an_earlier_classified_warning_is_not_replaced_by_a_distinct_failure() {
    let dir = TempDir::new().unwrap();
    let text = "---\n$schema:\n  server: \"{ name: string }\"\nserver: { name: web }\n---\n::block when=\"server.nmae\"\nhidden\n::end-block\n{{ 1 / 0 }}\n";
    let failure = compose(dir.path(), text, |options| options)
        .expect_err("the division fails after the condition");
    assert!(failure.error.blocked_diagnostics().is_none());
    let warning = warning(&failure.warnings, MEMBER_CODE);
    let earlier = warning.user_event().unwrap();
    assert_eq!(earlier.facts().classification.as_str(), "condition/undefined-untyped");
    let records = error_diagnostics(&failure.error);
    assert!(records.iter().all(|record| record.code != MEMBER_CODE));
    assert!(records.iter().any(|record| record.code == "dm.expression.evaluation_failure"));
    assert!(Arc::ptr_eq(&earlier, &warning_diagnostic(warning).user_event().unwrap()));
}

#[cfg(feature = "effects-instrumentation")]
#[test]
fn a_prepared_template_evaluation_failure_keeps_one_literal_stopping_occurrence() {
    use darkmatter::user_events::catalog::{PreparedCatalog, test_hooks};

    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let broken = format!("{source}\n{{{{ 1 / 0 }}}}\n");
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", broken.as_str())]).unwrap();
    assert!(catalog.verify(&["interpolate/undefined-untyped"]).is_err(), "the injected failure is evaluated, not a parse refusal");

    let dir = TempDir::new().unwrap();
    let failure = test_hooks::with_catalog(catalog, || {
        compose(dir.path(), "Hello {{ nmae }}", |options| {
            options.with_blocking_policy(BlockingPolicy::default().deny_all())
        }).expect_err("the same policy stop still owns the outcome")
    });
    let error_text = failure.error.to_string();
    let blocking = failure.error.blocked_diagnostics().unwrap();
    assert_eq!(blocking.len(), 1);
    let original = blocking[0].event.occurrence().unwrap();
    let facts = original.facts().clone();

    let machine = error_diagnostics(&failure.error);
    assert_eq!(machine.len(), 1, "a template refusal is not a second diagnostic");
    let event = machine[0].user_event().unwrap();
    assert_eq!(event.title(), "interpolate/undefined-untyped");
    assert_eq!(event.message(), "The message for this event could not be prepared.");
    assert_eq!(event.facts(), &facts);
    assert_eq!(event.severity(), EventSeverity::Warn);
    assert_eq!(failure.error.to_string(), error_text);

    let lifecycle = darkmatter::lifecycle::LifecycleErrorInfo::from_error_or_action_with(
        &darkmatter::lifecycle::md_host::MdDiagnostics, "compose", &failure.error,
    );
    assert!(Arc::ptr_eq(&event, &lifecycle.user_event().unwrap()));
    let machine = serde_json::to_value(&machine[0]).unwrap();
    assert_eq!(machine, lifecycle.to_value(), "machine and selected lifecycle share every public field");
    for retired in ["msg", "variant", "category", "is_transient", "is_throttled", "is_correctable", "reset_at", "retry_after_ms", "source"] {
        assert!(machine.get(retired).is_none(), "retired public field: {retired}");
    }
    let from_lifecycle = darkmatter::markdown::compose::report_diagnostics::lifecycle_failure_diagnostics(&lifecycle);
    assert_eq!(from_lifecycle.len(), 1);
    assert!(Arc::ptr_eq(&event, &from_lifecycle[0].user_event().unwrap()));
}

#[cfg(feature = "effects-instrumentation")]
#[test]
fn a_prepared_template_evaluation_failure_does_not_stop_a_successful_compose() {
    use darkmatter::user_events::catalog::{PreparedCatalog, test_hooks};

    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let broken = format!("{source}\n{{{{ 1 / 0 }}}}\n");
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", broken.as_str())]).unwrap();
    let dir = TempDir::new().unwrap();
    let (composed, report) = test_hooks::with_catalog(catalog, || {
        compose(dir.path(), "Hello {{ nmae }}", |options| options).expect("message preparation never decides the run outcome")
    });
    assert_eq!(composed.content().trim_end(), "Hello");
    let warning = warning(&report.warnings, ROOT_CODE);
    let projected = warning_diagnostic(warning);
    let event = projected.user_event().unwrap();
    assert_eq!(event.message(), "The message for this event could not be prepared.");
    assert_eq!(event.severity(), EventSeverity::Warn);
    assert_eq!(event.facts().detail()["name"], "nmae");
    assert!(Arc::ptr_eq(&event, &warning.user_event().unwrap()));
    assert_eq!(report.warnings.len(), 1);
}

#[cfg(feature = "effects-instrumentation")]
#[test]
fn a_literal_fallback_preserves_the_lifecycle_driver_delivery_order_and_outcome() {
    use darkmatter::lifecycle::executor::LifecycleEventOutcome;
    use darkmatter::lifecycle::md_host::{self, MdDiagnostics, MdEvent, MdRunHost};
    use darkmatter::lifecycle::run::ApprovalEpoch;
    use darkmatter::lifecycle::LifecycleErrorInfo;
    use darkmatter::user_events::catalog::{PreparedCatalog, test_hooks};
    use darkmatter::user_events::UserEvent;

    struct Host<'a> {
        dir: &'a Path,
        deny: bool,
        order: Vec<&'static str>,
        occurrence: Option<Arc<UserEvent>>,
    }
    impl MdRunHost for Host<'_> {
        fn event(&mut self, event: MdEvent) -> LifecycleEventOutcome {
            self.order.push(event.name);
            if let Some(error) = event.error {
                assert!(Arc::ptr_eq(self.occurrence.as_ref().unwrap(), &error.user_event().unwrap()));
            }
            LifecycleEventOutcome::default()
        }

        fn prepare(&mut self) -> Result<ApprovalEpoch, LifecycleErrorInfo> {
            self.order.push("prepare");
            match compose(self.dir, "Hello {{ nmae }}", |options| {
                options.with_blocking_policy(if self.deny { BlockingPolicy::default().deny_all() } else { BlockingPolicy::default() })
            }) {
                Ok((composed, report)) => {
                    assert_eq!(composed.content().trim_end(), "Hello");
                    assert_eq!(report.warnings.len(), 1);
                    self.occurrence = warning(&report.warnings, ROOT_CODE).user_event();
                    Ok(ApprovalEpoch(1))
                }
                Err(failure) => {
                    let blocking = failure.error.blocked_diagnostics().unwrap();
                    assert_eq!(blocking.len(), 1);
                    self.occurrence = warning(blocking, ROOT_CODE).user_event();
                    Err(LifecycleErrorInfo::from_error_or_action_with(&MdDiagnostics, "compose", &failure.error))
                }
            }
        }

        fn write(&mut self) -> Result<(), LifecycleErrorInfo> {
            self.order.push("write");
            Ok(())
        }

        fn interrupted(&self) -> bool { false }
    }

    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let broken = format!("{source}\n{{{{ 1 / 0 }}}}\n");
    let dir = TempDir::new().unwrap();
    let config = md_host::parse_lifecycle(&json!({
        "initialize": [{"info": "initialize"}], "composed": [{"info": "composed"}],
        "failed": [{"info": "failed"}], "finalize": [{"info": "finalize"}],
    }), &dir.path().join("doc.md"), None).unwrap();
    for deny in [false, true] {
        let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", broken.as_str())]).unwrap();
        let mut host = Host { dir: dir.path(), deny, order: Vec::new(), occurrence: None };
        let end = test_hooks::with_catalog(catalog, || md_host::drive(&mut host, &config));
        assert_eq!(end.exit_code(), if deny { 1 } else { 0 });
        assert_eq!(end.written, !deny);
        let expected: &[&str] = if deny { &["initialize", "prepare", "failed", "finalize"] }
            else { &["initialize", "prepare", "composed", "write", "finalize"] };
        assert_eq!(host.order, expected);
        let event = host.occurrence.unwrap();
        assert_eq!(event.message(), "The message for this event could not be prepared.");
        assert_eq!(event.severity(), EventSeverity::Warn);
        assert_eq!(event.facts().classification.as_str(), "interpolate/undefined-untyped");
        assert_eq!(event.title(), "interpolate/undefined-untyped");
        let record = serde_json::to_string(&*event).unwrap();
        assert!(!record.contains("schema/") && !record.contains("internal/"), "no event about the template: {record}");
        assert_eq!(end.late_replies, 0);
    }
}

#[test]
fn refreshing_display_evidence_retains_the_finished_public_occurrence() {
    use darkmatter::findings::{Diagnostic, DiagnosticSource, ReferenceDetails, Severity};
    let dir = TempDir::new().unwrap();
    let mut record = Diagnostic::projected("test.adapter", Severity::Warning, "original", None);
    record.source = Some(DiagnosticSource::file_only(Some(dir.path().join("doc.md"))));
    darkmatter::user_events::document::attach(&mut record, "internal/bug", json!({"invariant":"missing_classification"}), true);
    let before = record.user_event().unwrap();
    record.reference_details = Some(ReferenceDetails { construct: Some("::file".into()), reference: Some("missing.md".into()), failure: Some("no-match".into()), ..Default::default() });
    darkmatter::user_events::document::refresh(&mut record);
    assert!(Arc::ptr_eq(&before, &record.user_event().unwrap()), "display evidence does not re-evaluate the public message");
    let entry = darkmatter::user_events::presentation::LogEntry::new(record.event.occurrence().unwrap(), Some(dir.path()));
    assert!(entry.plain().contains("failure: no-match"));
    assert!(entry.plain().contains("missing.md"));
}

/// A real compose producer captures the authored property; a template that
/// places `::code {{ err.location }}` shows it in place of the legacy line,
/// and the record and lifecycle message carry no source text.
#[cfg(feature = "effects-instrumentation")]
#[test]
fn a_composed_failure_places_the_property_its_producer_captured() {
    use darkmatter::user_events::catalog::{PreparedCatalog, embedded_catalog, embedded_sources, test_hooks::with_catalog};
    use darkmatter::user_events::presentation::LogEntry;

    let text = "---\ncount: hello\n$schema:\n  count: number(required)\n---\nbody\n";
    let dir = TempDir::new().unwrap();
    let first = compose(dir.path(), text, |options| options).expect_err("the schema refuses the value");
    let records = error_diagnostics(&first.error);
    let code = records.iter().find_map(|record| record.event.occurrence()).expect("a classified failure").facts().classification;
    let prefix = embedded_catalog().unwrap().select(code).unwrap().prefix().to_string();
    let source = embedded_sources().iter().find(|(name, _)| *name == prefix).unwrap().1;
    let placed = format!("{source}\n::code {{{{ err.location }}}} context=1\n");
    let placements = source.matches("::code {{ err.location }}").count() + 1;
    let catalog = PreparedCatalog::parse([(prefix.as_str(), placed.as_str())]).unwrap();
    with_catalog(catalog, || {
        let failure = compose(dir.path(), text, |options| options).expect_err("the schema refuses the value");
        let records = error_diagnostics(&failure.error);
        let occurrence = records.iter().find_map(|record| record.event.occurrence()).unwrap();
        let event = occurrence.finished();
        let entry = LogEntry::new(occurrence, Some(dir.path()));
        let (plain, markdown) = (entry.plain(), entry.markdown());
        assert!(plain.contains("▶ count: hello\n┃   ^^^^^^^^^^^^\n"), "{plain}");
        assert!(plain.contains("┃   ---"), "the opening fence is context: {plain}");
        assert!(markdown.contains("> ```yaml\n> ---\n> count: hello\n"), "{markdown}");
        assert_eq!(plain.matches("▶ count: hello").count(), placements, "{plain}");
        assert_eq!(plain.matches("┃ doc.md\n").count(), 1, "a second placement of one site names no file: {plain}");
        assert_eq!(markdown.matches("[doc.md](").count(), 1, "{markdown}");
        assert!(!plain.contains("2 │") && !markdown.contains("2 │"), "{plain}\n{markdown}");
        let record = serde_json::to_string(&*event).unwrap();
        assert!(!record.contains("count: hello") && !record.contains("::code"), "{record}");
        assert!(!event.message().contains("count: hello") && !event.message().contains("::code"), "{}", event.message());
    });
}
