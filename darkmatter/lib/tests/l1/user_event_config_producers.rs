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
        if *operand == "parser_message" {
            // The quotation is the YAML parser's words, without the loader's lead-in.
            assert!(!detail["parser_message"].as_str().unwrap().contains("not valid YAML"), "{detail:#}");
        }
        assert!(detail["revision"].is_string(), "{code}: {detail:#}");
        assert!(event.facts().location.as_ref().unwrap().file.ends_with(".darkmatter.yaml"), "{code}");
    }
}

/// A number the configuration loader refuses is a rule and the number as
/// written; the loader's sentence is never sent as the YAML parser's words.
#[test]
fn a_configuration_number_the_loader_refuses_sends_the_rule() {
    let mut messages = std::collections::BTreeSet::new();
    for (files, reason, number, rule) in [
        (&[(".darkmatter.yaml", "limit: 9007199254740993\n")] as Files, "yaml_syntax", "9007199254740993", "number_inexact"),
        (&[(".darkmatter.yaml", "limit: .inf\n")], "yaml_syntax", ".inf", "number_not_finite"),
        (&[(".darkmatter.yaml", "permissions: ./policy.yaml\n"), ("policy.yaml", "permissions: {a: 1e-400}\n")],
            "target_yaml_syntax", "1e-400", "number_underflow"),
    ] {
        let occurrence = config_occurrence(files);
        let event = proven("darkmatter.config_problem", &occurrence, "config/malformed", reason);
        let detail = occurrence.facts().detail();
        assert_eq!((detail["rule"].as_str(), detail["number"].as_str()), (Some(rule), Some(number)), "{detail:#}");
        assert!(detail.get("parser_message").is_none(), "{detail:#}");
        let message = event.message().replace('\\', "");
        assert!(message.contains(number) && !message.contains("reported"), "{message}");
        assert!(messages.insert(message), "{rule} repeats another rule's message");
    }
}

/// One reason token used to cover causes with different corrections; each
/// now sends the operand that tells them apart, and the message follows it.
#[test]
fn glob_refusals_with_different_corrections_send_different_facts_and_messages() {
    let cases = [
        ("docs/[a.md", "syntax", "Correct the glob syntax"),
        ("%docs/*.md", "recursive_prefix", "Remove the `%`"),
        ("https://example.com/*.md", "remote_prefix", "Write a local path"),
    ];
    let mut messages = Vec::new();
    for (pattern, failure, remedy) in cases {
        let config = format!("permissions:\n  file-read:\n    - '{pattern}'\n");
        let occurrence = config_occurrence(&[(".darkmatter.yaml", &config)]);
        let event = proven("darkmatter.config_problem", &occurrence, "config/invalid-value", "invalid_glob");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["failure"].as_str(), detail["value"].as_str()), (Some(failure), Some(pattern)), "{detail:#}");
        assert_eq!(detail["glob_error"].is_string(), failure == "syntax", "only the compiler's refusal quotes it: {detail:#}");
        assert!(event.message().replace('\\', "").contains(remedy), "{pattern}: {}", event.message());
        messages.push(event.message().to_string());
    }
    messages.dedup();
    assert_eq!(messages.len(), cases.len(), "{messages:#?}");
}

