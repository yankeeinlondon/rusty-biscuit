//! retry resume harness-loop tests.

use claudine::composition::LifecycleRunGuardExt;
use super::*;

#[derive(Default)]
struct CountingApprovalHandler {
    prompts: Mutex<Vec<String>>,
}

impl darkmatter::markdown::compose::shell_expansion::ShellApprovalHandler
    for CountingApprovalHandler
{
    fn approve(
        &self,
        request: darkmatter::markdown::compose::shell_expansion::ShellApprovalRequest,
    ) -> Result<
        darkmatter::markdown::compose::shell_expansion::ShellApprovalDecision,
        darkmatter::markdown::compose::shell_expansion::ShellExpansionError,
    > {
        self.prompts.lock().unwrap().push(request.normalized_exact);
        Ok(darkmatter::markdown::compose::shell_expansion::ShellApprovalDecision::AllowOnce)
    }
}

fn run_production_attempt_preflight(
    state: &mut HarnessPromptState,
    harness_context: &mut CachedHarnessLoopContext,
    guard: &mut claudine::composition::LifecycleRunGuard<'_>,
    effect_engine: &EffectEngine,
    term: &Terminal,
    child_cwd: &Path,
    attempt: u32,
) {
    let mut initial_materialized = None;
    let mut prompt = AttemptPromptPreparation {
        prompt_state: state,
        harness_context,
        initial_materialized: &mut initial_materialized,
        child_cwd,
        repo_root: Some(child_cwd),
        effective_non_interactive: true,
        show_checks: false,
        detail_requested: false,
        silent: true,
        stream_verbosity: claudine::stream::stderr::Verbosity::Silent,
    };
    let mut lifecycle = AttemptLifecycleExecution {
        guard,
        effect_engine,
        term,
        loop_start: loop_start_now(),
    };
    preflight_fresh_document_phase(&mut prompt, &mut lifecycle, attempt, false, false)
        .expect("fresh retry/resume document preflight succeeds");
}

