//! What each spawn mode publishes into the attempt's [`SpawnObservation`]:
//! the visible child ID (`current.agent_pid`) and the sticky "a child started"
//! bit, checked independently.
//!
//! Spawn failures are injected at the shared boundary
//! ([`spawn_observed`](super::super::spawn_observed)) through the per-thread
//! fault queue, so the retained child in the fallback cases is real while its
//! replacement deterministically fails.

use super::super::super::control::{ControlChannels, FallbackLaunch, Readiness, StdioControl};
use super::super::{SpawnFault, SpawnObservation, spawn_faults};
use super::*;
use crate::commands::wrap::stream_io::StreamOutput;
use claudine::invocation_context::AttemptPid;
use claudine::signals::SignalHub;
use claudine::stream::parser::SemanticStreamParser;
use claudine::stream::summary::StreamExecutionSummary;
use std::process::ChildStdin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::super::super::timeouts::TimeoutConfig;

fn observation() -> (SpawnObservation, AttemptPid) {
    let attempt = AttemptPid::default();
    (SpawnObservation::new(attempt.clone()), attempt)
}

fn io() -> ChildIoOptions<'static> {
    ChildIoOptions {
        stdout_noise_prefixes: &[],
        stderr_noise_prefixes: &[],
        stdin_seed: None,
    }
}

#[test]
fn a_captured_spawn_publishes_the_child_it_returns() {
    let (mut observed, attempt) = observation();
    let (binary, args) = test_shell_command("echo ok", "echo ok");
    let result = run_child_capture(&binary, &args, &minimal_env(), &test_cwd(), None, false, io(), &mut observed, None, None)
        .expect("the shell fixture spawns");
    assert!(observed.any_child_spawned());
    assert_eq!(attempt.get(), result.agent_pid, "the visible child is the one the result reports");
    assert!(attempt.get().is_some());
}

#[test]
fn an_inherited_spawn_publishes_the_child_it_returns() {
    let (mut observed, attempt) = observation();
    let (binary, args) = test_shell_command("exit 0", "exit 0");
    let result = run_child(&binary, &args, &minimal_env(), &test_cwd(), None, false, io(), &mut observed)
        .expect("the shell fixture spawns");
    assert!(observed.any_child_spawned());
    assert_eq!(attempt.get(), result.agent_pid);
    assert!(attempt.get().is_some());
}

#[test]
fn a_refused_spawn_publishes_nothing() {
    let (mut observed, attempt) = observation();
    let result = run_child_capture(
        Path::new("/nonexistent/binary/that/does/not/exist"),
        &[],
        &minimal_env(),
        &test_cwd(),
        None,
        false,
        io(),
        &mut observed,
        None,
        None,
    );
    assert!(result.is_err());
    assert!(!observed.any_child_spawned());
    assert_eq!(attempt.get(), None);
}

/// A child that started and then failed setup is still the attempt's child:
/// its ID stays visible to the failure events.
#[test]
fn a_setup_failure_after_the_spawn_keeps_the_child_visible() {
    let (mut observed, attempt) = observation();
    spawn_faults::inject(&[SpawnFault::FailAfterPublish]);
    let (binary, args) = test_shell_command("echo ok", "echo ok");
    let result = run_child_capture(&binary, &args, &minimal_env(), &test_cwd(), None, false, io(), &mut observed, None, None);
    let Err(error) = result else { panic!("the injected setup failure surfaces") };
    assert!(error.to_string().contains("injected post-spawn setup failure"), "{error}");
    assert!(observed.any_child_spawned());
    assert!(attempt.get().is_some(), "the recorded child stays visible");
}

/// The same failure once the child has run to its own exit: the child that
/// ran stays visible.
#[test]
fn a_setup_failure_after_the_child_exits_keeps_the_child_visible() {
    let (mut observed, attempt) = observation();
    spawn_faults::inject(&[SpawnFault::FailAfterExit]);
    let (binary, args) = test_shell_command("echo ok", "echo ok");
    let result = run_child_capture(&binary, &args, &minimal_env(), &test_cwd(), None, false, io(), &mut observed, None, None);
    let Err(error) = result else { panic!("the injected setup failure surfaces") };
    assert!(error.to_string().contains("injected post-spawn setup failure"), "{error}");
    assert!(observed.any_child_spawned());
    assert!(attempt.get().is_some(), "the recorded child stays visible");
}

/// A control session scripted for one readiness outcome.
struct ScriptedControl {
    ready: bool,
    fallback: Option<FallbackLaunch>,
    stdin: Mutex<Option<ChildStdin>>,
    /// The retained child's ID, as the spawn path handed it over.
    retained_pid: Mutex<Option<u32>>,
}

impl ScriptedControl {
    fn new(ready: bool, fallback: Option<FallbackLaunch>) -> Arc<Self> {
        Arc::new(Self { ready, fallback, stdin: Mutex::new(None), retained_pid: Mutex::new(None) })
    }

    fn retained_pid(&self) -> Option<u32> {
        *self.retained_pid.lock().unwrap()
    }
}

