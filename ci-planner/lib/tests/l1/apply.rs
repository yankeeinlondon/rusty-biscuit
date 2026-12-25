//! L1 tests for `ci_planner::apply`.
//!
//! The carried plans are the corpus's frozen `plan.json` documents, which the
//! reference planner resolved, so every overlay starts from a plan CI could
//! carry. Ports the unit-level assertions of `ApplyAcceptedCellsTests`,
//! `BlockingEvidenceOverlayTests`, `ReportingCommandEvidenceTests`, and
//! `ReportingNarrowedInputTests`.

use std::path::Path;

use ci_planner::PlanError;
use ci_planner::apply::{AppliedEvidence, apply_accepted_cells};
use ci_planner::apply_carried_evidence;
use ci_planner::doc::{Json, Object, ObjectExt, canonical, compact, identity};
use ci_planner::obj;
use ci_planner::request::ApplyRequest;
use evidence_client::plan_contract::{PolicyDate, validate_resolved_plan};

fn today() -> PolicyDate {
    PolicyDate::parse("2026-11-25").expect("a date")
}

fn json(text: &str) -> Json {
    evidence_client::canonical::load_strict(text.as_bytes(), 1 << 20).expect("fixture JSON")
}

fn read_plan(path: &Path) -> (Vec<u8>, Json) {
    let bytes = std::fs::read(path).expect("read a frozen plan");
    let plan = evidence_client::canonical::load_strict(&bytes, 1 << 26).expect("a frozen plan loads");
    (bytes, plan)
}

fn apply(plan: &Json, evidence: &AppliedEvidence<'_>) -> Json {
    apply_accepted_cells(plan, evidence, None, today()).expect("the overlay applies")
}

fn cells(plan: &Json) -> Vec<Object> {
    plan.as_object()
        .and_then(|plan| plan.array_of("cells"))
        .expect("cells")
        .iter()
        .map(|cell| cell.as_object().cloned().expect("a cell"))
        .collect()
}

fn cell(plan: &Json, package: &str, environment: &str, gate: &str) -> Object {
    cells(plan)
        .into_iter()
        .find(|cell| {
            cell.str_of("package") == Some(package)
                && cell.str_of("environment") == Some(environment)
                && cell.str_of("gate") == Some(gate)
        })
        .unwrap_or_else(|| panic!("no cell {package}/{environment}/{gate}"))
}

fn state(cell: &Object) -> (&str, &str) {
    (cell.str_of("execution").expect("an execution"), cell.str_of("state").expect("a state"))
}

fn member<'a>(plan: &'a Json, key: &str) -> &'a Json {
    plan.as_object().and_then(|plan| plan.get(key)).unwrap_or_else(|| panic!("no '{key}'"))
}

fn build_keys(plan: &Json) -> Vec<String> {
    member(plan, "builds")
        .as_array()
        .expect("builds")
        .iter()
        .filter_map(|record| record.as_object().and_then(|record| record.str_of("key")).map(str::to_owned))
        .collect()
}

fn pass(package: &str, environment: &str, gate: &str) -> Json {
    Json::Object(obj! {
        "package" => package, "environment" => environment, "gate" => gate, "origin" => "local", "outcome" => "pass",
        "evidence" => obj! { "ref" => format!("refs/notes/ci-local/{environment}") },
    })
}

#[track_caller]
fn assert_valid(plan: &Json) {
    assert_eq!(validate_resolved_plan(plan, today(), false), Vec::<String>::new());
}