#[test]
fn canonical_retry_and_resume_reentry_each_produce_exact_epoch_work() {
    let fx = fixture(serde_json::json!({}));
    std::fs::write(fx._dir.path().join("spec.md"), "launch-owned\n").unwrap();
    std::fs::write(
        &fx.source_path,
        "---\n$schema:\n  spec: 'file(eager; required)'\nprepared: '{{ ctx.os }}'\nprepared_cwd: '{{ ctx.cwd }}'\nprobe: \"$(echo {{ ctx.os }})\"\n\
         start:\n  stderr: '{{ ctx.os }} cwd={{ ctx.cwd }}'\n---\nbody={{ ctx.os }} cwd={{ ctx.cwd }} probe={{ probe }}\n",
    )
    .unwrap();
    let invocation =
        claudine::invocation_context::InvocationContext::capture_at(crate::request::snapshot(), fx._dir.path()).unwrap();
    let mut state = prompt_state(&fx.source_path);
    state.source_context = Some(invocation.derive_source(&fx.source_path).unwrap());
    state.invocation_context = Some(invocation.clone());
    state.input_layers.set_overrides = Some(serde_json::json!({ "spec": "spec.md" }));
    state.input_layers.file_ref_fallback_dir = Some(fx._dir.path().to_path_buf());
    state.input_layers.file_resolution_context =
        invocation.launch_file_resolution_context().clone();
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    guard.mark_provider_launched();
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let approval_handler = std::sync::Arc::new(CountingApprovalHandler::default());
    let shell_options = claudine::harness::ShellApprovalOptions {
        permissions: crate::commands::wrap::harness_orch::test_permissions::user_permissions(&fx._dir.path().join("home"), &[]),
        approval_handler: Some(approval_handler.clone()),
        ..Default::default()
    };
    preflight_harness_document(&mut state, &shell_options, fx._dir.path())
        .expect("the initial document approves its shell-bearing context expression");
    let mut harness_context = CachedHarnessLoopContext::with_shell_options(
        &fx.source_path,
        Some(fx._dir.path()),
        shell_options,
    );
    harness_context.freeze_shell_approvals();
    let effect_engine = engine(fx._dir.path());
    let loop_start = loop_start_now();

    let retry = outcome_with(StackControl::Retry {
        max_attempts: 2,
        backoff: RetryBackoff::Fixed,
        delay: std::time::Duration::ZERO,
        overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
    });
    assert!(matches!(
        dispatch_terminal_control(
            LifecycleSignal::Failure,
            &retry,
            1,
            active.iteration_mut(),
            Some("sess-1"),
            resume_capable_profile(),
            Provider::Claude,
            &mut state,
            &fx.materialized,
            &mut guard,
            &ledger(&fx.source_path),
            &fx.term,
            false,
        ),
        TerminalControlAction::Continue
    ));
    assert_eq!(state.entry, claudine::composition::DocumentEntryReason::Retry);
    run_production_attempt_preflight(
        &mut state,
        &mut harness_context,
        &mut guard,
        &effect_engine,
        &fx.term,
        fx._dir.path(),
        active.iteration().attempt().number(),
    );
    let retried = materialize_harness_prompt(
        &mut state,
        Some(fx._dir.path()),
        fx._dir.path(),
        None,
        claudine::composition::SchemaStage::Validate,
    )
    .unwrap();
    assert!(retried.prompt.contains("body="));
    let expected_cwd = biscuit_file::to_forward_slash_string(fx._dir.path());
    assert!(retried.prompt.contains(&format!("cwd={expected_cwd}")));
    assert_eq!(retried.frontmatter["prepared_cwd"], serde_json::json!(expected_cwd));
    // Outside any checkout an eager file() is spelled as its absolute path,
    // `/`-separated like ctx.cwd above.
    let expected_spec = biscuit_file::to_forward_slash_string(&fx._dir.path().join("spec.md"));
    assert_eq!(retried.frontmatter["spec"], serde_json::json!(expected_spec));
    crate::commands::wrap::composition::staged_boot::install_prepared_lifecycle(
        &mut guard,
        retried.lifecycle.clone().unwrap(),
        retried.compose_context.clone().unwrap(),
        retried.document_epoch.as_ref(),
        None,
    );
    let start = run_start_lifecycle_event(
        &mut guard,
        &retried,
        &fx.source_path,
        Some(fx._dir.path()),
        &fx.term,
        &effect_engine,
        None,
        loop_start,
    );
    assert!(start.evaluation_error.is_none());
    assert_eq!(
        retried.document_epoch.as_ref().unwrap().work_snapshot(),
        claudine::invocation_context::DocumentEpochWork {
            volatile_observations: Default::default(),
            launch_context_constructions: 1,
            launch_context_extensions: 0,
            ambient_fallbacks: 0,
            prepared_context_consumers: std::collections::BTreeMap::from([
                ("body".to_string(), 1),
                ("effective-frontmatter".to_string(), 1),
                ("lifecycle".to_string(), 1),
                ("preflight".to_string(), 1),
            ]),
        },
        "the retry transition must lead to one fresh canonical epoch"
    );

    guard.mark_provider_launched();
    let resume = outcome_with(StackControl::Resume {
        message: "continue".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    });
    assert!(matches!(
        dispatch_terminal_control(
            LifecycleSignal::Success,
            &resume,
            2,
            active.iteration_mut(),
            Some("sess-2"),
            resume_capable_profile(),
            Provider::Claude,
            &mut state,
            &retried,
            &mut guard,
            &ledger(&fx.source_path),
            &fx.term,
            false,
        ),
        TerminalControlAction::Continue
    ));
    assert_eq!(state.entry, claudine::composition::DocumentEntryReason::Resume);
    run_production_attempt_preflight(
        &mut state,
        &mut harness_context,
        &mut guard,
        &effect_engine,
        &fx.term,
        fx._dir.path(),
        active.iteration().attempt().number(),
    );
    let resumed = materialize_harness_prompt(
        &mut state,
        Some(fx._dir.path()),
        fx._dir.path(),
        active.iteration().attempt().resume_followup(),
        claudine::composition::SchemaStage::Validate,
    )
    .unwrap();
    assert_eq!(resumed.prompt, "continue");
    assert_eq!(resumed.frontmatter["prepared_cwd"], serde_json::json!(expected_cwd));
    assert_eq!(resumed.frontmatter["spec"], serde_json::json!(expected_spec));
    crate::commands::wrap::composition::staged_boot::install_prepared_lifecycle(
        &mut guard,
        resumed.lifecycle.clone().unwrap(),
        resumed.compose_context.clone().unwrap(),
        resumed.document_epoch.as_ref(),
        None,
    );
    let start = run_start_lifecycle_event(
        &mut guard,
        &resumed,
        &fx.source_path,
        Some(fx._dir.path()),
        &fx.term,
        &effect_engine,
        None,
        loop_start,
    );
    assert!(start.evaluation_error.is_none());
    assert_eq!(
        resumed.document_epoch.as_ref().unwrap().work_snapshot(),
        claudine::invocation_context::DocumentEpochWork {
            volatile_observations: Default::default(),
            launch_context_constructions: 1,
            launch_context_extensions: 0,
            ambient_fallbacks: 0,
            prepared_context_consumers: std::collections::BTreeMap::from([
                ("body".to_string(), 1),
                ("effective-frontmatter".to_string(), 1),
                ("lifecycle".to_string(), 1),
                ("preflight".to_string(), 1),
            ]),
        },
        "the resume transition must lead to one fresh canonical epoch"
    );
    assert_eq!(
        approval_handler.prompts.lock().unwrap().len(),
        1,
        "retry and resume keep the approval window frozen and reuse the initial approval"
    );
}

