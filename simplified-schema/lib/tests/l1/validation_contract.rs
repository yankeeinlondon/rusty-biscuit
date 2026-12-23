//! The strict/soft validation contract of [`Prepared`]: strict accepts only a
//! value that already matches; soft applies the conversion engine's existing
//! rules first. Both borrow the input on an unconverted success, own the
//! value only after a conversion, never change the input, and fail with a
//! typed [`ValidationFailure`] that keeps every structured problem and no
//! value.
//!
//! The four R6 rows match what Darkmatter's exact (`validate_raw`) and
//! coercing (`validate`, `coerce_frontmatter_with_pending`) operations
//! produce for the same cells, pinned before the extraction in Darkmatter's
//! `schema_extraction_characterization::r6_table`.

use std::borrow::Cow;
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use serde_json::{Value, json};
use simplified_schema::coerce::coerce_frontmatter;
use simplified_schema::validation::ScalarRejection;
use simplified_schema::{
    Prepared, SchemaAdvisory, ValidationEvidence, ValidationFailure, ValidationProblemCode, ValidationSuccess, parse_yaml_schema,
    to_json_schema,
};

/// `schema` (SimplifiedSchema YAML, the body of a `$schema:` key) lowered
/// and prepared, with file values resolving from `dir`.
fn prepared_in(dir: &std::path::Path, schema: &str) -> Prepared {
    let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(schema).expect("schema YAML");
    let json_schema = to_json_schema(&parse_yaml_schema(&yaml).expect("schema parses")).expect("schema lowers");
    Prepared::new(Arc::new(json_schema), None, FileResolutionContext::new(dir)).expect("schema compiles")
}

/// [`prepared_in`] for a schema that judges no file value.
fn prepared(schema: &str) -> Prepared {
    prepared_in(&std::env::temp_dir(), schema)
}

#[test]
fn validation_retains_the_declared_minimum_array_length() {
    for minimum in [1, 2] {
        let schema = prepared(&format!("items: 'unknown[](required; min({minimum}))'"));
        let problems = invalid(schema.validate_strict(&json!({ "items": [] })));
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].instance_path.as_pointer_string(), "/items");
        assert_eq!(problems[0].evidence, Some(ValidationEvidence::MinimumItems(minimum)));
        assert!(schema.validate_strict(&json!({ "items": [1, 2] })).is_ok());
    }
}

#[test]
fn validation_retains_exact_bounds_and_patterns() {
    for (declaration, value, evidence) in [
        ("number(required; min(1))", json!(0), ValidationEvidence::MinimumNumber(json!(1))),
        ("number(required; min(2))", json!(0), ValidationEvidence::MinimumNumber(json!(2))),
        ("string(required; not-empty)", json!(""), ValidationEvidence::Pattern(r"\S".into())),
    ] {
        let schema = prepared(&format!("value: '{declaration}'"));
        let problems = invalid(schema.validate_strict(&json!({ "value": value })));
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].instance_path.as_pointer_string(), "/value");
        assert_eq!(problems[0].evidence, Some(evidence));
    }
}

#[test]
fn validation_retains_a_missing_union_key_only_when_that_key_explains_the_failure() {
    for (second, expected) in [
        (json!({ "type": "string" }), Some(ValidationEvidence::UnionMissingRequired("tasks".into()))),
        (json!({ "type": "object", "required": ["another"] }), None),
    ] {
        let schema = Prepared::new(
            Arc::new(json!({ "type": "object", "properties": {
                "group": { "anyOf": [{ "type": "object", "required": ["tasks"] }, second] }
            } })),
            None,
            FileResolutionContext::new(std::env::temp_dir()),
        ).unwrap();
        let problems = invalid(schema.validate_strict(&json!({ "group": {} })));
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].instance_path.as_pointer_string(), "/group");
        assert_eq!(problems[0].evidence, expected);
        assert!(schema.validate_strict(&json!({ "group": { "tasks": [] } })).is_ok());
    }
}

