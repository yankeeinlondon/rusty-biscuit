//! L1 tests for maintenance registrations (`ci_planner::maintenance`) and
//! what they select end to end through `calculate_scope`.
//!
//! The checkout is the in-memory [`Fixture`] with a `repo-deps` member at
//! `scripts/` that claims the `sweep` registration and every ordinary
//! companion registered to it (so their absence from focused cells is
//! observable, and planning's ownership check is satisfied), over the
//! shipped environment table. Every plan below passed the shared plan
//! validator, because `calculate_scope` refuses an invalid plan.

use std::collections::{BTreeMap, BTreeSet};

use ci_planner::doc::{Json, Object, ObjectExt};
use ci_planner::maintenance::{
    MaintenanceGate, MaintenanceSuite, SUITES, companion_record, registry_problems, snapshot_problems, sweep, sync_recipe, triggered,
};
use ci_planner::policy::validate_suite_registry;
use ci_planner::selection::scope::ScopeInputs;
use ci_planner::tables::{declared_suite_registry, suite_registry};
use evidence_client::plan_contract::{
    EARLIER_PLAN_SCHEMA_VERSION, EARLIER_REPORTING_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION,
};

use crate::selection::scope::{
    every_environment_after_merge,
    DISTRIBUTION_RECIPE, Fixture, Member, cell, cell_keys, inputs, list, member, owned, read, record, registered_companions,
    suite_list, texts,
};

const SWEEP_SCRIPT: &str = "scripts/sweep.sh";
const OWNER_SOURCE: &str = "scripts/src/lib.rs";

/// `repo-deps` as the repository declares it, reduced: L1, a toolchain
/// requirement, the `sweep` claim, and every ordinary companion the
/// registry gives it.
fn repo_deps() -> Member {
    let mut claims = vec!["sweep".to_owned()];
    claims.extend(registered_companions("repo-deps"));
    member("repo-deps", "scripts", &["lib", "bin", "test"]).ci(&format!(
        r#"{{"tests": {{"tiers": ["L1"], "requires-toolchain": true, "companion-suites": {}}}}}"#,
        suite_list(&claims)
    ))
}

/// [`checkout`] with the `sync-recipe` registration in force too: its inputs
/// and its claim. `repo_deps` alone stays the predecessor of that change.
fn with_sync_recipe(table: &str) -> Fixture {
    let mut claims = vec!["sweep".to_owned(), "sync-recipe".to_owned()];
    claims.extend(registered_companions("repo-deps"));
    let owner = member("repo-deps", "scripts", &["lib", "bin", "test"]).ci(&format!(
        r#"{{"tests": {{"tiers": ["L1"], "requires-toolchain": true, "companion-suites": {}}}}}"#,
        suite_list(&claims)
    ));
    let mut fixture = checkout(table, &[owner]);
    for path in sync_recipe::SYNC_RECIPE.inputs() {
        fixture = fixture.file(path, "# fixture\n");
    }
    fixture
}

/// The ubuntu L1 companions of a `repo-deps` cell that runs its ordinary
/// suites: `sweep` and every registered ordinary companion, by name.
fn every_ubuntu_companion() -> Vec<String> {
    let mut names = registered_companions("repo-deps");
    names.push("sweep".to_owned());
    names.sort();
    names
}

/// A checkout holding `members`, every input the `sweep` registration
/// binds, and the recipes the `distribution` and `archive-path-guard`
/// companions name.
fn checkout(table: &str, members: &[Member]) -> Fixture {
    let (path, recipe) = DISTRIBUTION_RECIPE;
    let mut fixture =
        Fixture::new(table, members).file(path, recipe).file("tools/test-toolkit/justfile", "archive-path-guard:\n");
    for path in sweep::SWEEP.inputs() {
        fixture = fixture.file(path, "# fixture\n");
    }
    fixture
}

fn companion_names(cell: &Object) -> Vec<String> {
    cell.array_of("companions")
        .unwrap_or_default()
        .iter()
        .filter_map(|companion| companion.as_object()?.str_of("name").map(str::to_owned))
        .collect()
}

fn companion<'a>(cell: &'a Object, name: &str) -> &'a Object {
    cell.array_of("companions")
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_object)
        .find(|companion| companion.str_of("name") == Some(name))
        .unwrap_or_else(|| panic!("no companion {name} on {cell:?}"))
}

fn key(package: &str, environment: &str, gate: &str) -> (String, String, String) {
    (package.to_owned(), environment.to_owned(), gate.to_owned())
}

/// A focused cell runs its registered check and nothing that needs Cargo.
#[track_caller]
fn assert_focused(cell: &Object) {
    assert_eq!(cell.bool_of("companions_only"), Some(true), "{cell:?}");
    assert_eq!(companion_names(cell), ["sweep"], "{cell:?}");
    assert_eq!(cell.strings_of("target_kinds"), Some(Vec::new()), "{cell:?}");
    assert_eq!(cell.str_of("execution"), Some("execute"), "{cell:?}");
    for cargo in ["build", "profile", "requires_node", "test_filter", "gap", "cargo_gap"] {
        assert!(!cell.contains(cargo), "a focused cell carries {cargo}: {cell:?}");
    }
}

