//! Constraints that merge into one assertion when a use is inlined: key
//! count bounds with key exclusions on an object, and item count bounds with
//! `unique` on a list.
//!
//! A stored named type is validated as its own body, so a use whose size
//! constraints sat beside the reference would be judged apart from the
//! body's own: two count failures for one object, another root-union
//! alternative, or a repeated exclusion that no longer sees its bound. Such
//! a use is copied. Every result here must equal the pre-change selection
//! (`resolve::presentation::with_legacy_sharing`), which inlines a type used
//! once, in problem codes, messages, instance paths, and root-union arms.
#![cfg(feature = "file")]

use std::path::Path;

use biscuit_file::FileResolutionContext;
use serde_json::{Value, json};
use simplified_schema::resolve::presentation::with_legacy_sharing;
use simplified_schema::{SchemaSource, SimplifiedSchema, ValidationFailure};
use tempfile::TempDir;

/// One validation's outcome: each problem's code, instance path, root-union
/// arm, and message in order; the preparation error; or the accepted value.
#[derive(Debug, PartialEq)]
enum Outcome {
    Accepted(Value),
    Invalid(Vec<(String, String, Option<usize>, String)>),
    Unprepared(String),
}

impl Outcome {
    #[track_caller]
    fn problems(&self) -> &[(String, String, Option<usize>, String)] {
        match self {
            Outcome::Invalid(problems) => problems,
            other => panic!("expected invalid data, got {other:?}"),
        }
    }
}

/// A directory holding `types.yaml` and the standalone `service.yaml`.
fn fixture(types: &str, service: &str) -> TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("types.yaml"), types).expect("write types");
    std::fs::write(dir.path().join("service.yaml"), service).expect("write service");
    dir
}

fn load(dir: &Path) -> Result<SimplifiedSchema, String> {
    let source = SchemaSource::from(dir.join("service.yaml").as_path()).bound(FileResolutionContext::new(dir));
    SimplifiedSchema::try_from_yaml(source).map_err(|error| error.to_string())
}

fn judge(dir: &Path, value: &Value, soft: bool) -> Outcome {
    let schema = match load(dir) {
        Ok(schema) => schema,
        Err(error) => return Outcome::Unprepared(error),
    };
    let result = if soft { schema.validate_soft(value) } else { schema.validate_strict(value) };
    match result {
        Ok(success) => Outcome::Accepted(success.value.into_owned()),
        Err(ValidationFailure::InvalidData { problems } | ValidationFailure::UnavailableCheck { problems }) => {
            Outcome::Invalid(
                problems
                    .iter()
                    .map(|problem| {
                        (format!("{:?}", problem.code), problem.path.clone(), problem.arm_index, problem.message.clone())
                    })
                    .collect(),
            )
        }
        Err(ValidationFailure::Unprepared { error }) => Outcome::Unprepared(error.to_string()),
        Err(other) => Outcome::Unprepared(format!("{other:?}")),
    }
}

/// The strict and soft outcomes of ordinary preparation, each asserted equal
/// to the pre-change selection's.
#[track_caller]
fn parity(dir: &Path, value: &Value) -> (Outcome, Outcome) {
    let strict = judge(dir, value, false);
    let soft = judge(dir, value, true);
    assert_eq!(strict, with_legacy_sharing(|| judge(dir, value, false)), "strict, for {value}");
    assert_eq!(soft, with_legacy_sharing(|| judge(dir, value, true)), "soft, for {value}");
    (strict, soft)
}

/// The lowered JSON Schema of ordinary preparation.
fn lowered(dir: &Path) -> Value {
    let schema = load(dir).unwrap_or_else(|error| panic!("schema prepares: {error}"));
    (*schema.to_json_schema().expect("schema lowers")).clone()
}

/// Whether property `name` of the lowered root refers to a stored definition.
fn refers(json_schema: &Value, name: &str) -> bool {
    json_schema["properties"][name].to_string().contains("\"$ref\"")
}

/// Asserts each problem is one `ConstraintViolation` at `path`.
#[track_caller]
fn one_violation(outcome: &Outcome, path: &str) {
    let problems = outcome.problems();
    let summary: Vec<(&str, &str)> = problems.iter().map(|(code, at, _, _)| (code.as_str(), at.as_str())).collect();
    assert_eq!(summary, [("ConstraintViolation", path)], "{problems:#?}");
}

