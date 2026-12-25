//! Phase 7 — atomic task execution and lifecycle semantics.
//!
//! Every test drives the public seam ([`TaskExecution::run`]) over a task node
//! produced by preflight over current grammar, with legacy stacks restored
//! as explicit internal execution models (see `preflight::runtime_fixture`), because the
//! contract under test starts at the node: approved shell bytes, the authoring
//! directory a reference resolved from, and the composition mode of the
//! referenced document are all decided before execution and must survive it
//! unchanged.


use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::AtomicBool;
// Every `Instant` reader in this file is a Unix-only reap or interrupt test;
// the `cmd` twins state their budgets as literals.
#[cfg(unix)]
use std::time::Instant;

use biscuit_terminal::discovery::detection::ColorDepth;
use biscuit_terminal::terminal::Terminal;
use darkmatter::effects::EffectEngine;
use darkmatter::markdown::compose::{ComposeContext, EffectiveStateBuilder};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use crate::composition::error::CompositionError;
use crate::composition::lifecycle::executor::{ShellRunError, ShellRunner};
use crate::composition::lifecycle::{LifecycleEmitter, LifecycleSignal};
use crate::composition::sequence::preflight::runtime_fixture::{
    RuntimeFixture, load_sequence_fixture, write_sequence_fixture,
};
use crate::composition::sequence::{build_step_overlay, resolve_sequence_plan};
use crate::events::GlobalSettings;
use crate::messaging::RuntimeMessagingSettings;
use crate::render::{TaskLiveOutput, TaskStreamSink};

#[test]
fn system_task_shell_observes_agent_cwd() {
    let expected = crate::child_environment::initialize_process_launch_directory(
        crate::child_environment::LaunchDirectoryMode::Ordinary,
    )
    .unwrap()
    .to_string_lossy()
    .into_owned();
    let output = SystemTaskShell::default()
        .run(agent_cwd_echo_source(), Duration::from_secs(5), None, None)
        .unwrap();
    assert_eq!(output.exit_code, 0);
    assert_eq!(output.stdout.trim(), expected);
}

#[cfg(windows)]
fn agent_cwd_echo_source() -> &'static str {
    "echo %AGENT_CWD%"
}

#[cfg(not(windows))]
fn agent_cwd_echo_source() -> &'static str {
    "printf %s \"$AGENT_CWD\""
}

/// A unique path a surviving descendant would write to.
fn marker_path(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "claudine-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    ))
}

// -- backgrounded-descendant observation ------------------------------------


/// A backgrounded descendant that publishes its own pid before it waits, so
/// the reap that kills it is observable rather than inferred.
///
/// Every reap contract below is a *negative* — no late file, no late frame —
/// and a negative can only be inferred by waiting past the moment a survivor
/// would have acted. Watching the pid makes it positive: once the process is
/// gone it can neither write nor reach the stream, so the assertion lands as
/// soon as the kill lands instead of a fixed margin past a write time the
/// descendant never reached. A survivor still fails, and fails naming the pid
/// that outlived its command.
///
/// The command's process group is watched the same way, because the
/// descendant is only the member the fixture chose to publish: a process the
/// command shell forked itself, such as a trailing `sleep`, can outlive the
/// reap too.
#[cfg(unix)]
struct BackgroundedDescendant {
    pid_path: PathBuf,
    group_path: PathBuf,
}

#[cfg(unix)]
impl BackgroundedDescendant {
    /// How long the reap may take once `run` has returned. Generous by two
    /// orders of magnitude over the observed cost (the kill has normally
    /// already landed), because the only thing this bound is protecting
    /// against is a genuinely unreaped tree.
    const REAP_DEADLINE: Duration = Duration::from_secs(10);

    fn new(tag: &str) -> Self {
        Self {
            pid_path: marker_path(&format!("{tag}-pid")),
            group_path: marker_path(&format!("{tag}-pgid")),
        }
    }

    /// A shell fragment that backgrounds `body` in a process that records its
    /// pid, and does not return until that pid is on disk.
    ///
    /// `body` runs under its own `/bin/sh -c` rather than in a `( … )`
    /// subshell because POSIX `$$` inside a subshell expands to the *parent*
    /// shell's pid — the command shell, which exits on its own and would prove
    /// nothing about the descendant.
    ///
    /// The command shell then waits for the pid file. Without that wait the
    /// fixture races the contract under test: for a command as short as
    /// `printf 'now\n'` the reap lands within a few milliseconds, and under
    /// full-suite load the descendant had not yet reached its first statement
    /// — so the test failed at its own deadline rather than on the behavior.
    /// Making publication a precondition of the command completing also
    /// removes the vacuous case where nothing was ever backgrounded. `exit 90`
    /// bounds the wait at ~60 s so a broken fixture fails loudly instead of
    /// hanging. The budget is deliberately long: every iteration forks
    /// `/bin/sleep`, so the loop's wall-clock cost and the descendant's
    /// publication delay stretch together under load — a short attempt budget
    /// can give up on a descendant that was merely starved, failing the test
    /// on fixture timing rather than on the behavior under test.
    ///
    /// The command shell first records its own pid, which is the group id:
    /// the runner makes it the leader of a new group.
    fn background(&self, body: &str) -> String {
        format!(
            "echo $$ > \"{group}\"; \
             /bin/sh -c 'echo $$ > \"{pid}\"; {body}' & \
             attempts=0; while [ ! -s \"{pid}\" ]; do \
             attempts=$((attempts + 1)); [ $attempts -lt 6000 ] || exit 90; \
             sleep 0.01; done;",
            pid = self.pid_path.display(),
            group = self.group_path.display(),
        )
    }

    /// A body that performs `action` only when the descendant outlived the
    /// command shell — the survivor tell every reap contract asserts never
    /// fires.
    ///
    /// Gated on the parent's death, not on a fuse. The first form was
    /// `sleep 1; <action>`: the descendant acted one second after it started
    /// and the test asserted the reap landed first. Under full-suite load the
    /// kill chain — the command shell noticing the pid file, its first stdout
    /// byte, the capture thread reading it, the 20 ms wait poll, the group
    /// SIGKILL — once took ~30 s, so the marker landed ahead of a *working*
    /// reap and the test reported a leak that never happened. The reap kills
    /// the descendant and its parent in one broadcast, so a reaped descendant
    /// never observes the death at any load; a genuine survivor sees the
    /// parent go (a zombie still answers `kill -0`, so the observation waits
    /// for the epilogue's `child.wait`) and acts within one poll interval.
    /// The trailing `sleep 30` keeps a survivor alive past `REAP_DEADLINE` so
    /// `assert_reaped`'s pid watch reports it by pid — it exits on its own,
    /// so a failed run leaves nothing behind. `action` must not contain
    /// single quotes: the body is interpolated into a single-quoted
    /// `/bin/sh -c '…'` string by [`Self::background`].
    fn survivor_action(action: &str) -> String {
        format!("while kill -0 $PPID 2>/dev/null; do sleep 0.1; done; {action}; sleep 30")
    }

    /// Block until the recorded process and every member of the command's
    /// process group are gone, then drop the pid files.
    ///
    /// ## Panics
    ///
    /// Panics if the pid was never published, or if the process or a group
    /// member is still alive at [`Self::REAP_DEADLINE`]. A surviving group is
    /// killed first, so a failed run leaves nothing behind.
    fn assert_reaped(&self) {
        let stop = Instant::now() + Self::REAP_DEADLINE;
        let pid = loop {
            if let Ok(text) = fs::read_to_string(&self.pid_path)
                && let Ok(pid) = text.trim().parse::<i32>()
            {
                break pid;
            }
            assert!(
                Instant::now() < stop,
                "the descendant never published its pid to {}, so nothing was \
                 backgrounded and the reap assertion would be vacuous",
                self.pid_path.display(),
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        while process_is_alive(pid) && Instant::now() < stop {
            std::thread::sleep(Duration::from_millis(5));
        }
        let alive = process_is_alive(pid);
        let _ = fs::remove_file(&self.pid_path);
        assert!(
            !alive,
            "the backgrounded descendant (pid {pid}) outlived its command by \
             more than {:?}",
            Self::REAP_DEADLINE,
        );

        let group: i32 = fs::read_to_string(&self.group_path)
            .expect("the command shell records its group before backgrounding")
            .trim()
            .parse()
            .expect("the recorded group id is a number");
        let _ = fs::remove_file(&self.group_path);
        while group_has_live_member(group) && Instant::now() < stop {
            std::thread::sleep(Duration::from_millis(5));
        }
        let survived = group_has_live_member(group);
        if survived {
            // SAFETY: `kill(2)` on the group this test's command led.
            unsafe {
                libc::kill(-group, libc::SIGKILL);
            }
        }
        assert!(
            !survived,
            "a member of the command's process group {group} outlived its \
             command by more than {:?}",
            Self::REAP_DEADLINE,
        );
    }
}

/// Whether `pid` still names a live or not-yet-reaped process.
///
/// `kill(pid, 0)` performs the permission and existence checks without
/// delivering a signal; it keeps succeeding while the process is a zombie,
/// which is why callers poll rather than sample once.
#[cfg(unix)]
fn process_is_alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Whether process group `pgid` still has a member that can be signalled.
///
/// Like [`process_is_alive`] it counts a zombie on Linux; macOS answers
/// `EPERM` for a group of zombies, which reads as empty.
#[cfg(unix)]
fn group_has_live_member(pgid: i32) -> bool {
    unsafe { libc::kill(-pgid, 0) == 0 }
}

// -- fixtures ---------------------------------------------------------------

/// Which of a [`TaskStreamSink`]'s two channels a write arrived on.
///
/// Shared vocabulary rather than per-module, because the channel a frame lands
/// on *is* the contract under test in both the streaming and group-framing
/// suites.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Channel {
    /// Headers, footers, warnings, and a shell command's stderr — stderr in
    /// production.
    Status,
    /// Task and provider data — stdout in production.
    Data,
}

fn write_source(dir: &Path, name: &str, frontmatter: &[(&str, Value)], body: &str) -> String {
    let mut text = String::from("---\n");
    for (key, value) in frontmatter {
        text.push_str(&format!("{key}: {}\n", serde_json::to_string(value).unwrap()));
    }
    text.push_str("---\n\n");
    text.push_str(body);
    let path = dir.join(name);
    fs::write(&path, &text).unwrap();
    path.display().to_string()
}

fn write_yaml(dir: &Path, name: &str, value: &Value) {
    fs::write(dir.join(name), serde_json::to_string_pretty(value).unwrap()).unwrap();
}

/// `path` in the portable spelling `message` names it by. An external task
/// document is canonicalized, which re-spells the Windows runner's 8.3
/// `RUNNER~1` temp directory and macOS's `/var` symlink; the sequence's own
/// document keeps the spelling it was opened with. Either names the same file.
fn reported_source(path: &Path, message: &str) -> String {
    let raw = biscuit_file::to_forward_slash_string(path);
    let canonical =
        biscuit_file::to_forward_slash_string(&biscuit_file::canonicalize_simplified(path).unwrap());
    // The canonical spelling first: on macOS the raw one is its suffix.
    [canonical, raw]
        .into_iter()
        .find(|spelling| message.contains(spelling.as_str()))
        .unwrap_or_else(|| panic!("{message}\nnames neither spelling of {}", path.display()))
}

/// A sequence document whose single step is the task under test.
fn one_step_source(dir: &Path, step: Value) -> String {
    write_sequence_fixture(
        dir,
        "seq.yaml",
        &[("sequence", json!([step]))],
    )
}

/// Everything one task execution needs, owned so the borrows taken in
/// [`Fixture::execute`] stay alive for the call.
struct Fixture {
    _dir: TempDir,
    graph: PreflightGraph,
    state: EffectiveState,
    frontmatter: Map<String, Value>,
    overlay: Value,
    engine: EffectEngine,
    _engine_dir: TempDir,
    term: Terminal,
    settings: GlobalSettings,
    messaging: RuntimeMessagingSettings,
    source_path: PathBuf,
    file_resolution_context: biscuit_file::FileResolutionContext,
}

impl Fixture {
    /// Build the preflight graph for a sequence document and capture the
    /// effective state its first step composes against.
    fn build(dir: TempDir, source: &str) -> Result<Self, CompositionError> {
        Self::build_under(dir, source, None)
    }

    /// [`Self::build`] with preflight resolving under `environment` instead
    /// of whatever the demand-driven context captured.
    fn build_under(
        dir: TempDir,
        source: &str,
        environment: Option<&crate::invocation_context::DocumentEnvironment>,
    ) -> Result<Self, CompositionError> {
        // Anchored on the fixture directory. The `ComposeContext` below is
        // already demand-driven for the same reason, but `resolve_composition_source`
        // walks the *process* CWD's repository topology before either of them
        // runs, which under nextest is the monorepo checkout.
        let resolved = load_sequence_fixture(source)?;
        let runtime_fixture = RuntimeFixture::new(&resolved, dir.path());
        let fixture_source = &runtime_fixture.source;
        let plan = resolve_sequence_plan(fixture_source, &crate::test_support::context_for(&resolved.resolved_path))?.expect("fixture declares a sequence");
        // Demand-driven: no fixture references `ctx.*`, so the preflight walk is
        // handed a date/time-only context instead of probing git, the repo, the
        // OS, and the hardware once per test.
        let mut context = ComposeContext::capture_for_content(&PathBuf::from("."), "");
        if let Some(environment) = environment {
            *context.env_mut() = environment.vars().clone();
        }
        let graph = runtime_fixture.build(&plan, context.clone(), &crate::test_support::context_for(&resolved.resolved_path))?;

        let mut approved = darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals::new();
        for candidate in &graph.template_candidates {
            if candidate.requirement == darkmatter::markdown::compose::shell_expansion::template::ModeRequirement::AnyMode {
                for command in candidate.resolved.as_ref().expect("byte-eligible fixture site") {
                    approved.insert_exact(command.clone());
                }
            } else {
                approved.insert_template(candidate.shape().expect("fixture template"));
            }
        }
        graph.record_shell_authorization(approved, crate::harness::CapturedPermissions::Absent);

        let overlay = build_step_overlay(&plan, 0).as_set_overrides(None);
        let mut frontmatter: Map<String, Value> = resolved
            .markdown
            .frontmatter()
            .as_map()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if let Value::Object(overrides) = &overlay {
            for (key, value) in overrides {
                frontmatter.insert(key.clone(), value.clone());
            }
        }
        let lookup: Map<String, Value> = frontmatter
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(lookup)
            // Demand-driven: no fixture references `ctx.*`, so this captures
            // date/time only and keeps the suite off git/repo/hardware probes.
            .with_context(context)
            .with_allow_ctx_override(true)
            .build()
            .unwrap();

        let engine_dir = TempDir::new().unwrap();
        let engine = EffectEngine::builder()
            .mutation_root(engine_dir.path())
            .auto_rehash(false)
            .build();

        Ok(Self {
            _dir: dir,
            graph,
            state,
            frontmatter,
            overlay,
            engine,
            _engine_dir: engine_dir,
            term: Terminal::default(),
            settings: GlobalSettings::default(),
            messaging: RuntimeMessagingSettings {
                user: None,
                repo: None,
            },
            source_path: PathBuf::from(source),
            file_resolution_context: crate::test_support::context_for(source),
        })
    }

    /// Render against `term` instead of the detected one.
    ///
    /// `Terminal::default()` reads `NO_COLOR` / `COLORTERM` / terminfo from the
    /// host process, so any assertion about *styling* would otherwise be decided
    /// by the ambient environment the gate happens to run in.
    fn with_terminal(mut self, term: Terminal) -> Self {
        self.term = term;
        self
    }

    /// Let lifecycle file effects write the fixture's own documents, so a
    /// `set_frontmatter` can target the sequence document itself.
    fn mutating_its_directory(mut self) -> Self {
        self.engine = EffectEngine::builder()
            .mutation_root(self._dir.path())
            .auto_rehash(false)
            .build();
        self
    }

    fn task(&self) -> &PreflightTask {
        self.graph.steps[0]
            .task
            .as_ref()
            .expect("fixture's step declares an executable")
    }

    /// The task declared by step `index`.
    fn task_at(&self, index: usize) -> &PreflightTask {
        self.graph.steps[index]
            .task
            .as_ref()
            .expect("fixture's step declares an executable")
    }

    /// Run the fixture's task with the given doubles.
    fn execute(&self, wiring: &Wiring<'_>) -> TaskOutcome {
        self.execute_step(0, wiring)
    }

    /// Run one specific step's task with the given doubles.
    fn execute_step(&self, index: usize, wiring: &Wiring<'_>) -> TaskOutcome {
        let frontmatter = darkmatter::markdown::compose::SharedFrontmatter::from(self.frontmatter.clone());
        let live = std::sync::Mutex::new(frontmatter.clone());
        let stack = StackExecutionContext { sender: None,
            seq: None,
            signal: LifecycleSignal::Start,
            scope: None,
            frontmatter: &frontmatter,
            live_frontmatter: Some(&live),
            runtime_state: wiring.runtime.map(Arc::as_ref),
            err: None,
            timing: None,
            current: None,
            group: None,
            loop_values: None,
            base_dir: None,
            ctx_base_dir: None,
            prepared_context: None,
            file_resolution_context: &self.file_resolution_context,
            effect_engine: &self.engine,
            shell_runner: wiring.lifecycle_shell,
            emitter: wiring.recorder,
            term: &self.term,
            source_path: &self.source_path,
            repo_root: None,
            messaging: &self.messaging,
            settings: &self.settings,
        };
        TaskExecution {
            task: self.task_at(index),
            graph: &self.graph,
            stack: &stack,
            state: &self.state,
            owning_inputs: None,
            runtime: wiring.runtime,
            user_setters: wiring.user_setters,
            overlay: Some(&self.overlay),
            shell: wiring.shell,
            prompt: wiring.prompt,
            interrupt: wiring.interrupt,
            stream: wiring.stream.as_ref(),
            // Group scheduling builds a member's live stream from `stream`; a
            // lone task under test has no enclosing scheduler to give it one.
            live: None,
            run_evidence: None,
            document: wiring.document,
        }
        .run()
    }
}

/// The injectable doubles for one execution.
struct Wiring<'a> {
    recorder: &'a Recorder,
    lifecycle_shell: &'a dyn ShellRunner,
    shell: &'a dyn TaskShellRunner,
    prompt: &'a dyn PromptTaskRunner,
    runtime: Option<&'a Arc<RuntimeState>>,
    user_setters: Option<&'a Value>,
    interrupt: Option<&'a AtomicBool>,
    /// Where group-task header/footer frames land. `None` is the `--silent`
    /// shape: nothing is rendered at all. Owned rather than borrowed because
    /// the executor shares the sink with per-member live streams.
    stream: Option<Arc<dyn TaskStreamSink>>,
    /// The document view the task runs in; `None` leaves approvals unchecked.
    document: Option<&'a crate::invocation_context::InvocationContext>,
}

impl<'a> Wiring<'a> {
    fn new(recorder: &'a Recorder, shell: &'a FakeTaskShell) -> Self {
        Self {
            recorder,
            lifecycle_shell: recorder,
            shell,
            prompt: &UnavailablePromptRunner,
            runtime: None,
            user_setters: None,
            interrupt: None,
            stream: None,
            document: None,
        }
    }

    /// Route this run's group-task frames into `sink`.
    fn with_stream(mut self, sink: Arc<dyn TaskStreamSink>) -> Self {
        self.stream = Some(sink);
        self
    }
}

/// Records every ordered observation a task makes on the outside world:
/// lifecycle emissions and lifecycle-stack shell commands.
#[derive(Default)]
struct Recorder {
    events: Mutex<Vec<String>>,
    /// Exit code every lifecycle-stack shell command reports.
    stack_shell_code: Mutex<i32>,
}

impl Recorder {
    fn events(&self) -> Vec<String> {
        self.events.lock().unwrap().clone()
    }
    fn push(&self, entry: String) {
        self.events.lock().unwrap().push(entry);
    }
    fn fail_stack_shell(&self) {
        *self.stack_shell_code.lock().unwrap() = 1;
    }
}

impl LifecycleEmitter for Recorder {
    fn emit_stderr(&self, _signal: LifecycleSignal, text: &str, _term: &Terminal) {
        self.push(format!("stderr:{text}"));
    }
    fn emit_message(
        &self,
        text: &str,
        _source_path: &Path,
        _repo_root: Option<&Path>,
        _messaging: &RuntimeMessagingSettings,
    ) {
        self.push(format!("message:{text}"));
    }
    fn emit_speech(&self, text: &str, _config: biscuit_speaks::TtsConfig) {
        self.push(format!("speech:{text}"));
    }
    fn emit_effect(&self, name: &str) {
        self.push(format!("effect:{name}"));
    }
    fn emit_notification(&self, title: &str) {
        self.push(format!("notify:{title}"));
    }
    fn emit_info(&self, text: &str, _term: &Terminal) {
        self.push(format!("info:{text}"));
    }
    fn emit_warn(&self, text: &str, _term: &Terminal) {
        self.push(format!("warn:{text}"));
    }
    fn emit_success(&self, text: &str, _term: &Terminal) {
        self.push(format!("success:{text}"));
    }
    fn emit_stdout(&self, text: &str, _term: &Terminal) {
        self.push(format!("stdout:{text}"));
    }
}

impl ShellRunner for Recorder {
    fn run(&self, command: &str) -> Result<i32, ShellRunError> {
        self.push(format!("stack-shell:{command}"));
        Ok(*self.stack_shell_code.lock().unwrap())
    }

    fn run_structured(
        &self,
        chain: &darkmatter::markdown::compose::shell_expansion::template::FilledChain,
    ) -> Result<i32, ShellRunError> {
        let argv: Vec<String> = chain
            .segments
            .iter()
            .map(|segment| format!("{} {:?}", segment.program, segment.args))
            .collect();
        self.push(format!("stack-structured:{}", argv.join(" ; ")));
        Ok(*self.stack_shell_code.lock().unwrap())
    }
}

/// A one-shot ordering between two of a parallel group's commands: the waiter
/// blocks until the opener has arrived.
///
/// The wait is bounded so a regression that never opens the gate fails
/// [`FakeTaskShell::gate_released`] instead of hanging the run.
struct CommandGate {
    opener: String,
    waiter: String,
    open: Mutex<bool>,
    released: Mutex<bool>,
    passed: std::sync::Condvar,
}

impl CommandGate {
    /// How long the waiter blocks. Generous enough that a loaded gate never
    /// trips it.
    const TIMEOUT: Duration = Duration::from_secs(10);

    fn new(opener: &str, waiter: &str) -> Self {
        Self {
            opener: opener.to_string(),
            waiter: waiter.to_string(),
            open: Mutex::new(false),
            released: Mutex::new(false),
            passed: std::sync::Condvar::new(),
        }
    }

    /// Open the gate, wait on it, or pass straight through.
    fn arrive(&self, command: &str) {
        if command == self.opener {
            *self.open.lock().unwrap() = true;
            self.passed.notify_all();
        } else if command == self.waiter {
            let open = self.open.lock().unwrap();
            let (open, wait) = self
                .passed
                .wait_timeout_while(open, Self::TIMEOUT, |open| !*open)
                .unwrap();
            *self.released.lock().unwrap() = *open && !wait.timed_out();
        }
    }

    fn released(&self) -> bool {
        *self.released.lock().unwrap()
    }
}

/// A [`TaskShellRunner`] that records the exact bytes and timeout it received
/// and replays a programmed result per invocation.
#[derive(Default)]
struct FakeTaskShell {
    seen: Mutex<Vec<(String, Duration)>>,
    results: Mutex<Vec<ShellCommandOutput>>,
    spawn_failure: Mutex<bool>,
    wait_failure: Mutex<bool>,
    isolation_failure: Mutex<bool>,
    /// How long a given command blocks before reporting, so a test can decide
    /// completion order independently of declaration order.
    delays: Mutex<HashMap<String, Duration>>,
    /// A hard ordering between two concurrent commands, when a test needs one
    /// member to be *provably* past a point before another proceeds.
    gate: Option<CommandGate>,
    /// Per-command stdout. A shared FIFO of results is order-dependent, which a
    /// concurrent group has no ordering guarantee for.
    by_command: Mutex<HashMap<String, String>>,
    /// Commands whose exit code is non-zero.
    failing: Mutex<HashSet<String>>,
    /// `(currently in flight, high-water mark)`. A parallel test asserts the
    /// high-water mark against `max_parallel`.
    in_flight: Mutex<(usize, usize)>,
}

