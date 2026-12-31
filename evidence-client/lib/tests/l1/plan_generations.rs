//! `Plan::from_bytes` across plan generations: the reporting arrays of
//! versions 11, 13, 15, and historical 9 are known, an even version's are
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

/// The pre-push fixture, written at the current generation, as the
/// earlier version-10 plan it also is.
fn v10() -> Value {
    let mut plan: Value =
        serde_json::from_str(include_str!("../../../../scripts/ci/fixtures/pre-push/plans/plan-wsl-executing.json"))
            .expect("the fixture is JSON");
    plan["schema_version"] = json!(10);
    plan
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
        assert!(message.contains("is required in a version 9, 11, 13, or 15 plan"), "{message}");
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
        (json!(13), Some(PlanGeneration::V13)),
        (json!(16), None),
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

// --- version 13: companion-only L1 rows and their Cargo gap -----------------

const CARGO_GAP: &str = r#"{"capability": "cargo_toolchain", "expiry": "2099-12-31", "governed": true, "owner": "@example", "policy": ".github/ci/environments.json", "reason": "the guest runs no Cargo"}"#;

/// [`v11`] at version 13 with alpha's ubuntu-latest L1 a companion-only
/// cell (row and cell agree), and delta's reporting-only WSL2 L1 row a
/// companion-only row beside its governed Cargo gap, as the planner writes
/// a maintenance check that runs natively in the guest.
fn v13_companion_only() -> Value {
    let mut plan = v11();
    plan["schema_version"] = json!(13);
    let cell = index_of(&plan, "cells", |cell| {
        cell["package"] == "alpha" && cell["environment"] == "ubuntu-latest" && cell["gate"] == "L1"
    });
    let cell = plan["cells"][cell].as_object_mut().unwrap();
    for name in ["build", "profile", "test_filter"] {
        cell.remove(name);
    }
    cell.insert("companions_only".into(), json!(true));
    cell.insert("target_kinds".into(), json!([]));
    cell.insert(
        "companions".into(),
        json!([{"name": "sweep", "maintenance": {"cases": ["one"], "inputs": ["scripts/sweep.sh"]}}]),
    );
    for (package, environment, gap) in [("alpha", "ubuntu-latest", None), ("delta", "wsl2-ubuntu", Some(CARGO_GAP))] {
        let coverage = row(&mut plan, package, environment, "L1")["coverage"].as_object_mut().unwrap();
        for name in ["profile", "test_filter"] {
            coverage.remove(name);
        }
        coverage.insert("mode".into(), json!("native"));
        coverage.insert("companions_only".into(), json!(true));
        coverage.insert("companions".into(), json!(["sweep"]));
        coverage.insert("target_kinds".into(), json!([]));
        if let Some(gap) = gap {
            coverage.insert("cargo_gap".into(), serde_json::from_str(gap).unwrap());
        }
    }
    plan
}

#[test]
fn a_version_13_companion_only_l1_row_reads_natively_without_a_profile_beside_its_cargo_gap() {
    let plan = read(&v13_companion_only()).expect("the planner's companion-only shapes are valid");
    assert_eq!(plan.generation(), PlanGeneration::V13);
    let ReportingFacts::Known(reporting) = plan.reporting() else { panic!("a version 13 plan states its requirements") };
    let find = |package: &str, environment: &str| {
        reporting
            .requirements()
            .iter()
            .find(|row| row.cell.package == package && row.cell.environment == environment && row.cell.gate == "L1")
            .expect("the row")
    };
    let ubuntu = find("alpha", "ubuntu-latest");
    assert!(ubuntu.coverage.companions_only, "{ubuntu:?}");
    assert_eq!((ubuntu.coverage.mode, ubuntu.coverage.profile.as_deref()), (CoverageMode::Native, None));
    assert_eq!(ubuntu.coverage.cargo_gap, None);
    let wsl2 = find("delta", "wsl2-ubuntu");
    assert_eq!(wsl2.coverage.mode, CoverageMode::Native, "Bash runs in the guest; no archive is asked of it");
    assert!(wsl2.coverage.cargo_gap.as_ref().is_some_and(|gap| gap.governed), "{wsl2:?}");
    assert!(!wsl2.accepted_gap(), "the Cargo gap is not the row's own gap: its Bash work is still required");
    // A plain Cargo row keeps its archive contract on WSL2 and its profile.
    let cargo = find("schematic-gen", "wsl2-ubuntu");
    assert_eq!((cargo.coverage.mode, cargo.coverage.profile.as_deref()), (CoverageMode::Archive, Some("ci")));
    assert_eq!(CoverageMode::required("L1", true, true), CoverageMode::Native);
    assert_eq!(CoverageMode::required("L1", true, false), CoverageMode::Archive);
    assert_eq!(CoverageMode::required("lint", true, false), CoverageMode::Native);
}

#[test]
fn a_version_13_reader_still_refuses_invalid_companion_only_and_cargo_gap_shapes() {
    let cases: [(&str, &str, Edit); 9] = [
        ("a companion-only row that keeps a profile", "/coverage/profile", |plan, _| {
            row(plan, "delta", "wsl2-ubuntu", "L1")["coverage"]["profile"] = json!("ci");
        }),
        ("a Cargo row without its profile", "/coverage/profile", |plan, _| {
            row(plan, "schematic-gen", "wsl2-ubuntu", "L1")["coverage"].as_object_mut().unwrap().remove("profile");
        }),
        ("a Cargo row on WSL2 asking for native execution", "/coverage/mode", |plan, _| {
            row(plan, "schematic-gen", "wsl2-ubuntu", "L1")["coverage"]["mode"] = json!("native");
        }),
        ("a companion-only row asking for an archive", "/coverage/mode", |plan, _| {
            row(plan, "delta", "wsl2-ubuntu", "L1")["coverage"]["mode"] = json!("archive");
        }),
        ("companions_only on an L2-like gate", "/coverage/companions_only", |plan, _| {
            let coverage = &mut row(plan, "gamma", "ubuntu-latest", "browser")["coverage"];
            coverage["companions_only"] = json!(true);
            coverage["companions"] = json!(["sweep"]);
        }),
        ("a Cargo gap beside a Cargo row", "/coverage/cargo_gap", |plan, _| {
            row(plan, "schematic-gen", "wsl2-ubuntu", "L1")["coverage"]["cargo_gap"] = serde_json::from_str(CARGO_GAP).unwrap();
        }),
        ("a null Cargo gap", "/coverage/cargo_gap", |plan, _| {
            row(plan, "delta", "wsl2-ubuntu", "L1")["coverage"]["cargo_gap"] = Value::Null;
        }),
        ("an ungoverned Cargo gap", "/coverage/cargo_gap", |plan, _| {
            row(plan, "delta", "wsl2-ubuntu", "L1")["coverage"]["cargo_gap"]["governed"] = json!(false);
        }),
        ("a Cargo gap beside a whole-row gap", "/coverage/cargo_gap", |plan, _| {
            let coverage = &mut row(plan, "delta", "wsl2-ubuntu", "L1")["coverage"];
            coverage["gap"] = serde_json::from_str(CARGO_GAP).unwrap();
        }),
    ];
    for (case, suffix, edit) in cases {
        let mut plan = v13_companion_only();
        edit(&mut plan, "");
        let message = match read(&plan) {
            Err(EvidenceError::InvalidInput(message)) => message,
            other => panic!("{case}: expected a refusal, got {other:?}"),
        };
        assert!(message.contains(&format!("{suffix}: invalid-plan: ")), "{case}: {message}");
    }
    // The dispatch cell and its row must agree on the Cargo gap.
    let mut plan = v13_companion_only();
    let cell = index_of(&plan, "cells", |cell| {
        cell["package"] == "alpha" && cell["environment"] == "ubuntu-latest" && cell["gate"] == "L1"
    });
    plan["cells"][cell]["cargo_gap"] = serde_json::from_str(CARGO_GAP).unwrap();
    refused(&plan, &format!("/cells/{cell}/cargo_gap"));
}

/// The stated refinement of each package reaches the identity check as the
/// plan wrote it, and a plan that wrote none is distinguishable from one that
/// found nothing to refine.
#[test]
fn a_packages_refined_inputs_are_read_as_stated() {
    let mut plan = v10();
    plan["schema_version"] = json!(14);
    let name = plan["packages"][0]["package"].as_str().unwrap().to_owned();
    plan["packages"][0]["input_paths"] = json!(["alpha", "beta"]);
    let planned = |plan: &Value| {
        let read = read(plan).expect("a valid plan");
        let inputs = read.cell_inputs(&name, "L1").expect("a declared closure");
        inputs.planned.map(|(_, stated)| (stated.exclusions, stated.additions))
    };
    assert_eq!(planned(&plan), None);
    plan["packages"][0]["input_exclusions"] = json!([]);
    plan["packages"][0]["input_additions"] = json!([]);
    assert_eq!(planned(&plan), Some((vec![], vec![])));
    plan["packages"][0]["input_exclusions"] = json!(["beta/tests/a.rs"]);
    plan["packages"][0]["input_additions"] = json!(["gamma/shared.rs"]);
    assert_eq!(planned(&plan), Some((vec!["beta/tests/a.rs".to_owned()], vec!["gamma/shared.rs".to_owned()])));
}

#[test]
fn malformed_refined_inputs_are_refused_where_they_are() {
    let mut control = v10();
    control["schema_version"] = json!(14);
    control["packages"][0]["input_exclusions"] = json!(["beta/tests/a.rs"]);
    control["packages"][0]["input_additions"] = json!([]);
    read(&control).expect("the unedited control reads");
    for field in ["input_exclusions", "input_additions"] {
        let mut alone = control.clone();
        alone["packages"][0].as_object_mut().unwrap().remove(field);
        refused(&alone, "/packages/0");
        for value in [Value::Null, json!("beta/tests/a.rs"), json!({}), json!(3)] {
            let mut edited = control.clone();
            edited["packages"][0][field] = value;
            refused(&edited, &format!("/packages/0/{field}"));
        }
        for (value, element) in [(json!([null]), 0), (json!(["a.rs", 7]), 1), (json!([["a.rs"], ["b.rs"]]), 0)] {
            let mut edited = control.clone();
            edited["packages"][0][field] = value;
            refused(&edited, &format!("/packages/0/{field}/{element}"));
        }
    }
}

#[test]
fn a_lint_cell_whose_clippy_is_satisfied_runs_only_companions_its_row_names() {
    let trimmed = |companions: Value, evidence: bool| {
        let mut plan = v11();
        plan["schema_version"] = json!(15);
        let cell = index_of(&plan, "cells", |cell| cell["gate"] == "lint" && cell["execution"] == "execute");
        let (package, environment) =
            (plan["cells"][cell]["package"].as_str().unwrap().to_owned(), plan["cells"][cell]["environment"].as_str().unwrap().to_owned());
        row(&mut plan, &package, &environment, "lint")["coverage"]["companions"] = json!(["guard", "sweep"]);
        let cell = plan["cells"][cell].as_object_mut().unwrap();
        cell.insert("companions".into(), companions);
        cell.insert("target_kinds".into(), json!([]));
        cell.insert("companions_only".into(), json!(true));
        if evidence {
            cell.insert("clippy_evidence".into(), json!({"outcome": "pass"}));
        }
        plan
    };
    let guard = json!([{"name": "guard"}]);
    read(&trimmed(guard.clone(), true)).expect("Clippy is proved, and one companion is left");
    for (case, plan) in [
        ("a companion the row does not name", trimmed(json!([{"name": "other"}]), true)),
        ("no evidence for Clippy", trimmed(guard, false)),
    ] {
        match read(&plan) {
            Err(EvidenceError::InvalidInput(message)) => assert!(message.contains("differs from the cell's reporting"), "{case}: {message}"),
            other => panic!("{case}: expected a refusal, got {other:?}"),
        }
    }
}