#[test]
fn validation_distinguishes_a_union_type_mismatch_from_a_value_constraint() {
    let schema = Prepared::new(
        Arc::new(json!({ "type": "object", "properties": {
            "value": { "anyOf": [{ "type": "number", "minimum": 5 }, { "type": "string" }] }
        } })),
        None,
        FileResolutionContext::new(std::env::temp_dir()),
    ).unwrap();
    let wrong_type = invalid(schema.validate_strict(&json!({ "value": [] })));
    let wrong_value = invalid(schema.validate_strict(&json!({ "value": 4 })));
    assert_eq!(wrong_type.len(), 1);
    assert_eq!(wrong_type[0].evidence, Some(ValidationEvidence::UnionScalarRejections(vec![
        vec![ScalarRejection::Type("number")], vec![ScalarRejection::Type("string")],
    ])));
    assert_eq!(wrong_value.len(), 1);
    assert_eq!(wrong_value[0].evidence, Some(ValidationEvidence::UnionScalarRejections(vec![
        vec![ScalarRejection::MinimumNumber(json!(5))], vec![ScalarRejection::Type("string")],
    ])));
    assert!(schema.validate_strict(&json!({ "value": 5 })).is_ok());
}

#[test]
fn scalar_union_preserves_the_pattern_and_leaves_other_constraint_kinds_opaque() {
    let schema = Prepared::new(
        Arc::new(json!({ "type": "object", "properties": {
            "value": { "anyOf": [{ "type": "integer", "minimum": 1 }, { "type": "string", "pattern": "^accepted" }] },
            "other": { "anyOf": [{ "type": "integer", "maximum": 1 }, { "type": "string" }] }
        } })),
        None,
        FileResolutionContext::new(std::env::temp_dir()),
    ).unwrap();
    let input = json!({ "value": "rejected", "other": 2 });
    let problems = invalid(schema.validate_strict(&input));
    assert_eq!(problems.len(), 2);
    assert_eq!(problems.iter().find(|problem| problem.path == "/value").unwrap().evidence,
        Some(ValidationEvidence::UnionScalarRejections(vec![
            vec![ScalarRejection::Type("integer")], vec![ScalarRejection::Pattern("^accepted".into())],
        ])));
    assert_eq!(problems.iter().find(|problem| problem.path == "/other").unwrap().evidence, None);
    assert!(schema.validate_strict(&json!({ "value": "accepted", "other": 1 })).is_ok());
}

/// `null` under a type that admits none is told apart by its evidence; any
/// other wrong type carries none, and both keep the type-mismatch code.
#[test]
fn a_null_under_a_type_that_admits_none_is_typed_and_another_wrong_type_is_not() {
    let schema = Prepared::new(
        Arc::new(json!({ "type": "object", "properties": {
            "name": { "type": "string" }, "count": { "type": "number" }, "note": { "type": ["string", "null"] }
        } })),
        None,
        FileResolutionContext::new(std::env::temp_dir()),
    ).unwrap();
    let problems = invalid(schema.validate_strict(&json!({ "name": null, "count": "nope", "note": null })));
    let at = |path: &str| problems.iter().find(|problem| problem.path == path).unwrap_or_else(|| panic!("{path}: {problems:#?}"));
    assert_eq!(problems.len(), 2, "{problems:#?}");
    assert_eq!((at("/name").code, &at("/name").evidence), (ValidationProblemCode::TypeMismatch, &Some(ValidationEvidence::NullValue)));
    assert_eq!((at("/count").code, &at("/count").evidence), (ValidationProblemCode::TypeMismatch, &None));
}

#[track_caller]
fn borrowed<'a>(result: &'a Result<ValidationSuccess<'_>, ValidationFailure>, input: &Value) -> &'a Value {
    match result {
        Ok(ValidationSuccess { value: Cow::Borrowed(value), .. }) => {
            assert!(std::ptr::eq(*value, input), "the accepted value is the caller's own input");
            value
        }
        other => panic!("expected the input accepted as written, got {other:?}"),
    }
}

#[track_caller]
fn owned(result: Result<ValidationSuccess<'_>, ValidationFailure>) -> Value {
    match result {
        Ok(success @ ValidationSuccess { value: Cow::Owned(_), .. }) => {
            assert!(success.is_modified());
            assert!(success.defaults.is_empty(), "a conversion, not an inserted default");
            success.value.into_owned()
        }
        other => panic!("expected an owned converted value, got {other:?}"),
    }
}

