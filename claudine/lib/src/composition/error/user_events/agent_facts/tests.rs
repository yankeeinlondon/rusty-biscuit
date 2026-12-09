//! F2/L1: Claudine's `agent/*`, `session/conflict`, and `session/runaway`
//! wrappers send a typed `reason` token and only the facts the
//! `claudine.agent_facts` claim lists, and the shipped templates render them
//! without the fallback or the native message.

use std::path::{Path, PathBuf};

use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::json;

use crate::composition::error::{SequenceTaskProviderProblem, SettingOrigin};
use crate::composition::ownership::{MismatchKind, TailMismatch};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::composition::{
    AgentResolutionState, CompositionError, ResolutionMode, RunawayTrip, RunawayTripKind, SequenceSite, SessionInteractivitySource,
};
use crate::provider::Provider;

const FALLBACK: &str = "The message for this event could not be prepared.";

/// The wrapper's occurrence, proven against `claudine.agent_facts`, with its
/// finished message.
fn proven(error: &CompositionError, code: &str, reason: &str) -> (EventOccurrence, String) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().unwrap_or_else(|| panic!("{error:?} has no occurrence"));
    assert_eq!(occurrence.facts().classification.as_str(), code, "{error:?}");
    assert_eq!(occurrence.facts().detail()["reason"], reason, "{error:?}: {:#}", occurrence.facts().detail());
    check_occurrence("claudine.agent_facts", &occurrence).unwrap_or_else(|mismatch| panic!("{error:?}: {mismatch}"));
    let event = occurrence.finished();
    assert_ne!(event.title(), code, "the title fell back to the bare code: {:#?}", event.facts());
    assert_ne!(event.message(), FALLBACK, "{error:?}: {:#?}", event.facts());
    assert!(!event.message().contains(&error.to_string()), "the native message is quoted: {}", event.message());
    let message = event.message().to_string();
    (occurrence, message)
}

fn site(file: &Path, property: &str) -> Box<SequenceSite> {
    Box::new(SequenceSite::at(file, property))
}

fn file(occurrence: &EventOccurrence) -> Option<&str> {
    occurrence.facts().location.as_ref().map(|location| location.file.as_str())
}

#[test]
fn a_failed_task_prompt_names_the_task_target_and_exit_code() {
    let error = CompositionError::SequenceTaskPromptFailed {
        task: "task 2 of the review group".into(), path: PathBuf::from("/work/review.md"), code: 3,
        cause: Default::default(), site: site(Path::new("/work/flow.md"), "tasks[1]"),
    };
    let (occurrence, message) = proven(&error, "agent/exited", "sequence_task_prompt_failed");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["task"].as_str(), detail["target"].as_str(), detail["exit_code"].as_i64()),
        (Some("task 2 of the review group"), Some("/work/review.md"), Some(3)));
    assert!(message.contains("The prompt `/work/review.md` in task 2 of the review group ran"), "{message}");
    assert!(message.contains("Its exit code was 3."), "{message}");
}

#[test]
fn a_failed_task_prompt_attaches_the_document_cause_and_shares_its_delivery() {
    let cause = crate::diagnostics::user_events::from_runtime_kind(
        "timeout", json!({"provider": "claude", "exit_code": 124, "session_id": "session-1"}), chrono::Utc::now(),
    ).expect("a wall-clock timeout is registered");
    let error = CompositionError::SequenceTaskPromptFailed {
        task: "agent-task".into(), path: PathBuf::from("/work/task.md"), code: 124,
        cause: cause.clone().into(), site: site(Path::new("/work/flow.yaml"), "sequence[0]"),
    };
    let (occurrence, _) = proven(&error, "agent/exited", "sequence_task_prompt_failed");
    assert_eq!(occurrence.facts().detail()["exit_code"], 124, "the outer verdict keeps the final status");
    let attached = occurrence.cause().expect("the document's classified failure is the cause");
    assert_eq!(attached.facts().classification.as_str(), "session/timed-out/wall-clock");
    assert_eq!(attached.facts().disposition, Some(darkmatter::user_events::EventDisposition::Transient));
    let finished = occurrence.finished();
    let projected = finished.cause.as_ref().expect("`err.cause` holds the attached occurrence");
    assert_eq!(projected.facts().classification.as_str(), "session/timed-out/wall-clock");
    assert!(cause.claim_terminal_delivery(), "the child document delivers its occurrence first");
    assert!(!attached.claim_terminal_delivery(), "forwarding the cause never delivers it a second time");
}

