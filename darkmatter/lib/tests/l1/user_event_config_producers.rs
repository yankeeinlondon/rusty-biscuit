//! F2/L1: every Darkmatter producer of a `config/*` or `integration/*`
//! occurrence sends a reason token and typed operands its template renders
//! without falling back.

use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
use darkmatter::config::registration::{HostClaim, LoadedRegistrations, agreement, select};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::user_events::UserEvent;
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;

use crate::host_fixtures::*;

const FALLBACK: &str = "The message for this event could not be prepared.";
const MANIFEST_REFERENCE: &str = "../host/darkmatter-host.yaml";

/// The finished event, proven to come from the selected template.
fn rendered(occurrence: &EventOccurrence) -> Arc<UserEvent> {
    let event = occurrence.finished();
    assert_ne!(event.title(), event.facts().classification.as_str(), "the title fell back to the bare code");
    assert_ne!(event.message(), FALLBACK, "{:#?}", event.facts());
    event
}

fn proven(producer: &str, occurrence: &EventOccurrence, code: &str, reason: &str) -> Arc<UserEvent> {
    let detail = occurrence.facts().detail();
    assert_eq!(occurrence.facts().classification.as_str(), code, "{detail:#}");
    assert_eq!(detail["reason"], reason, "{detail:#}");
    check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{code}: {mismatch}"));
    rendered(occurrence)
}

/// The first configuration occurrence for a repository holding `files`:
/// the load's own refusal, or else the policy's.
fn config_occurrence(files: &[(&str, &str)]) -> EventOccurrence {
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in files { std::fs::write(dir.path().join(name), text).unwrap(); }
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), Some(dir.path().to_path_buf()), Default::default());
    let error = match ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive) {
        Err(error) => error,
        Ok(snapshot) => snapshot.policy().expect_err("the configuration is refused").clone(),
    };
    error_diagnostics(&error).iter().find_map(|record| record.event.occurrence().cloned())
        .unwrap_or_else(|| panic!("{error} has no occurrence"))
}

/// Each file of a case's repository, by name and text.
type Files<'a> = &'a [(&'a str, &'a str)];

#[test]
fn config_problems_send_their_reason_token_and_typed_operands() {
    let cases: &[(Files, &str, &str, &str)] = &[
        (&[(".darkmatter.yaml", "permissions: [\n")], "config/malformed", "yaml_syntax", "parser_message"),
        (&[(".darkmatter.yaml", "unknown-setting: true\n")], "config/invalid-value", "unknown_setting", "name"),
        (&[(".darkmatter.yaml", "permissions: ./absent.yaml\n")], "config/missing-file", "target_missing", "target"),
        (&[(".darkmatter.yaml", "permissions: ./policy.yaml\n"), ("policy.yaml", "permissions: [\n")],
            "config/malformed", "target_yaml_syntax", "parser_message"),
        (&[(".darkmatter.yaml", "permissions: https://example.com/policy.yaml\n")], "config/malformed-path", "remote_reference", "value"),
    ];
    for (files, code, reason, operand) in cases {
        let occurrence = config_occurrence(files);
        let event = proven("darkmatter.config_problem", &occurrence, code, reason);
        let detail = occurrence.facts().detail();
        assert!(!detail[*operand].is_null(), "{code}: {operand} missing from {detail:#}");
        assert!(detail["revision"].is_string(), "{code}: {detail:#}");
        assert!(event.facts().location.as_ref().unwrap().file.ends_with(".darkmatter.yaml"), "{code}");
    }
}

#[test]
fn a_target_refusal_names_the_reference_as_written_and_the_resolved_file() {
    let occurrence = config_occurrence(&[(".darkmatter.yaml", "permissions: ./absent.yaml\n")]);
    let event = proven("darkmatter.config_problem", &occurrence, "config/missing-file", "target_missing");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["reference"], "./absent.yaml");
    assert!(detail["target"].as_str().unwrap().ends_with("absent.yaml"), "{detail:#}");
    assert_eq!(detail["property"], "/permissions");
    assert!(event.message().contains("./absent.yaml"), "{}", event.message());
    assert!(event.message().contains("md init --inline"), "the md remedy for a user-scope reference: {}", event.message());
}

fn occurrence_of(loaded: &LoadedRegistrations) -> EventOccurrence {
    let found: Vec<_> = loaded.diagnostics.iter().filter_map(|diagnostic| diagnostic.event.occurrence().cloned()).collect();
    assert_eq!(found.len(), 1, "{:#?}", loaded.diagnostics);
    found.into_iter().next().unwrap()
}

#[test]
fn a_missing_manifest_is_a_typed_missing_file() {
    let fixture = Fixture::new();
    let occurrence = occurrence_of(&fixture.load_references(&["../host/absent.yaml"]));
    proven("darkmatter.registration", &occurrence, "integration/missing-file", "manifest_missing");
    assert_eq!(occurrence.facts().detail()["reference"], "../host/absent.yaml");
}