#[test]
fn dispatch_retry_from_failure_continues_and_resets_guard() {
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    guard.mark_provider_launched();
    // Mark a Failure terminal as already emitted to model the live call site.
    assert!(guard.record_event_emission(LifecycleSignal::Failure));
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();

    let outcome = outcome_with(StackControl::Retry {
        max_attempts: 2,
        backoff: RetryBackoff::Fixed,
        delay: std::time::Duration::ZERO,
        overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
    });
    let action = dispatch_terminal_control(
        LifecycleSignal::Failure,
        &outcome,
        1,
        active.iteration_mut(),
        Some("sess-1"),
        resume_capable_profile(),
        Provider::Goose,
        &mut state,
        &fx.materialized,
        &mut guard,
        &ledger(&fx.source_path),
        &fx.term,
        false,
    );
    match action {
        TerminalControlAction::Continue => assert_eq!(active.iteration().attempt().number(), 2),
        other => panic!("expected Continue, got {other:?}"),
    }
    // Guard was reset so the retried attempt can emit a fresh terminal.
    assert_eq!(guard.terminal_signal(), None);
}

#[test]
fn dispatch_retry_from_finalize_continues_and_resets_guard() {
    // `finalize` is a last-chance recovery surface: a `finalize` stack
    // ending in `retry` must re-enter the loop exactly as `failure` does.
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    guard.mark_provider_launched();
    // Model the live call site: a terminal signal and `finalize` already
    // fired this iteration before the finalize stack's control dispatches.
    assert!(guard.record_event_emission(LifecycleSignal::Failure));
    assert!(guard.record_event_emission(LifecycleSignal::Finalize));
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();

    let outcome = outcome_with(StackControl::Retry {
        max_attempts: 1,
        backoff: RetryBackoff::Fixed,
        delay: std::time::Duration::ZERO,
        overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
    });
    let action = dispatch_terminal_control(
        LifecycleSignal::Finalize,
        &outcome,
        1,
        active.iteration_mut(),
        Some("sess-1"),
        resume_capable_profile(),
        Provider::Goose,
        &mut state,
        &fx.materialized,
        &mut guard,
        &ledger(&fx.source_path),
        &fx.term,
        false,
    );
    match action {
        TerminalControlAction::Continue => assert_eq!(active.iteration().attempt().number(), 2),
        other => panic!("expected Continue, got {other:?}"),
    }
    // Guard was reset so the retried attempt can emit a fresh terminal.
    assert_eq!(guard.terminal_signal(), None);
}

#[test]
fn dispatch_resume_from_finalize_seeds_prompt_state() {
    // `resume` is valid at `finalize` too (parity with `failure`).
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    guard.mark_provider_launched();
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();

    let outcome = outcome_with(StackControl::Resume {
        message: "finish the task".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    });
    let action = dispatch_terminal_control(
        LifecycleSignal::Finalize,
        &outcome,
        1,
        active.iteration_mut(),
        Some("sess-1"),
        resume_capable_profile(),
        Provider::Goose,
        &mut state,
        &fx.materialized,
        &mut guard,
        &ledger(&fx.source_path),
        &fx.term,
        false,
    );
    assert!(matches!(action, TerminalControlAction::Continue));
    // The resume directive is recorded on the freshly-advanced provider-attempt
    // slice, not on a parallel prompt-state field.
    assert_eq!(active.iteration().attempt().number(), 2);
    assert_eq!(
        active.iteration().attempt().resume_followup(),
        Some("finish the task")
    );
    assert_eq!(active.iteration().attempt().session_id(), Some("sess-1"));
}