#[track_caller]
fn invalid(result: Result<ValidationSuccess<'_>, ValidationFailure>) -> Vec<simplified_schema::ValidationProblem> {
    match result {
        Err(ValidationFailure::InvalidData { problems }) => {
            assert!(!problems.is_empty(), "a failure keeps its problems");
            problems
        }
        other => panic!("expected invalid data, got {other:?}"),
    }
}

fn paths(problems: &[simplified_schema::ValidationProblem]) -> Vec<&str> {
    problems.iter().map(|problem| problem.path.as_str()).collect()
}

/// The spec's R6 table, one test per row, through both methods.
mod r6_table {
    use super::*;

    #[test]
    fn number_with_number_4_is_borrowed_by_both() {
        let schema = prepared("v: number\n");
        let input = json!({ "v": 4 });
        assert_eq!(borrowed(&schema.validate_strict(&input), &input), &json!({ "v": 4 }));
        assert_eq!(borrowed(&schema.validate_soft(&input), &input), &json!({ "v": 4 }));
    }

    #[test]
    fn number_with_string_4_is_rejected_strictly_and_owned_as_4_softly() {
        let schema = prepared("v: number\n");
        let input = json!({ "v": "4" });
        let problems = invalid(schema.validate_strict(&input));
        assert_eq!(paths(&problems), ["/v"]);
        assert_eq!(problems[0].code, ValidationProblemCode::TypeMismatch);
        assert_eq!(owned(schema.validate_soft(&input)), json!({ "v": 4 }));
        assert_eq!(input, json!({ "v": "4" }), "conversion left the input as written");
        // Parity with the existing coercing operation's effective value.
        let coerced = coerce_frontmatter(schema.json_schema(), &input);
        assert!(coerced.changed);
        assert_eq!(coerced.value, json!({ "v": 4 }));
    }

    #[test]
    fn integer_with_string_2_5_is_rejected_by_both_and_never_repaired() {
        let schema = prepared("v: number(integer)\n");
        let input = json!({ "v": "2.5" });
        assert_eq!(paths(&invalid(schema.validate_strict(&input))), ["/v"]);
        assert_eq!(paths(&invalid(schema.validate_soft(&input))), ["/v"]);
        assert_eq!(input, json!({ "v": "2.5" }));
        assert!(!coerce_frontmatter(schema.json_schema(), &input).changed, "the coercing operation keeps it too");
    }

    #[test]
    fn string_or_number_with_string_4_is_borrowed_as_the_string_by_both() {
        let schema = prepared("v: string | number\n");
        let input = json!({ "v": "4" });
        assert_eq!(borrowed(&schema.validate_strict(&input), &input), &json!({ "v": "4" }));
        assert_eq!(borrowed(&schema.validate_soft(&input), &input), &json!({ "v": "4" }));
    }
}

/// Conversion follows the existing engine's rules below the top level and
/// across unions, and never repairs a constraint.
mod conversion_rules {
    use super::*;

    #[test]
    fn nested_values_convert_inside_mappings_and_lists() {
        let schema = prepared("inner: \"{ flag: boolean }\"\ntags: \"number[]\"\n");
        let input = json!({ "inner": { "flag": "true" }, "tags": ["1", 2] });
        assert_eq!(
            paths(&invalid(schema.validate_strict(&input))),
            ["/inner/flag", "/tags/0"],
            "strict judges every nested value as written"
        );
        let accepted = owned(schema.validate_soft(&input));
        assert_eq!(accepted, json!({ "inner": { "flag": true }, "tags": [1, 2] }));
        assert_eq!(accepted, coerce_frontmatter(schema.json_schema(), &input).value);
    }

