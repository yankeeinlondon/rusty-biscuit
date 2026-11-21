//! The shipped phase driver and its proxies, through approval, provider launch
//! and the real helper in a disposable Git worktree.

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
const JOURNAL: &str = ".git/rusty-biscuit/implementation-phases/feature with spaces/plan.md.json";
const MESSAGE: &str = "msg with spaces; and $chars";
const RULES: &str = concat!(
    "template claudine implementation-phase begin --plan {{ string }} --log {{ string }} --spec {{ string }} --expected-phase {{ string }} --mode {{ string }}\n",
    "template claudine implementation-phase begin --plan {{ string }} --log {{ string }} --expected-phase {{ string }} --mode {{ string }}\n",
    "template claudine implementation-phase finish --plan {{ string }} --log {{ string }} --spec {{ string }} --phase {{ string }} --attempt {{ string }} --mode {{ string }} --implemented-by {{ string }} --commit-message {{ string }}\n",
    "template claudine implementation-phase finish --plan {{ string }} --log {{ string }} --phase {{ string }} --attempt {{ string }} --mode {{ string }} --implemented-by {{ string }} --commit-message {{ string }}\n",
);

struct PhaseFixture {
    cli: CliProcessFixture,
    launches: PathBuf,
    git_trace: PathBuf,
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
        write(&cli.cwd().join(PLAN), &format!("---\nkind: plan\nphase: 1\ntotal_phases: {total}\n---\n# Plan\n"));
        write(&cli.cwd().join(SPEC), "---\nimplemented: false\n---\n# Spec\n");
        write_shell_permissions(cli.home(), RULES);
        let launches = cli.workspace_path().join("launches");
        let git_trace = cli.workspace_path().join("git-trace.jsonl");
        let fixture = Self { cli, launches, git_trace };
        fixture.git(&["init", "-q", "--initial-branch=phase-fixture"]);
        let config = fixture.cli.cwd().join(".git/config");
        let initial = fs::read_to_string(&config).unwrap();
        write(&config, &format!("{initial}\n[core]\n\tautocrlf = false\n[user]\n\tname = Phase Fixture\n\temail = fixture@example.invalid\n"));
        fixture.git(&["add", "--", "."]);
        fixture.git(&["commit", "-q", "-m", "Fixture baseline"]);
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

    fn command(&self) -> assert_cmd::Command {
        let builder = self.cli.command_builder().compiled_claudine_on_path();
        // Commit mode needs the host's Git for Windows installation.
        #[cfg(windows)]
        let builder = builder.host_path();
        builder.build()
    }

    fn git_state(&self) -> (Vec<u8>, Vec<u8>) {
        let git_dir = self.cli.cwd().join(".git");
        (
            fs::read(git_dir.join("refs/heads/phase-fixture")).unwrap(),
            fs::read(git_dir.join("index")).unwrap(),
        )
    }

    fn deny_signatures(&self) {
        self.git(&["config", "user.signingkey", "fixture-signing-key"]);
        self.git(&["config", "gpg.format", "openpgp"]);
        self.git(&["config", "gpg.program",
            biscuit_test_harness::bin_exe!("claudine-argv-recorder").to_str().unwrap()]);
    }

    fn signed_helper(&self, action: &str) -> assert_cmd::Command {
        let mut command = self.command();
        command.args(["implementation-phase", action, "--plan", PLAN, "--log", LOG, "--mode", "commit"]);
        command
    }

    fn record_phase_one(&self) -> Value {
        let begin = self.signed_helper("begin").args(["--expected-phase", "1"]).output().unwrap();
        assert!(begin.status.success(), "{begin:?}");
        let id = String::from_utf8(begin.stdout).unwrap();
        let attempt = self.log()["phase_attempt"].clone();
        assert_eq!(attempt["id"], id.trim());
        let path = self.cli.cwd().join(LOG);
        let original = fs::read_to_string(&path).unwrap();
        let result = serde_json::json!({
            "phase": 1, "id": id.trim(), "status": "complete",
            "checks": [{"command": "fixture check", "outcome": "passed", "evidence": "fixture evidence"}],
        });
        write(&path, &original.replacen("\n---\n", &format!("\nphase_result: {result}\n---\n"), 1));
        attempt
    }

