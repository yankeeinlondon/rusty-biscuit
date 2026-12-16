//! A required property with a resolved `default(...)` is answered by the
//! default, never by interactive collection, at a prompt's launch phase and
//! under a container's full contract alike. A refused default blocks as a
//! schema error; an optional default, and a default for a written `null`, are
//! inserted too.

use super::*;
use crate::composition::TriggerFindings;
use std::fs;
use tempfile::TempDir;

fn make_source(dir: &TempDir, document: &str) -> ResolvedCompositionSource {
    let file = dir.path().join("test.md");
    fs::write(&file, document).unwrap();
    crate::composition::resolve_fixture_source(file.to_str().unwrap()).unwrap()
}

fn pre_validate(source: &ResolvedCompositionSource, mode: SchemaUse) -> Result<PreValidatedSchema, CompositionError> {
    pre_validate_schema_for_mode(source, None, None, &crate::test_support::context(), mode, &TriggerFindings::default(), None)
}

fn status(source: &ResolvedCompositionSource, mode: SchemaUse) -> SchemaStatusReport {
    build_schema_status_report_for_mode(source, None, None, &crate::test_support::context(), mode, &TriggerFindings::default(), None)
        .unwrap()
        .expect("the document declares a schema")
}

fn state(report: &SchemaStatusReport, name: &str) -> PropertyState {
    report
        .required
        .iter()
        .chain(&report.optional)
        .find(|property| property.name == name)
        .unwrap_or_else(|| panic!("{name} is in the report"))
        .state
}

#[track_caller]
fn missing_names(err: CompositionError) -> Vec<String> {
    match err {
        CompositionError::MissingProperties { missing, .. } => missing.into_iter().map(|p| p.name).collect(),
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[track_caller]
fn assert_refused_default(err: CompositionError, property: &str) {
    match err {
        CompositionError::SchemaValidation { message, problems, .. } => {
            assert_eq!(problems, [format!("/{property}")], "{message}");
            assert!(
                message.contains(&format!("/properties/{property}/default")),
                "the error names the schema default: {message}"
            );
        }
        other => panic!("a refused default blocks as a schema error, got {other:?}"),
    }
}

const DEFAULTED: &str = "---\n$schema:\n  n: number(required; default(3))\n---\nbody\n";

#[test]
fn stored_launch_checks_keep_defaults_beside_unrelated_validation_problems() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  interactive: boolean(default(true))\n  n: number(min(5))\nn: 3\n---\n{{ 2 / 0 }}\n");
    let options = PrepareOptions::new(crate::test_support::context());
    let controls = authored_launch_controls(&source, &options, SchemaUse::Prompt, &["interactive"], |_| true).unwrap();

    assert!(!controls.defaults_unavailable);
    let [applied] = controls.defaults.as_slice() else { panic!("expected one interactive default") };
    assert_eq!(applied.path.segments(), ["interactive"]);
    assert_eq!(applied.value, serde_json::Value::Bool(true));
}

#[test]
fn an_aborted_default_pass_does_not_prove_other_defaults_are_absent() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  n: number(required; min(5); default(3))\n  interactive: boolean(default(true))\n---\n{{ 2 / 0 }}\n");
    let options = PrepareOptions::new(crate::test_support::context());
    let controls = authored_launch_controls(&source, &options, SchemaUse::Prompt, &["interactive"], |_| true).unwrap();

    assert!(controls.defaults_unavailable);
    assert!(controls.defaults.is_empty());
}

#[test]
fn an_absent_required_default_is_never_collected_in_direct_compose() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, DEFAULTED);

    pre_validate(&source, SchemaUse::Prompt).expect("the default answers `n`");
    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();

    assert_eq!(prepared.effective_frontmatter["n"], serde_json::json!(3), "composition inserts the default");
    assert_eq!(state(&status(&source, SchemaUse::Prompt), "n"), PropertyState::Defaulted);
}

