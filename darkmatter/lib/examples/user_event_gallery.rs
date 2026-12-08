//! Deterministic multi-target comparison of the embedded user-event catalog.

use std::fmt::Write;
use std::num::NonZeroUsize;
use std::sync::Arc;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use chrono::FixedOffset;
use darkmatter::findings::{DiagnosticDisplay, DiagnosticExcerpt};
use darkmatter::user_events::catalog::{EventOccurrence, embedded_catalog};
use darkmatter::user_events::presentation::LogEntry;
use darkmatter::user_events::source::{CapturedSite, CapturedSources, authored_path};
use darkmatter::user_events::{EventApp, EventDisposition, EventFacts, EventLocation, EventOrigin, EventSeverity};
use renderable::browser::BrowserRenderable;
use renderable::{OutputOptions, TerminalProfile, Width};
use serde_json::json;

const AT: &str = "2026-11-30T09:34:00Z";

fn facts(code: &str, detail: serde_json::Value, severity: EventSeverity) -> EventFacts {
    let mut facts = EventFacts::new(code.parse().unwrap(), detail, severity, AT.parse().unwrap()).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts
}

fn at(file: &str, line: Option<usize>) -> EventLocation {
    EventLocation { file: file.into(), line: line.and_then(NonZeroUsize::new), column: line.and(NonZeroUsize::new(1)), section: None }
}

fn occurrence(code: &str, detail: serde_json::Value, location: Option<EventLocation>) -> EventOccurrence {
    let mut facts = facts(code, detail, EventSeverity::Error);
    facts.location = location;
    EventOccurrence::new(facts).unwrap()
}

/// The property at `path`, captured from a document's frontmatter or from a plain data file.
fn site(file: &str, source: &str, path: &str) -> Option<Arc<CapturedSite>> {
    let (file, path) = (Some(file.into()), authored_path(path).unwrap());
    let is_document = source.starts_with("---");
    let source: Arc<str> = Arc::from(source);
    let site = if is_document { CapturedSite::frontmatter_property(file, source, &path) } else { CapturedSite::data_property(file, source, &path) };
    Some(Arc::new(site.expect("the fixture authors this property")))
}