fn runtime<T: std::fmt::Debug>(result: ci_planner::error::Result<T>) -> String {
    match result {
        Err(PlanError::Runtime(message)) => message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

// ApplyAcceptedCellsTests ----------------------------------------------------

#[test]
fn applying_no_evidence_is_the_identity_on_every_frozen_plan() {
    let cases = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases");
    for name in [
        "pr-docs-hook",
        "pr-darkmatter-ci",
        "pr-claudine-all-os",
        "pr-feature-resolved",
        "push-tooling",
        "a816f1447-unproven-push",
        "release-readiness",
    ] {
        let (_, plan) = read_plan(&cases.join(name).join("plan.json"));
        let applied = apply(&plan, &AppliedEvidence::default());
        assert_eq!(canonical(&applied), canonical(&plan), "{name}");
    }
}

#[test]
fn a_passing_result_reuses_its_cell_and_removes_only_its_build_demand() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (before, plan) = read_plan(&path);
    let macos = cell(&plan, "alpha-core", "macos-latest", "L1");
    let accepted = [pass("alpha-core", "macos-latest", "L1")];
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: &accepted, ..AppliedEvidence::default() });
    assert_valid(&applied);
    let reused = cell(&applied, "alpha-core", "macos-latest", "L1");
    assert_eq!(state(&reused), ("reuse", "reused"));
    assert_eq!(reused.str_of("origin"), Some("local"));
    assert_eq!(reused.get("evidence"), Some(&accepted[0]));
    for shed in ["build", "profile"] {
        assert!(!reused.contains(shed), "{shed}");
    }
    let names: Vec<String> = reused.keys().map(|key| key.to_string_lossy()).collect();
    assert_eq!(names.last().map(String::as_str), Some("evidence"), "a new member is appended, as a dict assignment appends");
    let dropped = macos.str_of("build").expect("a carried build").to_owned();
    assert!(!build_keys(&applied).contains(&dropped));
    assert_eq!(build_keys(&applied).len(), build_keys(&plan).len() - 1);
    assert_eq!(member(&applied, "accepted_evidence"), &Json::Array(accepted.to_vec()));
    assert!(member(&applied, "job_estimate").as_u64() < member(&plan, "job_estimate").as_u64());
    let rows = compact(member(&applied, "rows"));
    assert!(!rows.contains("macos-latest"), "{rows}");
    assert_eq!(std::fs::read(&path).expect("reread"), before, "the carried file is untouched");
}

#[test]
fn the_input_plan_is_not_mutated() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (_, plan) = read_plan(&path);
    let before = canonical(&plan);
    let accepted = [pass("alpha-core", "macos-latest", "L1"), pass("alpha-core", "ubuntu-latest", "L1")];
    apply(&plan, &AppliedEvidence { accepted_cells: &accepted, ..AppliedEvidence::default() });
    assert_eq!(canonical(&plan), before);
}

#[test]
fn a_failed_result_cannot_be_injected_as_accepted_evidence() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (_, plan) = read_plan(&path);
    let failure = json(r#"[{"package": "alpha-core", "environment": "macos-latest", "gate": "L1", "origin": "local", "outcome": "fail"}]"#);
    let failure = failure.as_array().expect("a list");
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: failure, ..AppliedEvidence::default() });
    assert_eq!(canonical(&applied), canonical(&plan));
}

#[test]
fn an_already_reused_cell_is_left_as_carried() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (_, plan) = read_plan(&path);
    let first = [pass("alpha-core", "macos-latest", "L1")];
    let once = apply(&plan, &AppliedEvidence { accepted_cells: &first, ..AppliedEvidence::default() });
    let mut other = pass("alpha-core", "macos-latest", "L1");
    other.as_object_mut().expect("an entry").insert("origin", "prior-local");
    let twice = apply(&once, &AppliedEvidence { accepted_cells: &[other], ..AppliedEvidence::default() });
    assert_eq!(canonical(&twice), canonical(&once));
}

