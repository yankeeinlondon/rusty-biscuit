//! The `ci-push` binary over a real repository: real Git (gix reads, git2
//! notes, the Git CLI transport to a bare remote), the real Python
//! interpreter `ci-push` selects, the planner in process over the fixture
//! workspace ([`workspace::files`]), and a compiled `just` stub as the gates.
//!
//! The reviewed revision commits a stand-in evidence helper under
//! `scripts/ci/`, as every revision of this repository commits the real
//! one; it records its argv so the test can see what the review handed it.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::evidence_fixture::{host_environment, real_python};
use crate::fixture::{Fixture, same_path};
use crate::workspace;

/// `verify`, which rejects nothing.
const LOCAL_EVIDENCE: &str = r#"import json, os, sys
args = sys.argv[1:]
def value(flag):
    return args[args.index(flag) + 1]
if args[0] != "verify":
    sys.exit("unexpected " + args[0])
with open(value("--rejections"), "w") as rejections:
    rejections.write("[]")
print("[]")
with open(os.environ["CI_PUSH_STANDIN_LOG"], "a") as log:
    log.write(json.dumps({"script": "local_evidence.py", "argv": args, "python": sys.executable}) + "\n")
"#;

struct Repository {
    _root: tempfile::TempDir,
    checkout: PathBuf,
    remote: PathBuf,
    home: PathBuf,
    log: PathBuf,
}

fn commit(repository: &git2::Repository, message: &str) -> git2::Oid {
    let mut index = repository.index().unwrap();
    index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let signature = repository.signature().unwrap();
    let parents: Vec<git2::Commit<'_>> = repository
        .head()
        .ok()
        .and_then(|head| head.peel_to_commit().ok())
        .into_iter()
        .collect();
    let parents: Vec<&git2::Commit<'_>> = parents.iter().collect();
    repository
        .commit(Some("HEAD"), &signature, &signature, message, &tree, &parents)
        .unwrap()
}

/// A checkout whose `main` is on a bare remote at one commit and locally one
/// commit ahead (alpha's source edited). Returns the repository and both commits.
fn repository() -> (Repository, git2::Oid, git2::Oid) {
    let root = tempfile::tempdir().unwrap();
    let checkout = root.path().join("checkout with space");
    let remote = root.path().join("remote.git");
    let home = root.path().join("home");
    std::fs::create_dir_all(checkout.join("scripts").join("ci")).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(checkout.join("scripts").join("ci").join("local_evidence.py"), LOCAL_EVIDENCE).unwrap();
    workspace::write_files(&checkout, &workspace::files(&[host_environment()]));

    let git = git2::Repository::init(&checkout).unwrap();
    git.set_head("refs/heads/main").unwrap();
    let mut config = git.config().unwrap();
    config.set_str("user.name", "Fixture").unwrap();
    config.set_str("user.email", "fixture@example.com").unwrap();
    let first = commit(&git, "first");
    git2::Repository::init_bare(&remote).unwrap();
    let url = remote.to_str().unwrap();
    git.remote("origin", url)
        .unwrap()
        .push(&["refs/heads/main:refs/heads/main"], None)
        .unwrap();
    std::fs::write(checkout.join("pkg/alpha/src/lib.rs"), "second\n").unwrap();
    let second = commit(&git, "second");
    let log = root.path().join("standins.jsonl");
    (
        Repository {
            _root: root,
            checkout,
            remote,
            home,
            log,
        },
        first,
        second,
    )
}