impl FakeTaskShell {
    fn with_stdout(lines: &[&str]) -> Self {
        let shell = Self::default();
        *shell.results.lock().unwrap() = lines
            .iter()
            .map(|line| ShellCommandOutput {
                stdout: format!("{line}\n"),
                exit_code: 0,
                timed_out: false,
                interrupted: false,
                runaway: None,
            })
            .collect();
        shell
    }
    fn with_results(results: Vec<ShellCommandOutput>) -> Self {
        let shell = Self::default();
        *shell.results.lock().unwrap() = results;
        shell
    }
    /// Give `command` its own stdout, so a concurrent run's ordering cannot
    /// decide which result a task receives.
    fn stdout_for(self, command: &str, stdout: &str) -> Self {
        self.by_command
            .lock()
            .unwrap()
            .insert(command.to_string(), stdout.to_string());
        self
    }
    /// Make `command` exit non-zero.
    fn failing(self, command: &str) -> Self {
        self.failing.lock().unwrap().insert(command.to_string());
        self
    }
    /// The most commands that were ever running at the same time.
    fn peak_in_flight(&self) -> usize {
        self.in_flight.lock().unwrap().1
    }
    /// Make `command` block for `millis` before it reports.
    fn delay(self, command: &str, millis: u64) -> Self {
        self.delays
            .lock()
            .unwrap()
            .insert(command.to_string(), Duration::from_millis(millis));
        self
    }
    /// Hold `waiter` until `opener` has started, so the two commands' *stages*
    /// are ordered and not merely their durations.
    ///
    /// `delay` can only make one command likely to finish first; a test whose
    /// subject is "the write happened before the read" needs the guarantee, and
    /// gets it here rather than from a sleep long enough to look safe.
    fn gated(mut self, opener: &str, waiter: &str) -> Self {
        self.gate = Some(CommandGate::new(opener, waiter));
        self
    }
    /// Whether the gate's waiter was released by the opener rather than by the
    /// timeout. A timed-out gate ordered nothing.
    fn gate_released(&self) -> bool {
        self.gate.as_ref().is_some_and(CommandGate::released)
    }
    fn failing_to_spawn() -> Self {
        let shell = Self::default();
        *shell.spawn_failure.lock().unwrap() = true;
        shell
    }
    fn failing_wait() -> Self {
        let shell = Self::default();
        *shell.wait_failure.lock().unwrap() = true;
        shell
    }
    fn failing_isolation() -> Self {
        let shell = Self::default();
        *shell.isolation_failure.lock().unwrap() = true;
        shell
    }
    fn commands(&self) -> Vec<String> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(command, _)| command.clone())
            .collect()
    }
    fn timeouts(&self) -> Vec<Duration> {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .map(|(_, timeout)| *timeout)
            .collect()
    }
}

impl TaskShellRunner for FakeTaskShell {
    fn run_structured(
        &self,
        chain: &darkmatter::markdown::compose::shell_expansion::template::FilledChain,
        timeout: Duration,
        interrupt: Option<&AtomicBool>,
        live: Option<&Arc<TaskLiveOutput>>,
    ) -> Result<ShellCommandOutput, TaskShellError> {
        // The fake records a display label; production never renders argv as shell text.
        assert_eq!(chain.segments.len(), 1);
        let segment = &chain.segments[0];
        self.run(&std::iter::once(segment.program.as_str()).chain(segment.args.iter().map(String::as_str)).collect::<Vec<_>>().join(" "), timeout, interrupt, live)
    }

    fn run(
        &self,
        command: &str,
        timeout: Duration,
        interrupt: Option<&AtomicBool>,
        live: Option<&Arc<TaskLiveOutput>>,
    ) -> Result<ShellCommandOutput, TaskShellError> {
        // Streaming is the runner's job now, so the fake owes it too: a fake
        // that only returned bytes would leave every group-framing test
        // asserting against a body line the production path emits and this one
        // does not.
        let stream = |output: ShellCommandOutput| {
            if let Some(live) = live {
                live.append(&output.stdout);
                live.flush();
            }
            output
        };
        {
            let mut gauge = self.in_flight.lock().unwrap();
            gauge.0 += 1;
            gauge.1 = gauge.1.max(gauge.0);
        }
        if let Some(gate) = &self.gate {
            gate.arrive(command);
        }
        // Per-command delays let a parallel test invert completion order
        // without a real process: the *last*-declared task can finish first.
        if let Some(delay) = self.delays.lock().unwrap().get(command).copied() {
            std::thread::sleep(delay);
        }
        self.in_flight.lock().unwrap().0 -= 1;
        if interrupt.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::SeqCst)) {
            return Ok(stream(ShellCommandOutput {
                stdout: String::new(),
                exit_code: -1,
                timed_out: false,
                interrupted: true,
                runaway: None,
            }));
        }
        self.seen
            .lock()
            .unwrap()
            .push((command.to_string(), timeout));
        if let Some(stdout) = self.by_command.lock().unwrap().get(command).cloned() {
            let failing = self.failing.lock().unwrap().contains(command);
            return Ok(stream(ShellCommandOutput {
                stdout,
                exit_code: i32::from(failing),
                timed_out: false,
                interrupted: false,
                runaway: None,
            }));
        }
        if *self.spawn_failure.lock().unwrap() {
            return Err(TaskShellError::Io(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "no such file or directory",
            )));
        }
        if *self.wait_failure.lock().unwrap() {
            return Err(TaskShellError::Wait(std::io::Error::other(
                "waitpid interrupted",
            )));
        }
        if *self.isolation_failure.lock().unwrap() {
            return Err(TaskShellError::Isolation(std::io::Error::other(
                "job object unavailable",
            )));
        }
        let mut results = self.results.lock().unwrap();
        if results.is_empty() {
            return Ok(stream(ShellCommandOutput {
                stdout: String::new(),
                exit_code: 0,
                timed_out: false,
                interrupted: false,
                runaway: None,
            }));
        }
        Ok(stream(results.remove(0)))
    }
}

/// A [`PromptTaskRunner`] that records requests and replays one outcome.
struct FakePrompt {
    requests: Mutex<Vec<PromptTaskRequest>>,
    outcome: PromptRunOutcome,
}

impl FakePrompt {
    fn succeeding(stdout: &str) -> Self {
        Self::with(PromptRunOutcome {
            stdout: stdout.to_string(),
            exit_code: 0,
            interrupted: false,
            withheld: false,
            failed_exit_cause: Default::default(),
        })
    }
    fn with(outcome: PromptRunOutcome) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            outcome,
        }
    }
    fn last(&self) -> PromptTaskRequest {
        self.requests.lock().unwrap().last().cloned().unwrap()
    }
}

impl PromptTaskRunner for FakePrompt {
    fn run(&self, request: &PromptTaskRequest) -> Result<PromptRunOutcome, CompositionError> {
        self.requests.lock().unwrap().push(request.clone());
        Ok(self.outcome.clone())
    }
}

fn failure_message(outcome: &TaskOutcome) -> String {
    outcome
        .error
        .as_ref()
        .map(|d| d.message().to_string())
        .unwrap_or_else(|| format!("expected a failure, got {:?}", outcome.status))
}

// -- stage orchestration ----------------------------------------------------

mod stages {
    use super::*;

    #[test]
    fn setup_runs_before_the_primary_and_teardown_runs_after_it() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "setup": [{ "shell": "setup-command" }],
                "teardown": [{ "shell": "teardown-command" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["primary out"]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(
            recorder.events(),
            vec![
                "stack-shell:setup-command".to_string(),
                "stack-shell:teardown-command".to_string(),
            ],
        );
        assert_eq!(shell.commands(), vec!["primary-command".to_string()]);
        assert_eq!(outcome.stdout, "primary out");
    }

    #[test]
    fn a_failed_setup_skips_the_primary_but_still_runs_teardown() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "setup": [{ "shell": "setup-command" }],
                "teardown": [{ "shell": "teardown-command" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        recorder.fail_stack_shell();
        let shell = FakeTaskShell::with_stdout(&["primary out"]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert_eq!(outcome.error.as_ref().unwrap().stage, TaskStage::Setup);
        assert!(
            shell.commands().is_empty(),
            "the primary action must not run after a failed setup",
        );
        assert!(
            recorder
                .events()
                .contains(&"stack-shell:teardown-command".to_string()),
            "teardown is owed once setup has started: {:?}",
            recorder.events(),
        );
    }

    #[test]
    fn teardown_reads_the_primary_error_through_err() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "teardown": [{ "message": "cleanup after: {{ err.message }}" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: String::new(),
            exit_code: 3,
            timed_out: false,
            interrupted: false,
            runaway: None,
        }]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        let emitted = recorder.events();
        assert_eq!(emitted.len(), 1, "{emitted:?}");
        assert!(
            emitted[0].replace('\\', "").contains("The shell command `primary-command` ran and exited with status 3."),
            "teardown must see the primary error in `err`: {emitted:?}",
        );
    }

    #[test]
    fn a_failed_teardown_converts_a_successful_task_to_failure() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "teardown": [{ "shell": "teardown-command" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        recorder.fail_stack_shell();
        let shell = FakeTaskShell::with_stdout(&["primary out"]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert_eq!(outcome.error.as_ref().unwrap().stage, TaskStage::Teardown);
        assert!(outcome.secondary_errors.is_empty());
        assert!(
            !outcome.output_committed && runtime.output_count() == 0,
            "no later work may observe an output from a task teardown failed",
        );
    }

    #[test]
    fn a_primary_failure_stays_primary_and_a_teardown_failure_is_secondary() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "teardown": [{ "shell": "teardown-command" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        recorder.fail_stack_shell();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: String::new(),
            exit_code: 7,
            timed_out: false,
            interrupted: false,
            runaway: None,
        }]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.error.as_ref().unwrap().stage, TaskStage::Primary);
        assert!(
            failure_message(&outcome).contains("exited with code 7"),
            "{}",
            failure_message(&outcome),
        );
        assert_eq!(outcome.secondary_errors.len(), 1);
        assert_eq!(outcome.secondary_errors[0].stage, TaskStage::Teardown);
    }

    #[test]
    fn no_error_keeps_its_dispatch_only_suppression_in_a_task_stack() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "teardown": [{ "shell": { "command": "teardown-command", "no_error": true } }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        recorder.fail_stack_shell();
        let shell = FakeTaskShell::with_stdout(&["primary out"]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
    }

    #[test]
    fn an_unparsable_stack_fails_before_setup_starts_so_teardown_never_runs() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "setup": [{ "when": "not a || valid ==", "then": [{ "message": "hi" }] }],
                "teardown": [{ "shell": "teardown-command" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["primary out"]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            recorder.events().is_empty() && shell.commands().is_empty(),
            "nothing may run when the task's stacks do not parse: {:?}",
            recorder.events(),
        );
    }

    #[test]
    fn a_stack_that_is_neither_a_list_nor_a_dictionary_is_rejected() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": "primary-command", "setup": 3 }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("must be a list of actions, a dictionary of verbs, or one call"),
            "{}",
            failure_message(&outcome),
        );
    }
}

// -- shell tasks ------------------------------------------------------------

mod shell_tasks {
    use super::*;

    #[test]
    fn commands_run_in_declaration_order_and_their_stdout_concatenates() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": ["first", "second", "third"] }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["one", "two", "three"]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.commands(), vec!["first", "second", "third"]);
        assert_eq!(outcome.stdout, "one\ntwo\nthree");
        assert_eq!(
            runtime.last_output_text().as_deref(),
            Some("one\ntwo\nthree"),
            "the concatenation is what lands in `outputs`",
        );
    }

    /// Approved == executed: preflight resolved `{{ label }}` once, and the
    /// executor runs those bytes without re-resolving anything.
    #[test]
    fn the_preflight_approved_bytes_are_executed_verbatim() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": "echo {{ label }}" }),
        );
        let text = fs::read_to_string(&source).unwrap();
        fs::write(&source, format!("label: alpha\n{text}")).unwrap();
        let fixture = Fixture::build(dir, &source).unwrap();
        assert!(
            matches!(&fixture.task().action, PreflightAction::Shell { commands }
                if commands == &["echo alpha".to_string()]),
            "preflight resolves the command once: {:?}",
            fixture.task().action,
        );
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["alpha"]);

        fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(shell.commands(), vec!["echo alpha".to_string()]);
    }

    /// The inverse guard: whatever bytes preflight stored are the bytes that
    /// run, proving the executor holds no interpolation step at all.
    #[test]
    fn approved_bytes_are_never_re_interpolated() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": "echo literal-only" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["literal"]);

        let approved = match &fixture.task().action {
            PreflightAction::Shell { commands } => commands.clone(),
            other => panic!("expected a shell task, got {other:?}"),
        };
        fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(shell.commands(), approved);
    }

    #[test]
    fn the_default_per_command_budget_is_thirty_seconds() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "shell": "work" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["done"]);

        fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(shell.timeouts(), vec![Duration::from_secs(30)]);
        assert_eq!(DEFAULT_COMMAND_TIMEOUT, Duration::from_secs(30));
    }

    #[test]
    fn a_typed_duration_overrides_the_default_for_every_command() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": ["a", "b"], "timeout": "2 min" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["a", "b"]);

        fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(
            shell.timeouts(),
            vec![Duration::from_secs(120), Duration::from_secs(120)],
        );
    }

    #[test]
    fn a_zero_duration_timeout_is_rejected_rather_than_read_as_unbounded() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": "work", "timeout": "0s" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("greater than zero"),
            "{}",
            failure_message(&outcome),
        );
        assert!(shell.commands().is_empty());
    }

    #[test]
    fn a_bare_integer_timeout_is_rejected() {
        let dir = TempDir::new().unwrap();
        let source = dir.path().join("seq.yaml");
        fs::write(&source, "sequence: [{name: alpha, shell: work, timeout: 30}]\n").unwrap();
        let fixture = Fixture::build(dir, source.to_str().unwrap()).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("missing unit"),
            "{}",
            failure_message(&outcome),
        );
    }

    #[test]
    fn a_timed_out_command_fails_the_task_and_stops_the_rest() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": ["slow", "never"], "timeout": "5s" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: "partial\n".to_string(),
            exit_code: 143,
            timed_out: true,
            interrupted: false,
            runaway: None,
        }]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("timed out after 5s"),
            "{}",
            failure_message(&outcome),
        );
        assert_eq!(shell.commands(), vec!["slow".to_string()]);
    }

    /// Review 6 finding 5: the runaway diagnostic carries the trip counters,
    /// so a reader can tell a slightly oversized command from a flood without
    /// reproducing the run.
    #[test]
    fn a_runaway_command_reports_observed_count_against_the_limit() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": ["flood", "never"] }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: "partial\n".to_string(),
            exit_code: 137,
            timed_out: false,
            interrupted: false,
            runaway: Some(RunawayTrip {
                kind: RunawayTripKind::Lines,
                observed: 50_417,
                limit: 50_000,
            }),
        }]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome)
                .contains("produced runaway output (50417 lines, limit 50000)"),
            "{}",
            failure_message(&outcome),
        );
        assert_eq!(shell.commands(), vec!["flood".to_string()]);
    }

    #[test]
    fn a_nonzero_exit_stops_the_remaining_commands() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "shell": ["fails", "never"] }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: String::new(),
            exit_code: 2,
            timed_out: false,
            interrupted: false,
            runaway: None,
        }]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert_eq!(shell.commands(), vec!["fails".to_string()]);
    }

    #[test]
    fn a_command_that_cannot_be_spawned_is_a_typed_failure() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "shell": "work" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::failing_to_spawn();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("failed to run"),
            "{}",
            failure_message(&outcome),
        );
    }

    /// Review 7 finding 3: a wait failure is not a spawn failure. The command
    /// ran — its output may already be on screen — so the diagnostic must say
    /// so instead of the spawn arm's "failed to run".
    #[test]
    fn a_command_whose_wait_fails_is_reported_as_having_run() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "shell": "work" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::failing_wait();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("waiting for it failed"),
            "{}",
            failure_message(&outcome),
        );
        assert!(
            !failure_message(&outcome).contains("failed to run"),
            "a command that ran was reported as never having run: {}",
            failure_message(&outcome),
        );
    }

    /// Review 6 finding 2: an ownership-establishment failure is its own typed
    /// error, distinct from a spawn failure — fail-closed, never a silent
    /// degradation to direct-child cleanup.
    #[test]
    fn a_command_that_cannot_be_isolated_is_a_typed_failure() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "shell": "work" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::failing_isolation();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("could not be isolated"),
            "{}",
            failure_message(&outcome),
        );
    }

    /// The production runner, on the platform actually running the suite:
    /// `echo` exists on macOS, Linux, and Windows `cmd`.
    #[test]
    fn the_system_shell_captures_stdout_on_this_platform() {
        let output = SystemTaskShell::default()
            .run("echo task-shell-ok", Duration::from_secs(30), None, None)
            .unwrap();
        assert_eq!(output.exit_code, 0);
        assert!(!output.timed_out);
        assert_eq!(output.stdout.trim_end(), "task-shell-ok");
    }

    /// Windows `cmd /C` must receive nested quotes as shell syntax, not as an
    /// argv value escaped by `Command`.
    #[cfg(windows)]
    #[test]
    fn the_system_shell_preserves_nested_quotes() {
        let output = SystemTaskShell::default()
            .run(
                r#"cmd /D /C "echo nested-quote-ok""#,
                Duration::from_secs(30),
                None,
                None,
            )
            .unwrap();

        assert_eq!(output.exit_code, 0);
        assert_eq!(output.stdout.trim_end(), "nested-quote-ok");
    }

    /// Killing an overrunning child is the one shell behavior with no portable
    /// command to exercise it, so the sleep is gated rather than the assertion.
    #[cfg(unix)]
    #[test]
    fn the_system_shell_kills_a_command_that_overruns_its_budget() {
        let output = SystemTaskShell::default()
            .run("sleep 5", Duration::from_millis(150), None, None)
            .unwrap();
        assert!(output.timed_out, "the child must be killed, not awaited");
    }

    /// A very generous non-hang bound. The fixtures below outlive it several
    /// times over, so crossing it means the call never returned rather than
    /// that this host was slow — which it routinely is.
    const NON_HANG_BOUND: Duration = Duration::from_secs(45);

    /// The core regression for review 5 finding 1.
    ///
    /// `echo early; (sleep 300; echo late) &` leaves a *descendant* holding the
    /// inherited stdout write end. Killing only the direct shell leaves that
    /// pipe open, so the pre-fix runner reported a kill and then blocked in
    /// `reader.join()` for the descendant's full lifetime. Owning the process
    /// group means the descendant dies with it.
    #[cfg(unix)]
    #[test]
    fn the_system_shell_kills_a_backgrounded_descendant_holding_stdout() {
        let start = std::time::Instant::now();
        let output = SystemTaskShell::default()
            .run(
                "(sleep 300; echo late) & echo early; sleep 300",
                Duration::from_secs(2),
                None,
                None,
            )
            .unwrap();

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(output.timed_out, "the tree must be killed, not awaited");
        assert!(
            output.stdout.contains("early"),
            "output written before the kill survives it: {:?}",
            output.stdout,
        );
        assert!(
            !output.stdout.contains("late"),
            "the descendant must not outlive the deadline: {:?}",
            output.stdout,
        );
    }

    /// The same contract in `cmd` terms, using Windows' `ping.exe` as a
    /// non-interactive long-running fixture.
    #[cfg(windows)]
    #[test]
    fn the_system_shell_kills_a_backgrounded_descendant_holding_stdout() {
        let start = std::time::Instant::now();
        let output = SystemTaskShell::default()
            .run(
                r#"start "" /b cmd /D /C "%SYSTEMROOT%\System32\PING.EXE -n 301 127.0.0.1 >nul & echo late" & echo early & %SYSTEMROOT%\System32\PING.EXE -n 301 127.0.0.1 >nul"#,
                Duration::from_secs(2),
                None,
                None,
            )
            .unwrap();

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(output.timed_out, "the tree must be killed, not awaited");
        assert!(
            !output.stdout.contains("late"),
            "the descendant must not outlive the deadline: {:?}",
            output.stdout,
        );
    }

    /// A pipeline is two processes plus the shell: capture must come from the
    /// tail of the pipeline, not the shell's own (empty) stdout.
    #[cfg(unix)]
    #[test]
    fn the_system_shell_captures_a_pipeline() {
        let output = SystemTaskShell::default()
            .run("echo hello | tr a-z A-Z", Duration::from_secs(30), None, None)
            .unwrap();

        assert_eq!(output.exit_code, 0);
        assert_eq!(output.stdout.trim_end(), "HELLO");
        assert!(!output.timed_out);
        assert!(output.runaway.is_none());
        assert!(!output.interrupted);
    }

    /// The Windows counterpart uses the native command pipeline.
    #[cfg(windows)]
    #[test]
    fn the_system_shell_captures_a_pipeline() {
        let output = SystemTaskShell::default()
            .run("echo hello | findstr hello", Duration::from_secs(30), None, None)
            .unwrap();

        assert_eq!(output.exit_code, 0);
        assert_eq!(output.stdout.trim_end(), "hello");
        assert!(!output.timed_out);
        assert!(output.runaway.is_none());
        assert!(!output.interrupted);
    }

    /// The deadline holds against a *nested* shell, not just a direct child.
    #[cfg(unix)]
    #[test]
    fn the_system_shell_times_out_a_nested_tree() {
        let start = std::time::Instant::now();
        let output = SystemTaskShell::default()
            .run("sh -c 'sh -c \"sleep 300\"'", Duration::from_secs(2), None, None)
            .unwrap();

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(output.timed_out);
        assert!(output.runaway.is_none());
    }

    /// The Windows counterpart runs a nested `cmd` tree against the OS-owned
    /// `PING.EXE` fixture.
    #[cfg(windows)]
    #[test]
    fn the_system_shell_times_out_a_nested_tree() {
        let start = std::time::Instant::now();
        let output = SystemTaskShell::default()
            .run(
                r#"cmd /D /C "cmd /D /C %SYSTEMROOT%\System32\PING.EXE -n 301 127.0.0.1 >nul""#,
                Duration::from_secs(2),
                None,
                None,
            )
            .unwrap();

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(output.timed_out);
        assert!(output.runaway.is_none());
    }

    /// Ctrl+C reaching a *running* tree. The budget is far longer than the
    /// fixture's life, so `interrupted` cannot be a disguised timeout.
    #[cfg(unix)]
    #[test]
    fn the_system_shell_interrupts_a_running_tree() {
        // The interrupt has to reach a *running* tree, so the setter observes
        // the readiness it needs — the tree's first command has run — instead
        // of guessing a delay that is either too short to have spawned
        // anything or a margin the test always pays in full.
        let ready = marker_path("interrupt-ready");
        let watched = ready.clone();
        let flag = Arc::new(AtomicBool::new(false));
        let setter = Arc::clone(&flag);
        let readiness = std::thread::spawn(move || {
            let stop = Instant::now() + Duration::from_secs(30);
            while !watched.exists() && Instant::now() < stop {
                std::thread::sleep(Duration::from_millis(5));
            }
            let observed = watched.exists();
            setter.store(true, std::sync::atomic::Ordering::SeqCst);
            observed
        });

        let start = Instant::now();
        let output = SystemTaskShell::default()
            .run(
                &format!("touch \"{}\"; (sleep 300) & sleep 300", ready.display()),
                Duration::from_secs(300),
                Some(&flag),
                None,
            )
            .unwrap();
        assert!(
            readiness.join().expect("readiness watcher must not panic"),
            "the interrupt fired on a timeout rather than on a running tree, \
             so it discriminates nothing",
        );
        let _ = fs::remove_file(&ready);

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(output.interrupted, "the interrupt flag must end the tree");
        assert!(
            !output.timed_out,
            "the budget outlives the fixture, so this cannot be a timeout",
        );
    }

    /// A command that floods stdout is stopped by the volume cap rather than
    /// growing this process's memory without bound. The cap is injected tiny so
    /// the trip happens on the first chunk.
    #[cfg(unix)]
    #[test]
    fn the_system_shell_aborts_a_command_that_floods_stdout() {
        let shell = SystemTaskShell::with_volume_cap(crate::runaway::CaptureVolumeCap::new(
            true, 16, 1024,
        ));

        let start = std::time::Instant::now();
        let output = shell
            .run("yes claudine-runaway", Duration::from_secs(300), None, None)
            .unwrap();

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        let trip = output.runaway.expect("the volume cap must stop the command");
        // Any read large enough to breach the byte cap already carries far more
        // than 16 seventeen-byte lines, so when both limits are crossed the
        // documented tie-break reports the line limit.
        assert_eq!(trip.kind, RunawayTripKind::Lines);
        assert_eq!(trip.limit, 16);
        assert!(
            trip.observed > trip.limit,
            "the observed count is the tripped counter, saw {trip:?}",
        );
        assert!(
            !output.timed_out,
            "the budget outlives the fixture, so this cannot be a timeout",
        );
        // One 8 KiB read past a 1 KiB cap is the expected shape; the bound is
        // loose because the assertion under test is "bounded", not "exact".
        assert!(
            output.stdout.len() < 512 * 1024,
            "capture must stay bounded, saw {} bytes",
            output.stdout.len(),
        );
    }

    /// Review 6 finding 5: a trip must say *which* limit fired and by how
    /// much. With the line cap effectively off, only the byte cap can stop
    /// the flood, and the trip carries byte counts.
    #[cfg(unix)]
    #[test]
    fn a_byte_limit_trip_carries_the_byte_counters() {
        let shell = SystemTaskShell::with_volume_cap(crate::runaway::CaptureVolumeCap::new(
            true,
            u64::MAX,
            1024,
        ));

        let output = shell
            .run("yes claudine-runaway", Duration::from_secs(300), None, None)
            .unwrap();

        let trip = output.runaway.expect("the byte cap must stop the command");
        assert_eq!(trip.kind, RunawayTripKind::Bytes);
        assert_eq!(trip.limit, 1024);
        assert!(
            trip.observed > trip.limit,
            "the observed count is the tripped counter, saw {trip:?}",
        );
    }

    /// The line-limit twin: with the byte cap effectively off, the trip
    /// carries line counts.
    #[cfg(unix)]
    #[test]
    fn a_line_limit_trip_carries_the_line_counters() {
        let shell = SystemTaskShell::with_volume_cap(crate::runaway::CaptureVolumeCap::new(
            true,
            16,
            u64::MAX,
        ));

        let output = shell
            .run("yes claudine-runaway", Duration::from_secs(300), None, None)
            .unwrap();

        let trip = output.runaway.expect("the line cap must stop the command");
        assert_eq!(trip.kind, RunawayTripKind::Lines);
        assert_eq!(trip.limit, 16);
        assert!(
            trip.observed > trip.limit,
            "the observed count is the tripped counter, saw {trip:?}",
        );
    }

    /// Review 6 finding 2, success-path policy: a command that *succeeds* but
    /// backgrounded work has that work reaped at completion, on every
    /// platform, rather than surviving into later tasks.
    #[cfg(unix)]
    #[test]
    fn a_successful_command_reaps_its_backgrounded_descendant() {
        let marker = marker_path("success-reap");
        let descendant = BackgroundedDescendant::new("success-reap");
        let output = SystemTaskShell::default()
            .run(
                &format!(
                    "{} echo done",
                    descendant.background(&BackgroundedDescendant::survivor_action(&format!(
                        "echo late > \"{}\"",
                        marker.display()
                    ))),
                ),
                Duration::from_secs(30),
                None,
                None,
            )
            .unwrap();

        assert_eq!(output.exit_code, 0);
        assert!(!output.timed_out);
        assert_eq!(output.stdout.trim_end(), "done");
        descendant.assert_reaped();
        assert!(
            !marker.exists(),
            "the reaped descendant still wrote its marker"
        );
    }

    /// The `cmd` twin. Compile-checked under `just check-windows`; not
    /// executed on a Windows host.
    #[cfg(windows)]
    #[test]
    fn a_successful_command_reaps_its_backgrounded_descendant() {
        let marker = marker_path("success-reap");
        let output = SystemTaskShell::default()
            .run(
                &format!(
                    "start /b cmd /c \"timeout /t 1 >nul & echo late > {}\" & echo done",
                    marker.display(),
                ),
                Duration::from_secs(30),
                None,
                None,
            )
            .unwrap();

        assert_eq!(output.exit_code, 0);
        assert!(!output.timed_out);
        // The Unix twin observes the descendant's pid instead. `cmd` has no
        // portable way to publish a backgrounded process's own pid, so this
        // arm keeps the wait: 1 s is the descendant's write time and the
        // remaining 600 ms is the margin a loaded runner needs to reach it.
        std::thread::sleep(Duration::from_millis(1600));
        assert!(
            !marker.exists(),
            "the backgrounded descendant outlived its completed command"
        );
    }

    /// Review 6 finding 2: an early wait error must still reap the whole tree
    /// — through the shared epilogue's tree teardown, not a leaked survivor.
    /// The `echo` feeds the injection seam, which arms only once a stdout byte
    /// has been captured — so the descendant is backgrounded *before* it, or
    /// the teardown races the fixture into existence and the reap assertion
    /// fails on a descendant that never started.
    #[cfg(unix)]
    #[test]
    fn an_early_wait_error_still_reaps_the_whole_tree() {
        let marker = marker_path("wait-error-reap");
        let descendant = BackgroundedDescendant::new("wait-error-reap");
        let start = Instant::now();
        let result = SystemTaskShell::failing_wait().run(
            &format!(
                "{} echo started; sleep 300",
                descendant.background(&BackgroundedDescendant::survivor_action(&format!(
                    "echo late > \"{}\"",
                    marker.display()
                ))),
            ),
            Duration::from_secs(300),
            None,
            None,
        );

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(
            matches!(result, Err(TaskShellError::Wait(_))),
            "the injected wait failure must surface as the wait error it models: {result:?}"
        );
        descendant.assert_reaped();
        assert!(!marker.exists(), "a wait error left the tree running");
    }

    /// Review 6 finding 2: failed ownership setup is a typed, fail-closed
    /// error on every platform, never a degradation to direct-child cleanup.
    #[test]
    fn a_failed_ownership_setup_is_a_typed_isolation_error() {
        let start = std::time::Instant::now();
        let result = SystemTaskShell::failing_isolation().run(
            "echo hi",
            Duration::from_secs(30),
            None,
            None,
        );

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(
            matches!(result, Err(TaskShellError::Isolation(_))),
            "ownership failure must be typed, not silently degraded: {result:?}"
        );
    }

    /// The fail-closed path leaves no work running behind the command it
    /// refused.
    ///
    /// Unlike its siblings this one cannot watch a descendant's pid, and the
    /// reason is the contract itself: the injected failure fires on the
    /// statement after `spawn`, so the kill normally reaches the shell before
    /// it has executed its first command and there is no descendant to
    /// observe. (Converting it to [`BackgroundedDescendant`] fails on exactly
    /// that — "the descendant never published its pid".) So the wait stays,
    /// and with it the honest limit of what this test proves: on Unix the
    /// direct child is not suspended, so "no descendant ran" is what usually
    /// happens rather than what is guaranteed, and the marker is here to catch
    /// the case where one did.
    ///
    /// Budget: the fixture writes at 1 s, so the 600 ms remainder is the
    /// margin a loaded runner has to reach that write before the assertion.
    #[cfg(unix)]
    #[test]
    fn a_failed_ownership_setup_kills_the_spawned_command() {
        let marker = marker_path("isolation-reap");
        let start = Instant::now();
        let result = SystemTaskShell::failing_isolation().run(
            &format!("(sleep 1; echo late > '{}') & sleep 300", marker.display()),
            Duration::from_secs(300),
            None,
            None,
        );

        assert!(start.elapsed() < NON_HANG_BOUND, "the call must not hang");
        assert!(matches!(result, Err(TaskShellError::Isolation(_))));
        std::thread::sleep(Duration::from_millis(1600));
        assert!(!marker.exists(), "a refused command left work running");
    }
}