    #[test]
    fn a_union_keeps_the_arm_that_accepts_as_written_before_converting() {
        let schema = prepared("v: boolean | number\n");
        let as_written = json!({ "v": 4 });
        borrowed(&schema.validate_soft(&as_written), &as_written);
        let text = json!({ "v": "4" });
        assert_eq!(paths(&invalid(schema.validate_strict(&text))), ["/v"]);
        let accepted = owned(schema.validate_soft(&text));
        assert_eq!(accepted, coerce_frontmatter(schema.json_schema(), &text).value);
        assert_eq!(accepted, json!({ "v": 4 }));
    }

    #[test]
    fn a_number_the_model_cannot_hold_exactly_fails_with_the_reason() {
        let schema = prepared("n: number\n");
        let input = json!({ "n": "9007199254740993" });
        let problems = invalid(schema.validate_soft(&input));
        assert_eq!(paths(&problems), ["/n"]);
        assert!(problems[0].message.contains("cannot be represented exactly"), "{}", problems[0].message);
        assert_eq!(input, json!({ "n": "9007199254740993" }));
    }

    #[test]
    fn one_failing_value_fails_the_whole_soft_validation_without_a_value() {
        let schema = prepared("n: number\ni: number(integer)\n");
        let input = json!({ "n": "4", "i": "2.5" });
        // `n` converts on its own, but the failure carries only problems.
        let problems = invalid(schema.validate_soft(&input));
        assert_eq!(paths(&problems), ["/i"]);
    }
}

/// A failure keeps structured problems (codes, instance and schema paths)
/// rather than strings.
mod diagnostics {
    use super::*;

    #[test]
    fn every_problem_is_kept_with_its_paths_and_code() {
        let schema = prepared("name: string(required)\nage: number\ninner: \"{ flag: boolean }\"\n");
        let input = json!({ "age": "old", "inner": { "flag": true, "extra": 1 } });
        let problems = invalid(schema.validate_soft(&input));
        let mut codes: Vec<_> = problems.iter().map(|problem| problem.code).collect();
        codes.sort();
        assert_eq!(
            codes,
            [
                ValidationProblemCode::MissingRequired,
                ValidationProblemCode::TypeMismatch,
                ValidationProblemCode::UnknownKey,
            ],
            "{problems:#?}"
        );
        let mismatch = problems.iter().find(|p| p.code == ValidationProblemCode::TypeMismatch).unwrap();
        assert_eq!(mismatch.instance_path.segments(), ["age"]);
        assert!(mismatch.schema_path.is_some(), "the failing keyword is located in the schema");
        let missing = problems.iter().find(|p| p.code == ValidationProblemCode::MissingRequired).unwrap();
        assert_eq!(missing.property.as_deref(), Some("name"));
        let unknown = problems.iter().find(|p| p.code == ValidationProblemCode::UnknownKey).unwrap();
        assert_eq!(unknown.offending_property.as_deref(), Some("extra"));
        assert_eq!(unknown.path, "/inner", "an unknown key is reported on its parent");
        assert!(problems.iter().all(|p| !p.is_unavailable_check()));
    }

    #[test]
    fn a_declared_description_rides_on_its_problem() {
        let schema = prepared("age: number -> Age in years\n");
        let input = json!({ "age": "old" });
        let problems = invalid(schema.validate_strict(&input));
        assert_eq!(problems[0].description.as_deref(), Some("Age in years"));
    }

    #[test]
    fn success_reports_the_schema_advisories() {
        let advisory = SchemaAdvisory::missing_simplified_envelope("types.yaml");
        let schema = prepared("v: number\n").with_advisories(vec![advisory.clone()]);
        let input = json!({ "v": "4" });
        assert_eq!(schema.validate_strict(&json!({ "v": 4 })).unwrap().advisories, std::slice::from_ref(&advisory));
        assert_eq!(schema.validate_soft(&input).unwrap().advisories, [advisory]);
    }
}

/// Neither method changes its input or its schema, and one prepared schema
/// judges many values.
mod immutability {
    use super::*;

