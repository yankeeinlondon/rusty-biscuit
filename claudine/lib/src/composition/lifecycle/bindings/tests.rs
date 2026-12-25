//! The lifecycle binding matrix: every catalog global in every scope, checked
//! through Darkmatter's passive validation and its runtime session alike.

use crate::composition::LifecycleErrorInfoExt;
use darkmatter::markdown::compose::expression::{
    AuthoredMode, BindingError, EvaluationLookup, EvaluationSession, ExpressionError, evaluate,
    parse, prepare_value, validate_prepared,
};
use serde_json::{Map, Value, json};

use super::*;
use crate::composition::looping::LoopAmbient;

mod loop_member_reads;

/// A document whose properties share the globals' names, so any fall-through
/// from a global to the document is visible.
struct Document(Map<String, Value>);

impl Document {
    fn shadowing() -> Self {
        let Value::Object(map) = json!({
            "err": "document err",
            "timing": "document timing",
            "group": "document group",
            "outputs": "document outputs",
            "loop": {"count": "document count", "missing": "document missing"},
        }) else {
            unreachable!()
        };
        Self(map)
    }
}

impl EvaluationLookup for Document {
    fn get(&self, path: &str) -> Option<Value> {
        let path = path.strip_prefix("fm.").unwrap_or(path);
        let mut segments = path.split('.');
        let mut current = self.0.get(segments.next()?)?;
        for segment in segments {
            current = current.get(segment)?;
        }
        Some(current.clone())
    }
}

/// What a scope declares for one global.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Expect {
    /// Available; reading it yields this scope's runtime value.
    Available,
    /// Unavailable with this reason code.
    Unavailable(&'static str),
    /// Execution-dependent: deferred by passive validation.
    Deferred,
    /// Not declared in this scope: a document property.
    Document,
}

/// The ratified matrix (design-contracts C3, narrowed by NR-3/NR-4), with
/// group membership unknown — the passive-check posture.
fn expected(scope: LifecycleScope, root: &str) -> Expect {
    use Expect::*;
    use LifecycleScope as S;
    use LifecycleSignal as E;
    let approval = matches!(scope, S::LifecycleShellApproval | S::SequenceShellApproval);
    match root {
        "err" => match scope {
            S::Event(E::Blocked | E::Failure | E::Cancelled | E::Finalize) | S::TaskTeardown => Available,
            _ if approval => Unavailable(PREFLIGHT_UNAVAILABLE),
            _ => Unavailable(EVENT_HAS_NO_ERROR),
        },
        "timing" if approval => Unavailable(PREFLIGHT_UNAVAILABLE),
        "timing" => Available,
        "group" if approval => Unavailable(PREFLIGHT_UNAVAILABLE),
        "group" => Deferred,
        "outputs" => Document,
        "loop" if scope == S::SequenceShellApproval => Unavailable(PREFLIGHT_UNAVAILABLE),
        "loop" => Deferred,
        other => unreachable!("{other}"),
    }
}

const ROOTS: [&str; 5] = ["err", "timing", "group", "outputs", "loop"];

/// The values of one loop iteration, distinct from every document value.
fn ambient() -> LoopAmbient {
    LoopAmbient::new(2, false, true, "out-1", 3)
}

#[test]
fn the_matrix_has_every_scope() {
    assert_eq!(LifecycleScope::ALL.len(), 12);
    assert_eq!(&LifecycleScope::ALL[..LifecycleSignal::ALL.len()],
        &LifecycleSignal::ALL.map(LifecycleScope::Event));
    let ids: std::collections::BTreeSet<_> = LifecycleScope::ALL.iter().map(|s| s.id()).collect();
    assert_eq!(ids.len(), LifecycleScope::ALL.len(), "scope ids are distinct");
}

