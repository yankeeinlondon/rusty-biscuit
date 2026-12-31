//! The wiring of `promote`, `anchors`, and `retention`: invalid input is
//! refused with exit 2 and an empty stdout before anything runs, and the
//! bucket commands refuse with exit 7 while the authority is `notes` (no
//! storage configured, so nothing is dialed).
//! Behavior is proven in the library's `anchors`, `promotion`, and
//! `retention` tests.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const VARIABLES: [&str; 8] = [
    "EVIDENCE_R2_ENDPOINT",
    "EVIDENCE_R2_BUCKET",
    "EVIDENCE_R2_ACCESS_KEY_ID",
    "EVIDENCE_R2_SECRET_ACCESS_KEY",
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
];
const GITHUB: [&str; 10] = [
    "GITHUB_EVENT_PATH",
    "GITHUB_SHA",
    "GITHUB_EVENT_NAME",
    "GITHUB_REF",
    "GITHUB_REPOSITORY",
    "GITHUB_OUTPUT",
    "GITHUB_STEP_SUMMARY",
    "GITHUB_RUN_ID",
    "GITHUB_RUN_ATTEMPT",
    "GITHUB_TOKEN",
];
/// A hook's ambient repository must not stand in for the fixture's.
const GIT: [&str; 3] = ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"];
const HEAD: &str = "2222222222222222222222222222222222222222";
const TABLE: &str = r#"{"environments":[{"name":"ubuntu-latest","events":["push"]},{"name":"wsl2-ubuntu","events":["schedule"]}]}"#;

/// A checkout with an environment table, a plan, and a private HOME with no
/// storage configuration.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = dir.path().join("repo");
        std::fs::create_dir_all(repo.join(".github/ci")).expect("repo dirs");
        git(&repo, &["init", "--quiet"]);
        std::fs::write(repo.join(".github/ci/environments.json"), TABLE).expect("table");
        std::fs::write(dir.path().join("plan.json"), format!(r#"{{"schema_version":10,"head":"{HEAD}","cells":[]}}"#)).expect("plan");
        Self { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn arg(&self, name: &str) -> String {
        self.path(name).display().to_string()
    }

    fn command(&self) -> Command {
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command.env("HTTPS_PROXY", crate::common::offline_proxy())
            .env("https_proxy", crate::common::offline_proxy()).env("NO_PROXY", "").env("no_proxy", "");
        command
            .current_dir(self.dir.path())
            .env("HOME", self.dir.path())
            .env("USERPROFILE", self.dir.path())
            .env("GITHUB_API_URL", "https://github.invalid");
        for name in VARIABLES.iter().chain(GITHUB.iter()).chain(GIT.iter()) {
            command.env_remove(name);
        }
        command
    }

    /// The certification run's variables.
    fn certify(&self) -> Command {
        let mut command = self.command();
        command
            .env("GITHUB_REPOSITORY", "yankeeinlondon/rusty-biscuit")
            .env("GITHUB_RUN_ID", "41")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("GITHUB_EVENT_NAME", "push");
        command
    }
}

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(repo)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .output()
        .expect("git");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).expect("UTF-8").trim().to_owned()
}