// -- live shell streaming ---------------------------------------------------

/// Review 5 finding 2: a shell task's output must be *live*, on the right
/// channel, in arrival order, and never torn by a concurrent sibling.
///
/// These drive [`SystemTaskShell`] with real processes rather than
/// [`FakeTaskShell`], because every claim here is about when bytes leave a pipe
/// — which a fake decides by construction and therefore cannot falsify.
mod shell_streaming {
    #[cfg(unix)]
    use std::time::Instant;

    use super::*;
    #[cfg(unix)]
    use crate::render::TaskStreamOutcome;
    use crate::render::{TaskBar, TaskStream};

    /// One frame group, with its Unix reception timestamp when available.
    #[derive(Debug, Clone)]
    struct Recorded {
        channel: Channel,
        lines: Vec<String>,
        #[cfg(unix)]
        at: Duration,
    }

    /// A [`TaskStreamSink`] that records writes and timestamps them on Unix.
    ///
    /// The timestamp is the whole point: "streamed" and "buffered until the
    /// command returned" produce identical *content*, and differ only in when
    /// the sink saw it.
    struct TimedSink {
        #[cfg(unix)]
        origin: Instant,
        writes: Mutex<Vec<Recorded>>,
    }

    impl TimedSink {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                #[cfg(unix)]
                origin: Instant::now(),
                writes: Mutex::new(Vec::new()),
            })
        }

        fn record(&self, channel: Channel, frames: &[String]) {
            self.writes.lock().unwrap().push(Recorded {
                channel,
                lines: frames.iter().map(|line| strip_ansi(line)).collect(),
                #[cfg(unix)]
                at: self.origin.elapsed(),
            });
        }

        fn writes(&self) -> Vec<Recorded> {
            self.writes.lock().unwrap().clone()
        }

        /// Every recorded line on one channel, in arrival order, gutter removed.
        ///
        /// The gutter has to go for the tearing assertion to be exact: what is
        /// under test is that a frame's *payload* is one whole line, and the
        /// bar in front of it is decoration this comparison must not see.
        fn payloads(&self, channel: Channel) -> Vec<String> {
            self.writes()
                .into_iter()
                .filter(|write| write.channel == channel)
                .flat_map(|write| write.lines)
                .map(|line| {
                    line.split_once('│')
                        .map_or(line.clone(), |(_, rest)| rest.to_string())
                        .trim()
                        .to_string()
                })
                .filter(|line| !line.is_empty())
                .collect()
        }

        /// When the sink first saw `needle` on `channel`.
        #[cfg(unix)]
        fn first_seen(&self, channel: Channel, needle: &str) -> Option<Duration> {
            self.writes()
                .into_iter()
                .find(|write| {
                    write.channel == channel && write.lines.iter().any(|l| l.contains(needle))
                })
                .map(|write| write.at)
        }
    }

    impl TaskStreamSink for TimedSink {
        fn write_frames(&self, frames: &[String]) {
            self.record(Channel::Status, frames);
        }

        fn write_data_frames(&self, frames: &[String]) {
            self.record(Channel::Data, frames);
        }
    }

    /// A live stream for `label` bound to `sink`.
    fn live(label: &str, bar: TaskBar, sink: &Arc<TimedSink>) -> Arc<TaskLiveOutput> {
        Arc::new(TaskLiveOutput::new(
            TaskStream::new(label, bar, Terminal::default()),
            Arc::clone(sink) as Arc<dyn TaskStreamSink>,
        ))
    }

    /// A command emitting one stdout line and one stderr line.
    #[cfg(unix)]
    const TWO_CHANNEL_COMMAND: &str = "printf 'out-payload\\n'; printf 'err-payload\\n' >&2";

    /// The `cmd` twin used by the native Windows channel-contract tests.
    #[cfg(windows)]
    const TWO_CHANNEL_COMMAND: &str = "echo out-payload& echo err-payload 1>&2";

    /// The channel contract: stdout is data, stderr is status, and only stdout
    /// is captured.
    ///
    /// Before this, stderr was `Stdio::inherit()` — it reached the terminal
    /// with no bar, no label, and no coordination with a sibling's writes.
    #[test]
    fn stdout_streams_to_the_data_channel_and_stderr_to_the_status_channel() {
        let sink = TimedSink::new();
        let stream = live("task", TaskBar::for_index(0), &sink);

        let output = SystemTaskShell::default()
            .run(
                TWO_CHANNEL_COMMAND,
                Duration::from_secs(30),
                None,
                Some(&stream),
            )
            .unwrap();

        assert_eq!(output.exit_code, 0);
        let data = sink.payloads(Channel::Data);
        let status = sink.payloads(Channel::Status);
        assert!(
            data.iter().any(|line| line.contains("out-payload")),
            "stdout never reached the data channel: {data:?}"
        );
        assert!(
            status.iter().any(|line| line.contains("err-payload")),
            "stderr never reached the status channel: {status:?}"
        );
        assert!(
            data.iter().all(|line| !line.contains("err-payload")),
            "stderr leaked onto the data channel, so `2>/dev/null` and `| jq` \
             now disagree about what the task produced: {data:?}"
        );

        // The capture boundary is unchanged: stderr is displayed, never
        // captured, so it cannot reach `outputs`.
        assert_eq!(output.stdout.trim_end(), "out-payload");
        assert!(
            !output.stdout.contains("err-payload"),
            "stderr entered the captured payload: {:?}",
            output.stdout
        );
    }

    /// Frames must arrive *while* the command runs, not in one batch after it
    /// returns.
    ///
    /// The sleep between the two lines is the discriminator. A buffered runner
    /// records both stamps at the end, a hair apart; a streaming one records
    /// them a sleep apart.
    #[cfg(unix)]
    #[test]
    fn a_long_running_command_streams_its_first_line_before_it_finishes() {
        let sink = TimedSink::new();
        let stream = live("task", TaskBar::for_index(0), &sink);

        let started = Instant::now();
        let output = SystemTaskShell::default()
            .run(
                "printf 'first-line\\n'; sleep 2; printf 'second-line\\n'",
                Duration::from_secs(30),
                None,
                Some(&stream),
            )
            .unwrap();
        let ran_for = started.elapsed();

        assert_eq!(output.exit_code, 0);
        assert!(
            ran_for >= Duration::from_secs(2),
            "the fixture did not actually sleep, so it discriminates nothing"
        );
        let first = sink
            .first_seen(Channel::Data, "first-line")
            .expect("the first line reached the data channel");
        let second = sink
            .first_seen(Channel::Data, "second-line")
            .expect("the second line reached the data channel");
        // A full second of the fixture's two-second sleep, so a loaded host
        // cannot turn a streaming run into a failure.
        assert!(
            second.saturating_sub(first) >= Duration::from_secs(1),
            "both lines reached the sink together, so the command was silent \
             until it exited: first at {first:?}, second at {second:?}"
        );
    }

    /// Review 6 finding 2: a descendant that inherited stdout cannot emit
    /// frames after the command completes. The completion reap kills it — and
    /// closes the pipe — before its write time, so "late" never arrives: not
    /// on the stream, not in the captured payload, and nothing at all arrives
    /// after `run` returns.
    #[cfg(unix)]
    #[test]
    fn no_frames_arrive_after_a_command_completes() {
        let sink = TimedSink::new();
        let stream = live("task", TaskBar::for_index(0), &sink);
        let descendant = BackgroundedDescendant::new("no-frames-after-completion");

        let output = SystemTaskShell::default()
            .run(
                &format!(
                    "{} printf 'now\\n'",
                    descendant.background(&BackgroundedDescendant::survivor_action("printf late")),
                ),
                Duration::from_secs(30),
                None,
                Some(&stream),
            )
            .unwrap();
        let frames_at_return = sink.writes().len();

        assert_eq!(output.exit_code, 0);
        assert_eq!(output.stdout.trim_end(), "now");
        // The descendant is what could still emit; once it is gone, its end of
        // the inherited pipe is closed and no further frame is possible.
        descendant.assert_reaped();
        let data = sink.payloads(Channel::Data);
        assert!(
            data.iter().any(|line| line.contains("now")),
            "the command's own line was streamed: {data:?}"
        );
        assert!(
            data.iter().all(|line| !line.contains("late")),
            "a reaped descendant still reached the stream: {data:?}"
        );
        assert_eq!(
            sink.writes().len(),
            frames_at_return,
            "frames arrived after the command completed"
        );
    }

    /// Review 7 finding 3: a wait failure must flow through the same reader
    /// settlement and flush as every other exit. Bytes already in the pipe
    /// when the wait fails are on the stream *before* `run` returns; the
    /// scheduler then closes the stream, and nothing — not the buffered
    /// tail, not a reaped descendant's late write — arrives after that
    /// failure footer.
    ///
    /// The injection seam arms on the first captured stdout byte, so
    /// `buffered` is deterministically in flight when the wait error fires;
    /// the backgrounded `late` writer models the descendant a bypassed
    /// epilogue would have left draining behind the footer. It is backgrounded
    /// *before* `buffered` for that reason: the seam arms on that byte, so a
    /// descendant staged after it races the teardown into existence.
    #[cfg(unix)]
    #[test]
    fn a_wait_error_settles_readers_before_returning_and_nothing_follows_the_footer() {
        let sink = TimedSink::new();
        let stream = live("task", TaskBar::for_index(0), &sink);
        stream.open();

        let descendant = BackgroundedDescendant::new("wait-error-footer");
        let started = Instant::now();
        let result = SystemTaskShell::failing_wait().run(
            &format!(
                "{} printf 'buffered\\n'; sleep 300",
                descendant.background(&BackgroundedDescendant::survivor_action("printf late")),
            ),
            Duration::from_secs(300),
            None,
            Some(&stream),
        );
        let run_returned = started.elapsed();

        assert!(
            run_returned < Duration::from_secs(45),
            "the call must not hang"
        );
        assert!(
            matches!(result, Err(TaskShellError::Wait(_))),
            "a wait failure must surface as the typed wait error: {result:?}"
        );
        let data_at_return = sink.payloads(Channel::Data);
        assert!(
            data_at_return.iter().any(|line| line.contains("buffered")),
            "output buffered at the wait failure was not flushed before `run` \
             returned: {data_at_return:?}"
        );
        let frames_at_return = sink.writes().len();

        // What the group scheduler does immediately after `member.run()`
        // returns: close the stream with a failure footer.
        stream.close(TaskStreamOutcome::Failed, run_returned);
        let frames_at_footer = sink.writes().len();
        assert!(
            frames_at_footer > frames_at_return,
            "the close must have written a footer for the assertion to bound"
        );

        // The only thing that could still append behind the footer is the
        // descendant holding the inherited write end; once it is gone the
        // reader has seen EOF and the frame count is final.
        descendant.assert_reaped();
        assert_eq!(
            sink.writes().len(),
            frames_at_footer,
            "frames arrived after the failure footer"
        );
        let data = sink.payloads(Channel::Data);
        assert!(
            data.iter().all(|line| !line.contains("late")),
            "a descendant survived the wait error and reached the stream: {data:?}"
        );
    }

    /// Two concurrent tasks interleave by line *arrival*, not by completion.
    ///
    /// The staggered sleeps make arrival order deterministic and different from
    /// completion order: `beta` produces its first line after `alpha`'s but
    /// finishes at the same time. A completion-ordered stream would emit
    /// `alpha-1 alpha-2 beta-1 beta-2`; an arrival-ordered one alternates.
    #[cfg(unix)]
    #[test]
    fn two_concurrent_tasks_interleave_in_line_arrival_order() {
        let sink = TimedSink::new();
        let alpha = live("alpha", TaskBar::for_index(0), &sink);
        let beta = live("beta", TaskBar::for_index(1), &sink);

        std::thread::scope(|scope| {
            for (stream, command) in [
                (
                    &alpha,
                    "printf 'alpha-1\\n'; sleep 1.2; printf 'alpha-2\\n'",
                ),
                (
                    &beta,
                    "sleep 0.6; printf 'beta-1\\n'; sleep 1.2; printf 'beta-2\\n'",
                ),
            ] {
                scope.spawn(move || {
                    SystemTaskShell::default()
                        .run(command, Duration::from_secs(30), None, Some(stream))
                        .unwrap();
                });
            }
        });

        let data = sink.payloads(Channel::Data);
        let markers: Vec<&str> = data
            .iter()
            .filter_map(|line| {
                ["alpha-1", "alpha-2", "beta-1", "beta-2"]
                    .into_iter()
                    .find(|marker| line.contains(marker))
            })
            .collect();
        assert_eq!(
            markers,
            vec!["alpha-1", "beta-1", "alpha-2", "beta-2"],
            "concurrent output is not in line arrival order: {data:?}"
        );
    }

    /// Under concurrent load every frame is a whole line — never a splice of
    /// two tasks' lines, never half of one.
    ///
    /// The synchronized sink is what guarantees this; the volume of lines is
    /// what would expose its absence. A frame carrying two markers, or a
    /// truncated marker, is a torn write.
    #[cfg(unix)]
    #[test]
    fn concurrent_tasks_never_tear_a_line_at_the_sink() {
        const LINES: usize = 300;

        let sink = TimedSink::new();
        let alpha = live("alpha", TaskBar::for_index(0), &sink);
        let beta = live("beta", TaskBar::for_index(1), &sink);

        std::thread::scope(|scope| {
            for (stream, prefix) in [(&alpha, "alpha"), (&beta, "beta")] {
                scope.spawn(move || {
                    SystemTaskShell::default()
                        .run(
                            &format!("for i in $(seq 1 {LINES}); do echo {prefix}-line-$i; done"),
                            Duration::from_secs(60),
                            None,
                            Some(stream),
                        )
                        .unwrap();
                });
            }
        });

        let expected: std::collections::HashSet<String> = ["alpha", "beta"]
            .into_iter()
            .flat_map(|prefix| (1..=LINES).map(move |i| format!("{prefix}-line-{i}")))
            .collect();
        let data = sink.payloads(Channel::Data);
        assert_eq!(
            data.len(),
            expected.len(),
            "every emitted line must reach the sink exactly once"
        );
        for line in &data {
            assert!(
                expected.contains(line),
                "a frame carried something other than one whole line — either a \
                 splice of two tasks or a fragment of one: {line:?}"
            );
        }
    }

    /// A command whose last line carries no newline still reaches the sink,
    /// per command rather than at task close.
    #[cfg(unix)]
    #[test]
    fn a_trailing_fragment_is_flushed_when_the_command_ends() {
        let sink = TimedSink::new();
        let stream = live("task", TaskBar::for_index(0), &sink);

        SystemTaskShell::default()
            .run(
                "printf 'no-trailing-newline'",
                Duration::from_secs(30),
                None,
                Some(&stream),
            )
            .unwrap();

        let data = sink.payloads(Channel::Data);
        assert!(
            data.iter().any(|line| line.contains("no-trailing-newline")),
            "a final line without its newline was held forever: {data:?}"
        );
    }

    /// Streaming must not change what the command reports as captured.
    #[cfg(unix)]
    #[test]
    fn multibyte_output_survives_the_chunked_reader_intact() {
        let sink = TimedSink::new();
        let stream = live("task", TaskBar::for_index(0), &sink);

        // Long enough to cross the 8 KiB read boundary many times over, so a
        // decoder that split a code point would show it.
        let output = SystemTaskShell::default()
            .run(
                "for i in $(seq 1 2000); do printf '日本語のタスク — ✅ 完了\\n'; done",
                Duration::from_secs(60),
                None,
                Some(&stream),
            )
            .unwrap();

        assert_eq!(output.stdout.lines().count(), 2000);
        assert!(
            !output.stdout.contains('\u{FFFD}'),
            "the capture buffer split a code point"
        );
        let data = sink.payloads(Channel::Data);
        assert_eq!(data.len(), 2000, "every line must reach the sink once");
        assert!(
            data.iter().all(|line| line.contains("日本語のタスク")),
            "the streamed text lost characters to a chunk boundary"
        );
    }
}

// -- side-effect tasks ------------------------------------------------------

mod side_effect_tasks {
    use super::*;

