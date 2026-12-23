use super::*;

/// `git init`s `path` and commits `files` (relative path, text).
fn committed_repository(path: &Path, files: &[(&str, &str)]) {
    std::fs::create_dir_all(path).unwrap();
    for (relative, text) in files {
        let file = path.join(relative);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(path)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "--quiet"]);
    git(&["add", "-A"]);
    git(&["commit", "--quiet", "--allow-empty", "-m", "fixture"]);
}

/// Whether `options` pre-approve `command` without asking.
fn preapproved(options: &claudine::harness::ShellApprovalOptions, command: &str) -> bool {
    claudine::harness::validate_and_approve_command(command, options).is_ok()
}

#[test]
fn each_source_decides_with_its_own_repository_permissions() {
    let directory = tempfile::TempDir::new().unwrap();
    let home = directory.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let launch = directory.path().join("launch");
    let sibling = directory.path().join("sibling");
    committed_repository(&launch, &[("docs/CLAUDE.md", "launch\n")]);
    committed_repository(
        &sibling,
        &[(".darkmatter.yaml", "permissions:\n  shell-commands:\n    - prefix ls\n"), ("docs/CLAUDE.md", "sibling\n")],
    );
    let snapshot = crate::request::snapshot().clone().with_home(Some(home));
    let invocation = claudine::invocation_context::InvocationContext::capture_at(&snapshot, &launch).unwrap();
    let options_for = |source: &Path| {
        let source_context = invocation.derive_source(source).unwrap();
        build_harness_shell_options(CapturedPermissions::for_source(&invocation, source_context.file_resolution_context()))
    };

    let sibling_options = options_for(&sibling.join("docs/CLAUDE.md"));
    let launch_options = options_for(&launch.join("docs/CLAUDE.md"));

    assert!(preapproved(&sibling_options, "ls -la"));
    assert!(!preapproved(&launch_options, "ls -la"));
}

#[test]
fn a_refresh_to_another_document_takes_that_documents_permissions() {
    let directory = tempfile::TempDir::new().unwrap();
    let home = directory.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join(".darkmatter.yaml"), "permissions:\n  shell-commands:\n    - prefix ls\n").unwrap();
    let allowing = super::test_permissions::user_permissions(&home, &[]);
    let initial = directory.path().join("router.md");
    let target = directory.path().join("target.md");
    let mut cached = CachedHarnessLoopContext::with_shell_options(
        &initial,
        None,
        build_harness_shell_options(CapturedPermissions::Absent),
    );
    assert!(!preapproved(cached.shell_options(), "ls"));

    cached.refresh(&target, None, allowing);

    assert!(preapproved(cached.shell_options(), "ls"));
}

// ── The installed prompt, answered with scripted input ───────────────

use darkmatter::markdown::compose::shell_expansion::template::DeferredShellRoots;
use darkmatter::markdown::compose::shell_expansion::{
    ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionError,
};
use std::sync::Mutex;

/// The prompt Claudine installs, reading one scripted line per request.
struct ScriptedPrompt {
    answers: Mutex<Vec<&'static str>>,
    transcript: Mutex<String>,
}

impl ScriptedPrompt {
    fn new(answers: &[&'static str]) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers.iter().rev().copied().collect()),
            transcript: Mutex::new(String::new()),
        })
    }

    fn transcript(&self) -> String {
        let raw = self.transcript.lock().unwrap();
        let mut plain = String::with_capacity(raw.len());
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                chars.by_ref().find(|inner| *inner == 'm');
            } else {
                plain.push(c);
            }
        }
        plain
    }
}

impl ShellApprovalHandler for ScriptedPrompt {
    fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        let answer = self.answers.lock().unwrap().pop().expect("a scripted answer");
        let mut output = Vec::new();
        let decision = darkmatter_cli::approval::approve_with_io(
            &request,
            &mut std::io::Cursor::new(format!("{answer}\n")),
            &mut output,
        );
        self.transcript.lock().unwrap().push_str(&String::from_utf8(output).unwrap());
        decision
    }
}

fn user_config(dir: &Path) -> Arc<darkmatter::config::load::ConfigSnapshot> {
    super::test_permissions::user_config(&dir.join("home"), &[])
}

fn saved_rules(dir: &Path) -> Vec<String> {
    super::test_permissions::saved_rules(&dir.join("home"))
}

fn scripted_options(dir: &Path, prompt: &Arc<ScriptedPrompt>) -> claudine::harness::ShellApprovalOptions {
    let mut options = build_harness_shell_options(CapturedPermissions::of_snapshot(&user_config(dir)));
    options.approval_handler = Some(Arc::clone(prompt) as SharedApprovalHandler);
    options
}

