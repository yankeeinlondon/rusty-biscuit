//! `Plan::from_bytes` across plan generations: the reporting arrays of
//! version 11 and historical 9 are known, a version 7, 8, or 10 plan's are
//! unknown, and every other generation or shape is refused at its location.
//! One edit to the valid fixture per case.

use evidence_client::error::EvidenceError;
use evidence_client::qualification::{CoverageMode, Plan, PlanGeneration, ReportingFacts};
use serde_json::{Value, json};

const SOURCE: &str = "scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json";

fn v11() -> Value {
    serde_json::from_str(include_str!("../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"))
        .expect("the fixture is JSON")
}

fn v10() -> Value {
    serde_json::from_str(include_str!("../../../../scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json"))
        .expect("the fixture is JSON")
}

fn read(plan: &Value) -> Result<Plan, EvidenceError> {
    Plan::from_bytes(plan.to_string().as_bytes(), SOURCE)
}

fn refused(plan: &Value, pointer: &str) -> String {
    match read(plan) {
        Err(EvidenceError::InvalidInput(message)) => {
            assert!(message.starts_with(&format!("{SOURCE}: ")), "{message}");
            assert!(message.contains(&format!("{pointer}: invalid-plan: ")), "{pointer}: {message}");
            message
        }
        other => panic!("expected {pointer} to be refused, got {other:?}"),
    }
}

fn row<'a>(plan: &'a mut Value, package: &str, environment: &str, gate: &str) -> &'a mut Value {
    plan["reporting_requirements"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["package"] == package && row["environment"] == environment && row["gate"] == gate)
        .expect("the fixture carries the row")
}

fn index_of(plan: &Value, field: &str, matches: impl Fn(&Value) -> bool) -> usize {
    plan[field].as_array().unwrap().iter().position(matches).expect("present")
}

const ARRAYS: [&str; 3] = ["reporting_environments", "reporting_requirements", "fresh_output_guards"];

#[test]
fn every_generation_baseline_reads_with_its_reporting_state() {
    let plan = read(&v11()).expect("the version 11 fixture is valid");
    assert_eq!(plan.generation(), PlanGeneration::V11);
    let ReportingFacts::Known(reporting) = plan.reporting() else { panic!("version 11 states its facts") };
    assert_eq!(reporting.environments().len(), 4);
    assert_eq!(reporting.environments().iter().filter(|environment| environment.dispatch).count(), 2);
    let guards: Vec<&str> = reporting.fresh_output_guards().iter().map(|guard| guard.producer.as_str()).collect();
    assert_eq!(guards, ["macos-latest", "ubuntu-latest"]);
    assert!(reporting.requirements().iter().any(|row| row.accepted_gap()));
    assert!(reporting.requirements().iter().any(|row| row.coverage.test_filter.is_some()));
    assert!(reporting.requirements().iter().any(|row| row.cell.package == "delta"), "the deferred-only package");
    let wsl = reporting.requirements().iter().find(|row| row.cell.environment == "wsl2-ubuntu").unwrap();
    assert_eq!(wsl.coverage.mode, CoverageMode::Archive);
    // The requirements are a view of their own, not the dispatch cells.
    assert!(reporting.requirements().len() > plan.cells().len());

    let older = read(&v10()).expect("the version 10 baseline is valid");
    assert_eq!(older.reporting(), ReportingFacts::Unknown { generation: PlanGeneration::V10 });

    // Stored history: the old reporting generation keeps its statement, the
    // others stay unknown, and the retired scan scope each carries is ignored.
    let stored = Plan::from_bytes(
        include_bytes!("../../../../scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json"),
        "scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json",
    )
    .expect("the historical version 9 fixture is valid");
    assert_eq!(stored.generation(), PlanGeneration::V9);
    let ReportingFacts::Known(stated) = stored.reporting() else { panic!("version 9 states its facts") };
    assert_eq!(stated, reporting);
    for (number, generation) in [(7, PlanGeneration::V7), (8, PlanGeneration::V8)] {
        let mut historical = v10();
        historical["schema_version"] = number.into();
        historical["archive_guard"] = json!({"selected": true, "mode": "full", "reason": "full-scope request"});
        let historical = read(&historical).expect("a historical baseline is valid");
        assert_eq!(historical.reporting(), ReportingFacts::Unknown { generation });
    }
}

