//! The shipped phase driver and its routers, through approval and provider
//! launch in a disposable Git repository. The driver advances a phase only
//! when the log holds a `complete` `phase-result` for that phase.

use std::{fs, path::{Path, PathBuf}};

use darkmatter::markdown::Markdown;
use serde_json::Value;

use crate::common::{CliProcessFixture, helper_command, strip_ansi, write, write_shell_permissions};
use crate::common::prompt_staging::{stage_shipped_prompts, workspace_root};

const DRIVER: &str = "prompts/_implement/implement-plan.md";
const ROUTER: &str = "prompts/implement.md";
const FEATURE: &str = "prompts/_implement/implement-feature.md";
const PLAN: &str = "feature with spaces/plan.md";
const SPEC: &str = "feature with spaces/spec.md";
const LOG: &str = "feature with spaces/implementation-log.md";
const MESSAGE: &str = "msg with spaces; and $chars";
const RULES: &str = "exact git add -A\ntemplate git commit -S -m {{ string }}\n";

struct PhaseFixture {
    cli: CliProcessFixture,
    launches: PathBuf,
}

impl PhaseFixture {
    fn new(name: &str, total: u32) -> Self {
        let cli = CliProcessFixture::named(name);
        cli.seed_user_config();
        let suffix = std::env::consts::EXE_SUFFIX;
        let goose = biscuit_test_harness::bin_exe!("claudine-fake-goose");
        let dest = cli.bin_dir().join(format!("goose{suffix}"));
        #[cfg(unix)]
        std::os::unix::fs::symlink(goose, dest).unwrap();
        #[cfg(windows)]
        fs::hard_link(&goose, &dest).or_else(|_| fs::copy(goose, dest).map(|_| ())).unwrap();
        stage_shipped_prompts(&workspace_root(), &cli.cwd().join("prompts"), &[DRIVER, ROUTER, FEATURE]);
        write(&cli.cwd().join(PLAN), &format!("---\nkind: plan\nphase: 1\ntotal-phases: {total}\n---\n# Plan\n"));
        write(&cli.cwd().join(SPEC), "---\nimplemented: false\n---\n# Spec\n");
        write_shell_permissions(cli.home(), RULES);
        let launches = cli.workspace_path().join("launches");
        let fixture = Self { cli, launches };
        fixture.git(&["init", "-q", "--initial-branch=phase-fixture"]);
        let config = fixture.cli.cwd().join(".git/config");
        let initial = fs::read_to_string(&config).unwrap();
        write(&config, &format!("{initial}\n[core]\n\tautocrlf = false\n[user]\n\tname = Phase Fixture\n\temail = fixture@example.invalid\n"));
        fixture.git(&["add", "--", "."]);
        fixture.git(&["commit", "-q", "--no-gpg-sign", "-m", "Fixture baseline"]);
        fixture
    }

