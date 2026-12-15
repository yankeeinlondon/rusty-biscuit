//! Resume delivery at the real launch boundary.
//!
//! Each row builds a launch plan with the production producers, once through
//! the recorded verbatim shortcut and once through a forced replay, then hands
//! that plan to [`build_harness_launch`] for a fresh launch and for a resume of
//! `sess-1`. The rows cover what the opener applied: permission bypass from
//! either request source (both fold into `yolo_requested`), ordinary
//! permissions, mode-specific bypass, inline write grants, environment
//! delivery, and the settings a resume cannot carry.

use super::*;
use crate::commands::wrap::harness_orch::{
    AttemptLaunch, MaterializedHarnessPrompt, build_harness_launch, resolve_launch_env,
};
use crate::commands::wrap::resume::UnsupportedResumeSettings;

const SESSION: &str = "sess-1";

struct Row {
    provider: Provider,
    non_interactive: bool,
    yolo: bool,
    model: &'static str,
    tail: &'static [&'static str],
    /// Write an inline document outside the workspace.
    writable_outside: bool,
    system_prompt_args: Vec<String>,
}

impl Row {
    fn new(provider: Provider) -> Self {
        Self {
            provider,
            non_interactive: true,
            yolo: false,
            model: "vendor/test-model",
            tail: &[],
            writable_outside: false,
            system_prompt_args: Vec::new(),
        }
    }
}

/// The fresh and resumed launches of one plan.
struct Launches {
    replayed: bool,
    fresh: AttemptLaunch,
    resumed: Result<AttemptLaunch, color_eyre::Report>,
}

impl Launches {
    fn resumed(&self) -> &AttemptLaunch {
        self.resumed.as_ref().expect("the resume launch builds")
    }

    /// The bypass the opener applied, read back from its environment.
    fn yolo(&self) -> &str {
        self.fresh.env.get(OsStr::new("YOLO")).and_then(|v| v.to_str()).unwrap_or("")
    }
}

fn materialized() -> MaterializedHarnessPrompt {
    MaterializedHarnessPrompt {
        sender: None,
        frontmatter: serde_json::Value::Null,
        prompt: "do the work".to_string(),
        env_overrides: Vec::new(),
        selection_hints: claudine::composition::EffectiveSelectionHints::default(),
        inline_closure_plan: None,
        launch_schema: None,
        file_resolution_context: crate::request::test_context(),
        compose_context: None,
        document_epoch: None,
        lifecycle: None,
        frontmatter_view: darkmatter::markdown::compose::SharedFrontmatter::default(),
        live_frontmatter: MaterializedHarnessPrompt::live_cell_from(&serde_json::Value::Null, &Default::default()),
        runtime_state: std::sync::Arc::new(claudine::composition::RuntimeState::new()),
        loop_values: None,
        mcp_body_tags: Vec::new(),
        attempt_pid: Default::default(),
    }
}

