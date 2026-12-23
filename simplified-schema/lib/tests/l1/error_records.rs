//! `$constraints: { error-record: … }`: its grammar, its lowering, and how a
//! host's record check reaches a report.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use biscuit_file::FileResolutionContext;
use serde_json::{Value, json};
use simplified_schema::prepared::CompiledValidators;
use simplified_schema::validate::FileRefAnchors;
use simplified_schema::{
    JsonPointer, RecordCheck, RecordContract, SchemaError, SimplifiedSchema, ValidationProblem,
    ValidationProblemCode, ValidationProblemKind, ValidatorCache,
};

const RECORD: &str = "$constraints: { closed: true, error-record: classified }";

fn problem(path: &str, message: &str) -> ValidationProblem {
    ValidationProblem {
        path: path.into(), message: message.into(), kind: ValidationProblemKind::Invalid,
        code: ValidationProblemCode::ConstraintViolation, instance_path: JsonPointer::parse(path),
        property: None, line: None, column: None, arm_index: None, description: None, hint: None,
        schema_path: None, offending_property: None, offending_properties: Vec::new(), file_reference: None,
        caller_file: None, evidence: None, default: None, validator_words_end: None, supplier: None,
    }
}

/// Refuses a record whose `n` is above 10, at `/n`, naming the contract.
fn check() -> RecordCheck {
    Arc::new(|contract, record| {
        if record["n"].as_f64().is_some_and(|n| n > 10.0) {
            vec![problem("/n", &format!("{} refuses {}", contract.as_keyword(), record["n"]))]
        } else {
            Vec::new()
        }
    })
}

fn lowered(schema: &str) -> Arc<Value> {
    SimplifiedSchema::try_from(schema).expect("parses").to_json_schema().expect("lowers")
}

fn problems(schema: &str, cache: &ValidatorCache, value: &Value) -> Vec<(String, String)> {
    let schema = lowered(schema);
    let context = FileResolutionContext::new(std::env::temp_dir());
    CompiledValidators::build(&schema, cache, None, &context).expect("compiles")
        .collect_problems(&schema, value, FileRefAnchors::Syntax)
        .into_iter().map(|problem| {
            assert_eq!(problem.instance_path.as_pointer_string(), problem.path);
            (problem.path, problem.message)
        }).collect()
}

fn checked(schema: &str, value: &Value) -> Vec<(String, String)> {
    problems(schema, &ValidatorCache::with_capacity(8).with_record_check(check()), value)
}

fn found(path: &str, n: i64) -> (String, String) {
    (path.into(), format!("classified refuses {n}"))
}

#[test]
fn the_constraint_survives_export_and_lowers_to_its_keyword() {
    for contract in RecordContract::ALL {
        let name = contract.as_keyword();
        let text = format!("$schema:\n  err:\n    n: number\n    $constraints:\n      error-record: {name}\n");
        let schema = SimplifiedSchema::try_from(text.as_str()).expect("parses");
        let exported = schema.to_simplified_yaml().expect("exports");
        assert!(exported.contains(&format!("error-record: {name}")), "{exported}");
        let again = SimplifiedSchema::try_from(exported.as_str()).expect("the export parses");
        assert_eq!(again.property("err").unwrap().def(), schema.property("err").unwrap().def());
        assert!(lowered(&exported).to_string().contains(&format!("\"x-darkmatter-error-record\":\"{name}\"")));
    }
    let root = lowered(&format!("$schema:\n  n: number\n  {RECORD}\n"));
    assert_eq!(root["x-darkmatter-error-record"], "classified");
}

#[test]
fn any_other_value_of_the_constraint_is_refused_with_the_admitted_names() {
    for value in ["true", "null", "1", "''", "Classified", "[classified]", "{ classified: true }"] {
        let text = format!("$schema:\n  n: number\n  $constraints: {{ error-record: {value} }}\n");
        let error = SimplifiedSchema::try_from(text.as_str()).map(|schema| schema.to_json_schema().map(|_| ())).expect_err(value);
        assert!(error.to_string().contains("`classified` or `public`"), "{value}: {error}");
    }
    let yaml = serde_yaml_ng::from_str("n: number\n$constraints: { error-record: other }\n").unwrap();
    let SchemaError::Grammar { fault, .. } = simplified_schema::parse_yaml_schema(&yaml).unwrap_err() else { panic!("a grammar verdict") };
    assert_eq!((fault.option.as_deref(), fault.expected.as_slice()), (Some("error-record"), &["classified".to_string(), "public".into()][..]));
}

