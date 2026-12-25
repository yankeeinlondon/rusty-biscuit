//! What a lifecycle handler's guards prove about `err`, and the calls
//! preflight rejects because of it.

use std::path::Path;

use darkmatter::lifecycle::error::LifecycleError;
use darkmatter::lifecycle::shell_template::lifecycle_declared_types;
use darkmatter::lifecycle::{md_host, reject_incompatible_calls};
use darkmatter::markdown::compose::expression::{
    ArgumentType, DeclaredTypes, Polarity, TypeScope, WriteSet, parse,
};
use darkmatter::user_events::inspection::EventTypeCatalog;
use serde_json::Value;

fn declared(host: &str) -> DeclaredTypes<'static> {
    lifecycle_declared_types(None, md_host::registry()).with_event_types(EventTypeCatalog::builtin(host).unwrap())
}

fn text(scope: &TypeScope<'_>, path: &str) -> String {
    scope.type_of_expr(&parse(path).unwrap())
        .map_or_else(|| "no subject".to_string(), |ty| ArgumentType::Typed(ty.shape().clone()).to_string())
}

/// The type `path` reads inside `guards`, each written in the one before.
fn read(host: &str, guards: &[&str], path: &str) -> String {
    let declared = declared(host);
    let scope = guards.iter().fold(TypeScope::unguarded(&declared), |scope, guard| scope.assume(&parse(guard).unwrap(), Polarity::True));
    text(&scope, path)
}

/// The type `path` reads where `guard` is false.
fn read_else(guard: &str, path: &str) -> String {
    let declared = declared("md");
    text(&TypeScope::unguarded(&declared).assume(&parse(guard).unwrap(), Polarity::False), path)
}

const UNKNOWN: &str = "unknown";
const EXIT_CODE: &str = "err.detail.exit_code";
const CAUSE_EXIT_CODE: &str = "err.cause.detail.exit_code";

#[test]
fn an_unguarded_read_assumes_no_code() {
    for path in ["err.detail.exit_code", "err.cause.detail.exit_code", "err.detail.cause.detail.exit_code"] {
        assert_eq!(read("md", &[], path), UNKNOWN, "{path}");
    }
}

#[test]
fn a_code_guard_selects_its_own_records_detail_and_no_other() {
    let cause = "err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed'";
    let present = format!("{cause} && err.cause.detail.exit_code != null");
    assert_eq!(read("md", &[cause], CAUSE_EXIT_CODE), "number(integer) | null");
    assert_eq!(read("md", &[&present], CAUSE_EXIT_CODE), "number(integer)");
    let nested = ["err.code == 'lifecycle/failed'", "err.cause.code == 'shell/failed'", "err.cause.detail.exit_code != null"];
    assert_eq!(read("md", &nested, CAUSE_EXIT_CODE), "number(integer)", "enclosing guards add up");
    assert_eq!(read("md", &["err.code == 'shell/failed'"], EXIT_CODE), "number(integer) | null");
    assert_eq!(read("md", &["err.code == 'shell/failed'"], CAUSE_EXIT_CODE), UNKNOWN, "the outer code says nothing of the cause");
    assert_eq!(read("md", &["err.cause.code == 'shell/failed'"], EXIT_CODE), UNKNOWN, "nor the cause's of the error");
    assert_eq!(read("md", &["err['code'] == 'shell/failed'"], "err['detail']['exit_code']"), "number(integer) | null");
}

#[test]
fn a_guard_on_the_cause_proves_it_present() {
    assert!(read("md", &[], "err.cause.message").ends_with("| null"));
    for guard in ["err.cause.code == 'shell/failed'", "err.cause.type == 'shell'", "err.cause != null"] {
        assert!(!read("md", &[guard], "err.cause.message").contains("null"), "{guard}");
        assert!(!read("md", &[guard], "err.cause").contains("null"), "{guard}");
    }
    assert!(read("md", &["err.code == 'shell/failed'"], "err.cause.message").ends_with("| null"));
}