#[test]
fn a_failed_task_prompt_without_a_classified_failure_has_no_cause() {
    let error = CompositionError::SequenceTaskPromptFailed {
        task: "agent-task".into(), path: PathBuf::from("/work/task.md"), code: 7,
        cause: Default::default(), site: site(Path::new("/work/flow.yaml"), "sequence[0]"),
    };
    let (occurrence, _) = proven(&error, "agent/exited", "sequence_task_prompt_failed");
    assert!(occurrence.cause().is_none());
    assert!(occurrence.finished().cause.is_none());
}

#[test]
fn a_failed_loop_pass_sends_its_iteration_and_never_the_assembled_reason() {
    for (exit_reason, expected) in [(None, None), (Some("provider_gave_up"), Some("provider_gave_up"))] {
        let error = CompositionError::LoopIterationFailed {
            event: Default::default(), iteration: 4, prompt_path: PathBuf::from("/work/plan.md"), exit_code: 1,
            reason: "provider exited non-zero".into(), exit_reason: exit_reason.map(str::to_owned), snapshot: None,
        };
        let (occurrence, message) = proven(&error, "agent/exited", "loop_iteration_failed");
        let detail = occurrence.facts().detail();
        assert_eq!((detail["iteration"].as_i64(), detail["exit_code"].as_i64()), (Some(4), Some(1)));
        assert_eq!(detail.get("exit_reason").and_then(|value| value.as_str()), expected);
        assert_eq!(file(&occurrence), Some("/work/plan.md"));
        assert!(message.contains("Loop pass 4 ended because the agent exited unsuccessfully."), "{message}");
        assert!(!message.contains("provider exited non-zero"), "{message}");
    }
}

/// A registered kind takes the runtime projection: the label is the reason,
/// and the assembled sentence is not a fact.
#[test]
fn a_failed_loop_pass_with_a_registered_kind_takes_the_runtime_verdict() {
    let error = CompositionError::LoopIterationFailed {
        event: Default::default(), iteration: 2, prompt_path: PathBuf::from("/work/plan.md"), exit_code: 1,
        reason: "step_timeout after 30m of stream silence".into(), exit_reason: Some("step_timeout".into()), snapshot: None,
    };
    let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().expect("a typed event accompanies the record");
    assert_eq!(occurrence.facts().classification.as_str(), "session/timed-out/silence");
    check_occurrence("claudine.runtime_kinds", &occurrence).unwrap();
    assert_eq!(occurrence.facts().detail(), &json!({"reason": "step_timeout", "exit_code": 1}));
    assert_ne!(occurrence.finished().message(), FALLBACK);
}

#[test]
fn a_prompt_that_could_not_launch_drops_the_wrapper_message() {
    let error = CompositionError::SequenceTaskPromptLaunch {
        task: "task 1".into(), path: PathBuf::from("/work/review.md"), message: "the wrapper said no".into(),
        snapshot: None, event: Default::default(), site: site(Path::new("/work/flow.md"), "tasks[0]"),
    };
    let (occurrence, message) = proven(&error, "agent/launch-failed", "sequence_task_prompt_launch");
    assert_eq!(occurrence.facts().detail()["target"], "/work/review.md");
    assert!(message.contains("The prompt `/work/review.md` in task 1 could not be launched"), "{message}");
    assert!(!message.contains("the wrapper said no"), "{message}");
}

