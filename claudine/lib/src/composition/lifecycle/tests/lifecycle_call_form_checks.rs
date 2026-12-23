//! Claudine's binding checks over actions written as calls: each operand is
//! read as the expression it is, at the call scalar's own path, so an
//! unavailable `err`, a retired `_loop_*` or sequence name, and a call the
//! design-time check proves wrong are refused before any event runs.

use super::*;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::DarkmatterSchemas;

fn frontmatter(text: &str) -> serde_json::Value {
    let md = Markdown::from(text);
    serde_json::Value::Object(md.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
}

#[test]
fn the_motivating_initializer_passes_every_preparation_check() {
    let dir = tempfile::tempdir().unwrap();
    let text = "---\nspec: ./review.md\ninitialize:\n  - set_frontmatter(spec, 'open-rulings', [])\nfinalize: info('done')\n---\nbody\n";
    let value = frontmatter(text);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    let schema = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()))
        .effective_for(&Markdown::from(text))
        .unwrap();

    validate_no_nested_spans_in_literals(&value, &config, dummy_path()).expect("no nested span");
    validate_no_err_in_no_error_events(&value, &config, dummy_path()).expect("no unavailable read");
    bindings::reject_removed_loop_reads_in_lifecycle(dummy_path(), &config).expect("no retired loop read");
    bindings::reject_removed_lifecycle_reads(dummy_path(), &value, None, &config).expect("no retired sequence read");
    let warnings = reject_incompatible_calls(&value, &config, dummy_path(), Some(text), schema.as_ref())
        .expect("nothing is rejected");
    assert!(warnings.is_empty(), "{warnings:?}");
}

#[test]
fn err_read_by_a_call_operand_is_refused_where_its_event_has_none() {
    let refused = json!({ "start": ["info(err.message)"] });
    let config = parse_lifecycle_config(&refused, dummy_path()).unwrap();
    let error = validate_no_err_in_no_error_events(&refused, &config, dummy_path()).unwrap_err();
    let CompositionError::LifecycleErrNotAvailable { property, event, .. } = &error else {
        panic!("expected an unavailable `err`, got {error:?}");
    };
    assert_eq!((property.as_str(), event.as_str()), ("start[0]", "start"));

    // In `failure` the value is known only when the event runs: deferred.
    let deferred = json!({ "failure": ["info(err.message)", "set_frontmatter(err.message, 'k', 1)"] });
    let config = parse_lifecycle_config(&deferred, dummy_path()).unwrap();
    validate_no_err_in_no_error_events(&deferred, &config, dummy_path()).expect("`err` is available in `failure`");
    assert!(reject_incompatible_calls(&deferred, &config, dummy_path(), None, None).unwrap().is_empty());
}

#[test]
fn a_retired_loop_name_read_by_a_call_operand_is_refused_and_a_literal_is_data() {
    let config = parse_lifecycle_config(&json!({ "success": [{ "when": "true", "then": ["info(_loop_count)"] }] }), dummy_path()).unwrap();
    let error = bindings::reject_removed_loop_reads_in_lifecycle(dummy_path(), &config).unwrap_err();
    let CompositionError::RemovedGrammar { path, removed, .. } = &error else {
        panic!("expected a removed read, got {error:?}");
    };
    assert_eq!((path.as_str(), removed.as_str()), ("success[0].then[0]", "_loop_count"));

    let config = parse_lifecycle_config(&json!({ "success": ["info('_loop_count')"] }), dummy_path()).unwrap();
    bindings::reject_removed_loop_reads_in_lifecycle(dummy_path(), &config).expect("a quoted name is data");
}

#[test]
fn a_retired_sequence_name_read_by_a_call_operand_is_refused_at_the_scalar() {
    let value = json!({ "finalize": ["info('done')", "info(previous)"] });
    let config = parse_lifecycle_config(&value, dummy_path()).unwrap();
    let error = bindings::reject_removed_lifecycle_reads(dummy_path(), &value, None, &config).unwrap_err();
    let CompositionError::RemovedGrammar { path, removed, site, .. } = &error else {
        panic!("expected a removed read, got {error:?}");
    };
    assert_eq!((path.as_str(), removed.as_str()), ("finalize[1]", "previous"));
    assert_eq!(site.as_ref().and_then(|site| site.property.as_deref()), Some("finalize[1]"));

    // A document property of that name is the document's own.
    let declared = json!({ "previous": 1, "finalize": ["info(previous)"] });
    let config = parse_lifecycle_config(&declared, dummy_path()).unwrap();
    bindings::reject_removed_lifecycle_reads(dummy_path(), &declared, None, &config).expect("a declared property");
}

#[test]
fn a_call_the_outer_signature_refuses_is_rejected_at_its_scalar() {
    let text = "---\nspec: ./review.md\ninitialize:\n  - when: spec\n    then: [info('ok')]\n    else:\n      - merge_frontmatter(spec, 5)\n---\nbody\n";
    let value = frontmatter(text);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    let error = reject_incompatible_calls(&value, &config, dummy_path(), Some(text), None).expect_err("rejected");
    let CompositionError::LifecycleCallRejected { property, .. } = &error else {
        panic!("expected a rejected call, got {error:?}");
    };
    assert_eq!(property, "initialize[0].else[0]");
    let diagnostic = error.lifecycle_call_diagnostic().expect("a located record");
    let source = diagnostic.source.as_ref().expect("a source");
    assert_eq!((source.line, source.column), (Some(7), Some(33)), "the caret is on `5`");
}