/// A `Settings` object of five string-ish keys with the given `$constraints`.
fn settings_library(constraints: &str) -> String {
    format!(
        "kind: schema\ntypes:\n  Settings:\n    $constraints: {{ {constraints} }}\n    a: number\n    b: string\n    c: string\n    d: string\n    note: string\n  Alias: Settings\n  Narrow: Settings(max-keys(2))\n"
    )
}

#[test]
fn a_direct_object_use_reports_only_the_effective_key_bound() {
    let four = json!({ "settings": { "a": 1, "b": "b", "c": "c", "d": "d" } });
    let one = json!({ "settings": { "a": 1 } });
    for (body, postfix, value, effective) in [
        ("max-keys: 3", "max-keys(2)", &four, "more than 2"),
        ("max-keys: 2", "max-keys(3)", &four, "more than 2"),
        ("max-keys: 3", "max-keys(3)", &four, "more than 3"),
        ("min-keys: 2", "min-keys(3)", &one, "less than 3"),
    ] {
        let dir = fixture(
            &settings_library(body),
            &format!("$schema:\n  settings: Settings(required; {postfix})@./types.yaml\n"),
        );
        let (strict, soft) = parity(dir.path(), value);
        for outcome in [&strict, &soft] {
            one_violation(outcome, "/settings");
            assert!(outcome.problems()[0].3.contains(effective), "{body} / {postfix}: {outcome:?}");
        }
        assert!(!refers(&lowered(dir.path()), "settings"), "{body} / {postfix}: the use is copied");
    }
}

#[test]
fn a_value_between_the_limits_converts_like_the_merged_declaration() {
    let dir = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  settings: Settings(required; max-keys(2))@./types.yaml\n",
    );
    let value = json!({ "settings": { "a": "1", "b": "b", "c": "c" } });

    let (strict, soft) = parity(dir.path(), &value);

    // Soft validation reports the strict problems: the value is invalid, so
    // the numeric string is not converted, and only the effective bound fails.
    for outcome in [&strict, &soft] {
        let located: Vec<(&str, &str)> =
            outcome.problems().iter().map(|(code, path, ..)| (code.as_str(), path.as_str())).collect();
        assert_eq!(located, [("ConstraintViolation", "/settings"), ("TypeMismatch", "/settings/a")]);
    }
}

#[test]
fn an_alias_keeps_one_effective_bound_wherever_the_postfix_is() {
    let four = json!({ "settings": { "a": 1, "b": "b", "c": "c", "d": "d" } });
    for property in ["Alias(required; max-keys(2))", "Narrow(required)"] {
        let dir = fixture(
            &settings_library("max-keys: 3"),
            &format!("$schema:\n  settings: {property}@./types.yaml\n"),
        );
        let (strict, soft) = parity(dir.path(), &four);
        for outcome in [&strict, &soft] {
            one_violation(outcome, "/settings");
            assert!(outcome.problems()[0].3.contains("more than 2"), "{property}: {outcome:?}");
        }
        // The postfix on an alias use copies that use. The postfix inside
        // `Narrow`'s declaration is merged into the stored `Narrow` body, so a
        // plain `Narrow` use refers to it.
        let json_schema = lowered(dir.path());
        if property.starts_with("Narrow") {
            assert!(refers(&json_schema, "settings"), "{property}: {json_schema}");
            assert_eq!(json_schema["$defs"]["Narrow"]["maxProperties"], json!(2), "{json_schema}");
        } else {
            assert!(!refers(&json_schema, "settings"), "{property}: {json_schema}");
        }
    }
}

#[test]
fn a_repeated_key_exclusion_keeps_the_inherited_count() {
    let library = settings_library("max-keys: 3, uncounted-keys: [note]");
    let counted_three = json!({ "settings": { "a": 1, "b": "b", "c": "c", "note": "n" } });
    for property in [
        "Settings(required; uncounted-keys(note))",
        "Alias(required; uncounted-keys(note))",
    ] {
        let dir = fixture(&library, &format!("$schema:\n  settings: {property}@./types.yaml\n"));
        let (strict, soft) = parity(dir.path(), &counted_three);
        assert_eq!(strict, Outcome::Accepted(counted_three.clone()), "{property}");
        assert!(matches!(soft, Outcome::Accepted(_)), "{property}: {soft:?}");
    }

    let dir = fixture(
        &library,
        "$schema:\n  settings: Settings(required; uncounted-keys(note); max-keys(2))@./types.yaml\n",
    );
    let (strict, soft) = parity(dir.path(), &counted_three);
    for outcome in [&strict, &soft] {
        one_violation(outcome, "/settings");
    }
}