    #[test]
    fn both_methods_leave_input_and_schema_unchanged() {
        let schema = prepared("n: number\ni: number(integer)\ntags: \"string[]\"\ninner: \"{ flag: boolean }\"\n");
        let schema_before = schema.json_schema().as_ref().clone();
        let inputs = [
            json!({ "n": "4", "i": "2.5", "tags": [1, "two"], "inner": { "flag": "true" } }),
            json!({ "n": "4", "i": 2, "tags": ["one"], "inner": { "flag": "true" } }),
            json!({ "n": 4, "i": 2, "tags": [], "inner": { "flag": false } }),
        ];
        for input in &inputs {
            let before = input.clone();
            let _ = schema.validate_strict(input);
            let _ = schema.validate_soft(input);
            assert_eq!(input, &before, "validation changed its input");
        }
        assert!(schema.validate_soft(&inputs[1]).unwrap().is_modified(), "the probe must exercise a conversion");
        borrowed(&schema.validate_strict(&inputs[2]), &inputs[2]);
        assert_eq!(schema.json_schema().as_ref(), &schema_before, "validation changed the schema");
    }
}

/// A root union is judged arm by arm, by both methods.
mod root_union {
    use super::*;

    #[test]
    fn a_root_union_borrows_an_arm_match_and_converts_into_an_arm() {
        let schema = prepared("- kind: literal(a)\n  n: number\n- kind: literal(b)\n  s: string\n");
        let as_written = json!({ "kind": "a", "n": 1 });
        borrowed(&schema.validate_strict(&as_written), &as_written);
        let text = json!({ "kind": "a", "n": "1" });
        let problems = invalid(schema.validate_strict(&text));
        assert_eq!(problems[0].arm_index, Some(0), "the discriminant selects the reporting arm");
        assert_eq!(owned(schema.validate_soft(&text)), json!({ "kind": "a", "n": 1 }));
    }
}

/// A check this build cannot run fails as "could not complete", never as a
/// pass; with the `file` feature the same check runs (the control cases).
mod unavailable_checks {
    use super::*;

    /// A folder holding `note.md`.
    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("note.md"), "note").unwrap();
        dir
    }

    #[test]
    fn an_eager_file_value_is_accepted_only_where_it_can_be_resolved() {
        let dir = workspace();
        let schema = prepared_in(dir.path(), "doc: file(eager)\n");
        let input = json!({ "doc": "./note.md" });
        for result in [schema.validate_strict(&input), schema.validate_soft(&input)] {
            if cfg!(feature = "file") {
                borrowed(&result, &input);
            } else {
                match result {
                    Err(ValidationFailure::UnavailableCheck { problems }) => {
                        assert_eq!(paths(&problems), ["/doc"]);
                        assert_eq!(problems[0].code, ValidationProblemCode::InvalidFileReference);
                        assert!(problems[0].is_unavailable_check());
                    }
                    other => panic!("expected an unavailable check, got {other:?}"),
                }
            }
        }
    }

    #[test]
    fn a_missing_file_is_invalid_data_with_resolution_and_unavailable_without() {
        let dir = workspace();
        let schema = prepared_in(dir.path(), "doc: file(eager)\n");
        let input = json!({ "doc": "./missing.md" });
        let failure = schema.validate_strict(&input).unwrap_err();
        assert_eq!(failure.problems().len(), 1);
        if cfg!(feature = "file") {
            assert!(matches!(failure, ValidationFailure::InvalidData { .. }), "{failure:?}");
        } else {
            assert!(matches!(failure, ValidationFailure::UnavailableCheck { .. }), "{failure:?}");
        }
    }

    #[test]
    fn a_decided_violation_beside_an_unavailable_check_is_invalid_data() {
        let dir = workspace();
        let schema = prepared_in(dir.path(), "doc: file(eager)\nn: number\n");
        let input = json!({ "doc": "./note.md", "n": "four" });
        let problems = invalid(schema.validate_soft(&input));
        let unavailable: Vec<&str> =
            problems.iter().filter(|p| p.is_unavailable_check()).map(|p| p.path.as_str()).collect();
        let expected: &[&str] = if cfg!(feature = "file") { &[] } else { &["/doc"] };
        assert_eq!(unavailable, expected);
        assert!(paths(&problems).contains(&"/n"));
    }

    #[test]
    fn malformed_file_syntax_is_invalid_data_in_every_build() {
        let dir = workspace();
        let schema = prepared_in(dir.path(), "doc: file(eager)\n");
        let input = json!({ "doc": "~alice/notes.md" });
        let problems = invalid(schema.validate_strict(&input));
        assert!(
            matches!(problems[0].file_reference, Some(simplified_schema::FileReferenceDiagnostic::InvalidSyntax { .. })),
            "{problems:#?}"
        );
        assert!(!problems[0].is_unavailable_check());
    }
}