#[test]
fn a_rate_limited_loop_quotes_the_provider_masked_and_keeps_the_retry_time() {
    let reset = chrono::DateTime::parse_from_rfc3339("2026-12-01T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
    let secret = "sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij";
    let error = CompositionError::LoopRateLimited {
        iteration: 3, prompt_path: PathBuf::from("/work/plan.md"), provider: Some("claude".into()), model: Some("opus".into()),
        reset_at: Some(reset), message: Some(format!("slow down {secret}")),
    };
    let (occurrence, message) = proven(&error, "agent/rate-limited", "loop_rate_limited");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["provider"].as_str(), detail["model"].as_str(), detail["iteration"].as_i64()), (Some("claude"), Some("opus"), Some(3)));
    assert_eq!(detail["reset_at"], reset.to_rfc3339());
    assert_eq!(occurrence.facts().retry_at, Some(reset));
    assert_eq!(occurrence.facts().disposition, Some(darkmatter::user_events::EventDisposition::Throttled));
    let quoted = detail["provider_message"].as_str().unwrap();
    assert!(quoted.starts_with("slow down ") && !quoted.contains("abcdefghijklmnopqrstuvwxyz"), "{quoted}");
    assert!(message.contains("claude reported: `slow down "), "{message}");

    let bare = CompositionError::LoopRateLimited {
        iteration: 1, prompt_path: PathBuf::from("/work/plan.md"), provider: None, model: None, reset_at: None, message: None,
    };
    let (occurrence, message) = proven(&bare, "agent/rate-limited", "loop_rate_limited");
    assert_eq!(occurrence.facts().detail(), &json!({"reason": "loop_rate_limited", "iteration": 1, "certain": true}));
    assert!(message.starts_with("The provider is throttling requests"), "{message}");
}

#[test]
fn missing_selections_send_their_variant_and_operands() {
    let origin = SettingOrigin::Document { file: PathBuf::from("/work/run.md"), key: "agent".into(), line: 2, column: 1 };
    let (occurrence, message) = proven(&CompositionError::ModelRequired {
        provider: "OpenCode".into(), env_vars: vec!["OPENCODE_MODEL".into()], provider_origin: Some(Box::new(origin)),
    }, "agent/missing", "model_required");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["env_vars"], json!(["OPENCODE_MODEL"]));
    assert_eq!(detail["provider_origin"], json!({"file": "/work/run.md", "key": "agent", "line": 2, "column": 1}));
    assert!(message.contains("OpenCode needs a model") && message.contains("- `OPENCODE_MODEL`"), "{message}");
    assert!(message.contains("Pass `-m <model>`, add `model:` to the prompt's frontmatter"), "{message}");

    let (occurrence, message) = proven(&CompositionError::ModelRequired {
        provider: "OpenCode".into(), env_vars: Vec::new(), provider_origin: Some(Box::new(SettingOrigin::supplied("the --opencode flag"))),
    }, "agent/missing", "model_required");
    assert!(occurrence.facts().detail().get("env_vars").is_none());
    assert!(message.contains("The provider was supplied by the --opencode flag."), "{message}");

    let (occurrence, message) = proven(&CompositionError::ModelSelectionFailed { provider: Provider::OpenCode, reason: "prose about models".into() },
        "agent/missing", "model_selection_failed");
    assert_eq!(occurrence.facts().detail()["provider"], "opencode");
    assert!(!message.contains("prose about models"), "{message}");

    proven(&CompositionError::NoRunnableProviders, "agent/missing", "no_runnable_providers");
    proven(&CompositionError::InteractiveSelectionRequired, "agent/missing", "interactive_selection_required");
    let (occurrence, message) = proven(&CompositionError::SelectionUnavailable {
        mode: ResolutionMode::NonTty, installed: vec![Provider::Claude, Provider::Codex], favorite_agent: Some(Provider::Codex),
        frontmatter_agent_present: false,
    }, "agent/missing", "selection_unavailable");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["mode"].as_str(), detail["favorite_agent"].as_str(), detail["frontmatter_agent_present"].as_bool()),
        (Some("non_tty"), Some("codex"), Some(false)));
    assert_eq!(detail["installed"], json!(["claude", "codex"]));
    assert!(message.contains("- `claude`") && message.contains("preferred agent is `codex`"), "{message}");
}