fn rows_library(list: &str) -> String {
    format!("kind: schema\ntypes:\n  Row:\n    width: number\n  Rows: \"{list}\"\n  RowsAlias: Rows\n")
}

#[test]
fn a_named_list_reports_the_effective_item_bound_once() {
    let row = json!({ "width": 1 });
    let four = json!({ "rows": [row, row, row, row] });
    let one = json!({ "rows": [row] });
    let duplicated = json!({ "rows": [row, row] });
    for (list, property, value) in [
        ("Row[](max(3))", "Rows(required; max(2))", &four),
        ("Row[](max(3))", "Rows(max(2))", &four),
        ("Row[](max(3))", "RowsAlias(max(2))", &four),
        ("Row[](min(2))", "Rows(required; min(3))", &one),
        ("Row[](unique)", "Rows(required; unique)", &duplicated),
    ] {
        let dir = fixture(&rows_library(list), &format!("$schema:\n  rows: {property}@./types.yaml\n"));
        let (strict, soft) = parity(dir.path(), value);
        for outcome in [&strict, &soft] {
            one_violation(outcome, "/rows");
        }
    }
}

#[test]
fn a_copied_named_list_still_converts_its_items() {
    let dir = fixture(&rows_library("Row[](max(3))"), "$schema:\n  rows: Rows(required; max(2))@./types.yaml\n");
    let value = json!({ "rows": [{ "width": "1" }] });

    let (_, soft) = parity(dir.path(), &value);

    assert_eq!(soft, Outcome::Accepted(json!({ "rows": [{ "width": 1 }] })));
}

#[test]
fn an_untagged_root_union_keeps_the_first_arm_on_a_tie() {
    let dir = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  - settings: Settings(required; max-keys(2))@./types.yaml\n  - settings: number(required)\n",
    );
    let value = json!({ "settings": { "a": 1, "b": "b", "c": "c", "d": "d" } });

    let (strict, soft) = parity(dir.path(), &value);

    for outcome in [&strict, &soft] {
        let problems = outcome.problems();
        assert_eq!(problems.len(), 1, "{problems:#?}");
        assert_eq!((problems[0].0.as_str(), problems[0].2), ("ConstraintViolation", Some(0)));
    }
}

#[test]
fn a_tagged_union_alternative_returns_one_count_failure() {
    let dir = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  wrapper:\n    - \"{ kind: literal(a), settings: Settings(required; max-keys(2))@./types.yaml }\"\n    - \"{ kind: literal(b), other: string }\"\n",
    );
    let value = json!({ "wrapper": { "kind": "a", "settings": { "a": 1, "b": "b", "c": "c", "d": "d" } } });

    let (strict, soft) = parity(dir.path(), &value);

    for outcome in [&strict, &soft] {
        one_violation(outcome, "/wrapper/settings");
    }
}

#[test]
fn a_use_without_a_size_constraint_stays_a_reference() {
    let dir = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  settings: Settings(required)@./types.yaml\n  list: Settings[](max(1))@./types.yaml\n",
    );
    let json_schema = lowered(dir.path());
    assert!(refers(&json_schema, "settings"), "{json_schema}");
    assert!(refers(&json_schema, "list"), "the list's own cardinality is not the body's: {json_schema}");
    assert!(json_schema["$defs"]["Settings"].is_object(), "{json_schema}");

    let four = json!({ "a": 1, "b": "b", "c": "c", "d": "d" });
    let one = json!({ "a": 1 });
    for (value, expected) in [
        (json!({ "settings": four, "list": [four, four] }), &["/settings", "/list/0", "/list/1"][..]),
        (json!({ "settings": one, "list": [one, one] }), &["/list"][..]),
    ] {
        let (strict, _) = parity(dir.path(), &value);
        let paths: Vec<&str> = strict.problems().iter().map(|(_, path, ..)| path.as_str()).collect();
        assert_eq!(paths, expected, "{strict:#?}");
    }
}

