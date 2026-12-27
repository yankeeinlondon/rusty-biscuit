//! Wiring tests: each input loader reached through the `ci-planner` binary
//! with one good and at most two invalid inputs. A refused input exits with
//! its class (2 for a usage error, 1 for an invalid input), names its
//! location on stderr, prints nothing on stdout, and writes no plan.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use test_toolkit::{Level, expect_level};

fn ci_planner(args: &[&str]) -> Output {
    Command::new(biscuit_test_harness::bin_exe!("ci-planner"))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("run ci-planner")
}

pub(crate) fn path(path: &Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

/// A refusal: the exit class, the location on stderr, and nothing written.
#[track_caller]
fn assert_refused(output: &Output, code: i32, location: &str, plan: &Path) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(code), "stderr: {stderr}");
    assert!(stderr.contains(location), "stderr lacks {location:?}: {stderr}");
    assert!(output.stdout.is_empty(), "stdout: {}", String::from_utf8_lossy(&output.stdout));
    assert!(!plan.exists(), "a refused request wrote {}", plan.display());
}

/// An accepted input: whatever the planner does next, the loader did not
/// refuse it, and stdout is one JSON line exactly when the run succeeded.
#[track_caller]
fn assert_accepted(output: &Output, location: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains(location), "the loader refused a good input: {stderr}");
    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.ends_with('\n') && stdout.lines().count() == 1, "stdout: {stdout}");
    } else {
        assert!(output.stdout.is_empty(), "a failed run printed {}", String::from_utf8_lossy(&output.stdout));
    }
}

/// The documents pull request's carried plan from the reference corpus,
/// with its approvals' expiry moved past any date these tests run on, so
/// plan validation does not depend on today's date.
fn carried_plan(fixture: &Path, into: &Path) -> PathBuf {
    let plan = std::fs::read_to_string(fixture).expect("read the carried plan");
    assert!(plan.contains("\"expiry\":\"2027-01-31\""), "the carried plan's expiry moved");
    let target = into.join("carried.json");
    std::fs::write(&target, plan.replace("\"expiry\":\"2027-01-31\"", "\"expiry\":\"9999-12-31\"")).expect("write the carried plan");
    target
}

pub(crate) fn write(directory: &Path, name: &str, text: &str) -> PathBuf {
    let target = directory.join(name);
    std::fs::write(&target, text).expect("write an input");
    target
}