#[test]
fn agent_resolution_states_select_their_code_and_token() {
    let failed = |state| CompositionError::AgentResolutionFailed { source_path: PathBuf::from("/work/run.md"), state, installed: vec![Provider::Claude] };
    let (occurrence, _) = proven(&failed(AgentResolutionState::NoAgent), "agent/missing", "no_agent");
    assert_eq!(file(&occurrence), Some("/work/run.md"));
    assert_eq!(occurrence.facts().detail()["property"], "agent");

    let (occurrence, message) = proven(&failed(AgentResolutionState::SingleInvalid { hint: "cluade".into() }), "agent/unknown", "single_invalid");
    assert_eq!(occurrence.facts().detail()["value"], "cluade");
    assert!(message.contains("`cluade`, set by `agent`, is not a provider Claudine knows."), "{message}");

    let (occurrence, message) = proven(&failed(AgentResolutionState::SingleNotInstalled { provider: Provider::Codex }),
        "agent/not-installed", "single_not_installed");
    assert_eq!(occurrence.facts().detail()["provider"], "codex");
    assert!(message.contains("The `codex` provider is not installed."), "{message}");

    let (occurrence, message) = proven(&failed(AgentResolutionState::ZeroInstalledList {
        not_installed: vec![Provider::Codex, Provider::Gemini], invalid: vec!["cluade".into()],
    }), "agent/not-installed", "zero_installed_list");
    let detail = occurrence.facts().detail();
    assert_eq!((&detail["providers"], &detail["unrecognized"]), (&json!(["codex", "gemini"]), &json!(["cluade"])));
    assert!(message.contains("None of the providers listed in `agent` is installed."), "{message}");
    assert!(message.contains("- `gemini` is not installed") && message.contains("- `cluade` is not a known provider"), "{message}");

    let (occurrence, _) = proven(&CompositionError::AgentHintInvalid("cluade".into()), "agent/unknown", "agent_hint_invalid");
    assert_eq!(occurrence.facts().detail()["value"], "cluade");
}

#[test]
fn a_task_provider_selection_names_the_task_and_the_hint_property() {
    let error = |state| CompositionError::SequenceTaskProviderSelection {
        task: "task 2 of the review group".into(), task_path: PathBuf::from("/work/flow.md"), hint_path: PathBuf::from("/work/flow.md"),
        property: "tasks[1].with.agent".into(), containers: Box::new([]),
        problem: Box::new(SequenceTaskProviderProblem::Unresolvable { state, installed: Vec::new() }),
        site: site(Path::new("/work/flow.md"), "tasks[1].with.agent"),
    };
    for (state, code, reason) in [
        (AgentResolutionState::NoAgent, "agent/missing", "no_agent"),
        (AgentResolutionState::SingleInvalid { hint: "cluade".into() }, "agent/unknown", "single_invalid"),
        (AgentResolutionState::SingleNotInstalled { provider: Provider::Codex }, "agent/not-installed", "single_not_installed"),
    ] {
        let (occurrence, message) = proven(&error(state), code, reason);
        let detail = occurrence.facts().detail();
        assert_eq!((detail["task"].as_str(), detail["property"].as_str()), (Some("task 2 of the review group"), Some("tasks[1].with.agent")));
        assert!(message.contains("task 2 of the review group"), "{message}");
    }
}