/// Catalog examples and the source/policy boundaries a reader needs to compare.
pub fn entries() -> Vec<(String, EventOccurrence)> {
    let catalog = embedded_catalog().expect("verified embedded catalog");
    let mut entries = Vec::new();
    for template in catalog.templates() {
        let example = template.example();
        let mut facts = facts(example["code"].as_str().unwrap(), example["detail"].clone(), template.severity());
        facts.origin = match example["origin"].as_str() {
            Some("provider") => Some(EventOrigin::Provider),
            Some("caller") => Some(EventOrigin::Caller),
            Some("internal") => Some(EventOrigin::Internal),
            Some("environment") => Some(EventOrigin::Environment),
            _ => Some(EventOrigin::Author),
        };
        facts.disposition = match example["disposition"].as_str() {
            Some("throttled") => Some(EventDisposition::Throttled),
            Some("unrecoverable") => Some(EventDisposition::Unrecoverable),
            Some("transient") => Some(EventDisposition::Transient),
            Some("needs_input") => Some(EventDisposition::NeedsInput),
            _ => Some(EventDisposition::Correctable),
        };
        facts.retry_at = example["retry_at"].as_str().map(|time| time.parse().unwrap());
        facts.app = match example["app"].as_str() {
            Some("claudine") => EventApp::Claudine,
            Some("dmls") => EventApp::Dmls,
            _ => EventApp::Md,
        };
        facts.location = example.get("location").map(|location| EventLocation {
            file: location["file"].as_str().unwrap().into(),
            line: location.get("line").map(|line| NonZeroUsize::new(usize::try_from(line.as_u64().unwrap()).unwrap()).unwrap()),
            column: location.get("column").map(|column| NonZeroUsize::new(usize::try_from(column.as_u64().unwrap()).unwrap()).unwrap()),
            section: location.get("section").map(|section| section.as_str().unwrap().into()),
        });
        entries.push((format!("Catalog: {}", template.prefix()), EventOccurrence::new(facts).unwrap()));
    }

    for (index, (property, reason)) in [
        ("/name", "missing_required"),
        ("/port", "type_mismatch"),
    ].into_iter().enumerate() {
        let code = if index == 0 { "parameters/missing" } else { "parameters/invalid-type" };
        let mut problem = facts(code, json!({"reason": reason, "property": property, "via": "frontmatter", "certain": true}), EventSeverity::Error);
        problem.location = Some(EventLocation {
            file: "doc.md".into(), line: NonZeroUsize::new(index + 3), column: NonZeroUsize::new(1), section: None,
        });
        problem.related.push(darkmatter::user_events::EventRelated {
            location: EventLocation { file: "contract.yaml".into(), line: NonZeroUsize::new(index + 2), column: None, section: None },
            note: "The schema declares this input here.".into(),
        });
        entries.push((format!("Document group: problem {} in validation order", index + 1), EventOccurrence::new(problem).unwrap()));
    }
    let reference = facts("transclude/missing-file", json!({
        "reason": "target_not_found", "reference": "./guid.md", "construct": "::file", "failure": "no-match", "certain": true,
        "base": "project", "resolved": "project/guid.md", "suggestions": ["guide.md"]
    }), EventSeverity::Error);
    entries.push(("Document group: reference candidates captured by the check".into(), EventOccurrence::new(reference).unwrap()));

    let mut authored = facts("interpolate/undefined-untyped", json!({
        "name": "nmae", "site": "interpolation", "certain": true, "consequence": "null"
    }), EventSeverity::Warn);
    authored.location = Some(EventLocation {
        file: "doc.md".into(), line: NonZeroUsize::new(1), column: NonZeroUsize::new(10), section: None,
    });
    let warning = EventOccurrence::new(authored).unwrap().with_evidence(DiagnosticDisplay {
        excerpt: DiagnosticExcerpt::at_offset(Some("doc.md".into()), "Hello {{ nmae }}", 9, 1, 10),
        ..Default::default()
    });
    entries.push(("Authored warning: successful run".into(), warning.clone()));
    entries.push(("Same warning denied: failed run, severity stays warn".into(), warning));

    let mut supplied = facts("interpolate/undefined-untyped", json!({
        "name": "[value](https://invalid.example) {{ untouched }} <b>literal</b>"
    }), EventSeverity::Warn);
    supplied.location = Some(EventLocation { file: "supplied.md".into(), line: None, column: None, section: None });
    entries.push(("Supplied source: no authored position".into(), EventOccurrence::new(supplied).unwrap()));

    let mut cap = facts("agent/plan-capped/5-hour", json!({"reason": "usage_capped", "provider": "example-provider"}), EventSeverity::Error);
    cap.origin = Some(EventOrigin::Provider);
    cap.disposition = Some(EventDisposition::Throttled);
    cap.retry_at = Some("2026-12-01T09:34:00Z".parse().unwrap());
    entries.push(("Capability child: five-hour uses the parent template".into(), EventOccurrence::new(cap).unwrap()));

    let mut preflight = facts("parameters/missing", json!({
        "reason": "missing_input", "property": "/token", "via": "parent", "certain": false
    }), EventSeverity::Warn);
    preflight.severity_override = Some(EventSeverity::Warn);
    entries.push(("Execution group: uncertain preflight input".into(), EventOccurrence::new(preflight).unwrap()));

    let mut dropped = facts("parameters/invalid-type", json!({
        "reason": "type_mismatch",
        "property": "retries", "validator_message": "\"many\" is not of type \"number\"",
        "consequence": "dropped", "stage": "pre_validation", "via": "frontmatter", "certain": true
    }), EventSeverity::Warn);
    dropped.severity_override = Some(EventSeverity::Warn);
    entries.push(("Execution group: dropped optional input continues as a warning".into(), EventOccurrence::new(dropped).unwrap()));

    // A discarded value's `property` is the value; `pointer` is what failed inside it.
    for (label, code, detail) in [
        ("an undeclared nested key", "parameters/unknown", json!({
            "reason": "unknown_key", "property": "settings", "pointer": "/settings/keeep",
            "offending_properties": ["keeep"], "suggestions": ["keep"],
            "consequence": "dropped", "stage": "pre_validation", "via": "frontmatter", "certain": true
        })),
        ("a removed nested key", "parameters/removed", json!({
            "reason": "removed_key", "property": "settings", "pointer": "/settings/legacy",
            "replacement": "use keep instead",
            "consequence": "dropped", "stage": "composition", "via": "caller", "certain": true
        })),
    ] {
        let mut nested = facts(code, detail, EventSeverity::Warn);
        nested.severity_override = Some(EventSeverity::Warn);
        entries.push((format!("Execution group: optional value discarded for {label}"), EventOccurrence::new(nested).unwrap()));
    }

    let cause = EventOccurrence::new(facts("shell/failed", json!({
        "reason": "execution_failed", "command": "verify", "exit_code": 2
    }), EventSeverity::Error)).unwrap();
    let failure = EventOccurrence::new(facts("lifecycle/failed", json!({
        "reason": "action_failed", "property": "start[0].shell", "action": "shell"
    }), EventSeverity::Error)).unwrap().with_cause(cause);
    entries.push(("Execution group: selected failure with a typed immediate cause".into(), failure));

    for (reason, property) in [("action_order", "success[0].stop"), ("break_outside_loop", "start[0].break")] {
        let refused = occurrence("lifecycle/not-allowed", json!({"reason": reason, "property": property, "certain": true}), Some(at("prompt.md", None)));
        entries.push((format!("Typed remedy: {reason}"), refused));
    }

    for (label, exit_code) in [("present", Some(2)), ("absent", None)] {
        let mut detail = json!({"reason": "execution_failed", "command": "verify", "certain": true});
        if let Some(exit_code) = exit_code { detail["exit_code"] = json!(exit_code); }
        entries.push((format!("Optional fact {label}: exit code"), occurrence("shell/failed", detail, None)));
    }

    for (label, targets) in [("zero items", vec![]), ("one item", vec!["toc.md"]), ("many items", vec!["toc.md", "index.md", "README.md"])] {
        let unresolved = occurrence("transclude/missing-file", json!({
            "reason": "unresolved_target", "directive": "toc-linking", "targets": targets, "certain": true
        }), Some(at("doc.md", Some(3))));
        entries.push((format!("Map: {label}"), unresolved));
    }

    let unknown = occurrence("expression/unknown", json!({
        "reason": "unknown_function", "name": "minn", "suggestion": "min", "certain": true
    }), Some(at("doc.md", Some(3))));
    for app in [EventApp::Md, EventApp::Claudine] {
        entries.push((format!("Application guidance: {}", app.as_str()), unknown.with_app(app)));
    }

    let document = "---\ntitle: Release notes\nname: api\nport: eighty\nretries: 3\n---\n\nHello {{ name }}\n";
    let mut mistyped = facts("parameters/invalid-type", json!({
        "reason": "type_mismatch", "property": "/port", "expected_type": "number", "actual_type": "string", "via": "frontmatter", "certain": true
    }), EventSeverity::Error);
    mistyped.location = Some(at("doc.md", Some(4)));
    mistyped.related.push(darkmatter::user_events::EventRelated {
        location: at("contract.yaml", Some(2)), note: "The schema declares this input here.".into(),
    });
    let captured = CapturedSources {
        primary: site("doc.md", document, "port"),
        related: vec![site("contract.yaml", "name: string\nport: number\nretries: number\n", "port")],
    };
    entries.push(("Placement: captured primary with context and a captured related site".into(), EventOccurrence::new_with_source(mistyped.clone(), captured).unwrap()));
    entries.push(("Missing capture: location links only".into(), EventOccurrence::new(mistyped).unwrap()));

    let flow = "---\nprompt: Ship the release\nstart:\n  - shell: verify --strict\n---\n\nShip it.\n";
    let placed = |code: &str, detail: serde_json::Value| {
        let mut facts = facts(code, detail, EventSeverity::Error);
        facts.location = Some(at("flow.md", Some(4)));
        EventOccurrence::new_with_source(facts, CapturedSources { primary: site("flow.md", flow, "start[0].shell"), related: Vec::new() }).unwrap()
    };
    let failed = placed("lifecycle/failed", json!({"reason": "action_failed", "property": "start[0].shell", "action": "shell", "certain": true}))
        .with_cause(placed("shell/failed", json!({"reason": "execution_failed", "command": "verify --strict", "exit_code": 2, "certain": true})));
    entries.push(("Placement: captured primary and a cause with its own captured site".into(), failed));

    entries.push(("Multiline value: stderr stays literal".into(), occurrence("shell/failed", json!({
        "reason": "execution_failed", "command": "verify", "exit_code": 1, "certain": true,
        "stderr": "error: 2 checks failed\n  - `lint`: **unused** import\n  - [docs](https://invalid.example): {{ untouched }}"
    }), None)));

    for (code, detail) in [
        ("lifecycle/not-allowed/shell", json!({
            "reason": "initialize_shell", "property": "initialize[0].shell", "action": "shell", "event": "initialize", "certain": true
        })),
        ("lifecycle/not-allowed/resume", json!({"reason": "resume_incompatible", "certain": true, "changed": [
            {"property": "model", "before": "claude-sonnet", "after": "claude-opus"}, {"property": "system_prompt"}, {"property": "overlay"}
        ]})),
    ] {
        let refusal = occurrence(code, detail, Some(at("prompt.md", None))).with_app(EventApp::Claudine);
        entries.push((format!("Real refusal payload: {code}"), refusal));
    }

    // Intentionally incomplete detail exercises the production literal fallback.
    let fallback = EventOccurrence::new(facts("interpolate/not-allowed", json!({"name": "agent.model"}), EventSeverity::Warn)).unwrap();
    entries.push(("Template refusal: literal fallback".into(), fallback));
    entries
}

