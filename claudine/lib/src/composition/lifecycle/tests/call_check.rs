//! The design-time call check on Claudine's lifecycle surfaces, and the host
//! catalog typing Claudine's globals.

use super::*;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::{
    DeclaredTypes, Shape, TypeScope, check_expression_calls, parse, parse_spanned,
};
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};

fn frontmatter(text: &str) -> serde_json::Value {
    let md = Markdown::from(text);
    serde_json::Value::Object(md.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
}

fn effective(dir: &Path, text: &str) -> EffectiveSchema {
    DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir))
        .effective_for(&Markdown::from(text))
        .expect("the schema resolves")
        .expect("an effective schema")
}

fn shape_text(shape: &Shape) -> String {
    darkmatter::markdown::compose::expression::ArgumentType::Typed(shape.clone()).to_string()
}

/// `min(flag, 5)` in a Claudine lifecycle action is rejected with the same
/// verdict the body call gets.
#[test]
fn a_lifecycle_call_is_rejected_like_the_body_call() {
    let dir = tempfile::tempdir().unwrap();
    let text = "---\n$schema:\n  flag: boolean(required)\nflag: true\nsuccess:\n  - say: \"{{ min(flag, 5) }}\"\n---\nbody\n";
    let value = frontmatter(text);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    let schema = effective(dir.path(), text);
    let error = reject_incompatible_calls(&value, &config, dummy_path(), None, Some(&schema)).expect_err("rejected");
    let CompositionError::LifecycleCallRejected { property, source, .. } = &error else {
        panic!("{error:?}");
    };
    assert_eq!(property, "success[0].say.text");
    let declared = DeclaredTypes::for_schema(Some(&schema));
    let body = check_expression_calls(&parse_spanned("min(flag, 5)").unwrap(), &TypeScope::unguarded(&declared)).remove(0);
    assert_eq!(source.to_string(), body.rejection_message());

    let fixed = "---\n$schema:\n  flag: boolean(required)\nflag: true\nsuccess:\n  - say: \"{{ flag ? 'yes' : 'no' }}\"\n---\nbody\n";
    let value = frontmatter(fixed);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    assert!(reject_incompatible_calls(&value, &config, dummy_path(), None, Some(&effective(dir.path(), fixed))).is_ok());
}

/// Claudine's globals are typed by its host catalog: the registry carries
/// it, and a sequence site that declares `seq` reads it.
#[test]
fn claudine_globals_take_their_host_catalog_types() {
    let declared = shell_template::lifecycle_declared_types(None, claudine_registry());
    let scope = TypeScope::unguarded(&declared);
    let count = scope.type_of_expr(&parse("loop.count").unwrap()).unwrap();
    assert_eq!(shape_text(count.shape()), "number(integer;min(1)) | null");

    let roots = ["seq"];
    let sequence = DeclaredTypes::new(None)
        .with_host_globals(&roots)
        .with_global_catalog(crate::composition::schema::globals::claudine_globals());
    let scope = TypeScope::unguarded(&sequence);
    let index = scope.type_of_expr(&parse("seq.index").unwrap()).unwrap();
    assert_eq!(shape_text(index.shape()), "number(integer;min(1)) | null");
}