#[test]
fn an_absent_required_property_without_a_default_is_still_collected() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  n: number(required; default(3))\n  r: number(required; eager)\n---\nbody\n",
    );

    let err = pre_validate(&source, SchemaUse::Prompt).unwrap_err();

    assert_eq!(missing_names(err), ["r"]);
    let report = status(&source, SchemaUse::Prompt);
    assert_eq!(state(&report, "r"), PropertyState::Missing);
    assert_eq!(state(&report, "n"), PropertyState::Defaulted);
}

#[test]
fn an_optional_default_is_inserted_without_collection() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  n: number(default(3))\n---\nbody\n");

    pre_validate(&source, SchemaUse::Prompt).expect("an optional property is never collected");
    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();

    assert_eq!(prepared.effective_frontmatter["n"], serde_json::json!(3), "composition inserts the default");
    assert_eq!(state(&status(&source, SchemaUse::Prompt), "n"), PropertyState::Defaulted);
}

#[test]
fn an_explicit_null_takes_the_default() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  n: number(required; default(3))\nn: null\n---\nbody\n");

    pre_validate(&source, SchemaUse::Prompt).expect("the default replaces the written null");
    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();

    assert_eq!(prepared.effective_frontmatter["n"], serde_json::json!(3));
    assert_eq!(state(&status(&source, SchemaUse::Prompt), "n"), PropertyState::Defaulted);
}

/// A container judges a written `null` by its type; a prompt reads the
/// document's own `null` as a launch placeholder for a later value.
#[test]
fn an_explicit_null_without_a_default_is_judged_by_type() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  n: number(required)\nn: null\n---\nbody\n");

    let err = pre_validate(&source, SchemaUse::Container).unwrap_err();

    assert!(
        matches!(&err, CompositionError::SchemaValidation { problems, message, .. }
            if problems == &["/n"] && message.contains("null is not of type")),
        "the written null meets `required` and fails the type: {err:?}"
    );
    assert_eq!(state(&status(&source, SchemaUse::Container), "n"), PropertyState::Invalid);

    pre_validate(&source, SchemaUse::Prompt).expect("a prompt's placeholder waits for completion");
    assert_eq!(state(&status(&source, SchemaUse::Prompt), "n"), PropertyState::Deferred);
}

#[test]
fn a_refused_default_blocks_instead_of_prompting() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  n: number(required; min(5); default(3))\n---\nbody\n");

    assert_refused_default(pre_validate(&source, SchemaUse::Prompt).unwrap_err(), "n");
    assert_refused_default(
        prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err(),
        "n",
    );
    assert_eq!(state(&status(&source, SchemaUse::Prompt), "n"), PropertyState::Invalid);
}

#[test]
fn a_nested_default_under_an_absent_parent_leaves_the_parent_to_collect() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  parent: \"{ child: number(required; default(1)) }(required; eager)\"\n---\nbody\n",
    );

    let err = pre_validate(&source, SchemaUse::Prompt).unwrap_err();

    assert_eq!(missing_names(err), ["parent"]);
}

mod launch {
    use super::*;

    const PROMPT: &str = "  prompt: string(required; eager)\n";

    #[test]
    fn a_required_default_is_defaulted_rather_than_deferred() {
        let dir = TempDir::new().unwrap();
        let source = make_source(
            &dir,
            &format!(
                "---\n$schema:\n{PROMPT}  n: number(required; default(3))\n  e: number(required; eager; default(4))\n  later: string(required)\nprompt: hi\n---\nbody\n"
            ),
        );

        pre_validate(&source, SchemaUse::Prompt).expect("defaults answer `n` and `e`");
        let report = status(&source, SchemaUse::Prompt);
        assert_eq!(state(&report, "n"), PropertyState::Defaulted, "a non-eager default composition fills");
        assert_eq!(state(&report, "e"), PropertyState::Defaulted, "an eager default");
        assert_eq!(state(&report, "later"), PropertyState::Deferred, "control: no default, left for the agent");

        let prepared = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
        assert_eq!(prepared.effective_frontmatter["n"], serde_json::json!(3));
        assert_eq!(prepared.effective_frontmatter["e"], serde_json::json!(4));
    }