    #[test]
    fn a_side_effect_task_captures_its_textual_return() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "side_effect": { "ensure_dir": ["made-here"] } }),
        );
        // A relative target is created beside the authoring document, so the
        // boundary must contain the fixture directory.
        let fixture = Fixture::build(dir, &source).unwrap().mutating_its_directory();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert!(
            outcome.stdout.ends_with("made-here"),
            "the effect's returned path is the task's output: {:?}",
            outcome.stdout,
        );
        assert_eq!(runtime.output_count(), 1);
    }

    /// `set` returns one prior-value mapping, using null for a first write, so
    /// the task contributes exactly one serialized object entry.
    #[test]
    fn a_mapping_set_appends_its_prior_value_object() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "side_effect": { "set": {"ready": "{{ true }}"} } }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(outcome.stdout, "{\"ready\":null}");
        assert_eq!(runtime.last_output_text().as_deref(), Some("{\"ready\":null}"));
        assert_eq!(
            runtime.snapshot().mutations.get("ready"),
            Some(&Value::Bool(true)),
            "whole-value typing survives the action grammar",
        );
    }

    #[test]
    fn a_mapping_set_retains_authored_order_in_text_and_outputs() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("seq.yaml");
        fs::write(
            &path,
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    side_effect:\n",
                "      set:\n",
                "        z_last_lexically: true\n",
                "        a_first_lexically: false\n",
            ),
        )
        .unwrap();
        let source = path.display().to_string();
        let resolved = load_sequence_fixture(&source).unwrap();
        assert_eq!(
            resolved
                .markdown
                .frontmatter()
                .mapping_key_order("/sequence/0/side_effect/set"),
            Some(["z_last_lexically".to_string(), "a_first_lexically".to_string()].as_slice()),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(
            outcome.stdout,
            "{\"z_last_lexically\":null,\"a_first_lexically\":null}",
        );
        assert_eq!(
            runtime.outputs_value().to_string(),
            "[\"{\\\"z_last_lexically\\\":null,\\\"a_first_lexically\\\":null}\"]",
        );
    }

    #[test]
    fn a_failed_nested_mapping_set_projects_one_path_and_commits_nothing() {
        use biscuit_terminal::errors::BlockError;
        use biscuit_terminal::utils::escape_codes::strip_escape_codes;

        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "side_effect": { "set": {
                    "stable": "changed",
                    "metadata": {"files": ["{{unknown_root()}}"]}
                } },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
        let info = &outcome.error.as_ref().expect("task failure is reported").info;
        let expected = "tasks[0].side_effect.set.metadata.files[0]";
        assert_eq!(info.property.as_deref(), Some(expected));
        assert_eq!(info.variant, "set");

        let snapshot = info.snapshot.as_ref().expect("set failures are typed");
        assert_eq!(snapshot.code, "composition.lifecycle_invalid");
        assert_eq!(snapshot.detail["property"], json!(expected));
        let portable_source = biscuit_file::to_forward_slash_string(Path::new(&source));
        assert!(snapshot.message.contains(&portable_source), "{}", snapshot.message);
        let err_value = info.to_value();
        assert_eq!(err_value["detail"]["property"], snapshot.detail["property"], "{err_value:#}");
        assert_eq!(err_value["code"], json!("expression/unknown"));
        assert_eq!(err_value["detail"]["reason"], "unknown_function");
        assert_eq!(err_value["detail"]["name"], "unknown_root");

        let restored = crate::diagnostics::RestoredDiagnostic::new((**snapshot).clone());
        let rendered = strip_escape_codes(restored.report_block_error_optimistic(Some(200)));
        assert!(rendered.contains(expected), "{rendered}");
        assert!(rendered.contains(&portable_source), "{rendered}");
    }

    #[test]
    fn the_mutation_delta_reports_the_keys_the_task_wrote() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "side_effect": { "set": { "stage": "primary" } },
                "setup": [{ "set": { "stage": "setup" } }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(outcome.mutations.len(), 1, "{:?}", outcome.mutations);
        assert_eq!(outcome.mutations[0].key, "stage");
        assert_eq!(outcome.mutations[0].value, json!("primary"));
        assert_eq!(
            outcome.mutations[0].prior,
            Value::Null,
            "the delta is measured against the layer as it stood before the task",
        );
        assert_eq!(
            outcome.stdout, "{\"stage\":\"setup\"}",
            "the primary `set` returns the prior mapping from the setup stage",
        );
    }

    #[test]
    fn a_non_side_effect_action_is_rejected() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "side_effect": { "message": "not work" } }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("is a communication action"),
            "{}",
            failure_message(&outcome),
        );
        assert!(
            recorder.events().is_empty(),
            "a rejected side effect must not emit: {:?}",
            recorder.events(),
        );
    }

    /// A `side_effect:` task keeps its one-verb mapping: an action written
    /// as a call there is refused before anything is emitted.
    #[test]
    fn lifecycle_call_form_side_effect_call_is_refused() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "side_effect": "info('not work')" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(failure_message(&outcome).contains("one-verb dictionary"), "{}", failure_message(&outcome));
        assert!(recorder.events().is_empty(), "a refused side effect must not emit: {:?}", recorder.events());
    }

    #[test]
    fn an_edit_side_effect_is_refused_without_opening_or_creating_anything() {
        let dir = TempDir::new().unwrap();
        let target = dir.path().join("notes.md");
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "side_effect": { "edit": { "file": target.to_string_lossy(), "gui": true } } }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("`edit` opens an editor and is not a task side effect"),
            "{}",
            failure_message(&outcome),
        );
        assert!(!target.exists(), "a refused `edit` creates nothing");
        assert!(recorder.events().is_empty(), "{:?}", recorder.events());
    }

    #[test]
    fn a_side_effect_targeting_a_reserved_key_fails_the_task() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "side_effect": { "set": {"seq": "hijacked"} } }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("reserved"),
            "{}",
            failure_message(&outcome),
        );
        assert_eq!(runtime.output_count(), 0);
    }
}

// -- authored set order -----------------------------------------------------

/// Every task source the shared lifecycle grammar accepts must reach its
/// `set:` mapping's authored key order, not the canonical order a
/// `serde_json::Map` would impose.
///
/// Each case authors `z_last_lexically` before `a_first_lexically`, so a
/// lexical-order implementation produces the exact reverse of the asserted
/// output and cannot pass.
mod authored_set_order {
    use super::*;

    /// The serialized prior-value object authored order produces.
    const EXPECTED_OUTPUT: &str = "{\"z_last_lexically\":null,\"a_first_lexically\":null}";

    /// Write a document verbatim.
    ///
    /// The file-scope `write_source`/`write_yaml` helpers serialize through
    /// `serde_json`, whose maps are already in the canonical order these tests
    /// have to distinguish themselves from.
    fn write_authored(dir: &Path, name: &str, text: &str) -> String {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path.display().to_string()
    }

    /// Run the fixture's single step and return the accumulated outputs.
    fn outputs_of(fixture: &Fixture) -> Value {
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        runtime.outputs_value()
    }

    #[test]
    fn an_inline_group_member_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    group:\n",
                "      name: bundle\n",
                "      tasks:\n",
                "        - side_effect:\n",
                "            set:\n",
                "              z_last_lexically: true\n",
                "              a_first_lexically: false\n",
            ),
        );
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([{"fixture-leg-0": EXPECTED_OUTPUT}]));
    }

    #[test]
    fn an_external_group_member_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "group.yaml",
            concat!(
                "kind: group\n",
                "name: bundle\n",
                "tasks:\n",
                "  - side_effect:\n",
                "      set:\n",
                "        z_last_lexically: true\n",
                "        a_first_lexically: false\n",
            ),
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "group": "group.yaml" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([{"fixture-leg-0": EXPECTED_OUTPUT}]));
    }

    #[test]
    fn a_catalog_group_member_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "catalog.yaml",
            concat!(
                "kind: group-catalog\n",
                "groups:\n",
                // The selected group is the *second* entry, so a pointer left
                // at the file root reads the wrong subtree and finds no order.
                "  - name: decoy\n",
                "    tasks:\n",
                "      - shell: \"true\"\n",
                "  - name: bundle\n",
                "    tasks:\n",
                "      - side_effect:\n",
                "          set:\n",
                "            z_last_lexically: true\n",
                "            a_first_lexically: false\n",
            ),
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "group": "bundle@catalog.yaml" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([{"fixture-leg-0": EXPECTED_OUTPUT}]));
    }

    #[test]
    fn an_externalized_task_document_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "task.yaml",
            concat!(
                "kind: task\n",
                "side_effect:\n",
                "  set:\n",
                "    z_last_lexically: true\n",
                "    a_first_lexically: false\n",
            ),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "task": "task.yaml" }));
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([EXPECTED_OUTPUT]));
    }

    #[test]
    fn a_json_task_document_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "task.json",
            concat!(
                "{\"kind\": \"task\", \"side_effect\": {\"set\": {",
                "\"z_last_lexically\": true, \"a_first_lexically\": false",
                "}}}\n",
            ),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "task": "task.json" }));
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([EXPECTED_OUTPUT]));
    }

    #[test]
    fn a_json5_task_document_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "task.json5",
            concat!(
                "{\n",
                "  kind: 'task',\n",
                "  side_effect: {set: {\n",
                "    z_last_lexically: true,\n",
                "    a_first_lexically: false,\n",
                "  }},\n",
                "}\n",
            ),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "task": "task.json5" }));
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([EXPECTED_OUTPUT]));
    }

    #[test]
    fn a_json_group_member_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "group.json",
            concat!(
                "{\"kind\": \"group\", \"name\": \"bundle\", \"tasks\": [",
                "{\"side_effect\": {\"set\": {",
                "\"z_last_lexically\": true, \"a_first_lexically\": false",
                "}}}]}\n",
            ),
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "group": "group.json" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([{"fixture-leg-0": EXPECTED_OUTPUT}]));
    }

    #[test]
    fn a_referenced_formal_sequence_retains_authored_order() {
        let dir = TempDir::new().unwrap();
        write_authored(
            dir.path(),
            "steps.yaml",
            concat!(
                "sequence:\n",
                "  - name: alpha\n",
                "    side_effect:\n",
                "      set:\n",
                "        z_last_lexically: true\n",
                "        a_first_lexically: false\n",
            ),
        );
        // The invoking document declares no `set:` of its own, so the order can
        // only have come from the referenced document.
        let source = write_source(
            dir.path(),
            "seq.md",
            &[("sequence", json!("steps.yaml"))],
            "Document body.\n",
        );
        let fixture = Fixture::build(dir, &source).unwrap();

        assert_eq!(outputs_of(&fixture), json!([EXPECTED_OUTPUT]));
    }

    /// Order is not only a serialization concern: the executor commits a `set:`
    /// in its mapping's order and returns at the first failure, so the key the
    /// diagnostic names *is* the first authored one.
    #[test]
    fn a_task_setup_stack_diagnoses_the_first_authored_failure() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    shell: \"true\"\n",
                "    setup:\n",
                "      - set:\n",
                "          z_last_lexically: \"{{ z_unknown_root() }}\"\n",
                "          a_first_lexically: \"{{ a_unknown_root() }}\"\n",
            ),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        let info = &outcome.error.as_ref().expect("setup failure is reported").info;
        let property = info.property.as_deref().expect("a set failure names its key");
        assert!(
            property.ends_with(".z_last_lexically"),
            "the first authored assignment must be the diagnosed one, got `{property}`",
        );
        assert!(
            !property.contains("a_first_lexically"),
            "lexical order would have diagnosed the second authored assignment: `{property}`",
        );
        assert_eq!(info.variant, "set");
        // Atomic: a failed mapping commits nothing and the primary never ran.
        assert!(runtime.snapshot().mutations.is_empty());
        assert!(shell.commands().is_empty());
    }
}

// -- task stack diagnostics -------------------------------------------------

/// A task's `setup:`/`teardown:` stack is parsed and run under a *synthetic*
/// lifecycle signal, so left alone its diagnostics name `start.stack[n]` — a
/// location no author can find. Every case here proves the stack is rooted at
/// the authored task property instead, in the document that authored it.
mod task_stack_diagnostics {
    use super::*;

    /// A one-`set` stack item whose `- ` sits at column `indent`, so it nests
    /// under whichever stack key the calling fixture authored.
    ///
    /// Its innermost element cannot resolve, so the failure carries the
    /// object-key plus array-index suffix R5 requires.
    fn failing_set(indent: usize) -> String {
        let pad = " ".repeat(indent);
        [
            "- set:",
            "    stable: changed",
            "    metadata:",
            "      files:",
            "        - \"{{unknown_root()}}\"",
        ]
        .iter()
        .map(|line| format!("{pad}{line}\n"))
        .collect()
    }

    fn write_authored(dir: &Path, name: &str, text: &str) -> String {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        path.display().to_string()
    }

    /// Run the fixture's single step with runtime state wired and a TTY
    /// terminal, so excerpt capture is exercised rather than skipped.
    fn run(fixture: &mut Fixture) -> (TaskOutcome, Arc<RuntimeState>, Vec<String>) {
        fixture.term.is_tty = true;
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        (outcome, runtime, shell.commands())
    }

    /// Assert the one effective diagnostic every projection selects: the
    /// authored document, the exact property, terminal/`err.*`/machine parity,
    /// and the absence of any synthetic event spelling.
    fn assert_stack_failure(
        outcome: &TaskOutcome,
        expected_source: &Path,
        expected_property: &str,
        expected_code: &str,
        expected_excerpt: Option<&str>,
    ) {
        use biscuit_terminal::errors::BlockError;
        use biscuit_terminal::utils::escape_codes::strip_escape_codes;

        assert_eq!(outcome.status, TaskStatus::Failed);
        let info = &outcome.error.as_ref().expect("the stack failure is reported").info;
        let snapshot = info.snapshot.as_ref().expect("stack failures are typed");
        let err_value = info.to_value();
        let source = reported_source(expected_source, &snapshot.message);

        // `info.property` is the executor's own finding, so only a runtime
        // failure has one; a parse failure's path lives in the typed snapshot
        // alone, which is what every projection reads.
        if let Some(property) = info.property.as_deref() {
            assert_eq!(property, expected_property);
        }
        assert_eq!(snapshot.detail["property"], json!(expected_property));
        assert_eq!(err_value["detail"]["property"], snapshot.detail["property"], "{err_value:#}");
        assert_eq!(err_value["code"], expected_code);
        match expected_code {
            "expression/unknown" => {
                assert_eq!(err_value["detail"]["reason"], "unknown_function");
                assert_eq!(err_value["detail"]["name"], "unknown_root");
            }
            "lifecycle/invalid-type" => assert_eq!(err_value["detail"]["reason"], "set_not_mapping", "{err_value:#}"),
            "lifecycle/removed" => assert_eq!(err_value["detail"]["reason"], "set_positional_removed", "{err_value:#}"),
            _ => assert_eq!(err_value["detail"]["reason"], snapshot.message),
        }
        assert!(snapshot.message.contains(&source), "{}", snapshot.message);

        let restored = crate::diagnostics::RestoredDiagnostic::new((**snapshot).clone());
        let rendered = strip_escape_codes(restored.report_block_error_optimistic(Some(200)));
        assert!(rendered.contains(expected_property), "{rendered}");
        assert!(rendered.contains(&source), "{rendered}");
        for synthetic in ["start.stack", "finalize.stack"] {
            assert!(
                !rendered.contains(synthetic)
                    && !snapshot.message.contains(synthetic)
                    && !err_value.to_string().contains(synthetic),
                "the synthetic signal location leaked as `{synthetic}`: {rendered}",
            );
        }
        match expected_excerpt {
            Some(value) => {
                assert!(
                    snapshot.frontmatter_excerpt.is_some(),
                    "a locatable frontmatter value must carry an excerpt",
                );
                assert!(rendered.contains(value), "{rendered}");
            }
            None => assert!(snapshot.frontmatter_excerpt.is_none()),
        }
    }

    /// A stack whose `set:` is not a mapping at all is rejected before the task
    /// starts, so the rebased root has to survive the *parse* path too.
    #[test]
    fn a_malformed_setup_mapping_is_rejected_at_the_task_rooted_property() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    shell: \"true\"\n",
                "    setup:\n",
                "      - set: ready\n",
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, commands) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].setup[0].set",
            "lifecycle/invalid-type",
            None,
        );
        // A stack that will not parse fails the task before setup starts.
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
        assert!(commands.is_empty());
    }

    /// A removed positional `set: [key, value]` in a group member's
    /// `teardown:` is rejected at parse time — before the member's primary
    /// runs — at the member's nested stack root.
    #[test]
    fn a_removed_teardown_form_in_a_group_member_is_rejected_at_its_nested_root() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    group:\n",
                "      name: bundle\n",
                "      tasks:\n",
                "        - shell: \"true\"\n",
                "          teardown:\n",
                "            - set: [ready, \"yes\"]\n",
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, commands) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].group.tasks[0].teardown[0].set",
            "lifecycle/removed",
            None,
        );
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
        assert!(commands.is_empty(), "the member never started: {commands:?}");
    }

    /// An external `kind: task` document is its own root, so a malformed
    /// stack there is `setup[n]` in *that* file, not the invoking sequence.
    #[test]
    fn a_malformed_external_task_setup_names_the_owning_document() {
        let dir = TempDir::new().unwrap();
        let task_path = dir.path().join("task.yaml");
        write_authored(
            dir.path(),
            "task.yaml",
            concat!(
                "kind: task\n",
                "shell: \"true\"\n",
                "setup:\n",
                "  - set: ready\n",
            ),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "task": "task.yaml" }));
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, commands) = run(&mut fixture);

        // A YAML data document has no frontmatter block to excerpt.
        assert_stack_failure(&outcome, &task_path, "setup[0].set", "lifecycle/invalid-type", None);
        assert!(
            !failure_message(&outcome).contains("seq.yaml"),
            "the invoking sequence is not the authoring document: {}",
            failure_message(&outcome),
        );
        assert!(runtime.snapshot().mutations.is_empty());
        assert!(commands.is_empty());
    }

    #[test]
    fn a_setup_evaluation_failure_keeps_its_authored_document_and_property() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            &format!(
                concat!(
                    "kind: sequence\n",
                    "sequence:\n",
                    "  - name: alpha\n",
                    "    shell: \"true\"\n",
                    "    setup:\n",
                    "{}",
                ),
                failing_set(6),
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, commands) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].setup[0].set.metadata.files[0]",
            "expression/unknown",
            None,
        );
        assert_eq!(outcome.error.as_ref().unwrap().stage, TaskStage::Setup);
        // Atomic: neither half of the mapping commits, and the primary never ran.
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
        assert!(commands.is_empty());
    }

    #[test]
    fn a_teardown_evaluation_failure_keeps_its_authored_document_and_property() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            &format!(
                concat!(
                    "kind: sequence\n",
                    "sequence:\n",
                    "  - name: alpha\n",
                    "    shell: \"true\"\n",
                    "    teardown:\n",
                    "{}",
                ),
                failing_set(6),
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, commands) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].teardown[0].set.metadata.files[0]",
            "expression/unknown",
            None,
        );
        assert_eq!(outcome.error.as_ref().unwrap().stage, TaskStage::Teardown);
        // The primary ran and succeeded; the teardown mapping still commits
        // nothing, and the failed task contributes no output.
        assert_eq!(commands, vec!["true".to_string()]);
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
    }

    /// The owning document, not the invoking sequence: an external task file
    /// supplies both the source and the property root, so `setup` is already
    /// source-rooted there.
    #[test]
    fn an_external_task_setup_failure_names_the_owning_document() {
        let dir = TempDir::new().unwrap();
        let task_path = dir.path().join("task.yaml");
        write_authored(
            dir.path(),
            "task.yaml",
            &format!(
                concat!(
                    "kind: task\n",
                    "shell: \"true\"\n",
                    "setup:\n",
                    "{}",
                ),
                failing_set(2),
            ),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "task": "task.yaml" }));
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, commands) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            &task_path,
            "setup[0].set.metadata.files[0]",
            "expression/unknown",
            // An external task document is data, not Markdown, so there is no
            // frontmatter block to excerpt — the same outcome the file-backed
            // group cases record. Enrichment still has to run against *this*
            // document, which the source assertions above prove.
            None,
        );
        assert!(
            !failure_message(&outcome).contains("seq.yaml"),
            "the invoking sequence is not the authoring document: {}",
            failure_message(&outcome),
        );
        assert!(runtime.snapshot().mutations.is_empty());
        assert!(commands.is_empty());
    }

    /// A group member is reached through the group, so its stack root carries
    /// the whole nested path.
    #[test]
    fn an_inline_group_member_setup_failure_carries_the_nested_task_root() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            &format!(
                concat!(
                    "kind: sequence\n",
                    "sequence:\n",
                    "  - name: alpha\n",
                    "    group:\n",
                    "      name: bundle\n",
                    "      tasks:\n",
                    "        - shell: \"true\"\n",
                    "          setup:\n",
                    "{}",
                ),
                failing_set(12),
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, _) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].group.tasks[0].setup[0].set.metadata.files[0]",
            "expression/unknown",
            None,
        );
        assert!(runtime.snapshot().mutations.is_empty());
    }
    /// A primary `side_effect:` is one action, not a stack, so its parse
    /// failure hangs off the task's own `side_effect` property with no
    /// `action[0]` segment — the same root its evaluation failures use.
    #[test]
    fn a_malformed_primary_side_effect_mapping_is_rejected_at_the_task_rooted_property() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    side_effect:\n",
                "      set: ready\n",
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, _) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].side_effect.set",
            "lifecycle/invalid-type",
            None,
        );
        assert_eq!(outcome.error.as_ref().unwrap().stage, TaskStage::Primary);
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
    }

    #[test]
    fn a_removed_primary_side_effect_form_in_a_group_member_is_rejected_at_its_nested_root() {
        let dir = TempDir::new().unwrap();
        let source = write_authored(
            dir.path(),
            "seq.yaml",
            concat!(
                "kind: sequence\n",
                "sequence:\n",
                "  - name: alpha\n",
                "    group:\n",
                "      name: bundle\n",
                "      tasks:\n",
                "        - side_effect:\n",
                "            set: [ready, \"yes\"]\n",
            ),
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, _) = run(&mut fixture);

        assert_stack_failure(
            &outcome,
            Path::new(&source),
            "tasks[0].group.tasks[0].side_effect.set",
            "lifecycle/removed",
            None,
        );
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);
    }

    /// An external `kind: task` document is its own root, so the property is a
    /// bare `side_effect.set` in *that* file, and a YAML data document has no
    /// frontmatter block to excerpt.
    #[test]
    fn a_malformed_external_task_side_effect_names_the_owning_document() {
        let dir = TempDir::new().unwrap();
        let task_path = dir.path().join("task.yaml");
        write_authored(
            dir.path(),
            "task.yaml",
            concat!("kind: task\n", "side_effect:\n", "  set: ready\n"),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "task": "task.yaml" }));
        let mut fixture = Fixture::build(dir, &source).unwrap();

        let (outcome, runtime, _) = run(&mut fixture);

        assert_stack_failure(&outcome, &task_path, "side_effect.set", "lifecycle/invalid-type", None);
        assert!(
            !failure_message(&outcome).contains("seq.yaml"),
            "the invoking sequence is not the authoring document: {}",
            failure_message(&outcome),
        );
        assert!(runtime.snapshot().mutations.is_empty());
    }
}

// -- prompt tasks -----------------------------------------------------------

mod prompt_tasks {
    use super::*;