#[test]
fn a_checks_problems_are_reported_under_the_records_own_path() {
    let root = format!("$schema:\n  n: number\n  {RECORD}\n");
    assert_eq!(checked(&root, &json!({"n": 11})), [found("/n", 11)]);

    let nested = format!("$schema:\n  err:\n    n: number\n    {RECORD}\n");
    assert_eq!(checked(&nested, &json!({"err": {"n": 11}})), [found("/err/n", 11)]);
    assert_eq!(checked(&nested, &json!({"err": {"n": 10}})), []);
    assert_eq!(checked(&nested, &json!({})), []);

    let listed = format!("kind: schema\ntypes:\n  record:\n    n: number\n    {RECORD}\n$schema:\n  all: record[]@this\n");
    assert_eq!(
        checked(&listed, &json!({"all": [{"n": 11}, {"n": 1}, {"n": 12}, {"n": 11}]})),
        [found("/all/0/n", 11), found("/all/2/n", 12), found("/all/3/n", 11)],
    );
}

#[test]
fn a_record_inside_a_union_reports_at_its_own_path() {
    let union = format!("$schema:\n  err:\n    - kind: literal(a; required)\n      n: number\n      {RECORD}\n    - kind: literal(b; required)\n      text: string\n");
    assert_eq!(checked(&union, &json!({"err": {"kind": "a", "n": 11}})), [found("/err/n", 11)]);
    assert_eq!(checked(&union, &json!({"err": {"kind": "b"}})), []);
}

#[test]
fn narrowing_a_discriminated_union_inside_a_record_keeps_the_records_problems() {
    // The record's problem sits inside a union the report narrows to one arm,
    // whose own validator never sees the record.
    let schema = format!("$schema:\n  err:\n    n:\n      - kind: literal(a; required)\n        x: number\n      - kind: literal(b; required)\n        x: string\n    {RECORD}\n");
    let check: RecordCheck = Arc::new(|_, _| vec![problem("/n/x", "never")]);
    let cache = ValidatorCache::with_capacity(8).with_record_check(check);
    let reported = problems(&schema, &cache, &json!({"err": {"n": {"kind": "a", "x": "text"}}}));
    assert!(reported.contains(&("/err/n/x".into(), "never".into())), "{reported:?}");
    assert!(reported.iter().any(|(path, message)| path == "/err/n/x" && message.contains("number")), "{reported:?}");
}

#[test]
fn a_validator_without_a_check_reads_the_keyword_as_an_annotation() {
    let schema = format!("$schema:\n  err:\n    n: number(required)\n    {RECORD}\n");
    let cache = ValidatorCache::with_capacity(8);
    assert_eq!(problems(&schema, &cache, &json!({"err": {"n": 11}})), []);
    assert_eq!(problems(&schema, &cache, &json!({"err": {}})).len(), 1, "the shape is still checked");
    SimplifiedSchema::try_from(schema.as_str()).unwrap().validate_strict(&json!({"err": {"n": 11}})).expect("no check is installed");
}

#[test]
fn clones_with_and_without_a_check_never_share_a_verdict() {
    let schema = format!("$schema:\n  n: number\n  {RECORD}\n");
    let value = json!({"n": 11});
    let plain = ValidatorCache::with_capacity(8);
    let with = plain.clone().with_record_check(check());
    let other = plain.clone().with_record_check(Arc::new(|_, _| vec![problem("", "other")]));
    for _ in 0..2 {
        assert_eq!(problems(&schema, &plain, &value), []);
        assert_eq!(problems(&schema, &with, &value), [found("/n", 11)]);
        assert_eq!(problems(&schema, &other, &value), [(String::new(), "other".to_string())]);
    }
    assert_eq!(plain.len(), 3, "each is compiled once");
}

#[test]
fn a_schema_declaring_no_record_shares_one_validator_whatever_the_check() {
    let plain = ValidatorCache::with_capacity(8);
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let with = plain.clone().with_record_check(Arc::new(move |_, _| { counted.fetch_add(1, Ordering::Relaxed); Vec::new() }));
    for cache in [&plain, &with, &plain, &with] {
        assert_eq!(problems("$schema:\n  n: number\n", cache, &json!({"n": 11})), []);
    }
    assert_eq!((plain.len(), calls.load(Ordering::Relaxed)), (1, 0));
}