fn runtime_error(fixture: &Fixture, scope: &ScopeInputs) -> String {
    match fixture.scope(scope) {
        Err(ci_planner::PlanError::Runtime(message)) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// The registration itself
// ---------------------------------------------------------------------------

#[test]
fn the_shipped_registrations_are_sound_and_feed_the_suite_registry() {
    assert_eq!(registry_problems(declared_suite_registry(), SUITES), Vec::<String>::new());
    let entry = suite_registry().object_of("sweep").expect("the sweep entry");
    assert_eq!(entry.str_of("kind"), Some("maintenance"));
    assert_eq!(entry.str_of("owner"), Some("repo-deps"));
    assert_eq!(
        entry.strings_of("triggers"),
        Some(owned(&[
            "ci-planner/lib/src/maintenance/sweep.rs",
            "scripts/sweep-host.sh",
            "scripts/sweep-report.py",
            "scripts/sweep-schedule.py",
            "scripts/sweep-tests.sh",
            "scripts/sweep.sh",
            "scripts/sweep_scope.py",
            "scripts/test-sweep.py",
        ]))
    );
    let inputs = entry.strings_of("inputs").expect("inputs");
    assert!(inputs.windows(2).all(|pair| pair[0] < pair[1]), "sorted and unique: {inputs:?}");
    for bound in ["scripts/Cargo.toml", "scripts/ci/companion_suites.py", "scripts/ci/completion.py", ".github/workflows/_package-ci.yml", ".github/workflows/_wsl-ci.yml"] {
        assert!(inputs.contains(&bound.to_owned()), "{bound} is not bound");
    }
    let gates = entry.object_of("gates").expect("gates");
    let lint = gates.object_of("lint").expect("lint");
    assert_eq!(lint.str_of("recipe"), Some("bash -n scripts/sweep.sh"));
    assert_eq!(lint.strings_of("environments"), Some(owned(&["ubuntu-latest"])));
    assert_eq!(lint.strings_of("cases"), Some(Vec::new()));
    let l1 = gates.object_of("L1").expect("L1");
    assert_eq!(l1.str_of("recipe"), Some("bash scripts/sweep-tests.sh"));
    assert_eq!(l1.strings_of("environments"), Some(owned(&["ubuntu-latest", "macos-latest", "wsl2-ubuntu"])));
    assert_eq!(
        l1.strings_of("cases"),
        Some(owned(&[
            "estimate",
            "fingerprint_search",
            "launcher",
            "mirror_parent",
            "preflight",
            "remote_quoting",
            "worktree_list_shape",
        ]))
    );
}

#[test]
fn the_sync_recipe_registration_is_one_syntax_check_and_no_cases() {
    let entry = suite_registry().object_of("sync-recipe").expect("the entry");
    assert_eq!(entry.str_of("owner"), Some("repo-deps"));
    assert_eq!(
        entry.strings_of("triggers"),
        Some(owned(&["ci-planner/lib/src/maintenance/sync_recipe.rs", "scripts/sync-recipe.sh"]))
    );
    assert!(!entry.strings_of("inputs").expect("inputs").contains(&".github/workflows/_wsl-ci.yml".to_owned()));
    let gates = entry.object_of("gates").expect("gates");
    assert_eq!(gates.len(), 1);
    let lint = gates.object_of("lint").expect("lint");
    assert_eq!(lint.str_of("recipe"), Some("bash -n scripts/sync-recipe.sh"));
    assert_eq!(lint.strings_of("environments"), Some(owned(&["ubuntu-latest"])));
    assert_eq!(lint.strings_of("cases"), Some(Vec::new()));
}

#[test]
fn every_input_a_registration_binds_is_a_file_in_this_repository() {
    let repository = ci_planner::host::FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    for suite in SUITES {
        assert_eq!(snapshot_problems(suite, &repository).expect("stat"), Vec::<String>::new());
    }
}

#[test]
fn the_repository_claims_each_registration_exactly_once() {
    let manifest = read(biscuit_test_harness::manifest_dir!().join("../../scripts/Cargo.toml"));
    for suite in SUITES {
        let claim = format!("\"{}\",", suite.name);
        let claims = manifest.lines().filter(|line| line.trim() == claim).count();
        assert_eq!(claims, 1, "scripts/Cargo.toml must claim `{}` in companion-suites once", suite.name);
    }
}

const NO_CASES: &[&str] = &[];

fn suite(name: &'static str, scripts: &'static [&'static str], gates: &'static [MaintenanceGate]) -> MaintenanceSuite {
    MaintenanceSuite { name, owner: "repo-deps", record_path: "ci-planner/lib/src/maintenance/x.rs", scripts, supporting: &[], gates }
}

const LINT: MaintenanceGate = MaintenanceGate { gate: "lint", recipe: "bash -n x.sh", environments: &["ubuntu-latest"], cases: NO_CASES };
const L1: MaintenanceGate = MaintenanceGate { gate: "L1", recipe: "bash x-tests.sh", environments: &["ubuntu-latest"], cases: &["a"] };

#[test]
fn a_defective_registration_is_named_before_any_plan_runs() {
    let empty = Object::new();
    let problems = |suites: &[&MaintenanceSuite]| registry_problems(&empty, suites);

    let sound = suite("x", &["scripts/x.sh"], &[LINT, L1]);
    assert_eq!(problems(&[&sound]), Vec::<String>::new(), "control");

    let mut renamed = sound;
    renamed.record_path = "ci-planner/lib/src/maintenance/y.rs";
    assert_eq!(
        problems(&[&sound, &renamed]),
        ["maintenance suite 'x' is registered twice"],
        "a repeated name; one registration's own paths never conflict with themselves"
    );
    let other = suite("y", &["scripts/x.sh"], &[LINT]);
    let found = problems(&[&sound, &other]);
    assert!(found.contains(&"maintenance suites 'x' and 'y' both claim scripts/x.sh; a path selects one registration".to_owned()), "{found:?}");
    assert!(found.iter().any(|problem| problem.contains("both claim ci-planner/lib/src/maintenance/x.rs")), "{found:?}");

    let registered = ci_planner::obj! { "x" => ci_planner::obj! { "kind" => "companion" } };
    assert_eq!(
        registry_problems(&registered, &[&sound]),
        ["maintenance suite 'x' shares its name with a registered suite"]
    );

    for (gates, expected) in [
        (&[][..], "maintenance suite 'x' registers no gate, so it would never run"),
        (&[LINT, LINT][..], "maintenance suite 'x' gate 'lint' is registered twice"),
        (&[MaintenanceGate { gate: "check", ..LINT }][..], "maintenance suite 'x' gate 'check' is not a maintenance gate: [\"lint\", \"L1\"]"),
        (&[MaintenanceGate { recipe: " ", ..LINT }][..], "maintenance suite 'x' gate 'lint' declares no recipe"),
        (&[MaintenanceGate { environments: &[], ..LINT }][..], "maintenance suite 'x' gate 'lint' declares no environment"),
        (&[MaintenanceGate { environments: &["linux"], ..LINT }][..], "maintenance suite 'x' gate 'lint' names unknown environment \"linux\""),
        (
            &[MaintenanceGate { environments: &["ubuntu-latest", "ubuntu-latest"], ..LINT }][..],
            "maintenance suite 'x' gate 'lint' names environment \"ubuntu-latest\" twice",
        ),
        (&[MaintenanceGate { cases: &["a"], ..LINT }][..], "maintenance suite 'x' gate 'lint' lists cases; a syntax check reports one outcome and no cases"),
        (&[MaintenanceGate { cases: NO_CASES, ..L1 }][..], "maintenance suite 'x' gate 'L1' lists no case, so its result could not prove any behavior"),
        (&[MaintenanceGate { cases: &["a", "a"], ..L1 }][..], "maintenance suite 'x' gate 'L1' lists case \"a\" twice"),
        (&[MaintenanceGate { cases: &["Space-Above"], ..L1 }][..], "maintenance suite 'x' gate 'L1' case \"Space-Above\" is not a lowercase identifier"),
    ] {
        let leaked: &'static [MaintenanceGate] = Box::leak(gates.to_vec().into_boxed_slice());
        let defective = suite("x", &["scripts/x.sh"], leaked);
        assert_eq!(problems(&[&defective]), [expected], "{gates:?}");
    }

    for path in ["/scripts/x.sh", "./scripts/x.sh", "scripts//x.sh", "scripts/../x.sh", "scripts\\x.sh", " scripts/x.sh", ""] {
        let leaked: &'static [&'static str] = Box::leak(vec![&*Box::leak(path.to_owned().into_boxed_str())].into_boxed_slice());
        let defective = suite("x", leaked, &[LINT]);
        assert_eq!(
            problems(&[&defective]),
            [format!("maintenance suite 'x' names {path:?}, which is not a canonical repository-relative path")],
            "{path:?}"
        );
    }
    let scriptless = suite("x", &[], &[LINT]);
    assert_eq!(problems(&[&scriptless]), ["maintenance suite 'x' covers no maintenance file"]);
    let ownerless = MaintenanceSuite { owner: " ", ..sound };
    assert_eq!(problems(&[&ownerless]), ["maintenance suite 'x' declares no owning package"]);
}

#[test]
fn exact_paths_trigger_a_registration_and_nothing_else_does() {
    let registered = suite("x", &["scripts/x.sh", "scripts/x-tests.sh"], &[LINT]);
    let suites = [&registered];
    let select = |paths: &[&str]| -> Vec<&str> {
        let changed: BTreeSet<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        triggered(&suites, &changed).iter().map(|suite| suite.name).collect()
    };
    assert_eq!(select(&["scripts/x.sh"]), ["x"]);
    assert_eq!(select(&["scripts/x-tests.sh"]), ["x"], "the fixture runner");
    assert_eq!(select(&["ci-planner/lib/src/maintenance/x.rs"]), ["x"], "the registration record");
    // A rename whose record names the destination selects through it; the
    // record edit itself is a trigger too.
    assert_eq!(select(&["scripts/x-v2.sh", "ci-planner/lib/src/maintenance/x.rs"]), ["x"]);
    for unrelated in ["scripts/X.sh", "scripts/x.sh.bak", "scripts", "x.sh", "scripts/check-comments.sh"] {
        assert!(select(&[unrelated]).is_empty(), "{unrelated} selected the registration");
    }
}

#[test]
fn an_attachment_carries_its_cases_and_bound_inputs_on_registered_environments_only() {
    let lint = companion_record(&sweep::SWEEP, "ubuntu-latest", "lint").expect("lint on ubuntu");
    assert_eq!(lint.str_of("recipe"), Some("bash -n scripts/sweep.sh"));
    assert_eq!(lint.object_of("maintenance").and_then(|m| m.strings_of("cases")), Some(Vec::new()));
    assert_eq!(lint.str_of("counts_reason"), Some("a lint gate reports no test counts"));
    let l1 = companion_record(&sweep::SWEEP, "wsl2-ubuntu", "L1").expect("L1 on WSL2");
    let attachment = l1.object_of("maintenance").expect("attachment");
    assert_eq!(attachment.strings_of("cases").map(|cases| cases.len()), Some(sweep::CASES.len()));
    assert_eq!(attachment.strings_of("inputs"), Some(sweep::SWEEP.inputs().into_iter().map(str::to_owned).collect()));
    assert!(companion_record(&sweep::SWEEP, "macos-latest", "lint").is_none(), "syntax runs once, on the lint host");
    assert!(companion_record(&sweep::SWEEP, "windows-latest", "L1").is_none(), "Windows runs the PowerShell sweep");
    assert!(companion_record(&sweep::SWEEP, "ubuntu-latest", "check").is_none());
}

#[test]
fn an_unclaimed_or_misclaimed_registration_is_a_registry_defect() {
    let claims = |pairs: &[(&str, &[&str])]| -> BTreeMap<String, Vec<String>> {
        pairs.iter().map(|(package, suites)| ((*package).to_owned(), owned(suites))).collect()
    };
    let problems = validate_suite_registry(suite_registry(), &claims(&[]));
    assert!(
        problems.contains(&"maintenance suite 'sweep' is registered to 'repo-deps' but no package declares it, so nothing schedules it".to_owned()),
        "{problems:?}"
    );
    let problems = validate_suite_registry(suite_registry(), &claims(&[("test-toolkit", &["sweep"])]));
    assert!(problems.contains(&"suite 'sweep' is declared by 'test-toolkit' but registered to 'repo-deps'".to_owned()), "{problems:?}");
    let problems = validate_suite_registry(suite_registry(), &claims(&[("repo-deps", &["sweep"]), ("test-toolkit", &["sweep"])]));
    assert!(problems.iter().any(|problem| problem.starts_with("suite 'sweep' is declared by ['repo-deps', 'test-toolkit']")), "{problems:?}");
    let problems = validate_suite_registry(suite_registry(), &claims(&[("repo-deps", &["sweep"])]));
    assert!(!problems.iter().any(|problem| problem.contains("'sweep'")), "{problems:?}");
}

// ---------------------------------------------------------------------------
// What a change selects
// ---------------------------------------------------------------------------

#[test]
fn a_sweep_only_pull_request_selects_its_focused_checks_and_no_owner_rust_work() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let plan = checkout(&table, &[repo_deps()]).plan(&inputs(&[SWEEP_SCRIPT], Some("pull_request")));
    assert_eq!(
        cell_keys(&plan),
        [key("repo-deps", "ubuntu-latest", "lint"), key("repo-deps", "ubuntu-latest", "L1"), key("repo-deps", "macos-latest", "L1")]
    );
    for (_, environment, gate) in cell_keys(&plan) {
        assert_focused(cell(&plan, "repo-deps", &environment, &gate).expect("a cell"));
    }
    let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert_eq!(companion(lint, "sweep").str_of("recipe"), Some("bash -n scripts/sweep.sh"));
    let l1 = cell(&plan, "repo-deps", "macos-latest", "L1").expect("macOS L1");
    let attachment = companion(l1, "sweep").object_of("maintenance").expect("attachment");
    assert_eq!(attachment.strings_of("cases").map(|cases| cases.len()), Some(7));
    assert_eq!(l1.str_of("compile_coverage_from"), Some(""));
    assert!(list(&plan, "builds").is_empty(), "no Rust archive is built for a Bash check");
    let owner = record(&plan, "repo-deps").expect("the owner's record");
    assert_eq!(owner.strings_of("gates"), Some(owned(&["lint", "L1"])));
    assert_eq!(owner.strings_of("targets"), Some(Vec::new()));
    assert_eq!(owner.strings_of("companion_suites"), Some(owned(&["sweep"])));
    assert_eq!(owner.object_of("native").map(Object::len), Some(0), "a Bash check needs no native library");
    assert!(owner.str_of("selection_reason").is_some_and(|reason| reason.starts_with("maintenance input scripts/sweep.sh changed")));
    assert!(!texts(&plan, "source_packages").contains(&"repo-deps".to_owned()), "the script is not owner source");
    assert!(texts(&plan, "reverse_dependencies").is_empty(), "a script-only contract creates no dependent work");
}

/// One cell, which builds nothing: an edit to a script nothing runs.
#[test]
fn a_sync_recipe_only_change_plans_one_syntax_check() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = with_sync_recipe(&table);
    for event in ["pull_request", "push"] {
        let plan = fixture.plan(&inputs(&["scripts/sync-recipe.sh"], Some(event)));
        assert_eq!(cell_keys(&plan), [key("repo-deps", "ubuntu-latest", "lint")], "{event}");
        let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
        assert_eq!(companion_names(lint), ["sync-recipe"], "{event}");
        assert_eq!(companion(lint, "sync-recipe").str_of("recipe"), Some("bash -n scripts/sync-recipe.sh"));
        assert_eq!(lint.bool_of("companions_only"), Some(true));
        assert_eq!(lint.strings_of("target_kinds"), Some(Vec::new()));
        assert!(list(&plan, "builds").is_empty(), "{event}");
        assert!(!texts(&plan, "source_packages").contains(&"repo-deps".to_owned()));
    }
}