/// Under Claudine's registry a guard narrows the lifecycle sites it selects,
/// a `set` ends the fact, and a host global shadowing a document property
/// is a separate subject: a guard on `fm.seq` narrows the document property
/// and never the host's `seq`.
#[test]
fn a_guard_narrows_until_a_write_and_never_reaches_a_shadowing_host_global() {
    use darkmatter::markdown::compose::expression::{ArgumentCategory, Polarity};

    let dir = tempfile::tempdir().unwrap();
    let text = "---\n$schema:\n  seq: number\nsuccess:\n  - when: fm.seq\n    then:\n      - say: \"{{ min(fm.seq, 5) }}\"\n      - set:\n          seq: 3\n      - say: \"{{ min(fm.seq, 6) }}\"\n---\nbody\n";
    let value = frontmatter(text);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    let schema = effective(dir.path(), text);
    let found: Vec<(String, ArgumentCategory)> =
        darkmatter::lifecycle::lifecycle_call_checks(&value, &config, claudine_registry(), Some(&schema))
            .into_iter()
            .flat_map(|surface| {
                let property = surface.property.to_string();
                surface.checks.into_iter().map(move |found| (property.clone(), found.check.category()))
            })
            .collect();
    assert_eq!(found, [("success[0].then[2].say.text".to_string(), ArgumentCategory::NullableMatch)]);
    assert!(reject_incompatible_calls(&value, &config, dummy_path(), None, Some(&schema)).is_ok());

    // At a sequence site `seq` is the host's global, shadowing the property.
    let roots = ["seq"];
    let sequence = DeclaredTypes::for_schema(Some(&schema))
        .with_host_globals(&roots)
        .with_global_catalog(crate::composition::schema::globals::claudine_globals());
    let site = TypeScope::unguarded(&sequence);
    let guarded = site.assume(&parse("fm.seq").unwrap(), Polarity::True);
    let read = |scope: &TypeScope<'_>, path: &str| shape_text(scope.type_of_expr(&parse(path).unwrap()).unwrap().shape());
    assert_eq!(read(&guarded, "fm.seq"), "number");
    assert_eq!(read(&site, "fm.seq"), "number | null");
    assert_eq!(read(&guarded, "seq.index"), read(&site, "seq.index"), "the host global is not the guarded property");
    assert_ne!(read(&site, "seq.index"), "unknown");
}

/// A category 3 lifecycle call is not rejected: Claudine receives its shared
/// warning, located at the argument in the authored text, to report with the
/// composition's own warnings.
#[test]
fn a_category_3_lifecycle_call_returns_its_located_warning() {
    let dir = tempfile::tempdir().unwrap();
    let text = "---\n$schema:\n  label: string\nlabel: \"7\"\nsuccess:\n  - when: min(label, 5) > 1\n    then:\n      - say: done\n---\nBody\n";
    let value = frontmatter(text);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    let schema = effective(dir.path(), text);
    let warnings = reject_incompatible_calls(&value, &config, dummy_path(), Some(text), Some(&schema))
        .expect("a category 3 call is not rejected");
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    let diagnostic = warnings[0].diagnostic.as_ref().expect("the shared record");
    assert_eq!(diagnostic.code, darkmatter::markdown::compose::expression::UNCERTAIN_CALL_CODE);
    let source = diagnostic.source.as_ref().expect("located");
    // `label` in `  - when: min(label, 5) > 1`, line 6.
    assert_eq!((source.line, source.column), (Some(6), Some(15)));
}

/// A rejected lifecycle call keeps Darkmatter's shared record through the
/// conversion, located at the argument in the authored text.
#[test]
fn a_rejected_lifecycle_call_keeps_its_located_shared_record() {
    use darkmatter::markdown::compose::expression::{INCOMPATIBLE_CALL_CODE, Severity};

    let text = "---\nsuccess:\n  - say: \"{{ min(true, 5) }}\"\n---\nbody\n";
    let value = frontmatter(text);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    let error = reject_incompatible_calls(&value, &config, dummy_path(), Some(text), None).expect_err("rejected");
    let diagnostic = error.lifecycle_call_diagnostic().unwrap_or_else(|| panic!("no shared record: {error:?}"));
    assert_eq!(diagnostic.code, INCOMPATIBLE_CALL_CODE);
    assert_eq!(diagnostic.severity, Severity::Error);
    assert_eq!(diagnostic.expected_type.as_deref(), Some("number"));
    assert_eq!(diagnostic.actual_type.as_deref(), Some("literal true"));
    let source = diagnostic.source.as_ref().expect("located");
    assert_eq!(source.file.as_deref(), Some(dummy_path()));
    // `true` in `  - say: "{{ min(true, 5) }}"`, line 3.
    assert_eq!((source.line, source.column), (Some(3), Some(18)));
}

