use crate::diagnostics::DiagnosticSnapshotExt;
use std::error::Error as StdError;

use serde_json::json;

use super::*;
use crate::composition::CompositionError;
use crate::diagnostics::{DiagnosticRole, as_diagnostic, select_effective_diagnostic};

fn erase<'a>(error: &'a (dyn StdError + 'static)) -> &'a (dyn StdError + 'static) {
    error
}

/// A restored snapshot must re-project to the snapshot it came from. This is
/// the property that makes restoration lossless: whatever the early boundary
/// captured is what the late boundary hands to `err.*` and machine output.
#[test]
fn restoring_a_snapshot_is_a_fixed_point() {
    let snapshot =
        DiagnosticSnapshot::from_diagnostic(&CompositionError::FileNotFound("gone.md".into()));
    let restored = RestoredDiagnostic::new(snapshot.clone());

    assert_eq!(DiagnosticSnapshot::from_diagnostic(&restored), snapshot);
}

#[test]
fn persisted_occurrence_is_shared_and_keeps_its_native_cause() {
    let snapshot = catalog_snapshot("cap.plan_limit", "account window", json!({"limit_kind": "weekly"}));
    let cause = catalog_snapshot("io.write_failed", "configuration output", json!({"path": "output.md"}));
    let snapshot = DiagnosticSnapshot {
        cause: Some(DiagnosticCause {
            code: cause.code, category: cause.category, origin: cause.origin, disposition: cause.disposition,
            severity: cause.severity, detail: cause.detail, message: cause.message,
        }),
        ..snapshot
    };
    let native = serde_json::to_value(&snapshot).unwrap();
    let restored = RestoredDiagnostic::new(serde_json::from_value(native.clone()).unwrap());
    let event = restored.occurrence().unwrap().finished();
    let selected = super::super::user_events::selected(&restored).unwrap().finished();
    assert!(std::sync::Arc::ptr_eq(&event, &selected));
    let public = serde_json::to_value(&*event).unwrap();
    assert_eq!(public["code"], "agent/plan-capped/weekly");
    assert_eq!(public["cause"]["code"], "system/file/not-writable");
    assert_eq!(public["cause"]["detail"]["path"], "output.md");
    assert!(public["cause"].get("cause").is_none());
    let records = crate::composition::report_diagnostics::failure_diagnostics(&restored, &Default::default());
    assert_eq!(records.len(), 1);
    assert_eq!(serde_json::to_value(&records[0]).unwrap(), public);
    assert_eq!(serde_json::to_value(DiagnosticSnapshot::from_diagnostic(&restored)).unwrap(), native);
}

#[test]
fn a_live_capture_keeps_the_producers_decision_to_leave_an_event_absent() {
    let snapshot = catalog_snapshot("cap.plan_limit", "account window", json!({"limit_kind": "weekly"}));
    assert!(RestoredDiagnostic::new(snapshot.clone()).occurrence().is_some());
    let live = RestoredDiagnostic::from_captured_snapshot(snapshot.clone(), None);
    assert!(super::super::user_events::selected(&live).is_none());
    assert_eq!(live.snapshot(), &snapshot);
}

/// Every facet the snapshot carried is readable off the restored value — the
/// point of restoring rather than lifting `snapshot.message` into a report.
#[test]
fn restored_facets_match_the_snapshot() {
    let snapshot =
        DiagnosticSnapshot::from_diagnostic(&CompositionError::FileNotFound("gone.md".into()));
    let restored = RestoredDiagnostic::new(snapshot.clone());

    assert_eq!(restored.code(), snapshot.code);
    assert_eq!(restored.category().as_str(), snapshot.category);
    assert_eq!(restored.disposition().as_str(), snapshot.disposition);
    assert_eq!(restored.origin().as_str(), snapshot.origin);
    assert_eq!(Diagnostic::severity(&restored).as_str(), snapshot.severity);
    assert_eq!(restored.detail(), snapshot.detail);
    assert_eq!(restored.role(), DiagnosticRole::Semantic);
}

/// A snapshot whose facet strings are the catalog's own values for `code`.
///
/// Restoration re-derives the facets from the catalog row rather than trusting
/// the owned strings, so a fixture that disagrees with the catalog would be
/// testing the disagreement rather than the round trip.
fn catalog_snapshot(code: &str, message: &str, detail: serde_json::Value) -> DiagnosticSnapshot {
    let spec = code_spec(code).expect("fixture code is in the locked catalog");
    DiagnosticSnapshot {
        schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
        category: spec.category.as_str().to_string(),
        code: spec.code.to_string(),
        disposition: spec.disposition.as_str().to_string(),
        origin: spec.origin.as_str().to_string(),
        severity: spec.severity().as_str().to_string(),
        detail,
        message: message.to_string(),
        cause: None,
        frontmatter_excerpt: None,
    }
}

/// The one-level cause is restored too, so a re-projection carries the same
/// `cause` rather than dropping to `None`.
#[test]
fn the_one_level_cause_survives_restoration() {
    let inner = catalog_snapshot("io.read_failed", "inner", json!({ "path": "/tmp/x" }));
    let snapshot = DiagnosticSnapshot {
        cause: Some(DiagnosticCause {
            category: inner.category,
            code: inner.code,
            disposition: inner.disposition,
            origin: inner.origin,
            severity: inner.severity,
            detail: inner.detail,
            message: inner.message,
        }),
        ..catalog_snapshot("composition.failed", "outer", json!({ "message": "outer" }))
    };

    let restored = RestoredDiagnostic::new(snapshot.clone());
    let public = super::super::user_events::from_claudine_error(&crate::error::ClaudineError::Io(
        std::io::Error::other("read the outer input"),
    ));
    let inner = super::super::user_events::from_claudine_error(&crate::error::ClaudineError::Io(
        std::io::Error::other("read the inner input"),
    ));
    let grandchild = public.clone();
    let public = public.with_cause(inner.with_cause(grandchild));
    let restored = restored.with_occurrence(public.clone());
    let reprojected = DiagnosticSnapshot::from_diagnostic(&restored);

    let native_wire = serde_json::to_value(&reprojected).unwrap();
    assert_eq!(native_wire, serde_json::to_value(&snapshot).unwrap());
    assert!(native_wire.get("event").is_none());
    assert_eq!(
        reprojected.cause.expect("cause survives").code,
        "io.read_failed"
    );

    let occurrence = super::super::user_events::selected(&restored).unwrap();
    let finished = occurrence.finished();
    assert!(std::sync::Arc::ptr_eq(&finished, &public.finished()));
    let public_wire = serde_json::to_value(&*finished).unwrap();
    assert_eq!(public_wire["cause"]["code"], "system/file/not-readable");
    assert_eq!(public_wire["cause"]["detail"]["reason"], "io_error");
    assert_eq!(public_wire["cause"]["detail"]["os_error"], "read the inner input");
    assert!(public_wire["cause"].get("cause").is_none());
}

/// The restoring boundary's framing reaches the human message without touching
/// any facet — the reason `with_context` exists instead of a second code.
#[test]
fn context_prefixes_the_message_but_not_the_facets() {
    let snapshot =
        DiagnosticSnapshot::from_diagnostic(&CompositionError::FileNotFound("gone.md".into()));
    let restored = RestoredDiagnostic::new(snapshot.clone()).with_context("cannot continue");

    assert_eq!(restored.to_string(), format!("cannot continue: {}", snapshot.message));
    assert_eq!(restored.code(), snapshot.code);
    assert_eq!(restored.detail(), snapshot.detail);
}

/// The whole reason restoration exists: the value must be discoverable by the
/// walk the CLI renders through and `err.*` classifies through.
#[test]
fn a_restored_diagnostic_is_discoverable_and_selectable() {
    let snapshot =
        DiagnosticSnapshot::from_diagnostic(&CompositionError::FileNotFound("gone.md".into()));
    let restored = RestoredDiagnostic::new(snapshot.clone());

    assert_eq!(
        as_diagnostic(erase(&restored)).map(|d| d.code()),
        Some("composition.invalid_file_reference")
    );

    let selected = select_effective_diagnostic(erase(&restored)).expect("a diagnostic is selected");
    assert_eq!(selected.diagnostic().map(|d| d.code()), Some(snapshot.code.as_str()));
    assert!(
        selected
            .block_error()
            .report_block_error_optimistic(Some(100))
            .contains("gone.md"),
        "the restored block must render the snapshot's message"
    );
}

/// A code this build's catalog does not know still restores — facets degrade to
/// the fallback row while `detail` and `message` carry through untouched.
#[test]
fn an_unknown_code_degrades_instead_of_failing() {
    let snapshot = DiagnosticSnapshot {
        schema_version: DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION,
        category: "future".to_string(),
        code: "future.unheard_of".to_string(),
        disposition: "correctable".to_string(),
        origin: "author".to_string(),
        severity: "error".to_string(),
        detail: json!({ "anything": 1 }),
        message: "from a newer producer".to_string(),
        cause: None,
        frontmatter_excerpt: None,
    };

    let restored = RestoredDiagnostic::new(snapshot.clone());

    assert_eq!(restored.code(), UNKNOWN_CODE_FALLBACK);
    assert_eq!(restored.detail(), snapshot.detail);
    assert_eq!(restored.to_string(), snapshot.message);
    assert!(restored.occurrence().is_none());
}