#[test]
fn the_sync_check_joins_the_lint_another_selection_needs() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = with_sync_recipe(&table);
    let both = fixture.plan(&inputs(&["scripts/sync-recipe.sh", SWEEP_SCRIPT], Some("pull_request")));
    let lint = cell(&both, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert_eq!(companion_names(lint), ["sweep", "sync-recipe"]);
    assert_eq!(lint.bool_of("companions_only"), Some(true));
    let source = fixture.plan(&inputs(&["scripts/sync-recipe.sh", OWNER_SOURCE], Some("pull_request")));
    let lint = cell(&source, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert!(companion_names(lint).contains(&"sync-recipe".to_owned()));
    assert!(!lint.contains("companions_only"), "Clippy runs beside it");
}

/// A plan that needs a maintenance shape is never written under a
/// generation that predates it: asking for 10 or 11 is refused by the
/// planner's own validation, at the record that carries the shape.
#[test]
fn a_predecessor_generation_refuses_a_plan_that_needs_a_maintenance_shape() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    for generation in [EARLIER_PLAN_SCHEMA_VERSION, EARLIER_REPORTING_PLAN_SCHEMA_VERSION] {
        let mut scope = inputs(&[SWEEP_SCRIPT], Some("pull_request"));
        scope.plan_generation = generation;
        let message = runtime_error(&fixture, &scope);
        assert!(
            message.starts_with(&format!(
                "the calculated plan is invalid: malformed-receipt: resolved plan version {generation} cell \
                 repo-deps/ubuntu-latest/lint companions[0] carries maintenance, which no version before 12 defines"
            )),
            "{generation}: {message}"
        );
    }
}