/// Claudine's registration extends `current` with the two process members,
/// so its lifecycle check types them: numeric uses pass, a number where no
/// conversion applies is rejected, and a guard on the child PID refines
/// nothing. Darkmatter's catalog alone does not know either member.
#[test]
fn the_current_process_members_are_typed_on_lifecycle_sites() {
    let accepted = "---\nsuccess:\n  - when: \"current.agent_pid != null\"\n    then:\n      - say: \"{{ min(current.agent_pid || 1, 5) }} {{ min(current.claudine_pid, 5) }}\"\n---\nbody\n";
    let value = frontmatter(accepted);
    let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
    reject_incompatible_calls(&value, &config, dummy_path(), None, None)
        .expect("numeric uses of both members pass");

    for (call, property) in [("keys(current.claudine_pid)", "success[0].say.text"), ("first(current.agent_pid || 1)", "success[0].say.text")] {
        let text = format!("---\nsuccess:\n  - say: \"{{{{ {call} }}}}\"\n---\nbody\n");
        let value = frontmatter(&text);
        let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
        let error = reject_incompatible_calls(&value, &config, dummy_path(), None, None)
            .expect_err(call);
        let CompositionError::LifecycleCallRejected { property: at, .. } = &error else { panic!("{call}: {error:?}") };
        assert_eq!(at, property, "{call}");
    }

    let declared = shell_template::lifecycle_declared_types(None, claudine_registry());
    let scope = TypeScope::unguarded(&declared);
    assert_eq!(shape_text(scope.type_of_expr(&parse("current.claudine_pid").unwrap()).unwrap().shape()), "number(integer;min(1))");
    assert_eq!(shape_text(scope.type_of_expr(&parse("current.agent_pid").unwrap()).unwrap().shape()), "number(integer;min(1)) | null");
    let guarded = scope.assume(&parse("current.agent_pid != null").unwrap(), darkmatter::markdown::compose::expression::Polarity::True);
    assert!(guarded.type_of_expr(&parse("current.agent_pid").unwrap()).unwrap().shape().admits_null(), "no guard refines `current`");

    let plain = DeclaredTypes::new(None);
    let plain = TypeScope::unguarded(&plain);
    assert_eq!(shape_text(plain.type_of_expr(&parse("current.claudine_pid").unwrap()).unwrap().shape()), "unknown");
}

/// A member or bracket step on bare `current` reads its key listing's `null`
/// placeholder at run time, so a lifecycle guard and a loop gate that pass
/// it to a number parameter are refused before any event runs, where the
/// dotted read is accepted at the same site.
#[test]
fn a_placeholder_pid_selector_is_refused_on_a_guard_and_a_loop_gate() {
    let check = |text: &str| {
        let value = frontmatter(text);
        let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
        reject_incompatible_calls(&value, &config, dummy_path(), None, None)
    };
    let guard = |read: &str| format!("---\nsuccess:\n  - when: \"min({read}, 5) > 0\"\n    then:\n      - info: pid\n---\nbody\n");
    let gate = |read: &str| {
        format!("---\nloop:\n  max: 1\n  until: \"true\"\n  gate:\n    - when: \"min({read}, 5) > 0\"\n      then:\n        - info: pid\n---\nbody\n")
    };
    for read in ["current.claudine_pid", "(current.claudine_pid)"] {
        check(&guard(read)).unwrap_or_else(|error| panic!("guard {read}: {error:?}"));
        check(&gate(read)).unwrap_or_else(|error| panic!("gate {read}: {error:?}"));
    }
    for read in ["current['claudine_pid']", "(current).claudine_pid"] {
        for (site, text, property) in [("guard", guard(read), "success[0].when"), ("gate", gate(read), "loop.gate[0].when")] {
            let error = check(&text).expect_err(&format!("{site} {read}"));
            let CompositionError::LifecycleCallRejected { property: at, .. } = &error else { panic!("{site} {read}: {error:?}") };
            assert_eq!(at, property, "{site} {read}");
        }
    }

    let declared = shell_template::lifecycle_declared_types(None, claudine_registry());
    let scope = TypeScope::unguarded(&declared);
    for read in ["current['claudine_pid']", "(current).claudine_pid", "current['agent_pid']"] {
        assert_eq!(shape_text(scope.type_of_expr(&parse(read).unwrap()).unwrap().shape()), "null", "{read}");
    }
}