    #[test]
    fn an_eager_required_property_without_a_default_is_still_collected() {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &format!("---\n$schema:\n{PROMPT}  n: number(required; default(3))\n---\nbody\n"));

        let err = pre_validate(&source, SchemaUse::Prompt).unwrap_err();

        assert_eq!(missing_names(err), ["prompt"]);
    }

    #[test]
    fn a_refused_default_of_a_non_eager_property_blocks_at_launch() {
        // The launch projection does not require `n`, but default
        // preparation ignores `required`, so the launch verdict refuses the
        // default once.
        let dir = TempDir::new().unwrap();
        let source = make_source(
            &dir,
            &format!("---\n$schema:\n{PROMPT}  n: number(required; min(5); default(3))\nprompt: hi\n---\nbody\n"),
        );

        assert_refused_default(pre_validate(&source, SchemaUse::Prompt).unwrap_err(), "n");
        assert_refused_default(
            prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err(),
            "n",
        );
        assert_eq!(state(&status(&source, SchemaUse::Prompt), "n"), PropertyState::Invalid);
    }

    /// At launch a non-eager required property may still be missing, but a
    /// value that was supplied is judged by its declared type: a caller's
    /// `null` meets `required` and fails `number`, and so does written text.
    /// The document's own `null` is a placeholder, deferred like an absence.
    #[test]
    fn a_supplied_null_or_wrong_type_is_judged_by_type_at_launch() {
        let judge = |written: &str, overrides: Option<serde_json::Value>| {
            let dir = TempDir::new().unwrap();
            let source = make_source(
                &dir,
                &format!("---\n$schema:\n{PROMPT}  count: number(required)\nprompt: hi\ncount: {written}\n---\nbody\n"),
            );
            let context = crate::test_support::context();
            let verdict = pre_validate_schema_for_mode(
                &source, overrides.as_ref(), None, &context, SchemaUse::Prompt, &TriggerFindings::default(), None,
            );
            let report = build_schema_status_report_for_mode(
                &source, overrides.as_ref(), None, &context, SchemaUse::Prompt, &TriggerFindings::default(), None,
            )
            .unwrap()
            .expect("the document declares a schema");
            (verdict.map(|_| ()), state(&report, "count"))
        };
        for (written, overrides) in [("abc", None), ("null", Some(serde_json::json!({ "count": null })))] {
            let (verdict, state) = judge(written, overrides);
            assert!(
                matches!(&verdict, Err(CompositionError::SchemaValidation { problems, .. }) if problems == &["/count"]),
                "count: {written}: {verdict:?}"
            );
            assert_eq!(state, PropertyState::Invalid, "count: {written}");
        }
        let (verdict, state) = judge("null", None);
        assert!(verdict.is_ok(), "{verdict:?}");
        assert_eq!(state, PropertyState::Deferred);
    }

    /// The same missing value is deferred at a prompt's launch and is a
    /// missing property when the whole contract applies, as for a container.
    #[test]
    fn a_missing_non_eager_required_value_is_deferred_at_launch_and_missing_when_composed() {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &format!("---\n$schema:\n{PROMPT}  count: number(required)\nprompt: hi\n---\nbody\n"));

        pre_validate(&source, SchemaUse::Prompt).expect("left for the agent at launch");
        assert_eq!(state(&status(&source, SchemaUse::Prompt), "count"), PropertyState::Deferred);

        let err = pre_validate(&source, SchemaUse::Container).unwrap_err();
        assert_eq!(missing_names(err), ["count"]);
    }
}