#[test]
fn a_family_guard_proves_what_every_member_declares() {
    let exact = read("md", &["err.code == 'shell/not-approved/non-interactive'"], "err.detail.reason");
    let family = read("md", &["err.type == 'shell' && err.subtype == 'not-approved'"], "err.detail.reason");
    assert!(exact != UNKNOWN && family != UNKNOWN, "{exact} / {family}");
    assert_eq!(read("md", &["err.type == 'shell'"], EXIT_CODE), UNKNOWN, "only some shell errors carry it");
    assert_eq!(
        read("md", &["err.type == 'shell'", "err.code == 'shell/failed'"], EXIT_CODE),
        "number(integer) | null",
        "the exact code within the family",
    );
}

#[test]
fn inequality_and_else_prove_no_record() {
    for guard in ["err.code != 'shell/failed'", "!(err.code == 'shell/failed')", "err.code == 'shell/failed' || err.code == 'data/malformed'"] {
        assert_eq!(read("md", &[guard], EXIT_CODE), UNKNOWN, "{guard}");
    }
    assert_eq!(read_else("err.code == 'shell/failed'", EXIT_CODE), UNKNOWN);
    assert_eq!(read_else("err.code != 'shell/failed'", EXIT_CODE), UNKNOWN, "an else branch proves no record");
}

#[test]
fn the_order_of_true_conditions_does_not_matter() {
    const COLUMN: &str = "err.detail.data_location.column";
    let code = "err.code == 'data/malformed'";
    let present = format!("{COLUMN} != null");
    let typed = read("md", &[&format!("{code} && {present}")], COLUMN);
    assert!(typed != UNKNOWN && !typed.contains("null"), "{typed}");
    assert_eq!(read("md", &[&format!("{present} && {code}")], COLUMN), typed);
    assert_eq!(read("md", &[&present, code], COLUMN), typed, "in nested guards");
    assert_eq!(read("md", &[&format!("{COLUMN} && {code}")], COLUMN), typed, "a truthy read");
    assert_eq!(read("md", &[&format!("{EXIT_CODE} != 3 && err.code == 'shell/failed'")], EXIT_CODE), "number(integer) | null", "presence was not proven");
    for guard in [format!("{present} || {code}"), format!("{present} && err.code != 'data/malformed'")] {
        assert_eq!(read("md", &[&guard], COLUMN), UNKNOWN, "{guard}");
    }
    assert_eq!(read_else(&format!("{present} && {code}"), COLUMN), UNKNOWN);
}

#[test]
fn a_cancellation_opens_the_failure_that_began_it_one_record_at_a_time() {
    const CANCELLED: &str = "err.code == 'composition.cancelled'";
    let began = "err.detail.cause.code == 'shell/failed'";
    let inner = "err.detail.cause.detail.exit_code";
    assert_eq!(read("claudine", &[CANCELLED], "err.detail.group"), "string");
    assert_eq!(read("claudine", &[CANCELLED], inner), UNKNOWN);
    assert_eq!(read("claudine", &[CANCELLED, began], inner), "number(integer) | null");
    assert_eq!(read("claudine", &[began], inner), UNKNOWN, "only a cancellation's cause is a record");
    assert_eq!(read("claudine", &["err.type == 'composition'"], "err.detail.group"), UNKNOWN, "a cancellation has no type");
    assert_eq!(read("claudine", &[CANCELLED, "err.cause.code == 'shell/failed'"], CAUSE_EXIT_CODE), UNKNOWN, "a cancellation has no `cause`");

    let twice = [CANCELLED, "err.detail.cause.code == 'composition.cancelled'"];
    assert_eq!(read("claudine", &twice, "err.detail.cause.detail.leg"), "string");
    assert_eq!(read("claudine", &twice, "err.detail.cause.detail.cause.detail.exit_code"), UNKNOWN);
    let thrice = [twice[0], twice[1], "err.detail.cause.detail.cause.code == 'shell/failed'"];
    assert_eq!(read("claudine", &thrice, "err.detail.cause.detail.cause.detail.exit_code"), "number(integer) | null");
    assert_eq!(read("claudine", &thrice, inner), UNKNOWN, "the innermost code says nothing of the middle record");
    let caused = [CANCELLED, "err.detail.cause.code == 'lifecycle/failed'", "err.detail.cause.cause.code == 'shell/failed'"];
    assert_eq!(read("claudine", &caused, "err.detail.cause.cause.detail.exit_code"), "number(integer) | null");

    assert_eq!(read("md", &[CANCELLED], "err.detail.group"), UNKNOWN, "md reports no cancellation record");
}

