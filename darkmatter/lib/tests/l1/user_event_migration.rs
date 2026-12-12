//! F2/L1: legacy selectors remain covered by the live diagnostic inventories.

use darkmatter::user_events::migration::{CROSSWALK, replacement};

#[test]
fn live_compose_render_finding_and_list_codes_have_exact_replacements() {
    use darkmatter::markdown::compose::policy::{COMPOSE_DIAGNOSTIC_CODES, RENDER_DIAGNOSTIC_CODES};
    use darkmatter::user_events::catalog::ACTIVE_CLASSIFICATIONS;
    for (code, _) in COMPOSE_DIAGNOSTIC_CODES.iter().chain(RENDER_DIAGNOSTIC_CODES).chain(darkmatter::findings::FINDING_CODES) {
        // A diagnostic added after the switch is listed by its classification.
        assert!(replacement(code).is_some() || ACTIVE_CLASSIFICATIONS.contains(code), "unmapped live diagnostic: {code}");
    }
    for code in darkmatter::markdown::lists::ListErrorCode::ALL {
        assert!(replacement(code.as_str()).is_some(), "unmapped list verdict: {}", code.as_str());
    }
}

#[test]
fn crosswalk_is_unique_sorted_and_every_replacement_is_registered() {
    assert!(CROSSWALK.windows(2).all(|pair| pair[0].legacy < pair[1].legacy));
    for entry in CROSSWALK {
        assert!(entry.routine.is_some() || !entry.classifications.is_empty(), "{} must explain its routine cases or have replacements", entry.legacy);
        if entry.routine.is_some() && !entry.classifications.is_empty() {
            assert_eq!(entry.legacy, "composition.no_executable", "only the mixed success/failure legacy code has both");
            assert_eq!(entry.classifications, &["sequence/missing"]);
        }
        for code in entry.classifications {
            assert!(code.parse::<darkmatter::user_events::Classification>().is_ok(), "{}: {code}", entry.legacy);
        }
    }
}

#[test]
fn split_selectors_cover_both_value_sites_and_generic_io_keeps_unknown_evidence() {
    for code in ["dm.expression.undeclared_property", "dm.expression.undeclared_member"] {
        assert_eq!(replacement(code).unwrap().classifications, &["condition/undefined-untyped", "interpolate/undefined-untyped"]);
    }
    assert!(replacement("io.network").unwrap().classifications.contains(&"system/network/failed"));
    assert!(replacement("io.permission_denied").unwrap().classifications.contains(&"system/file/not-allowed"));
    assert_eq!(replacement("composition.cancelled").unwrap().routine, Some("cancellation report context"));
}

#[test]
fn legacy_failure_selectors_include_narrower_operation_and_approval_verdicts() {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    use darkmatter::findings::Severity;

    for (legacy, active) in [
        ("dm.compose.failure", "command/malformed-url"),
        ("dm.compose.failure", "system/file/not-allowed"),
        ("dm.input.read_failure", "system/file/not-readable"),
        ("dm.input.read_failure", "system/file/not-writable"),
        ("dm.shell.failure", "system/file/not-readable"),
        ("dm.shell.failure", "system/file/not-writable"),
        ("dm.schema.slot_approval_required", "schema/not-approved"),
        ("dm.schema.slot_failed", "schema/not-approved"),
    ] {
        let policy = BlockingPolicy::default().deny_code(active);
        assert!(policy.blocks(Some(legacy), Severity::Warning), "{legacy}: {active}");
        assert!(!policy.blocks(Some("dm.hash.diff"), Severity::Warning), "{legacy}: {active}");
    }
}

#[test]
fn setter_failures_keep_typed_value_and_ancestor_verdicts() {
    use darkmatter::markdown::compose::setters::{SetterPlan, TokenClass, classify_token};
    use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
    for (arguments, code) in [
        (vec!["settings={a: 1, a: 2}"], "command/malformed"),
        (vec!["settings=1", "settings.name=value"], "parameters/invalid-type"),
        (vec!["settings=null", "settings.name=value"], "parameters/invalid-type"),
    ] {
        let setters = arguments.iter().map(|argument| match classify_token(argument) {
            TokenClass::Setter(setter) => setter,
            other => panic!("setter control was misclassified: {other:?}"),
        });
        let error = SetterPlan::new(setters).unwrap_err();
        let records = error_diagnostics(&error);
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].code, "dm.setter.invalid");
        let event = records[0].user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), code);
        assert_eq!(event.facts().origin, Some(darkmatter::user_events::EventOrigin::Caller));
        assert_eq!(event.facts().detail()["via"], "setter");
        assert_eq!(event.facts().detail()["value"], *arguments.last().unwrap());
        assert!(event.facts().location.is_none());
        assert_ne!(event.message(), "The message for this event could not be prepared.");
    }
    let TokenClass::Setter(control) = classify_token("settings={a: 1}") else { panic!("valid control"); };
    assert!(!SetterPlan::new([control]).unwrap().is_empty());
}

#[test]
fn public_report_diagnostic_constants_have_complete_migration_entries() {
    use darkmatter::markdown::compose::report_diagnostics as codes;
    let source = include_str!("../../src/markdown/compose/report_diagnostics.rs");
    let declared = source.lines().filter(|line| line.starts_with("pub const ") && line.contains("_CODE:")).count();
    let codes = [
        codes::FRONTMATTER_PARSE_CODE,
        codes::UNKNOWN_FUNCTION_CODE,
        codes::INPUT_READ_CODE,
        codes::DIRECTIVE_PARSE_CODE,
        codes::TOC_LINKING_INVALID_LEVEL_CODE,
        codes::TOC_LINKING_INVALID_CLEANUP_CODE,
        codes::TOC_LINKING_INVALID_FILTER_CODE,
        codes::FILE_LINKS_INVALID_DEPTH_CODE,
        codes::FILE_LINKS_MISSING_SOURCE_CODE,
        codes::FILE_LINKS_NOT_A_DIRECTORY_CODE,
        codes::FILE_LINKS_INVALID_GLOB_CODE,
        codes::NORMALIZATION_LEVEL_OVERFLOW_CODE,
        codes::NORMALIZATION_VALIDATION_FAILED_CODE,
        codes::TRANSCLUSION_HEADING_OVERFLOW_CODE,
        codes::SHELL_FAILURE_CODE,
        codes::TRANSCLUSION_FAILURE_CODE,
        codes::TRANSCLUSION_REMOTE_NEEDS_APPROVAL_CODE,
        codes::PENDING_SECTION_TARGET_CODE,
        codes::REFERENCE_FAILURE_CODE,
        codes::PARAMETER_BINDING_CODE,
        codes::SETTER_INVALID_CODE,
        codes::LIFECYCLE_FAILURE_CODE,
        codes::COMPOSE_FAILURE_CODE,
        codes::UNCODED_WARNING_CODE,
    ];
    assert_eq!(codes.len(), declared, "include each new public report code in this migration guard");
    for code in codes {
        assert!(replacement(code).is_some(), "unmapped public report code: {code}");
    }
}