/// A sequence site types the members with Claudine's catalog, as the
/// sequence preflight's declared layer does.
#[test]
fn a_sequence_site_types_the_current_process_members() {
    let roots = ["seq"];
    let sequence = DeclaredTypes::new(None)
        .with_host_globals(&roots)
        .with_global_catalog(crate::composition::schema::globals::claudine_globals());
    let scope = TypeScope::unguarded(&sequence);
    assert!(check_expression_calls(&parse_spanned("min(current.claudine_pid, seq.index || 1)").unwrap(), &scope).iter().all(|check| !check.is_rejected()));
    assert!(check_expression_calls(&parse_spanned("keys(current.agent_pid || 1)").unwrap(), &scope).iter().any(|check| check.is_rejected()));
    assert!(
        check_expression_calls(&parse_spanned("min(current['claudine_pid'], seq.index || 1)").unwrap(), &scope).iter().any(|check| check.is_rejected()),
        "a step on bare `current` reads the null placeholder at a sequence site too",
    );
}

/// A test-only host function with a text-only parameter: a number is a type
/// error before any conversion (`reject_sources`), where `upper`'s `string`
/// converts it. A function signature refuses `string(no-coerce)`, so the
/// registration fact is how a host spells that boundary. Claudine registers
/// no host function; entering this set on the test thread puts it in front
/// of the same Darkmatter call check Claudine's launch runs.
fn text_only_host() -> darkmatter::markdown::compose::expression::HostFunctions {
    use darkmatter::markdown::compose::expression::{HostFunctionCatalog, HostFunctions};
    const CATALOG: &str = "kind: expression-schema\ncategories:\n    - Fixture -> Test-only functions.\ntypes:\n    text_only: |-\n        function(\n            parameters(value: string);\n            returns(string);\n            category(Fixture);\n        ) -> Returns its text argument unchanged.\n";
    let catalog = HostFunctionCatalog::load(CATALOG, "text-only.yaml").expect("the fixture catalog loads");
    HostFunctions::builder(catalog)
        .function(
            "text_only",
            &[],
            |registration| registration.reject_sources("value", &[simplified_schema::coercion::ValueKind::Number]),
            std::sync::Arc::new(|_| panic!("the launch check evaluates nothing")),
        )
        .build()
        .expect("the fixture host registers")
}

/// The text-only control on a direct launch: Claudine's lifecycle checker
/// and its canonical preparation (body and lifecycle alike) take a text
/// literal and refuse either PID, while the numeric call and the agent PID
/// with a numeric fallback stay accepted.
#[test]
fn a_text_only_parameter_refuses_either_pid_at_launch() {
    let host = text_only_host();
    let _scope = host.enter();
    let lifecycle = |call: &str| {
        let text = format!("---\nsuccess:\n  - say: \"{{{{ {call} }}}}\"\n---\nbody\n");
        let value = frontmatter(&text);
        let config = parse_lifecycle_config(&value, dummy_path()).expect("the lifecycle parses");
        reject_incompatible_calls(&value, &config, dummy_path(), None, None)
    };
    for accepted in ["text_only('1234')", "min(current.claudine_pid, 5)", "min(current.agent_pid || 0, 5)", "upper(current.claudine_pid)"] {
        lifecycle(accepted).unwrap_or_else(|error| panic!("{accepted}: {error:?}"));
    }
    for refused in ["text_only(current.claudine_pid)", "text_only(current.agent_pid || 0)"] {
        let error = lifecycle(refused).expect_err(refused);
        let CompositionError::LifecycleCallRejected { property, .. } = &error else { panic!("{refused}: {error:?}") };
        assert_eq!(property, "success[0].say.text", "{refused}");
    }

    let dir = tempfile::tempdir().unwrap();
    let prepare = |body: &str| {
        let file = dir.path().join("doc.md");
        let text = format!("---\ntitle: pids\n---\n{body}\n");
        std::fs::write(&file, &text).unwrap();
        let source = crate::composition::ResolvedCompositionSource {
            original_ref: file.display().to_string(),
            resolved_path: file,
            original_text: text.clone(),
            markdown: text.into(),
        };
        let options = crate::composition::PrepareOptions {
            file_ref_fallback_dir: Some(dir.path().to_path_buf()),
            ..crate::composition::PrepareOptions::new(crate::test_support::context())
        };
        crate::composition::prepare_direct_with_schema(&source, options)
    };
    for accepted in ["{{ min(current.claudine_pid, 5) }}", "{{ min(current.agent_pid || 0, 5) }}"] {
        prepare(accepted).unwrap_or_else(|error| panic!("{accepted}: {error}"));
    }
    for refused in ["{{ text_only(current.claudine_pid) }}", "{{ text_only(current.agent_pid || 0) }}"] {
        let error = prepare(refused).expect_err(refused);
        let message = error.to_string();
        assert!(message.contains("text_only") && message.contains("category 5"), "{refused}: {message}");
    }
}