/// A pattern that cannot be expanded names the variable that has no value.
#[test]
fn an_unexpandable_pattern_names_the_unset_variable() {
    let dir = tempfile::tempdir().unwrap();
    let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    let (home, work) = (root.join("home"), root.join("work"));
    std::fs::create_dir_all(&home).unwrap();
    git2::Repository::init(&work).unwrap();
    std::fs::write(work.join(".darkmatter.yaml"), "permissions:\n  file-read:\n    - '{{NOTES}}/*.md'\n").unwrap();
    let env = std::collections::HashMap::from([(biscuit_file::PORTABLE_ENV_VARIABLES.to_string(), "NOTES".to_string())]);
    let context = FileResolutionContext::from_snapshot(&work, Some(home), env).with_repository_root(&work);
    let tree = sniff::filesystem::git::GitRepo::discover(&work).unwrap().unwrap().committed_tree().unwrap();
    let snapshot = ConfigSnapshot::load(&context, Some(&tree), ConfigLoadMode::Passive).unwrap();
    let error = snapshot.policy().expect_err("the pattern is refused").clone();
    let occurrence = error_diagnostics(&error).iter().find_map(|record| record.event.occurrence().cloned()).unwrap();
    let event = proven("darkmatter.config_problem", &occurrence, "config/invalid-value", "expansion_failed");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["value"].as_str(), detail["name"].as_str()), (Some("{{NOTES}}/*.md"), Some("NOTES")), "{detail:#}");
    assert!(event.message().replace('\\', "").contains("the environment variable `NOTES` is not set"), "{}", event.message());
}

#[test]
fn shell_rule_refusals_tell_an_unknown_form_from_a_refused_template_shape_and_a_missing_command() {
    let cases = [
        ("sudo make me a sandwich", "invalid_shell_rule", Some("unknown_form"), "Start it with `exact`, `prefix`, or `template`"),
        ("template git {{ nonsense", "invalid_shell_rule", Some("template_shape"), "Correct the shape after `template`"),
        ("exact", "no_command", None, "names no command"),
    ];
    for (rule, reason, failure, remedy) in cases {
        let config = format!("permissions:\n  shell-commands:\n    - '{rule}'\n");
        let occurrence = config_occurrence(&[(".darkmatter.yaml", &config)]);
        let event = proven("darkmatter.execution.shell_allowlist", &occurrence, "shell/allowlist/malformed", reason);
        let detail = occurrence.facts().detail();
        assert_eq!(detail["failure"].as_str(), failure, "{rule}: {detail:#}");
        assert!(detail.get("parser_message").is_none(), "{rule}: {detail:#}");
        assert_eq!(detail["shape_failure"].is_string(), failure == Some("template_shape"), "{rule}: {detail:#}");
        assert!(event.message().replace('\\', "").contains(remedy), "{rule}: {}", event.message());
    }
}

/// A committed tree Git could not read keeps Git's own message; without it
/// every such failure read the same and named nothing to repair.
#[test]
fn an_unreadable_committed_tree_quotes_gits_message() {
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), Some(dir.path().to_path_buf()), Default::default());
    let capture = Err(Arc::new(sniff::SniffError::Io(std::io::Error::other("object 4f2a is corrupt"))));
    let error = ConfigSnapshot::load_captured(&context, Some(&capture), ConfigLoadMode::Passive).unwrap_err();
    let occurrence = error_diagnostics(&error).iter().find_map(|record| record.event.occurrence().cloned()).unwrap();
    let event = proven("darkmatter.execution.system", &occurrence, "system/file/not-readable", "committed_tree_unreadable");
    let detail = occurrence.facts().detail();
    assert!(detail["git_error"].as_str().unwrap().contains("object 4f2a is corrupt"), "{detail:#}");
    assert!(event.message().contains("Git reported: `") && event.message().contains("object 4f2a is corrupt"), "{}", event.message());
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

