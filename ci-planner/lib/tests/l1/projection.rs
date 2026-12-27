//! L1 tests for `ci_planner::projection`.
//!
//! Synthetic plans pin each projection rule; the frozen reference corpus pins
//! byte parity of the legacy projection and of the recomputed plan fields.

use std::collections::BTreeSet;

use ci_planner::PlanError;
use ci_planner::doc::{Json, Object, canonical, compact};
use ci_planner::projection::{
    ROW_SET_NAMES, area_records, area_slug, attach_rows, build_owner_matrix, build_slices,
    classify_preflight, enforce_output_budgets, estimate_jobs, fresh_output_guard_demand,
    guard_owner_accounting, legacy_scope_document, outcome_fields, project_workflow, row_sets,
    runs_cargo,
};
use ci_planner::tables::{AREA_ROW_SET_BUDGET, MATRIX_LIMIT, TOTAL_ROW_SET_BUDGET};
use evidence_client::plan_contract::{PolicyDate, load_document};

fn load(text: &str) -> Json {
    load_document(text.as_bytes()).expect("test JSON loads")
}

fn object(text: &str) -> Object {
    load(text).as_object().expect("an object").clone()
}

fn objects(text: &str) -> Vec<Object> {
    load(text)
        .as_array()
        .expect("an array")
        .iter()
        .map(|item| item.as_object().expect("an object").clone())
        .collect()
}

fn runtime(error: PlanError) -> String {
    match error {
        PlanError::Runtime(message) => message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

/// The four-environment table the reference's tests use, reduced to the
/// members the projection reads.
const ENVIRONMENTS: &str = r#"[
  {"name":"ubuntu-latest","runner":"ubuntu-latest","capabilities":{"archive_only":false},
   "build":{"executes":["ubuntu-latest","wsl2-ubuntu"]}},
  {"name":"windows-latest","runner":"windows-latest","capabilities":{"archive_only":false},
   "build":{"executes":["windows-latest"]}},
  {"name":"macos-latest","runner":"macos-latest","capabilities":{"archive_only":false},
   "build":{"executes":["macos-latest"]}},
  {"name":"wsl2-ubuntu","runner":"windows-latest","capabilities":{"archive_only":true},"build":{}}
]"#;

fn environments() -> Vec<Object> {
    objects(ENVIRONMENTS)
}

fn cell(package: &str, area: &str, environment: &str, gate: &str, execution: &str) -> Object {
    let state = match execution {
        "execute" => "pending",
        "reuse" => "reused",
        _ => "omitted",
    };
    object(&format!(
        r#"{{"package":"{package}","area":"{area}","environment":"{environment}","gate":"{gate}",
            "execution":"{execution}","state":"{state}","evidence":"refs/notes/ci-local/{environment}"}}"#
    ))
}

/// A plan carrying exactly the members the projection reads.
fn plan(areas: &[&str], cells: Vec<Object>) -> Object {
    let mut plan = object(&format!(
        r#"{{"schema_version":10,"environments":{ENVIRONMENTS},"builds":[],"packages":[],
            "source_packages":[],"reverse_dependencies":[],"full_scope":false,"full_scope_gates":[],
            "change_class":"package","preflight_os":["ubuntu-latest"],"preflight_reason":"r",
            "job_estimate":0,"evidence_rejections":[],
            "flags":{{"claudine":false,"darkmatter":false,"sniff":false,"playa":false,"area_drift":false}}}}"#
    ));
    let records: Vec<Json> = areas
        .iter()
        .map(|area| {
            load(&format!(
                r#"{{"area":"{area}","selection_reason":"s","packages":[],"execution_path":"rows"}}"#
            ))
        })
        .collect();
    plan.insert("areas", records);
    plan.insert(
        "cells",
        Json::Array(cells.into_iter().map(Json::Object).collect()),
    );
    plan
}

fn package_record(package: &str, area: &str, gates: &[&str], tiers: &[&str]) -> Json {
    let list = |items: &[&str]| compact(&ci_planner::doc::strings(items));
    load(&format!(
        r#"{{"package":"{package}","area":"{area}","gates":{},"tiers":{},"l2_backends":[],"companion_suites":[]}}"#,
        list(gates),
        list(tiers)
    ))
}