#[test]
fn a_cell_no_evidence_may_satisfy_keeps_executing() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (_, plan) = read_plan(&path);
    let accepted = [
        pass("alpha-core", "ubuntu-latest", "lint"),
        pass("alpha-core", "ubuntu-latest", "check"),
        pass("alpha-core", "ubuntu-latest", "L1"),
    ];
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: &accepted, ..AppliedEvidence::default() });
    assert_eq!(state(&cell(&applied, "alpha-core", "ubuntu-latest", "lint")), ("execute", "pending"));
    let check = cell(&applied, "alpha-core", "ubuntu-latest", "check");
    assert_eq!(state(&check), ("execute", "pending"), "a check compiling dependents is never reused");
    assert_eq!(check.strings_of("dependents"), Some(vec!["beta-app".to_owned()]));
    assert_eq!(state(&cell(&applied, "alpha-core", "ubuntu-latest", "L1")), ("reuse", "reused"));
    assert_eq!(
        state(&cell(&applied, "alpha-core", "wsl2-ubuntu", "L1")),
        ("execute", "pending"),
        "evidence counts only for the environment it ran in"
    );
    assert_eq!(build_keys(&applied), build_keys(&plan), "the guest still consumes the Linux archive");
}

#[test]
fn a_companion_host_keeps_executing_and_a_narrowed_cell_takes_only_its_own_filter() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-docs-hook/plan.json");
    let (_, plan) = read_plan(&path);
    let narrowed = cell(&plan, "darkmatter", "ubuntu-latest", "L1");
    let filter = narrowed.str_of("test_filter").expect("a narrowed cell").to_owned();
    let unnarrowed = [pass("darkmatter", "ubuntu-latest", "L1"), pass("repo-deps", "ubuntu-latest", "L1")];
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: &unnarrowed, ..AppliedEvidence::default() });
    assert_eq!(state(&cell(&applied, "darkmatter", "ubuntu-latest", "L1")), ("execute", "pending"));
    assert_eq!(state(&cell(&applied, "repo-deps", "ubuntu-latest", "L1")), ("execute", "pending"), "companion host");

    let mut matching = pass("darkmatter", "macos-latest", "L1");
    let entry = matching.as_object_mut().expect("an entry");
    entry.insert("environment", "ubuntu-latest");
    entry.insert("test_filter", filter.as_str());
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: &[matching], ..AppliedEvidence::default() });
    assert_valid(&applied);
    let reused = cell(&applied, "darkmatter", "ubuntu-latest", "L1");
    assert_eq!(state(&reused), ("reuse", "reused"));
    assert_eq!(reused.str_of("test_filter"), Some(filter.as_str()), "the reused cell still names its narrowed tests");
}

#[test]
fn a_whole_environment_receipt_satisfies_test_cells_but_no_command_gate() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json");
    let (_, plan) = read_plan(&path);
    let environments = ["ubuntu-latest".to_owned()];
    let applied = apply(&plan, &AppliedEvidence { accepted_environments: &environments, ..AppliedEvidence::default() });
    assert_valid(&applied);
    let l1 = cell(&applied, "darkmatter", "ubuntu-latest", "L1");
    assert_eq!(state(&l1), ("reuse", "reused"));
    assert_eq!(
        l1.object_of("evidence"),
        Some(&obj! { "origin" => "local", "evidence" => "refs/notes/ci-local/ubuntu-latest" })
    );
    assert_eq!(state(&cell(&applied, "darkmatter", "ubuntu-latest", "browser")), ("reuse", "reused"));
    assert_eq!(state(&cell(&applied, "darkmatter", "ubuntu-latest", "check")), ("execute", "pending"));
    assert_eq!(state(&cell(&applied, "darkmatter", "ubuntu-latest", "L2")), ("omit", "accepted-gap"));
    assert_eq!(state(&cell(&applied, "darkmatter", "macos-latest", "L1")), ("execute", "pending"));
}

#[test]
fn the_reporting_generation_takes_lint_and_check_results_directly() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/post-merge-certified-anchor/plan.json");
    let (_, plan) = read_plan(&path);
    let l1 = [pass("biscuit-file", "ubuntu-latest", "L1")];
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: &l1, ..AppliedEvidence::default() });
    assert_eq!(state(&cell(&applied, "biscuit-file", "ubuntu-latest", "check")), ("execute", "pending"), "no L1 substitution");
    let direct = [pass("biscuit-file", "ubuntu-latest", "lint"), pass("biscuit-file", "ubuntu-latest", "check")];
    let applied = apply(&plan, &AppliedEvidence { accepted_cells: &direct, ..AppliedEvidence::default() });
    assert_valid(&applied);
    assert_eq!(state(&cell(&applied, "biscuit-file", "ubuntu-latest", "lint")), ("reuse", "reused"));
    assert_eq!(state(&cell(&applied, "biscuit-file", "ubuntu-latest", "check")), ("reuse", "reused"));
    for field in ["reporting_requirements", "reporting_environments", "fresh_output_guards"] {
        assert_eq!(member(&applied, field), member(&plan, field), "{field} is carried unchanged");
    }
}