/// Render without consulting a clock, timezone, terminal, or source file.
pub fn gallery() -> String {
    let terminal = Terminal::from_output_options(&OutputOptions::new(Width::Columns(88), TerminalProfile::plain()));
    let offset = FixedOffset::west_opt(7 * 3600).unwrap();
    let mut output = String::from("# User-event gallery\n\nGenerated by `cargo run -p darkmatter --example user_event_gallery`.\nOccurrence time: 2026-11-30T09:34:00Z; display offset: -07:00; width: 88 columns.\n\nCompare the original frame in `2026-11-30-one-error-renderer`.\nThe `err` view is the classified record shared by public handlers and machine reports.\n\n");
    for (label, occurrence) in entries() {
        let entry = LogEntry::new(&occurrence, None).with_timestamps(true).with_time_offset(offset);
        let terminal = entry.render(&terminal);
        let html = entry.render_html_fragment().render();
        let data = serde_json::to_string_pretty(&entry).unwrap();
        let (markdown, plain) = (entry.markdown(), entry.plain());
        writeln!(output, "## {label}\n\n### Terminal\n\n````text\n{terminal}\n````\n\n### HTML\n\n````html\n{html}\n````\n\n### Markdown\n\n````markdown\n{}\n````\n\n### Plain hover\n\n````text\n{plain}\n````\n\n### JSON\n\n````json\n{data}\n````\n\n### err\n\n````json\n{}\n````\n", markdown.trim_end(), serde_json::to_string_pretty(&json!({"err": entry.event().as_ref()})).unwrap()).unwrap();
    }
    output
}

#[cfg(not(test))]
fn main() { print!("{}", gallery()); }