    fn finish_phase_one(&self, attempt: &Value) -> assert_cmd::Command {
        let mut command = self.signed_helper("finish");
        command.args(["--phase", "1", "--attempt", attempt["id"].as_str().unwrap(),
            "--implemented-by", "goose/phase-fixture-model"]);
        command
    }

    fn run(&self, entry: &str, behavior: &str, inputs: &[&str]) -> (bool, String) {
        self.run_with_log(entry, behavior, LOG, inputs)
    }

    fn run_with_log(&self, entry: &str, behavior: &str, log: &str, inputs: &[&str]) -> (bool, String) {
        let output = self.command()
            .env("FAKE_DIR", &self.launches)
            .env("FAKE_PLAN", behavior)
            .env("FAKE_PHASE_PLAN", self.cli.cwd().join(PLAN))
            .env("FAKE_PHASE_LOG", self.cli.cwd().join(log))
            .env("GIT_TRACE2_EVENT", &self.git_trace)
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

    fn git_invocations(&self, verb: &str) -> Vec<Vec<String>> {
        fs::read_to_string(&self.git_trace).unwrap_or_default().lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|event| event["event"] == "start")
            .filter_map(|event| serde_json::from_value::<Vec<String>>(event["argv"].clone()).ok())
            .filter(|argv| argv.iter().any(|arg| arg == verb))
            .collect()
    }
}

fn fields(path: &Path) -> Value {
    let source = fs::read_to_string(path).unwrap();
    let document = Markdown::try_from_content(&source).unwrap();
    serde_json::to_value(document.frontmatter().as_map()).unwrap()
}