#[test]
fn dispatch_retry_exhausts_after_budget() {
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    let mut state = prompt_state(&fx.source_path);
    // Pre-seed the retry budget to ceiling 2 (max_attempts 1 firing at 1).
    let mut active = claudine::composition::ActiveDocumentState::initial();
    active.iteration_mut().retry_budget_mut().ceiling_for(1, 1);
    let outcome = outcome_with(StackControl::Retry {
        max_attempts: 1,
        backoff: RetryBackoff::Fixed,
        delay: std::time::Duration::ZERO,
        overlay: indexmap::IndexMap::new(), overlay_files: Default::default(),
    });
    // attempt 2 has reached the ceiling → fall through (no continue).
    let action = dispatch_terminal_control(
        LifecycleSignal::Blocked,
        &outcome,
        2,
        active.iteration_mut(),
        None,
        resume_capable_profile(),
        Provider::Goose,
        &mut state,
        &fx.materialized,
        &mut guard,
        &ledger(&fx.source_path),
        &fx.term,
        false,
    );
    assert!(matches!(action, TerminalControlAction::Fallthrough));
}

#[test]
fn dispatch_resume_with_session_seeds_prompt_state() {
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    guard.mark_provider_launched();
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let outcome = outcome_with(StackControl::Resume {
        message: "please finish the task".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    });
    let action = dispatch_terminal_control(
        LifecycleSignal::Finalize,
        &outcome,
        1,
        active.iteration_mut(),
        Some("sess-42"),
        resume_capable_profile(),
        Provider::Goose,
        &mut state,
        &fx.materialized,
        &mut guard,
        &ledger(&fx.source_path),
        &fx.term,
        false,
    );
    assert!(matches!(
        action,
        TerminalControlAction::Continue
    ));
    assert_eq!(active.iteration().attempt().session_id(), Some("sess-42"));
    assert_eq!(
        active.iteration().attempt().resume_followup(),
        Some("please finish the task")
    );
}