    fn prompt_fixture(with: Value) -> (TempDir, String) {
        let dir = TempDir::new().unwrap();
        write_source(
            dir.path(),
            "review.md",
            &[("title", json!("Review"))],
            "Review.\n",
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "topic": "parsing", "prompt": "review.md", "with": with }),
        );
        (dir, source)
    }

    #[test]
    fn with_is_evaluated_just_in_time_against_the_effective_state() {
        let (dir, source) = prompt_fixture(json!({
            "topic": "{{ seq.name }}",
            "position": "{{ seq.index }}",
            "literal": "unchanged",
        }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("final text");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let request = prompt.last();
        assert_eq!(request.with.get("topic"), Some(&json!("alpha")));
        assert_eq!(
            request.with.get("position"),
            Some(&json!(1)),
            "a whole-value span keeps its type instead of rendering to text",
        );
        assert_eq!(request.with.get("literal"), Some(&json!("unchanged")));
        assert_eq!(outcome.stdout, "final text");
    }

    /// An invocation setter outranks the task's `with:`, which outranks the
    /// calling scope's runtime write.
    #[test]
    fn setters_override_task_inputs_which_override_runtime_mutations() {
        let (dir, source) = prompt_fixture(json!({
            "only_with": "from-with",
            "shared": "from-with",
            "mutated": "from-with",
            "written": "from-with",
        }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("done");
        let runtime = Arc::new(RuntimeState::new());
        let engine = EffectEngine::builder().auto_rehash(false).build();
        runtime
            .set(&engine, "mutated", json!("from-mutation"), &Map::new())
            .unwrap();
        runtime
            .set(&engine, "written", json!("from-mutation"), &Map::new())
            .unwrap();
        let setters = json!({ "shared": "from-setters", "mutated": "from-setters" });
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;
        wiring.runtime = Some(&runtime);
        wiring.user_setters = Some(&setters);

        fixture.execute(&wiring);

        let request = prompt.last();
        let overrides = request.set_overrides.values();
        assert_eq!(overrides["only_with"], json!("from-with"));
        assert_eq!(
            overrides["shared"],
            json!("from-setters"),
            "a setter wins over an explicit input",
        );
        assert_eq!(
            overrides["mutated"],
            json!("from-setters"),
            "a setter wins over an explicit input and a runtime mutation",
        );
        assert_eq!(
            overrides["written"],
            json!("from-with"),
            "explicit inputs win over runtime mutations",
        );
        assert_eq!(
            request.set_overrides.sequence_value().unwrap()["name"],
            json!("alpha"),
            "the reserved overlay outranks everything",
        );
        assert_eq!(request.set_overrides.sequence_value().unwrap()["outputs"], json!([]));
        use darkmatter::markdown::compose::OverrideOrigin;
        assert_eq!(
            request.set_overrides.origin_of("only_with"),
            OverrideOrigin::Data,
            "an evaluated `with` value is data",
        );
        assert_eq!(request.set_overrides.origin_of("written"), OverrideOrigin::Data);
        assert_eq!(request.set_overrides.origin_of("shared"), OverrideOrigin::Authored, "a setter is authored input");
        assert_eq!(request.set_overrides.origin_of("mutated"), OverrideOrigin::Authored);
        assert!(!overrides.contains_key("seq"));
    }

    /// Reserved generated bindings stay protected: a `with` key naming a
    /// lexical root or a generated step field fails before the provider runs.
    #[test]
    fn a_with_key_targeting_a_reserved_key_is_rejected_before_the_provider_runs() {
        for key in ["seq", "loop.count", "index", "default-values.agent"] {
            let (dir, source) = prompt_fixture(json!({}));
            let mut fixture = Fixture::build(dir, &source).unwrap();
            fixture.graph.steps[0].task.as_mut().unwrap().with.insert(key.to_string(), json!("hijacked"));
            let recorder = Recorder::default();
            let shell = FakeTaskShell::default();
            let prompt = FakePrompt::succeeding("never");
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.prompt = &prompt;

            let outcome = fixture.execute(&wiring);

            assert_eq!(outcome.status, TaskStatus::Failed, "{key}");
            assert!(
                failure_message(&outcome).contains(&format!("`with.{key}` in")),
                "{key}: {}",
                failure_message(&outcome),
            );
            assert!(
                failure_message(&outcome).contains("targets a reserved key"),
                "{key}: {}",
                failure_message(&outcome),
            );
            assert!(prompt.requests.lock().unwrap().is_empty(), "{key}");
        }
    }

    /// `with: {}` equals no `with`: nothing is layered for the document.
    #[test]
    fn an_empty_with_equals_no_with() {
        let (dir, source) = prompt_fixture(json!({}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("done");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let request = prompt.last();
        assert!(request.with.is_empty());
        assert!(request.set_overrides.values().is_empty(), "{:?}", request.set_overrides.values());
    }

    /// A step's `params:` is ordinary step data now, read as `seq.params`, and
    /// is not an input to the task's document.
    #[test]
    fn a_step_params_value_is_step_data_read_as_seq_params() {
        let dir = TempDir::new().unwrap();
        write_source(dir.path(), "review.md", &[("title", json!("Review"))], "Review.\n");
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "prompt": "review.md",
                "params": { "topic": "from step data" },
                "with": { "seen": "{{ seq.params.topic }}" },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("done");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let request = prompt.last();
        assert_eq!(request.with.get("seen"), Some(&json!("from step data")));
        assert!(!request.with.contains_key("topic"), "step data is not a document input");
        assert!(!request.set_overrides.values().contains_key("params"));
        assert!(!request.set_overrides.values().contains_key("topic"));
    }

    /// The referenced document's own frontmatter decides the mode; the
    /// referencing step never states it.
    #[test]
    fn inline_compose_mode_comes_from_the_referenced_document() {
        for (name, frontmatter, expected) in [
            ("plain.md", vec![("title", json!("Plain"))], false),
            ("inline.md", vec![("prompt", json!("Write the body."))], true),
        ] {
            let dir = TempDir::new().unwrap();
            write_source(dir.path(), name, &frontmatter, "Body.\n");
            let source = one_step_source(dir.path(), json!({ "name": "alpha", "prompt": name }));
            let fixture = Fixture::build(dir, &source).unwrap();
            let recorder = Recorder::default();
            let shell = FakeTaskShell::default();
            let prompt = FakePrompt::succeeding("out");
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.prompt = &prompt;

            fixture.execute(&wiring);

            assert_eq!(
                prompt.last().inline_compose,
                expected,
                "{name} should compose with inline_compose={expected}",
            );
        }
    }

    #[test]
    fn a_nonzero_provider_exit_fails_the_task_and_names_the_code() {
        let (dir, source) = prompt_fixture(json!({}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::with(PromptRunOutcome {
            stdout: "partial".to_string(),
            exit_code: 4,
            interrupted: false,
            withheld: false,
            failed_exit_cause: Default::default(),
        });
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("exited with code 4"),
            "{}",
            failure_message(&outcome),
        );
        assert_eq!(runtime.output_count(), 0, "a failed task appends nothing");
    }

    #[test]
    fn an_interrupted_provider_reports_interruption_rather_than_failure() {
        let (dir, source) = prompt_fixture(json!({}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::with(PromptRunOutcome {
            stdout: "partial".to_string(),
            exit_code: 130,
            interrupted: true,
            withheld: false,
            failed_exit_cause: Default::default(),
        });
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Interrupted);
        assert!(outcome.error.is_none());
        assert_eq!(runtime.output_count(), 0);
    }

    /// The `interrupted` flag decides the status; the exit code does not get a
    /// vote. `130` is a Unix single-press accident, not the contract: the second
    /// press yields `137`, `CTRL_BREAK_EVENT` yields `0xC000013A`,
    /// `TerminateJobObject` yields `1`, and a provider that traps `SIGINT` and
    /// shuts down cleanly yields `0`. Each of those must still be recorded as an
    /// interruption rather than a failure (or, for `0`, rather than a success
    /// that commits output). The sibling test above pins `130` with the flag
    /// set, so it cannot tell the two signals apart — this one can.
    #[test]
    fn an_interrupted_provider_is_recorded_as_interrupted_whatever_its_exit_code() {
        for exit_code in [137, 1, 0xC000_013A_u32 as i32, 0] {
            let (dir, source) = prompt_fixture(json!({}));
            let fixture = Fixture::build(dir, &source).unwrap();
            let recorder = Recorder::default();
            let shell = FakeTaskShell::default();
            let prompt = FakePrompt::with(PromptRunOutcome {
                stdout: "partial".to_string(),
                exit_code,
                interrupted: true,
                withheld: false,
                failed_exit_cause: Default::default(),
            });
            let runtime = Arc::new(RuntimeState::new());
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.prompt = &prompt;
            wiring.runtime = Some(&runtime);

            let outcome = fixture.execute(&wiring);

            assert_eq!(
                outcome.status,
                TaskStatus::Interrupted,
                "exit {exit_code} with the interrupt flag set must be an interruption",
            );
            assert!(outcome.error.is_none(), "exit {exit_code}");
            assert_eq!(
                runtime.output_count(),
                0,
                "an interrupted task commits nothing, even on exit {exit_code}",
            );
        }
    }

    /// The mirror of the case above: this contract reads only the flag, so a
    /// bare `130` arriving with the flag clear is an ordinary failure here. The
    /// `130`-as-witness rule lives one layer up, in the CLI's
    /// `run_was_interrupted`, which folds it into the flag before this point —
    /// keeping the exit-code heuristic out of the library contract entirely.
    #[test]
    fn exit_130_without_the_interrupt_flag_is_an_ordinary_failure_here() {
        let (dir, source) = prompt_fixture(json!({}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::with(PromptRunOutcome {
            stdout: "partial".to_string(),
            exit_code: 130,
            interrupted: false,
            withheld: false,
            failed_exit_cause: Default::default(),
        });
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(
            failure_message(&outcome).contains("exited with code 130"),
            "{}",
            failure_message(&outcome),
        );
    }

    /// A reference authored inside a task file resolves from *that* file's
    /// directory, and the resolved path travels to the runner untouched.
    #[test]
    fn a_prompt_reference_resolves_from_its_authoring_directory() {
        let dir = TempDir::new().unwrap();
        let nested = dir.path().join("nested");
        fs::create_dir_all(&nested).unwrap();
        write_source(&nested, "review.md", &[("title", json!("Nested"))], "Deep.\n");
        write_source(
            dir.path(),
            "review.md",
            &[("title", json!("Root"))],
            "Shallow.\n",
        );
        write_yaml(
            &nested,
            "task.yaml",
            &json!({ "kind": "task", "prompt": "review.md" }),
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "task": "nested/task.yaml" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("out");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;

        fixture.execute(&wiring);

        let path = prompt.last().path;
        assert!(
            path.parent().unwrap().ends_with("nested"),
            "the task file's own directory anchors its reference, got {}",
            path.display(),
        );
    }
}

// -- outputs, interruption, and equivalence ---------------------------------

mod outcome_contract {
    use super::*;

    #[test]
    fn a_successful_task_with_no_output_still_appends_one_entry() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "shell": "quiet" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: String::new(),
            exit_code: 0,
            timed_out: false,
            interrupted: false,
            runaway: None,
        }]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert!(outcome.output_committed);
        assert_eq!(
            runtime.output_count(),
            1,
            "entries stay aligned with executed work",
        );
        assert_eq!(runtime.last_output_text().as_deref(), Some(""));
    }

    #[test]
    fn the_captured_entry_preserves_interior_whitespace() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "shell": "spaced" }));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput {
            stdout: "  leading and\n\ntrailing blank line\n\n".to_string(),
            exit_code: 0,
            timed_out: false,
            interrupted: false,
            runaway: None,
        }]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        fixture.execute(&wiring);

        assert_eq!(
            runtime.last_output_text().as_deref(),
            Some("  leading and\n\ntrailing blank line\n"),
            "exactly one transport newline is removed",
        );
    }

    #[test]
    fn an_interrupt_before_the_task_starts_runs_nothing_at_all() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "shell": "primary-command",
                "setup": [{ "shell": "setup-command" }],
                "teardown": [{ "shell": "teardown-command" }],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let interrupt = AtomicBool::new(true);
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.interrupt = Some(&interrupt);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Interrupted);
        assert!(
            recorder.events().is_empty() && shell.commands().is_empty(),
            "no teardown is owed for a task that never started: {:?}",
            recorder.events(),
        );
    }

    /// The same task, authored inline in a step and externalized to a
    /// `kind: task` file, must produce the same outcome.
    #[test]
    fn a_task_behaves_identically_inline_and_as_an_external_file() {
        let task_body = json!({
            "shell": ["first", "second"],
            "timeout": "45s",
            "teardown": [{ "message": "cleaned" }],
        });

        let inline_dir = TempDir::new().unwrap();
        let mut inline_step = task_body.as_object().unwrap().clone();
        inline_step.insert("name".to_string(), json!("alpha"));
        let inline_source = one_step_source(inline_dir.path(), Value::Object(inline_step));

        let external_dir = TempDir::new().unwrap();
        let mut external = task_body.as_object().unwrap().clone();
        external.insert("kind".to_string(), json!("task"));
        write_yaml(external_dir.path(), "task.yaml", &Value::Object(external));
        let external_source = one_step_source(
            external_dir.path(),
            json!({ "name": "alpha", "task": "task.yaml" }),
        );

        let mut results = Vec::new();
        for (dir, source) in [(inline_dir, inline_source), (external_dir, external_source)] {
            let fixture = Fixture::build(dir, &source).unwrap();
            let recorder = Recorder::default();
            let shell = FakeTaskShell::with_stdout(&["one", "two"]);
            let runtime = Arc::new(RuntimeState::new());
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.runtime = Some(&runtime);

            let outcome = fixture.execute(&wiring);
            results.push((
                outcome.status,
                outcome.stdout,
                shell.commands(),
                shell.timeouts(),
                recorder.events(),
                runtime.outputs_value(),
            ));
        }

        assert_eq!(results[0], results[1], "an externalized task is the same task");
        assert_eq!(results[0].0, TaskStatus::Succeeded);
        assert_eq!(results[0].3, vec![Duration::from_secs(45); 2]);
    }

    /// A referencing leg supplies its own name, but cannot patch the external
    /// task's executable options.
    #[test]
    fn a_referencing_site_override_on_an_external_task_is_rejected() {
        let dir = TempDir::new().unwrap();
        write_yaml(
            dir.path(),
            "task.yaml",
            &json!({ "kind": "task", "shell": "work", "name": "authored-name" }),
        );
        write_yaml(
            dir.path(),
            "group.yaml",
            &json!({
                "kind": "group",
                "name": "bundle",
                "tasks": [{ "task": "task.yaml", "name": "patched-name", "timeout": "10s" }],
            }),
        );
        let source = one_step_source(dir.path(), json!({ "name": "alpha", "group": "group.yaml" }));

        let error = Fixture::build(dir, &source)
            .err()
            .expect("a referencing-site patch must be rejected");
        assert!(
            matches!(&error, CompositionError::SequenceTaskOptionInvalid { option, executable: Some(field), .. }
                if option == "timeout" && field.key() == "task"),
            "got: {error}",
        );
    }

    /// A task-value evaluation failure — `with`, group `variables`, or
    /// `timeout` — reaches a library caller with the original Darkmatter error
    /// on the outcome, not only its rendered text.
    #[test]
    fn a_task_value_failure_keeps_the_typed_darkmatter_cause() {
        use darkmatter::markdown::MarkdownError;
        use darkmatter::markdown::compose::expression::ExpressionError;

        fn chain_finds<'a, T: std::error::Error + 'static>(
            error: &'a (dyn std::error::Error + 'static),
        ) -> Option<&'a T> {
            let mut current = Some(error);
            while let Some(error) = current {
                if let Some(found) = error.downcast_ref::<T>() {
                    return Some(found);
                }
                current = error.source();
            }
            None
        }

        let bad = "{{ no_such_fn() }}";
        for (field, step) in [
            (
                "with.x",
                json!({ "name": "alpha", "prompt": "target.md", "with": { "x": bad } }),
            ),
            (
                "variables.label",
                json!({ "name": "alpha", "group": {
                    "name": "bundle",
                    "variables": { "label": bad },
                    "tasks": [{ "name": "member", "shell": "one" }],
                } }),
            ),
            ("timeout", json!({ "name": "alpha", "shell": "one", "timeout": bad })),
        ] {
            let dir = TempDir::new().unwrap();
            fs::write(dir.path().join("target.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
            let source = one_step_source(dir.path(), step);
            let fixture = Fixture::build(dir, &source).unwrap();
            let recorder = Recorder::default();
            let shell = FakeTaskShell::with_stdout(&["one out"]);
            let prompt = FakePrompt::succeeding("done");
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.prompt = &prompt;

            let outcome = fixture.execute(&wiring);

            assert_eq!(outcome.status, TaskStatus::Failed, "{field}");
            let info = &outcome.error.as_ref().expect("a failure diagnostic").info;
            assert!(info.msg.contains(field), "{field}: {}", info.msg);
            if field == "with.x" {
                // A task `with` fails as every `with` does, at the task's
                // location (the runtime's root-step path, as `when` uses).
                assert_eq!(info.variant, "LifecycleWithEvaluationFailed", "{field}");
                assert!(info.msg.contains("`tasks[0].with.x`"), "{field}: {}", info.msg);
                assert!(info.msg.contains("the task running `target.md`"), "{field}: {}", info.msg);
            }
            let cause = info.cause.as_ref().unwrap_or_else(|| panic!("{field}: the typed cause was dropped"));
            assert!(
                matches!(cause.expression_error(), Some(ExpressionError::UnknownFunction { .. })),
                "{field}: {cause:?}"
            );
            // Darkmatter boxes `Interpolation`'s cause, so the chain yields
            // `Box<ExpressionError>` rather than a downcastable
            // `ExpressionError`; the typed variant is read from the
            // `MarkdownError` the chain does carry.
            let Some(MarkdownError::Interpolation { cause: expression, .. }) =
                chain_finds::<MarkdownError>(cause)
            else {
                panic!("{field}: the cause's source chain carries no Darkmatter interpolation error");
            };
            assert!(
                matches!(expression.as_ref(), ExpressionError::UnknownFunction { .. }),
                "{field}: {expression:?}"
            );
            assert!(shell.commands().is_empty(), "{field}: nothing ran past the failed value");
            assert!(prompt.requests.lock().unwrap().is_empty(), "{field}: no prompt launched");
        }
    }
}

// -- group definitions ------------------------------------------------------

mod group_definitions {
    use super::*;

    fn assert_group_set_failure(
        outcome: &TaskOutcome,
        runtime: &RuntimeState,
        expected_source: &Path,
        expected_property: &str,
        expected_excerpt: Option<&str>,
    ) {
        use biscuit_terminal::errors::BlockError;
        use biscuit_terminal::utils::escape_codes::strip_escape_codes;

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(runtime.snapshot().mutations.is_empty());
        assert_eq!(runtime.output_count(), 0);

        let info = &outcome.error.as_ref().expect("group failure is reported").info;
        let snapshot = info.snapshot.as_ref().expect("set failures are typed");
        let err_value = info.to_value();
        let source = reported_source(expected_source, &snapshot.message);

        assert_eq!(info.property.as_deref(), Some(expected_property));
        assert_eq!(snapshot.detail["property"], json!(expected_property));
        assert_eq!(err_value["detail"]["property"], snapshot.detail["property"], "{err_value:#}");
        assert_eq!(err_value["code"], json!("expression/unknown"));
        assert_eq!(err_value["detail"]["reason"], "unknown_function");
        assert_eq!(err_value["detail"]["name"], "unknown_root");
        assert_eq!(err_value["location"]["file"], source);
        assert!(
            serde_json::to_value(&**snapshot)
                .unwrap()
                .get("frontmatter_excerpt")
                .is_none(),
            "source excerpts stay out of the machine projection",
        );
        assert!(snapshot.message.contains(&source), "{}", snapshot.message);

        let restored = crate::diagnostics::RestoredDiagnostic::new((**snapshot).clone());
        let rendered = strip_escape_codes(restored.report_block_error_optimistic(Some(200)));
        assert!(rendered.contains(expected_property), "{rendered}");
        assert!(rendered.contains(&source), "{rendered}");
        match expected_excerpt {
            Some(value) => {
                assert!(snapshot.frontmatter_excerpt.is_some());
                assert!(rendered.contains(value), "{rendered}");
            }
            None => assert!(snapshot.frontmatter_excerpt.is_none()),
        }
    }

    /// The two-task bundle every definition site defines.
    fn bundle_tasks() -> Value {
        json!([
            { "name": "first", "shell": "one" },
            { "name": "second", "shell": "two" },
        ])
    }

    /// Write the group's file-backed definition sites into `root` and return
    /// the sequence step that reaches the bundle through `site`.
    fn step_for_site(root: &Path, site: &str) -> Value {
        let tasks = bundle_tasks();
        write_yaml(
            root,
            "group.yaml",
            &json!({ "kind": "group", "name": "bundle", "max_parallel": 1, "tasks": tasks }),
        );
        write_yaml(
            root,
            "catalog.yaml",
            &json!({
                "kind": "group-catalog",
                "groups": [
                    { "name": "other", "tasks": [{ "shell": "unused" }] },
                    { "name": "bundle", "max_parallel": 1, "tasks": tasks },
                ],
            }),
        );
        match site {
            "inline" => json!({ "name": "alpha", "group": { "name": "bundle", "max_parallel": 1, "tasks": tasks } }),
            "file" => json!({ "name": "alpha", "group": "group.yaml" }),
            "catalog" => json!({ "name": "alpha", "group": "bundle@catalog.yaml" }),
            other => panic!("unknown definition site `{other}`"),
        }
    }

    /// Inline, `kind: group`, and `{name}@{catalog}` are three spellings of one
    /// bundle — they must be indistinguishable once executed.
    #[test]
    fn inline_file_and_catalog_groups_are_behaviorally_equivalent() {
        let mut observed = Vec::new();
        for site in ["inline", "file", "catalog"] {
            // Each site gets its own directory so a stale write cannot leak
            // between the three runs.
            let dir = TempDir::new().unwrap();
            let source = one_step_source(dir.path(), step_for_site(dir.path(), site));
            let fixture = Fixture::build(dir, &source).unwrap();
            let recorder = Recorder::default();
            let shell = FakeTaskShell::with_stdout(&["out one", "out two"]);
            let runtime = Arc::new(RuntimeState::new());
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.runtime = Some(&runtime);

            let outcome = fixture.execute(&wiring);

            assert!(outcome.succeeded(), "{site}: {}", failure_message(&outcome));
            observed.push((
                site,
                shell.commands(),
                outcome
                    .group_tasks
                    .iter()
                    .map(|task| (task.name.clone(), task.status))
                    .collect::<Vec<_>>(),
                runtime.outputs_value(),
            ));
        }

        let (_, commands, tasks, outputs) = observed[0].clone();
        assert_eq!(commands, vec!["one".to_string(), "two".to_string()]);
        assert_eq!(
            tasks,
            vec![
                ("first".to_string(), TaskStatus::Succeeded),
                ("second".to_string(), TaskStatus::Succeeded),
            ],
        );
        assert_eq!(outputs, json!([{"first": "out one", "second": "out two"}]));
        for (label, other_commands, other_tasks, other_outputs) in &observed[1..] {
            assert_eq!(*other_commands, commands, "{label} commands diverged");
            assert_eq!(*other_tasks, tasks, "{label} task results diverged");
            assert_eq!(*other_outputs, outputs, "{label} outputs diverged");
        }
    }

    #[test]
    fn an_inline_group_set_failure_keeps_its_authored_document_and_property() {
        let dir = TempDir::new().unwrap();
        let source_path = dir.path().join("seq.yaml");
        fs::write(
            &source_path,
            "kind: sequence\nsequence:\n    - name: alpha\n      group:\n        name: bundle\n        tasks:\n            - side_effect:\n                set:\n                    stable: changed\n                    metadata:\n                        files:\n                            - \"{{unknown_root()}}\"\n",
        )
        .unwrap();
        let source = source_path.display().to_string();
        let mut fixture = Fixture::build(dir, &source).unwrap();
        fixture.term.is_tty = true;
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_group_set_failure(
            &outcome,
            &runtime,
            Path::new(&source),
            "tasks[0].group.tasks[0].side_effect.set.metadata.files[0]",
            None,
        );
    }

    #[test]
    fn an_external_group_set_failure_keeps_its_authored_document_and_property() {
        let dir = TempDir::new().unwrap();
        let group_path = dir.path().join("group.yaml");
        write_yaml(
            dir.path(),
            "group.yaml",
            &json!({
                "kind": "group",
                "name": "bundle",
                "tasks": [{
                    "side_effect": { "set": {
                        "stable": "changed",
                        "metadata": {"files": ["{{unknown_root()}}"]}
                    } }
                }],
            }),
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "group": "group.yaml" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_group_set_failure(
            &outcome,
            &runtime,
            &group_path,
            "tasks[0].side_effect.set.metadata.files[0]",
            None,
        );
    }

    #[test]
    fn an_externalized_group_task_set_failure_uses_the_task_document_root() {
        let dir = TempDir::new().unwrap();
        let task_path = dir.path().join("task.yaml");
        write_yaml(
            dir.path(),
            "task.yaml",
            &json!({
                "kind": "task",
                "side_effect": { "set": {
                    "stable": "changed",
                    "metadata": {"files": ["{{unknown_root()}}"]}
                } }
            }),
        );
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "max_parallel": 1,
                    "tasks": [{ "task": "task.yaml" }],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_group_set_failure(
            &outcome,
            &runtime,
            &task_path,
            "side_effect.set.metadata.files[0]",
            None,
        );
    }

    /// A completed group publishes one named result after all legs settle.
    #[test]
    fn a_group_appends_one_named_result_for_its_legs() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "max_parallel": 1,
                    "tasks": [{ "shell": "one" }, { "shell": "two" }],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["alpha out", "beta out"]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(runtime.output_count(), 1);
        assert_eq!(runtime.outputs_value(), json!([{"fixture-leg-0": "alpha out", "fixture-leg-1": "beta out"}]));
        assert!(
            outcome.output_committed,
            "the completed group commits one entry",
        );
    }