#[test]
fn a_plan_of_another_generation_or_an_invalid_plan_is_refused() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-docs-hook/plan.json");
    let (_, plan) = read_plan(&path);
    assert_eq!(
        runtime(apply_accepted_cells(&plan, &AppliedEvidence::default(), Some(11), today())),
        "scope-schema: the carried plan is version 10, this path requires 11; resolve a fresh plan from the admitted inputs"
    );
    assert!(apply_accepted_cells(&plan, &AppliedEvidence::default(), Some(10), today()).is_ok());
    let mut broken = plan.clone();
    broken.as_object_mut().expect("a plan").remove("cells");
    let message = runtime(apply_accepted_cells(&broken, &AppliedEvidence::default(), None, today()));
    assert!(message.starts_with("the plan to apply evidence to is invalid: "), "{message}");
    let listed = json(r#"[["package", "environment", "gate"]]"#);
    let listed = AppliedEvidence { accepted_cells: listed.as_array().expect("a list"), ..AppliedEvidence::default() };
    assert_eq!(runtime(apply_accepted_cells(&plan, &listed, None, today())), "'list' object has no attribute 'get'");
}

// BlockingEvidenceOverlayTests ----------------------------------------------

const REASON: &str = "a later qualifying failure on 0123abcd that no passing retry supersedes";

fn disposition(package: &str, environment: &str, gate: &str, kind: &str) -> Json {
    Json::Object(obj! {
        "package" => package, "environment" => environment, "gate" => gate, "kind" => kind, "reason" => REASON,
        "references" => vec![Json::Object(obj! {
            "identifier" => format!("obs-{environment}"),
            "source" => format!("r2:rb/main/{package}#obs-{environment}"),
        })],
    })
}

fn request(plan: Vec<u8>) -> ApplyRequest {
    ApplyRequest { today: Some(today()), plan, resolved_plan: true, ..ApplyRequest::default() }
}

#[test]
fn a_failure_omits_its_cell_and_only_its_build_demand() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (bytes, plan) = read_plan(&path);
    let blocking = Json::Array(vec![disposition("alpha-core", "macos-latest", "L1", "failure")]);
    let mut request = request(bytes);
    request.blocking_evidence = Some(compact(&blocking).into_bytes());
    request.blocking_evidence_source = Some("blocking.json".into());
    let outcome = apply_carried_evidence(&request).expect("the overlay applies");
    assert_valid(&outcome.plan);
    let failed = cell(&outcome.plan, "alpha-core", "macos-latest", "L1");
    assert_eq!(state(&failed), ("omit", "known-failure"));
    assert_eq!(failed.str_of("origin"), Some("local"));
    assert_eq!(failed.str_of("failure_reason"), Some(REASON));
    let typed = blocking.as_array().expect("a list")[0].as_object().expect("an entry");
    let expected: Object = ["kind", "reason", "references"]
        .into_iter()
        .map(|name| (name.to_owned(), typed.get(name).cloned().expect("a member")))
        .collect();
    assert_eq!(failed.object_of("blocking_evidence"), Some(&expected));
    for absent in ["evidence", "profile", "build", "prohibition"] {
        assert!(!failed.contains(absent), "{absent}");
    }
    assert_eq!(build_keys(&outcome.plan).len(), build_keys(&plan).len() - 1);
    assert_eq!(member(&outcome.plan, "accepted_evidence"), &Json::Array(Vec::new()));
    assert!(member(&outcome.plan, "job_estimate").as_u64() < member(&plan, "job_estimate").as_u64());
    assert_eq!(outcome.stdout, outcome.plan, "--resolved-plan prints the plan");
    assert!(outcome.diagnostics.is_empty());
}