#[test]
fn a_constrained_import_in_a_property_union_matches_the_copy() {
    let dir = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  settings:\n    - Settings(max-keys(2))@./types.yaml\n    - number\n",
    );
    for value in [json!({ "settings": { "a": 1, "b": "b", "c": "c", "d": "d" } }), json!({ "settings": 1 })] {
        parity(dir.path(), &value);
    }
}

#[test]
fn an_ordinary_use_beside_a_copied_exclusion_keeps_its_reference() {
    let dir = fixture(
        &settings_library("max-keys: 1"),
        "$schema:\n  plain: Settings@./types.yaml\n  excluded: Settings(uncounted-keys(note))@./types.yaml\n",
    );
    let json_schema = lowered(dir.path());
    assert!(refers(&json_schema, "plain"), "{json_schema}");
    assert!(!refers(&json_schema, "excluded"), "{json_schema}");

    let value = json!({ "plain": { "a": 1 }, "excluded": { "a": 1, "note": "n" } });
    let (strict, _) = parity(dir.path(), &value);
    assert_eq!(strict, Outcome::Accepted(value.clone()));
    let (strict, _) = parity(dir.path(), &json!({ "plain": { "a": 1, "note": "n" } }));
    one_violation(&strict, "/plain");
}

/// A size constraint over a body that declares none of its family stays
/// beside the reference, and must still report as the copy does, including
/// the order of a child's problem and the count problem.
#[test]
fn a_size_constraint_over_an_unbounded_body_stays_a_reference_with_the_same_report() {
    let objects = fixture(
        "kind: schema\ntypes:\n  Settings:\n    a: number\n    b: string\n    c: string\n    d: string\n    note: string\n",
        "$schema:\n  settings: Settings(required; max-keys(2))@./types.yaml\n  excluded: Settings(max-keys(1); uncounted-keys(note))@./types.yaml\n",
    );
    let json_schema = lowered(objects.path());
    assert!(refers(&json_schema, "settings"), "{json_schema}");
    assert!(refers(&json_schema, "excluded"), "{json_schema}");
    for value in [
        json!({ "settings": { "a": "x", "b": 2, "c": "c" }, "excluded": { "a": 1, "note": "n" } }),
        json!({ "settings": { "a": "1", "b": "b", "c": "c" }, "excluded": { "a": 1, "b": "b", "note": 3 } }),
        json!({ "settings": { "a": 1 }, "excluded": { "a": 1, "b": "b" } }),
    ] {
        parity(objects.path(), &value);
    }

    let lists = fixture(&rows_library("Row[]"), "$schema:\n  rows: Rows(required; max(2); unique)@./types.yaml\n");
    assert!(refers(&lowered(lists.path()), "rows"));
    let row = json!({ "width": "x" });
    for value in [json!({ "rows": [row, row, row] }), json!({ "rows": [{ "width": "1" }] })] {
        parity(lists.path(), &value);
    }
}

#[test]
fn contradictory_bounds_remain_a_constraint_conflict() {
    let dir = fixture(
        &settings_library("min-keys: 3"),
        "$schema:\n  settings: Settings(required; max-keys(2))@./types.yaml\n",
    );
    let value = json!({ "settings": { "a": 1 } });

    let (strict, _) = parity(dir.path(), &value);

    match strict {
        Outcome::Unprepared(message) => assert!(message.contains("max-keys"), "{message}"),
        other => panic!("expected a constraint conflict, got {other:?}"),
    }
}

#[test]
fn a_default_is_judged_against_the_effective_bound() {
    let valid = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  settings: 'Settings(required; max-keys(2); default({\"a\": 1, \"b\": \"b\"}))@./types.yaml'\n",
    );
    let (strict, soft) = parity(valid.path(), &json!({}));
    assert!(matches!(strict, Outcome::Accepted(_)), "{strict:?}");
    assert_eq!(soft, Outcome::Accepted(json!({ "settings": { "a": 1, "b": "b" } })));

    let invalid = fixture(
        &settings_library("max-keys: 3"),
        "$schema:\n  settings: 'Settings(required; max-keys(2); default({\"a\": 1, \"b\": \"b\", \"c\": \"c\", \"d\": \"d\"}))@./types.yaml'\n",
    );
    let (strict, _) = parity(invalid.path(), &json!({}));
    let Outcome::Unprepared(message) = strict else {
        panic!("expected an invalid default, got {strict:?}");
    };
    assert!(message.contains("more than 2"), "{message}");
    assert!(!message.contains("more than 3"), "only the effective maximum: {message}");
}