/// Both plans of `row`: the recorded shortcut, then a forced replay.
fn launches(row: &Row) -> Vec<Launches> {
    let workspace = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let facets = DocumentLaunchFacets {
        provider: row.provider,
        non_interactive: row.non_interactive,
        yolo_requested: row.yolo,
        is_inline: row.writable_outside,
        model: Some(row.model.to_string()),
        configured_model_source: None,
        mcp_body_tags: Vec::new(),
        writable_document: row.writable_outside.then(|| elsewhere.path().join("doc.md")),
    };
    let tail = claudine::composition::ProviderTail::new(row.tail.iter().map(|arg| arg.to_string()).collect(), None);
    let mut inputs = LaunchPlanInputs {
        provider_tail: tail,
        system_prompt_args: row.system_prompt_args.clone(),
        system_prompt_opencode_config: None,
        system_prompt: None,
        system_prompt_cwd: PathBuf::new(),
        system_prompt_scoped_tmp: PathBuf::new(),
        sandbox_requested: false,
        mcp: None,
        opencode_config_base: None,
        kilo_config_base: None,
        codex_last_message_path: workspace.path().join("last-message.txt"),
        provider_env_baseline: HashMap::new(),
        overlay: Some(no_overlay_intent()),
        credential_policy: CredentialPolicyInputs::default(),
        workspace_cwd: workspace.path().to_path_buf(),
        write_grant_env: HashMap::new(),
        invocation: RecordedLaunch {
            facets: facets.clone(),
            args: Vec::new(),
            env_overlay: Vec::new(),
            structured_codex: false,
            write_posture: None,
            overlay: None,
        },
        replay_supported: true,
    };
    let opened = replay(&inputs, &facets).expect("the opener's plan builds");
    inputs.invocation.args = opened.args;
    inputs.invocation.env_overlay = opened
        .env_overlay
        .into_iter()
        .filter_map(|change| match change {
            EnvChange::Set(key, value) => Some((key, value)),
            EnvChange::Remove(_) => None,
        })
        .collect();
    inputs.invocation.write_posture = opened.write_posture;
    inputs.invocation.structured_codex = opened.structured_codex;

    let recorded = build_launch_plan(&inputs, &facets).unwrap();
    let replayed = replay(&inputs, &facets).unwrap();
    assert_eq!(recorded.args, replayed.args, "the two plans agree for the opener's own facets");
    [recorded, replayed]
        .into_iter()
        .map(|plan| {
            let profile = profile_for_provider(row.provider).unwrap();
            let env = resolve_launch_env(&HashMap::new(), &plan.env_overlay, &[]);
            let launch = |session: Option<&str>| {
                build_harness_launch(
                    row.provider,
                    profile,
                    &plan.args,
                    &inputs.provider_tail,
                    env.clone(),
                    session,
                    &materialized(),
                    row.non_interactive,
                    None,
                    None,
                    None,
                    None,
                    None,
                )
            };
            Launches {
                replayed: plan.replayed,
                fresh: launch(None).expect("the fresh launch builds"),
                resumed: launch(Some(SESSION)),
            }
        })
        .collect()
}

fn has(args: &[String], run: &[&str]) -> bool {
    occurrences(args, run) > 0
}

fn occurrences(args: &[String], run: &[&str]) -> usize {
    args.windows(run.len()).filter(|window| window.iter().zip(run).all(|(arg, want)| arg == want)).count()
}

/// The value after `flag` in `args`.
fn value_of<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|arg| arg == flag).and_then(|at| args.get(at + 1)).map(String::as_str)
}

#[test]
fn claude_resume_keeps_an_applied_bypass() {
    for launch in launches(&Row { yolo: true, ..Row::new(Provider::Claude) }) {
        assert_eq!(launch.yolo(), "true");
        let resumed = &launch.resumed().args;
        assert!(has(resumed, &["-r", SESSION, "--print"]), "{resumed:?}");
        assert_eq!(occurrences(resumed, &["--dangerously-skip-permissions"]), 1, "replayed={} {resumed:?}", launch.replayed);
        assert!(has(resumed, &["--model", "vendor/test-model"]), "{resumed:?}");
        assert!(has(resumed, &["--output-format", "stream-json"]) && has(resumed, &["--verbose"]), "{resumed:?}");
        assert_eq!(occurrences(resumed, &["--print"]), 1, "{resumed:?}");
        assert_eq!(launch.resumed().env, launch.fresh.env, "the resume runs with the opener's environment");
    }
}

#[test]
fn claude_resume_keeps_ordinary_permissions() {
    for launch in launches(&Row::new(Provider::Claude)) {
        assert_eq!(launch.yolo(), "false");
        assert!(!launch.fresh.args.iter().any(|arg| arg.starts_with("--dangerously")));
        assert!(!launch.resumed().args.iter().any(|arg| arg.starts_with("--dangerously")), "{:?}", launch.resumed().args);
    }
}