#[test]
fn a_conflict_keeps_its_cell_executing_and_carries_the_context() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (_, plan) = read_plan(&path);
    let blocking = [disposition("alpha-core", "ubuntu-latest", "L1", "conflict")];
    let applied = apply(&plan, &AppliedEvidence { blocking_evidence: &blocking, ..AppliedEvidence::default() });
    assert_valid(&applied);
    let executing = cell(&applied, "alpha-core", "ubuntu-latest", "L1");
    assert_eq!(state(&executing), ("execute", "pending"));
    assert_eq!(executing.str_of("origin"), Some("ci"));
    assert_eq!(executing.object_of("blocking_evidence").and_then(|entry| entry.str_of("kind")), Some("conflict"));
    assert_eq!(build_keys(&applied), build_keys(&plan));
    let again = apply(&applied, &AppliedEvidence { blocking_evidence: &blocking, ..AppliedEvidence::default() });
    assert_eq!(canonical(&again), canonical(&applied), "reapplying is idempotent");
    let empty = apply(&plan, &AppliedEvidence { blocking_evidence: &[], ..AppliedEvidence::default() });
    assert_eq!(canonical(&empty), canonical(&plan));
}

#[test]
fn a_known_failure_of_this_exact_main_plan_omits_its_cell() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (bytes, plan) = read_plan(&path);
    let text = std::str::from_utf8(&bytes).expect("UTF-8");
    let failure = obj! {
        "package" => "alpha-core", "environment" => "windows-latest", "gate" => "L1", "origin" => "local",
        "outcome" => "fail", "reason" => "a verified Windows failure",
        "evidence" => obj! { "ref" => "r2:rb/main", "observation" => "obs-1", "commit" => "a".repeat(40) },
    };
    let decision = obj! {
        "kind" => "decision", "schema_version" => 1u64, "scope" => "main",
        "head" => member(&plan, "head").clone(), "plan_sha256" => identity(text),
        "known_failures" => vec![Json::Object(failure.clone())],
    };
    let mut request = request(bytes.clone());
    request.failure_decision = Some(compact(&Json::Object(decision)).into_bytes());
    request.failure_decision_source = Some("decision.json".into());
    let outcome = apply_carried_evidence(&request).expect("the overlay applies");
    assert_valid(&outcome.plan);
    let omitted = cell(&outcome.plan, "alpha-core", "windows-latest", "L1");
    assert_eq!(state(&omitted), ("omit", "known-failure"));
    assert_eq!(omitted.str_of("failure_reason"), Some("a verified Windows failure"));
    assert_eq!(omitted.object_of("evidence"), Some(&failure));
    assert_eq!(build_keys(&outcome.plan).len(), build_keys(&plan).len() - 1);

    request.failure_decision = Some(br#"{"kind": "decision"}"#.to_vec());
    assert_eq!(
        runtime(apply_carried_evidence(&request)),
        "decision.json: known failures require a decision for this exact main plan"
    );
    assert_eq!(request.plan, bytes);
}

#[test]
fn without_the_resolved_plan_flag_stdout_is_the_legacy_projection() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json");
    let (bytes, plan) = read_plan(&path);
    let mut request = request(bytes);
    request.resolved_plan = false;
    let outcome = apply_carried_evidence(&request).expect("the overlay applies");
    let expected = ci_planner::projection::legacy_scope_document(outcome.plan.as_object().expect("a plan")).expect("a projection");
    assert_eq!(outcome.stdout, Json::Object(expected));
    assert_eq!(canonical(&outcome.plan), canonical(&plan));
}

// Robustness: every refused input leaves the carried bytes as they were ------

type Mutation = Box<dyn Fn(&mut ApplyRequest)>;