#[test]
fn a_strict_push_to_main_reviews_and_hands_the_gates_the_reviewed_plan() {
    let (repository, first, second) = repository();
    let fed_plan = repository.home.join("fed-plan.json");
    let cargo = workspace::cargo_behavior(
        &real_python(),
        &repository._root.path().join("cargo-metadata"),
        json!({ "stderr": "fixture cargo: unexpected subcommand\n", "exit": 99 }),
    );
    let gates = Fixture::new(
        &["just", "cargo"],
        json!({
            "just": {
                "copy_files": { fed_plan.to_str().unwrap(): "$BISCUIT_CI_PLAN_IN" },
                "record_env": [
                    "BISCUIT_CI_PLAN_IN",
                    "BISCUIT_CI_PYTHON",
                    "BISCUIT_CI_PYTHON_ARGS_FILE",
                    "BISCUIT_CI_REPORTS_OUT",
                    "GIT_DIR",
                ]
            },
            "cargo": cargo,
        }),
    );
    let mut path = vec![gates.bin()];
    path.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let url = repository.remote.to_str().unwrap();
    super::evidence_fixture::seed_notes_authority(&repository.home);
    let mut command = Command::new(biscuit_test_harness::bin_exe!("ci-push"));
    super::evidence_fixture::offline_authority(&mut command);
    let mut child = command
        .args(["origin", url])
        .current_dir(&repository.checkout)
        .env("PATH", std::env::join_paths(path).unwrap())
        .env("HOME", &repository.home)
        .env("USERPROFILE", &repository.home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_DIR", repository.home.join("not-this-repository"))
        .env("BISCUIT_CI_CONSTRAINTS_DIR", repository.home.join("constraints"))
        .env("BISCUIT_CI_EVIDENCE_DIR", repository.home.join("evidence"))
        .env("BISCUIT_CI_PLAN_IN", repository.home.join("inherited-plan.json"))
        .env("CI_PUSH_STANDIN_LOG", &repository.log)
        .env("RUSTY_BISCUIT_PRE_PUSH", "strict")
        .env_remove("RUSTY_BISCUIT_PRE_PUSH_AREAS")
        // Host bucket credentials would make the hook read its real
        // evidence authority.
        .env_remove("EVIDENCE_R2_ENDPOINT")
        .env_remove("EVIDENCE_R2_BUCKET")
        .env_remove("EVIDENCE_R2_ACCESS_KEY_ID")
        .env_remove("EVIDENCE_R2_SECRET_ACCESS_KEY")
        .env_remove("EVIDENCE_R2_READ_ENDPOINT")
        .env_remove("EVIDENCE_R2_READ_BUCKET")
        .env_remove("EVIDENCE_R2_READ_ACCESS_KEY_ID")
        .env_remove("EVIDENCE_R2_READ_SECRET_ACCESS_KEY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("refs/heads/main {second} refs/heads/main {first}\r\n").as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");

    // Every helper ran under one interpreter, against the committed diff.
    let standins: Vec<Value> = std::fs::read_to_string(&repository.log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let steps: Vec<String> = standins
        .iter()
        .map(|record| format!("{} {}", record["script"].as_str().unwrap(), record["argv"][0].as_str().unwrap()))
        .collect();
    assert_eq!(steps, ["local_evidence.py verify"]);

    // The planner read the checkout and planned the committed diff.
    let cargo_calls: Vec<Value> = gates
        .invocations()
        .into_iter()
        .filter(|call| call["tool"] == "cargo")
        .collect();
    assert_eq!(cargo_calls.len(), 1, "{cargo_calls:#?}");
    assert_eq!(cargo_calls[0]["argv"][0], json!("metadata"));
    assert!(
        same_path(Path::new(cargo_calls[0]["cwd"].as_str().unwrap()), &repository.checkout),
        "{cargo_calls:#?}"
    );
    let plan: Value = serde_json::from_str(&std::fs::read_to_string(&fed_plan).unwrap()).unwrap();
    let changed: Vec<&Value> = plan["change_inventory"]["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|bucket| bucket.as_array().unwrap())
        .collect();
    assert_eq!(changed, [&json!("pkg/alpha/src/lib.rs")], "{plan:#}");
    assert!(
        stderr.contains(&format!(
            "Comparison base for {}: {}",
            &second.to_string()[..9],
            &first.to_string()[..9]
        )),
        "{stderr}"
    );

    // No scope receipt exists any more: an anonymous context submits no
    // selection, and no scope note reaches either end.
    assert!(
        stderr.contains(&format!(
            "No selection is submitted for {}: its planning context is unpublishable (anonymous).",
            &second.to_string()[..9]
        )),
        "{stderr}"
    );
    let scope_ref = format!("refs/notes/ci-local/{}", "scope");
    for repository in [&repository.remote, &repository.checkout] {
        let git = git2::Repository::open(repository).unwrap();
        assert!(git.find_reference(&scope_ref).is_err(), "{} holds {scope_ref}", repository.display());
    }

    // The gates got the reviewed plan (not the inherited one), the selected
    // interpreter, and no repository-pinning variable.
    let gate_calls: Vec<Value> = gates.invocations().into_iter().filter(|call| call["tool"] == "just").collect();
    assert_eq!(gate_calls.len(), 1, "{gate_calls:#?}");
    let gate = &gate_calls[0];
    assert_eq!(gate["argv"], json!(["pre-push"]));
    let plan_in = gate["env"]["BISCUIT_CI_PLAN_IN"].as_str().unwrap();
    assert!(plan_in.ends_with("review.json"), "{plan_in}");
    let python = gate["env"]["BISCUIT_CI_PYTHON"].as_str().unwrap();
    assert!(Path::new(python).is_absolute(), "{python}");
    // `sys.executable` is what a launcher or shim resolved to, so compare
    // the helpers with each other: one interpreter ran them all.
    let interpreters: std::collections::BTreeSet<&str> =
        standins.iter().filter_map(|record| record["python"].as_str()).collect();
    assert_eq!(interpreters.len(), 1, "{interpreters:?}");
    assert!(gate["env"]["BISCUIT_CI_PYTHON_ARGS_FILE"].is_string());
    assert_eq!(gate["env"]["GIT_DIR"], Value::Null);

    // The stub staged no plan or report, so no validation receipt.
    assert!(stderr.contains("No validation receipt: the local run wrote no plan"), "{stderr}");
    assert!(stderr.contains("Pre-push validation passed."), "{stderr}");
    // No temporary review tree was needed or left behind.
    let worktrees = git2::Repository::open(&repository.checkout).unwrap().worktrees().unwrap();
    assert_eq!(worktrees.len(), 0);
}
