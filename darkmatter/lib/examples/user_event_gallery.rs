//! Deterministic multi-target comparison of the embedded user-event catalog.

use std::fmt::Write;
use std::num::NonZeroUsize;

use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use chrono::FixedOffset;
use darkmatter::findings::{DiagnosticDisplay, DiagnosticExcerpt};
use darkmatter::user_events::catalog::{EventOccurrence, embedded_catalog};
use darkmatter::user_events::presentation::LogEntry;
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
        ("/name", "The required name is absent."),
        ("/port", "The port must be a number."),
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
        "reason": "file not found", "reference": "./guid.md", "property": "::file", "failure": "no-match", "certain": true,
        "reference_details": {"base": "project", "resolved": "project/guid.md", "suggestions": ["guide.md"]}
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

    let mut cap = facts("agent/plan-capped/5-hour", json!({"provider": "example-provider", "plan": "standard"}), EventSeverity::Error);
    cap.origin = Some(EventOrigin::Provider);
    cap.disposition = Some(EventDisposition::Throttled);
    cap.retry_at = Some("2026-12-01T09:34:00Z".parse().unwrap());
    entries.push(("Capability child: five-hour uses the parent template".into(), EventOccurrence::new(cap).unwrap()));

    let mut preflight = facts("parameters/missing", json!({
        "reason": "The input may be absent when this task starts.", "property": "/token", "via": "parent", "certain": false
    }), EventSeverity::Warn);
    preflight.severity_override = Some(EventSeverity::Warn);
    entries.push(("Execution group: uncertain preflight input".into(), EventOccurrence::new(preflight).unwrap()));

    let mut dropped = facts("parameters/invalid-type", json!({
        "reason": "The optional retries value is a string, but the schema requires a number.",
        "property": "/retries", "expected_type": "number", "actual_type": "string", "via": "with", "consequence": "dropped", "certain": true
    }), EventSeverity::Warn);
    dropped.severity_override = Some(EventSeverity::Warn);
    entries.push(("Execution group: dropped optional input continues as a warning".into(), EventOccurrence::new(dropped).unwrap()));

    let cause = EventOccurrence::new(facts("shell/failed", json!({
        "reason": "The verification command exited unsuccessfully.", "command": "verify", "exit_code": 2
    }), EventSeverity::Error)).unwrap();
    let failure = EventOccurrence::new(facts("lifecycle/failed", json!({
        "reason": "The prepare action could not finish.", "event": "prepare", "action": "shell"
    }), EventSeverity::Error)).unwrap().with_cause(cause);
    entries.push(("Execution group: selected failure with a typed immediate cause".into(), failure));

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
        writeln!(output, "## {label}\n\n### Terminal\n\n````text\n{terminal}\n````\n\n### HTML\n\n````html\n{html}\n````\n\n### JSON\n\n````json\n{data}\n````\n\n### err\n\n````json\n{}\n````\n", serde_json::to_string_pretty(&json!({"err": entry.event().as_ref()})).unwrap()).unwrap();
    }
    output
}

#[cfg(not(test))]
fn main() { print!("{}", gallery()); }