#[test]
fn the_reporting_arrays_are_required_in_version_11_and_refused_in_version_10() {
    for name in ARRAYS {
        let mut plan = v11();
        plan.as_object_mut().unwrap().remove(name);
        let message = refused(&plan, &format!("/{name}"));
        assert!(message.contains("is required in a version 9 or 11 plan"), "{message}");
        let mut older = v10();
        older[name] = json!([]);
        let message = refused(&older, &format!("/{name}"));
        assert!(message.contains("a version 10 plan cannot carry it"), "{message}");
    }
    let mut older = v10();
    older["packages"][0]["reporting_only"] = true.into();
    refused(&older, "/packages/0/reporting_only");
}

/// An edit of the named reporting array in a plan.
type Edit = fn(&mut Value, &str);

#[test]
fn each_reporting_array_refuses_null_a_wrong_type_and_wrong_members() {
    for name in ARRAYS {
        let cases: [(&str, Edit); 4] = [
            ("", |plan, name| plan[name] = Value::Null),
            ("", |plan, name| plan[name] = json!({})),
            ("/LAST", |plan, name| plan[name].as_array_mut().unwrap().push(7.into())),
            ("/0", |plan, name| plan[name] = json!([7, "x"])),
        ];
        for (suffix, edit) in cases {
            let mut plan = v11();
            let last = plan[name].as_array().unwrap().len();
            edit(&mut plan, name);
            let suffix = suffix.replace("LAST", &last.to_string());
            refused(&plan, &format!("/{name}{suffix}"));
        }
    }
}

#[test]
fn an_empty_selection_is_a_statement() {
    let mut plan = v11();
    plan["fresh_output_guards"] = json!([]);
    let read_plan = read(&plan).expect("an empty guard list is valid");
    let ReportingFacts::Known(reporting) = read_plan.reporting() else { panic!("known") };
    assert!(reporting.fresh_output_guards().is_empty(), "explicitly no guard");

    for field in ["cells", "builds", "reporting_requirements"] {
        plan[field] = json!([]);
    }
    let read_plan = read(&plan).expect("no cells and no requirements is valid");
    let ReportingFacts::Known(reporting) = read_plan.reporting() else { panic!("known") };
    assert!(reporting.requirements().is_empty());

    let mut nonempty = v11();
    nonempty["reporting_requirements"] = json!([]);
    let message = refused(&nonempty, "/cells/0");
    assert!(message.contains("has no reporting requirement"), "{message}");
}

#[test]
fn requirement_rows_stay_inside_the_reporting_view_once_each_in_order() {
    let mut plan = v11();
    let windows = index_of(&plan, "reporting_environments", |entry| entry["name"] == "windows-latest");
    plan["reporting_environments"].as_array_mut().unwrap().remove(windows);
    let message = refused(&plan, "/environment");
    assert!(message.contains("outside reporting_environments"), "{message}");

    let mut plan = v11();
    row(&mut plan, "alpha", "windows-latest", "L1")["package"] = "aardvark".into();
    let message = refused(&plan, "/package");
    assert!(message.contains("carries no record for"), "{message}");

    let mut plan = v11();
    let first = plan["reporting_requirements"][0].clone();
    plan["reporting_requirements"].as_array_mut().unwrap().insert(1, first);
    let message = refused(&plan, "/reporting_requirements");
    assert!(message.contains("twice"), "{message}");

    let mut plan = v11();
    plan["reporting_requirements"].as_array_mut().unwrap().reverse();
    let message = refused(&plan, "/reporting_requirements");
    assert!(message.contains("must be sorted by cell"), "{message}");
}