#[test]
fn the_event_schedule_decides_where_the_bash_cases_run_and_windows_never_gets_one() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    let push = fixture.plan(&inputs(&[SWEEP_SCRIPT], Some("push")));
    assert_eq!(
        cell_keys(&push),
        [
            key("repo-deps", "ubuntu-latest", "lint"),
            key("repo-deps", "ubuntu-latest", "L1"),
            key("repo-deps", "wsl2-ubuntu", "L1"),
        ]
    );
    let wsl = cell(&push, "repo-deps", "wsl2-ubuntu", "L1").expect("the WSL2 cell");
    assert_focused(wsl);
    assert!(list(&push, "builds").is_empty(), "the WSL2 Bash run needs no Linux-produced archive");
    let pull_request = fixture.plan(&inputs(&[SWEEP_SCRIPT], Some("pull_request")));
    assert!(cell(&pull_request, "repo-deps", "wsl2-ubuntu", "L1").is_none(), "a pull request defers WSL2");
}

#[test]
fn the_fixture_runner_and_the_registration_record_select_the_same_checks() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    let expected = cell_keys(&fixture.plan(&inputs(&[SWEEP_SCRIPT], Some("pull_request"))));
    for path in ["scripts/sweep-tests.sh", "ci-planner/lib/src/maintenance/sweep.rs"] {
        let plan = fixture.plan(&inputs(&[path], Some("pull_request")));
        assert_eq!(cell_keys(&plan), expected, "{path}");
        assert!(list(&plan, "builds").is_empty(), "{path}");
    }
}

#[test]
fn a_removed_or_renamed_script_with_a_surviving_registration_is_refused_by_path() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let mut fixture = checkout(&table, &[repo_deps()]);
    fixture.files.remove(SWEEP_SCRIPT);
    let expected = "maintenance suite 'sweep' requires scripts/sweep.sh, which is not a file in this snapshot";
    let mut deletion = inputs(&[SWEEP_SCRIPT], Some("pull_request"));
    deletion.deleted = owned(&[SWEEP_SCRIPT]);
    let message = runtime_error(&fixture, &deletion);
    assert!(message.starts_with("the maintenance registrations do not match this snapshot: "), "{message}");
    assert!(message.contains(expected), "{message}");
    let mut rename = inputs(&["scripts/sweep-v2.sh"], Some("pull_request"));
    rename.renamed_from = owned(&[SWEEP_SCRIPT]);
    assert!(runtime_error(&fixture, &rename).contains(expected));
    // Every plan over that snapshot is refused, not only the one naming it.
    assert!(runtime_error(&fixture, &inputs(&[OWNER_SOURCE], Some("pull_request"))).contains(expected));
}

