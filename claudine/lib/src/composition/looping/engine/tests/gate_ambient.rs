//! The `loop:` gate's lifecycle concerns read the `loop` global.

use super::*;
use crate::composition::lifecycle::{LifecycleEmitter, LifecycleRuntimeContext, parse_lifecycle_config};
use std::sync::Mutex;

/// Records every line the gate's notification fields and stack produce,
/// tagged with the channel that carried it.
#[derive(Default)]
pub(super) struct TextRecorder {
    pub(super) lines: Mutex<Vec<String>>,
}

impl TextRecorder {
    fn push(&self, channel: &str, text: &str) {
        self.lines.lock().unwrap().push(format!("{channel}: {text}"));
    }
}

impl LifecycleEmitter for TextRecorder {
    fn emit_stderr(
        &self,
        signal: LifecycleSignal,
        text: &str,
        _term: &biscuit_terminal::terminal::Terminal,
    ) {
        self.push(&format!("stderr[{}]", signal.property_name()), text);
    }
    fn emit_message(
        &self,
        text: &str,
        _source_path: &Path,
        _repo_root: Option<&Path>,
        _messaging: &crate::messaging::RuntimeMessagingSettings,
    ) {
        self.push("message", text);
    }
    fn emit_info(&self, text: &str, _term: &biscuit_terminal::terminal::Terminal) {
        self.push("info", text);
    }
    fn emit_warn(&self, text: &str, _term: &biscuit_terminal::terminal::Terminal) {
        self.push("warn", text);
    }
    fn emit_user_event(&self, _: LifecycleSignal, occurrence: &darkmatter::user_events::catalog::EventOccurrence, _: &biscuit_terminal::terminal::Terminal) {
        self.push("event", &serde_json::to_string(occurrence.finished().as_ref()).unwrap());
    }
    fn emit_speech(&self, _text: &str, _tts_config: biscuit_speaks::TtsConfig) {}
    fn emit_effect(&self, _name: &str) {}
    fn emit_notification(&self, _title: &str) {}
}

const AMBIENT: &str = "count={{loop.count}} first={{loop.is_first}} last={{loop['is_last']}} \
                       out={{loop.last_output}} code={{loop.last_exit_code}}";

/// Every `loop` member resolves in the gate's `info`, `warn`, `message`, and
/// `stderr` actions and in a guarded branch (both its `when:` and its action),
/// by dotted and static-bracket access, on every pass including the one that
/// ends the loop, with the values the condition reads: those of the iteration
/// that just finished.
#[test]
fn loop_gate_concerns_read_just_finished_iteration_ambient_on_every_pass() {
    let config = LoopConfig {
        condition: LoopCondition::Until("loop.count >= 2".into()),
        actions: vec![LoopAction::Increment("counter".into())],
        max_iterations: None,
        max_template: None,
        on_rate_limit: None,
    };
    let lifecycle = parse_lifecycle_config(
        &json!({
            "loop": {
                "gate": [
                    { "stderr": format!("stderr {AMBIENT}") },
                    { "info": format!("info {AMBIENT}") },
                    { "warn": format!("warn {AMBIENT}") },
                    { "message": format!("message {AMBIENT}") },
                    { "when": "loop.count >= 1", "then": [{ "info": format!("stack {AMBIENT}") }] },
                ],
            },
        }),
        Path::new("loop.md"),
    )
    .unwrap();
    let emitter = TextRecorder::default();
    let settings = crate::events::GlobalSettings::default();
    let messaging = crate::messaging::RuntimeMessagingSettings {
        user: None,
        repo: None,
    };
    let term = biscuit_terminal::terminal::Terminal::default();
    let lifecycle_ctx = LifecycleRuntimeContext {
        settings: &settings,
        messaging: &messaging,
        term: &term,
        source_path: Path::new("loop.md"),
        repo_root: None,
        launch_area: None,
        context: None,
    };
    let effect_engine = darkmatter::effects::EffectEngine::builder()
        .mutation_root(Path::new("."))
        .auto_rehash(false)
        .build();
    let initial = object(json!({"counter": 0}));

    let result = execute_loop_with_lifecycle(
        Path::new("loop.md"),
        &config,
        initial.clone(),
        &initial,
        None,
        None,
        LoopExecutionOptions::default(),
        &lifecycle,
        &lifecycle_ctx,
        &effect_engine,
        &crate::composition::lifecycle_executor::SystemShellRunner,
        &emitter,
        crate::test_support::process_context(),
        None,
        |ctx, guard| {
            guard.emit_start_once();
            // Pass 1 settles as `success` with status 3, so the gate's
            // `loop.last_exit_code` is distinguishable from the entry value.
            let output = format!("out-{}", ctx.iteration);
            Ok(if ctx.iteration == 1 {
                LoopIterationOutput { exit_code: 3, ..LoopIterationOutput::success(output) }
            } else {
                LoopIterationOutput::success(output)
            })
        },
    )
    .unwrap();

    assert!(result.error.is_none(), "got: {result:?}");
    assert_eq!(result.iteration_count, 2);
    let pass = |count, first, last, code| {
        format!("count={count} first={first} last={last} out=out-{count} code={code}")
    };
    let pass_one = pass(1, true, false, 3);
    // Under the default cap neither pass is the last permitted one.
    let pass_two = pass(2, false, false, 0);
    let mut lines = emitter.lines.into_inner().unwrap();
    lines.sort();
    let mut expected: Vec<String> = [&pass_one, &pass_two]
        .iter()
        .flat_map(|values| {
            [
                format!("info: info {values}"),
                format!("warn: warn {values}"),
                format!("message: message {values}"),
                format!("stderr[loop]: stderr {values}"),
                format!("info: stack {values}"),
            ]
        })
        .collect();
    expected.sort();
    assert_eq!(lines, expected);
}