/// R3-F1.15/.16: an imported eager default, a plain leaf or one arm of a
/// union, is judged as the file it selects beside the type file that
/// declares it, the only folder holding it: launch pre-validation passes,
/// the status report does not call it invalid, and the launch-control
/// verdict keeps it as a default no problem holds.
#[test]
fn an_imported_file_default_is_judged_from_its_declaring_file() {
    for spec in ["file(eager; default(./note.md))", "\"file(eager; default(./note.md)) | literal(none)\""] {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("types")).unwrap();
        fs::write(
            dir.path().join("types/types.yaml"),
            format!("kind: schema\ntypes:\n  Paths:\n    spec: {spec}\n    label: string\n"),
        )
        .unwrap();
        fs::write(dir.path().join("types/note.md"), "the declaration's note\n").unwrap();
        let source = make_source(&dir, "---\n$schema:\n  paths: Paths@./types/types.yaml\npaths:\n  label: the note\n---\nbody\n");

        for mode in [SchemaUse::Prompt, SchemaUse::Container] {
            let validated = pre_validate(&source, mode).unwrap_or_else(|err| panic!("{spec} {mode:?}: {err:?}"));
            assert!(validated.dropped_optionals.is_empty(), "{spec} {mode:?}");
            assert_ne!(state(&status(&source, mode), "paths"), PropertyState::Invalid, "{spec} {mode:?}");
            let options = PrepareOptions::new(crate::test_support::context());
            let controls = authored_launch_controls(&source, &options, mode, &["paths"], |_| true).unwrap();
            assert!(controls.refusals.is_empty(), "{spec} {mode:?}");
            assert!(
                controls.defaults.iter().any(|applied| applied.path.segments() == ["paths", "spec"]),
                "{spec} {mode:?}: {:?}",
                controls.defaults
            );
        }
    }
}

/// R4-F1.17–.19: an imported eager default that selects nothing beside its
/// declaring type file is not judged valid because a `note.md` sits beside
/// the document: pre-validation does not accept it, the status report calls
/// it invalid, and the launch-control verdict keeps no valid default.
#[test]
fn an_imported_file_default_missing_beside_its_declaring_file_is_not_accepted() {
    for spec in ["file(eager; default(./note.md))", "\"file(eager; default(./note.md)) | literal(none)\""] {
        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join("types")).unwrap();
        fs::write(
            dir.path().join("types/types.yaml"),
            format!("kind: schema\ntypes:\n  Paths:\n    spec: {spec}\n    label: string\n"),
        )
        .unwrap();
        fs::write(dir.path().join("note.md"), "the receiver's note\n").unwrap();
        let source = make_source(&dir, "---\n$schema:\n  paths: Paths@./types/types.yaml\npaths:\n  label: the note\n---\nbody\n");

        for mode in [SchemaUse::Prompt, SchemaUse::Container] {
            // `paths` is optional, so pre-validation drops it, as it drops
            // the same default when no note exists anywhere.
            match pre_validate(&source, mode) {
                Ok(validated) => assert!(
                    validated.dropped_optionals.iter().any(|dropped| dropped.property == "paths"
                        && dropped.pointer.as_deref() == Some("/paths/spec")),
                    "{spec} {mode:?}: {:?}",
                    validated.dropped_optionals
                ),
                Err(err) => panic!("{spec} {mode:?}: an optional is dropped, not refused: {err:?}"),
            }
            assert_eq!(state(&status(&source, mode), "paths"), PropertyState::Invalid, "{spec} {mode:?}");
            let options = PrepareOptions::new(crate::test_support::context());
            let controls = authored_launch_controls(&source, &options, mode, &["paths"], |_| true).unwrap();
            assert!(
                !controls.defaults.iter().any(|applied| applied.path.segments() == ["paths", "spec"]),
                "{spec} {mode:?}: {:?}",
                controls.defaults
            );
        }
    }
}