fn compose_request(dir: &Path, late: bool) -> darkmatter::markdown::compose::ComposeRequest {
    let mut options = darkmatter::markdown::compose::ComposeOptions::new();
    if late {
        options = options.with_deferred_shell_roots(DeferredShellRoots::new(["seq"]));
    }
    darkmatter::markdown::compose::ComposeRequest::with_context(options, crate::request::test_context_at(dir))
        .unwrap()
}

#[test]
fn without_a_terminal_no_prompt_is_installed() {
    assert!(prompt_handler(false).is_none());
    assert!(prompt_handler(true).is_some());
}

#[test]
fn a_single_document_command_is_shown_resolved_and_saved_as_its_shape() {
    let dir = tempfile::TempDir::new().unwrap();
    let prompt = ScriptedPrompt::new(&["2"]);
    let markdown: darkmatter::markdown::Markdown =
        "---\nout: dist\n---\n::shell just clean --out {{ out }}/build\n".into();

    let result = claudine::composition::preflight::resolve_shell_approvals(
        Some(&markdown),
        Some(&compose_request(dir.path(), false)),
        &scripted_options(dir.path(), &prompt),
        None,
        None,
    )
    .unwrap();

    let transcript = prompt.transcript();
    assert!(transcript.contains("Command:  just clean --out {{ out: string }}/build"), "{transcript}");
    assert!(transcript.contains("Resolved: just clean --out dist/build"), "{transcript}");
    assert!(transcript.contains("1 │ Allow this exact command"), "{transcript}");
    assert!(transcript.contains("2 │ Allow this command shape"), "{transcript}");
    assert_eq!(saved_rules(dir.path()), ["template just clean --out {{ string }}/build"]);
    assert!(!result.approved_commands.contains_exact("just clean --out dist/build"));
    assert_eq!(result.approved_commands.templates().count(), 1);
}

#[test]
fn a_late_command_offers_no_exact_choice_and_refuses_an_unlisted_number() {
    let dir = tempfile::TempDir::new().unwrap();
    // Four choices are listed, so "5" is refused before "4" denies.
    let prompt = ScriptedPrompt::new(&["5\n4"]);
    let markdown: darkmatter::markdown::Markdown =
        "::shell just clean --out {{ last(seq.outputs) }}/build && git add {{ last(seq.outputs) }}\n".into();
    let candidates = markdown.compose_preflight(&compose_request(dir.path(), true)).unwrap().candidates;

    let error = claudine::harness::shell::validate_and_approve_template_site(
        &candidates[0],
        &scripted_options(dir.path(), &prompt),
    )
    .expect_err("denied");

    assert!(matches!(error, claudine::harness::HarnessError::ShellCommandDenied { .. }), "{error:?}");
    let transcript = prompt.transcript();
    assert!(
        transcript.contains("Command:  just clean --out {{ last(seq.outputs): string }}/build && git add"),
        "{transcript}"
    );
    assert!(!transcript.contains("exact command"), "{transcript}");
    assert!(!transcript.contains("Resolved:"), "{transcript}");
    assert!(transcript.contains("saves \"prefix just\", \"prefix git\" to your shell-commands"), "{transcript}");
    assert!(transcript.contains("Invalid choice. Please enter 1-4."), "{transcript}");
    assert!(!transcript.contains("blacklist"), "{transcript}");
    assert!(saved_rules(dir.path()).is_empty());
}

// ── A provider bypass request never reaches the policy ───────────────
//
// Each audit below runs without knowing the request; a launch boundary
// applies `mark_provider_bypass` only to the refusal policy returned.

/// Both request states, so every case runs once per state.
const REQUEST_STATES: [bool; 2] = [false, true];

/// One audit of `markdown` under fresh user `rules`, answered by `answers`
/// when given and with no prompt (as without a terminal) otherwise.
struct Audit {
    result: Result<claudine::composition::preflight::PreFlightResult, claudine::composition::CompositionError>,
    transcript: String,
    options: claudine::harness::ShellApprovalOptions,
    saved: Vec<String>,
}