#[test]
fn coverage_a_gate_cannot_use_is_refused() {
    type Edit = fn(&mut Value);
    let cases: &[(&str, &str, &str, &str, Edit)] = &[
        ("alpha", "ubuntu-latest", "check", "/coverage/test_filter", |coverage| coverage["test_filter"] = "test(=x)".into()),
        ("alpha", "ubuntu-latest", "L1", "/coverage/backends", |coverage| coverage["backends"] = json!(["tmux"])),
        ("alpha", "ubuntu-latest", "lint", "/coverage/profile", |coverage| coverage["profile"] = "ci".into()),
        ("alpha", "ubuntu-latest", "check", "/coverage/dependents", |coverage| {
            coverage.as_object_mut().unwrap().remove("dependents");
        }),
        ("alpha", "ubuntu-latest", "L1", "/coverage/mode", |coverage| coverage["mode"] = "archive".into()),
        ("delta", "wsl2-ubuntu", "L1", "/coverage/mode", |coverage| coverage["mode"] = "native-or-archive".into()),
        ("alpha", "ubuntu-latest", "L1", "/coverage", |coverage| coverage["build"] = "a1a1a1a1a1a1a1a1".into()),
        ("alpha", "ubuntu-latest", "lint", "/coverage/companions", |coverage| coverage["companions"] = json!(["b", "a"])),
        ("gamma", "macos-latest", "browser", "/coverage/gap/governed", |coverage| coverage["gap"] = json!({})),
    ];
    for (package, environment, gate, pointer, edit) in cases {
        let mut plan = v11();
        edit(&mut row(&mut plan, package, environment, gate)["coverage"]);
        refused(&plan, pointer);
    }
}

#[test]
fn a_dispatch_cell_inconsistent_with_its_requirement_is_refused() {
    let cell = |plan: &Value, package: &str, environment: &str, gate: &str| {
        index_of(plan, "cells", |cell| cell["package"] == package && cell["environment"] == environment && cell["gate"] == gate)
    };
    let mut plan = v11();
    row(&mut plan, "alpha", "ubuntu-latest", "L1")["coverage"]["test_filter"] = "test(=other)".into();
    let index = cell(&plan, "alpha", "ubuntu-latest", "L1");
    refused(&plan, &format!("/cells/{index}/test_filter"));

    let mut plan = v11();
    let index = cell(&plan, "alpha", "macos-latest", "L1");
    plan["cells"][index]["target_kinds"] = json!(["lib"]);
    refused(&plan, &format!("/cells/{index}/target_kinds"));

    let mut plan = v11();
    row(&mut plan, "alpha", "ubuntu-latest", "lint")["coverage"]["companions"] = json!([]);
    let index = cell(&plan, "alpha", "ubuntu-latest", "lint");
    refused(&plan, &format!("/cells/{index}/companions"));

    let mut plan = v11();
    row(&mut plan, "gamma", "macos-latest", "browser")["coverage"]["gap"] = Value::Null;
    let index = cell(&plan, "gamma", "macos-latest", "browser");
    refused(&plan, &format!("/cells/{index}/gap"));

    let mut plan = v11();
    let mut stray = plan["cells"][0].clone();
    stray["package"] = "delta".into();
    stray["area"] = "delta".into();
    plan["cells"].as_array_mut().unwrap().push(stray);
    let message = refused(&plan, &format!("/cells/{}", plan["cells"].as_array().unwrap().len() - 1));
    assert!(message.contains("reporting-only package"), "{message}");
}

#[test]
fn the_reporting_view_carries_the_dispatch_table_verbatim_once() {
    let mut plan = v11();
    let first = plan["reporting_environments"][0].clone();
    plan["reporting_environments"].as_array_mut().unwrap().insert(0, first);
    let message = refused(&plan, "/reporting_environments");
    assert!(message.contains("twice"), "{message}");

    let mut plan = v11();
    let ubuntu = index_of(&plan, "reporting_environments", |entry| entry["name"] == "ubuntu-latest");
    plan["reporting_environments"].as_array_mut().unwrap().remove(ubuntu);
    let message = refused(&plan, "/reporting_environments");
    assert!(message.contains("omits the dispatch environment \"ubuntu-latest\""), "{message}");

    let mut plan = v11();
    let macos = index_of(&plan, "reporting_environments", |entry| entry["name"] == "macos-latest");
    plan["reporting_environments"][macos]["runner"] = "elsewhere".into();
    let message = refused(&plan, &format!("/reporting_environments/{macos}"));
    assert!(message.contains("differs from the plan's environments record"), "{message}");
}