fn run(mut command: Command, args: &[&str]) -> Output {
    command.args(args).output().expect("run evidence-client")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn each_bucket_command_refuses_without_the_required_capability() {
    let fixture = Fixture::new();
    let (plan, repo, out) = (fixture.arg("plan.json"), fixture.arg("repo"), fixture.arg("out"));
    let cases: Vec<(&str, Command, Vec<&str>)> = vec![
        ("promote", fixture.command(), vec!["promote", "--head", HEAD, "--plan", &plan, "--repo", &repo]),
        ("anchors read", fixture.command(), vec!["anchors", "read", "--plan", &plan, "--repo", &repo]),
        (
            "anchors certify",
            fixture.certify(),
            vec!["anchors", "certify", "--plan", &plan, "--out", &out, "--gate-result", "success", "--repo", &repo],
        ),
        (
            "anchors certify an attempt",
            fixture.certify(),
            vec!["anchors", "certify", "--run-id", "41", "--attempt", "1", "--out", &out, "--repo", &repo],
        ),
        ("retention certify", fixture.command(), vec!["retention", "certify", "--pull-request", "3", "--repo", &repo]),
        ("retention sweep", fixture.command(), vec!["retention", "sweep", "--repo", &repo]),
    ];
    for (name, command, args) in cases {
        let output = run(command, &args);
        let code = if name == "anchors read" { 7 } else { 2 };
        assert_eq!(output.status.code(), Some(code), "{name}: {}", stderr(&output));
        assert!(output.stdout.is_empty(), "{name}: {}", String::from_utf8_lossy(&output.stdout));
        let expected = if code == 7 { "authority is paused" } else { "writer credential" };
        assert!(stderr(&output).contains(expected), "{name}: {}", stderr(&output));
    }
    assert!(!fixture.path("out").exists(), "anchors certify wrote nothing before the authority");
}

#[test]
fn invalid_input_is_refused_with_exit_2_and_empty_stdout() {
    let fixture = Fixture::new();
    let (plan, repo, out) = (fixture.arg("plan.json"), fixture.arg("repo"), fixture.arg("out"));
    let bare = fixture.arg("bare");
    std::fs::create_dir_all(fixture.path("bare")).expect("bare");
    let mut pull_request_event = fixture.certify();
    pull_request_event.env("GITHUB_EVENT_NAME", "pull_request");
    let mut no_run = fixture.certify();
    no_run.env_remove("GITHUB_RUN_ID");
    let mut read_only = fixture.command();
    read_only
        .env("EVIDENCE_R2_READ_ENDPOINT", "https://evidence.invalid")
        .env("EVIDENCE_R2_READ_BUCKET", "evidence")
        .env("EVIDENCE_R2_READ_ACCESS_KEY_ID", "key")
        .env("EVIDENCE_R2_READ_SECRET_ACCESS_KEY", "secret");

    let cases: Vec<(&str, Command, Vec<&str>, &str)> = vec![
        ("a short head", fixture.command(), vec!["promote", "--head", "abc", "--plan", &plan, "--repo", &repo], "commit ID"),
        (
            "a malformed cell",
            fixture.command(),
            vec!["promote", "--head", HEAD, "--plan", &plan, "--cell", "alpha/L1", "--repo", &repo],
            "package/environment/gate",
        ),
        (
            "a read-only credential",
            read_only,
            vec!["promote", "--head", HEAD, "--plan", &plan, "--repo", &repo],
            "writer credential",
        ),
        ("an unknown event", fixture.command(), vec!["anchors", "read", "--event", "merge_group", "--repo", &repo], "--event"),
        ("no environment table", fixture.command(), vec!["anchors", "read", "--plan", &plan, "--repo", &bare], "environments.json"),
        (
            "a pull request run",
            pull_request_event,
            vec!["anchors", "certify", "--plan", &plan, "--gate-result", "success", "--out", &out, "--repo", &repo],
            "only push, schedule, workflow_dispatch",
        ),
        (
            "no run ID",
            no_run,
            vec!["anchors", "certify", "--plan", &plan, "--gate-result", "success", "--out", &out, "--repo", &repo],
            "GITHUB_RUN_ID",
        ),
        (
            "both certification forms",
            fixture.certify(),
            vec!["anchors", "certify", "--plan", &plan, "--gate-result", "success", "--run-id", "41", "--attempt", "1", "--out", &out],
            "cannot be used with",
        ),
        ("neither certification form", fixture.certify(), vec!["anchors", "certify", "--out", &out], "--plan"),
        ("a run without its attempt", fixture.certify(), vec!["anchors", "certify", "--run-id", "41", "--out", &out], "--attempt"),
        ("a plan without its result", fixture.certify(), vec!["anchors", "certify", "--plan", &plan, "--out", &out], "--gate-result"),
        (
            "attempt zero",
            fixture.certify(),
            vec!["anchors", "certify", "--run-id", "41", "--attempt", "0", "--out", &out],
            "--attempt",
        ),
        ("pull request zero", fixture.command(), vec!["retention", "certify", "--pull-request", "0"], "pull-request"),
    ];
    for (name, command, args, needle) in cases {
        let output = run(command, &args);
        assert_eq!(output.status.code(), Some(2), "{name}: {}", stderr(&output));
        assert!(output.stdout.is_empty(), "{name}: {}", String::from_utf8_lossy(&output.stdout));
        assert!(stderr(&output).contains(needle), "{name}: {}", stderr(&output));
    }
    assert!(!fixture.path("out").exists(), "no refused certification wrote an outcome");
}