/// An inline document outside the workspace: the edit-accepting mode and the
/// additional root reach the resumed process as they reached the opener.
#[test]
fn claude_resume_keeps_inline_write_grants() {
    for launch in launches(&Row { writable_outside: true, ..Row::new(Provider::Claude) }) {
        let fresh = &launch.fresh.args;
        let root = value_of(fresh, "--add-dir").expect("the opener granted the document's root");
        let resumed = &launch.resumed().args;
        assert!(has(resumed, &["--permission-mode", "acceptEdits"]), "{resumed:?}");
        assert!(has(resumed, &["--add-dir", root]), "{resumed:?}");
    }
}

/// The forwarded tail follows the selector once, in authored order with its
/// repetitions; a model value that looks like a flag stays the model's value.
#[test]
fn claude_resume_keeps_the_tail_once_and_value_boundaries() {
    let tail = &["--add-dir", "x", "--add-dir", "x", "--disallowedTools", "WebFetch"];
    let row = Row { tail, model: "--dangerously-skip-permissions", ..Row::new(Provider::Claude) };
    for launch in launches(&row) {
        let resumed = &launch.resumed().args;
        assert_eq!(&resumed[..3], ["-r", SESSION, "--print"]);
        assert_eq!(&resumed[3..3 + tail.len()], tail.map(String::from), "{resumed:?}");
        assert_eq!(occurrences(resumed, tail), 1, "{resumed:?}");
        assert_eq!(occurrences(resumed, &["--dangerously-skip-permissions"]), 1, "{resumed:?}");
        assert!(has(resumed, &["--model", "--dangerously-skip-permissions"]), "{resumed:?}");
    }
}

/// Claude records its system prompt with the conversation unless the caller
/// turned that off, so only then does the resume repeat it.
#[test]
fn claude_resume_repeats_an_unrecorded_system_prompt() {
    let prompt = vec!["--append-system-prompt-file".to_string(), "/tmp/sp.md".to_string()];
    for (tail, repeated) in [(&[][..], false), (&["--system-prompt-snapshot", "off"][..], true), (&["--bare"][..], true)] {
        let row = Row { tail, system_prompt_args: prompt.clone(), ..Row::new(Provider::Claude) };
        for launch in launches(&row) {
            assert!(has(&launch.fresh.args, &["--append-system-prompt-file", "/tmp/sp.md"]));
            assert_eq!(has(&launch.resumed().args, &["--append-system-prompt-file", "/tmp/sp.md"]), repeated, "{tail:?}");
        }
    }
}

#[test]
fn codex_resume_keeps_bypass_and_output_after_the_selector() {
    for launch in launches(&Row { yolo: true, tail: &["--tail-flag"], ..Row::new(Provider::Codex) }) {
        let resumed = &launch.resumed().args;
        let selector = resumed.iter().position(|arg| arg == SESSION).unwrap();
        assert_eq!(&resumed[..selector + 2], ["exec", "resume", SESSION, "--tail-flag"], "{resumed:?}");
        let after = &resumed[selector..];
        assert!(has(after, &["--dangerously-bypass-approvals-and-sandbox"]), "{resumed:?}");
        assert!(has(after, &["--json"]) && has(after, &["--model", "vendor/test-model"]), "{resumed:?}");
        let sink = value_of(&launch.fresh.args, "--output-last-message").expect("the opener captures output");
        assert!(has(after, &["--output-last-message", sink]), "{resumed:?}");
    }
}

/// An ordinary Codex opener resumes without the bypass.
#[test]
fn codex_resume_keeps_ordinary_permissions() {
    for launch in launches(&Row::new(Provider::Codex)) {
        assert_eq!(launch.yolo(), "false");
        let bypass = ["--dangerously-bypass-approvals-and-sandbox"];
        assert!(!has(&launch.fresh.args, &bypass), "{:?}", launch.fresh.args);
        assert!(!has(&launch.resumed().args, &bypass), "{:?}", launch.resumed().args);
    }
}