/// R4-F2.10–.12: a text arm an object-union discriminator selects takes its
/// imported default as the string `./note.md`, though the declaring folder
/// holds `note.md` and the unselected arm types the same position an eager
/// file: pre-validation keeps it, the status report does not call it
/// invalid, and the launch-control verdict keeps it as a default.
#[test]
fn an_imported_text_default_under_a_selected_text_arm_stays_a_string() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("types")).unwrap();
    fs::write(
        dir.path().join("types/types.yaml"),
        "kind: schema\ntypes:\n  Tagged:\n    kind: literal(text)\n    spec: string(max(12); default(./note.md))\n",
    )
    .unwrap();
    fs::write(dir.path().join("types/note.md"), "the declaration's note\n").unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  paths: \"{ kind: literal(file), spec: file(eager) } | Tagged@./types/types.yaml\"\npaths:\n  kind: text\n---\nbody\n",
    );

    for mode in [SchemaUse::Prompt, SchemaUse::Container] {
        let validated = pre_validate(&source, mode).unwrap_or_else(|err| panic!("{mode:?}: {err:?}"));
        assert!(validated.dropped_optionals.is_empty(), "{mode:?}");
        assert_ne!(state(&status(&source, mode), "paths"), PropertyState::Invalid, "{mode:?}");
        let options = PrepareOptions::new(crate::test_support::context());
        let controls = authored_launch_controls(&source, &options, mode, &["paths"], |_| true).unwrap();
        assert!(controls.refusals.is_empty(), "{mode:?}: {:?}", controls.refusals);
        assert!(
            controls.defaults.iter().any(|applied| applied.path.segments() == ["paths", "spec"]
                && applied.value == serde_json::json!("./note.md")),
            "{mode:?}: {:?}",
            controls.defaults
        );
    }
}

/// A union of two types of one name, each beside its own `note.md`
/// default; the document selects the second. `present` names the folders
/// whose note exists.
fn tagged_union_source(dir: &TempDir, present: &[&str]) -> ResolvedCompositionSource {
    for folder in ["first", "second"] {
        fs::create_dir_all(dir.path().join(folder)).unwrap();
        fs::write(
            dir.path().join(folder).join("types.yaml"),
            format!("kind: schema\ntypes:\n  Tagged:\n    kind: literal({folder})\n    spec: file(eager; default(./note.md))\n"),
        )
        .unwrap();
        if present.contains(&folder) {
            fs::write(dir.path().join(folder).join("note.md"), format!("the {folder} note\n")).unwrap();
        }
    }
    make_source(
        dir,
        "---\n$schema:\n  paths: \"Tagged@./first/types.yaml | Tagged@./second/types.yaml\"\npaths:\n  kind: second\n---\nbody\n",
    )
}

/// R5-F1.18–.20: with only the selected (second) arm's note present, the
/// `spec` default is judged beside the second declaration: pre-validation
/// keeps it, the status report does not call it invalid, and the
/// launch-control verdict keeps it as a default.
#[test]
fn a_union_default_is_judged_beside_the_matched_arm() {
    let dir = TempDir::new().unwrap();
    let source = tagged_union_source(&dir, &["second"]);

    for mode in [SchemaUse::Prompt, SchemaUse::Container] {
        let validated = pre_validate(&source, mode).unwrap_or_else(|err| panic!("{mode:?}: {err:?}"));
        assert!(validated.dropped_optionals.is_empty(), "{mode:?}: {:?}", validated.dropped_optionals);
        let state = state(&status(&source, mode), "paths");
        assert!(matches!(state, PropertyState::Valid | PropertyState::Defaulted), "{mode:?}: {state:?}");
        let options = PrepareOptions::new(crate::test_support::context());
        let controls = authored_launch_controls(&source, &options, mode, &["paths"], |_| true).unwrap();
        assert!(controls.refusals.is_empty(), "{mode:?}: {:?}", controls.refusals);
        assert!(
            controls.defaults.iter().any(|applied| applied.path.segments() == ["paths", "spec"]),
            "{mode:?}: {:?}",
            controls.defaults
        );
    }
}