    /// Declaration order is the contract: task 2 reads what task 1 wrote and
    /// what task 1 produced.
    #[test]
    fn a_later_task_sees_the_earlier_task_mutation_and_output() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("target.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "sequence": [
                        {
                            "name": "writer",
                            "sequence": [{"name": "write", "shell": "one"}],
                            "finalize": [{ "set": { "marker": "written" } }],
                        },
                        {
                            "name": "reader",
                            "prompt": "target.md",
                            "with": { "seen": "{{ marker }}", "prior": "{{ last(seq.outputs) }}" },
                        },
                ],
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["writer said this"]);
        let prompt = FakePrompt::succeeding("reader said that");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        wiring.prompt = &prompt;

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let request = prompt.last();
        assert_eq!(request.with["seen"], json!("written"));
        assert_eq!(request.with["prior"], json!(["writer said this"]));
        assert_eq!(
            runtime.outputs_value(),
            json!([[["writer said this"], "reader said that"]]),
        );
    }

    /// Group variables are a scope: readable by member tasks, gone afterwards.
    #[test]
    fn group_variables_are_in_scope_for_members() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("target.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "variables": { "label": "release", "attempt": 2 },
                    "tasks": [
                        {
                            "name": "member",
                            "prompt": "target.md",
                            "with": { "which": "{{ group.label }}", "attempt": "{{ group.attempt }}" },
                            "setup": [{ "info": "starting {{ group.label }}" }],
                        },
                    ],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("done");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let request = prompt.last();
        assert_eq!(request.with["which"], json!("release"));
        // Whole-value typing survives the scope: `attempt` stays a number.
        assert_eq!(request.with["attempt"], json!(2));
        assert_eq!(recorder.events(), vec!["info:starting release".to_string()]);
        assert_eq!(request.lifecycle_group.as_ref().unwrap()["label"], json!("release"));
        assert!(!request.set_overrides.values().contains_key("group"));
    }

    /// The scope ends with the group: a later sequence step referencing
    /// `group.*` gets the `claudine.outside-group` unavailable-global error, not a
    /// stale value.
    #[test]
    fn group_variables_do_not_leak_to_a_later_step() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("target.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        let source = write_sequence_fixture(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    {
                        "name": "alpha",
                        "group": {
                            "name": "bundle",
                            "variables": { "label": "release" },
                            "tasks": [{ "shell": "one" }],
                        },
                    },
                    {
                        "name": "beta",
                        "prompt": "target.md",
                        "with": { "which": "{{ group.label }}" },
                    },
                ]),
            )],
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["one out"]);
        let prompt = FakePrompt::succeeding("done");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.prompt = &prompt;

        let group_outcome = fixture.execute_step(0, &wiring);
        assert!(
            group_outcome.succeeded(),
            "{}",
            failure_message(&group_outcome),
        );

        let later = fixture.execute_step(1, &wiring);

        assert_eq!(later.status, TaskStatus::Failed);
        assert!(
            failure_message(&later).contains("with.which"),
            "{}",
            failure_message(&later),
        );
        assert!(
            prompt.requests.lock().unwrap().is_empty(),
            "the later step must not have launched with a leaked scope",
        );
    }

    /// The first failure stops the group; the rest of the bundle is left
    /// unexecuted and the owning step is failed.
    #[test]
    fn the_first_failed_task_stops_the_group() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "max_parallel": 1,
                    "tasks": [
                        { "name": "ok", "shell": "one" },
                        { "name": "boom", "shell": "two" },
                        { "name": "never", "shell": "three" },
                    ],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![
            ShellCommandOutput {
                stdout: "one out\n".to_string(),
                exit_code: 0,
                timed_out: false,
                interrupted: false,
                runaway: None,
            },
            ShellCommandOutput {
                stdout: String::new(),
                exit_code: 3,
                timed_out: false,
                interrupted: false,
                runaway: None,
            },
        ]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert_eq!(shell.commands(), vec!["one".to_string(), "two".to_string()]);
        assert_eq!(
            outcome
                .group_tasks
                .iter()
                .map(|task| (task.name.as_str(), task.status))
                .collect::<Vec<_>>(),
            vec![("ok", TaskStatus::Succeeded), ("boom", TaskStatus::Failed)],
        );
        // A failed group publishes no partial result.
        assert_eq!(runtime.outputs_value(), json!([]));
        assert!(failure_message(&outcome).contains("exited with code 3"));
    }

    /// An interrupt inside a group stops it as an interruption, not a failure,
    /// so the sequence exits `130` rather than consulting `fail_fast`.
    #[test]
    fn an_interrupt_stops_the_group_as_an_interruption() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "max_parallel": 1,
                    "tasks": [{ "shell": "one" }, { "shell": "two" }],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["one out"]);
        let interrupt = AtomicBool::new(true);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        wiring.interrupt = Some(&interrupt);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Interrupted);
        assert!(shell.commands().is_empty());
        assert_eq!(runtime.output_count(), 0);
    }

    /// A single-task group is legal (`min(1)`) and behaves like the task alone,
    /// except that the group reports it as a member.
    #[test]
    fn a_single_task_group_runs_that_task() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": { "name": "bundle", "tasks": [{ "name": "only", "shell": "solo" }] },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["solo out"]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.commands(), vec!["solo".to_string()]);
        assert_eq!(outcome.group_tasks.len(), 1);
        assert_eq!(outcome.group_tasks[0].name, "only");
        assert_eq!(runtime.outputs_value(), json!([{"only": "solo out"}]));
    }

    /// A group task may itself be an external `kind: task` file; the reference
    /// resolves from the directory of the group document that authored it.
    #[test]
    fn an_external_task_inside_a_group_resolves_from_the_group_document() {
        let dir = TempDir::new().unwrap();
        let nested = dir.path().join("bundle");
        fs::create_dir(&nested).unwrap();
        write_yaml(
            &nested,
            "task.yaml",
            &json!({ "kind": "task", "name": "external", "shell": "nested-command" }),
        );
        write_yaml(
            &nested,
            "group.yaml",
            &json!({
                "kind": "group",
                "name": "bundle",
                "tasks": [{ "task": "task.yaml", "name": "external" }],
            }),
        );
        let source = one_step_source(
            dir.path(),
            json!({ "name": "alpha", "group": "bundle/group.yaml" }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["nested out"]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.commands(), vec!["nested-command".to_string()]);
        assert_eq!(outcome.group_tasks[0].name, "external");
    }
}

// -- parallel groups (phase 10) ---------------------------------------------

/// Concurrency is only worth testing if the tests cannot pass by accident under
/// serial execution. Every case here therefore either inverts completion order
/// against declaration order, observes the in-flight high-water mark, or asserts
/// an isolation property a shared-cell serial run would violate.
mod parallel_groups {
    use super::*;

    /// A parallel group of `commands`, each task named after its command.
    fn parallel_step(commands: &[&str], max_parallel: Option<usize>) -> Value {
        let mut group = serde_json::Map::new();
        group.insert("name".to_string(), json!("bundle"));

        group.insert(
            "tasks".to_string(),
            Value::Array(
                commands
                    .iter()
                    .map(|command| json!({ "name": command, "shell": command }))
                    .collect(),
            ),
        );
        if let Some(cap) = max_parallel {
            group.insert("max_parallel".to_string(), json!(cap));
        }
        json!({ "name": "alpha", "group": Value::Object(group) })
    }

    /// `max_parallel` is a hard ceiling on simultaneous tasks, not a hint.
    #[test]
    fn max_parallel_caps_the_number_of_tasks_in_flight() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["a", "b", "c", "d"], Some(2)));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        // Every task blocks, so all four would overlap without the cap.
        let shell = ["a", "b", "c", "d"]
            .iter()
            .fold(FakeTaskShell::default(), |shell, command| {
                shell.stdout_for(command, command).delay(command, 40)
            });
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.peak_in_flight(), 2, "`max_parallel: 2` was exceeded");
        assert_eq!(runtime.outputs_value(), json!([{"a":"a", "b":"b", "c":"c", "d":"d"}]));
    }

    /// Absent `max_parallel` means "launch them all".
    #[test]
    fn an_absent_cap_launches_every_task_at_once() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["a", "b", "c"], None));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = ["a", "b", "c"]
            .iter()
            .fold(FakeTaskShell::default(), |shell, command| {
                shell.stdout_for(command, command).delay(command, 60)
            });
        let mut wiring = Wiring::new(&recorder, &shell);
        let runtime = Arc::new(RuntimeState::new());
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.peak_in_flight(), 3);
    }

    /// A cap of one is still concurrency machinery, but nothing ever overlaps.
    #[test]
    fn a_cap_of_one_never_overlaps() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["a", "b"], Some(1)));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("a", "a")
            .stdout_for("b", "b")
            .delay("a", 30)
            .delay("b", 30);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.peak_in_flight(), 1);
        assert_eq!(runtime.outputs_value(), json!([{"a":"a", "b":"b"}]));
    }

    /// The nested entry is positional, so inverting completion order against
    /// declaration order must not move a single string.
    #[test]
    fn the_nested_entry_is_declaration_ordered_under_inverted_completion() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["first", "second", "third"], None));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        // Declaration order is first→third; completion order is third→first.
        let shell = FakeTaskShell::default()
            .stdout_for("first", "out first")
            .stdout_for("second", "out second")
            .stdout_for("third", "out third")
            .delay("first", 90)
            .delay("second", 45)
            .delay("third", 0);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(
            runtime.outputs_value(),
            json!([{"first":"out first", "second":"out second", "third":"out third"}]),
            "the entry must follow declaration order, not completion order",
        );
        assert_eq!(
            outcome
                .group_tasks
                .iter()
                .map(|task| task.name.clone())
                .collect::<Vec<_>>(),
            vec!["first", "second", "third"],
        );
    }

    /// Every group publishes one native dictionary after its lifecycle settles.
    #[test]
    fn a_parallel_group_commits_exactly_one_nested_entry() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["a", "b"], None));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("a", "one")
            .stdout_for("b", "two");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(runtime.output_count(), 1);
        assert_eq!(runtime.outputs_value(), json!([{"a":"one", "b":"two"}]));
        assert!(
            outcome.output_committed,
            "the group owns the entry its members do not commit",
        );
    }

    /// Snapshot isolation: a sibling's `set` is not observable mid-group, so a
    /// task interpolating the key reads the value from *before* the group.
    ///
    /// The two members are staged so the read provably follows the write on
    /// every run. The writer's `set` lands in `setup`, one whole stage before it
    /// opens the gate from its `write` command; the reader is held at `read`
    /// until then and interpolates in `teardown` — a stage whose state is read
    /// fresh, after the gate. Left to race, a broken isolation boundary shows up
    /// on only some runs, and the reader's own stale write-back can hide it on
    /// the rest.
    #[test]
    fn a_sibling_mutation_is_invisible_until_the_group_completes() {
        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(
            dir.path(),
            "seq.yaml",
            &[
                ("marker", json!("initial")),
                ("sequence", json!([
                    {
                        "name": "alpha",
                        "group": {
                            "name": "bundle",
                            "execution": "parallel",
                            "tasks": [
                                {
                                    "name": "writer",
                                    "shell": "write",
                                    "setup": [{ "set": { "marker": "written" } }],
                                },
                                {
                                    "name": "reader",
                                    "shell": "read",
                                    "teardown": [{ "set": { "observed": "{{ marker }}" } }],
                                },
                            ],
                        },
                    },
                ])),
            ],
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("write", "w")
            .stdout_for("read", "r")
            .gated("write", "read");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let merged = runtime.snapshot().mutations;
        assert_eq!(
            merged.get("observed"),
            Some(&json!("initial")),
            "the reader must see the group-start value, not the sibling's write",
        );
        assert_eq!(
            merged.get("marker"),
            Some(&json!("written")),
            "the write must still land once the group completes",
        );
        assert!(
            shell.gate_released(),
            "the reader must have been released by the writer, not by the gate's \
             timeout; a timed-out gate ordered nothing",
        );
    }

    /// Snapshot isolation for `outputs`: a member commits into its own buffer,
    /// so the sequence's accumulator does not grow task by task the way a serial
    /// group's does — it gains exactly one nested entry when the group finishes.
    #[test]
    fn member_entries_land_in_private_buffers_not_the_sequence_accumulator() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["p", "k", "z"], None));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = ["p", "k", "z"]
            .iter()
            .fold(FakeTaskShell::default(), |shell, command| {
                shell.stdout_for(command, command)
            });
        let runtime = Arc::new(RuntimeState::new());
        runtime.append_output("before the group");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(
            runtime.output_count(),
            2,
            "three members must add one nested entry, not three flat ones",
        );
        assert_eq!(
            runtime.outputs_value(),
            json!(["before the group", {"p":"p", "k":"k", "z":"z"}]),
        );
    }

    /// A failure never cancels a sibling: canceling a mid-flight agent run
    /// discards useful work.
    #[test]
    fn every_admitted_sibling_runs_to_completion_after_one_fails() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["boom", "slow"], None));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        struct AdmittedShell {
            started: Mutex<usize>,
            changed: std::sync::Condvar,
        }
        impl TaskShellRunner for AdmittedShell {
            fn run(&self, command: &str, _timeout: Duration, _interrupt: Option<&AtomicBool>,
                _live: Option<&Arc<TaskLiveOutput>>) -> Result<ShellCommandOutput, TaskShellError>
            {
                let mut started = self.started.lock().unwrap();
                *started += 1;
                self.changed.notify_all();
                let (started, wait) = self.changed.wait_timeout_while(started,
                    Duration::from_secs(2), |started| *started < 2).unwrap();
                assert_eq!(*started, 2, "both siblings must be admitted before failure");
                assert!(!wait.timed_out());
                Ok(ShellCommandOutput { stdout: command.into(), exit_code: i32::from(command == "boom"),
                    interrupted: false, timed_out: false, runaway: None })
            }
        }
        let shell = AdmittedShell { started: Mutex::new(0), changed: std::sync::Condvar::new() };
        let runtime = Arc::new(RuntimeState::new());
        let fake = FakeTaskShell::default();
        let mut wiring = Wiring::new(&recorder, &fake);
        wiring.shell = &shell;
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed, "any failure fails the group");
        assert_eq!(
            outcome
                .group_tasks
                .iter()
                .map(|task| (task.name.clone(), task.status))
                .collect::<Vec<_>>(),
            vec![
                ("boom".to_string(), TaskStatus::Failed),
                ("slow".to_string(), TaskStatus::Succeeded),
            ],
        );
        assert_eq!(
            runtime.outputs_value(),
            json!([]),
            "a failed group publishes no partial output",
        );
    }

    /// Disjoint keys — the expected case — all survive, and nothing warns.
    #[test]
    fn disjoint_mutations_all_merge_without_a_warning() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "execution": "parallel",
                    "tasks": [
                        {
                            "name": "left",
                            "shell": "l",
                            "setup": [{ "set": { "left_key": "L" } }],
                        },
                        {
                            "name": "right",
                            "shell": "r",
                            "setup": [{ "set": { "right_key": "R" } }],
                        },
                    ],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("l", "l")
            .stdout_for("r", "r");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let mutations = runtime.snapshot().mutations;
        assert_eq!(mutations.get("left_key"), Some(&json!("L")));
        assert_eq!(mutations.get("right_key"), Some(&json!("R")));
        assert!(
            !recorder.events().iter().any(|event| event.starts_with("warn:")),
            "disjoint writes are the expected case: {:?}",
            recorder.events(),
        );
    }

    /// A contested key resolves by declaration order, not completion order, and
    /// says so on stderr.
    #[test]
    fn a_contested_key_resolves_to_the_later_declared_task_and_warns() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "execution": "parallel",
                    "tasks": [
                        {
                            "name": "early",
                            "shell": "e",
                            "setup": [{ "set": { "shared": "from-early" } }],
                        },
                        {
                            "name": "late",
                            "shell": "l",
                            "setup": [{ "set": { "shared": "from-late" } }],
                        },
                    ],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        // The later-declared task finishes *first*, so a completion-order merge
        // would leave `from-early` behind.
        let shell = FakeTaskShell::default()
            .stdout_for("e", "e")
            .stdout_for("l", "l")
            .delay("e", 60);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(
            runtime.snapshot().mutations.get("shared"),
            Some(&json!("from-late")),
            "the later-declared task wins regardless of who finished first",
        );
        let warning = recorder
            .events()
            .into_iter()
            .find(|event| event.starts_with("warn:"))
            .expect("a contested key must warn");
        for fragment in ["shared", "early", "late"] {
            assert!(
                warning.contains(fragment),
                "the warning must name the key and both tasks: {warning}",
            );
        }
    }

    /// Ctrl+C fans out: every member observes the shared flag, the group reports
    /// interruption, and nothing is committed.
    #[test]
    fn an_interrupt_fans_out_and_commits_neither_outputs_nor_mutations() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "execution": "parallel",
                    "tasks": [
                        {
                            "name": "a",
                            "shell": "a",
                            "setup": [{ "set": { "touched": "yes" } }],
                        },
                        { "name": "b", "shell": "b" },
                    ],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("a", "a")
            .stdout_for("b", "b");
        let runtime = Arc::new(RuntimeState::new());
        let interrupt = AtomicBool::new(true);
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        wiring.interrupt = Some(&interrupt);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Interrupted);
        assert_eq!(
            runtime.output_count(),
            0,
            "an interrupted group commits no nested entry",
        );
        assert!(
            runtime.snapshot().mutations.is_empty(),
            "an interrupted group merges no mutations",
        );
    }

    /// The whole observable tuple must be byte-identical across runs whose
    /// completion order differs.
    #[test]
    fn repeated_runs_produce_identical_results_regardless_of_completion_order() {
        // Two orderings of the same delays: first-slowest, then last-slowest.
        let orderings = [[80_u64, 40, 0], [0, 40, 80]];
        let mut observed = Vec::new();
        for delays in orderings {
            let dir = TempDir::new().unwrap();
            let source = one_step_source(
                dir.path(),
                json!({
                    "name": "alpha",
                    "group": {
                        "name": "bundle",
                        "execution": "parallel",
                        "tasks": [
                            { "name": "one", "shell": "one", "setup": [{ "set": { "k1": 1 } }] },
                            { "name": "two", "shell": "two", "setup": [{ "set": { "k2": 2 } }] },
                            {
                                "name": "three",
                                "shell": "three",
                                "setup": [{ "set": { "k3": 3 } }],
                            },
                        ],
                    },
                }),
            );
            let fixture = Fixture::build(dir, &source).unwrap();
            let recorder = Recorder::default();
            let mut shell = FakeTaskShell::default();
            for (command, delay) in ["one", "two", "three"].iter().zip(delays) {
                shell = shell.stdout_for(command, command).delay(command, delay);
            }
            let runtime = Arc::new(RuntimeState::new());
            let mut wiring = Wiring::new(&recorder, &shell);
            wiring.runtime = Some(&runtime);

            let outcome = fixture.execute(&wiring);

            assert!(outcome.succeeded(), "{}", failure_message(&outcome));
            observed.push((
                runtime.outputs_value(),
                Value::Object(runtime.snapshot().mutations.into_iter().collect()),
                outcome
                    .group_tasks
                    .iter()
                    .map(|task| (task.name.clone(), task.status))
                    .collect::<Vec<_>>(),
            ));
        }

        assert_eq!(
            observed[0], observed[1],
            "completion order must not reach any observable result",
        );
        assert_eq!(observed[0].0, json!([{"one":"one", "two":"two", "three":"three"}]));
    }

    /// Concurrency must never reach process-global state: `setenv` is not
    /// thread-safe and a shared CWD cannot describe two tasks at once.
    #[test]
    fn parallel_execution_leaves_process_env_and_cwd_untouched() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), parallel_step(&["a", "b", "c"], None));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = ["a", "b", "c"]
            .iter()
            .fold(FakeTaskShell::default(), |shell, command| {
                shell.stdout_for(command, command)
            });
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let cwd_before = std::env::current_dir().unwrap();
        let env_before: Vec<(String, String)> = std::env::vars().collect();

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(std::env::current_dir().unwrap(), cwd_before);
        assert_eq!(std::env::vars().collect::<Vec<_>>(), env_before);
    }

    /// A parallel group has no interactive surface: a task's own value
    /// resolution failing is a task failure, never a prompt. N concurrent tasks
    /// cannot share one terminal.
    #[test]
    fn an_unresolvable_task_value_fails_the_task_rather_than_prompting() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(
            dir.path(),
            json!({
                "name": "alpha",
                "group": {
                    "name": "bundle",
                    "execution": "parallel",
                    "tasks": [
                        { "name": "ok", "shell": "fine" },
                        { "name": "broken", "shell": "x", "timeout": "{{ nope.missing }}" },
                    ],
                },
            }),
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("fine", "fine")
            .stdout_for("x", "x");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert_eq!(
            outcome
                .group_tasks
                .iter()
                .map(|task| (task.name.clone(), task.status))
                .collect::<Vec<_>>(),
            vec![
                ("ok".to_string(), TaskStatus::Succeeded),
                ("broken".to_string(), TaskStatus::Failed),
            ],
        );
        assert_eq!(
            runtime.outputs_value(),
            json!([]),
            "a failed group publishes no result",
        );
    }
}

/// Attribution of group-task frames, from the scheduler's side.
///
/// The renderer's own contract — geometry, wrapping, palette, degradation —
/// lives in `render::task_stream::tests`. These cases prove the *scheduler*
/// picks the right bar, opens and closes exactly one stream per member task,
/// and never tears a sibling's frame group under real concurrency.
mod group_framing {
    use super::*;

    /// Records whole write calls, so a torn write shows up as a split group.
    #[derive(Default)]
    struct FrameSink {
        writes: Mutex<Vec<(Channel, Vec<String>)>>,
    }

    impl FrameSink {
        fn writes(&self) -> Vec<(Channel, Vec<String>)> {
            self.writes.lock().unwrap().clone()
        }

        /// Every rendered line on either channel, flattened.
        fn lines(&self) -> Vec<String> {
            self.writes()
                .into_iter()
                .flat_map(|(_, frames)| frames)
                .collect()
        }

        /// Every rendered line on one channel, flattened.
        fn channel_lines(&self, channel: Channel) -> Vec<String> {
            self.writes()
                .into_iter()
                .filter(|(seen, _)| *seen == channel)
                .flat_map(|(_, frames)| frames)
                .collect()
        }

        /// [`Self::lines`] with SGR sequences removed, for content assertions.
        fn visible_lines(&self) -> Vec<String> {
            self.lines().iter().map(|line| strip_ansi(line)).collect()
        }

        /// [`Self::channel_lines`] with SGR sequences removed.
        fn visible_channel_lines(&self, channel: Channel) -> Vec<String> {
            self.channel_lines(channel)
                .iter()
                .map(|line| strip_ansi(line))
                .collect()
        }
    }

    impl TaskStreamSink for FrameSink {
        fn write_frames(&self, frames: &[String]) {
            self.writes
                .lock()
                .unwrap()
                .push((Channel::Status, frames.to_vec()));
        }

        fn write_data_frames(&self, frames: &[String]) {
            self.writes
                .lock()
                .unwrap()
                .push((Channel::Data, frames.to_vec()));
        }
    }

    /// A group of shell tasks, one per command, named after its command.
    fn group_step(commands: &[&str], execution: &str) -> Value {
        json!({
            "name": "alpha",
            "group": {
                "name": "bundle",
                "max_parallel": if execution == "serial" { 1 } else { commands.len() },
                "tasks": commands
                    .iter()
                    .map(|command| json!({ "name": command, "shell": command }))
                    .collect::<Vec<_>>(),
            },
        })
    }

    fn run(commands: &[&str], execution: &str, sink: &Arc<FrameSink>) -> TaskOutcome {
        run_on(commands, execution, sink, unicode_terminal())
    }

    /// The ambient terminal with Unicode glyphs pinned on.
    ///
    /// These cases assert the Unicode header marker, while the detected
    /// default follows the host locale and selects the ASCII marker under
    /// `LC_ALL=C`. The ASCII fallback is the renderer's contract, tested in
    /// `render::task_stream::tests`.
    fn unicode_terminal() -> Terminal {
        Terminal::builder().supports_unicode(true).build()
    }

    /// [`Terminal::new_forced`] with Unicode glyphs pinned on, which
    /// `new_forced` leaves to the host locale.
    fn forced_unicode_terminal() -> Terminal {
        Terminal {
            supports_unicode: true,
            ..Terminal::new_forced()
        }
    }

