//! Wiring tests: each input loader reached through the `ci-planner` binary
//! with one good and at most two invalid inputs. A refused input exits with
//! its class (2 for a usage error, 1 for an invalid input), names its
//! location on stderr, prints nothing on stdout, and writes no plan.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn ci_planner(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ci-planner"))
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("run ci-planner")
}

fn path(path: &Path) -> &str {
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

fn write(directory: &Path, name: &str, text: &str) -> PathBuf {
    let target = directory.join(name);
    std::fs::write(&target, text).expect("write an input");
    target
}

#[test]
fn compatibility_prints_one_versioned_json_report() {
    let output = ci_planner(&["compatibility", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 stdout");
    assert_eq!(
        stdout,
        format!(
            "{{\"kind\":\"ci-planner-compatibility\",\"schema_version\":1,\"version\":\"{}\",\
             \"plan\":{{\"read\":[10,11],\"write\":[10,11],\"default_write\":10}},\"build_key\":{{\"version\":1}}}}\n",
            env!("CARGO_PKG_VERSION")
        )
    );
    let output = ci_planner(&["compatibility"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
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
    assert_accepted(&run(&good, &[]), "[Errno 2]");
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
    let run = |flag: &str, file: &Path| {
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
    let run = |file: &Path| ci_planner(&["apply", "--selection", path(&carried), "--blocking-evidence", path(file), "--plan-out", path(&plan)]);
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