#[test]
fn a_malformed_input_is_refused_with_a_located_error_and_the_plan_bytes_unchanged() {
    let path = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json");
    let (bytes, _) = read_plan(&path);
    let good_blocking = compact(&Json::Array(vec![disposition("alpha-core", "macos-latest", "L1", "failure")]));
    let mut bad_reference = disposition("alpha-core", "macos-latest", "L1", "failure");
    bad_reference.as_object_mut().expect("an entry").insert("references", Json::Array(Vec::new()));
    let cases: Vec<(&str, Mutation, &str)> = vec![
        ("accepted not a list", Box::new(|r| r.accepted_cells = Some(b"{}".to_vec())), "accepted cells must be a JSON list, got dict"),
        (
            "accepted entry missing a field",
            Box::new(|r| r.accepted_cells = Some(br#"[{"package": "alpha-core"}]"#.to_vec())),
            "accepted cell {'package': 'alpha-core'} is missing ['environment', 'gate']",
        ),
        (
            "rejections not strings",
            Box::new(|r| r.evidence_rejections = Some(b"[1]".to_vec())),
            "evidence rejections must be a JSON list of strings",
        ),
        ("plan not UTF-8", Box::new(|r| r.plan = b"\xff".to_vec()), "'utf-8' codec can't decode byte 0xff in position 0: invalid start byte"),
        ("plan with trailing content", Box::new(|r| r.plan.extend_from_slice(b" []")), "line 1 column"),
        ("plan with a duplicate key", Box::new(|r| r.plan = br#"{"a": 1, "a": 2}"#.to_vec()), "duplicate key 'a'"),
        ("plan of another shape", Box::new(|r| r.plan = b"[]".to_vec()), "the plan to apply evidence to is invalid: "),
        (
            "blocking evidence not a list",
            Box::new(|r| {
                r.blocking_evidence = Some(b"{}".to_vec());
                r.blocking_evidence_source = Some("blocking.json".into());
            }),
            "blocking.json: blocking evidence must be a JSON list, got dict",
        ),
        (
            "blocking evidence with a bad field",
            Box::new(move |r| {
                r.blocking_evidence = Some(compact(&Json::Array(vec![bad_reference.clone()])).into_bytes());
                r.blocking_evidence_source = Some("blocking.json".into());
            }),
            "blocking.json /0/references must be a nonempty list",
        ),
        (
            "blocking evidence naming an accepted pass",
            Box::new(move |r| {
                r.blocking_evidence = Some(good_blocking.clone().into_bytes());
                r.blocking_evidence_source = Some("blocking.json".into());
                r.accepted_cells = Some(compact(&Json::Array(vec![pass("alpha-core", "macos-latest", "L1")])).into_bytes());
            }),
            "blocking.json /0 blocks alpha-core/macos-latest/L1, which the accepted cells also pass",
        ),
        (
            "blocking evidence naming no cell",
            Box::new(|r| {
                r.blocking_evidence = Some(compact(&Json::Array(vec![disposition("ghost", "macos-latest", "L1", "failure")])).into_bytes());
                r.blocking_evidence_source = Some("blocking.json".into());
            }),
            "blocking.json /0 names ghost/macos-latest/L1, which is not a cell of the plan",
        ),
        ("generation mismatch", Box::new(|r| r.plan_generation = Some(11)), "scope-schema: the carried plan is version 10"),
    ];
    for (label, mutate, fragment) in cases {
        let mut request = request(bytes.clone());
        mutate(&mut request);
        let carried = request.plan.clone();
        let message = runtime(apply_carried_evidence(&request));
        assert!(message.contains(fragment), "{label}: {message}");
        assert_eq!(request.plan, carried, "{label}: the carried plan bytes are unchanged");
    }
    let refused = ApplyRequest { failure_decision: Some(b"{}".to_vec()), ..request(b"{}".to_vec()) };
    assert!(apply_carried_evidence(&ApplyRequest { today: None, ..refused }).is_err(), "no policy date, no overlay");
}