/// Incomplete functions used to arrive as bare names, so a stale artifact,
/// an unknown format, and a hand-edited entry all read the same.
#[test]
fn incomplete_functions_each_carry_the_cause_that_decides_their_repair() {
    let facts = "schemas/functions.facts.json";
    type Edit<'a> = &'a dyn Fn(&Fixture);
    let cases: [(Edit, &str, Option<&str>, &str); 3] = [
        (&|fixture| fixture.write_member("host", "schemas/functions.yaml", &FUNCTIONS.replace("The acme label of a name.", "The label.")),
            "stale_catalog", Some("/catalog_hash"), "regenerate it from the catalog as published"),
        (&|fixture| fixture.write_member("host", facts, &facts_artifact().replacen("\"format_version\": 1", "\"format_version\": 2", 1)),
            "unknown_format_version", Some("/format_version"), "update Darkmatter"),
        (&|fixture| fixture.write_member("host", facts, &facts_artifact().replacen("\"aliases\": []", "\"aliases\": [1]", 1)),
            "invalid_entry", Some("/functions/acme_label/aliases/0"), "instead of editing it"),
    ];
    let mut messages = Vec::new();
    for (edit, cause, pointer, remedy) in cases {
        let fixture = Fixture::new();
        edit(&fixture);
        let occurrence = occurrence_of(&fixture.load());
        let event = proven("darkmatter.registration", &occurrence, "integration/malformed", "functions_incomplete");
        let detail = occurrence.facts().detail();
        assert_eq!(detail["functions"], serde_json::json!([{"name": "acme_label", "cause": cause, "pointer": pointer}]), "{detail:#}");
        assert!(event.message().contains(remedy), "{cause}: {}", event.message());
        messages.push(event.message().to_string());
    }
    messages.dedup();
    assert_eq!(messages.len(), 3, "{messages:#?}");
}

#[test]
fn an_invalid_catalog_tells_a_type_grammar_error_from_a_broken_catalog_rule() {
    let cases = [
        (FUNCTIONS.replace("    acme_label: |-", "    Label: strin((\n    acme_label: |-"), "grammar", true, "a type it declares does not parse"),
        (FUNCTIONS.replace("returns(string)", "returns(Missing@this)"), "callable_catalog", false, "breaks a rule of expression catalogs"),
    ];
    for (catalog, cause, grammar_rule, shown) in cases {
        let fixture = Fixture::new();
        fixture.write_member("host", "schemas/functions.yaml", &catalog);
        let occurrence = occurrence_of(&fixture.load());
        let event = proven("darkmatter.registration", &occurrence, "integration/malformed", "catalog_invalid");
        let detail = occurrence.facts().detail();
        assert_eq!(detail["cause"], cause, "{detail:#}");
        // The type grammar's verdict is a rule token; its sentence is never
        // quoted as a parser's words.
        assert_eq!(detail["grammar"].is_string(), grammar_rule, "{detail:#}");
        assert!(detail.get("parser_message").is_none(), "{detail:#}");
        assert_eq!(detail["catalog"].is_string(), !grammar_rule, "{detail:#}");
        assert!(event.message().contains(shown), "{cause}: {}", event.message());
    }
}

/// A library or namespace the schema reader refuses keeps the reader's own
/// reason token, so a type that does not parse is told from a `$schema`
/// of the wrong shape.
#[test]
fn a_refused_library_or_namespace_keeps_the_cause_behind_it() {
    let cases = [
        ("schemas/library.yaml", LIBRARY.replace("\"string -> The gadget's name.\"", "\"strin(( -> The gadget's name.\""),
            "library_invalid", serde_json::json!({"cause": "grammar"}), "A type the library declares does not parse"),
        ("schemas/run.yaml", RUN_NAMESPACE.replace("\"number -> The pass.\"", "\"numbe(( -> The pass.\""),
            "namespace_invalid", serde_json::json!({"failure": "envelope", "cause": "grammar"}), "A type the namespace schema declares does not parse"),
    ];
    for (member, text, reason, operands, shown) in &cases {
        let fixture = Fixture::new();
        fixture.write_member("host", member, text);
        let loaded = fixture.load();
        let occurrence = loaded.diagnostics.iter().filter_map(|diagnostic| diagnostic.event.occurrence().cloned())
            .find(|occurrence| occurrence.facts().detail()["reason"] == *reason)
            .unwrap_or_else(|| panic!("{reason}: {:#?}", loaded.diagnostics));
        let event = proven("darkmatter.registration", &occurrence, "integration/malformed", reason);
        let detail = occurrence.facts().detail();
        for (name, value) in operands.as_object().unwrap() { assert_eq!(&detail[name], value, "{reason}: {detail:#}"); }
        assert!(event.message().contains(shown), "{reason}: {}", event.message());
    }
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