/// The same control at a sequence site, typed by the layer sequence
/// preflight builds (Claudine's catalog over `seq`).
#[test]
fn a_text_only_parameter_refuses_either_pid_at_a_sequence_site() {
    let host = text_only_host();
    let _scope = host.enter();
    let roots = ["seq"];
    let sequence = DeclaredTypes::new(None)
        .with_host_globals(&roots)
        .with_global_catalog(crate::composition::schema::globals::claudine_globals());
    let scope = TypeScope::unguarded(&sequence);
    let rejected = |source: &str| check_expression_calls(&parse_spanned(source).unwrap(), &scope).iter().any(|check| check.is_rejected());
    for accepted in ["text_only('1234')", "min(current.claudine_pid, seq.index || 1)", "min(current.agent_pid || 0, 5)"] {
        assert!(!rejected(accepted), "{accepted}");
    }
    for refused in ["text_only(current.claudine_pid)", "text_only(current.agent_pid || 0)"] {
        assert!(rejected(refused), "{refused}");
    }
}

/// A call a guard's error record can never satisfy fails preparation, so
/// nothing of the document runs.
#[test]
fn a_call_the_guarded_error_can_never_satisfy_fails_preparation() {
    let prepare = |guard: &str, read: &str| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        let text = format!("---\nfailure:\n  - when: \"{guard}\"\n    then:\n      - warn: \"{{{{ {read} }}}}\"\n---\nbody\n");
        std::fs::write(&path, &text).unwrap();
        let source = crate::composition::ResolvedCompositionSource {
            original_ref: path.display().to_string(),
            resolved_path: path,
            markdown: text.as_str().into(),
            original_text: text,
        };
        let context = crate::test_support::context_at(dir.path());
        crate::composition::prepare_direct(&source, crate::composition::PrepareOptions::new(context)).map(drop)
    };
    for (record, member, misuse) in [
        ("err.code == 'data/malformed'", "err.detail.data_location.column", "keys"),
        ("err.code == 'lifecycle/failed' && err.cause.code == 'data/malformed'", "err.cause.detail.data_location.column", "keys"),
        ("err.code == 'composition.cancelled'", "err.detail.group", "keys"),
        ("err.code == 'composition.cancelled' && err.detail.cause.code == 'shell/failed'", "err.detail.cause.detail.exit_code", "keys"),
    ] {
        let guard = format!("{record} && {member} != null");
        let error = prepare(&guard, &format!("{misuse}({member})")).expect_err(record);
        let CompositionError::LifecycleCallRejected { property, .. } = &error else { panic!("{error:?}") };
        assert_eq!(property, "failure[0].then[0].warn.text");
        prepare(&guard, member).unwrap_or_else(|error| panic!("{record}: {error:?}"));
        // Without the guard the member's type is not known.
        prepare("err.message != ''", &format!("{misuse}({member})")).unwrap_or_else(|error| panic!("{member}: {error:?}"));
    }
}