/// R5-F1.18 control: with only the unselected (first) arm's note present,
/// the selected default selects nothing; pre-validation drops the optional
/// `paths` and attributes the miss to the second declaration's folder.
#[test]
fn a_union_default_missing_beside_the_matched_arm_is_dropped_and_names_it() {
    let dir = TempDir::new().unwrap();
    let source = tagged_union_source(&dir, &["first"]);

    for mode in [SchemaUse::Prompt, SchemaUse::Container] {
        let validated = pre_validate(&source, mode).unwrap_or_else(|err| panic!("{mode:?}: {err:?}"));
        let dropped = validated
            .dropped_optionals
            .iter()
            .find(|dropped| dropped.property == "paths" && dropped.pointer.as_deref() == Some("/paths/spec"))
            .unwrap_or_else(|| panic!("{mode:?}: {:?}", validated.dropped_optionals));
        match &dropped.file_reference {
            Some(simplified_schema::FileReferenceDiagnostic::NoMatch { resolved_from: Some(from), .. }) => {
                assert!(from.ends_with("second"), "{mode:?}: resolved from {}", from.display());
            }
            other => panic!("{mode:?}: expected a no-match beside the second declaration, got {other:?}"),
        }
        assert_eq!(state(&status(&source, mode), "paths"), PropertyState::Invalid, "{mode:?}");
    }
}

/// R6-F1.26/.27: a default two alternatives declare one object below `kind`,
/// each beside its own `note.md`, is accepted beside the selected
/// alternative, and the launch-control default record pairs that
/// alternative's schema location with its type file, in prompt and
/// container modes.
#[test]
fn a_nested_union_default_record_names_the_selected_alternative() {
    for (kind, definition) in [("first", "Nested"), ("second", "Nested-2")] {
        let dir = TempDir::new().unwrap();
        for folder in ["first", "second"] {
            fs::create_dir_all(dir.path().join(folder)).unwrap();
            fs::write(
                dir.path().join(folder).join("types.yaml"),
                format!(
                    "kind: schema\ntypes:\n  Nested:\n    kind: literal({folder})\n    options:\n      spec: file(eager; default(./note.md))\n"
                ),
            )
            .unwrap();
        }
        fs::write(dir.path().join(kind).join("note.md"), "the selected note\n").unwrap();
        let source = make_source(
            &dir,
            &format!(
                "---\n$schema:\n  paths: \"Nested@./first/types.yaml | Nested@./second/types.yaml\"\npaths:\n  kind: {kind}\n  options: {{}}\n---\nbody\n"
            ),
        );
        let declaring = biscuit_file::canonicalize_simplified(&dir.path().join(kind).join("types.yaml")).unwrap();

        for mode in [SchemaUse::Prompt, SchemaUse::Container] {
            let validated = pre_validate(&source, mode).unwrap_or_else(|err| panic!("{kind}, {mode:?}: {err:?}"));
            assert!(validated.dropped_optionals.is_empty(), "{kind}, {mode:?}: {:?}", validated.dropped_optionals);
            let options = PrepareOptions::new(crate::test_support::context());
            let controls = authored_launch_controls(&source, &options, mode, &["paths"], |_| true).unwrap();
            assert!(controls.refusals.is_empty(), "{kind}, {mode:?}: {:?}", controls.refusals);
            let default = controls
                .defaults
                .iter()
                .find(|applied| applied.path.segments() == ["paths", "options", "spec"])
                .unwrap_or_else(|| panic!("{kind}, {mode:?}: {:?}", controls.defaults));
            let origin = default.origin.as_ref().and_then(|origin| origin.source.clone());
            assert_eq!(origin, Some(simplified_schema::SchemaSourceId::File(declaring.clone())), "{kind}, {mode:?}: {default:?}");
            assert_eq!(
                default.pointer,
                format!("/$defs/{definition}/properties/options/anyOf/1/properties/spec/default"),
                "{kind}, {mode:?}"
            );
        }
    }
}