#[test]
fn a_missing_member_names_the_member_path() {
    let fixture = Fixture::new();
    std::fs::remove_file(fixture.path("host/schemas/widget.yaml")).unwrap();
    let occurrence = occurrence_of(&fixture.load());
    let event = proven("darkmatter.registration", &occurrence, "integration/missing-file", "member_missing");
    assert_eq!(occurrence.facts().detail()["value"], "./schemas/widget.yaml");
    assert!(event.message().contains("schemas/widget.yaml"), "{}", event.message());
}

#[test]
fn a_changed_member_reports_both_digests() {
    let fixture = Fixture::new();
    fixture.corrupt_member("host", "schemas/widget.yaml", "kind: schema-trigger\nmatch:\n    widget: object(required)\n");
    let occurrence = occurrence_of(&fixture.load());
    proven("darkmatter.registration", &occurrence, "integration/malformed", "digest_mismatch");
    let detail = occurrence.facts().detail();
    assert!(detail["expected_digest"].is_string() && detail["actual_digest"].is_string(), "{detail:#}");
    assert_ne!(detail["expected_digest"], detail["actual_digest"]);
}

#[test]
fn an_identifying_rule_on_md_owned_keys_is_always_true() {
    let fixture = Fixture::new();
    fixture.write_member("host", "schemas/gadget.yaml", "kind: schema-trigger\nmatch:\n    title: string(required)\n");
    let occurrence = occurrence_of(&fixture.load());
    proven("darkmatter.registration", &occurrence, "integration/always-true", "identify_too_broad");
    assert_eq!(occurrence.facts().detail()["property"], "files[1]");
}

#[test]
fn a_shared_label_is_a_typed_conflict() {
    let fixture = Fixture::new();
    fixture.write_member("host", "schemas/widget.yaml", &format!("name: parts\n{WIDGET_TRIGGER}"));
    fixture.write_member("host", "schemas/library.yaml", &format!("name: parts\n{LIBRARY}"));
    let loaded = fixture.load();
    assert_eq!(loaded.diagnostics.len(), 2, "{:#?}", loaded.diagnostics);
    for diagnostic in &loaded.diagnostics {
        let occurrence = diagnostic.event.occurrence().unwrap();
        proven("darkmatter.registration", occurrence, "integration/conflict", "duplicate_name");
        assert_eq!(occurrence.facts().detail()["declared_name"], "parts");
    }
}

#[test]
fn two_manifests_claiming_one_host_name_each_other() {
    let fixture = Fixture::new();
    fixture.install("copy");
    fixture.write("copy/darkmatter-host.yaml", &fixture.manifest_text("copy").replace("version: 1.2.0", "version: 1.3.0"));
    let loaded = fixture.load_references(&[MANIFEST_REFERENCE, "../copy/darkmatter-host.yaml"]);
    let claims = agreement(&loaded.profiles);
    let [claim @ HostClaim::Conflict { .. }] = claims.as_slice() else { panic!("one conflict: {claims:?}") };
    for diagnostic in claim.diagnostics() {
        let occurrence = diagnostic.event.occurrence().unwrap();
        let event = proven("darkmatter.registration", occurrence, "integration/conflict", "host_conflict");
        let detail = occurrence.facts().detail();
        assert_eq!(detail["host"], "acme");
        assert_eq!(detail["manifests"].as_array().unwrap().len(), 1, "{detail:#}");
        assert!(event.message().contains("`acme`"), "{}", event.message());
    }
}

#[test]
fn two_hosts_identifying_one_document_are_a_typed_ambiguity() {
    let fixture = Fixture::new();
    fixture.install_host("bolt", "bolt");
    let hosts = fixture.hosts(&[MANIFEST_REFERENCE, "../bolt/darkmatter-host.yaml"]);
    fixture.root_catalog("work/schemas", "legacy");
    let document = "---\nwidget:\n  size: big\ngadget: name\n---\nBody.\n";
    let (markdown, context) = fixture.document(&fixture.repository(None), "work/doc.md", document);
    let frontmatter = darkmatter::markdown::schemas::frontmatter_as_json(&markdown);
    let selected = select(Some(&hosts), &frontmatter, Some(&fixture.path("work/doc.md")), &context);
    let [diagnostic] = selected.diagnostics.as_slice() else { panic!("one warning: {:#?}", selected.diagnostics) };
    let occurrence = diagnostic.event.occurrence().unwrap();
    let event = proven("darkmatter.registration", occurrence, "integration/ambiguous", "ambiguous_hosts");
    assert_eq!(occurrence.facts().detail()["hosts"], serde_json::json!(["acme", "bolt"]));
    assert!(event.message().contains("`bolt`"), "{}", event.message());
}