    /// [`run`], rendering against an explicitly constructed terminal.
    fn run_on(
        commands: &[&str],
        execution: &str,
        sink: &Arc<FrameSink>,
        term: Terminal,
    ) -> TaskOutcome {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), group_step(commands, execution));
        let fixture = Fixture::build(dir, &source).unwrap().with_terminal(term);
        let recorder = Recorder::default();
        let shell = commands
            .iter()
            .fold(FakeTaskShell::default(), |shell, command| {
                shell.stdout_for(command, command)
            });
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell).with_stream(Arc::clone(sink) as Arc<dyn TaskStreamSink>);
        wiring.runtime = Some(&runtime);
        fixture.execute(&wiring)
    }

    #[test]
    fn every_member_task_opens_and_closes_exactly_one_stream() {
        let sink = Arc::new(FrameSink::default());
        let outcome = run(&["alpha", "bravo", "charlie"], "parallel", &sink);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let lines = sink.visible_lines();
        for name in ["alpha", "bravo", "charlie"] {
            let headers = lines.iter().filter(|l| l.contains(&format!("▶ {name}"))).count();
            let footers = lines
                .iter()
                .filter(|l| l.contains(name) && l.contains("succeeded"))
                .count();
            assert_eq!(headers, 1, "task `{name}` headers in {lines:?}");
            assert_eq!(footers, 1, "task `{name}` footers in {lines:?}");
        }
    }

    #[test]
    fn a_parallel_group_gives_each_task_its_own_palette_entry() {
        let sink = Arc::new(FrameSink::default());
        // `new_forced` rather than `default`: the palette only exists on a
        // color-capable terminal, and a gate must not change verdict because the
        // host exported `NO_COLOR` or a colorless `TERM`.
        run_on(
            &["alpha", "bravo", "charlie"],
            "parallel",
            &sink,
            forced_unicode_terminal(),
        );

        let bars: Vec<String> = sink
            .lines()
            .iter()
            .filter(|line| line.contains('│'))
            .map(|line| line[..line.find('│').unwrap() + '│'.len_utf8()].to_string())
            .collect();
        let distinct: std::collections::HashSet<&String> = bars.iter().collect();
        assert!(
            !bars.is_empty(),
            "a parallel group drew no bars: {:?}",
            sink.lines()
        );
        assert_eq!(distinct.len(), 3, "three tasks shared a color: {bars:?}");
    }

    #[test]
    fn a_no_color_terminal_still_attributes_every_task_by_name() {
        let sink = Arc::new(FrameSink::default());
        let term = Terminal::builder()
            .color_depth(ColorDepth::None)
            .supports_unicode(true)
            .build();
        run_on(&["alpha", "bravo", "charlie"], "parallel", &sink, term);

        let lines = sink.lines();
        assert!(
            lines.iter().all(|line| !line.contains('\u{1b}')),
            "a colorless terminal was still sent an escape sequence: {lines:?}"
        );
        // Color is the redundant channel; the name on every header and footer is
        // the one that must survive its loss (spec → *Reporting Concurrency*).
        for name in ["alpha", "bravo", "charlie"] {
            assert!(
                lines.iter().any(|l| l.contains(name) && l.contains("succeeded")),
                "task `{name}` lost its footer attribution: {lines:?}"
            );
        }
    }

    #[test]
    fn a_cap_of_one_preserves_the_group_bar_at_the_same_left_edge() {
        let serial = Arc::new(FrameSink::default());
        run(&["alpha", "bravo"], "serial", &serial);
        let parallel = Arc::new(FrameSink::default());
        run(&["alpha", "bravo"], "parallel", &parallel);

        let serial_lines = serial.visible_lines();
        assert!(
            serial_lines.iter().all(|line| line.contains('│')),
            "capped group lost its attribution bar: {serial_lines:?}"
        );
        // Same geometry: the content column is identical in both modes.
        let column = |lines: &[String], needle: &str| -> usize {
            let line = lines
                .iter()
                .find(|line| line.contains(needle))
                .unwrap_or_else(|| panic!("no line carrying {needle:?} in {lines:?}"));
            let byte = line.find(needle).expect("needle present");
            line[..byte].chars().count()
        };
        assert_eq!(
            column(&serial_lines, "▶"),
            column(&parallel.visible_lines(), "▶"),
            "serial and parallel headers start at different columns"
        );
    }

    #[test]
    fn a_failed_task_reports_its_own_outcome_in_its_footer() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), group_step(&["fine-task", "bad-task"], "parallel"));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("fine-task", "fine")
            .stdout_for("bad-task", "partial")
            .failing("bad-task");
        let runtime = Arc::new(RuntimeState::new());
        let sink = Arc::new(FrameSink::default());
        let mut wiring = Wiring::new(&recorder, &shell).with_stream(Arc::clone(&sink) as Arc<dyn TaskStreamSink>);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        let lines = sink.visible_lines();
        assert!(
            lines.iter().any(|l| l.contains("bad-task") && l.contains("failed")),
            "no failure footer in {lines:?}"
        );
        assert!(
            lines.iter().any(|l| l.contains("fine-task") && l.contains("succeeded")),
            "a sibling's success footer was lost in {lines:?}"
        );
    }

    #[test]
    fn concurrent_siblings_never_split_one_frame_group() {
        let sink = Arc::new(FrameSink::default());
        let dir = TempDir::new().unwrap();
        let names = ["one", "two", "three", "four", "five", "six"];
        let source = one_step_source(dir.path(), group_step(&names, "parallel"));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        // Inverted delays: completion order is the reverse of declaration order,
        // so a frame group interleaving with a sibling would be visible.
        let shell = names.iter().enumerate().fold(
            FakeTaskShell::default(),
            |shell, (index, command)| {
                shell
                    .stdout_for(command, command)
                    .delay(command, (names.len() - index) as u64 * 10)
            },
        );
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell).with_stream(Arc::clone(&sink) as Arc<dyn TaskStreamSink>);
        wiring.runtime = Some(&runtime);

        fixture.execute(&wiring);

        for (_, group) in sink.writes() {
            let visible: Vec<String> = group.iter().map(|line| strip_ansi(line)).collect();
            let owners: std::collections::HashSet<&str> = names
                .iter()
                .filter(|name| visible.iter().any(|line| line.contains(**name)))
                .copied()
                .collect();
            assert!(
                owners.len() <= 1,
                "a frame group mixed tasks {owners:?}: {group:?}"
            );
        }
    }

    #[test]
    fn a_silent_run_renders_no_frames_at_all() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), group_step(&["task-a", "task-b"], "parallel"));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("task-a", "a")
            .stdout_for("task-b", "b");
        let runtime = Arc::new(RuntimeState::new());
        // No sink is the `--silent` shape.
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(
            runtime.outputs_value(),
            json!([{"task-a":"a", "task-b":"b"}]),
            "silencing the frames must not change the run"
        );
        assert!(
            sink_free(&outcome),
            "silencing must not change what the task captured"
        );
    }

    /// A task's captured stdout is unaffected by whether frames were rendered.
    fn sink_free(outcome: &TaskOutcome) -> bool {
        !outcome.stdout.contains('│')
    }

    /// One framed line's payload, with the bar gutter removed.
    fn body_text(line: &str) -> String {
        let visible = strip_ansi(line);
        visible
            .split_once('│')
            .map_or(visible.clone(), |(_, rest)| rest.to_string())
            .trim()
            .to_string()
    }

    #[test]
    fn a_members_body_output_lands_on_the_data_channel_not_the_status_one() {
        let sink = Arc::new(FrameSink::default());
        let outcome = run(&["alpha", "bravo"], "parallel", &sink);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        let data = sink.visible_channel_lines(Channel::Data);
        let status = sink.visible_channel_lines(Channel::Status);
        for name in ["alpha", "bravo"] {
            assert!(
                data.iter().any(|line| body_text(line) == name),
                "task `{name}` produced no framed body line: {data:?}"
            );
        }
        // The status channel carries only the brackets, never the payload.
        assert!(
            status.iter().all(|line| line.contains('▶')
                || line.contains("succeeded")
                || line.contains("failed")
                || line.contains("interrupted")),
            "task data leaked onto the status channel: {status:?}"
        );
    }

    #[test]
    fn every_body_line_carries_its_own_tasks_bar() {
        let sink = Arc::new(FrameSink::default());
        // Forced color, not `default`: the prefixes compared below are the SGR
        // runs ahead of the bar. On a colorless host every prefix collapses to a
        // bare `│` and the equality holds vacuously, so the case would silently
        // stop testing anything.
        run_on(
            &["alpha", "bravo", "charlie"],
            "parallel",
            &sink,
            forced_unicode_terminal(),
        );

        // The bar prefix each body line carries must be the same prefix that
        // task's header carried — that is the whole attribution contract.
        let prefix = |line: &String| line[..line.find('│').map_or(0, |i| i + '│'.len_utf8())].to_string();
        for (channel, frames) in sink.writes() {
            if channel != Channel::Data {
                continue;
            }
            for frame in &frames {
                let name = body_text(frame);
                let header = sink
                    .channel_lines(Channel::Status)
                    .into_iter()
                    .find(|line| strip_ansi(line).contains(&format!("▶ {name}")))
                    .unwrap_or_else(|| panic!("no header for body line {frame:?}"));
                assert_eq!(
                    prefix(frame),
                    prefix(&header),
                    "body line {frame:?} does not carry its task's bar"
                );
            }
        }
    }

    #[test]
    fn a_capped_members_body_keeps_its_group_bar_geometry() {
        let sink = Arc::new(FrameSink::default());
        run(&["alpha", "bravo"], "serial", &sink);

        let data = sink.visible_channel_lines(Channel::Data);
        assert!(
            data.iter().all(|line| line.contains('│')),
            "capped group body lost its attribution bar: {data:?}"
        );
        // Capping admission preserves the same group gutter.
        for line in &data {
            assert!(
                line.starts_with("│ "),
                "serial body output shifted its left edge: {line:?}"
            );
        }
    }

    #[test]
    fn partial_output_from_a_failing_task_is_still_framed() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), group_step(&["bad-task"], "parallel"));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default()
            .stdout_for("bad-task", "partial work")
            .failing("bad-task");
        let runtime = Arc::new(RuntimeState::new());
        let sink = Arc::new(FrameSink::default());
        let mut wiring = Wiring::new(&recorder, &shell).with_stream(Arc::clone(&sink) as Arc<dyn TaskStreamSink>);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute(&wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        // What the work managed to produce before failing is exactly what a
        // reader needs; it is framed even though it never reaches `outputs`.
        let data = sink.visible_channel_lines(Channel::Data);
        assert!(
            data.iter().any(|line| line.contains("partial work")),
            "a failed task's partial output was never framed: {data:?}"
        );
    }

    #[test]
    fn framing_never_reaches_the_captured_payload() {
        let sink = Arc::new(FrameSink::default());
        let outcome = run(&["alpha", "bravo"], "parallel", &sink);

        // The bar is display decoration; `outputs` is the undecorated stdout the
        // frames were rendered from (spec → *Output capture boundary*).
        assert!(
            !sink.visible_channel_lines(Channel::Data).is_empty(),
            "nothing was framed, so this proves nothing"
        );
        assert!(sink_free(&outcome), "framing leaked into {:?}", outcome.stdout);
    }
}

/// Everything visible after removing SGR/CSI sequences.
fn strip_ansi(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\u{1b}' {
            out.push(ch);
            continue;
        }
        for next in chars.by_ref() {
            if ('\u{40}'..='\u{7e}').contains(&next) && next != '[' {
                break;
            }
        }
    }
    out
}

/// Shell approval byte parity: sequence-wide approval fixes the bytes of every
/// primary, `setup:`, and `teardown:` command once, and execution runs exactly
/// those bytes — never the authored text evaluated again.
mod byte_parity {
    use super::*;

    fn approved(fixture: &Fixture) -> Vec<String> {
        fixture
            .graph
            .shell_commands
            .iter()
            .map(|command| command.command.clone())
            .collect()
    }

    #[test]
    fn primary_setup_and_teardown_run_the_bytes_approval_fixed() {
        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(
            dir.path(),
            "seq.yaml",
            &[
                ("value", json!("original")),
                (
                    "sequence",
                    json!([{
                        "name": "alpha",
                        "shell": "primary {{ value }}",
                        // A setup `set` changes `value` before the commands
                        // that read it run: re-evaluating would see `changed`.
                        "setup": [
                            {"set": {"value": "changed"}},
                            {"shell": "setup {{ value }}"},
                            {"shell": {"command": "{{ 'whole ' + value }}"}}
                        ],
                        "teardown": [{"shell": "teardown {{ value }}"}],
                    }]),
                ),
            ],
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let approved = approved(&fixture);
        for bytes in ["primary original", "setup original", "whole original", "teardown original"] {
            assert!(approved.contains(&bytes.to_string()), "`{bytes}` approved: {approved:?}");
        }

        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["out"]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.commands(), vec!["primary original".to_string()]);
        assert_eq!(
            recorder.events(),
            vec![
                "stack-shell:setup original".to_string(),
                "stack-shell:whole original".to_string(),
                "stack-shell:teardown original".to_string(),
            ],
            "setup and teardown ran the approved bytes, not a re-evaluation"
        );
        assert_eq!(
            runtime.snapshot().mutations.get("value"),
            Some(&json!("changed")),
            "the setup `set` did run, so the parity is not vacuous"
        );
    }

    #[test]
    fn group_is_unavailable_at_sequence_approval_while_doc_group_reads_the_document() {
        for (shell, setup) in [
            (Some("echo {{ group.label }}"), None),
            (Some("echo {{ false ? group.label : 'x' }}"), None),
            (None, Some("echo {{ group.label }}")),
        ] {
            let dir = TempDir::new().unwrap();
            let mut step = json!({"name": "alpha", "shell": shell.unwrap_or("true")});
            if let Some(setup) = setup {
                step["setup"] = json!([{ "shell": setup }]);
            }
            let source = write_sequence_fixture(
                dir.path(),
                "seq.yaml",
                &[("group", json!({"label": "document"})), ("sequence", json!([step]))],
            );
            let Err(error) = Fixture::build(dir, &source) else {
                panic!("`{shell:?}`/`{setup:?}`: approval must refuse `group`");
            };
            let CompositionError::SequenceShellLateBinding { root, source: Some(cause), .. } = &error else {
                panic!("expected a typed late-binding refusal, got {error:?}");
            };
            assert_eq!(root, "group");
            assert!(
                crate::composition::lifecycle::bindings::unavailable_root(cause) == Some("group"),
                "{cause:?}"
            );
        }

        // Inside a group, `group` is a late value: the member's command is
        // approved as a template and reads its group when it runs.
        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([{"name": "bundle", "group": {
                    "name": "bundle",
                    "variables": {"label": "g"},
                    "tasks": [{"name": "member", "shell": "echo {{ group.label }}"}]
                }}]),
            )],
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        let PreflightAction::Group(group) = &fixture.task().action else {
            panic!("expected a group task");
        };
        let member = &group.tasks[0].shell_sites[0];
        assert_eq!(member.mode, crate::composition::sequence::preflight::SiteMode::Template);
        assert!(member.reads_late_value());

        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(
            dir.path(),
            "seq.yaml",
            &[
                ("group", json!({"label": "document"})),
                ("sequence", json!([{"name": "alpha", "shell": "echo {{ fm.group.label }}"}])),
            ],
        );
        let fixture = Fixture::build(dir, &source).unwrap();
        assert_eq!(approved(&fixture), vec!["echo document".to_string()]);
    }

    /// A sequence shell command that fails resolution at approval keeps the
    /// typed Darkmatter cause on the error a library caller receives.
    #[test]
    fn a_failed_shell_resolution_keeps_the_typed_darkmatter_cause() {
        use darkmatter::markdown::MarkdownError;
        use darkmatter::markdown::compose::expression::ExpressionError;

        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "alpha", "shell": "echo {{ no_such_fn() }}"}));
        let Err(error) = Fixture::build(dir, &source) else {
            panic!("approval must refuse an unknown function");
        };
        let CompositionError::SequenceShellResolution { source: Some(cause), .. } = &error else {
            panic!("expected a typed SequenceShellResolution, got {error:?}");
        };
        let MarkdownError::Interpolation { cause: expression, .. } = cause.as_ref() else {
            panic!("expected an interpolation cause, got {cause:?}");
        };
        assert!(matches!(expression.as_ref(), ExpressionError::UnknownFunction { .. }), "{expression:?}");
        // The field is boxed, so the chain carries `Box<MarkdownError>`.
        let chained = std::error::Error::source(&error).and_then(|c| c.downcast_ref::<Box<MarkdownError>>());
        assert!(chained.is_some(), "reachable through Error::source");
    }
}

/// Option A of the per-document environment ruling: a task re-resolves each
/// command sequence preflight approved under its own document's captured map
/// and refuses changed text before anything runs. The maps are supplied; the
/// process environment is never read or written.
mod document_environment {
    use super::*;
    use crate::invocation_context::{DocumentEnvironment, InvocationContext};
    use darkmatter::markdown::compose::RequestSnapshot;

    const PROBE: &str = "CLAUDINE_TASK_APPROVAL_PROBE";
    const OTHER: &str = "CLAUDINE_TASK_APPROVAL_OTHER";

    fn map(probe: &str, other: &str) -> DocumentEnvironment {
        DocumentEnvironment::from_iter([(PROBE, probe), (OTHER, other)])
    }

    /// A sequence whose one task interpolates the probe into its primary
    /// command and its `setup:` command, approved at preflight under `launch`.
    fn approved_under(launch: &DocumentEnvironment) -> (Fixture, InvocationContext) {
        assert!(std::env::var_os(PROBE).is_none(), "the process must not carry {PROBE}");
        let dir = TempDir::new().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let source = one_step_source(
            &root,
            json!({
                "name": "alpha",
                "shell": format!("echo run={{{{ env.{PROBE} }}}}"),
                "setup": [{ "shell": format!("echo setup={{{{ env.{PROBE} }}}}") }],
            }),
        );
        let invocation = InvocationContext::capture(
            &RequestSnapshot::new(&root)
                .with_home(Some(root.join("home")))
                .with_env(launch.vars().clone()),
        )
        .unwrap();
        (Fixture::build_under(dir, &source, Some(launch)).unwrap(), invocation)
    }

    fn run_in(
        fixture: &Fixture,
        document: &InvocationContext,
    ) -> (TaskOutcome, Vec<String>, Vec<String>) {
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["ran"]);
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.document = Some(document);
        let outcome = fixture.execute(&wiring);
        let setup = recorder
            .events()
            .into_iter()
            .filter(|event| event.contains("setup="))
            .collect();
        (outcome, shell.commands(), setup)
    }

    #[test]
    fn an_unchanged_map_runs_the_approved_text() {
        let launch = map("one", "x");
        let (fixture, invocation) = approved_under(&launch);

        let document = invocation.enter_document(map("one", "x"));
        let (outcome, commands, setup) = run_in(&fixture, &document);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(commands, vec!["echo run=one".to_string()]);
        assert_eq!(setup.len(), 1, "setup ran its approved command once: {setup:?}");
    }

    #[test]
    fn a_changed_map_that_leaves_the_text_identical_runs_it() {
        let (fixture, invocation) = approved_under(&map("one", "x"));

        let document = invocation.enter_document(map("one", "changed"));
        let (outcome, commands, setup) = run_in(&fixture, &document);

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(commands, vec!["echo run=one".to_string()]);
        assert_eq!(setup.len(), 1, "{setup:?}");
    }

    #[test]
    fn a_changed_map_that_changes_the_text_is_refused_before_anything_runs() {
        let (fixture, invocation) = approved_under(&map("one", "x"));

        let document = invocation.enter_document(map("two", "x"));
        let (outcome, commands, setup) = run_in(&fixture, &document);

        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(commands.is_empty(), "the primary command must not run: {commands:?}");
        assert!(setup.is_empty(), "setup must not run either: {setup:?}");
        let error = outcome.error.expect("a refusal diagnostic");
        let message = error.message();
        for expected in [
            format!("echo setup={{{{ env.{PROBE} }}}}"),
            "echo setup=one".to_string(),
            "echo setup=two".to_string(),
        ] {
            assert!(message.contains(&expected), "`{expected}` missing from: {message}");
        }
        assert_eq!(error.stage, TaskStage::Setup, "the first command that would run is named");

        // The full diagnostic names the variable whose change moved the text;
        // the concise `err.message` above is clamped before it.
        let primary = fixture
            .task()
            .preflight_approvals
            .iter()
            .find(|approval| approval.stage() == TaskStage::Primary)
            .expect("the primary command interpolates");
        match primary.verify(document.document_environment(), &Default::default()) {
            Err(CompositionError::SequenceShellApprovalChanged {
                command,
                approved,
                resolved,
                changed,
                ..
            }) => {
                assert_eq!(command, format!("echo run={{{{ env.{PROBE} }}}}"));
                assert_eq!((approved.as_str(), resolved.as_str()), ("echo run=one", "echo run=two"));
                assert_eq!(changed, [PROBE]);
            }
            other => panic!("expected SequenceShellApprovalChanged, got {other:?}"),
        }
    }

    /// Without a document view the task runs the approved text as before:
    /// the check belongs to callers that enter documents.
    #[test]
    fn a_task_with_no_document_view_runs_the_approved_text() {
        let (fixture, _) = approved_under(&map("one", "x"));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["ran"]);

        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));

        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.commands(), vec!["echo run=one".to_string()]);
    }
}

// -- the step barrier: late values -------------------------------------------

mod late_values {
    use super::*;
    use crate::composition::sequence::preflight::resolve_task_late_values;
    use darkmatter::markdown::compose::expression::ExpressionError;

    /// A two-step sequence whose second step runs `setup-command` and then a
    /// shell command reading `late`.
    fn fixture(late: &str, outputs: Value) -> Fixture {
        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "earlier", "shell": "earlier-command" },
                    {
                        "name": "reader",
                        "setup": [{ "shell": "setup-command" }],
                        "shell": format!("primary {{{{ {late} }}}}"),
                    },
                ]),
            )],
        );
        let mut fixture = Fixture::build(dir, &source).unwrap();
        // The state the second step reads: the first step's output committed.
        let mut lookup: Map<String, Value> =
            fixture.frontmatter.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        lookup.insert("seq".to_string(), json!({"outputs": outputs}));
        fixture.state = EffectiveStateBuilder::new()
            .with_frontmatter(lookup)
            .with_context(fixture.state.context().clone())
            .with_allow_ctx_override(true)
            .build()
            .unwrap();
        fixture
    }

    fn runtime_with(entry: &str) -> Arc<RuntimeState> {
        let runtime = Arc::new(RuntimeState::new());
        runtime.append_output_entry(Value::String(entry.to_string()));
        runtime
    }

    /// A late value that is `null` when the step is reached fails the step
    /// before any of its commands runs — not even the setup command before
    /// it — and the earlier step's output stands.
    #[test]
    fn a_missing_late_value_fails_the_step_before_any_of_its_commands_runs() {
        let fixture = fixture("seq.outputs[3]", json!(["earlier"]));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["never"]);
        let runtime = runtime_with("earlier");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);

        let outcome = fixture.execute_step(1, &wiring);

        assert_eq!(outcome.status, TaskStatus::Failed);
        let error = outcome.error.as_ref().unwrap();
        assert_eq!(error.info.variant, "SequenceShellLateValue", "{error:?}");
        assert!(error.message().contains("seq.outputs[3]") && error.message().contains("missing"), "{}", error.message());
        assert!(recorder.events().is_empty(), "the setup command ran: {:?}", recorder.events());
        assert!(shell.commands().is_empty(), "the primary command ran: {:?}", shell.commands());
        assert_eq!(runtime.snapshot().outputs, vec![json!("earlier")], "earlier effects stand");
    }

    /// A late value that cannot be one argument fails the same way, and the
    /// failure never shows the value.
    #[test]
    fn an_invalid_late_value_fails_the_step_without_showing_it() {
        let fixture = fixture("last(seq.outputs)", json!([["hidden-value"]]));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["never"]);

        let outcome = fixture.execute_step(1, &Wiring::new(&recorder, &shell));

        assert_eq!(outcome.status, TaskStatus::Failed);
        let error = outcome.error.as_ref().unwrap();
        assert_eq!(error.info.variant, "SequenceShellLateValue");
        assert!(!format!("{error:?}").contains("hidden-value"), "{error:?}");
        assert!(recorder.events().is_empty() && shell.commands().is_empty());
    }

    /// A present late value passes the barrier, which keeps it for template
    /// dispatch by site and hole.
    #[test]
    fn a_present_late_value_is_kept_for_its_site() {
        let fixture = fixture("last(seq.outputs)", json!(["earlier", "dist"]));
        let task = fixture.task_at(1);
        let evaluate = |expression: &str| -> Result<Value, ExpressionError> {
            assert_eq!(expression, "last(seq.outputs)", "only late placeholders are read");
            Ok(json!("dist"))
        };
        let values = resolve_task_late_values(task, &evaluate).unwrap();
        assert_eq!(values.site("primary[0]").and_then(|site| site.get(0)), Some("dist"));
        assert!(values.site("setup[0]").is_none(), "a site with no placeholder has no late values");
    }

    /// A late command runs its filled argv and commits its output.
    #[test]
    fn a_late_command_that_passes_the_barrier_runs_its_filled_arguments() {
        let fixture = fixture("last(seq.outputs)", json!(["earlier", "dist"]));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["never"]);

        let runtime = runtime_with("dist");
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute_step(1, &wiring);

        assert_eq!(outcome.status, TaskStatus::Succeeded, "{outcome:?}");
        assert_eq!(shell.commands(), vec!["primary dist"]);
        assert_eq!(outcome.stdout, "never");
        assert_eq!(recorder.events(), vec!["stack-shell:setup-command"]);
    }
    #[test]
    fn discovery_without_shape_authorization_cannot_run_a_template() {
        let fixture = fixture("seq.outputs[3]", json!(["dist"]));
        fixture.graph.record_shell_authorization(Default::default(), crate::harness::CapturedPermissions::Absent);
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let outcome = fixture.execute_step(1, &Wiring::new(&recorder, &shell));
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(failure_message(&outcome).contains("not approved"), "{outcome:?}");
        assert!(recorder.events().is_empty() && shell.commands().is_empty());
    }

    #[test]
    fn an_ordinary_hole_reads_setup_mutations_at_command_entry() {
        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(dir.path(), "seq.yaml", &[
            ("x", json!("original")),
            ("sequence", json!([
                { "name": "earlier", "shell": "earlier" },
                { "name": "later", "setup": [{ "set": { "x": "changed value" } }], "shell": "primary {{ x }}" }
            ])),
        ]);
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["result"]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute_step(1, &wiring);
        assert!(outcome.succeeded(), "{outcome:?}");
        assert_eq!(shell.commands(), ["primary changed value"]);
        assert_eq!(runtime.snapshot().mutations.get("x"), Some(&json!("changed value")));
        assert_eq!(runtime.snapshot().outputs, [json!("result")]);
    }

    #[test]
    fn a_blacklisted_later_segment_prevents_the_entire_chain() {
        let dir = TempDir::new().unwrap();
        let source = write_sequence_fixture(dir.path(), "seq.yaml", &[
            ("action", json!("status")),
            ("sequence", json!([
                { "name": "earlier", "shell": "earlier" },
                { "name": "later", "shell": "primary safe && git {{ action }}" }
            ])),
        ]);
        let fixture = Fixture::build(dir, &source).unwrap();
        let runtime = Arc::new(RuntimeState::new());
        runtime.set(&fixture.engine, "action", json!("reset"), &fixture.frontmatter).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute_step(1, &wiring);
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(failure_message(&outcome).to_ascii_lowercase().contains("blacklist"), "{outcome:?}");
        assert!(shell.commands().is_empty());
        assert!(runtime.snapshot().outputs.is_empty());
    }

}

mod container_group_contract {
    use super::*;