#[test]
fn unsupported_requests_send_the_mismatch_and_the_interactive_source() {
    let mismatch = |kind, value: Option<&str>| CompositionError::ProviderTailMismatch(TailMismatch {
        provider: Provider::Codex, command_path: vec!["exec".into()], switch: "--sandbox".into(), kind,
        value: value.map(str::to_owned), declared_setter: None,
    });
    let (occurrence, message) = proven(&mismatch(MismatchKind::MissingValue, None), "agent/unsupported", "provider_tail_mismatch");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["provider"].as_str(), detail["option"].as_str(), detail["argument"].as_str(), detail["failure"].as_str(),
        detail["provider_command"].as_str()), (Some("codex"), Some("--sandbox"), Some("--sandbox"), Some("missing_value"), Some("exec")));
    assert!(message.contains("The forwarded argument `--sandbox`, supplied on the command line before `--`, does not fit codex: the switch takes a value"), "{message}");
    assert!(message.contains("The switch belongs to the provider's `exec` command."), "{message}");

    let (occurrence, message) = proven(&mismatch(MismatchKind::TooFewValues { min: 2, given: 1 }, Some("one")),
        "agent/unsupported", "provider_tail_mismatch");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["argument"].as_str(), detail["minimum"].as_i64(), detail["count"].as_i64()), (Some("--sandbox one"), Some(2), Some(1)));
    assert!(message.contains("It takes at least 2 values; 1 were forwarded."), "{message}");

    let (occurrence, message) = proven(&CompositionError::InlineInteractiveUnsupported {
        provider: "gemini".into(), source_kind: SessionInteractivitySource::Frontmatter,
        origin: Some(Box::new(SettingOrigin::Document { file: PathBuf::from("/work/run.md"), key: "interactive".into(), line: 3, column: 1 })),
    }, "agent/unsupported", "inline_interactive_unsupported");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["interactive_source"], "frontmatter");
    assert_eq!(detail["interactive_origin"], json!({"file": "/work/run.md", "key": "interactive", "line": 3, "column": 1}));
    assert!(message.contains("Run it non-interactively (`--no-interactive`, or `interactive: false`), or choose another provider."), "{message}");
}

#[test]
fn an_interactive_timeout_conflict_names_both_settings() {
    let (occurrence, message) = proven(&CompositionError::InteractiveTimeoutConflict {
        source_kind: SessionInteractivitySource::InteractiveFlag, flag: "--step-timeout",
        interactive_origin: Some(Box::new(SettingOrigin::supplied("the `--interactive` flag"))),
        timeout_origin: Some(Box::new(SettingOrigin::Document { file: PathBuf::from("/work/run.md"), key: "step-timeout".into(), line: 4, column: 1 })),
    }, "session/conflict", "interactive_timeout_conflict");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["interactive_source"].as_str(), detail["option"].as_str()), (Some("interactive_flag"), Some("--step-timeout")));
    assert_eq!(detail["timeout_origin"], json!({"file": "/work/run.md", "key": "step-timeout", "line": 4, "column": 1}));
    assert!(message.contains("`--step-timeout` cannot apply to an interactive session"), "{message}");
    assert!(message.contains("Drop the timeout, or run it without `--interactive`."), "{message}");

    let (occurrence, _) = proven(&CompositionError::InteractiveTimeoutConflict {
        source_kind: SessionInteractivitySource::Default, flag: "--timeout", interactive_origin: None, timeout_origin: None,
    }, "session/conflict", "interactive_timeout_conflict");
    assert!(occurrence.facts().detail().get("interactive_origin").is_none());
}

#[test]
fn a_runaway_task_command_sends_its_trip_and_masks_the_command() {
    let secret = "sk-ant-api03-abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890abcdefghij";
    let error = CompositionError::SequenceTaskShellRunaway {
        task: "task 3".into(), command: format!("yes {secret}"),
        trip: RunawayTrip { kind: RunawayTripKind::Lines, observed: 100_001, limit: 100_000 },
        site: site(Path::new("/work/flow.md"), "tasks[2].shell"),
    };
    let (occurrence, message) = proven(&error, "session/runaway", "sequence_task_shell_runaway");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["trip"].as_str(), detail["observed"].as_i64(), detail["limit"].as_i64()), (Some("lines"), Some(100_001), Some(100_000)));
    assert!(!detail["command"].as_str().unwrap().contains("abcdefghijklmnopqrstuvwxyz"), "{detail:#}");
    assert!(message.contains("in task 3 was stopped") && message.contains("100001 lines, over the limit of 100000"), "{message}");
}