#[test]
fn a_write_to_err_ends_what_a_guard_proved() {
    let declared = declared("md");
    let scope = TypeScope::unguarded(&declared).assume(&parse("err.code == 'shell/failed'").unwrap(), Polarity::True);
    assert_eq!(text(&scope, EXIT_CODE), "number(integer) | null");
    let written = scope.invalidate(&WriteSet::Paths(vec![declared.subject(&parse("err.code").unwrap()).unwrap()]));
    assert_eq!(text(&written, EXIT_CODE), UNKNOWN);
}

/// Preflight's verdict on the handler `failed`, with the property and
/// expression of a refused call.
fn preflight(handler: &str) -> Result<usize, (String, String)> {
    let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(handler).unwrap();
    let value: Value = serde_json::to_value(yaml).unwrap();
    let source = Path::new("doc.md");
    let config = md_host::parse_lifecycle(&value, source, None).expect("the lifecycle parses");
    match reject_incompatible_calls(&value, &config, source, None, md_host::registry(), None) {
        Ok(warnings) => Ok(warnings.len()),
        Err(LifecycleError::LifecycleCallRejected { property, expression, .. }) => Err((property, expression)),
        Err(other) => panic!("{other:?}"),
    }
}

fn handler(guard: &str, read: &str) -> String {
    format!("failed:\n  - when: \"{guard}\"\n    then:\n      - warn: \"{{{{ {read} }}}}\"\n")
}

const MALFORMED: &str = "err.code == 'data/malformed' && err.detail.data_location.column != null";
const MALFORMED_CAUSE: &str =
    "err.code == 'lifecycle/failed' && err.cause.code == 'data/malformed' && err.cause.detail.data_location.column != null";

#[test]
fn preflight_rejects_a_call_the_guarded_record_can_never_satisfy() {
    for (guard, read) in [
        (MALFORMED, "keys(err.detail.data_location.column)"),
        (MALFORMED_CAUSE, "keys(err.cause.detail.data_location.column)"),
    ] {
        assert_eq!(preflight(&handler(guard, read)), Err(("failed[0].then[0].warn.text".into(), read.into())), "{guard}");
    }
    for (guard, read) in [
        (MALFORMED, "keys(err.detail.data_location)"),
        (MALFORMED, "err.detail.data_location.column + 1"),
        (MALFORMED_CAUSE, "keys(err.cause.detail.data_location)"),
        ("err.code == 'lifecycle/failed' && err.cause.code == 'shell/failed' && err.cause.detail.exit_code != null",
            "err.cause.detail.exit_code"),
        // No guard says which record this is, so nothing is known of it.
        ("err.message != ''", "keys(err.detail.data_location.column)"),
        ("err.code == 'lifecycle/failed'", "keys(err.cause.detail.data_location.column)"),
        ("err.code != 'data/malformed'", "keys(err.detail.data_location.column)"),
    ] {
        assert_eq!(preflight(&handler(guard, read)), Ok(0), "{guard}: {read}");
    }
}

#[cfg(feature = "work-counters")]
#[test]
fn preflight_prepares_a_guarded_contract_once() {
    use darkmatter::work_counters::{Work, snapshot};
    let prepared = |document: &str| {
        let before = snapshot();
        let _ = preflight(document);
        snapshot().since(&before).get(Work::EventContractPreparation)
    };
    assert_eq!(prepared(&handler("err.message != ''", "keys(err.detail.data_location.column)")), 0, "no guard, no contract");
    let guarded = handler(MALFORMED_CAUSE, "keys(err.cause.detail.data_location.column)");
    let first = prepared(&guarded);
    assert!((1..=2).contains(&first), "at most the two codes the guard names: {first}");
    assert_eq!(prepared(&guarded), 0);
}