    fn git(&self, args: &[&str]) -> String {
        let output = helper_command("git")
            .arg("-C").arg(self.cli.cwd()).args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .output().unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    fn run(&self, entry: &str, behavior: &str, inputs: &[&str]) -> (bool, String) {
        self.run_with_log(entry, behavior, LOG, inputs)
    }

    fn run_with_log(&self, entry: &str, behavior: &str, log: &str, inputs: &[&str]) -> (bool, String) {
        let builder = self.cli.command_builder().compiled_claudine_on_path();
        // Commit mode needs the host's Git for Windows installation.
        #[cfg(windows)]
        let builder = builder.host_path();
        let output = builder.build()
            .env("FAKE_DIR", &self.launches)
            .env("FAKE_PLAN", behavior)
            .env("FAKE_PHASE_PLAN", self.cli.cwd().join(PLAN))
            .env("FAKE_PHASE_LOG", self.cli.cwd().join(log))
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .args(["compose", "--goose", "--model", "phase-fixture-model", entry])
            .args(inputs)
            .output().unwrap();
        assert!(!self.cli.audio_spool().exists(), "fixture must publish no audio");
        let text = strip_ansi(&format!("{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
            .replace(['┃', '│'], " ")
            .split_whitespace().collect::<Vec<_>>().join(" ");
        (output.status.success(), text)
    }

    fn plan(&self) -> Value {
        fields(&self.cli.cwd().join(PLAN))
    }

    fn log(&self) -> Value {
        fields(&self.cli.cwd().join(LOG))
    }

    fn launch(&self, n: u32) -> Value {
        serde_json::from_slice(&fs::read(self.launches.join(format!("phase-{n}.json"))).unwrap()).unwrap()
    }

    fn prompt(&self, n: u32) -> String {
        fs::read_to_string(self.launches.join(format!("launch-{n}.txt"))).unwrap()
    }

    fn assert_launch_count(&self, count: u32) {
        for n in 1..=count {
            assert_eq!(fs::read_to_string(self.launches.join(format!("done-{n}.txt"))).unwrap(), "0");
        }
        assert!(!self.launches.join(format!("launch-{}.txt", count + 1)).exists());
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }

    fn use_ssh_signing(&self) {
        let key = self.cli.cwd().join(".git/fixture_signing_key");
        assert!(helper_command("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(&key).output().unwrap().status.success());
        self.git(&["config", "gpg.format", "ssh"]);
        self.git(&["config", "user.signingkey", key.to_str().unwrap()]);
    }
}

fn fields(path: &Path) -> Value {
    let source = fs::read_to_string(path).unwrap();
    let document = Markdown::try_from_content(&source).unwrap();
    serde_json::to_value(document.frontmatter().as_map()).unwrap()
}

#[test]
fn implementation_phase_advances_only_after_each_provider_records_its_result() {
    let fixture = PhaseFixture::new("phase-two-passes", 2);
    let head = fixture.head();
    // A result an earlier run left behind must not reach the next provider.
    write(&fixture.cli.cwd().join(LOG), "---\nphase-result: { phase: 1, status: complete, checks: [x] }\n---\n");
    let (ok, text) = fixture.run(DRIVER, "complete,complete", &[&format!("plan={PLAN}")]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(2);
    assert!(fixture.prompt(1).contains("Implement Phase 1 of 2"));
    assert!(fixture.prompt(2).contains("Implement Phase 2 of 2"));
    assert_eq!(fixture.launch(1), serde_json::json!({ "plan_phase": 1, "result_at_launch": null }));
    assert_eq!(fixture.launch(2), serde_json::json!({ "plan_phase": 2, "result_at_launch": null }));
    assert_eq!(fixture.plan()["phase"], 3);
    assert_eq!(fixture.plan()["implemented"], true);
    assert_eq!(fixture.plan()["completed-phase"], 2);
    assert_eq!(fixture.log()["completed-phase"], 2);
    assert_eq!(fixture.log()["implemented"], true);
    assert_eq!(fixture.log()["phase-result"]["phase"], 2);
    assert_eq!(fields(&fixture.cli.cwd().join(SPEC))["implemented"], true);
    assert_eq!(fields(&fixture.cli.cwd().join(SPEC))["implemented-by"], "goose/phase-fixture-model");
    // Worktree mode never touches Git.
    assert_eq!(fixture.head(), head);
}

#[test]
fn implementation_phase_explicit_plan_reaches_the_completed_driver_before_review() {
    let fixture = PhaseFixture::new("phase-terminal-router", 2);
    write(&fixture.cli.cwd().join(PLAN), "---\nphase: 3\ntotal-phases: 2\nimplemented: true\n---\n");
    write(&fixture.cli.cwd().join(SPEC), "---\nimplemented: true\n---\n");
    let original_log = "---\nimplemented: true\ncompleted-phase: 2\n---\n";
    write(&fixture.cli.cwd().join(LOG), original_log);
    write(&fixture.cli.cwd().join("feature with spaces/review-1.md"), "---\nimplemented: false\n---\n");
    let (ok, text) = fixture.run(ROUTER, "fail", &[&format!("plan={PLAN}"), &format!("spec={SPEC}")]);
    assert!(ok, "{text}");
    assert!(text.contains("already implemented"), "{text}");
    fixture.assert_launch_count(0);
    assert_eq!(fs::read_to_string(fixture.cli.cwd().join(LOG)).unwrap(), original_log);
}

fn assert_refuses_result(step: &str, diagnostic: &str) {
    let fixture = PhaseFixture::new(step, 2);
    let (ok, text) = fixture.run(DRIVER, step, &[&format!("plan={PLAN}")]);
    assert!(!ok, "{text}");
    assert!(text.contains(diagnostic) && text.contains("implementation-log.md"), "{text}");
    assert!(!text.contains("Completed the implementation") && !text.contains("successfully completed"), "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 1);
    assert!(fixture.log().get("completed-phase").is_none());
}

#[test]
fn implementation_phase_rejects_missing_result_after_zero_exit() {
    assert_refuses_result("missing", "phase 1 ended without recording its `phase-result`");
}

#[test]
fn implementation_phase_reports_the_blockers_prerequisite() {
    assert_refuses_result("blocked", "Prerequisite: Restore the fixture test host.");
}

#[test]
fn implementation_phase_rejects_a_result_for_another_phase() {
    assert_refuses_result("stale", "phase 1 ended without recording its `phase-result`");
}

#[test]
fn implementation_phase_rejects_a_quoted_phase_in_the_result() {
    assert_refuses_result("malformed", "phase 1 ended without recording its `phase-result`");
}

#[test]
fn implementation_phase_feature_proxy_uses_the_driver_for_legacy_orchestrator() {
    let fixture = PhaseFixture::new("phase-feature-proxy", 1);
    let custom_log = "feature with spaces/custom log.md";
    write(&fixture.cli.cwd().join(LOG), "---\nmessage-to-agent: unrelated log\n---\n");
    write(&fixture.cli.cwd().join(custom_log), "---\nmessage-to-agent: PRIOR-HANDOFF\n---\n");
    let (ok, text) = fixture.run_with_log(FEATURE, "complete", custom_log, &[
        &format!("spec={SPEC}"), "orchestrator=true", &format!("log={custom_log}"),
    ]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    let delivered = fixture.prompt(1);
    assert!(delivered.contains("Implement Phase 1 of 1"), "{delivered}");
    assert!(delivered.contains("PRIOR-HANDOFF"), "{delivered}");
    assert!(delivered.contains("Final Phase Metadata") && delivered.contains("Record the Phase Result"), "{delivered}");
    assert!(fixture.log().get("phase-result").is_none());
    assert_eq!(fields(&fixture.cli.cwd().join(custom_log))["phase-result"]["status"], "complete");
    assert_eq!(fixture.plan()["phase"], 2);
}

#[test]
fn implementation_phase_spec_router_opens_the_default_log() {
    let fixture = PhaseFixture::new("phase-spec-router", 1);
    let (ok, text) = fixture.run(ROUTER, "complete", &[&format!("spec={SPEC}")]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 2);
    assert_eq!(fixture.log()["completed-phase"], 1);
}

#[test]
fn implementation_phase_explicit_plan_supports_no_spec() {
    let fixture = PhaseFixture::new("phase-plan-router", 1);
    fs::remove_file(fixture.cli.cwd().join(SPEC)).unwrap();
    let (ok, text) = fixture.run(ROUTER, "complete", &[&format!("plan={PLAN}"), "commit-message=null"]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 2);
    assert_eq!(fixture.log()["phase-result"]["status"], "complete");
    assert!(!fixture.cli.cwd().join(SPEC).exists());
}

#[cfg(unix)]
#[test]
fn implementation_phase_signed_commit_records_the_work_and_the_next_phase() {
    let fixture = PhaseFixture::new("phase-signed-commit", 2);
    fixture.use_ssh_signing();
    let base = fixture.head();
    let (ok, text) = fixture.run(DRIVER, "complete,complete", &[
        &format!("plan={PLAN}"), "commit-phase=true", &format!("commit-message={MESSAGE}"),
    ]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(2);
    assert_eq!(fixture.git(&["rev-list", "--count", &format!("{}..HEAD", base.trim())]).trim(), "2");
    assert_eq!(fixture.git(&["log", "-1", "--format=%s"]).trim(), MESSAGE);
    // Each commit carries the plan pointer its phase advanced to.
    assert!(fixture.git(&["show", "HEAD~1:feature with spaces/plan.md"]).contains("phase: 2"));
    assert!(fixture.git(&["show", "HEAD:feature with spaces/plan.md"]).contains("phase: 3"));
    assert!(fixture.git(&["status", "--porcelain"]).trim().is_empty());
}

#[test]
fn implementation_phase_refused_commit_keeps_the_work_and_the_phase() {
    let fixture = PhaseFixture::new("phase-denied-signature", 2);
    // The recorder cannot produce a signature or open a pinentry.
    fixture.git(&["config", "user.signingkey", "fixture-signing-key"]);
    fixture.git(&["config", "gpg.format", "openpgp"]);
    fixture.git(&["config", "gpg.program",
        biscuit_test_harness::bin_exe!("claudine-argv-recorder").to_str().unwrap()]);
    let head = fixture.head();
    let (ok, text) = fixture.run(DRIVER, "complete", &[&format!("plan={PLAN}"), "commit-phase=true"]);
    assert!(!ok && text.contains("signed commit for phase 1 failed"), "{text}");
    assert!(!text.contains("Completed the implementation"), "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 1);
    assert_eq!(fixture.log()["phase-result"]["status"], "complete");
    assert_eq!(fixture.head(), head);
}