    #[test]
    fn default_fail_fast_withholds_mutations_outputs_and_unadmitted_legs() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "atomic", "max_parallel": 1,
            "tasks": [
                {"name": "failed", "sequence": [{"name": "work", "shell": "bad"}],
                    "initialize": [{"set": {"leaked": true}}]},
                {"name": "unadmitted", "shell": "never"}
            ]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default().stdout_for("bad", "partial").failing("bad");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(!outcome.output_committed);
        assert_eq!(runtime.outputs_value(), json!([]));
        assert!(runtime.snapshot().mutations.iter().all(|(key, _)| key != "leaked"));
        assert_eq!(shell.commands(), vec!["bad"]);
    }

    #[test]
    fn concurrent_legs_obey_cap_and_merge_declaration_order_without_shared_state() {
        #[derive(Default)]
        struct BarrierShell {
            counters: Mutex<(usize, usize, usize)>,
            changed: std::sync::Condvar,
            runtime: Arc<RuntimeState>,
        }
        impl TaskShellRunner for BarrierShell {
            fn run(&self, command: &str, _timeout: Duration, _interrupt: Option<&AtomicBool>,
                _live: Option<&Arc<TaskLiveOutput>>) -> Result<ShellCommandOutput, TaskShellError>
            {
                assert!(self.runtime.snapshot().mutations.is_empty(), "leg state escaped before group finalization");
                let mut counts = self.counters.lock().unwrap();
                counts.0 += 1; counts.1 += 1; counts.2 = counts.2.max(counts.1);
                let pair = counts.0.div_ceil(2) * 2;
                self.changed.notify_all();
                let (mut counts, timeout) = self.changed.wait_timeout_while(counts,
                    Duration::from_secs(2), |counts| counts.0 < pair).unwrap();
                assert!(!timeout.timed_out(), "max_parallel failed to admit the second leg");
                counts.1 -= 1;
                Ok(ShellCommandOutput { stdout: command.to_string(), exit_code: 0,
                    timed_out: false, interrupted: false, runaway: None })
            }
        }
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "concurrent", "max_parallel": 2,
            "tasks": [
                {"name": "a", "sequence": [{"name": "work", "shell": "a"}], "initialize": [{"set": {"marker": "a"}}]},
                {"name": "b", "sequence": [{"name": "work", "shell": "b"}], "initialize": [{"set": {"marker": "b"}}]},
                {"name": "c", "sequence": [{"name": "work", "shell": "c"}], "initialize": [{"set": {"marker": "c"}}]},
                {"name": "d", "sequence": [{"name": "work", "shell": "d"}], "initialize": [{"set": {"marker": "d"}}]}
            ]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let fake = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let shell = BarrierShell { runtime: runtime.clone(), ..Default::default() };
        let mut wiring = Wiring::new(&recorder, &fake);
        wiring.runtime = Some(&runtime); wiring.shell = &shell;
        let outcome = fixture.execute(&wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.counters.lock().unwrap().2, 2);
        assert_eq!(runtime.outputs_value(), json!([{"a":["a"], "b":["b"], "c":["c"], "d":["d"]}]));
        assert_eq!(runtime.snapshot().mutations.get("marker"), Some(&json!("d")));
        assert_eq!(outcome.group_tasks.iter().map(|leg| leg.name.as_str()).collect::<Vec<_>>(), vec!["a", "b", "c", "d"]);
    }

    #[test]
    fn initialize_skip_runs_no_children_or_finalize_and_records_skipped_leg() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "outer", "success": [{"info": "outcome={{ group.legs.skipped.outcome }}"}],
            "tasks": [{"name": "skipped", "group": {
                "name": "inner", "initialize": ["skip"],
                "start": [{"info": "must not start"}],
                "finalize": [{"info": "must not finalize"}],
                "tasks": [{"name": "never", "shell": "never"}]
            }}]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert!(shell.commands().is_empty());
        assert_eq!(recorder.events(), vec!["info:outcome=skipped"]);
        assert_eq!(runtime.outputs_value(), json!([{"skipped":null}]));
    }

    #[test]
    fn retry_restarts_legs_without_intermediate_finalize_or_duplicate_result() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "retrying",
            "initialize": [{"info": "initialize"}],
            "start": [{"info": "start={{ length(group.failed) }}"}],
            "failure": [{"info": "failure={{ as_csv(group.failed) }}"},
                {"retry": {"max_attempts": 1, "with": {"retry_data": {"number": 7}}}}],
            "success": [{"info": "success={{ retry_data.number }}"}],
            "finalize": [{"info": "finalize"}],
            "tasks": [{"name": "leg", "shell": "attempt"}]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![
            ShellCommandOutput { stdout: "discarded".into(), exit_code: 1,
                timed_out: false, interrupted: false, runaway: None },
            ShellCommandOutput { stdout: "retained".into(), exit_code: 0,
                timed_out: false, interrupted: false, runaway: None },
        ]);
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(recorder.events(), vec!["info:initialize", "info:start=0", "info:failure=leg",
            "info:start=0", "info:success=7", "info:finalize"]);
        assert_eq!(runtime.outputs_value(), json!([{"leg": "retained"}]));
        assert_eq!(runtime.snapshot().mutations.get("retry_data"), Some(&json!({"number":7})));
    }

    #[test]
    fn group_events_see_settled_summaries_and_finalize_before_publication() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "summary", "fail_fast": false, "max_parallel": 1,
            "initialize": [{"info": "initialize"}],
            "start": [{"info": "start={{ length(group.failed) }}"}],
            "success": [{"info": "failed={{ as_csv(group.failed) }};good={{ as_csv(group.succeeded) }}"}],
            "finalize": [{"info": "finalize={{ group.legs.bad.output }}"}],
            "tasks": [{"name": "bad", "shell": "bad"}, {"name": "good", "shell": "good"}]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default().stdout_for("bad", "partial").failing("bad")
            .stdout_for("good", "answer");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(recorder.events(), vec!["info:initialize", "info:start=0", "info:failed=bad;good=good", "info:finalize=partial"]);
        assert_eq!(runtime.outputs_value(), json!([{"bad":"partial", "good":"answer"}]));
    }

    #[test]
    fn group_finalize_error_discards_leg_mutations_and_result() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "atomic", "finalize": [{"error": "finalization failed"}],
            "tasks": [{"name": "writer", "side_effect": {"set": {"leaked": true}}}]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert_eq!(runtime.outputs_value(), json!([]));
        assert!(runtime.snapshot().mutations.is_empty());
    }

    #[test]
    fn tolerated_failed_legs_merge_mutations_and_publish_native_named_results() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name": "container", "group": {
            "name": "tolerated", "fail_fast": false, "max_parallel": 1,
            "tasks": [
                {"name": "failed", "sequence": [{"name": "work", "shell": "bad"}],
                    "initialize": [{"set": {"marker": "failed-write"}}]},
                {"name": "good", "sequence": [{"name": "work", "shell": "good"}],
                    "initialize": [{"set": {"other": 7}}]}
            ]
        }}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default().stdout_for("bad", "partial").failing("bad")
            .stdout_for("good", "answer");
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell);
        wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(runtime.outputs_value(), json!([{"failed":[], "good":["answer"]}]));
        let mutations: Map<String, Value> = runtime.snapshot().mutations.into_iter().collect();
        assert_eq!(mutations.get("marker"), Some(&json!("failed-write")));
        assert_eq!(mutations.get("other"), Some(&json!(7)));
    }
}

mod nested_sequences {
    use super::*;

    #[test]
    fn child_results_are_native_and_parent_position_is_restored() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":[
            {"name":"child","shell":"first"},
            {"name":"child","sequence":[{"name":"leaf","shell":"second"}]}
        ]}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["one", "two"]);
        let runtime = Arc::new(RuntimeState::new());
        let outer = json!({"name":"outer","index":7,"count":9,"run_id":"shared-run"});
        runtime.set_sequence_binding(outer.clone());
        runtime.append_output("before");
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert!(outcome.succeeded(), "{:?}", outcome.error);
        assert_eq!(outcome.result, json!(["one", ["two"]]));
        assert_eq!(runtime.outputs_value(), json!(["before", ["one", ["two"]]]));
        let restored = runtime.sequence_value();
        assert_eq!(restored["name"], outer["name"]);
        assert_eq!(restored["index"], 7);
        assert_eq!(restored["run_id"], "shared-run");
    }

    #[test]
    fn nested_prompt_observes_shared_run_and_shallow_neighbors() {
        let dir = TempDir::new().unwrap();
        write_source(dir.path(), "prompt.md", &[], "Prompt.");
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":[
            {"name":"same","prompt":"prompt.md"}, {"name":"same","prompt":"prompt.md"}
        ]}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("answer");
        let runtime = Arc::new(RuntimeState::new());
        runtime.set_sequence_binding(json!({"run_id":"outer-invocation"}));
        let outcome = fixture.execute(&Wiring { prompt: &prompt, runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert!(outcome.succeeded(), "{:?}", outcome.error);
        let requests = prompt.requests.lock().unwrap();
        let first = requests[0].set_overrides.sequence_value().unwrap();
        let second = requests[1].set_overrides.sequence_value().unwrap();
        assert_eq!(first["run_id"], "outer-invocation");
        assert_eq!(second["run_id"], "outer-invocation");
        assert_eq!(first["index"], 1);
        assert_eq!(second["index"], 2);
        assert_eq!(second["count"], 2);
        assert_eq!(first["next"]["id"], "same-2");
        assert_eq!(second["previous"]["id"], "same");
        assert!(first["next"].get("next").is_none());
        assert!(second["previous"].get("previous").is_none());
        assert_eq!(first["outputs"], json!([]));
        assert_eq!(second["outputs"], json!(["answer"]));
    }

    #[test]
    fn referenced_markdown_body_step_has_no_document_lifecycle() {
        let dir = TempDir::new().unwrap();
        write_source(dir.path(), "inner.md", &[
            ("sequence", json!([{"name":"body"}])),
            ("start", json!([{"notify":"container-start"}])),
        ], "Nested document body.");
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":"inner.md"}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let prompt = FakePrompt::succeeding("composed-body");
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { prompt: &prompt, runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert!(outcome.succeeded(), "{:?}", outcome.error);
        assert_eq!(outcome.result, json!(["composed-body"]));
        assert!(prompt.last().body_only);
        assert_eq!(recorder.events().iter().filter(|event| event.as_str() == "notify:container-start").count(), 1);
    }

    #[test]
    fn retry_clears_child_outputs_and_finalizes_once_before_publication() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":[
            {"name":"first","shell":"first"}, {"name":"second","shell":"second"}
        ], "initialize":[{"notify":"initialize"}], "start":[{"notify":"start"}],
           "failure":[{"notify":"failure"},{"retry":{"max_attempts":1,"with":{"retry_value":7}}}],
           "success":[{"notify":"success {{ retry_value }}"}], "finalize":[{"notify":"finalize"}]}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![
            ShellCommandOutput { stdout:"discarded".into(), exit_code:0, timed_out:false, interrupted:false, runaway:None },
            ShellCommandOutput { stdout:"failed".into(), exit_code:1, timed_out:false, interrupted:false, runaway:None },
            ShellCommandOutput { stdout:"kept-first".into(), exit_code:0, timed_out:false, interrupted:false, runaway:None },
            ShellCommandOutput { stdout:"kept-second".into(), exit_code:0, timed_out:false, interrupted:false, runaway:None },
        ]);
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert!(outcome.succeeded(), "{:?}", outcome.error);
        assert_eq!(outcome.result, json!(["kept-first","kept-second"]));
        assert_eq!(runtime.outputs_value(), json!([["kept-first","kept-second"]]));
        assert_eq!(runtime.snapshot().mutations.get("retry_value"), Some(&json!(7)));
        assert_eq!(recorder.events(), ["notify:initialize","notify:start","notify:failure","notify:start","notify:success 7","notify:finalize"]);
    }

    #[test]
    fn finalize_failure_discards_nested_native_result() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":[
            {"name":"child","shell":"child"}
        ], "finalize":[{"shell":"cleanup"}]}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        recorder.fail_stack_shell();
        let shell = FakeTaskShell::with_stdout(&["unpublished"]);
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(!outcome.output_committed);
        assert_eq!(runtime.outputs_value(), json!([]));
        assert!(outcome.error.unwrap().message().contains("cleanup"));
    }

    #[test]
    fn container_proxy_cycle_returns_a_typed_failure() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "a.yaml", &json!({"sequence":[],"initialize":[{"proxy":"b.yaml"}]}));
        write_yaml(dir.path(), "b.yaml", &json!({"sequence":[],"initialize":[{"proxy":"a.yaml"}]}));
        let source = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"a","sequence":"a.yaml"}, {"name":"b","sequence":"b.yaml"}
        ]))]);
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(failure_message(&outcome).contains("forms a cycle"), "{}", failure_message(&outcome));
        assert_eq!(runtime.outputs_value(), json!([]));
    }

    #[test]
    fn container_proxy_cycle_crossing_group_thread_returns_a_typed_failure() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "a.yaml", &json!({"sequence":[],"initialize":[{"proxy":"b.yaml"}]}));
        write_yaml(dir.path(), "b.yaml", &json!({"sequence":[{"name":"parallel","group":{"tasks":[{"name":"leg","sequence":[],"initialize":[{"proxy":"a.yaml"}]}]}}]}));
        let source = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"a","sequence":"a.yaml"}, {"name":"b","sequence":"b.yaml"}
        ]))]);
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(failure_message(&outcome).contains("forms a cycle"), "{}", failure_message(&outcome));
        assert_eq!(runtime.outputs_value(), json!([]));
    }

    #[test]
    fn changed_nested_source_refuses_new_commands_before_start() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "inner.yaml", &json!({"sequence":[{"name":"child","shell":"approved"}]}));
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":"inner.yaml"}));
        let fixture = Fixture::build(dir, &source).unwrap();
        write_yaml(fixture._dir.path(), "inner.yaml", &json!({"sequence":[{"name":"child","shell":"unapproved"}]}));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_stdout(&["must not run"]);
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(outcome.error.unwrap().message().contains("approval closed"));
        assert!(shell.commands().is_empty());
        assert_eq!(runtime.outputs_value(), json!([]));
    }

    #[test]
    fn changed_nested_source_keeps_the_discovered_children() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "inner.yaml", &json!({"sequence":[{"name":"child","shell":"approved"}]}));
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":"inner.yaml"}));
        let fixture = Fixture::build(dir, &source).unwrap();
        write_yaml(fixture._dir.path(), "inner.yaml", &json!({"sequence":[
            {"name":"added","shell":"approved"}, {"name":"child","shell":"approved"}
        ]}));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default().stdout_for("approved", "ran");
        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(shell.commands(), ["approved"]);
        assert_eq!(outcome.result, json!(["ran"]));
    }

    #[test]
    fn empty_sequence_returns_an_empty_native_array() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":[]}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert!(outcome.succeeded(), "{:?}", outcome.error);
        assert_eq!(outcome.result, json!([]));
        assert_eq!(runtime.outputs_value(), json!([[]]));
    }

    #[test]
    fn failure_stops_nested_sequence_and_publishes_nothing() {
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), json!({"name":"outer","sequence":[
            {"name":"first","shell":"first"}, {"name":"later","shell":"must-not-run"}
        ]}));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let shell = FakeTaskShell::with_results(vec![ShellCommandOutput { stdout:"partial".into(), exit_code:1, timed_out:false, interrupted:false, runaway:None }]);
        let runtime = Arc::new(RuntimeState::new());
        runtime.append_output("before");
        let outcome = fixture.execute(&Wiring { runtime: Some(&runtime), ..Wiring::new(&recorder, &shell) });
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(!outcome.output_committed);
        assert_eq!(runtime.outputs_value(), json!(["before"]));
        assert_eq!(shell.commands(), ["first"]);
    }
}

mod group_preparation_contract {
    use super::*;

    macro_rules! refused_preparation {
        ($name:ident, $replacement:expr, $message:literal) => {
            #[test]
            fn $name() {
                let dir = TempDir::new().unwrap();
                fs::write(dir.path().join("target.md"), "---\ntitle: target\n---\nBody.").unwrap();
                let group = json!({"name":"inline",
                    "start":[{"info":"must not start"}], "blocked":[{"info":"blocked"}],
                    "finalize":[{"info":"finalize"}], "tasks":[{"name":"leg","shell":"approved"}]});
                let source = one_step_source(dir.path(), json!({"name":"container","group":group.clone()}));
                let fixture = Fixture::build(dir, &source).unwrap();
                let mut changed = group;
                let replacement: Value = $replacement;
                for (key, value) in replacement.as_object().unwrap() { changed[key] = value.clone(); }
                one_step_source(fixture._dir.path(), json!({"name":"container","group":changed}));
                let recorder = Recorder::default();
                let shell = FakeTaskShell::default();
                let prompt = FakePrompt::succeeding("must not run");
                let runtime = Arc::new(RuntimeState::new());
                let mut wiring = Wiring::new(&recorder, &shell);
                wiring.runtime = Some(&runtime); wiring.prompt = &prompt;
                let outcome = fixture.execute(&wiring);
                assert_eq!(outcome.status, TaskStatus::Failed);
                assert!(failure_message(&outcome).contains($message), "{}", failure_message(&outcome));
                assert_eq!(recorder.events(), vec!["info:blocked", "info:finalize"]);
                assert!(shell.commands().is_empty());
                assert!(prompt.requests.lock().unwrap().is_empty());
                assert_eq!(runtime.outputs_value(), json!([]));
            }
        };
    }
    refused_preparation!(new_child_template_is_refused,
        json!({"tasks":[{"name":"leg","shell":"echo {{ seq.index }}"}]}),
        "introduced a template after sequence approval closed");
    refused_preparation!(new_container_event_command_is_refused,
        json!({"success":[{"shell":"unapproved-cleanup"}]}),
        "introduced a command after sequence approval closed");
    refused_preparation!(new_container_event_template_is_refused,
        json!({"success":[{"shell":"echo {{ seq.outputs }}"}]}),
        "introduced a template after sequence approval closed");
    refused_preparation!(new_prompt_target_is_refused,
        json!({"tasks":[{"name":"leg","prompt":"target.md"}]}), "unapproved prompt document");
    refused_preparation!(malformed_reread_runs_cleanup_without_start_or_publication,
        json!({"variables":null}), "`variables` must be an object");

    #[test]
    fn retry_rereads_source_without_repeating_initialize() {
        struct RewritingShell { directory: PathBuf, calls: std::sync::atomic::AtomicUsize }
        fn step(label: &str) -> Value {
            json!({"name":"container", "group":{"name":"retrying",
                "variables":{"label":label},
                "initialize":[{"info":"initialize"},{"set":{"retained":7}}],
                "start":[{"info":"start={{ group.label }}:{{ retained }}"}],
                "failure":[{"info":"failure"},{"retry":{"max_attempts":1}}],
                "success":[{"info":"success"}], "finalize":[{"info":"finalize"}],
                "tasks":[{"name":"leg","shell":"attempt"}]}})
        }
        impl TaskShellRunner for RewritingShell {
            fn run(&self, _command: &str, _timeout: Duration, _interrupt: Option<&AtomicBool>,
                _live: Option<&Arc<TaskLiveOutput>>) -> Result<ShellCommandOutput, TaskShellError>
            {
                let first = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
                if first { one_step_source(&self.directory, step("new")); }
                Ok(ShellCommandOutput { stdout: if first {"discarded"} else {"retained"}.into(),
                    exit_code: if first {1} else {0}, timed_out:false, interrupted:false, runaway:None })
            }
        }
        let dir = TempDir::new().unwrap();
        let source = one_step_source(dir.path(), step("old"));
        let fixture = Fixture::build(dir, &source).unwrap();
        let recorder = Recorder::default();
        let fake = FakeTaskShell::default();
        let shell = RewritingShell { directory:fixture._dir.path().to_path_buf(), calls:Default::default() };
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &fake); wiring.shell = &shell; wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(recorder.events(), vec!["info:initialize", "info:start=old:7", "info:failure",
            "info:start=new:7", "info:success", "info:finalize"]);
        assert_eq!(runtime.outputs_value(), json!([{"leg":"retained"}]));
        assert_eq!(runtime.snapshot().mutations.get("retained"), Some(&json!(7)));
    }

    #[test]
    fn inline_group_rereads_variables_and_lifecycle_after_initial_audit() {
        let dir = TempDir::new().unwrap();
        let group = |label: &str| json!({"name":"inline", "variables":{"label":label},
            "start":[{"info":format!("start-{label}={{{{ group.label }}}}")}],
            "tasks":[{"name":"leg","shell":"approved"}]});
        let source = one_step_source(dir.path(), json!({"name":"container","group":group("old")}));
        let fixture = Fixture::build(dir, &source).unwrap();
        one_step_source(fixture._dir.path(), json!({"name":"container","group":group("new")}));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default().stdout_for("approved", "answer");
        let outcome = fixture.execute(&Wiring::new(&recorder, &shell));
        assert!(outcome.succeeded(), "{}", failure_message(&outcome));
        assert_eq!(recorder.events(), vec!["info:start-new=new"]);
        assert_eq!(outcome.result, json!({"leg":"answer"}));
    }

    macro_rules! external_source {
        ($name:ident, $catalog:expr) => {
            #[test]
            fn $name() {
                let dir = TempDir::new().unwrap();
                let path = dir.path().join("group.yaml");
                let document = |label: &str| {
                    let group = json!({"name":"bundle", "variables":{"label":label},
                        "start":[{"info":"value={{ group.label }}"}],
                        "tasks":[{"name":"leg","shell":"approved"}]});
                    if $catalog { json!({"kind":"group-catalog","groups":[group]}) }
                    else { let mut group = group; group["kind"] = json!("group"); group }
                };
                fs::write(&path, serde_json::to_string(&document("old")).unwrap()).unwrap();
                let reference = if $catalog { "bundle@group.yaml" } else { "group.yaml" };
                let source = one_step_source(dir.path(), json!({"name":"container","group":reference}));
                let fixture = Fixture::build(dir, &source).unwrap();
                fs::write(&path, serde_json::to_string(&document("new")).unwrap()).unwrap();
                let recorder = Recorder::default();
                let shell = FakeTaskShell::default().stdout_for("approved", "answer");
                let outcome = fixture.execute(&Wiring::new(&recorder, &shell));
                assert!(outcome.succeeded(), "{}", failure_message(&outcome));
                assert_eq!(recorder.events(), vec!["info:value=new"]);
                assert_eq!(outcome.result, json!({"leg":"answer"}));
            }
        };
    }
    external_source!(external_group_rereads_its_authoring_document, false);
    external_source!(catalog_group_rereads_its_selected_entry, true);

    #[test]
    fn new_child_command_is_blocked_before_start_and_publishes_nothing() {
        let dir = TempDir::new().unwrap();
        let group = |command: &str| json!({"name":"inline",
            "start":[{"info":"must not start"}],
            "blocked":[{"info":"blocked"}], "finalize":[{"info":"finalize"}],
            "tasks":[{"name":"leg","shell":command}]});
        let source = one_step_source(dir.path(), json!({"name":"container","group":group("approved")}));
        let fixture = Fixture::build(dir, &source).unwrap();
        one_step_source(fixture._dir.path(), json!({"name":"container","group":group("new-command")}));
        let recorder = Recorder::default();
        let shell = FakeTaskShell::default();
        let runtime = Arc::new(RuntimeState::new());
        let mut wiring = Wiring::new(&recorder, &shell); wiring.runtime = Some(&runtime);
        let outcome = fixture.execute(&wiring);
        assert_eq!(outcome.status, TaskStatus::Failed);
        assert!(failure_message(&outcome).contains("after sequence approval closed"));
        assert_eq!(recorder.events(), vec!["info:blocked", "info:finalize"]);
        assert!(shell.commands().is_empty());
        assert_eq!(runtime.outputs_value(), json!([]));
    }
}

#[path = "container_regressions.rs"]
mod container_regressions;

#[cfg(feature = "work-counters")]
#[path = "tests/pipeline_spike.rs"]
mod pipeline_spike;

#[cfg(feature = "work-counters")]
#[path = "tests/leg_views.rs"]
mod leg_views;

#[cfg(feature = "work-counters")]
#[path = "tests/container_state.rs"]
mod container_state;

#[cfg(feature = "work-counters")]
#[path = "tests/runtime_projections.rs"]
mod runtime_projections;

#[cfg(feature = "work-counters")]
#[path = "tests/branch_admission.rs"]
mod branch_admission;

#[cfg(feature = "work-counters")]
#[path = "tests/nested_source.rs"]
mod nested_source;

#[path = "tests/referenced_documents.rs"]
mod referenced_documents;

#[path = "tests/group_freshness.rs"]
mod group_freshness;

#[path = "tests/inline_check.rs"]
mod inline_check;

#[path = "tests/stale_admission.rs"]
mod stale_admission;

#[path = "tests/referenced_owner_schema.rs"]
mod referenced_owner_schema;

#[path = "tests/declaration_writes.rs"]
mod declaration_writes;

#[path = "tests/authoring_documents.rs"]
mod authoring_documents;

#[path = "tests/lifecycle_call_form_stamps.rs"]
mod lifecycle_call_form_stamps;