/// Providers whose bypass is one argument run: a bypass opener resumes with it
/// exactly once, and an ordinary opener resumes without it.
fn assert_argument_bypass_follows_the_opener(provider: Provider, bypass: &[&str]) {
    for yolo in [true, false] {
        for launch in launches(&Row { yolo, ..Row::new(provider) }) {
            let expected = usize::from(yolo);
            assert_eq!(launch.yolo(), if yolo { "true" } else { "false" }, "{provider} replayed={}", launch.replayed);
            assert_eq!(occurrences(&launch.fresh.args, bypass), expected, "{provider} {:?}", launch.fresh.args);
            assert_eq!(occurrences(&launch.resumed().args, bypass), expected, "{provider} {:?}", launch.resumed().args);
        }
    }
}

#[test]
fn gemini_resume_follows_the_opener_permissions() {
    assert_argument_bypass_follows_the_opener(Provider::Gemini, &["--approval-mode", "yolo"]);
}

#[test]
fn qwen_resume_follows_the_opener_permissions() {
    assert_argument_bypass_follows_the_opener(Provider::QwenCode, &["--yolo"]);
}

#[test]
fn kimi_resume_follows_the_opener_permissions() {
    assert_argument_bypass_follows_the_opener(Provider::KimiCode, &["--yolo"]);
}

#[test]
fn antigravity_resume_follows_the_opener_permissions() {
    assert_argument_bypass_follows_the_opener(Provider::Antigravity, &["--dangerously-skip-permissions"]);
}

/// Codex's sandbox and write grants sit between `exec` and `resume`.
#[test]
fn codex_resume_places_write_grants_before_the_selector() {
    for launch in launches(&Row { writable_outside: true, ..Row::new(Provider::Codex) }) {
        let root = value_of(&launch.fresh.args, "--add-dir").expect("the opener granted the root").to_string();
        let resumed = &launch.resumed().args;
        assert_eq!(
            &resumed[..7],
            ["exec", "--sandbox", "workspace-write", "--add-dir", root.as_str(), "resume", SESSION],
            "{resumed:?}"
        );
    }
}

/// OpenCode and Kilo apply the bypass only under `run`; an interactive opener
/// applied none, and the resume repeats exactly what the opener received.
#[test]
fn opencode_and_kilo_resume_follow_the_mode_specific_bypass() {
    for provider in [Provider::OpenCode, Provider::Kilo] {
        for non_interactive in [true, false] {
            for launch in launches(&Row { yolo: true, non_interactive, ..Row::new(provider) }) {
                let bypass = |args: &[String]| occurrences(args, &["--dangerously-skip-permissions"]);
                assert_eq!(launch.yolo(), if non_interactive { "true" } else { "false" }, "{provider}");
                assert_eq!(bypass(&launch.fresh.args), usize::from(non_interactive), "{provider}");
                assert_eq!(bypass(&launch.resumed().args), usize::from(non_interactive), "{provider} {:?}", launch.resumed().args);
            }
        }
    }
}

/// An ordinary non-interactive OpenCode opener resumes without the bypass.
#[test]
fn opencode_resume_keeps_ordinary_non_interactive_permissions() {
    for launch in launches(&Row::new(Provider::OpenCode)) {
        assert_eq!(launch.yolo(), "false");
        let bypass = ["--dangerously-skip-permissions"];
        assert!(!has(&launch.fresh.args, &bypass), "{:?}", launch.fresh.args);
        assert!(!has(&launch.resumed().args, &bypass), "{:?}", launch.resumed().args);
    }
}