#[test]
fn a_deleted_script_alone_selects_its_checks_while_the_registration_still_binds_a_file() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    // The fixture runner's own removal is witnessed by the deleted list.
    let mut removed = inputs(&[], Some("pull_request"));
    removed.deleted = owned(&["scripts/sweep-tests.sh"]);
    removed.files = owned(&["scripts/sweep-tests.sh"]);
    let mut without = checkout(&table, &[repo_deps()]);
    without.files.remove("scripts/sweep-tests.sh");
    assert!(runtime_error(&without, &removed).contains("requires scripts/sweep-tests.sh"));
    // The old name of a rename selects, too, while the file still exists.
    let mut renamed = inputs(&["docs/sweep.md"], Some("pull_request"));
    renamed.renamed_from = owned(&[SWEEP_SCRIPT]);
    assert_eq!(cell_keys(&fixture.plan(&renamed)).len(), 3);
}

#[test]
fn owner_rust_source_keeps_its_gates_and_runs_the_checks_beside_them() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    let rust = fixture.plan(&inputs(&[OWNER_SOURCE], Some("pull_request")));
    let mixed = fixture.plan(&inputs(&[SWEEP_SCRIPT, OWNER_SOURCE], Some("pull_request")));
    for plan in [&rust, &mixed] {
        let keys = cell_keys(plan);
        let unique: BTreeSet<_> = keys.iter().cloned().collect();
        assert_eq!(unique.len(), keys.len(), "one cell per package, environment, and gate: {keys:?}");
        let lint = cell(plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
        assert!(!lint.contains("companions_only"), "Clippy runs for owner source");
        assert_eq!(lint.strings_of("target_kinds"), Some(owned(&["lib", "bin", "test"])));
        assert_eq!(companion_names(lint), ["sweep"]);
        let ubuntu = cell(plan, "repo-deps", "ubuntu-latest", "L1").expect("ubuntu L1");
        assert!(ubuntu.contains("build") && !ubuntu.contains("companions_only"));
        let mut names = companion_names(ubuntu);
        names.sort();
        assert_eq!(names, every_ubuntu_companion());
        let macos = cell(plan, "repo-deps", "macos-latest", "L1").expect("macOS L1");
        assert!(macos.contains("build"));
        assert_eq!(companion_names(macos), ["sweep"]);
        assert_eq!(texts(plan, "source_packages"), owned(&["repo-deps"]));
    }
    assert_eq!(cell_keys(&rust), cell_keys(&mixed));
    assert_eq!(list(&rust, "builds").len(), 2);
}

#[test]
fn unregistered_scripts_ci_inputs_and_the_powershell_sweep_keep_broad_ownership() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    for path in ["scripts/check-comments.sh", "scripts/ci/completion.py", ".github/ci/sidecars.json", "scripts/windows-cargo-sweep.ps1"] {
        let plan = fixture.plan(&inputs(&[path], Some("pull_request")));
        let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").unwrap_or_else(|| panic!("{path}: no lint"));
        assert!(!lint.contains("companions_only"), "{path}: Clippy stood down");
        let ubuntu = cell(&plan, "repo-deps", "ubuntu-latest", "L1").unwrap_or_else(|| panic!("{path}: no L1"));
        assert!(ubuntu.contains("build"), "{path}: no owner archive");
        assert!(companion_names(ubuntu).contains(&"test_schema.py".to_owned()), "{path}: CI companions dropped");
    }
    // The PowerShell sweep's Windows cell is the owner's ordinary L1: the
    // Bash registration does not claim it and attaches nothing there.
    let push = fixture.plan(&inputs(&["scripts/windows-cargo-sweep.ps1"], Some("push")));
    let windows = cell(&push, "repo-deps", "windows-latest", "L1").expect("the Windows cell");
    assert!(windows.contains("build"));
    assert!(companion_names(windows).is_empty(), "{windows:?}");
}

#[test]
fn a_changed_document_read_by_the_owner_shares_its_cells_with_the_checks() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()])
        .file("docs/guide.md", "# guide\n")
        .file("scripts/tests/repo_deps.rs", "#[test]\nfn reads_the_guide() {\n    let _ = include_str!(\"../../docs/guide.md\");\n}\n");
    let reader_only = fixture.plan(&inputs(&["docs/guide.md"], Some("pull_request")));
    let narrowed = cell(&reader_only, "repo-deps", "ubuntu-latest", "L1").expect("the reader cell");
    let filter = narrowed.str_of("test_filter").expect("a narrowed filter").to_owned();
    assert!(companion_names(narrowed).is_empty(), "control: a reader alone carries no maintenance check");

    let plan = fixture.plan(&inputs(&[SWEEP_SCRIPT, "docs/guide.md"], Some("pull_request")));
    assert_eq!(
        cell_keys(&plan),
        [key("repo-deps", "ubuntu-latest", "lint"), key("repo-deps", "ubuntu-latest", "L1"), key("repo-deps", "macos-latest", "L1")]
    );
    for environment in ["ubuntu-latest", "macos-latest"] {
        let shared = cell(&plan, "repo-deps", environment, "L1").expect("the shared cell");
        assert!(!shared.contains("companions_only"), "both components execute");
        assert_eq!(shared.str_of("test_filter"), Some(filter.as_str()), "the reader keeps its exact filter");
        assert_eq!(companion_names(shared), ["sweep"]);
    }
    let shared = cell(&plan, "repo-deps", "ubuntu-latest", "L1").expect("the shared cell");
    assert!(shared.contains("build") && shared.contains("profile"));
    let reason = shared.str_of("selection_reason").expect("a reason");
    assert!(reason.contains("maintenance input scripts/sweep.sh") && reason.contains("test input docs/guide.md"), "{reason}");
    assert_focused(cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint"));
    let producers: Vec<&str> = list(&plan, "builds").iter().filter_map(|build| build.str_of("producer")).collect();
    assert_eq!(producers, ["macos-latest", "ubuntu-latest"]);
}