#[test]
fn passive_validation_follows_the_matrix_in_an_inactive_branch() {
    for scope in LifecycleScope::ALL {
        let view = binding_view(scope, GroupMembership::Unknown);
        for root in ROOTS {
            // The read sits in a branch that never runs: a definite violation
            // must still be found, without evaluating anything.
            let text = format!("{{{{ false ? {root}.code : 'x' }}}}");
            let prepared = prepare_value(&Value::String(text), AuthoredMode::InterpolatedValue)
                .expect("prepares");
            let found: Vec<_> = validate_prepared(&prepared, &view)
                .into_iter()
                .filter_map(|diagnostic| match diagnostic.error {
                    ExpressionError::Binding(binding) => match *binding {
                        BindingError::Unavailable(read) => Some((read.root, read.reason.code().to_string())),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            match expected(scope, root) {
                Expect::Unavailable(code) => assert_eq!(
                    found,
                    vec![(root.to_string(), code.to_string())],
                    "{scope:?}: `{root}`"
                ),
                Expect::Available | Expect::Deferred | Expect::Document => {
                    assert!(found.is_empty(), "{scope:?}: `{root}` reported {found:?}");
                }
            }
        }
    }
}

#[test]
fn runtime_resolution_follows_the_matrix_and_never_reads_the_document() {
    let err = LifecycleErrorInfo::from_action_failure("shell", "exit 2");
    let timing = LifecycleTiming {
        document_ms: Some(7),
        total_ms: None,
        step_ms: None,
    };
    let group = Map::from_iter([("label".to_string(), json!("g"))]);
    let ambient = ambient();
    let document = Document::shadowing();
    for scope in LifecycleScope::ALL {
        for (membership, in_loop) in [(None, None), (Some(&group), Some(&ambient))] {
            let values = LifecycleValues {
                err: Some(&err),
                timing: Some(&timing),
                group: membership,
                seq: None,
            };
            let (view, entries) = runtime_bindings_in_loop(scope, values, in_loop);
            let session = EvaluationSession::associate(view, &document, entries)
                .expect("the catalog's entries satisfy its own view");
            for root in ROOTS {
                let result = evaluate(&parse(root).unwrap(), &session);
                let expect = match (expected(scope, root), membership) {
                    (Expect::Deferred, Some(_)) => Expect::Available,
                    (Expect::Deferred, None) if root == "loop" => Expect::Unavailable(OUTSIDE_LOOP),
                    (Expect::Deferred, None) => Expect::Unavailable(OUTSIDE_GROUP),
                    (other, _) => other,
                };
                match expect {
                    Expect::Available => {
                        let value = result.unwrap_or_else(|e| panic!("{scope:?} `{root}`: {e}"));
                        let wanted = match root {
                            "err" => err.to_value(),
                            "timing" => timing.to_value(),
                            "group" => Value::Object(group.clone()),
                            "loop" => ambient.to_value(),
                            _ => unreachable!(),
                        };
                        assert_eq!(value, wanted, "{scope:?}: `{root}` is the runtime value");
                    }
                    Expect::Unavailable(code) => {
                        let error = result.expect_err(&format!("{scope:?}: `{root}` is unavailable"));
                        let ExpressionError::Binding(binding) = error else {
                            panic!("{scope:?} `{root}`: expected a binding error, got {error:?}");
                        };
                        let BindingError::Unavailable(read) = *binding else {
                            panic!("{scope:?} `{root}`: expected an unavailable read");
                        };
                        assert_eq!(read.reason.code(), code, "{scope:?}: `{root}`");
                        assert_eq!(read.scope.as_str(), scope.id());
                    }
                    Expect::Document => {
                        assert_eq!(result.unwrap(), json!(format!("document {root}")));
                    }
                    Expect::Deferred => unreachable!(),
                }
                // `fm.<root>` always reads the document, whatever the global.
                let document_value = match root {
                    "loop" => json!({"count": "document count", "missing": "document missing"}),
                    _ => json!(format!("document {root}")),
                };
                assert_eq!(
                    evaluate(&parse(&format!("fm.{root}")).unwrap(), &session).unwrap(),
                    document_value,
                    "{scope:?}: `fm.{root}`"
                );
            }
        }
    }
}

#[test]
fn err_is_an_explicit_null_where_an_error_may_be_absent() {
    let document = Document::shadowing();
    for scope in [
        LifecycleScope::Event(LifecycleSignal::Finalize),
        LifecycleScope::TaskTeardown,
    ] {
        let (view, entries) = runtime_bindings(scope, LifecycleValues::default());
        let session = EvaluationSession::associate(view, &document, entries).unwrap();
        assert_eq!(
            evaluate(&parse("err").unwrap(), &session).unwrap(),
            Value::Null,
            "{scope:?}: no failure is `null`, never the document's `err`"
        );
        assert_eq!(evaluate(&parse("err.code").unwrap(), &session).unwrap(), Value::Null);
    }
}

#[test]
fn an_omitted_entry_fails_association_but_an_explicit_unavailable_entry_does_not() {
    let document = Document::shadowing();
    let scope = LifecycleScope::Event(LifecycleSignal::Start);
    let (view, mut entries) = runtime_bindings(scope, LifecycleValues::default());
    assert!(matches!(entries["err"], RuntimeBinding::Unavailable(_)));
    assert!(EvaluationSession::associate(view.clone(), &document, entries.clone()).is_ok());

    entries.remove("err");
    let error = EvaluationSession::associate(view, &document, entries)
        .expect_err("unavailability is an entry, never an omission");
    assert!(
        matches!(&error, BindingError::OmittedDeclaredGlobal { root, .. } if root == "err"),
        "{error:?}"
    );
}

#[test]
fn approval_diagnostics_name_late_globals_and_namespaces_in_any_branch() {
    for (scope, raw, root) in [
        (LifecycleScope::LifecycleShellApproval, "echo {{ err.message }}", "err"),
        (LifecycleScope::LifecycleShellApproval, "echo {{ false ? timing : 'x' }}", "timing"),
        (LifecycleScope::LifecycleShellApproval, "echo {{ group.label }}", "group"),
        (LifecycleScope::LifecycleShellApproval, "echo {{ current.branch }}", "current"),
        (LifecycleScope::SequenceShellApproval, "echo {{ seq.outputs[0] }}", "seq"),
        (LifecycleScope::SequenceShellApproval, "echo {{ x || current.os }}", "current"),
    ] {
        let diagnostics = approval_diagnostics(raw, scope).expect("parses");
        let roots: Vec<_> = diagnostics.iter().filter_map(|d| unavailable_root(&d.error)).collect();
        assert_eq!(roots, vec![root], "{scope:?}: `{raw}`");
    }
    // Document data, `fm.*`, and namespaces with values at approval pass;
    // `current_env` is ordinary document data, not a late namespace.
    for raw in ["echo {{ fm.err }} {{ ctx.repo }} {{ env.HOME }} {{ plan }} {{ current_env.HOME }}"] {
        for scope in [LifecycleScope::LifecycleShellApproval, LifecycleScope::SequenceShellApproval] {
            assert!(approval_diagnostics(raw, scope).unwrap().is_empty(), "{scope:?}: `{raw}`");
        }
    }
    // `outputs` is only refused across a whole sequence.
    assert!(approval_diagnostics("echo {{ outputs }}", LifecycleScope::LifecycleShellApproval)
        .unwrap()
        .is_empty());
}

/// Claudine's process IDs extend `current`, and stay late like every member
/// of it: approval refuses them in both scopes exactly as it refuses
/// `current.branch`, alone, beside another hole, and in a dead branch.
#[test]
fn approval_diagnostics_refuse_the_process_ids_like_any_current_read() {
    for scope in [LifecycleScope::LifecycleShellApproval, LifecycleScope::SequenceShellApproval] {
        for member in ["claudine_pid", "agent_pid"] {
            for raw in [
                format!("echo {{{{ current.{member} }}}}"),
                format!("echo {{{{ x }}}} {{{{ current.{member} }}}}"),
                format!("echo {{{{ false ? current.{member} : 1 }}}}"),
            ] {
                let roots = |raw: &str| -> Vec<String> {
                    let diagnostics = approval_diagnostics(raw, scope).expect("parses");
                    diagnostics.iter().filter_map(|d| unavailable_root(&d.error).map(str::to_string)).collect()
                };
                assert_eq!(roots(&raw), ["current"], "{scope:?}: `{raw}`");
                assert_eq!(roots(&raw), roots(&raw.replace(member, "branch")), "{scope:?}: `{raw}`");
            }
        }
    }
}

#[test]
fn prepared_approval_diagnostics_equal_the_text_entry_point() {
    use darkmatter::markdown::compose::expression::PreparedInterpolation;
    for scope in [LifecycleScope::LifecycleShellApproval, LifecycleScope::SequenceShellApproval] {
        for raw in [
            "echo {{ err.message }} {{ x }}",
            "echo {{ false ? timing : 'x' }}",
            "echo {{ x || current.os }} {{ seq.outputs[0] }}",
            "echo {{ nope(1) }}",
            "echo {{ fm.err }} {{ ctx.repo }} {{ env.HOME }}",
            "echo {{ x }} {{ x }}",
            "plain",
            "echo {{ 1 + }}",
            "echo {{ err.message }} {{ 1 + }} {{ also bad ( }}",
        ] {
            let by_text = approval_diagnostics(raw, scope);
            let by_prepared = approval_diagnostics_prepared(&PreparedInterpolation::new(raw), scope);
            match (by_text, by_prepared) {
                (Ok(text), Ok(prepared)) => {
                    let key = |d: &ValidationDiagnostic| (d.pointer.clone(), d.span.clone(), format!("{:?}", d.error));
                    assert_eq!(
                        prepared.iter().map(key).collect::<Vec<_>>(),
                        text.iter().map(key).collect::<Vec<_>>(),
                        "{scope:?}: `{raw}`"
                    );
                }
                (Err(text), Err(prepared)) => {
                    assert_eq!((prepared.span, prepared.text), (text.span, text.text), "{scope:?}: `{raw}`");
                }
                (text, prepared) => panic!("{scope:?}: `{raw}`: {text:?} vs {prepared:?}"),
            }
        }
    }
}

#[test]
fn a_malformed_occurrence_suppresses_every_approval_diagnostic() {
    use darkmatter::markdown::compose::expression::PreparedInterpolation;
    let prepared = PreparedInterpolation::new("echo {{ err.message }} {{ 1 + }}");
    let error = approval_diagnostics_prepared(&prepared, LifecycleScope::LifecycleShellApproval).unwrap_err();
    assert_eq!(error.text, "1 +");
}

#[test]
fn the_loop_global_carries_one_iteration_and_never_falls_back_to_the_document() {
    let document = Document::shadowing();
    let ambient = ambient();
    for scope in [
        LifecycleScope::Event(LifecycleSignal::Loop),
        LifecycleScope::Event(LifecycleSignal::Start),
        LifecycleScope::Event(LifecycleSignal::Finalize),
        LifecycleScope::LifecycleShellApproval,
    ] {
        let (view, entries) =
            runtime_bindings_in_loop(scope, LifecycleValues::default(), Some(&ambient));
        let session = EvaluationSession::associate(view, &document, entries).unwrap();
        let read = |text: &str| evaluate(&parse(text).unwrap(), &session).unwrap();
        assert_eq!(
            read("loop"),
            json!({
                "count": 2,
                "is_first": false,
                "is_last": true,
                "last_output": "out-1",
                "last_exit_code": 3,
            }),
            "{scope:?}: bare `loop` is the whole object"
        );
        assert_eq!(read("loop.count"), json!(2), "{scope:?}: dotted");
        assert_eq!(read("loop.is_first"), json!(false));
        assert_eq!(read("loop.is_last"), json!(true));
        assert_eq!(read("loop.last_output"), json!("out-1"));
        assert_eq!(read("loop.last_exit_code"), json!(3));
        assert_eq!(read("loop['last_exit_code']"), json!(3), "{scope:?}: static bracket");
        assert_eq!(
            read("loop.missing"),
            Value::Null,
            "{scope:?}: a missing member is `null`, never the document's `loop.missing`"
        );
        assert_eq!(read("fm.loop.missing"), json!("document missing"));
    }
}

#[test]
fn the_loop_global_outside_a_loop_is_the_typed_scope_diagnostic() {
    let document = Document::shadowing();
    let scope = LifecycleScope::Event(LifecycleSignal::Start);
    let (view, entries) = runtime_bindings(scope, LifecycleValues::default());
    let session = EvaluationSession::associate(view, &document, entries).unwrap();
    for text in ["loop.count", "loop['count']", "loop"] {
        let error = evaluate(&parse(text).unwrap(), &session)
            .expect_err("`loop` outside a loop is not the configuration block");
        assert_eq!(unavailable_root(&error), Some("loop"), "`{text}`: {error}");
        let ExpressionError::Binding(binding) = error else { unreachable!() };
        let BindingError::Unavailable(read) = *binding else { unreachable!() };
        assert_eq!(read.reason.code(), OUTSIDE_LOOP);
    }
    assert_eq!(
        evaluate(&parse("fm.loop.count").unwrap(), &session).unwrap(),
        json!("document count"),
        "`fm.loop` still reads the configuration block"
    );
}

#[test]
fn a_retired_loop_read_is_found_only_in_parsed_reads() {
    for (text, found) in [
        ("_loop_count", Some("_loop_count")),
        ("_loop_is_first && x", Some("_loop_is_first")),
        ("x ? 1 : _loop_is_last", Some("_loop_is_last")),
        ("length(_loop_last_output)", Some("_loop_last_output")),
        ("_loop_last_exit_code.code", Some("_loop_last_exit_code")),
        ("fm._loop_count", Some("_loop_count")),
        ("fm['_loop_count']", Some("_loop_count")),
        ("[1, _loop_count]", Some("_loop_count")),
        // Data, unrelated names, and dynamic keys keep ordinary semantics.
        ("'_loop_count'", None),
        ("'use _loop_count'", None),
        ("_loop_notes", None),
        ("fm._loop_notes", None),
        ("notes._loop_count", None),
        ("fm[name]", None),
        ("loop.count", None),
    ] {
        let expr = darkmatter::markdown::compose::expression::parse(text).unwrap();
        assert_eq!(
            removed_loop_read(&expr).map(|(removed, _)| removed),
            found,
            "`{text}`"
        );
    }
    assert_eq!(
        removed_loop_read_in_text("pass {{ _loop_count }} of {{ total }}"),
        Some(("_loop_count", "count"))
    );
    assert_eq!(removed_loop_read_in_text("plain _loop_count text"), None);
    assert_eq!(removed_loop_read_in_text("{{ '_loop_count' }}"), None);
}

/// The retired-name check visits every read position, reports the first
/// read in source order, and reads only a static first member of `fm`.
#[test]
fn a_retired_loop_read_is_found_in_every_read_position() {
    for (text, found) in [
        ("fm[_loop_count]", Some("_loop_count")),
        ("x[_loop_is_first]", Some("_loop_is_first")),
        ("f(g(_loop_count))", Some("_loop_count")),
        ("{a: _loop_last_output}", Some("_loop_last_output")),
        ("x ? _loop_count : 1", Some("_loop_count")),
        ("_loop_is_last || _loop_count", Some("_loop_is_last")),
        ("-_loop_count + !_loop_is_first", Some("_loop_count")),
        ("fm._loop_count.x", Some("_loop_count")),
        ("fm['_loop_count'].x", Some("_loop_count")),
        // Parentheses do not hide an explicit frontmatter read.
        ("(fm)['_loop_count']", Some("_loop_count")),
        ("(fm)._loop_is_last", Some("_loop_is_last")),
        ("fm.cfg['_loop_count']", None),
        ("fm['cfg']['_loop_count']", None),
        ("fm[0]", None),
        ("f(fm)['_loop_count']", None),
    ] {
        let expr = darkmatter::markdown::compose::expression::parse(text).unwrap();
        assert_eq!(
            removed_loop_read(&expr).map(|(removed, _)| removed),
            found,
            "`{text}`"
        );
    }
}

#[test]
fn sequence_roots_shadow_completely_and_restore_without_merging() {
    let document = Document(Map::from_iter([("seq".into(), json!({"name": "document", "leak": true}))]));
    let outer = SequenceBinding::container("invocation", vec![json!("outer")]).to_value();
    let inner = SequenceBinding::container("invocation", vec![]).to_value();
    for (root, expected) in [(&outer, json!(["outer"])), (&inner, json!([])), (&outer, json!(["outer"]))] {
        let (view, entries) = runtime_bindings(LifecycleScope::Event(LifecycleSignal::Finalize),
            LifecycleValues { seq: Some(root), ..LifecycleValues::default() });
        let session = EvaluationSession::associate(view, &document, entries).unwrap();
        for (expr, value) in [("seq.outputs", expected), ("seq.run_id", json!("invocation")),
            ("seq.index", Value::Null), ("seq.leak", Value::Null), ("fm.seq.name", json!("document"))] {
            assert_eq!(evaluate(&parse(expr).unwrap(), &session).unwrap(), value, "{expr}");
        }
    }
}

#[test]
fn standalone_sequence_has_only_outputs_and_cancelled_has_an_error_binding() {
    let document = Document::shadowing();
    let (view, entries) = runtime_bindings(LifecycleScope::Event(LifecycleSignal::Cancelled), LifecycleValues::default());
    let session = EvaluationSession::associate(view, &document, entries).unwrap();
    for (expr, wanted) in [("seq", json!({"outputs": []})), ("seq.outputs", json!([])),
        ("seq.name", Value::Null), ("seq.run_id", Value::Null), ("err", Value::Null)] {
        assert_eq!(evaluate(&parse(expr).unwrap(), &session).unwrap(), wanted);
    }
}

#[test]
fn group_results_obey_event_timing_and_declaration_order() {
    let binding = GroupBinding {
        variables: Map::from_iter([("label".into(), json!("inner"))]),
        legs: [
            ("z", LegOutcome::Succeeded, json!("done"), Value::Null),
            ("a", LegOutcome::Failed, json!("partial"), json!({"kind": "shell"})),
            ("c", LegOutcome::Cancelled, Value::Null, json!({"kind": "sibling"})),
            ("skip", LegOutcome::Skipped, Value::Null, Value::Null),
            ("b", LegOutcome::Succeeded, json!("last"), Value::Null),
        ].into_iter().map(|(name, outcome, output, err)| GroupLegResult { name: name.into(), outcome, output, err }).collect(),
    };
    assert_eq!(binding.leg_value(), binding.variables);
    for event in LifecycleSignal::ALL {
        let group = binding.event_value(event);
        let document = Document::shadowing();
        let (view, entries) = runtime_bindings(LifecycleScope::Event(event),
            LifecycleValues { group: Some(&group), ..LifecycleValues::default() });
        let session = EvaluationSession::associate(view, &document, entries).unwrap();
        let read = |expr: &str| evaluate(&parse(expr).unwrap(), &session).unwrap();
        let terminal = matches!(event, LifecycleSignal::Success | LifecycleSignal::Failure
            | LifecycleSignal::Cancelled | LifecycleSignal::Finalize | LifecycleSignal::Loop);
        assert_eq!(read("group.label"), json!("inner"));
        assert_eq!(read("group.succeeded"), if terminal { json!(["z", "b"]) } else { json!([]) });
        assert_eq!(read("group.failed"), if terminal { json!(["a"]) } else { json!([]) });
        assert_eq!(read("group.cancelled"), if terminal { json!(["c"]) } else { json!([]) });
        if terminal {
            assert_eq!(read("group.legs.a.output"), json!("partial"));
            assert_eq!(read("group.legs.c.err.kind"), json!("sibling"));
            assert_eq!(read("group.legs.skip.outcome"), json!("skipped"));
        } else { assert_eq!(read("group.legs"), json!({})); }
    }
}