const KEY_ADVICE_SCOPE: &str = r#"
$advise-unknown-keys: []
$key-advice-scope:
  cases:
    prompt: [with]
    shell: []
    sequence: []
  inline-lists:
    sequence: [loop]
prompt: unknown
shell: unknown
sequence: unknown
with: object
loop: object
"#;

fn advice_hints(schema: &Prepared, authored: Value) -> Vec<String> {
    schema.validate_strict(&authored).unwrap().key_advice
        .into_iter().map(|problem| problem.hint.unwrap()).collect()
}

#[test]
fn scoped_spelling_uses_the_authored_selector_and_preserves_rank() {
    let schema = prepared(KEY_ADVICE_SCOPE);
    for (value, expected) in [
        (json!({"prompt": "x", "wth": {}}), vec!["did you mean `with`?"]),
        (json!({"shell": "x", "wth": {}}), vec![]),
        (json!({"prompt": "x", "with": {}, "wth": {}}), vec![]),
        (json!({"prompt": "x", "shell": "x", "wth": {}}), vec![]),
        (json!({"wth": {}}), vec![]),
        (json!({"promt": "x"}), vec!["did you mean `prompt`?"]),
        (json!({"shell": "x", "promt": "x"}), vec![]),
        (json!({"sequence": [], "looop": {}}), vec!["did you mean `loop`?"]),
        (json!({"sequence": "x.yaml", "looop": {}}), vec![
            "`loop` belongs beside an inline `sequence:` list. Put it in the referenced document if it owns an inline list, or use an inline list here",
        ]),
        (json!({"sequence": null, "looop": {}}), vec![]),
        (json!({"sequence": 42, "looop": {}}), vec![]),
    ] {
        assert_eq!(advice_hints(&schema, value.clone()), expected, "{value}");
    }
    let defaulted = prepared(&KEY_ADVICE_SCOPE.replace("prompt: unknown", "prompt: string(default(x))"));
    let authored = json!({"wth": {}});
    let result = defaulted.validate_soft(&authored).unwrap();
    assert_eq!(result.value["prompt"], "x");
    assert!(result.key_advice.is_empty());
}

#[test]
fn a_scoped_closed_object_offers_only_a_legal_spelling_or_removal() {
    let closed = KEY_ADVICE_SCOPE.replace("$advise-unknown-keys: []", "$constraints: {closed: true}");
    let closed = prepared(&closed);
    for (value, expected) in [
        (json!({"prompt": "x", "wth": {}}), "did you mean `with`?"),
        (json!({"prompt": "x", "with": {}, "wth": {}}), "remove `wth`"),
        (json!({"shell": "x", "wth": {}}), "remove `wth`"),
        (json!({"shell": "x", "nonsense": {}}), "remove `nonsense`"),
    ] {
        let problems = invalid(closed.validate_strict(&value));
        assert_eq!(problems.len(), 1, "{value}: {problems:?}");
        assert_eq!(problems[0].code, ValidationProblemCode::UnknownKey);
        assert_eq!(problems[0].hint.as_deref(), Some(expected));
    }
    let defaulted = prepared(&KEY_ADVICE_SCOPE.replace(
        "$advise-unknown-keys: []\n", "$constraints: {closed: true}\n",
    ).replace("prompt: unknown", "prompt: string(default(x))"));
    let problems = invalid(defaulted.validate_soft(&json!({"wth": {}})));
    assert_eq!(problems[0].hint.as_deref(), Some("remove `wth`"));
}