#[test]
fn implementation_phase_advances_only_after_each_provider_records_current_proof() {
    let fixture = PhaseFixture::new("phase-two-passes", 2);
    let git_state = fixture.git_state();
    let message = format!("commit_message={MESSAGE}");
    let (ok, text) = fixture.run(DRIVER, "complete,complete", &[&format!("plan={PLAN}"), &message]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(2);
    assert!(fixture.prompt(1).contains("Implement Phase 1 of 2"));
    assert!(fixture.prompt(2).contains("Implement Phase 2 of 2"));
    let first = fixture.launch(1);
    let second = fixture.launch(2);
    assert_eq!(first["plan_phase"], 1);
    assert_eq!(second["plan_phase"], 2);
    assert_eq!(second["last_completed_attempt"], first["attempt"]);
    assert_ne!(first["attempt"]["id"], second["attempt"]["id"]);
    assert_eq!(fixture.plan()["phase"], 3);
    assert_eq!(fixture.plan()["last_completed_attempt"], second["attempt"]);
    assert_eq!(fixture.log()["phase_attempt"], second["attempt"]);
    assert_eq!(fixture.log()["phase_result"]["id"], second["attempt"]["id"]);
    assert_eq!(fixture.log()["completed_phase"], 2);
    assert_eq!(fixture.plan()["implemented"], true);
    assert_eq!(fields(&fixture.cli.cwd().join(SPEC))["implemented_by"], "goose/phase-fixture-model");
    assert!(fs::read_to_string(fixture.cli.cwd().join(LOG)).unwrap().contains(first["attempt"]["id"].as_str().unwrap()));
    assert!(fixture.git_invocations("add").is_empty() && fixture.git_invocations("commit").is_empty());
    assert_eq!(fixture.git_state(), git_state);
}

#[test]
fn implementation_phase_explicit_plan_reaches_the_completed_driver_before_review() {
    let fixture = PhaseFixture::new("phase-terminal-router", 2);
    write(&fixture.cli.cwd().join(PLAN), "---\nphase: 3\ntotal_phases: 2\nimplemented: true\n---\n");
    write(&fixture.cli.cwd().join(SPEC), "---\nimplemented: true\n---\n");
    let original_log = "---\nimplemented: true\ncompleted_phase: 2\n---\n";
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
    let head = fixture.git(&["rev-parse", "HEAD"]);
    let (ok, text) = fixture.run(DRIVER, step, &[&format!("plan={PLAN}")]);
    assert!(!ok, "{text}");
    assert!(text.contains(diagnostic) && text.contains("implementation-log.md"), "{text}");
    assert!(!text.contains("Completed the implementation") && !text.contains("successfully completed"), "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 1);
    assert!(fixture.plan().get("last_completed_attempt").is_none());
    assert_eq!(fixture.log()["phase_attempt"], fixture.launch(1)["attempt"]);
    assert!(fixture.git_invocations("commit").is_empty());
    assert_eq!(fixture.git(&["rev-parse", "HEAD"]), head);
}

#[test]
fn implementation_phase_rejects_missing_result_after_zero_exit() {
    assert_refuses_result("missing", "phase_result");
}

#[test]
fn implementation_phase_reports_the_blockers_prerequisite() {
    assert_refuses_result("blocked", "Restore the fixture test host");
}

#[test]
fn implementation_phase_rejects_a_stale_result() {
    assert_refuses_result("stale", "stale");
}

#[test]
fn implementation_phase_rejects_a_quoted_phase_in_the_result() {
    assert_refuses_result("malformed", "phase_result");
}

#[test]
fn implementation_phase_denied_preflight_starts_neither_helper_nor_provider() {
    let fixture = PhaseFixture::new("phase-denied-preflight", 2);
    write_shell_permissions(fixture.cli.home(), "exact claudine implementation-phase begin");
    let (ok, text) = fixture.run(DRIVER, "complete", &[&format!("plan={PLAN}")]);
    assert!(!ok, "{text}");
    assert!(text.contains("requires approval"), "{text}");
    fixture.assert_launch_count(0);
    assert!(!fixture.cli.cwd().join(LOG).exists());
    assert!(!fixture.cli.cwd().join(".git/rusty-biscuit/implementation-phases").exists());
}

#[test]
fn implementation_phase_malformed_log_fails_before_launch() {
    let fixture = PhaseFixture::new("phase-malformed-log", 2);
    let original_log = "---\nmessage_to_agent: first\nmessage_to_agent: second\n---\n";
    write(&fixture.cli.cwd().join(LOG), original_log);
    let git_state = fixture.git_state();
    let (ok, text) = fixture.run(DRIVER, "complete", &[&format!("plan={PLAN}")]);
    assert!(!ok, "{text}");
    // Terminal wrapping can split the temporary path at any character.
    let joined = text.replace(' ', "");
    assert!(joined.contains(r#"implementation-log.md":Failedtoparsefrontmatter"#), "{text}");
    assert!(text.contains(r#"duplicate entry with key "message_to_agent""#), "{text}");
    fixture.assert_launch_count(0);
    assert!(!fixture.cli.cwd().join(JOURNAL).exists());
    assert_eq!(fs::read_to_string(fixture.cli.cwd().join(LOG)).unwrap(), original_log);
    assert_eq!(fixture.plan()["phase"], 1);
    assert_eq!(fixture.git_state(), git_state);
}

#[test]
fn implementation_phase_quoted_plan_phase_fails_before_launch() {
    let fixture = PhaseFixture::new("phase-quoted-plan-phase", 2);
    let original_plan = "---\nkind: plan\nphase: '1'\ntotal_phases: 2\n---\n# Plan\n";
    write(&fixture.cli.cwd().join(PLAN), original_plan);
    let git_state = fixture.git_state();
    let (ok, text) = fixture.run(DRIVER, "complete", &[&format!("plan={PLAN}")]);
    assert!(!ok, "{text}");
    assert!(text.replace(' ', "").contains("plan.md:phasemustbeapositiveinteger"), "{text}");
    fixture.assert_launch_count(0);
    assert!(!fixture.cli.cwd().join(JOURNAL).exists());
    assert_eq!(fs::read_to_string(fixture.cli.cwd().join(PLAN)).unwrap(), original_plan);
    assert!(!fixture.cli.cwd().join(LOG).exists());
    assert_eq!(fixture.git_state(), git_state);
}

#[test]
fn implementation_phase_feature_proxy_uses_verified_driver_for_legacy_orchestrator() {
    let fixture = PhaseFixture::new("phase-feature-proxy", 1);
    let custom_log = "feature with spaces/custom log.md";
    write(&fixture.cli.cwd().join(LOG), "---\nmessage_to_agent: unrelated log\n---\n");
    write(&fixture.cli.cwd().join(custom_log), "---\nmessage_to_agent: PRIOR-HANDOFF\n---\n");
    let (ok, text) = fixture.run_with_log(FEATURE, "complete", custom_log, &[
        &format!("spec={SPEC}"), "orchestrator=true", &format!("log={custom_log}"),
    ]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    let delivered = fixture.prompt(1);
    assert!(delivered.contains("Implement Phase 1 of 1"), "{delivered}");
    assert!(delivered.contains("PRIOR-HANDOFF"), "{delivered}");
    assert!(delivered.contains("Final Phase Metadata") && delivered.contains("Record the Phase Result"), "{delivered}");
    assert!(fields(&fixture.cli.cwd().join(LOG)).get("phase_attempt").is_none());
    assert_eq!(fixture.plan()["last_completed_attempt"], fixture.launch(1)["attempt"]);
    assert_eq!(fields(&fixture.cli.cwd().join(custom_log))["phase_result"]["status"], "complete");
}

#[test]
fn implementation_phase_spec_router_opens_the_default_log() {
    let fixture = PhaseFixture::new("phase-spec-router", 1);
    let (ok, text) = fixture.run(ROUTER, "complete", &[&format!("spec={SPEC}")]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 2);
    assert_eq!(fixture.log()["phase_attempt"], fixture.plan()["last_completed_attempt"]);
}

#[test]
fn implementation_phase_explicit_plan_supports_no_spec() {
    let fixture = PhaseFixture::new("phase-plan-router", 1);
    fs::remove_file(fixture.cli.cwd().join(SPEC)).unwrap();
    let (ok, text) = fixture.run(ROUTER, "complete", &[&format!("plan={PLAN}"), "commit_message=null"]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 2);
    assert_eq!(fixture.log()["phase_result"]["status"], "complete");
    assert!(!fixture.cli.cwd().join(SPEC).exists());
}

#[test]
fn implementation_phase_denied_signature_preserves_argv_and_index() {
    let fixture = PhaseFixture::new("phase-denied-signature", 2);
    // The recorder cannot produce a signature or open a pinentry.
    fixture.deny_signatures();
    let git_state = fixture.git_state();
    let (ok, text) = fixture.run(DRIVER, "complete", &[
        &format!("plan={PLAN}"), "commit_phase=true", &format!("commit_message={MESSAGE}"),
    ]);
    assert!(!ok && text.contains("signed commit failed"), "{text}");
    assert!(!text.contains("Completed the implementation"), "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.plan()["phase"], 1);
    assert_eq!(fixture.log()["phase_result"]["status"], "complete");
    let commits = fixture.git_invocations("commit");
    assert_eq!(commits.len(), 1, "{commits:?}");
    assert!(commits[0].ends_with(&["commit".into(), "-S".into(), "-m".into(), MESSAGE.into()]), "{commits:?}");
    assert_eq!(fixture.git_state(), git_state);
}

#[test]
fn implementation_phase_retries_a_denied_signed_commit_in_worktree_mode() {
    let fixture = PhaseFixture::new("phase-worktree-retry", 1);
    fixture.deny_signatures();
    let git_state = fixture.git_state();
    let rejected = fixture.record_phase_one();
    fixture.finish_phase_one(&rejected).assert().failure();

    let (ok, text) = fixture.run(DRIVER, "complete", &[&format!("plan={PLAN}")]);
    assert!(ok, "{text}");
    fixture.assert_launch_count(1);
    assert_eq!(fixture.launch(1)["plan_phase"], 1);
    assert_ne!(fixture.launch(1)["attempt"], rejected);
    assert_eq!(fixture.plan()["last_completed_attempt"], fixture.launch(1)["attempt"]);
    assert_eq!(fixture.plan()["phase"], 2);
    assert!(fixture.git_invocations("commit").is_empty());
    assert_eq!(fixture.git_state(), git_state);
}

#[cfg(unix)]
#[test]
fn implementation_phase_recomposes_after_interrupted_signed_advance() {
    use crate::common::write_executable;

    let fixture = PhaseFixture::new("phase-signed-restart", 2);
    let journal = ".git/rusty-biscuit/implementation-phases/feature with spaces/plan.md.json";
    let prepared = ".git/prepared-journal.json";
    let key = fixture.cli.cwd().join(".git/fixture_signing_key");
    assert!(helper_command("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&key).output().unwrap().status.success());
    let allowed = fixture.cli.cwd().join(".git/allowed-signers");
    let public_key = fs::read_to_string(key.with_extension("pub")).unwrap();
    write(&allowed, &format!("fixture@example.invalid {public_key}"));
    fixture.git(&["config", "gpg.format", "ssh"]);
    fixture.git(&["config", "user.signingkey", key.to_str().unwrap()]);
    fixture.git(&["config", "gpg.ssh.allowedSignersFile", allowed.to_str().unwrap()]);
    write_executable(&fixture.cli.cwd().join(".git/hooks/pre-commit"),
        &format!("#!/bin/sh\ncp '{journal}' '{prepared}'\n"));

    let initial_plan = fs::read(fixture.cli.cwd().join(PLAN)).unwrap();
    let attempt = fixture.record_phase_one();
    fixture.finish_phase_one(&attempt).assert().success();
    let committed = fixture.git(&["rev-parse", "HEAD"]);

    // Recreate the boundary after Git updated HEAD and before the helper
    // finalized local state. The saved journal was written by the real helper.
    fs::write(fixture.cli.cwd().join(PLAN), initial_plan).unwrap();
    fs::copy(fixture.cli.cwd().join(prepared), fixture.cli.cwd().join(journal)).unwrap();

    let (ok, text) = fixture.run(ROUTER, "complete", &[&format!("plan={PLAN}"), "commit_phase=true"]);
    assert!(ok, "{text}");
    // The recomposed final phase ends the loop; no further pass begins.
    assert!(!text.contains("already implemented"), "{text}");
    fixture.assert_launch_count(1);
    assert!(fixture.prompt(1).contains("Implement Phase 2 of 2"));
    assert_eq!(fixture.launch(1)["last_completed_attempt"], attempt);
    assert_eq!(fixture.plan()["phase"], 3);
    assert_eq!(fixture.plan()["last_completed_attempt"], fixture.launch(1)["attempt"]);
    assert_eq!(fixture.git(&["rev-parse", "HEAD^"]), committed);
    assert_eq!(fixture.git_invocations("commit").len(), 1);
}


#[cfg(unix)]
#[test]
fn implementation_phase_second_recompose_fails_before_launch() {
    use crate::common::write_executable;

    let fixture = PhaseFixture::new("phase-recompose-bound", 2);
    let helper = fixture.cli.bin_dir().join("claudine");
    write_executable(&helper, r#"#!/bin/sh
[ "$2" = begin ] || exit 7
printf 'begin\n' >> "$FAKE_PHASE_LOG.calls"
printf 'recompose\n'
"#);
    let (ok, text) = fixture.run(DRIVER, "complete", &[&format!("plan={PLAN}")]);
    assert!(!ok && text.contains("the plan phase changed again during reconciliation"), "{text}");
    fixture.assert_launch_count(0);
    assert_eq!(fs::read_to_string(fixture.cli.cwd().join(format!("{LOG}.calls"))).unwrap(), "begin\nbegin\n");
    assert!(!fixture.cli.cwd().join(LOG).exists());
    assert_eq!(fixture.plan()["phase"], 1);
}