#[test]
fn a_full_run_attaches_the_checks_and_wsl2_runs_them_beside_its_governed_cargo_gap() {
    let table = every_environment_after_merge();
    let fixture = checkout(&table, &[repo_deps()]);
    let mut full = inputs(&[], Some("push"));
    full.force_all = true;
    full.plan_generation = REPORTING_PLAN_SCHEMA_VERSION;
    let plan = fixture.plan(&full);
    let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert!(!lint.contains("companions_only"));
    assert_eq!(companion_names(lint), ["sweep"]);
    assert_eq!(companion_names(cell(&plan, "repo-deps", "macos-latest", "L1").expect("macOS")), ["sweep"]);
    let windows = cell(&plan, "repo-deps", "windows-latest", "L1").expect("Windows");
    assert!(companion_names(windows).is_empty());
    let wsl = cell(&plan, "repo-deps", "wsl2-ubuntu", "L1").expect("WSL2");
    assert_eq!(wsl.str_of("execution"), Some("execute"), "the Bash cases still run");
    assert_eq!(wsl.bool_of("companions_only"), Some(true));
    assert_eq!(companion_names(wsl), ["sweep"]);
    assert!(!wsl.contains("gap") && !wsl.contains("build"));
    let gap = wsl.object_of("cargo_gap").expect("the Cargo half's gap");
    assert_eq!(gap.str_of("capability"), Some("cargo_toolchain"));
    assert_eq!(gap.bool_of("governed"), Some(true));
    assert!(wsl.str_of("selection_reason").is_some_and(|reason| reason.contains("accepted gap (cargo_toolchain)")));
    let requirement = list(&plan, "reporting_requirements")
        .into_iter()
        .find(|row| row.str_of("package") == Some("repo-deps") && row.str_of("environment") == Some("wsl2-ubuntu"))
        .expect("the WSL2 requirement");
    let coverage = requirement.object_of("coverage").expect("coverage");
    assert_eq!(coverage.str_of("mode"), Some("native"), "a Bash run in the guest is native");
    assert_eq!(coverage.bool_of("companions_only"), Some(true));
    assert!(coverage.contains("cargo_gap") && !coverage.contains("profile"));
}

#[test]
fn a_release_readiness_plan_for_the_owner_includes_the_checks() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps()]);
    let release = ScopeInputs {
        release_packages: Some(owned(&["repo-deps"])),
        release_eligible: BTreeSet::from(["repo-deps".to_owned()]),
        ..inputs(&[], None)
    };
    let plan = fixture.plan(&release);
    let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert_eq!(companion_names(lint), ["sweep"]);
    for environment in ["ubuntu-latest", "macos-latest"] {
        let l1 = cell(&plan, "repo-deps", environment, "L1").unwrap_or_else(|| panic!("{environment}"));
        assert!(companion_names(l1).contains(&"sweep".to_owned()), "{environment}");
    }
}

#[test]
fn the_archive_guard_keeps_its_cell_beside_the_checks() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let members = [member("alpha-core", "alpha/lib", &["lib"]), test_toolkit_claiming(&[]), repo_deps()];
    let fixture = checkout(&table, &members);
    let plan = fixture.plan(&inputs(&[SWEEP_SCRIPT, "alpha/lib/src/lib.rs"], Some("pull_request")));
    let guard = cell(&plan, "test-toolkit", "ubuntu-latest", "lint").expect("the guard cell");
    assert_eq!(companion_names(guard), ["archive-path-guard"]);
    assert_focused(cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("sweep lint"));
    assert!(cell(&plan, "alpha-core", "ubuntu-latest", "lint").is_some());
    // A deleted eligible source still selects the guard; a sweep change alone does not.
    let mut deletion = inputs(&[SWEEP_SCRIPT, "alpha/lib/src/old.rs"], Some("pull_request"));
    deletion.deleted = owned(&["alpha/lib/src/old.rs"]);
    assert!(cell(&fixture.plan(&deletion), "test-toolkit", "ubuntu-latest", "lint").is_some());
    let alone = fixture.plan(&inputs(&[SWEEP_SCRIPT], Some("pull_request")));
    assert!(cell(&alone, "test-toolkit", "ubuntu-latest", "lint").is_none(), "scripts/ is outside the guard's scan");
}

#[test]
fn an_owner_that_depends_on_changed_source_compiles_in_its_own_lint_cell() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let members = [member("alpha-core", "alpha/lib", &["lib"]), repo_deps().depends_on("alpha-core")];
    let plan = checkout(&table, &members).plan(&inputs(&[SWEEP_SCRIPT, "alpha/lib/src/lib.rs"], Some("pull_request")));
    let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert!(!lint.contains("companions_only"), "Clippy joins the syntax check");
    assert_eq!(companion_names(lint), ["sweep"]);
    assert!(lint.str_of("selection_reason").is_some_and(|reason| reason.contains("compiles it against alpha-core")));
    assert!(texts(&plan, "reverse_dependencies").is_empty());
    assert!(record(&plan, "alpha-core").is_some_and(|entry| !entry.contains("dependent_seam")));
    assert_focused(cell(&plan, "repo-deps", "macos-latest", "L1").expect("macOS"));
}