fn audit(markdown: &str, rules: &[&str], answers: Option<&[&'static str]>) -> Audit {
    let dir = tempfile::TempDir::new().unwrap();
    let home = dir.path().join("home");
    let mut options = build_harness_shell_options(CapturedPermissions::of_snapshot(
        &super::test_permissions::user_config(&home, rules),
    ));
    let prompt = answers.map(ScriptedPrompt::new);
    options.approval_handler = prompt.as_ref().map(|prompt| Arc::clone(prompt) as SharedApprovalHandler);
    let markdown: darkmatter::markdown::Markdown = markdown.into();
    let result = claudine::composition::preflight::resolve_shell_approvals(
        Some(&markdown),
        Some(&compose_request(dir.path(), false)),
        &options,
        None,
        None,
    );
    Audit {
        result,
        transcript: prompt.map(|prompt| prompt.transcript()).unwrap_or_default(),
        options,
        saved: super::test_permissions::saved_rules(&home),
    }
}

/// The refusal's classification and reason, as a lifecycle handler reads
/// them, and whether it carries the provider bypass fact.
fn refusal_facts(error: &claudine::composition::CompositionError) -> (String, Option<serde_json::Value>, bool) {
    let occurrence = error.user_event_occurrence().unwrap_or_else(|| panic!("{error:?} has no occurrence"));
    let detail = occurrence.facts().detail();
    (
        occurrence.facts().classification.as_str().to_string(),
        detail.get("reason").cloned(),
        detail.get("provider_bypass_requested") == Some(&serde_json::Value::Bool(true)),
    )
}

/// `audit`'s refusal after the launch boundary projects `requested` onto it.
fn projected(requested: bool, audit: Audit) -> (String, Option<serde_json::Value>, bool) {
    let error = audit.result.expect_err("refused");
    refusal_facts(&mark_provider_bypass(requested, &audit.options, error))
}

#[test]
fn a_bypass_request_leaves_the_prompt_and_its_answers_unchanged() {
    const ALLOW_ONCE: &str = "3";
    const DENY: &str = "4";
    for answer in [ALLOW_ONCE, DENY] {
        let [plain, requested] = REQUEST_STATES.map(|requested| {
            let audit = audit("::shell git status\n", &[], Some(&[answer]));
            let transcript = audit.transcript.clone();
            assert!(transcript.contains("3 │ Allow once"), "{transcript}");
            assert!(transcript.contains("4 │ Deny for this run"), "{transcript}");
            assert!(audit.saved.is_empty(), "answer {answer} saved {:?}", audit.saved);
            let refusal = match &audit.result {
                Ok(result) => {
                    assert_eq!(answer, ALLOW_ONCE, "a denial was allowed");
                    assert!(result.approved_commands.contains_exact("git status"));
                    assert_eq!(result.user_approved, 1);
                    None
                }
                Err(_) => {
                    assert_eq!(answer, DENY, "allow once was refused: {:?}", audit.result);
                    Some(projected(requested, audit))
                }
            };
            (transcript, refusal)
        });
        assert_eq!(plain.0, requested.0, "answer {answer}: the prompt differs by request state");
        // A denial is the operator's answer, never a missing approval, so
        // the projection leaves it as it was.
        assert_eq!(plain.1, requested.1, "answer {answer}");
        if answer == DENY {
            let denied = ("shell/not-approved/rejected".into(), Some(serde_json::Value::from("denied")), false);
            assert_eq!(plain.1, Some(denied));
        }
    }
}

#[test]
fn a_missing_approval_is_marked_only_after_policy_returns() {
    let [plain, requested] =
        REQUEST_STATES.map(|requested| projected(requested, audit("::shell git status\n", &[], None)));

    let reason = Some(serde_json::Value::from("approval_required"));
    assert_eq!(plain, ("shell/not-approved/non-interactive".into(), reason.clone(), false));
    assert_eq!(requested, ("shell/not-approved/non-interactive".into(), reason, true));
}

#[test]
fn a_matching_exclusion_refuses_an_otherwise_allowed_command_in_either_state() {
    let rules = ["prefix git", "!exact git status"];
    for requested in REQUEST_STATES {
        assert!(audit("::shell git log\n", &rules, None).result.is_ok(), "the prefix allows other git commands");

        let (code, reason, marked) = projected(requested, audit("::shell git status\n", &rules, None));

        assert_eq!(code, "shell/not-approved/non-interactive");
        assert_eq!(reason, Some(serde_json::Value::from("approval_required")));
        assert_eq!(marked, requested, "only the projection differs");
    }
}

#[test]
fn a_blacklisted_command_is_refused_despite_configured_approval_in_either_state() {
    let [plain, requested] = REQUEST_STATES.map(|requested| {
        // No scripted answer: a prompt for a blacklisted command panics.
        let audit = audit("::shell rm -rf /\n", &["prefix rm"], Some(&[]));
        assert!(audit.transcript.is_empty(), "{}", audit.transcript);
        projected(requested, audit)
    });

    assert_eq!(plain, requested, "a blacklist refusal is never marked");
    assert_eq!(plain, ("shell/not-approved/rejected".into(), Some(serde_json::Value::from("blacklisted")), false));
}