fn row_packages(rows: &Object, area: &str) -> BTreeSet<String> {
    let document = rows.get(area).and_then(Json::as_object).expect("area rows");
    ROW_SET_NAMES
        .iter()
        .flat_map(|name| {
            document
                .get(name)
                .and_then(Json::as_array)
                .expect("row set")
                .iter()
        })
        .map(|row| {
            row.as_object()
                .unwrap()
                .get("package")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

fn rows_of<'a>(rows: &'a Object, area: &str, set: &str) -> Vec<&'a Object> {
    rows.get(area)
        .and_then(Json::as_object)
        .and_then(|document| document.get(set))
        .and_then(Json::as_array)
        .expect("row set")
        .iter()
        .map(|row| row.as_object().unwrap())
        .collect()
}

fn keys(object: &Object) -> Vec<String> {
    object.keys().map(|key| key.to_string_lossy()).collect()
}

// --- rows -------------------------------------------------------------------

#[test]
fn row_sets_partition_executing_cells_into_the_four_sets() {
    let rows = row_sets(&plan(
        &["alpha"],
        vec![
            cell("a", "alpha", "ubuntu-latest", "L1", "execute"),
            cell("a", "alpha", "macos-latest", "L2", "execute"),
            cell("a", "alpha", "ubuntu-latest", "browser", "execute"),
            cell("a", "alpha", "ubuntu-latest", "check", "execute"),
            cell("a", "alpha", "ubuntu-latest", "lint", "execute"),
            cell("a", "alpha", "wsl2-ubuntu", "L1", "execute"),
        ],
    ))
    .unwrap();
    let document = rows.get("alpha").and_then(Json::as_object).unwrap();
    assert_eq!(
        keys(document),
        [
            "test",
            "check",
            "lint",
            "wsl",
            "has_test_rows",
            "has_check_rows",
            "has_lint_rows",
            "has_wsl_rows"
        ]
    );
    let gates = |set: &str| -> Vec<String> {
        rows_of(&rows, "alpha", set)
            .iter()
            .map(|row| {
                format!(
                    "{}@{}",
                    row.get("gate").unwrap().as_str().unwrap(),
                    row.get("environment").unwrap().as_str().unwrap()
                )
            })
            .collect()
    };
    assert_eq!(
        gates("test"),
        [
            "L1@ubuntu-latest",
            "L2@macos-latest",
            "browser@ubuntu-latest"
        ]
    );
    assert_eq!(gates("check"), ["check@ubuntu-latest"]);
    assert_eq!(gates("lint"), ["lint@ubuntu-latest"]);
    assert_eq!(gates("wsl"), ["L1@wsl2-ubuntu"]);
    let wsl = rows_of(&rows, "alpha", "wsl")[0];
    assert_eq!(keys(wsl), ["package", "gate", "environment", "runner"]);
    assert_eq!(wsl.get("runner").unwrap().as_str(), Some("windows-latest"));
}

#[test]
fn row_sets_emit_no_row_for_work_that_does_not_execute() {
    let mut prohibited = cell("a", "alpha", "macos-latest", "L1", "omit");
    prohibited.insert("state", "prohibited");
    let rows = row_sets(&plan(
        &["alpha"],
        vec![
            cell("a", "alpha", "ubuntu-latest", "L1", "reuse"),
            cell("a", "alpha", "windows-latest", "L1", "omit"),
            prohibited,
        ],
    ))
    .unwrap();
    let document = rows.get("alpha").and_then(Json::as_object).unwrap();
    for name in ROW_SET_NAMES {
        assert_eq!(
            document.get(name).unwrap().as_array().unwrap().len(),
            0,
            "{name}"
        );
        assert_eq!(
            document.get(&format!("has_{name}_rows")).unwrap().as_bool(),
            Some(false)
        );
    }
}

#[test]
fn row_sets_list_an_all_reused_area_so_it_keeps_its_audit() {
    let rows = row_sets(&plan(
        &["alpha", "beta"],
        vec![
            cell("a", "alpha", "ubuntu-latest", "L1", "reuse"),
            cell("a", "alpha", "ubuntu-latest", "lint", "execute"),
        ],
    ))
    .unwrap();
    assert_eq!(keys(&rows), ["alpha", "beta"]);
    assert!(rows_of(&rows, "alpha", "test").is_empty());
    assert_eq!(
        row_packages(&rows, "alpha"),
        BTreeSet::from(["a".to_owned()])
    );
    assert!(row_packages(&rows, "beta").is_empty());
}

#[test]
fn row_sets_sort_each_set_by_package_gate_and_environment() {
    let rows = row_sets(&plan(
        &["alpha"],
        vec![
            cell("b", "alpha", "ubuntu-latest", "L1", "execute"),
            cell("a", "alpha", "windows-latest", "L1", "execute"),
            cell("a", "alpha", "macos-latest", "L2", "execute"),
            cell("a", "alpha", "macos-latest", "L1", "execute"),
        ],
    ))
    .unwrap();
    let order: Vec<String> = rows_of(&rows, "alpha", "test")
        .iter()
        .map(|row| {
            ["package", "gate", "environment"]
                .map(|key| row.get(key).unwrap().as_str().unwrap())
                .join("/")
        })
        .collect();
    assert_eq!(
        order,
        [
            "a/L1/macos-latest",
            "a/L1/windows-latest",
            "a/L2/macos-latest",
            "b/L1/ubuntu-latest"
        ]
    );
}

#[test]
fn row_sets_skip_a_cell_whose_area_the_plan_does_not_list() {
    let rows = row_sets(&plan(
        &["alpha"],
        vec![cell("x", "ghost", "ubuntu-latest", "L1", "execute")],
    ))
    .unwrap();
    assert_eq!(keys(&rows), ["alpha"]);
    assert!(row_packages(&rows, "alpha").is_empty());
}

#[test]
fn row_sets_fall_back_to_the_environment_name_for_an_unknown_runner() {
    let rows = row_sets(&plan(
        &["alpha"],
        vec![cell("a", "alpha", "freebsd", "L1", "execute")],
    ))
    .unwrap();
    assert_eq!(
        rows_of(&rows, "alpha", "test")[0]
            .get("runner")
            .unwrap()
            .as_str(),
        Some("freebsd")
    );
}

#[test]
fn row_sets_refuse_a_plan_without_cells_by_name() {
    let mut bad = plan(&["alpha"], Vec::new());
    bad.remove("cells");
    assert_eq!(runtime(row_sets(&bad).unwrap_err()), "KeyError: 'cells'");
}

#[test]
fn row_sets_refuse_a_cell_without_an_execution_by_name() {
    let mut broken = cell("a", "alpha", "ubuntu-latest", "L1", "execute");
    broken.remove("execution");
    assert_eq!(
        runtime(row_sets(&plan(&["alpha"], vec![broken])).unwrap_err()),
        "KeyError: 'execution'"
    );
}

fn row(package: &str) -> Json {
    load(&format!(
        r#"{{"package":"{package}","gate":"L1","environment":"ubuntu-latest","runner":"ubuntu-latest"}}"#
    ))
}

fn area_rows(test: Vec<Json>) -> Json {
    let mut document = Object::new();
    document.insert("test", test);
    for name in ["check", "lint", "wsl"] {
        document.insert(name, Json::Array(Vec::new()));
    }
    Json::Object(document)
}

#[test]
fn an_over_limit_row_set_is_refused_with_a_named_error() {
    let mut rows = Object::new();
    rows.insert(
        "huge",
        area_rows(
            (0..=MATRIX_LIMIT)
                .map(|index| row(&format!("p{index}")))
                .collect(),
        ),
    );
    let message = runtime(enforce_output_budgets(&rows).unwrap_err());
    assert_eq!(
        message,
        "area 'huge' dispatches 257 test rows, over GitHub's 256-job matrix ceiling; \
         the area must be split before it can be scheduled"
    );
    assert_eq!(
        rows.get("huge")
            .unwrap()
            .as_object()
            .unwrap()
            .get("test")
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        MATRIX_LIMIT + 1
    );
}

#[test]
fn a_full_matrix_of_rows_reaches_the_byte_budget_before_the_matrix_ceiling() {
    let mut rows = Object::new();
    rows.insert(
        "full",
        area_rows(
            (0..MATRIX_LIMIT)
                .map(|index| row(&format!("p{index}")))
                .collect(),
        ),
    );
    let message = runtime(enforce_output_budgets(&rows).unwrap_err());
    assert!(message.starts_with("area 'full' serializes "), "{message}");
}

#[test]
fn an_oversized_area_payload_is_refused_with_a_named_error() {
    let mut rows = Object::new();
    rows.insert(
        "huge",
        area_rows(vec![row(&"a".repeat(AREA_ROW_SET_BUDGET + 1024))]),
    );
    let size = canonical(rows.get("huge").unwrap()).len();
    assert!(size > AREA_ROW_SET_BUDGET);
    assert_eq!(
        runtime(enforce_output_budgets(&rows).unwrap_err()),
        format!(
            "area 'huge' serializes {size} bytes of dispatch rows, over the 16384-byte per-area output budget; \
             the rows are refused whole rather than truncated"
        )
    );
}

#[test]
fn the_first_sorted_area_over_budget_is_the_one_named() {
    let mut rows = Object::new();
    rows.insert(
        "zeta",
        area_rows(
            (0..=MATRIX_LIMIT)
                .map(|index| row(&format!("p{index}")))
                .collect(),
        ),
    );
    rows.insert(
        "alpha",
        area_rows(vec![row(&"a".repeat(AREA_ROW_SET_BUDGET))]),
    );
    assert!(
        runtime(enforce_output_budgets(&rows).unwrap_err()).starts_with("area 'alpha' serializes")
    );
}

fn many_areas(count: usize, bytes_per_area: usize) -> Object {
    let mut rows = Object::new();
    for index in 0..count {
        rows.insert(
            &format!("area-{index:03}"),
            area_rows(vec![row(&"p".repeat(bytes_per_area))]),
        );
    }
    rows
}

#[test]
fn the_combined_output_budget_refuses_many_small_areas() {
    let per_area = AREA_ROW_SET_BUDGET - 1024;
    let mut areas = 1;
    while canonical(&Json::Object(many_areas(areas, per_area))).len() <= TOTAL_ROW_SET_BUDGET {
        areas += 1;
    }
    enforce_output_budgets(&many_areas(areas - 1, per_area)).unwrap();

    let rows = many_areas(areas, per_area);
    let total = canonical(&Json::Object(rows.clone())).len();
    assert_eq!(
        runtime(enforce_output_budgets(&rows).unwrap_err()),
        format!(
            "the plan serializes {total} bytes of dispatch rows across {areas} areas, over the 524288-byte scope \
             output budget; the rows are refused whole rather than truncated"
        )
    );
    assert_eq!(rows.len(), areas);
}

#[test]
fn attach_rows_refuses_over_budget_rows_instead_of_returning_them() {
    let cells = (0..=MATRIX_LIMIT)
        .map(|index| {
            cell(
                &format!("p{index:03}"),
                "alpha",
                "ubuntu-latest",
                "L1",
                "execute",
            )
        })
        .collect();
    let message = runtime(attach_rows(&plan(&["alpha"], cells)).unwrap_err());
    assert!(message.contains("256-job matrix ceiling"), "{message}");
}

#[test]
fn attach_rows_returns_the_row_sets_of_a_plan_within_budget() {
    let within = plan(
        &["alpha"],
        vec![cell("a", "alpha", "ubuntu-latest", "L1", "execute")],
    );
    assert_eq!(attach_rows(&within).unwrap(), row_sets(&within).unwrap());
}

// --- outcome fields ----------------------------------------------------------

#[test]
fn estimate_jobs_counts_two_for_an_archive_only_cell_and_one_otherwise() {
    // lint + bench check + L1 on three native environments + L1 in the WSL2
    // guest (two jobs) + L2 on Linux and macOS; the gap cells launch nothing.
    let mut cells = vec![
        cell("a", "a", "ubuntu-latest", "lint", "execute"),
        cell("a", "a", "ubuntu-latest", "check", "execute"),
        cell("a", "a", "wsl2-ubuntu", "L2", "omit"),
        cell("a", "a", "windows-latest", "L2", "omit"),
    ];
    for environment in [
        "ubuntu-latest",
        "windows-latest",
        "macos-latest",
        "wsl2-ubuntu",
    ] {
        cells.push(cell("a", "a", environment, "L1", "execute"));
    }
    for environment in ["ubuntu-latest", "macos-latest"] {
        cells.push(cell("a", "a", environment, "L2", "execute"));
    }
    assert_eq!(
        estimate_jobs(&cells, &environments()).unwrap(),
        1 + 1 + 3 + 2 + 2
    );
}

#[test]
fn estimate_jobs_counts_nothing_for_a_reused_cell() {
    let cells = vec![
        cell("a", "a", "wsl2-ubuntu", "L1", "reuse"),
        cell("a", "a", "ubuntu-latest", "L1", "reuse"),
    ];
    assert_eq!(estimate_jobs(&cells, &environments()).unwrap(), 0);
}

#[test]
fn estimate_jobs_refuses_an_environment_without_the_archive_only_capability() {
    let mut table = environments();
    table[0].insert("capabilities", Json::Object(Object::new()));
    assert_eq!(
        runtime(estimate_jobs(&[], &table).unwrap_err()),
        "KeyError: 'archive_only'"
    );
}

fn gating() -> Vec<Object> {
    vec![
        package_record("a", "a", &["test"], &["L1"])
            .as_object()
            .unwrap()
            .clone(),
    ]
}

#[test]
fn a_documentation_only_change_expands_no_preflight_job() {
    let (class, os, reason) = classify_preflight(&[], &[], false, &environments()).unwrap();
    assert_eq!(class, "documentation");
    assert!(os.is_empty());
    assert_eq!(
        reason,
        "no build/test packages affected; there is no fan-out to bootstrap"
    );
}

#[test]
fn a_package_change_preflights_runners_and_the_producers_compiling_for_them() {
    let cells = vec![
        cell("a", "a", "macos-latest", "L1", "execute"),
        cell("a", "a", "wsl2-ubuntu", "L1", "execute"),
        cell("a", "a", "windows-latest", "L1", "reuse"),
    ];
    let (class, os, reason) =
        classify_preflight(&cells, &gating(), false, &environments()).unwrap();
    assert_eq!(class, "package");
    assert_eq!(os, ["macos-latest", "ubuntu-latest", "windows-latest"]);
    assert_eq!(
        reason,
        "package-local change across 1 package(s); preflight covers the scope host plus the runner OS hosting \
         each package's required environments and the producers compiling for them"
    );
}

#[test]
fn a_package_change_keeps_the_scope_host_when_nothing_executes() {
    let cells = vec![cell("a", "a", "macos-latest", "L1", "reuse")];
    let (_, os, _) = classify_preflight(&cells, &gating(), false, &environments()).unwrap();
    assert_eq!(os, ["ubuntu-latest"]);
}

#[test]
fn a_test_cell_without_a_producer_adds_only_its_runner() {
    let mut table = environments();
    table.retain(|environment| environment.get("name").unwrap().as_str() != Some("ubuntu-latest"));
    let cells = vec![cell("a", "a", "wsl2-ubuntu", "L1", "execute")];
    let (_, os, _) = classify_preflight(&cells, &gating(), false, &table).unwrap();
    assert_eq!(os, ["ubuntu-latest", "windows-latest"]);
}

#[test]
fn a_lint_cell_preflights_no_producer() {
    let mut table = environments();
    table[0].insert("runner", "linux-builder");
    let cells = vec![cell("a", "a", "macos-latest", "lint", "execute")];
    let (_, os, _) = classify_preflight(&cells, &gating(), false, &table).unwrap();
    assert_eq!(os, ["macos-latest", "ubuntu-latest"]);
}

/// `cell` as a `companions_only` cell carrying `companions`, each a
/// maintenance attachment when its flag is set.
fn companion_only(mut cell: Object, companions: &[(&str, bool)]) -> Object {
    cell.insert("companions_only", true);
    let records: Vec<Json> = companions
        .iter()
        .map(|(name, maintenance)| {
            let attachment = if *maintenance {
                r#","maintenance":{"cases":[],"inputs":["scripts/sweep.sh"]}"#
            } else {
                ""
            };
            load(&format!(r#"{{"name":"{name}","recipe":"r"{attachment}}}"#))
        })
        .collect();
    cell.insert("companions", records);
    cell
}

#[test]
fn only_a_cell_with_cargo_work_runs_cargo() {
    let sweep = [("sweep", true)];
    assert!(runs_cargo(&cell("a", "a", "ubuntu-latest", "L1", "execute")));
    assert!(runs_cargo(&cell("a", "a", "ubuntu-latest", "lint", "execute")));
    assert!(!runs_cargo(&companion_only(cell("a", "a", "macos-latest", "L1", "execute"), &sweep)));
    assert!(!runs_cargo(&companion_only(cell("a", "a", "ubuntu-latest", "lint", "execute"), &sweep)));
    // The archive-path guard compiles and runs a nextest binary.
    assert!(runs_cargo(&companion_only(
        cell("a", "a", "ubuntu-latest", "lint", "execute"),
        &[("archive-path-guard", false)]
    )));
    assert!(runs_cargo(&companion_only(
        cell("a", "a", "ubuntu-latest", "lint", "execute"),
        &[("archive-path-guard", false), ("sweep", true)]
    )));
}

#[test]
fn a_companion_only_test_cell_preflights_neither_its_runner_nor_a_producer() {
    let sweep = [("sweep", true)];
    let cells = vec![
        companion_only(cell("a", "a", "macos-latest", "L1", "execute"), &sweep),
        companion_only(cell("a", "a", "wsl2-ubuntu", "L1", "execute"), &sweep),
    ];
    let (class, os, _) = classify_preflight(&cells, &gating(), false, &environments()).unwrap();
    assert_eq!(class, "package");
    assert_eq!(os, ["ubuntu-latest"], "a Bash-only row verifies no Rust toolchain anywhere");
}

#[test]
fn a_guard_only_lint_cell_keeps_its_preflight_and_a_maintenance_only_one_drops_it() {
    let guard = vec![companion_only(
        cell("a", "a", "macos-latest", "lint", "execute"),
        &[("archive-path-guard", false)],
    )];
    let (_, os, _) = classify_preflight(&guard, &gating(), false, &environments()).unwrap();
    assert_eq!(os, ["macos-latest", "ubuntu-latest"]);
    let maintenance = vec![companion_only(
        cell("a", "a", "macos-latest", "lint", "execute"),
        &[("sweep", true)],
    )];
    let (_, os, _) = classify_preflight(&maintenance, &gating(), false, &environments()).unwrap();
    assert_eq!(os, ["ubuntu-latest"]);
}

#[test]
fn estimate_jobs_counts_one_job_for_a_companion_only_guest_cell() {
    let cells = vec![
        companion_only(cell("a", "a", "wsl2-ubuntu", "L1", "execute"), &[("sweep", true)]),
        cell("b", "b", "wsl2-ubuntu", "L1", "execute"),
    ];
    assert_eq!(
        estimate_jobs(&cells, &environments()).unwrap(),
        1 + 2,
        "the Bash-only guest needs no Linux archive builder"
    );
}

#[test]
fn a_full_scope_request_preflights_every_scheduled_runner() {
    let (class, os, reason) = classify_preflight(&[], &[], true, &environments()).unwrap();
    assert_eq!(class, "full");
    assert_eq!(os, ["macos-latest", "ubuntu-latest", "windows-latest"]);
    assert_eq!(
        reason,
        "explicit full-scope request selects every scheduled runner OS"
    );
}

#[test]
fn outcome_fields_derive_every_cell_function_in_the_reference_order() {
    let mut gap = cell("a", "a", "windows-latest", "L2", "omit");
    gap.insert("state", "accepted-gap");
    gap.insert(
        "gap",
        object(r#"{"capability":"tmux","reason":"no Windows port"}"#),
    );
    let mut prohibited = cell("a", "a", "wsl2-ubuntu", "L1", "omit");
    prohibited.insert("state", "prohibited");
    let cells = vec![
        cell("a", "a", "ubuntu-latest", "L1", "execute"),
        cell("a", "a", "macos-latest", "L1", "reuse"),
        gap,
        prohibited,
    ];
    let fields = outcome_fields(
        &cells,
        &gating(),
        false,
        &environments(),
        &["late".to_owned()],
    )
    .unwrap();
    assert_eq!(
        compact(&Json::Object(fields)),
        concat!(
            r#"{"change_class":"package","accepted_evidence":["refs/notes/ci-local/macos-latest"],"#,
            r#""evidence_rejections":["late"],"#,
            r#""policy_gaps":[{"package":"a","area":"a","environment":"windows-latest","gate":"L2","#,
            r#""capability":"tmux","reason":"no Windows port"}],"#,
            r#""prohibited_cells":["a/wsl2-ubuntu/L1"],"job_estimate":1,"preflight_os":["ubuntu-latest"],"#,
            r#""preflight_reason":"package-local change across 1 package(s); preflight covers the scope host "#,
            r#"plus the runner OS hosting each package's required environments and the producers compiling "#,
            r#"for them"}"#
        )
    );
}

#[test]
fn outcome_fields_refuse_a_reused_cell_without_evidence() {
    let mut reused = cell("a", "a", "macos-latest", "L1", "reuse");
    reused.remove("evidence");
    assert_eq!(
        runtime(outcome_fields(&[reused], &[], false, &environments(), &[]).unwrap_err()),
        "KeyError: 'evidence'"
    );
}

fn records(entries: &[(&str, &str)]) -> Vec<Object> {
    entries
        .iter()
        .map(|(package, area)| {
            package_record(package, area, &["test"], &["L1"])
                .as_object()
                .unwrap()
                .clone()
        })
        .collect()
}

fn names(items: &[&str]) -> BTreeSet<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn area_records_group_sort_and_state_the_row_path() {
    let entries = records(&[
        ("beta-app", "beta"),
        ("alpha-core", "alpha"),
        ("nested-core", "alpha/nested"),
        ("alpha-cli", "alpha"),
    ]);
    let areas = area_records(&entries, false, &names(&[]), &names(&[]), &names(&[]), &names(&[])).unwrap();
    assert_eq!(
        compact(&Json::Array(areas.into_iter().map(Json::Object).collect())),
        concat!(
            r#"[{"area":"alpha","selection_reason":"source change in package(s) alpha-cli, alpha-core","#,
            r#""packages":["alpha-cli","alpha-core"],"execution_path":"rows"},"#,
            r#"{"area":"alpha/nested","selection_reason":"source change in package(s) nested-core","#,
            r#""packages":["nested-core"],"execution_path":"rows"},"#,
            r#"{"area":"beta","selection_reason":"source change in package(s) beta-app","#,
            r#""packages":["beta-app"],"execution_path":"rows"}]"#
        )
    );
}

#[test]
fn an_area_only_test_code_selects_says_so() {
    let reason = |owners: &[&str], readers: &[&str], test_code: &[&str]| {
        let entries = records(&[("b", "x"), ("a", "x")]);
        let areas = area_records(&entries, false, &names(owners), &names(readers), &names(test_code), &names(&[])).unwrap();
        areas[0].get("selection_reason").unwrap().as_str().unwrap().to_owned()
    };
    assert_eq!(reason(&[], &[], &["a", "b"]), "changed test code of package(s) a, b");
    assert_eq!(reason(&["a"], &[], &["b"]), "changed suite input, test input, or test code of package(s) a, b");
    assert_eq!(reason(&[], &["a"], &["a", "b"]), "changed test code of package(s) a, b");
    assert_eq!(reason(&[], &[], &["b"]), "source change in package(s) a, b", "`a` changed its source");
}

#[test]
fn area_records_name_why_an_area_was_selected() {
    let reason = |members: &[(&str, &str)],
                  owners: &[&str],
                  readers: &[&str],
                  candidates: &[&str],
                  full: bool| {
        let areas = area_records(
            &records(members),
            full,
            &names(owners),
            &names(readers),
            &names(&[]),
            &names(candidates),
        )
        .unwrap();
        areas[0]
            .get("selection_reason")
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    };
    let two = [("b", "x"), ("a", "x")];
    assert_eq!(
        reason(&two, &[], &[], &[], true),
        "explicit full-scope request"
    );
    assert_eq!(
        reason(&two, &["a", "b"], &[], &["a", "b"], false),
        "release candidate package(s) a, b"
    );
    assert_eq!(
        reason(&two, &["a", "b"], &["a"], &["a"], false),
        "changed suite input owned by package(s) a, b"
    );
    assert_eq!(
        reason(&two, &[], &["a", "b"], &[], false),
        "changed test input read by package(s) a, b"
    );
    assert_eq!(
        reason(&two, &["a"], &["b"], &[], false),
        "changed suite or test input of package(s) a, b"
    );
    assert_eq!(
        reason(&two, &["a"], &[], &[], false),
        "source change in package(s) a, b"
    );
}

// --- build owners and the fresh-output guard ---------------------------------

fn reporting_fixture() -> Object {
    object(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"
    ))
}

/// The v11 fixture as a generation that states no reporting facts.
fn older(version: u64) -> Object {
    let mut plan = reporting_fixture();
    for name in [
        "reporting_environments",
        "reporting_requirements",
        "fresh_output_guards",
    ] {
        plan.remove(name);
    }
    let packages: Vec<Json> = plan
        .get("packages")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| {
            entry
                .as_object()
                .unwrap()
                .get("reporting_only")
                .and_then(Json::as_bool)
                != Some(true)
        })
        .cloned()
        .collect();
    plan.insert("packages", packages);
    plan.insert("schema_version", version);
    plan
}

/// The v11 fixture with its macOS builds pruned, as reusing every macOS test
/// prunes them: macOS still runs the guard, now as a guard-only owner.
fn macos_reused() -> Object {
    let mut plan = reporting_fixture();
    let builds: Vec<Json> = plan
        .get("builds")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter(|build| {
            build.as_object().unwrap().get("producer").unwrap().as_str() != Some("macos-latest")
        })
        .cloned()
        .collect();
    plan.insert("builds", builds);
    plan
}

fn owners_by_name(plan: &Object) -> Vec<(String, Object)> {
    build_owner_matrix(plan)
        .unwrap()
        .into_iter()
        .map(|owner| {
            (
                owner
                    .get("environment")
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned(),
                owner,
            )
        })
        .collect()
}

#[test]
fn a_version_11_plan_states_its_guard_demand() {
    let plan = reporting_fixture();
    let demand = fresh_output_guard_demand(&plan).unwrap();
    assert_eq!(
        canonical(&Json::Array(demand.into_iter().map(Json::Object).collect())),
        canonical(plan.get("fresh_output_guards").unwrap())
    );
}

#[test]
fn a_version_9_plan_states_its_guard_demand() {
    let plan = object(include_str!(
        "../../../../scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json"
    ));
    let demand = fresh_output_guard_demand(&plan).unwrap();
    assert_eq!(
        canonical(&Json::Array(demand.into_iter().map(Json::Object).collect())),
        canonical(plan.get("fresh_output_guards").unwrap())
    );
}

#[test]
fn an_empty_version_11_selection_schedules_no_guard() {
    let mut plan = reporting_fixture();
    plan.insert("fresh_output_guards", Json::Array(Vec::new()));
    assert!(fresh_output_guard_demand(&plan).unwrap().is_empty());
}

#[test]
fn an_older_plan_selects_every_producer_its_schematic_cells_need() {
    for version in [10, 8, 7] {
        let plan = older(version);
        let demand = fresh_output_guard_demand(&plan).unwrap();
        assert_eq!(
            compact(&Json::Array(demand.into_iter().map(Json::Object).collect())),
            r#"[{"producer":"macos-latest","native":[]},{"producer":"ubuntu-latest","native":["libssl-dev"]}]"#,
            "version {version}"
        );
    }
}

#[test]
fn an_older_plan_without_schematic_cells_schedules_no_guard() {
    let mut plan = older(10);
    let cells: Vec<Json> = plan
        .get("cells")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter(|cell| {
            cell.as_object().unwrap().get("package").unwrap().as_str() != Some("schematic-gen")
        })
        .cloned()
        .collect();
    plan.insert("cells", cells);
    assert!(fresh_output_guard_demand(&plan).unwrap().is_empty());
}

#[test]
fn an_older_plan_demands_no_guard_for_a_companion_only_schematic_cell() {
    let mut plan = older(10);
    let cells: Vec<Json> = plan
        .get("cells")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let cell = entry.as_object().unwrap().clone();
            if cell.get("package").unwrap().as_str() == Some("schematic-gen") {
                Json::Object(companion_only(cell, &[("sweep", true)]))
            } else {
                Json::Object(cell)
            }
        })
        .collect();
    plan.insert("cells", cells);
    assert!(
        fresh_output_guard_demand(&plan).unwrap().is_empty(),
        "a companion-only cell compiles nothing on any producer"
    );
}