#[test]
fn guards_name_each_dispatch_archive_producer_once() {
    let mut plan = v11();
    let last = plan["fresh_output_guards"][1].clone();
    plan["fresh_output_guards"].as_array_mut().unwrap().push(last);
    let message = refused(&plan, "/fresh_output_guards");
    assert!(message.contains("twice"), "{message}");

    let mut plan = v11();
    plan["fresh_output_guards"][0]["producer"] = "nowhere-latest".into();
    let message = refused(&plan, "/fresh_output_guards/0/producer");
    assert!(message.contains("outside the plan's environment table"), "{message}");

    let mut plan = v11();
    plan["fresh_output_guards"][1]["producer"] = "windows-latest".into();
    let message = refused(&plan, "/fresh_output_guards/1/producer");
    assert!(message.contains("for reporting only"), "{message}");

    let mut plan = v11();
    plan["fresh_output_guards"][1]["native"] = json!(["zlib", "libssl-dev"]);
    refused(&plan, "/fresh_output_guards/1/native");
}

#[test]
fn only_an_integer_known_generation_is_read() {
    for (version, expected) in [
        (json!(11), Some(PlanGeneration::V11)),
        (json!(9), Some(PlanGeneration::V9)),
        (json!(12), None),
        (json!("11"), None),
        (json!(true), None),
        (Value::Null, None),
    ] {
        let mut plan = v11();
        plan["schema_version"] = version.clone();
        match expected {
            Some(generation) => assert_eq!(read(&plan).expect("known").generation(), generation),
            None => drop(refused(&plan, "/schema_version")),
        }
    }
    let float = v11().to_string().replacen("\"schema_version\":11", "\"schema_version\":11.0", 1);
    assert_ne!(float, v11().to_string());
    assert!(matches!(Plan::from_bytes(float.as_bytes(), SOURCE), Err(EvidenceError::InvalidInput(message)) if message.contains("/schema_version")));
    let mut absent = v11();
    absent.as_object_mut().unwrap().remove("schema_version");
    refused(&absent, "/schema_version");
    // 7 and 8 are read; their labels, or 10's, on a version 11 body are refused by the arrays.
    for (number, generation) in [(7, PlanGeneration::V7), (8, PlanGeneration::V8)] {
        let mut older = v10();
        older["schema_version"] = number.into();
        assert_eq!(read(&older).expect("historical").generation(), generation);
        let mut mislabeled = v11();
        mislabeled["schema_version"] = number.into();
        refused(&mislabeled, "/reporting_environments");
    }
    let mut mislabeled = v11();
    mislabeled["schema_version"] = 10.into();
    refused(&mislabeled, "/reporting_environments");
}

#[test]
fn an_unknown_generation_is_refused_before_the_shape_it_carries() {
    // An unreadable generation of the old shape with no `cells`, which every
    // generation requires: only the generation is named.
    let mut stale = v10();
    stale["schema_version"] = 6.into();
    stale["archive_guard"] = json!({"selected": false, "reason": "nothing eligible changed"});
    stale.as_object_mut().unwrap().remove("cells");
    let message = refused(&stale, "/schema_version");
    assert!(!message.contains("/cells"), "{message}");
}

#[test]
fn the_strict_loader_refuses_each_extension_and_names_the_input() {
    let text = include_str!("../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json");
    Plan::from_bytes(format!(" \n\t{text}\n ").as_bytes(), SOURCE).expect("JSON whitespace is valid");
    for edited in [
        text.replacen('{', "{\"schema_version\": 11,", 1),
        text.replacen("\"capabilities\": {", "\"capabilities\": {\"tmux\": true,", 1),
        format!("{text}{{}}"),
        text.replacen("\"job_estimate\": 8", "\"job_estimate\": NaN", 1),
        text.replacen("\"job_estimate\": 8", "\"job_estimate\": Infinity", 1),
        format!("// plan\n{text}"),
    ] {
        assert_ne!(edited, text);
        match Plan::from_bytes(edited.as_bytes(), SOURCE) {
            Err(EvidenceError::InvalidInput(message)) => assert!(message.starts_with(&format!("{SOURCE}: ")), "{message}"),
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}