/// A member claiming `claims` among its companion suites, with `repo-deps`'s
/// shape otherwise.
fn claiming<S: AsRef<str>>(name: &'static str, directory: &'static str, claims: &[S]) -> Member {
    member(name, directory, &["lib", "bin", "test"])
        .ci(&format!(r#"{{"tests": {{"tiers": ["L1"], "companion-suites": {}}}}}"#, suite_list(claims)))
}

/// `test-toolkit` claiming every ordinary companion the registry gives it,
/// and `extra`.
fn test_toolkit_claiming(extra: &[&str]) -> Member {
    let mut claims = registered_companions("test-toolkit");
    claims.extend(extra.iter().map(|suite| (*suite).to_owned()));
    claiming("test-toolkit", "tools/test-toolkit", &claims)
}

/// `repo-deps` claiming every ordinary companion the registry gives it, but
/// not `sweep`.
fn repo_deps_without_sweep() -> Member {
    let claims = registered_companions("repo-deps");
    member("repo-deps", "scripts", &["lib", "bin", "test"])
        .ci(&format!(r#"{{"tests": {{"tiers": ["L1"], "companion-suites": {}}}}}"#, suite_list(&claims)))
}

const OWNERSHIP_REFUSAL: &str = "the suite registrations are not claimed as registered: ";

/// The located refusal every plan over `members` gets, whatever it asks
/// for: a diff naming the script, owner source, a full run, and a release
/// plan for every member.
#[track_caller]
fn refused_everywhere(members: &[Member], expected: &str) {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, members);
    let names: Vec<String> = members.iter().map(|member| member.name.to_owned()).collect();
    let mut full = inputs(&[], Some("push"));
    full.force_all = true;
    let release = ScopeInputs {
        release_packages: Some(names.clone()),
        release_eligible: names.iter().cloned().collect(),
        ..inputs(&[], None)
    };
    for (label, scope) in [
        ("script", inputs(&[SWEEP_SCRIPT], Some("pull_request"))),
        ("owner source", inputs(&[OWNER_SOURCE], Some("pull_request"))),
        ("full run", full),
        ("release readiness", release),
    ] {
        let message = runtime_error(&fixture, &scope);
        assert!(message.starts_with(OWNERSHIP_REFUSAL), "{label}: {message}");
        assert!(message.contains(expected), "{label}: {message}");
    }
}

#[test]
fn a_registration_claimed_once_by_its_owner_plans_every_mode() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let fixture = checkout(&table, &[repo_deps(), test_toolkit_claiming(&[])]);
    assert_eq!(cell_keys(&fixture.plan(&inputs(&[SWEEP_SCRIPT], Some("pull_request")))).len(), 3, "the focused checks");
    let mut full = inputs(&[], Some("push"));
    full.force_all = true;
    assert!(cell(&fixture.plan(&full), "repo-deps", "ubuntu-latest", "lint").is_some());
    let release = ScopeInputs {
        release_packages: Some(owned(&["repo-deps"])),
        release_eligible: BTreeSet::from(["repo-deps".to_owned()]),
        ..inputs(&[], None)
    };
    assert!(cell(&fixture.plan(&release), "repo-deps", "ubuntu-latest", "lint").is_some());
}

#[test]
fn an_unclaimed_registration_refuses_every_plan_naming_its_owner() {
    refused_everywhere(
        &[repo_deps_without_sweep()],
        "maintenance suite 'sweep' is registered to 'repo-deps' but no package declares it",
    );
}

#[test]
fn a_registration_claimed_by_another_package_refuses_every_plan_naming_both() {
    refused_everywhere(
        &[repo_deps_without_sweep(), test_toolkit_claiming(&["sweep"])],
        "suite 'sweep' is declared by 'test-toolkit' but registered to 'repo-deps'",
    );
}

#[test]
fn a_registration_claimed_twice_refuses_every_plan_naming_each_claimant() {
    refused_everywhere(
        &[repo_deps(), test_toolkit_claiming(&["sweep"])],
        "suite 'sweep' is declared by ['repo-deps', 'test-toolkit']",
    );
}

/// A snapshot that does not carry a registration's record predates it (a
/// historical tree, or a fixture of one): nothing claims it, so it is not in
/// force there, and the script keeps its broad ownership.
#[test]
fn a_snapshot_without_the_registration_record_plans_its_scripts_broadly() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let (path, recipe) = DISTRIBUTION_RECIPE;
    let plan = Fixture::new(&table, &[repo_deps_without_sweep()]).file(path, recipe).plan(&inputs(&[SWEEP_SCRIPT], Some("pull_request")));
    let lint = cell(&plan, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert!(!lint.contains("companions_only"));
    assert!(companion_names(lint).is_empty());
}

// --- hosted projection of the focused cells ----------------------------------

#[test]
fn a_bash_only_push_projects_no_owner_and_preflights_only_the_scope_host() {
    let table = every_environment_after_merge();
    let plan = checkout(&table, &[repo_deps()]).plan(&inputs(&[SWEEP_SCRIPT], Some("push")));
    assert_eq!(
        plan.strings_of("preflight_os"),
        Some(owned(&["ubuntu-latest"])),
        "no focused cell verifies a Rust toolchain, so only the scope host preflights"
    );
    assert_eq!(
        plan.get("job_estimate").and_then(Json::as_u64),
        Some(4),
        "four focused cells, the WSL2 guest included, each one job with no Linux producer"
    );
    let outcome = ci_planner::projection::project_workflow(&Json::Object(plan.clone()), crate::selection::scope::today())
        .expect("a Bash-only plan projects");
    let scope = outcome.stdout.as_object().expect("the scope document");
    for name in ["build_owners", "build_slices", "build_artifacts"] {
        assert_eq!(scope.array_of(name).map(<[Json]>::len), Some(0), "{name}");
    }
    assert_eq!(scope.strings_of("preflight_os"), Some(owned(&["ubuntu-latest"])));
    let rows = scope.object_of("area_rows").and_then(|rows| rows.object_of("root")).expect("the root area's rows");
    let wsl = rows.array_of("wsl").expect("the WSL2 rows");
    assert_eq!(wsl.len(), 1, "the guest's Bash cell keeps its own WSL2 row");
    assert_eq!(wsl[0].as_object().and_then(|row| row.str_of("environment")), Some("wsl2-ubuntu"));
}

#[test]
fn a_mixed_push_counts_the_wsl2_bash_cell_once_and_builds_nothing_for_it() {
    let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
    let plan = checkout(&table, &[repo_deps()]).plan(&inputs(&[SWEEP_SCRIPT, OWNER_SOURCE], Some("push")));
    let wsl = cell(&plan, "repo-deps", "wsl2-ubuntu", "L1").expect("the WSL2 cell");
    assert_eq!(wsl.bool_of("companions_only"), Some(true));
    assert!(wsl.contains("cargo_gap"), "the Cargo half stays a governed gap");
    for build in list(&plan, "builds") {
        let consumers = build.array_of("consumers").unwrap_or_default();
        assert!(
            consumers.iter().all(|consumer| consumer.as_object().and_then(|entry| entry.str_of("environment")) != Some("wsl2-ubuntu")),
            "no archive is built for the guest's Bash run: {build:?}"
        );
    }
    let executing = list(&plan, "cells").iter().filter(|cell| cell.str_of("execution") == Some("execute")).count();
    assert_eq!(
        plan.get("job_estimate").and_then(Json::as_u64),
        Some(executing as u64),
        "the archive-only guest's Bash cell is one job, not a builder plus a guest"
    );
}

#[test]
fn cells_whose_companions_are_all_bound_attachments_are_reusable_and_a_lint_of_them_never_is() {
    let table = every_environment_after_merge();
    let fixture = checkout(&table, &[repo_deps()])
        .file("docs/guide.md", "# guide\n")
        .file("scripts/tests/repo_deps.rs", "#[test]\nfn reads_the_guide() {\n    let _ = include_str!(\"../../docs/guide.md\");\n}\n");
    let focused = fixture.plan(&inputs(&[SWEEP_SCRIPT], Some("push")));
    for environment in ["ubuntu-latest", "macos-latest", "wsl2-ubuntu"] {
        let l1 = cell(&focused, "repo-deps", environment, "L1").expect("a Bash L1 cell");
        assert_eq!(l1.bool_of("companions_only"), Some(true));
        assert_eq!(l1.bool_of("reusable"), Some(true), "{environment}: its Bash proof is environment-bound");
    }
    let lint = cell(&focused, "repo-deps", "ubuntu-latest", "lint").expect("lint");
    assert_eq!(lint.bool_of("reusable"), Some(false), "a recorded lint proves Clippy, which this cell does not run");

    let mixed = fixture.plan(&inputs(&[SWEEP_SCRIPT, "docs/guide.md"], Some("push")));
    let shared = cell(&mixed, "repo-deps", "ubuntu-latest", "L1").expect("the shared cell");
    assert!(shared.contains("test_filter") && !shared.contains("companions_only"));
    assert_eq!(
        shared.bool_of("reusable"),
        Some(true),
        "a narrowed reader beside bound attachments is reusable from an exact-filter result"
    );
}

/// Every plan the planner writes for a maintenance change, under both
/// current generations, is read by the evidence client's qualification
/// reader (`evidence_client::qualification::Plan`), the one `evidence-client
/// inputs`, `verify`, capture, and hosted emission load. Under version 13
/// its requirement rows say what the producers run: a companion-only L1 is
/// native with no profile on every environment (WSL2 included, never an
/// archive), a governed Cargo gap rides beside the Bash work it leaves
/// required, the syntax lint is companion-only, and an ordinary Cargo L1
/// keeps its profile.
#[test]
fn the_evidence_reader_reads_every_maintenance_plan_the_planner_writes_under_both_generations() {
    use evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION;
    use evidence_client::qualification::{CoverageMode, Plan, PlanGeneration, ReportingFacts, Requirement};

    let table = every_environment_after_merge();
    let fixture = checkout(&table, &[repo_deps()])
        .file("docs/guide.md", "# guide\n")
        .file("scripts/tests/repo_deps.rs", "#[test]\nfn reads_the_guide() {\n    let _ = include_str!(\"../../docs/guide.md\");\n}\n");
    let scenarios: [(&str, &[&str], &str); 5] = [
        ("sweep-only pull request", &[SWEEP_SCRIPT], "pull_request"),
        ("sweep-only push", &[SWEEP_SCRIPT], "push"),
        ("sweep beside a narrowed reader", &[SWEEP_SCRIPT, "docs/guide.md"], "pull_request"),
        ("owner source on a pull request", &[OWNER_SOURCE], "pull_request"),
        ("owner source on a push", &[OWNER_SOURCE], "push"),
    ];
    for generation in [RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION] {
        for (name, files, event) in scenarios {
            let mut scope = inputs(files, Some(event));
            scope.plan_generation = generation;
            let written = fixture.plan(&scope);
            let plan = Plan::from_value(&Json::Object(written.clone()), name)
                .unwrap_or_else(|error| panic!("{generation} {name}: the evidence reader refused the plan: {error}"));
            assert_eq!(plan.generation().number(), generation, "{name}");
            let reporting = match plan.reporting() {
                ReportingFacts::Unknown { generation: read } => {
                    assert_eq!(read, PlanGeneration::V14, "{name}");
                    continue;
                }
                ReportingFacts::Known(reporting) => reporting,
            };
            let row = |environment: &str, gate: &str| -> Option<&Requirement> {
                reporting
                    .requirements()
                    .iter()
                    .find(|row| row.cell.package == "repo-deps" && row.cell.environment == environment && row.cell.gate == gate)
            };
            let bash_only = |row: &Requirement| {
                assert!(row.coverage.companions_only && row.coverage.companions == ["sweep"], "{name}: {row:?}");
                assert_eq!((row.coverage.mode, row.coverage.profile.as_deref()), (CoverageMode::Native, None), "{name}: {row:?}");
                assert!(row.coverage.target_kinds.is_empty(), "{name}: {row:?}");
            };
            let source = files.contains(&OWNER_SOURCE);
            let lint = row("ubuntu-latest", "lint").expect("the lint row");
            assert_eq!(lint.coverage.companions_only, !source, "{name}: the syntax lint is companion-only exactly without owner source");
            if source {
                let cargo = row("ubuntu-latest", "L1").expect("the Cargo row");
                assert!(!cargo.coverage.companions_only, "{name}");
                assert_eq!((cargo.coverage.mode, cargo.coverage.profile.is_some()), (CoverageMode::NativeOrArchive, true), "{name}");
            } else if !files.contains(&"docs/guide.md") {
                bash_only(row("macos-latest", "L1").expect("the macOS row"));
            }
            if files == [SWEEP_SCRIPT] {
                bash_only(row("ubuntu-latest", "L1").expect("the Ubuntu row"));
            }
            // WSL2 is reported on every event and dispatched only on a push.
            let wsl = row("wsl2-ubuntu", "L1").expect("the WSL2 row");
            bash_only(wsl);
            let cargo = source || files.contains(&"docs/guide.md");
            assert_eq!(wsl.coverage.cargo_gap.is_some(), cargo, "{name}: the Cargo half stands under its gap only when the change selects one");
            assert!(wsl.coverage.cargo_gap.as_ref().is_none_or(|gap| gap.governed), "{name}");
            assert!(!wsl.accepted_gap(), "{name}: the Bash work stays required");
            let dispatched = plan.cell(&wsl.cell).is_some();
            assert_eq!(dispatched, event == "push", "{name}: {wsl:?}");
        }
    }
}