#[test]
fn compatibility_prints_the_versioned_report() {
    use evidence_client::contracts::Document;
    use evidence_client::plan_contract::transport::PlannerCompatibility;
    let output = ci_planner(&["compatibility", "--json"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(stdout.ends_with('\n') && stdout.lines().count() == 1, "{stdout}");
    let report = PlannerCompatibility::load(stdout.trim_end().as_bytes()).expect("a compatibility report");
    assert_eq!(report.planner_version, env!("CARGO_PKG_VERSION"));
    assert_eq!(report.plan_write, [14, 15]);
    assert_eq!(report.plan_default_write, 14);
    assert_eq!(report.implementation_sha256, ci_planner::context::IMPLEMENTATION_SHA256);
    assert_eq!(report.to_canonical().expect("canonical"), stdout.trim_end(), "printed as its canonical text");
    let output = ci_planner(&["compatibility"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

/// The carried plan's planning context, with `event` as given.
fn planning_context(directory: &Path, event: &str) -> PathBuf {
    planning_context_at(
        directory,
        event,
        "7eecfdf8c710a346b6b16c21bd8107c00b5d70af",
        "67a05ebea9419b08405552e50c606437d963ec0c",
    )
}

/// [`planning_context`] for another revision pair.
fn planning_context_at(directory: &Path, event: &str, base: &str, head: &str) -> PathBuf {
    use evidence_client::contracts::Document;
    use evidence_client::git_inputs::ObjectId;
    use evidence_client::plan_contract::transport::{BUILD_KEY_VERSION, ChangeInventory, DiffKind, PlanningContext};
    let context = PlanningContext {
        repository_id: 1_131_837_348,
        integration_ref: "refs/heads/main".to_owned(),
        base: Some(ObjectId(base.to_owned())),
        head: ObjectId(head.to_owned()),
        tree: ObjectId("3c".repeat(20)),
        diff_kind: DiffKind::Computed,
        change_inventory_sha256: ChangeInventory::new(&["docs/cicd/schema-versions.md".to_owned()], &[], &[]).sha256(),
        event: event.to_owned(),
        request_mode: None,
        full_workspace: false,
        all_environments: false,
        environments: Vec::new(),
        whole_run_proof: None,
        planner_policy_sha256: "5e".repeat(32),
        approval_state_sha256: "6f".repeat(32),
        post_merge_proof: None,
        resolved_plan_version: 10,
        build_key_version: BUILD_KEY_VERSION,
    };
    write(directory, &format!("context-{event}-{head}.json"), &context.to_canonical().expect("a valid context"))
}

#[test]
fn apply_refuses_a_selection_that_contradicts_its_context() {
    let fixture = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let plan = scratch.path().join("plan.json");
    let run = |context: &Path| {
        let _ = std::fs::remove_file(&plan);
        ci_planner(&["apply", "--selection", path(&carried), "--context", path(context), "--plan-out", path(&plan)])
    };
    let matching = planning_context(scratch.path(), "pull_request");
    let output = run(&matching);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    assert!(plan.exists(), "an accepted selection writes its plan");
    let contradicting = planning_context(scratch.path(), "push");
    assert_refused(
        &run(&contradicting),
        1,
        &format!("{}: the selection contradicts its planning context: event is pull_request", path(&contradicting)),
        &plan,
    );
    let not_a_context = write(scratch.path(), "not-a-context.json", r#"{"kind":"plan_context","schema_version":1}"#);
    assert_refused(&run(&not_a_context), 1, &format!("{}: ", path(&not_a_context)), &plan);
}

#[test]
fn plan_out_replaces_the_target_with_the_canonical_plan() {
    let fixture = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9");
    let inputs = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, inputs.path());
    let outputs = tempfile::tempdir().expect("an output directory");
    let target = write(outputs.path(), "plan.json", "an older plan");
    let output = ci_planner(&["project", "--plan", path(&carried), "--plan-out", path(&target)]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(std::fs::read(&target).expect("read the plan"), std::fs::read(&carried).expect("read the input"));
    let names: Vec<String> = std::fs::read_dir(outputs.path())
        .expect("list the output directory")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["plan.json"], "the replacement left a temporary file behind");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(stdout.starts_with('{') && stdout.ends_with("}\n") && stdout.lines().count() == 1);
}

/// `evidence_rejections` is optional in the plan contract, so a plan that
/// validates without it projects (as having none), as `ci-local --plan-in`
/// feeds one through `project`.
#[test]
fn project_reads_an_absent_evidence_rejections_as_none() {
    use ci_planner::doc::{Json, ObjectExt};
    let fixture = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let mut plan = evidence_client::canonical::load_strict(&std::fs::read(&carried).unwrap(), usize::MAX).unwrap();
    let root = plan.as_object_mut().expect("a plan object");
    assert_eq!(root.array_of("evidence_rejections").map(<[Json]>::len), Some(0), "the fixture records none");
    root.remove("evidence_rejections");
    let without = write(scratch.path(), "without.json", &ci_planner::doc::canonical(&plan));
    let output = ci_planner(&["project", "--plan", path(&without), "--resolved-plan"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let projected = evidence_client::canonical::load_strict(output.stdout.trim_ascii_end(), usize::MAX).unwrap();
    assert_eq!(projected.as_object().unwrap().array_of("evidence_rejections").map(<[Json]>::len), Some(0));
}

/// `carried` rewritten as canonical text with its first cell appended again,
/// so the only defect is one repeated `{package, environment, gate}`.
fn repeating_first_cell(carried: &Path, into: &Path) -> PathBuf {
    let mut plan = evidence_client::canonical::load_strict(&std::fs::read(carried).unwrap(), usize::MAX).unwrap();
    let cells = plan.as_object_mut().and_then(|root| root.get_mut("cells")).and_then(|cells| cells.as_array_mut()).unwrap();
    cells.push(cells[0].clone());
    write(into, "repeated.json", &ci_planner::doc::canonical(&plan))
}

#[test]
fn project_refuses_a_plan_that_repeats_a_cell() {
    let fixture = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let plan = scratch.path().join("plan.json");
    let output = ci_planner(&["project", "--plan", path(&carried), "--plan-out", path(&plan)]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    std::fs::remove_file(&plan).expect("the control wrote its plan");
    let repeated = repeating_first_cell(&carried, scratch.path());
    assert_refused(
        &ci_planner(&["project", "--plan", path(&repeated), "--plan-out", path(&plan)]),
        1,
        "the plan to project is invalid: malformed-receipt: resolved plan cells name cell darkmatter/ubuntu-latest/lint twice",
        &plan,
    );
}

#[test]
fn apply_refuses_a_selection_that_repeats_a_cell() {
    let fixture = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let plan = scratch.path().join("plan.json");
    let output = ci_planner(&["apply", "--selection", path(&carried), "--plan-out", path(&plan)]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    std::fs::remove_file(&plan).expect("the control wrote its plan");
    let repeated = repeating_first_cell(&carried, scratch.path());
    assert_refused(
        &ci_planner(&["apply", "--selection", path(&repeated), "--plan-out", path(&plan)]),
        1,
        "the plan to apply evidence to is invalid: malformed-receipt: resolved plan cells name cell darkmatter/ubuntu-latest/lint twice",
        &plan,
    );
}

#[test]
fn release_packages_file_loader() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let checkout = tempfile::tempdir().expect("an empty checkout");
    let plan = scratch.path().join("plan.json");
    let run = |file: &Path| {
        ci_planner(&["select", "--repo", path(checkout.path()), "--release-packages-file", path(file), "--plan-out", path(&plan)])
    };
    let good = write(scratch.path(), "good.json", r#"{"kind":"release_packages","schema_version":1,"packages":[]}"#);
    assert_accepted(&run(&good), "release packages file");
    let bad = write(scratch.path(), "bad.json", r#"{"kind":"releases","schema_version":1,"packages":[]}"#);
    assert_refused(&run(&bad), 1, &format!("release packages file {}: kind is 'releases'", path(&bad)), &plan);
    let absent = scratch.path().join("absent.json");
    assert_refused(&run(&absent), 1, &format!("release packages file {}: unreadable: ", path(&absent)), &plan);
}

#[test]
fn anchors_file_loader() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let checkout = tempfile::tempdir().expect("an empty checkout");
    let plan = scratch.path().join("plan.json");
    let run = |file: &Path, extra: &[&str]| {
        let mut args = vec!["select", "--repo", path(checkout.path()), "--event", "push", "--anchors", path(file), "--plan-out", path(&plan)];
        args.extend_from_slice(extra);
        ci_planner(&args)
    };
    let good = write(scratch.path(), "anchors.json", "{}");
    // The empty checkout has no environment table, so planning fails after
    // the loader; only a refusal naming the anchors file is the loader's.
    assert_accepted(&run(&good, &[]), &format!("[Errno 2] No such file or directory: '{}'", path(&good)));
    let absent = scratch.path().join("absent.json");
    assert_refused(&run(&absent, &[]), 1, "[Errno 2] ", &plan);
    assert!(String::from_utf8_lossy(&run(&absent, &[]).stderr).contains("absent.json"));
    assert_refused(&run(&good, &["--all"]), 2, "--anchors derives every diff itself", &plan);
}

#[test]
fn constraints_directory_loader() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let checkout = tempfile::tempdir().expect("an empty checkout");
    let plan = scratch.path().join("plan.json");
    let store = scratch.path().join("store");
    std::fs::create_dir(&store).expect("create the store");
    write(
        &store,
        "wsl.json",
        r#"{"environment":"wsl2-ubuntu","reason":"already run","owner":"ken","expiry":"9999-12-31"}"#,
    );
    let run = |extra: &[&str]| {
        let mut args = vec!["select", "--repo", path(checkout.path()), "--all", "--constraints", path(&store), "--plan-out", path(&plan)];
        args.extend_from_slice(extra);
        ci_planner(&args)
    };
    assert_accepted(&run(&[]), "constraint store");
    let release = write(scratch.path(), "release.json", r#"{"kind":"release_packages","schema_version":1,"packages":[]}"#);
    assert_refused(
        &run(&["--release-packages-file", path(&release)]),
        2,
        "--release-packages-file selects its packages by name",
        &plan,
    );
    std::fs::create_dir(store.join("unreadable.json")).expect("create a directory record");
    assert_refused(&run(&[]), 1, "cannot read the constraint store at ", &plan);
}

#[test]
fn accepted_cells_and_rejection_loaders() {
    let fixture = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let plan = scratch.path().join("plan.json");
    // An accepted run writes the plan; each run starts without one so a
    // refusal's "nothing written" is its own.
    let run = |flag: &str, file: &Path| {
        let _ = std::fs::remove_file(&plan);
        ci_planner(&["apply", "--selection", path(&carried), flag, path(file), "--plan-out", path(&plan)])
    };
    let cells = write(scratch.path(), "cells.json", "[]");
    assert_accepted(&run("--accepted-cells", &cells), "accepted cell");
    let not_a_list = write(scratch.path(), "object.json", "{}");
    assert_refused(&run("--accepted-cells", &not_a_list), 1, "accepted cells must be a JSON list, got dict", &plan);
    let missing = write(scratch.path(), "missing.json", r#"[{"package":"sniff","environment":"ubuntu-latest"}]"#);
    assert_refused(&run("--accepted-cells", &missing), 1, "is missing ['gate']", &plan);

    let rejections = write(scratch.path(), "rejections.json", r#"["stale-head"]"#);
    assert_accepted(&run("--evidence-rejections", &rejections), "evidence rejections");
    let numbers = write(scratch.path(), "numbers.json", "[1]");
    assert_refused(&run("--evidence-rejections", &numbers), 1, "evidence rejections must be a JSON list of strings", &plan);
}

#[test]
fn blocking_evidence_loader() {
    let fixture = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let plan = scratch.path().join("plan.json");
    // As above: each run starts without a plan.
    let run = |file: &Path| {
        let _ = std::fs::remove_file(&plan);
        ci_planner(&["apply", "--selection", path(&carried), "--blocking-evidence", path(file), "--plan-out", path(&plan)])
    };
    let empty = write(scratch.path(), "empty.json", "[]");
    assert_accepted(&run(&empty), "blocking evidence");
    let object = write(scratch.path(), "object.json", "{}");
    assert_refused(&run(&object), 1, &format!("{}: blocking evidence must be a JSON list, got dict", path(&object)), &plan);
    let elsewhere = write(
        scratch.path(),
        "elsewhere.json",
        r#"[{"package":"zz","environment":"ubuntu-latest","gate":"test","kind":"failure","reason":"r","references":[{"identifier":"i","source":"s"}]}]"#,
    );
    assert_refused(
        &run(&elsewhere),
        1,
        &format!("{} /0 names zz/ubuntu-latest/test, which is not a cell of the plan", path(&elsewhere)),
        &plan,
    );
}

/// Runs `git` in `repository` with no system or global configuration.
pub(crate) fn git(repository: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(repository)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", repository.join("no-global-config"))
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("run git");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("UTF-8 git output").trim().to_owned()
}

/// A repository whose base commit holds the frozen environment table (its
/// approvals' expiries moved past any test date) and `a.txt`, and whose
/// head commit changes `a.txt`: `(base, head)`.
fn planning_repository(repository: &Path) -> (String, String) {
    let table = std::fs::read_to_string(
        biscuit_test_harness::manifest_dir!()
            .join("../tests/fixtures/reference/blobs/de36412ad162595f8fc5e0f33a165ac04b12cc09704cd818e3f86fdddf5e7c0d"),
    )
    .expect("read the frozen environment table");
    let table = table.replace("\"expiry\": \"2026-12-31\"", "\"expiry\": \"9999-12-31\"").replace(
        "\"expiry\": \"2027-01-31\"",
        "\"expiry\": \"9999-12-31\"",
    );
    std::fs::create_dir_all(repository.join(".github/ci")).expect("create .github/ci");
    write(&repository.join(".github/ci"), "environments.json", &table);
    write(repository, "a.txt", "one\n");
    git(repository, &["init", "-q"]);
    git(repository, &["add", "-A"]);
    git(repository, &["commit", "-q", "-m", "base"]);
    let base = git(repository, &["rev-parse", "HEAD"]);
    write(repository, "a.txt", "two\n");
    git(repository, &["commit", "-q", "-am", "head"]);
    (base, git(repository, &["rev-parse", "HEAD"]))
}

/// The `select` flags of the fixture repository's pull request, with the
/// context options.
fn context_args<'a>(repository: &'a Path, base: &'a str, head: &'a str, event: &'a str) -> Vec<&'a str> {
    vec![
        "--repo",
        path(repository),
        "--base",
        base,
        "--head",
        head,
        "--event",
        event,
        "--repository-id",
        "1131837348",
        "--integration-ref",
        "refs/heads/main",
    ]
}

#[test]
fn context_writes_the_planning_context_and_prints_its_key() {
    use evidence_client::contracts::Document;
    use evidence_client::plan_contract::transport::PlanningContext;
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let out = scratch.path().join("context.json");
    let run = |extra: &[&str]| {
        let mut args = vec!["context"];
        args.extend(extra);
        args.extend(["--context-out", path(&out), "--", "a.txt"]);
        ci_planner(&args)
    };
    let output = run(&context_args(repository.path(), &base, &head, "pull_request"));
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let context = PlanningContext::load(&std::fs::read(&out).expect("the context file")).expect("a planning context");
    assert_eq!(context.head.0, head);
    assert_eq!(context.tree.0, git(repository.path(), &["rev-parse", "HEAD^{tree}"]), "the head's tree, read in-process");
    let key = context.sha256().expect("a key");
    assert_eq!(
        String::from_utf8(output.stdout).expect("UTF-8 stdout"),
        format!("{{\"publishable\":true,\"context_sha256\":\"{key}\",\"unpublishable\":null}}\n")
    );
    std::fs::remove_file(&out).expect("remove the context file");

    let anonymous = ["--repo", path(repository.path()), "--base", &base, "--head", &head, "--event", "pull_request"];
    assert_refused(&run(&anonymous), 2, "the following arguments are required: --repository-id", &out);
    let unknown = context_args(repository.path(), &base, "1111111111111111111111111111111111111111", "pull_request");
    assert_refused(&run(&unknown), 1, "could not read the tree of 1111111111111111111111111111111111111111", &out);
}

#[test]
fn reduced_packages_file_loader() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let out = scratch.path().join("context.json");
    let list = write(scratch.path(), "reduced.json", r#"["alpha", "beta"]"#);
    let shared = context_args(repository.path(), &base, &head, "push");
    let proof = "a".repeat(64);
    let proven = ["--proven-event", "pull_request", "--whole-run-proof", &proof];
    let run = |command: &str, proven: &[&str], list: &Path| {
        let mut args = vec![command];
        args.extend(&shared);
        args.extend(proven);
        args.extend(["--reduced-packages-file", path(list), "--context-out", path(&out), "--", "a.txt"]);
        ci_planner(&args)
    };
    let output = run("context", &proven, &list);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    std::fs::remove_file(&out).expect("remove the context file");

    let unproven = run("context", &[], &list);
    assert_refused(&unproven, 2, "argument --reduced-packages-file: requires --proven-event and --whole-run-proof", &out);
    let unsorted = write(scratch.path(), "unsorted.json", r#"["beta", "alpha"]"#);
    assert_refused(&run("context", &proven, &unsorted), 1, "unsorted.json: reduced packages: [1] 'alpha' is out of order", &out);
    let absent = scratch.path().join("absent.json");
    assert_refused(&run("context", &proven, &absent), 1, "absent.json", &out);
    // `select` binds no proof, so it does not offer either list.
    for option in ["--reduced-packages-file", "--lint-packages-file"] {
        let output = ci_planner(&["select", option, path(&list), "--resolved-plan", "--all"]);
        assert_refused(&output, 2, option, &out);
    }

    // The lint list goes through the same loader, under its own name.
    let lint = |proven: &[&str], text: &str| {
        let list = write(scratch.path(), "lint.json", text);
        let mut args = vec!["context"];
        args.extend(&shared);
        args.extend(proven);
        args.extend(["--lint-packages-file", path(&list), "--context-out", path(&out), "--", "a.txt"]);
        ci_planner(&args)
    };
    let output = lint(&proven, r#"["alpha"]"#);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    std::fs::remove_file(&out).expect("remove the context file");
    assert_refused(&lint(&[], r#"["alpha"]"#), 2, "argument --lint-packages-file: requires --proven-event and --whole-run-proof", &out);
    assert_refused(&lint(&proven, r#"["beta", "alpha"]"#), 1, "lint.json: lint packages: [1] 'alpha' is out of order", &out);
}

#[test]
fn resolve_reads_its_context_and_candidates_before_planning() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let make_context = |event: &str| {
        let out = scratch.path().join(format!("context-{event}.json"));
        let mut args = vec!["context"];
        args.extend(context_args(repository.path(), &base, &head, event));
        args.extend(["--context-out", path(&out), "--", "a.txt"]);
        let output = ci_planner(&args);
        assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
        let report = String::from_utf8(output.stdout).expect("UTF-8 stdout");
        let key = report.split('"').nth(5).expect("the context key").to_owned();
        (out, key)
    };
    let (context, key) = make_context("pull_request");
    let plan = scratch.path().join("plan.json");
    let run = |context: &Path, candidates: Option<&Path>| {
        let _ = std::fs::remove_file(&plan);
        let mut args = vec!["resolve"];
        args.extend(context_args(repository.path(), &base, &head, "pull_request"));
        args.extend(["--context", path(context), "--plan-out", path(&plan)]);
        if let Some(candidates) = candidates {
            args.extend(["--candidates", path(candidates)]);
        }
        args.extend(["--", "a.txt"]);
        ci_planner(&args)
    };
    let snapshot = |name: &str, key: &str| {
        let text = ci_planner::adapter::lookup_snapshot_text(key, &Default::default()).expect("a snapshot");
        write(scratch.path(), name, &text)
    };
    // The fixture has no Cargo workspace, so the miss fails while it
    // calculates; only a refusal naming an input file is its loader's.
    let good = snapshot("snapshot.json", &key);
    assert_accepted(&run(&context, Some(&good)), &format!("{}: ", path(&good)));

    let garbage = write(scratch.path(), "garbage.json", &format!("{} {{}}", std::fs::read_to_string(&good).unwrap()));
    assert_refused(&run(&context, Some(&garbage)), 1, &format!("{}: (document)", path(&garbage)), &plan);
    let elsewhere = snapshot("elsewhere.json", &"9c".repeat(32));
    assert_refused(&run(&context, Some(&elsewhere)), 1, "the lookup snapshot was collected for context 9c9c", &plan);
    let (pushed, _) = make_context("push");
    assert_refused(
        &run(&pushed, None),
        1,
        &format!("{}: the planning context is not this request's: event differs", path(&pushed)),
        &plan,
    );
}

#[test]
fn context_of_a_checkout_that_is_not_its_head_is_a_worktree_preview() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let out = scratch.path().join("context.json");
    let run = |head: &str| {
        let mut args = vec!["context"];
        args.extend(context_args(repository.path(), &base, head, "pull_request"));
        args.extend(["--context-out", path(&out), "--", "a.txt"]);
        ci_planner(&args)
    };
    let preview = "{\"publishable\":false,\"context_sha256\":null,\"unpublishable\":\"worktree-preview\"}\n";
    let assert_preview = |output: &Output, why: &str| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), preview);
        assert!(stderr.contains("is not the committed tree of") && stderr.contains(why), "stderr: {stderr}");
        assert!(out.exists(), "a preview still writes its context file");
    };

    write(repository.path(), "a.txt", "edited\n");
    assert_preview(&run(&head), "it has an uncommitted change to a.txt");
    write(repository.path(), "a.txt", "two\n");
    let clean = run(&head);
    assert!(String::from_utf8_lossy(&clean.stdout).starts_with("{\"publishable\":true"), "the restored checkout");
    assert_preview(&run(&base), &format!("its HEAD is {head}, not {base}"));
}

/// An edit made between `context` and `resolve` makes `resolve` a worktree
/// preview, said before anything is planned. The fixture has no Cargo
/// workspace (archive consumers have no Cargo either), so the calculation
/// then fails; that a calculated preview writes no claim, and that a clean
/// one does, is `ci-planner`'s `adapter::checkout` suite.
#[test]
fn resolve_of_a_checkout_edited_after_its_context_is_a_worktree_preview() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let context = scratch.path().join("context.json");
    let (plan, claim) = (scratch.path().join("plan.json"), scratch.path().join("claim.json"));
    let mut args = vec!["context", "--context-out", path(&context)];
    args.extend(context_args(repository.path(), &base, &head, "pull_request"));
    args.extend(["--", "a.txt"]);
    let output = ci_planner(&args);
    assert!(String::from_utf8_lossy(&output.stdout).starts_with("{\"publishable\":true"), "the committed checkout");

    write(repository.path(), "a.txt", "edited after the context\n");
    let mut args = vec!["resolve", "--context", path(&context), "--plan-out", path(&plan), "--claim-out", path(&claim)];
    args.extend(context_args(repository.path(), &base, &head, "pull_request"));
    args.extend(["--", "a.txt"]);
    let output = ci_planner(&args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("is not the committed tree of") && stderr.contains("it has an uncommitted change to a.txt"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("the planning context is not this request's"), "the context file still matches: {stderr}");
    assert_eq!(output.status.code(), Some(1), "the calculation needs a Cargo workspace: {stderr}");
    assert!(!plan.exists() && !claim.exists(), "a failed preview writes nothing");
}

/// The `decision` document `evidence-client verify` prints for `plan`
/// read at `prs/7`, every cell rejected, claiming `plan_sha256`.
fn decision_for(plan: &[u8], head: &str, tree: &str, plan_sha256: &str) -> String {
    use evidence_client::git_inputs::ObjectId;
    use evidence_client::qualification::{DecisionBinding, Plan, decision_document};
    use evidence_client::{CellDecision, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};
    let today = evidence_client::plan_contract::PolicyDate::parse("2026-11-25").expect("a date");
    let selection = ci_planner::validate_selection(plan, today).expect("a canonical selection");
    let repository = RepositoryContext::rusty_biscuit();
    let request = VerificationRequest::new(
        repository.clone(),
        Scope::PullRequest(7),
        ObjectId(head.to_owned()),
        Plan::from_value(selection.plan(), "selection").expect("a plan"),
        selection.cells().to_vec(),
    )
    .expect("a request");
    let decisions = request
        .cells()
        .iter()
        .map(|cell| CellDecision {
            cell: cell.clone(),
            state: CellState::Rejected,
            reasons: Vec::new(),
            evidence: None,
            blocker: None,
            candidates: Vec::new(),
        })
        .collect();
    let result = VerificationResult {
        decisions,
        policy_digest: evidence_client::git_inputs::policy_digest().to_owned(),
        rounds: 1,
        head: Some(request.head().clone()),
        scope: Some(request.scope().clone()),
        ..VerificationResult::default()
    };
    let binding =
        DecisionBinding { plan_sha256: plan_sha256.to_owned(), base: None, tree: ObjectId(tree.to_owned()) };
    evidence_client::canonical::canonical(&decision_document(&repository, &request, &result, &binding))
}

#[test]
fn apply_binds_a_verification_to_its_selection_and_context() {
    let fixture = biscuit_test_harness::manifest_dir!()
        .join("../tests/fixtures/reference/blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let carried = carried_plan(&fixture, scratch.path());
    let bytes = std::fs::read(&carried).expect("read the carried plan");
    let context = planning_context(scratch.path(), "pull_request");
    let head = "67a05ebea9419b08405552e50c606437d963ec0c";
    let tree = "3c".repeat(20);
    let plan = scratch.path().join("plan.json");
    let run = |verification: &Path, extra: &[&str]| {
        let _ = std::fs::remove_file(&plan);
        let mut args = vec![
            "apply",
            "--selection",
            path(&carried),
            "--context",
            path(&context),
            "--verification",
            path(verification),
            "--plan-out",
            path(&plan),
        ];
        args.extend(extra);
        ci_planner(&args)
    };
    let sha256 = evidence_client::canonical::identity(std::str::from_utf8(&bytes).expect("UTF-8 plan"));
    let good = write(scratch.path(), "decision.json", &decision_for(&bytes, head, &tree, &sha256));
    let output = run(&good, &["--scope", "prs/7"]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    assert!(plan.exists(), "a bound verification writes the applied plan");
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert!(stdout.starts_with('{') && stdout.ends_with("}\n") && stdout.lines().count() == 1, "{stdout}");

    let cells = write(scratch.path(), "cells.json", "[]");
    assert_refused(
        &run(&good, &["--scope", "prs/7", "--accepted-cells", path(&cells)]),
        2,
        "argument --accepted-cells: not allowed with argument --verification",
        &plan,
    );
    assert_refused(&run(&good, &[]), 2, "the following arguments are required: --scope", &plan);
    let garbage = write(scratch.path(), "garbage.json", &format!("{}x", std::fs::read_to_string(&good).unwrap()));
    assert_refused(&run(&garbage, &["--scope", "prs/7"]), 1, &format!("{}: (document)", path(&garbage)), &plan);
    let other = write(scratch.path(), "other.json", &decision_for(&bytes, head, &tree, &"9c".repeat(32)));
    assert_refused(&run(&other, &["--scope", "prs/7"]), 1, "evidence-binding: the verification is of plan 9c9c", &plan);
}

/// R1-F3.2 (`2026-11-06-rust-ci-planner` review 1): the darkmatter plan
/// moved to head `2…2`, and a decision for head `1…1` accepting its
/// `darkmatter/ubuntu-latest/L1` cell with passing evidence. The accepted-cell
/// projection of that decision carries no head, so the compatibility overlay
/// reuses the cell; the bound overlay `just ci-local --plan` and the scope job
/// call refuses the decision and writes nothing.
#[test]
fn apply_refuses_a_passing_decision_for_another_head() {
    use evidence_client::git_inputs::ObjectId;
    use evidence_client::qualification::{DecisionBinding, Plan, decision_document};
    use evidence_client::{CellDecision, CellKey, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};
    let original = std::fs::read_to_string(
        biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json"),
    )
    .expect("read the darkmatter plan");
    let (planned, decided) = ("2".repeat(40), "1".repeat(40));
    let moved = original
        .replace("\"head\":\"f999a4cdcc962d8c153730b636afddc56d422017\"", &format!("\"head\":\"{planned}\""))
        .replace("\"expiry\":\"2027-01-31\"", "\"expiry\":\"9999-12-31\"");
    assert_ne!(moved, original, "the fixture's head moved");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let selection = write(scratch.path(), "selection.json", &moved);
    let context = planning_context_at(scratch.path(), "pull_request", "cd5defd9cee26d5ae56864c47b8adc229a76917f", &planned);
    let tree = "3c".repeat(20);

    let today = evidence_client::plan_contract::PolicyDate::parse("2026-11-25").expect("a date");
    let parsed = ci_planner::validate_selection(moved.as_bytes(), today).expect("a canonical selection");
    let repository = RepositoryContext::rusty_biscuit();
    let request = VerificationRequest::new(
        repository.clone(),
        Scope::Main,
        ObjectId(decided.clone()),
        Plan::from_value(parsed.plan(), "selection").expect("a plan"),
        parsed.cells().to_vec(),
    )
    .expect("a request");
    let reused = CellKey { package: "darkmatter".into(), environment: "ubuntu-latest".into(), gate: "L1".into() };
    let decisions = request
        .cells()
        .iter()
        .map(|cell| {
            let accepted = *cell == reused;
            CellDecision {
                cell: cell.clone(),
                state: if accepted { CellState::Accepted } else { CellState::Rejected },
                reasons: Vec::new(),
                evidence: accepted.then(|| {
                    ci_planner::obj! {
                        "package" => "darkmatter",
                        "environment" => "ubuntu-latest",
                        "gate" => "L1",
                        "origin" => "local",
                        "outcome" => "pass",
                        "commit" => decided.as_str(),
                        "measurements" => "1 passed",
                    }
                }),
                blocker: None,
                candidates: Vec::new(),
            }
        })
        .collect();
    let result = VerificationResult {
        decisions,
        policy_digest: evidence_client::git_inputs::policy_digest().to_owned(),
        rounds: 1,
        head: Some(request.head().clone()),
        scope: Some(request.scope().clone()),
        ..VerificationResult::default()
    };
    let binding = DecisionBinding {
        plan_sha256: parsed.sha256().to_owned(),
        base: None,
        tree: ObjectId(tree),
    };
    let decision = write(
        scratch.path(),
        "decision.json",
        &evidence_client::canonical::canonical(&decision_document(&repository, &request, &result, &binding)),
    );
    let plan = scratch.path().join("plan.json");

    let cells = write(
        scratch.path(),
        "cells.json",
        &format!(
            r#"[{{"commit":"{decided}","environment":"ubuntu-latest","gate":"L1","measurements":"1 passed","origin":"local","outcome":"pass","package":"darkmatter"}}]"#
        ),
    );
    let output = ci_planner(&[
        "apply",
        "--selection",
        path(&selection),
        "--accepted-cells",
        path(&cells),
        "--resolved-plan",
        "--plan-out",
        path(&plan),
    ]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let state = |bytes: &[u8]| {
        use ci_planner::doc::ObjectExt;
        let plan = evidence_client::canonical::load_strict(bytes.trim_ascii_end(), usize::MAX).expect("a plan");
        let cells = plan.as_object().and_then(|plan| plan.array_of("cells")).expect("cells").to_vec();
        cells.iter().filter_map(|cell| cell.as_object()).find_map(|cell| {
            (cell.str_of("package") == Some("darkmatter")
                && cell.str_of("environment") == Some("ubuntu-latest")
                && cell.str_of("gate") == Some("L1"))
            .then(|| cell.str_of("state").map(str::to_owned))
            .flatten()
        })
    };
    assert_eq!(state(&output.stdout).as_deref(), Some("reused"), "the head-blind projection is reused");
    assert_eq!(state(&std::fs::read(&selection).expect("the selection")).as_deref(), Some("pending"));
    std::fs::remove_file(&plan).expect("clear the carried plan");

    let output = ci_planner(&[
        "apply",
        "--selection",
        path(&selection),
        "--context",
        path(&context),
        "--verification",
        path(&decision),
        "--scope",
        "main",
        "--resolved-plan",
        "--plan-out",
        path(&plan),
    ]);
    assert_refused(
        &output,
        1,
        &format!("evidence-binding: the verification is of head {decided}, not the context's {planned}"),
        &plan,
    );
}

/// A maintenance registration whose record the checkout carries but no
/// package claims refuses `select` before any plan is written, naming the
/// suite and its registered owner.
#[test]
fn select_refuses_an_unclaimed_maintenance_registration_and_writes_no_plan() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let root = repository.path();
    write(root, "Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha\"]\n");
    std::fs::create_dir_all(root.join("alpha/src")).expect("create alpha/src");
    write(&root.join("alpha"), "Cargo.toml", "[package]\nname = \"alpha-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    write(&root.join("alpha/src"), "lib.rs", "");
    let record = root.join(ci_planner::maintenance::sweep::SWEEP.record_path);
    std::fs::create_dir_all(record.parent().expect("a parent")).expect("create the record's directory");
    std::fs::write(&record, "// fixture\n").expect("write the record");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let plan = scratch.path().join("plan.json");
    let output = ci_planner(&[
        "select",
        "--repo",
        path(root),
        "--base",
        &base,
        "--head",
        &head,
        "--event",
        "pull_request",
        "--resolved-plan",
        "--plan-out",
        path(&plan),
        "--",
        "a.txt",
    ]);
    assert_refused(
        &output,
        1,
        "the suite registrations are not claimed as registered: maintenance suite 'sweep' is registered to \
         'repo-deps' but no package declares it",
        &plan,
    );
}

/// The entry matrix is `ci_planner`'s `policy` tests; this is its refusal as
/// the command reports it.
#[test]
fn select_refuses_a_malformed_just_recipes_entry_and_writes_no_plan() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = planning_repository(repository.path());
    let root = repository.path();
    write(root, "Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha\"]\n");
    std::fs::create_dir_all(root.join("alpha/src")).expect("create alpha/src");
    let entry = "path = \"justfile\"\nbinary = \"l1\"\ntest = \"reads\"\nrecipes = []\n";
    write(
        &root.join("alpha"),
        "Cargo.toml",
        &format!(
            "[package]\nname = \"alpha-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
             [[package.metadata.ci.tests.just-recipes]]\n{entry}"
        ),
    );
    write(&root.join("alpha/src"), "lib.rs", "");
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let plan = scratch.path().join("plan.json");
    let output = ci_planner(&[
        "select",
        "--repo",
        path(root),
        "--base",
        &base,
        "--head",
        &head,
        "--event",
        "pull_request",
        "--resolved-plan",
        "--plan-out",
        path(&plan),
        "--",
        "a.txt",
    ]);
    assert_refused(&output, 1, "just-recipes", &plan);
}

/// `notes-helper` over its pipes: an answer per line, and status 2 for a line
/// it cannot read. `ci_planner`'s own `notes` tests hold the request matrix.
#[test]
fn the_notes_helper_answers_on_stdout_and_refuses_a_bad_line() {
    use std::io::Write;
    use std::process::Stdio;
    expect_level!(Level::L1, Command::new("git").arg("--version").output().is_ok(), "git");
    let directory = tempfile::tempdir().expect("a temporary directory");
    let created = Command::new("git").args(["init", "-q"]).current_dir(directory.path()).status().expect("run git");
    assert!(created.success());
    let commit = "1".repeat(40);
    let good = format!(
        "{{\"additions\":null,\"commit\":\"{commit}\",\"exclusions\":null,\"gate\":null,\"package\":null,\
         \"paths\":[\"a\"],\"plan_digest\":null}}\n"
    );
    for (input, code, answers) in [(good.clone(), 0, 1), (format!("{good}{{}}\n"), 2, 1)] {
        let mut child = Command::new(biscuit_test_harness::bin_exe!("ci-planner"))
            .args(["notes-helper", "--repo", path(directory.path())])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run ci-planner");
        child.stdin.take().expect("a piped stdin").write_all(input.as_bytes()).expect("write the requests");
        let output = child.wait_with_output().expect("collect ci-planner");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(code), "stderr: {stderr}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout.matches("\"unproved\":true").count(), answers, "{stdout}");
        assert_eq!(stderr.contains("line 2: /additions"), code == 2, "{stderr}");
    }
}

#[test]
fn lint_portability_reports_every_package_for_every_supplier() {
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let repository = scratch.path();
    std::fs::create_dir_all(repository.join("src")).expect("create src");
    write(repository, "Cargo.toml", "[package]\nname = \"app\"\nedition = \"2024\"\n");
    write(&repository.join("src"), "lib.rs", "pub fn a() {}\n");
    git(repository, &["init", "-q"]);
    git(repository, &["config", "core.autocrlf", "false"]);
    git(repository, &["add", "-A"]);
    git(repository, &["commit", "-q", "-m", "base"]);
    // Not committed: the report is about the checkout.
    write(&repository.join("src"), "lib.rs", "#[cfg(unix)]\npub fn a() {}\n");
    let output = ci_planner(&["lint-portability", "--repo", path(repository)]);
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "macos-latest: 1 of 1 packages portable\n  app: eligible\n\
         windows-latest: 0 of 1 packages portable\n  app: src/lib.rs:1: cfg(unix) is true on Linux and false on Windows\n"
    );
}

/// A pull request that edits the shipped function of the one package:
/// `(base, head)`, checked out clean.
fn shipped_change(root: &Path) -> (String, String) {
    planning_repository(root);
    write(root, "Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha\"]\n");
    write(root, "Cargo.lock", "version = 4\n\n[[package]]\nname = \"alpha-core\"\nversion = \"0.1.0\"\n");
    write(root, "rust-toolchain.toml", "[toolchain]\nchannel = \"1.98.1\"\n");
    std::fs::create_dir_all(root.join("alpha/src")).expect("create alpha/src");
    write(&root.join("alpha"), "Cargo.toml", "[package]\nname = \"alpha-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
    let library = "pub fn one() -> u32 {\n    1\n}\n\n#[test]\nfn counts() {\n    assert_eq!(one(), 1);\n}\n";
    write(&root.join("alpha/src"), "lib.rs", library);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "a package"]);
    let base = git(root, &["rev-parse", "HEAD"]);
    write(&root.join("alpha/src"), "lib.rs", &library.replace("    1\n", "    2 - 1\n"));
    git(root, &["commit", "-q", "-am", "a shipped change"]);
    (base, git(root, &["rev-parse", "HEAD"]))
}

/// The matrix of what a document says is `ci_planner`'s `candidates` tests;
/// this is that asking for one leaves the plan and stdout alone, and that a
/// plan already in hand is described without selecting again.
#[test]
fn select_writes_the_candidate_selection_beside_an_unchanged_plan() {
    let repository = tempfile::tempdir().expect("a repository");
    let (base, head) = shipped_change(repository.path());
    let scratch = tempfile::tempdir().expect("a scratch directory");
    let [plan, other, out, again] = ["plan.json", "other.json", "candidates.json", "again.json"].map(|name| scratch.path().join(name));
    let run = |head: &str, extra: &[&str]| {
        let mut args = vec!["select", "--repo", path(repository.path()), "--base", &base, "--head", head];
        args.extend(["--event", "pull_request", "--resolved-plan"]);
        args.extend(extra);
        args.extend(["--", "alpha/src/lib.rs"]);
        ci_planner(&args)
    };
    let read = |path: &Path| std::fs::read_to_string(path).expect("a written document");

    let plain = run(&head, &["--plan-out", path(&plan)]);
    assert_eq!(plain.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&plain.stderr));
    let described = run(&head, &["--plan-out", path(&other), "--candidate-out", path(&out)]);
    assert_eq!(described.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&described.stderr));
    assert_eq!((&plain.stdout, read(&plan)), (&described.stdout, read(&other)));
    assert!(read(&out).contains(r#""match":"exact","test":"counts""#), "{}", read(&out));

    let alone = run(&head, &["--candidate-plan", path(&plan), "--candidate-out", path(&again)]);
    assert_eq!(alone.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&alone.stderr));
    assert!(alone.stdout.is_empty(), "nothing was selected");
    assert_eq!(read(&again), read(&out));

    // A document that cannot be written loses nothing but itself.
    let nowhere = scratch.path().join("absent/candidates.json");
    let unwritten = run(&head, &["--candidate-out", path(&nowhere)]);
    assert_eq!((unwritten.status.code(), &unwritten.stdout), (Some(0), &plain.stdout));
    assert!(String::from_utf8_lossy(&unwritten.stderr).contains("could not write the candidate selection"));

    let never = scratch.path().join("never.json");
    let refusals: [(&str, &[&str], i32, &str); 3] = [
        (&base, &["--candidate-plan", path(&plan), "--candidate-out", path(&never)], 1, "/head: is"),
        (&head, &["--candidate-plan", path(&plan)], 2, "argument --candidate-plan: requires --candidate-out"),
        (&head, &["--candidate-plan", path(&nowhere), "--candidate-out", path(&never)], 1, "absent"),
    ];
    for (head, extra, code, why) in refusals {
        assert_refused(&run(head, extra), code, why, &never);
    }
}