#[test]
fn an_unknown_generation_states_no_guard_rule() {
    let mut plan = reporting_fixture();
    plan.insert("schema_version", 16u64);
    assert_eq!(
        runtime(fresh_output_guard_demand(&plan).unwrap_err()),
        "resolved plan version 16 states no fresh-output guard rule"
    );
    plan.insert("schema_version", "11");
    assert_eq!(
        runtime(fresh_output_guard_demand(&plan).unwrap_err()),
        "resolved plan version '11' states no fresh-output guard rule"
    );
}

#[test]
fn a_reused_schematic_producer_keeps_a_guard_only_owner() {
    let plan = macos_reused();
    let owners = owners_by_name(&plan);
    let macos = &owners
        .iter()
        .find(|(name, _)| name == "macos-latest")
        .unwrap()
        .1;
    assert_eq!(
        compact(&Json::Object(macos.clone())),
        r#"{"environment":"macos-latest","runner":"macos-latest","packages":[],"builds":[],"fresh_output_guard":true,"native":[]}"#
    );
}

#[test]
fn a_guard_plus_build_owner_is_one_owner_with_the_union_of_its_natives() {
    let owners = owners_by_name(&reporting_fixture());
    assert_eq!(
        owners
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["macos-latest", "ubuntu-latest"]
    );
    let ubuntu = &owners[1].1;
    assert_eq!(
        keys(ubuntu),
        [
            "environment",
            "runner",
            "packages",
            "builds",
            "fresh_output_guard",
            "native"
        ]
    );
    assert_eq!(
        ubuntu.get("fresh_output_guard").unwrap().as_bool(),
        Some(true)
    );
    assert!(
        ubuntu
            .get("packages")
            .unwrap()
            .as_array()
            .unwrap()
            .contains(&Json::string("schematic-gen"))
    );
    assert!(
        ubuntu
            .get("native")
            .unwrap()
            .as_array()
            .unwrap()
            .contains(&Json::string("libssl-dev"))
    );
    let builds: Vec<String> = ubuntu
        .get("builds")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|build| {
            build
                .as_object()
                .unwrap()
                .get("package")
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
    let mut sorted = builds.clone();
    sorted.sort();
    assert_eq!(builds, sorted);
}

#[test]
fn guard_owner_accounting_counts_each_guard_only_owner_once() {
    let plan = macos_reused();
    let estimate = plan.get("job_estimate").unwrap().as_u64().unwrap();
    let fields = guard_owner_accounting(&plan).unwrap();
    assert_eq!(keys(&fields), ["job_estimate", "preflight_os"]);
    assert_eq!(
        fields.get("job_estimate").unwrap().as_u64(),
        Some(estimate + 1)
    );
    assert!(
        fields
            .get("preflight_os")
            .unwrap()
            .as_array()
            .unwrap()
            .contains(&Json::string("macos-latest"))
    );
}

#[test]
fn guard_owner_accounting_is_empty_without_a_guard_only_owner() {
    assert!(
        guard_owner_accounting(&reporting_fixture())
            .unwrap()
            .is_empty(),
        "both guard owners also build"
    );
    let mut plan = macos_reused();
    plan.insert("fresh_output_guards", Json::Array(Vec::new()));
    assert!(guard_owner_accounting(&plan).unwrap().is_empty());
}

#[test]
fn an_empty_selection_schedules_no_owner() {
    for version in [10u64, 11] {
        let mut empty = plan(&[], Vec::new());
        empty.insert("schema_version", version);
        empty.insert("fresh_output_guards", Json::Array(Vec::new()));
        assert!(
            build_owner_matrix(&empty).unwrap().is_empty(),
            "version {version}"
        );
    }
}

#[test]
fn an_older_plan_whose_schematic_builds_were_pruned_keeps_guard_only_owners() {
    let mut plan = older(10);
    let builds: Vec<Json> = plan
        .get("builds")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .filter(|build| {
            build.as_object().unwrap().get("package").unwrap().as_str() != Some("schematic-gen")
        })
        .cloned()
        .collect();
    plan.insert("builds", builds);
    let owners = owners_by_name(&plan);
    assert_eq!(
        owners
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["macos-latest", "ubuntu-latest"]
    );
    assert!(
        owners
            .iter()
            .all(|(_, owner)| owner.get("fresh_output_guard").unwrap().as_bool() == Some(true))
    );
}

#[test]
fn build_slices_list_every_owner_build_sorted_by_artifact() {
    let owners = build_owner_matrix(&reporting_fixture()).unwrap();
    let slices = build_slices(&owners).unwrap();
    let artifacts: Vec<&str> = slices
        .iter()
        .map(|slice| slice.get("artifact").unwrap().as_str().unwrap())
        .collect();
    let mut sorted = artifacts.clone();
    sorted.sort();
    assert_eq!(artifacts, sorted);
    assert_eq!(slices.len(), 4);
    assert!(
        slices.iter().all(
            |slice| slice.get("producer").unwrap().as_str() == Some("ubuntu-latest")
                || slice.get("package").unwrap().as_str() == Some("alpha")
        )
    );
    assert_eq!(
        keys(&slices[0]),
        [
            "artifact",
            "key",
            "package",
            "producer",
            "runner",
            "consumers",
            "compatible_environments",
            "native"
        ]
    );
}

#[test]
fn build_owner_matrix_refuses_a_plan_without_builds_by_name() {
    let mut plan = reporting_fixture();
    plan.remove("builds");
    assert_eq!(
        runtime(build_owner_matrix(&plan).unwrap_err()),
        "KeyError: 'builds'"
    );
}

// --- the legacy scope document ----------------------------------------------

#[test]
fn a_nested_area_slug_is_a_legal_artifact_name() {
    assert_eq!(area_slug("claudine/rendezvous"), "claudine--rendezvous");
    assert_eq!(area_slug("alpha/nested/deeper"), "alpha--nested--deeper");
    assert_eq!(area_slug("root"), "root");
}

fn fan_out_plan() -> Object {
    let mut fan_out = plan(
        &["alpha", "alpha/nested", "beta", "root"],
        vec![
            cell("alpha-core", "alpha", "ubuntu-latest", "L1", "execute"),
            cell("alpha-cli", "alpha", "ubuntu-latest", "lint", "execute"),
            cell(
                "nested-core",
                "alpha/nested",
                "ubuntu-latest",
                "L1",
                "reuse",
            ),
            cell("top-level", "root", "macos-latest", "L1", "execute"),
        ],
    );
    let mut excluded = package_record("beta-app", "beta", &[], &[])
        .as_object()
        .unwrap()
        .clone();
    excluded.insert(
        "exclusion",
        object(r#"{"exclusion_class":"capability","owner":"ken","reason":"no runner hosts it","expiry":"2027-01-01"}"#),
    );
    let mut deferred = package_record("late", "beta", &["test"], &["L1"])
        .as_object()
        .unwrap()
        .clone();
    deferred.insert("reporting_only", true);
    fan_out.insert(
        "packages",
        vec![
            package_record("alpha-core", "alpha", &["lint", "test"], &["L1"]),
            package_record("alpha-cli", "alpha", &["lint"], &[]),
            package_record("nested-core", "alpha/nested", &["test"], &["L1"]),
            Json::Object(excluded),
            package_record("top-level", "root", &["test"], &["L1"]),
            Json::Object(deferred),
        ],
    );
    fan_out
}

#[test]
fn the_legacy_document_has_the_reference_member_order() {
    let document = legacy_scope_document(&fan_out_plan()).unwrap();
    assert_eq!(
        keys(&document),
        [
            "packages",
            "areas",
            "scheduled_areas",
            "area_rows",
            "area_slugs",
            "source_packages",
            "reverse_dependencies",
            "full_scope",
            "full_scope_gates",
            "change_class",
            "preflight_os",
            "preflight_reason",
            "policy",
            "build_owners",
            "build_slices",
            "build_artifacts",
            "build_runners",
            "job_estimate",
            "flags",
        ]
    );
}

#[test]
fn scheduled_areas_are_the_sorted_areas_of_gating_dispatched_packages() {
    let document = legacy_scope_document(&fan_out_plan()).unwrap();
    assert_eq!(
        compact(document.get("packages").unwrap()),
        r#"["alpha-core","alpha-cli","nested-core","beta-app","top-level"]"#
    );
    assert_eq!(
        compact(document.get("scheduled_areas").unwrap()),
        r#"["alpha","alpha/nested","root"]"#
    );
    assert_eq!(
        compact(document.get("area_slugs").unwrap()),
        r#"{"alpha":"alpha","alpha/nested":"alpha--nested","root":"root"}"#
    );
    let rows = document.get("area_rows").unwrap().as_object().unwrap();
    assert_eq!(
        row_packages(rows, "alpha"),
        names(&["alpha-cli", "alpha-core"])
    );
    assert!(
        row_packages(rows, "alpha/nested").is_empty(),
        "an all-reused area keeps its row document"
    );
    assert!(
        row_packages(rows, "beta").is_empty(),
        "a gates = false package dispatches nothing"
    );
}

#[test]
fn the_policy_projection_carries_the_exclusion_and_drops_untested_tiers() {
    let document = legacy_scope_document(&fan_out_plan()).unwrap();
    let policy = document.get("policy").unwrap().as_array().unwrap();
    assert_eq!(
        policy.len(),
        5,
        "a reporting-only package is projected nowhere"
    );
    assert_eq!(
        compact(&policy[1]),
        r#"{"package":"alpha-cli","area":"alpha","gates":true,"tiers":[],"l2_backends":[],"companion_suites":[],"lint_companion_suites":[]}"#
    );
    assert_eq!(
        compact(&policy[3]),
        concat!(
            r#"{"package":"beta-app","area":"beta","gates":false,"tiers":[],"l2_backends":[],"companion_suites":[],"#,
            r#""lint_companion_suites":[],"exclusion":{"exclusion_class":"capability","owner":"ken","#,
            r#""reason":"no runner hosts it","expiry":"2027-01-01"}}"#
        )
    );
}

#[test]
fn a_guard_only_owner_contributes_no_artifact_to_the_inventories() {
    let document = legacy_scope_document(&macos_reused()).unwrap();
    let owners = document.get("build_owners").unwrap().as_array().unwrap();
    assert!(owners.iter().any(|owner| {
        owner
            .as_object()
            .unwrap()
            .get("environment")
            .unwrap()
            .as_str()
            == Some("macos-latest")
    }));
    for slice in document.get("build_slices").unwrap().as_array().unwrap() {
        assert_ne!(
            slice.as_object().unwrap().get("producer").unwrap().as_str(),
            Some("macos-latest")
        );
    }
    let artifacts = document.get("build_artifacts").unwrap().as_array().unwrap();
    assert_eq!(
        artifacts.len(),
        document
            .get("build_runners")
            .unwrap()
            .as_object()
            .unwrap()
            .len()
    );
}

#[test]
fn the_legacy_document_refuses_a_plan_without_flags_by_name() {
    let mut bad = fan_out_plan();
    bad.remove("flags");
    assert_eq!(
        runtime(legacy_scope_document(&bad).unwrap_err()),
        "KeyError: 'flags'"
    );
}

fn today() -> PolicyDate {
    PolicyDate::parse("2026-11-25").unwrap()
}

#[test]
fn project_workflow_refuses_an_invalid_plan_before_projecting() {
    let message = runtime(project_workflow(&Json::Object(fan_out_plan()), today()).unwrap_err());
    assert!(
        message.starts_with("the plan to project is invalid: "),
        "{message}"
    );
}

#[test]
fn project_workflow_refuses_a_document_that_is_not_an_object() {
    assert!(project_workflow(&Json::Array(Vec::new()), today()).is_err());
}

#[test]
fn project_workflow_derives_the_rows_a_carried_plan_omits() {
    let case = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/cases/pr-docs-hook");
    let frozen = load_document(&std::fs::read(case.join("plan.json")).unwrap()).unwrap();
    let mut carried = frozen.as_object().unwrap().clone();
    carried.remove("rows");
    let outcome = project_workflow(
        &Json::Object(carried),
        case_date(&std::fs::read(case.join("case.json")).unwrap()),
    )
    .unwrap();
    let projected = outcome.plan.as_object().unwrap();
    assert_eq!(
        canonical(projected.get("rows").unwrap()),
        canonical(frozen.as_object().unwrap().get("rows").unwrap())
    );
    assert_eq!(
        outcome.stdout,
        Json::Object(legacy_scope_document(projected).unwrap())
    );
    assert!(outcome.diagnostics.is_empty());
}

// --- the frozen reference corpus --------------------------------------------

/// Moves `object`'s members into the reference's construction order; members
/// not named keep their relative order after the named ones.
fn reorder(object: &mut Object, order: &[&str]) {
    let mut ordered = Object::new();
    for key in order {
        if let Some(value) = object.get(key) {
            ordered.insert(key, value.clone());
        }
    }
    for (key, value) in object.iter() {
        let key = key.to_string_lossy();
        if !ordered.contains(&key) {
            ordered.insert(&key, value.clone());
        }
    }
    *object = ordered;
}

/// A canonical (key-sorted) plan with the members the projection carries
/// verbatim restored to the order `calculate_scope` built them in, so the
/// projection can be compared with the reference's stdout byte for byte.
fn restore_planner_order(plan: &mut Object) {
    if let Some(Json::Array(areas)) = plan.get_mut("areas") {
        for area in areas {
            reorder(
                area.as_object_mut().unwrap(),
                &["area", "selection_reason", "packages", "execution_path"],
            );
        }
    }
    if let Some(Json::Array(packages)) = plan.get_mut("packages") {
        for entry in packages {
            if let Some(Json::Object(exclusion)) =
                entry.as_object_mut().unwrap().get_mut("exclusion")
            {
                reorder(exclusion, &["exclusion_class", "owner", "reason", "expiry"]);
            }
        }
    }
    if let Some(Json::Object(flags)) = plan.get_mut("flags") {
        reorder(
            flags,
            &["claudine", "darkmatter", "sniff", "playa", "area_drift"],
        );
    }
}

fn case_date(case: &[u8]) -> PolicyDate {
    let case = load_document(case).unwrap();
    let date = case
        .as_object()
        .unwrap()
        .get("policy_date")
        .and_then(Json::as_str)
        .unwrap();
    PolicyDate::parse(date).unwrap()
}

/// Every cell the plan executes is dispatched exactly once by its own area,
/// and every area record states the row path.
fn assert_rows_partition_execution(plan: &Object, rows: &Object) {
    let mut executing: BTreeSet<(String, String, String, String)> = BTreeSet::new();
    for cell in plan.get("cells").unwrap().as_array().unwrap() {
        let cell = cell.as_object().unwrap();
        if cell.get("execution").unwrap().as_str() == Some("execute") {
            let text = |key: &str| cell.get(key).unwrap().as_str().unwrap().to_owned();
            executing.insert((
                text("area"),
                text("package"),
                text("environment"),
                text("gate"),
            ));
        }
    }
    let mut dispatched = Vec::new();
    for (area, document) in rows.iter() {
        let document = document.as_object().unwrap();
        assert_eq!(document.len(), 8, "only the four row sets and their flags");
        for name in ROW_SET_NAMES {
            for row in document.get(name).unwrap().as_array().unwrap() {
                let row = row.as_object().unwrap();
                let text = |key: &str| row.get(key).unwrap().as_str().unwrap().to_owned();
                dispatched.push((
                    area.to_string_lossy(),
                    text("package"),
                    text("environment"),
                    text("gate"),
                ));
            }
        }
    }
    assert_eq!(
        dispatched.len(),
        dispatched.iter().collect::<BTreeSet<_>>().len(),
        "a cell dispatched twice"
    );
    assert_eq!(dispatched.into_iter().collect::<BTreeSet<_>>(), executing);
    for area in plan.get("areas").unwrap().as_array().unwrap() {
        assert_eq!(
            area.as_object()
                .unwrap()
                .get("execution_path")
                .unwrap()
                .as_str(),
            Some("rows")
        );
    }
}

/// One test per case with a `plan.json`: the recomputed rows equal the
/// plan's, the rows partition its executing cells, and re-projecting the plan
/// reproduces it exactly.
macro_rules! frozen_plans {
    ($($test:ident => $case:literal),* $(,)?) => {
        const FROZEN_PLANS: &[&str] = &[$($case),*];
        $(
            #[test]
            fn $test() {
                let case = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases").join($case);
                let bytes = std::fs::read(case.join("plan.json")).unwrap();
                let frozen = load_document(&bytes).unwrap();
                let plan = frozen.as_object().unwrap();
                let rows = row_sets(plan).unwrap();
                assert_eq!(canonical(&Json::Object(rows.clone())), canonical(plan.get("rows").unwrap()));
                assert_eq!(attach_rows(plan).unwrap(), rows);
                assert_rows_partition_execution(plan, &rows);
                let outcome = project_workflow(&frozen, case_date(&std::fs::read(case.join("case.json")).unwrap())).unwrap();
                assert_eq!(canonical(&outcome.plan), canonical(&frozen));
            }
        )*
    };
}

frozen_plans! {
    frozen_plan_a816f1447_proven_push => "a816f1447-proven-push",
    frozen_plan_a816f1447_unproven_push => "a816f1447-unproven-push",
    frozen_plan_apply_hook_evidence => "apply-hook-evidence",
    frozen_plan_dispatch_full => "dispatch-full",
    frozen_plan_post_merge_certified_anchor => "post-merge-certified-anchor",
    frozen_plan_post_merge_full_recovery => "post-merge-full-recovery",
    frozen_plan_post_merge_reopened_cell => "post-merge-reopened-cell",
    frozen_plan_pr_claudine_all_os => "pr-claudine-all-os",
    frozen_plan_pr_darkmatter_ci => "pr-darkmatter-ci",
    frozen_plan_pr_docs_hook => "pr-docs-hook",
    frozen_plan_pr_feature_resolved => "pr-feature-resolved",
    frozen_plan_push_darkmatter_proven => "push-darkmatter-proven",
    frozen_plan_push_tooling => "push-tooling",
    frozen_plan_release_guard_error => "release-guard-error",
    frozen_plan_release_guard_rejected => "release-guard-rejected",
    frozen_plan_release_readiness => "release-readiness",
    frozen_plan_seed_windows_wsl2 => "seed-windows-wsl2",
}

/// One test per case whose reference printed the legacy projection: the
/// projection of its plan is its stdout byte for byte (once the carried
/// members regain the planner's order), through both entry points, and every
/// cell belongs to a scheduled area or to a package that gates nothing.
macro_rules! legacy_projections {
    ($($test:ident => $case:literal),* $(,)?) => {
        const LEGACY_PROJECTIONS: &[&str] = &[$($case),*];
        $(
            #[test]
            fn $test() {
                let case = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases").join($case);
                let mut plan = load_document(&std::fs::read(case.join("plan.json")).unwrap())
                    .unwrap()
                    .as_object()
                    .unwrap()
                    .clone();
                restore_planner_order(&mut plan);
                let stdout = String::from_utf8(std::fs::read(case.join("stdout.json")).unwrap()).unwrap();
                let expected = stdout.strip_suffix('\n').unwrap();
                let document = legacy_scope_document(&plan).unwrap();
                assert_eq!(compact(&Json::Object(document.clone())), expected);
                let date = case_date(&std::fs::read(case.join("case.json")).unwrap());
                let outcome = project_workflow(&Json::Object(plan.clone()), date).unwrap();
                assert_eq!(compact(&outcome.stdout), expected);

                let scheduled = document.get("scheduled_areas").unwrap().as_array().unwrap();
                for cell in plan.get("cells").unwrap().as_array().unwrap() {
                    let area = cell.as_object().unwrap().get("area").unwrap();
                    assert!(scheduled.contains(area), "a cell of {area:?} reaches no result slice");
                }
            }
        )*
    };
}

legacy_projections! {
    legacy_projection_a816f1447_proven_push => "a816f1447-proven-push",
    legacy_projection_a816f1447_unproven_push => "a816f1447-unproven-push",
    legacy_projection_post_merge_certified_anchor => "post-merge-certified-anchor",
    legacy_projection_post_merge_full_recovery => "post-merge-full-recovery",
    legacy_projection_post_merge_reopened_cell => "post-merge-reopened-cell",
    legacy_projection_pr_claudine_all_os => "pr-claudine-all-os",
    legacy_projection_pr_darkmatter_ci => "pr-darkmatter-ci",
    legacy_projection_pr_docs_hook => "pr-docs-hook",
    legacy_projection_push_darkmatter_proven => "push-darkmatter-proven",
    legacy_projection_push_tooling => "push-tooling",
    legacy_projection_release_guard_error => "release-guard-error",
    legacy_projection_release_guard_rejected => "release-guard-rejected",
}

fn argv_flags(case: &[u8]) -> Vec<String> {
    let case = load_document(case).unwrap();
    case.as_object()
        .unwrap()
        .get("argv")
        .and_then(Json::as_array)
        .unwrap()
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

#[test]
fn the_frozen_case_lists_cover_the_corpus() {
    let cases = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases");
    let mut with_plan = Vec::new();
    let mut legacy = Vec::new();
    for entry in std::fs::read_dir(&cases).unwrap() {
        let directory = entry.unwrap().path();
        if !directory.join("plan.json").is_file() {
            continue;
        }
        let name = directory
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let argv = argv_flags(&std::fs::read(directory.join("case.json")).unwrap());
        if !argv
            .iter()
            .any(|flag| flag == "--resolved-plan" || flag == "--release-packages-file")
        {
            legacy.push(name.clone());
        }
        with_plan.push(name);
    }
    with_plan.sort();
    legacy.sort();
    assert_eq!(with_plan, FROZEN_PLANS);
    assert_eq!(legacy, LEGACY_PROJECTIONS);
}