#[test]
fn a_scope_declared_by_a_layer_remains_effective() {
    use simplified_schema::SimplifiedSchema;

    let baseline = SimplifiedSchema::try_from(format!("$schema:\n{}", KEY_ADVICE_SCOPE.lines().skip(1)
        .map(|line| format!("  {line}\n")).collect::<String>()).as_str()).unwrap();
    let exported = baseline.to_simplified_yaml().unwrap();
    let baseline = SimplifiedSchema::try_from(exported.as_str()).unwrap();
    let mut target = SimplifiedSchema::try_from("$schema:\n  $advise-unknown-keys: []\n  note: string\n").unwrap();
    target.layer_under(&[&baseline]).unwrap();
    let authored = json!({"prompt": "x", "wth": {}});
    let result = target.validate_strict(&authored).unwrap();
    assert_eq!(result.key_advice.len(), 1);
    assert_eq!(result.key_advice[0].hint.as_deref(), Some("did you mean `with`?"));
    let authored = json!({"shell": "x", "wth": {}});
    assert!(target.validate_strict(&authored).unwrap().key_advice.is_empty());
}

#[test]
fn list_defaults_scope_advice_to_the_direct_list_owner() {
    let open_item = KEY_ADVICE_SCOPE.replace("  cases:\n", "  list-defaults: {steps: template}\n  cases:\n");
    let item_schema = |text: &str| {
        let yaml = serde_yaml_ng::from_str(text).unwrap();
        to_json_schema(&parse_yaml_schema(&yaml).unwrap()).unwrap()
    };
    let closed_item = item_schema(&open_item.replace("$advise-unknown-keys: []", "$constraints: {closed: true}"));
    let open_item = item_schema(&open_item);
    let owner = |item: &Value| {
        json!({"type": "object", "properties": {
            "steps": {"type": "array", "items": item},
            "other": {"type": "array", "items": item},
        }})
    };
    let mut schema = owner(&open_item);
    schema["properties"]["nested"] = owner(&open_item);
    schema["properties"]["closed"] = owner(&closed_item);
    schema["properties"]["object"] = json!({"type": "object", "properties": {
        "steps": {"type": "object", "properties": {"0": open_item}},
    }});
    let schema = Prepared::new(Arc::new(schema), None, FileResolutionContext::new(std::env::temp_dir())).unwrap();

    let document = json!({
        "template": {"shell": "echo ok"},
        "steps": [{"promt": "wrong.md"}, {"shel": "replacement command"}],
        "other": [{"promt": "unrelated.md"}],
        "object": {"template": {"shell": "echo ok"}, "steps": {"0": {"promt": "map.md"}}},
        "nested": {
            "template": {"prompt": "default.md", "with": {}},
            "steps": [
                {"wth": {}},
                {"wth": {}, "with": {}},
                {"shell": "echo ok", "wth": {}},
            ],
        },
    });
    let advice = schema.validate_strict(&document).unwrap().key_advice;
    let mut actual: Vec<_> = advice.iter().map(|problem| (problem.path.as_str(), problem.hint.as_deref())).collect();
    actual.sort_unstable();
    assert_eq!(actual, [
        ("/nested/steps/0", Some("did you mean `with`?")),
        ("/object/steps/0", Some("did you mean `prompt`?")),
        ("/other/0", Some("did you mean `prompt`?")),
        ("/steps/1", Some("did you mean `shell`?")),
    ]);

    for companion in [
        json!({"steps": [{"shel": "echo ok", "with": {}}]}),
        json!({"template": {"with": {}}, "steps": [{"shel": "echo ok"}]}),
    ] {
        assert!(schema.validate_strict(&companion).unwrap().key_advice.is_empty());
    }
    let companion_controls = json!({"steps": [
        {"shel": "echo ok"}, {"promt": "correct.md", "with": {}},
    ]});
    assert_eq!(advice_hints(&schema, companion_controls), ["did you mean `shell`?", "did you mean `prompt`?"]);

    let closed = json!({"closed": {"template": {"shell": "echo ok"}, "steps": [{"promt": "wrong.md"}]}});
    let problems = invalid(schema.validate_strict(&closed));
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].path, "/closed/steps/0");
    assert_eq!(problems[0].hint.as_deref(), Some("remove `promt`"));
    let closed = json!({"closed": {"template": {"prompt": "default.md"}, "steps": [{"wth": {}}]}});
    let problems = invalid(schema.validate_strict(&closed));
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].hint.as_deref(), Some("did you mean `with`?"));
}