impl StdioControl for ScriptedControl {
    fn open(&self, stdin: ChildStdin, child_pid: u32, _channels: ControlChannels) -> std::io::Result<()> {
        *self.stdin.lock().unwrap() = Some(stdin);
        *self.retained_pid.lock().unwrap() = Some(child_pid);
        Ok(())
    }

    fn observe(&self, _line: &str) {}

    fn readiness(&self) -> Readiness {
        match self.ready {
            true => Readiness::Ready,
            false => Readiness::Failed("scripted: never ready".to_string()),
        }
    }

    fn abandon_readiness(&self, _reason: &str) -> bool {
        !self.ready
    }

    fn readiness_deadline(&self) -> Duration {
        Duration::from_secs(5)
    }

    fn submit(&self, _task: &str) -> std::io::Result<()> {
        // Closing stdin is the whole task: the fixture child ignores it.
        self.stdin.lock().unwrap().take();
        Ok(())
    }

    fn finish(&self) {
        self.stdin.lock().unwrap().take();
    }

    fn fallback(&self) -> Option<FallbackLaunch> {
        self.fallback.clone()
    }
}

/// A parser that ignores the stream and reports a plain exit.
struct ExitOnly;

impl SemanticStreamParser for ExitOnly {
    fn feed_line(&mut self, _line: &str) {}

    fn finish(self: Box<Self>, exit_code: i32) -> StreamExecutionSummary {
        self.snapshot(exit_code)
    }

    fn snapshot(&self, exit_code: i32) -> StreamExecutionSummary {
        StreamExecutionSummary { exit_code, ..Default::default() }
    }
}

fn run_retained(
    control: Arc<ScriptedControl>,
    observed: &mut SpawnObservation,
) -> color_eyre::eyre::Result<super::super::super::ProcessResult<StreamExecutionSummary>> {
    let (binary, args) = test_shell_command("echo ok", "echo ok");
    run_child_stream_semantic(
        &binary,
        &args,
        &minimal_env(),
        &test_cwd(),
        TimeoutConfig::default(),
        &[],
        false,
        false,
        Some("the task"),
        Box::new(|_, _, _| Box::new(ExitOnly)),
        observed,
        Default::default(),
        StreamOutput::test_recorder(Arc::new(Mutex::new(Vec::new()))),
        None,
        None,
        None,
        None,
        None,
        Arc::new(SignalHub::without_table()),
        None,
        Some(control as Arc<dyn StdioControl>),
    )
}

fn fallback() -> Option<FallbackLaunch> {
    let (_, args) = test_shell_command("echo fallback", "echo fallback");
    Some(FallbackLaunch { args, warning: "scripted fallback".to_string() })
}

#[test]
fn a_ready_retained_child_is_the_visible_child() {
    let (mut observed, attempt) = observation();
    let control = ScriptedControl::new(true, None);
    let result = run_retained(Arc::clone(&control), &mut observed).expect("the retained child runs");
    assert!(observed.any_child_spawned());
    assert_eq!(attempt.get(), control.retained_pid());
    assert_eq!(attempt.get(), result.agent_pid);
}

/// No fallback: the attempt ends with the child that never became ready,
/// which is the child its failure events read.
#[test]
fn a_retained_child_without_a_fallback_stays_visible() {
    let (mut observed, attempt) = observation();
    let control = ScriptedControl::new(false, None);
    assert!(run_retained(Arc::clone(&control), &mut observed).is_err());
    assert!(observed.any_child_spawned());
    assert!(control.retained_pid().is_some());
    assert_eq!(attempt.get(), control.retained_pid());
}

/// A fallback replaces the retained child: the visible child is the
/// fallback's.
#[test]
fn a_successful_fallback_is_the_visible_child() {
    let (mut observed, attempt) = observation();
    let control = ScriptedControl::new(false, fallback());
    let result = run_retained(Arc::clone(&control), &mut observed).expect("the fallback runs");
    assert!(observed.any_child_spawned());
    assert_eq!(attempt.get(), result.agent_pid, "the fallback's child is visible");
    assert_ne!(attempt.get(), control.retained_pid(), "never the replaced child");
}

/// A fallback that cannot spawn leaves no child to expose, while the attempt
/// still counts as launched: the retained child did start.
#[test]
fn a_fallback_that_fails_to_spawn_leaves_no_visible_child_but_stays_launched() {
    let (mut observed, attempt) = observation();
    spawn_faults::inject(&[SpawnFault::Pass, SpawnFault::RefuseSpawn]);
    let control = ScriptedControl::new(false, fallback());
    let Err(error) = run_retained(Arc::clone(&control), &mut observed) else { panic!("the fallback spawn fails") };
    assert!(error.to_string().contains("injected spawn failure"), "{error}");
    assert!(control.retained_pid().is_some(), "the retained child was real");
    assert!(observed.any_child_spawned(), "the launch bit is sticky");
    assert_eq!(attempt.get(), None);
}