/// Kilo's structured stream injects `--auto` under ordinary permissions too.
#[test]
fn kilo_resume_keeps_auto_without_bypass() {
    for launch in launches(&Row::new(Provider::Kilo)) {
        let resumed = &launch.resumed().args;
        assert!(has(resumed, &["--auto"]) && has(resumed, &["--format", "json"]), "{resumed:?}");
        assert!(!has(resumed, &["--dangerously-skip-permissions"]), "{resumed:?}");
    }
}

/// Pi declares no bypass: a request applies nothing on either launch, and the
/// resume keeps the trust decision and structured mode.
#[test]
fn pi_resume_keeps_an_unapplied_bypass_request_unapplied() {
    for launch in launches(&Row { yolo: true, ..Row::new(Provider::Pi) }) {
        assert_eq!(launch.yolo(), "false");
        let resumed = &launch.resumed().args;
        let mode = value_of(&launch.fresh.args, "--mode").expect("structured mode");
        assert_eq!(&resumed[..2], ["--session-id", SESSION]);
        assert!(has(resumed, &["--no-approve"]) && has(resumed, &["--mode", mode]), "{resumed:?}");
        assert!(has(resumed, &["--model", "vendor/test-model"]), "{resumed:?}");
        assert!(!resumed.iter().any(|arg| arg.starts_with("--dangerously") || arg == "--yolo"), "{resumed:?}");
    }
}

/// Goose's write posture is an environment setting, which the resume receives
/// unchanged; its session restores the model.
#[test]
fn goose_resume_keeps_environment_delivery() {
    for launch in launches(&Row { writable_outside: true, ..Row::new(Provider::Goose) }) {
        let resumed = launch.resumed();
        assert_eq!(resumed.env.get(OsStr::new("GOOSE_MODE")).and_then(|v| v.to_str()), Some("auto"));
        assert_eq!(resumed.env, launch.fresh.env);
        assert_eq!(resumed.args.first().map(String::as_str), Some("run"));
        assert!(has(&resumed.args, &["--resume", "--session-id", SESSION]), "{:?}", resumed.args);
        assert!(!resumed.args.iter().any(|arg| arg == "--model"), "{:?}", resumed.args);
    }
}

/// Goose's bypass is `GOOSE_MODE=auto` in the environment: a bypass opener
/// resumes with it, and an ordinary direct opener injects no mode on either
/// launch.
#[test]
fn goose_resume_follows_the_opener_permissions() {
    let mode = |launch: &AttemptLaunch| launch.env.get(OsStr::new("GOOSE_MODE")).and_then(|v| v.to_str().map(str::to_string));
    for yolo in [true, false] {
        for launch in launches(&Row { yolo, ..Row::new(Provider::Goose) }) {
            let expected = yolo.then(|| "auto".to_string());
            assert_eq!(launch.yolo(), if yolo { "true" } else { "false" });
            assert_eq!(mode(&launch.fresh), expected, "replayed={}", launch.replayed);
            assert_eq!(mode(launch.resumed()), expected, "replayed={}", launch.replayed);
            assert_eq!(launch.resumed().env, launch.fresh.env);
        }
    }
}

/// OpenCode cannot replace its system prompt on `run --session`: the resume is
/// refused by setting name, and the opener's plan is untouched.
#[test]
fn opencode_resume_refuses_a_replacement_system_prompt() {
    let sentinel = "/tmp/SENTINEL-7f3a-system.md";
    let row = Row { system_prompt_args: vec!["--system".to_string(), sentinel.to_string()], ..Row::new(Provider::OpenCode) };
    for launch in launches(&row) {
        assert!(has(&launch.fresh.args, &["--system", sentinel]), "the fresh launch is unchanged");
        let Err(error) = &launch.resumed else { panic!("the resume is refused") };
        let refusal = error.downcast_ref::<UnsupportedResumeSettings>().expect("a typed refusal");
        assert_eq!(refusal.provider, Provider::OpenCode);
        assert_eq!(refusal.settings, ["system_prompt"]);
        assert!(!format!("{error:?}").contains("SENTINEL"), "{error:?}");
    }
}
