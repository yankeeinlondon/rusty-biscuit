//! `plan candidates`: arguments, exit codes, and the snapshot file it
//! writes. Candidate collection itself is proven in the library's
//! `plan_publication::candidates` tests; here every remote source is
//! offline, so the control case is a well-formed snapshot recording that.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::transport::{
    BUILD_KEY_VERSION, ChangeInventory, DiffKind, LookupSnapshot, PlanningContext,
};

const STORE_VARIABLES: [&str; 8] = [
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
    "EVIDENCE_R2_ENDPOINT",
    "EVIDENCE_R2_BUCKET",
    "EVIDENCE_R2_ACCESS_KEY_ID",
    "EVIDENCE_R2_SECRET_ACCESS_KEY",
];

/// An empty Git repository and a private HOME with no store configured.
struct Fixture {
    dir: tempfile::TempDir,
    repo: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let repo = dir.path().join("repo");
        std::fs::create_dir(&repo).expect("repo dir");
        let status = Command::new("git")
            .current_dir(&repo)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", dir.path().join("no-global-config"))
            .args(["init", "-q", "-b", "main"])
            .status()
            .expect("git runs");
        assert!(status.success());
        Self { dir, repo }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, text).expect("file");
        path
    }

    fn run(&self, context: &Path, extra: &[(&str, &str)]) -> Output {
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command
            .env("HTTPS_PROXY", crate::common::offline_proxy())
            .env("https_proxy", crate::common::offline_proxy())
            .env("NO_PROXY", "")
            .env("no_proxy", "")
            .current_dir(&self.repo)
            .env("HOME", self.dir.path())
            .env("USERPROFILE", self.dir.path())
            .env("BISCUIT_CI_EVIDENCE_DIR", self.dir.path().join("evidence"))
            .env_remove("GITHUB_API_URL");
        for name in STORE_VARIABLES {
            command.env_remove(name);
        }
        for (name, value) in extra {
            command.env(name, value);
        }
        command
            .args(["plan", "candidates", "--context"])
            .arg(context)
            .arg("--snapshot-out")
            .arg(self.path("snapshot.json"))
            .args(["--output", "json"]);
        command.output().expect("run evidence-client")
    }
}

fn context(repository_id: u64) -> PlanningContext {
    PlanningContext {
        repository_id,
        integration_ref: "refs/heads/main".to_owned(),
        base: Some(ObjectId("1a".repeat(20))),
        head: ObjectId("2b".repeat(20)),
        tree: ObjectId("3c".repeat(20)),
        diff_kind: DiffKind::Computed,
        change_inventory_sha256: ChangeInventory::new(&["darkmatter/lib/src/lib.rs".to_owned()], &[], &[]).sha256(),
        event: "pull_request".to_owned(),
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
    }
}

fn snapshot(fixture: &Fixture) -> (String, LookupSnapshot) {
    let bytes = std::fs::read(fixture.path("snapshot.json")).expect("a snapshot file");
    LookupSnapshot::load(&bytes).expect("a valid snapshot")
}

#[test]
fn an_offline_reader_writes_a_snapshot_for_the_contexts_key_naming_what_it_could_not_read() {
    let fixture = Fixture::new();
    let context = context(1_131_837_348);
    let path = fixture.file("context.json", &context.to_canonical().expect("canonical"));

    let output = fixture.run(&path, &[]);

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let (key, snapshot) = snapshot(&fixture);
    assert_eq!(key, context.sha256().expect("digest"));
    assert!(snapshot.candidates.is_empty() && snapshot.conflict.is_none(), "{snapshot:?}");
    assert_eq!(snapshot.unavailable.len(), 1, "{:?}", snapshot.unavailable);
    assert!(snapshot.unavailable[0].starts_with("inbox: "), "{:?}", snapshot.unavailable);
    let stdout: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON on stdout");
    assert_eq!(stdout["context_sha256"], key.as_str());
    assert_eq!(stdout["candidates"], 0);
    assert_eq!(stdout["unavailable"].as_array().map(Vec::len), Some(1));
}

#[test]
fn a_store_that_cannot_be_configured_is_an_unavailable_source() {
    let fixture = Fixture::new();
    let path = fixture.file("context.json", &context(1_131_837_348).to_canonical().expect("canonical"));

    let output = fixture.run(&path, &[("EVIDENCE_R2_READ_ENDPOINT", "https://r2.invalid")]);

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let (_, snapshot) = snapshot(&fixture);
    assert!(snapshot.unavailable.iter().any(|line| line.starts_with("store: ")), "{:?}", snapshot.unavailable);
}

#[test]
fn an_invalid_or_foreign_context_is_refused_and_writes_nothing() {
    let fixture = Fixture::new();
    let cases = [
        (fixture.file("missing-members.json", r#"{"kind":"ci_planning_context","schema_version":1}"#), "is required"),
        (fixture.file("not-json.json", "{"), "not-json.json"),
        (fixture.file("other-repository.json", &context(7).to_canonical().expect("canonical")), "repository 7"),
        (fixture.path("absent.json"), "absent.json"),
    ];
    for (path, detail) in cases {
        let output = fixture.run(&path, &[]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{}: {stderr}", path.display());
        assert!(stderr.contains(detail), "{}: {stderr} lacks {detail:?}", path.display());
        assert!(!fixture.path("snapshot.json").exists(), "{}", path.display());
    }
}