#[test]
fn dispatch_resume_without_session_aborts_typed() {
    let fx = fixture(serde_json::json!({}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let outcome = outcome_with(StackControl::Resume {
        message: "x".to_string(),
        max_attempts: 1, delay: std::time::Duration::ZERO, backoff: darkmatter::lifecycle::actions::RetryBackoff::Fixed,
    });
    let action = dispatch_terminal_control(
        LifecycleSignal::Blocked,
        &outcome,
        1,
        active.iteration_mut(),
        None,
        resume_capable_profile(),
        Provider::Goose,
        &mut state,
        &fx.materialized,
        &mut guard,
        &ledger(&fx.source_path),
        &fx.term,
        false,
    );
    match action {
        TerminalControlAction::Abort(err) => {
            assert!(
                err.to_string().contains("requires a live provider session"),
                "unexpected: {err}"
            );
        }
        other => panic!("expected Abort, got {other:?}"),
    }
}

/// A resume refused by the session-compatibility comparison is a post-`start`,
/// pre-spawn failure, so it owes the ratified lifecycle tail: `failure` then
/// exactly one `finalize`, both able to observe the incompatibility as `err.*`.
///
/// The guard is put in the state a resumed attempt actually reaches — `start`
/// spent, the previous iteration's terminal already reset — so the assertion is
/// about the routing decision, not about a hand-built ledger.
#[test]
fn a_refused_resume_routes_through_failure_then_finalize_with_err() {
    let fx = fixture(serde_json::json!({
        "failure": [
            {"when": "err.code == 'lifecycle/not-allowed'", "then": [{"append_line": ["events.log", "exact-parent"]}]},
            {"when": "err.type == 'lifecycle' && err.subtype == 'not-allowed'", "then": [{"append_line": ["events.log", "family"]}]},
            {"when": "err.code == 'lifecycle/not-allowed/resume'", "then": [{"append_line": ["events.log",
                "resume {{ err.app }} {{ err.detail.reason }} {{ err.detail.changed[0].property }}: {{ err.detail.changed[0].before }} -> {{ err.detail.changed[0].after }}"]}]},
            {"when": "err", "then": [{"append_line": ["events.log", "{{ err.message }}"]}]}
        ],
        "finalize": [{"when": "err", "then": [{"append_line": ["events.log", "finalize-ran"]}]}]
    }));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = LifecycleRunGuard::new(&fx.config, &ctx, &emitter);
    let eng = engine(fx._dir.path());
    // The resumed attempt re-entered at `start`; the opening attempt's terminal
    // was reset by `reset_for_next_iteration`, so the slot is free again.
    assert!(guard.record_event_emission(LifecycleSignal::Start));

    let report = route_resume_refusal(
        None,
        &mut guard,
        &fx.materialized,
        &fx.source_path,
        Some(fx._dir.path()),
        &fx.term,
        &eng,
        CompositionError::LifecycleResumeIncompatible {
            source_path: fx.source_path.clone(),
            changed: vec![claudine::composition::SessionCompatibilityChange {
                property: claudine::composition::SessionCompatibilityProperty::Model,
                before: Some(serde_json::json!("opus")),
                after: Some(serde_json::json!("sonnet")),
            }],
        },
        std::time::Instant::now(),
    );

    assert_eq!(
        guard.terminal_signal(),
        Some(LifecycleSignal::Failure),
        "a post-`start` refusal is a `failure`, never a pre-flight `blocked`"
    );
    assert!(guard.finalize_emitted(), "the owed `finalize` fired");
    let log = std::fs::read_to_string(&fx.log_path).unwrap().replace("\r\n", "\n");
    let failure = log.strip_suffix("finalize-ran\n").unwrap_or_else(|| panic!("`finalize` follows the full failure message: {log}"));
    assert_eq!(log.lines().filter(|line| *line == "finalize-ran").count(), 1, "`finalize` runs exactly once: {log}");
    let mut lines = failure.lines();
    assert_eq!(lines.next(), Some("family"), "exact parent equality never matches the child, the type/subtype family does: {log}");
    assert_eq!(lines.next(), Some("resume claudine resume_incompatible model: opus -> sonnet"), "{log}");
    let message: String = lines.collect::<Vec<_>>().join("\n");
    assert_eq!(message.matches("no longer matches the session").count(), 1, "`failure` appends the template's message exactly once: {log}");
    assert!(message.contains("`opus` became `sonnet`") && message.contains("`retry`"), "{message}");
    assert!(
        report
            .downcast_ref::<CompositionError>()
            .is_some_and(|e| matches!(e.presented(), CompositionError::LifecycleResumeIncompatible { .. })),
        "the incompatibility stays the active error rather than being replaced"
    );
}

/// R8 plus Invariant 7: a refreshed plan whose *only* change is the provider
/// overlay — same provider, model, mode, prompt, and MCP set, but a different
/// configuration view — cannot resume the live session. The refusal names the
/// overlay facet alone and routes like any other incompatible resume.
#[test]
fn a_resume_whose_only_moved_facet_is_the_overlay_is_refused() {
    use claudine::provider_overlay::{OverlayPlanner, OverlayReason, OverlayReasons};

    let home = claudine::invocation_context::HomeBaseline::from_parts(
        Some(std::path::PathBuf::from("/home/u")),
        Default::default(),
    );
    let env = claudine::invocation_context::EnvBaseline::default();
    let planner = OverlayPlanner::new(&home, &env);
    let opened = planner
        .plan(Provider::Codex, OverlayReasons::single(OverlayReason::Mcp))
        .unwrap();
    let refreshed = planner
        .plan(
            Provider::Codex,
            [OverlayReason::Mcp, OverlayReason::RepoResources].into_iter().collect(),
        )
        .unwrap();
    let launch = std::collections::HashMap::new();
    let key = |overlay| {
        crate::commands::wrap::harness_orch::session_key::session_compat_key(
            Provider::Codex,
            resume_capable_profile(),
            Path::new("/usr/bin/codex"),
            Path::new("/repo"),
            false,
            true,
            true,
            false,
            &[],
            &[],
            &launch,
            None,
            Some(overlay),
        )
    };
    let changed = key(&opened).incompatibilities(&key(&refreshed));
    assert_eq!(
        changed,
        vec![claudine::composition::SessionCompatibilityChange {
            property: claudine::composition::SessionCompatibilityProperty::Overlay,
            before: None,
            after: None,
        }],
        "the overlay facet is named alone and discloses no plan encoding",
    );

    let fx = fixture(serde_json::json!({"failure": [{"when": "err", "then": [{"append_line": ["events.log", "{{ err.message }}"]}]}]}));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = LifecycleRunGuard::new(&fx.config, &ctx, &emitter);
    let eng = engine(fx._dir.path());
    assert!(guard.record_event_emission(LifecycleSignal::Start));

    let report = route_resume_refusal(
        None,
        &mut guard,
        &fx.materialized,
        &fx.source_path,
        Some(fx._dir.path()),
        &fx.term,
        &eng,
        CompositionError::LifecycleResumeIncompatible {
            source_path: fx.source_path.clone(),
            changed,
        },
        std::time::Instant::now(),
    );

    assert_eq!(guard.terminal_signal(), Some(LifecycleSignal::Failure));
    let log = std::fs::read_to_string(&fx.log_path).unwrap();
    assert!(
        log.contains("no longer matches the session") && log.contains("the provider overlay"),
        "`failure` observes the refusal naming the overlay facet; got {log:?}"
    );
    assert!(
        report
            .downcast_ref::<CompositionError>()
            .is_some_and(|e| matches!(e.presented(), CompositionError::LifecycleResumeIncompatible { .. })),
    );
}

/// The refusal for a setting the provider cannot carry takes the same route as
/// an incompatible plan. A raise inside the catch stacks supersedes it, as it
/// supersedes every post-`start` launch failure; without one the typed
/// refusal propagates.
#[test]
fn a_resume_setting_refusal_routes_like_a_launch_failure_and_yields_to_a_cleanup_raise() {
    let route = |finalize: serde_json::Value| {
        let fx = fixture(serde_json::json!({
            "failure": [{"when": "err", "then": [{"append_line": ["events.log",
                "{{ err.code }} {{ err.detail.provider }} {{ err.detail.settings[0] }}"]}]}],
            "finalize": finalize,
        }));
        let emitter = RecordingEmitter::default();
        let ctx = LifecycleRuntimeContext {
            settings: &fx.settings,
            messaging: &fx.messaging,
            term: &fx.term,
            source_path: &fx.source_path,
            repo_root: Some(fx._dir.path()),
            launch_area: None,
            context: None,
        };
        let mut guard = LifecycleRunGuard::new(&fx.config, &ctx, &emitter);
        let eng = engine(fx._dir.path());
        assert!(guard.record_event_emission(LifecycleSignal::Start));
        let report = route_resume_refusal(
            None,
            &mut guard,
            &fx.materialized,
            &fx.source_path,
            Some(fx._dir.path()),
            &fx.term,
            &eng,
            CompositionError::LifecycleResumeSettingUnsupported {
                source_path: fx.source_path.clone(),
                provider: "opencode".to_string(),
                settings: vec!["system_prompt".to_string()],
            },
            std::time::Instant::now(),
        );
        assert_eq!(guard.terminal_signal(), Some(LifecycleSignal::Failure));
        assert!(guard.finalize_emitted(), "the owed `finalize` fired");
        let log = std::fs::read_to_string(&fx.log_path).unwrap();
        assert_eq!(log.lines().next(), Some("lifecycle/not-allowed/resume-setting opencode system_prompt"), "{log}");
        report
            .downcast_ref::<CompositionError>()
            .is_some_and(|e| matches!(e.presented(), CompositionError::LifecycleResumeSettingUnsupported { .. }))
    };

    assert!(route(serde_json::json!([])), "without a raise the typed refusal propagates");
    assert!(
        !route(serde_json::json!([{"append_line": ["events.log", "{{ missing_root() }}"]}])),
        "a raise in the cleanup stack supersedes the refusal"
    );
}

/// A `retry.with` evaluation failure raises before any dispatch: the run halts
/// through the evaluation-error path, no retry overlay is staged, no attempt
/// is spent, and no retry budget is established — even under `no_error`.
#[test]
fn a_failed_retry_overlay_spends_no_attempt_and_stages_nothing() {
    let fx = fixture(serde_json::json!({
        "failure": [{ "retry": {
            "max_attempts": 1,
            "no_error": true,
            "with": { "reason": "{{ missing_root() }}" },
        } }],
    }));
    std::fs::write(&fx.source_path, "---\ntitle: t\n---\nbody\n").unwrap();
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings,
        messaging: &fx.messaging,
        term: &fx.term,
        source_path: &fx.source_path,
        repo_root: Some(fx._dir.path()),
        launch_area: None,
        context: None,
    };
    let mut guard = dispatch_guard(&fx.config, &ctx, &emitter);
    guard.mark_provider_launched();
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let event_err = LifecycleErrorInfo::from_action_failure("agent_failure", "boom");

    let result = drive_terminal_recovery(
        &mut guard,
        LifecycleSignal::Failure,
        Some(&event_err),
        &fx.materialized,
        Some(fx._dir.path()),
        &fx.term,
        &engine(fx._dir.path()),
        loop_start_now(),
        1,
        active.iteration_mut(),
        Some("sess-1"),
        resume_capable_profile(),
        Provider::Claude,
        &mut state,
        &ledger(&fx.source_path),
        false,
    );

    let error = match result {
        Err(error) => error,
        Ok(_) => panic!("an overlay evaluation failure halts the run"),
    };
    let rendered = error.to_string();
    assert!(
        rendered.contains("`failure[0].retry`")
            && rendered.contains("could not be resolved for the `retry`"),
        "the halt is the typed overlay failure at the authored retry: {rendered}"
    );
    assert_eq!(state.pending_retry_overlay, None, "no overlay is installed");
    assert_eq!(state.entry, claudine::composition::DocumentEntryReason::Direct, "no retry entry");
    assert_eq!(active.iteration().attempt().number(), 1, "no attempt is spent");
    assert_eq!(active.iteration().retry_budget().ceiling(), None, "no retry budget is established");
}

fn assert_document_recovery_event_order(control: serde_json::Value) {
    let fx = fixture(serde_json::json!({
        "start": {"stderr": "start"},
        "failure": [{"stderr": "failure"}, control],
        "finalize": {"stderr": "finalize"}
    }));
    let emitter = RecordingEmitter::default();
    let ctx = LifecycleRuntimeContext {
        settings: &fx.settings, messaging: &fx.messaging, term: &fx.term,
        source_path: &fx.source_path, repo_root: Some(fx._dir.path()),
        launch_area: Some(fx._dir.path()), context: None,
    };
    let mut guard = LifecycleRunGuard::new(&fx.config, &ctx, &emitter);
    let eng = engine(fx._dir.path());
    let mut state = prompt_state(&fx.source_path);
    let mut active = claudine::composition::ActiveDocumentState::initial();
    let ledger = ledger(&fx.source_path);
    for attempt in 1..=2 {
        run_lifecycle_event(&mut guard, LifecycleSignal::Start, &fx.materialized,
            &fx.source_path, Some(fx._dir.path()), &fx.term, &eng, None, loop_start_now());
        guard.mark_provider_launched();
        let recovery = drive_terminal_recovery(&mut guard, LifecycleSignal::Failure,
            None, &fx.materialized, Some(fx._dir.path()), &fx.term, &eng,
            loop_start_now(), attempt, active.iteration_mut(), Some("session"),
            resume_capable_profile(), Provider::Claude, &mut state, &ledger, false).unwrap();
        if attempt == 1 {
            assert!(matches!(recovery, TerminalRecovery::NextAttempt));
            assert!(!guard.finalize_emitted());
        } else {
            assert!(matches!(recovery, TerminalRecovery::Completed));
            assert!(guard.finalize_emitted());
        }
    }
    let signals: Vec<_> = emitter.events().into_iter().filter_map(|event| match event {
        Emitted::Stderr(signal, _) => Some(signal), _ => None,
    }).collect();
    assert_eq!(signals, [LifecycleSignal::Start, LifecycleSignal::Failure,
        LifecycleSignal::Start, LifecycleSignal::Failure, LifecycleSignal::Finalize]);
}

#[test]
fn document_retry_reenters_directly_without_finalizing_failed_attempt() {
    assert_document_recovery_event_order(serde_json::json!({"retry": {"max_attempts": 1}}));
}

#[test]
fn document_resume_reenters_directly_without_finalizing_failed_attempt() {
    assert_document_recovery_event_order(serde_json::json!({"resume": {"message": "continue", "max_attempts": 1}}));
}