#[test]
fn the_scope_declaration_refuses_invalid_yaml_and_field_shapes() {
    use simplified_schema::SimplifiedSchema;

    let declared = |scope: &str| format!("$schema:\n  prompt: unknown\n  with: object\n  $key-advice-scope: {scope}\n");
    for valid in [
        "{cases: {prompt: [with]}}",
        "{cases: {prompt: [with]}, inline-lists: {}}",
        "{cases: {prompt: []}, inline-lists: {prompt: [with]}}",
        "{cases: {prompt: [with]}, list-defaults: {}}",
        "{cases: {prompt: [with]}, list-defaults: {steps: template}}",
    ] {
        let input = declared(valid);
        assert!(SimplifiedSchema::try_from(input.as_str()).is_ok(), "{input}");
    }
    for invalid in [
        "null",
        "",
        "7",
        "[]",
        "{}",
        "{cases: null}",
        "{cases: []}",
        "{cases: {}}",
        "{cases: {prompt: null}}",
        "{cases: {prompt: 7}}",
        "{cases: {prompt: [with, {}]}}",
        "{cases: {prompt: [{}]}}",
        "{cases: {prompt: [null]}}",
        "{cases: {prompt: [with, 27]}}",
        "{cases: {27: [with]}}",
        "{cases: {'': []}}",
        "{cases: {prompt: ['']}}",
        "{cases: {prompt: [prompt]}}",
        "{cases: {prompt: [with]}, inline-lists: null}",
        "{cases: {prompt: [with]}, inline-lists: 7}",
        "{cases: {prompt: [with]}, inline-lists: {shell: [with]}}",
        "{cases: {prompt: [with]}, inline-lists: {prompt: [with, {}]}}",
        "{cases: {prompt: [with]}, list-defaults: null}",
        "{cases: {prompt: [with]}, list-defaults: []}",
        "{cases: {prompt: [with]}, list-defaults: {steps: null}}",
        "{cases: {prompt: [with]}, list-defaults: {steps: 7}}",
        "{cases: {prompt: [with]}, list-defaults: {steps: []}}",
        "{cases: {prompt: [with]}, list-defaults: {7: template}}",
        "{cases: {prompt: [with]}, list-defaults: {'': template}}",
        "{cases: {prompt: [with]}, list-defaults: {steps: ''}}",
        "{cases: {prompt: [with]}, list-defaults: {steps: steps}}",
    ] {
        let input = declared(invalid);
        let Err(error) = SimplifiedSchema::try_from(input.as_str()) else {
            panic!("expected invalid advice scope in {input}");
        };
        assert!(error.to_string().contains("$key-advice-scope"), "{input}: {error}");
    }
    for invalid in [
        "{cases: {prompt: [with], prompt: []}}",
        "{cases: {prompt: [with]}} garbage",
        "{cases: {prompt: [with]}}\n---\nunrelated: garbage",
        "{cases: {prompt: [with]}, list-defaults: {steps: template, steps: other}}",
    ] {
        let input = declared(invalid);
        assert!(SimplifiedSchema::try_from(input.as_str()).is_err(), "{input}");
    }
}

#[test]
fn generic_key_advice_never_reuses_a_key_the_author_already_wrote() {
    let open = prepared("$advise-unknown-keys: []\nmax_parallel: number\n");
    assert_eq!(advice_hints(&open, json!({"max_paralel": 2})), ["did you mean `max_parallel`?"]);
    assert!(advice_hints(&open, json!({"max_parallel": 1, "max_paralel": 2})).is_empty());

    let closed = prepared("$constraints: {closed: true}\nmax_parallel: number\nother: string\n");
    let available = invalid(closed.validate_strict(&json!({"max_paralel": 2})));
    assert_eq!(available[0].hint.as_deref(), Some("did you mean `max_parallel`?"));
    let occupied = invalid(closed.validate_strict(&json!({"max_parallel": 1, "max_paralel": 2})));
    assert_eq!(occupied[0].hint.as_deref(), Some("remove `max_paralel`, or use one of `other`"));
}
