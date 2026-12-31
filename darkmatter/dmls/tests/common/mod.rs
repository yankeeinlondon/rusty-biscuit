//! Shared in-memory DMLS session fixture for the `l1` integration binary's LSP
//! modules: `lsp_session`, `no_side_effects`, and `suggest_constraint_phase1`.
//!
//! `spec.md` requires DMLS sessions to own bounded cleanup on success, failure,
//! *and* cancellation. Each of those three modules previously carried its own
//! near-duplicate copy of this client driver and only one of them retained the
//! server `JoinHandle` at all, so an assertion failure detached a live server
//! thread. This module is the single implementation of that cleanup contract.
//!
//! Fixture shape originally ported from `iwes/tests/fixture.rs` (Apache-2.0,
//! IWE project).
//!
//! ## Ownership and ordering
//!
//! [`LspFixture`] borrows the [`LspWorkspace`] it serves for its entire life.
//! Because `LspFixture` has a `Drop` impl, dropck makes that shared borrow
//! *strict*: releasing the workspace while a fixture is alive is a compile
//! error, and a fixture declared after its workspace is always dropped first.
//! Fixture teardown therefore provably completes before the workspace directory
//! is deleted. `lsp_session`'s
//! `server_worker_finishes_before_workspace_release_during_unwind` observes
//! that same ordering at runtime, on the failure path.
//!
//! ## Notes
//!
//! The consuming modules use only a subset of this API between them, so the
//! module is blanket `dead_code`-exempt rather than carrying per-item
//! exemptions that would drift as tests change.
#![allow(dead_code)]

pub mod oracle;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use lsp_server::{Connection, Message, Notification, Request, RequestId, Response};
use darkmatter::markdown::compose::RequestSnapshot;
use serde_json::{Value, json};

/// Deadline every request/notification helper gives one protocol message.
///
/// Only a stalled server reaches it. Preparing one host presentation takes
/// several seconds in a debug build and has passed ten on a loaded machine;
/// twenty still reports the stall before the runner's 30 s ceiling.
pub const MESSAGE_BOUND: Duration = Duration::from_secs(20);

/// Deadline for one host presentation, a background job that prepares every
/// type of a registered host and that no protocol message waits for. It takes
/// up to 10 s in a debug build on a loaded Windows runner; with a host's load
/// before it, this still ends inside the runner's 30 s ceiling.
const PRESENTATION_BOUND: Duration = Duration::from_secs(18);

/// Completion bound for the server worker during teardown.
///
/// `JoinHandle` has no timed join, so the bound cannot live on `join()`. It
/// lives on the outcome channel instead: the worker records its completion and
/// sends its outcome as the very last things it does, so *observing the
/// outcome* proves the worker body has finished and makes the following
/// `join()` a formality that cannot block meaningfully.
///
/// The slowest legitimate reason a worker has not returned is that it is
/// finishing one already-accepted request or its startup disk walk. The bound
/// has to stay well under the runner's `terminate-after` ceiling
/// (`.config/nextest.toml`: `slow-timeout = 5s × 6`), because a teardown that
/// outlives the ceiling is killed before it can print the diagnostic that makes
/// the timeout actionable.
pub const SERVER_EXIT_BOUND: Duration = Duration::from_secs(10);

/// An ordered teardown observation, recorded so a failure-path test can assert
/// the ordering rather than infer it from drop-order rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeardownEvent {
    /// The server worker body returned. `workspace_present` is the existence of
    /// the workspace root as observed *from the worker thread* at that instant.
    WorkerFinished { workspace_present: bool },
    /// [`SERVER_EXIT_BOUND`] elapsed with the worker still running, so it was
    /// deliberately detached instead of joined.
    WorkerAbandoned,
    /// The workspace directory has been deleted.
    WorkspaceReleased,
}

/// Shared teardown log. Cloned into the server worker and retained by the
/// workspace, so a test can hold an `Arc` and read the log after both are gone.
#[derive(Debug, Default)]
pub struct TeardownObservations {
    events: Mutex<Vec<TeardownEvent>>,
}

impl TeardownObservations {
    fn record(&self, event: TeardownEvent) {
        self.events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(event);
    }

    pub fn events(&self) -> Vec<TeardownEvent> {
        self.events
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

/// Temporary workspace root for one DMLS session test.
///
/// Deliberately not a bare `tempfile::TempDir`: [`LspFixture`] borrows this
/// value, which is what turns "the server worker is reaped before the workspace
/// is deleted" into a rule the borrow checker enforces.
pub struct LspWorkspace {
    dir: Option<tempfile::TempDir>,
    observations: Arc<TeardownObservations>,
}

impl LspWorkspace {
    pub fn new() -> Self {
        Self {
            dir: Some(tempfile::tempdir().expect("create workspace temp dir")),
            observations: Arc::new(TeardownObservations::default()),
        }
    }

    pub fn path(&self) -> &Path {
        self.dir.as_ref().expect("workspace released").path()
    }

    /// Handle on the teardown log that outlives this workspace.
    pub fn observations(&self) -> Arc<TeardownObservations> {
        Arc::clone(&self.observations)
    }
}

impl Default for LspWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for LspWorkspace {
    fn drop(&mut self) {
        // Delete before recording, so `WorkspaceReleased` means the directory is
        // actually gone rather than merely scheduled for deletion.
        drop(self.dir.take());
        self.observations.record(TeardownEvent::WorkspaceReleased);
    }
}

/// Client-side driver over an in-memory `Connection::memory()` pair.
///
/// Borrows its [`LspWorkspace`] so the server worker is provably reaped before
/// the workspace directory is deleted.
pub struct LspFixture<'workspace> {
    workspace: &'workspace LspWorkspace,
    client: Option<Connection>,
    server_outcome: mpsc::Receiver<Result<(), String>>,
    server_thread: Option<std::thread::JoinHandle<()>>,
    observations: Arc<TeardownObservations>,
    /// Whether the `shutdown` request completed before teardown. A cancelled
    /// session sends `exit` without it, which DMLS legitimately reports as an
    /// error outcome; only a session that *did* handshake owes a clean exit.
    clean_shutdown: bool,
    next_id: i32,
    /// Server → client notifications buffered while awaiting a response (the
    /// server pushes `publishDiagnostics` out-of-band).
    notifications: Vec<Notification>,
    /// Server → client requests buffered while awaiting a response (the server
    /// pushes `workspace/semanticTokens/refresh`, progress-create, and watcher
    /// registrations fire-and-forget).
    server_requests: Vec<Request>,
    /// Startup events the server reports once each background result is
    /// installed ([`dmls::StartupHooks::observer`]).
    startup_events: crossbeam_channel::Receiver<dmls::StartupEvent>,
    /// Holds the file-list walk until dropped or sent to, for a fixture
    /// started with [`LspFixture::start_with_file_list_gate`].
    file_list_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each index build round's results until sent to (one round
    /// per message) or dropped, for a fixture started with
    /// [`LspFixture::start_with_index_round_gate`].
    index_round_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each trigger-registry job until sent to (one job per message)
    /// or dropped, for a fixture started with
    /// [`LspFixture::start_with_registry_gate`].
    registry_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each workspace-pass probe until sent to (one probe per message)
    /// or dropped, for a fixture started with
    /// [`LspFixture::start_with_registry_probe_gate`].
    registry_probe_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each startup-phase probe until sent to (one probe per message)
    /// or dropped, for a fixture started with
    /// [`LspFixture::start_with_startup_probe_gate`].
    startup_probe_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each schema-slot job until sent to (one job per message) or
    /// dropped, for a fixture started with
    /// [`LspFixture::start_with_slot_gate`].
    slot_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each symbol index refresh until sent to (one refresh per
    /// message) or dropped, for a fixture started with
    /// [`LspFixture::start_with_symbol_gate`].
    symbol_gate: Option<crossbeam_channel::Sender<()>>,
    /// Holds each host presentation until sent to (one per message) or
    /// dropped, for a fixture started with
    /// [`LspFixture::start_with_presentation_gate`].
    presentation_gate: Option<crossbeam_channel::Sender<()>>,
    /// Blocks dispatch at each [`LspFixture::hold_inbox`] until sent to (one
    /// hold per message) or dropped, for a fixture started with
    /// [`LspFixture::start_with_inbox_gate`].
    inbox_gate: Option<crossbeam_channel::Sender<()>>,
    /// The last token [`LspFixture::barrier`] sent.
    last_barrier: u64,
    /// Responses that arrived while a barrier buffered messages, for
    /// [`LspFixture::expect_response`].
    responses: Vec<Response>,
    /// The last [`dmls::StartupEvent::RegistryJobsOutstanding`] count seen.
    registry_jobs: usize,
    /// The last [`dmls::StartupEvent::PresentationJobsOutstanding`] count
    /// seen.
    presentation_jobs: usize,
}

impl<'workspace> LspFixture<'workspace> {
    pub fn start(workspace: &'workspace LspWorkspace) -> Self {
        Self::start_with_worker_epilogue_delay(workspace, Duration::ZERO)
    }

    /// The snapshot every session gets unless a test supplies its own: the
    /// workspace as request directory, a fixture `HOME` inside it, and an
    /// empty environment, so no test reads the developer's home or variables.
    pub fn fixture_snapshot(workspace: &LspWorkspace) -> RequestSnapshot {
        RequestSnapshot::new(workspace.path())
            .with_home(Some(workspace.path().join("home")))
    }

    /// Like [`LspFixture::start`], with the server's request snapshot (its
    /// `HOME`, environment, and extra `@` roots) supplied by the test.
    pub fn start_with_snapshot(
        workspace: &'workspace LspWorkspace,
        snapshot: RequestSnapshot,
    ) -> Self {
        Self::spawn(workspace, Duration::ZERO, snapshot)
    }

    /// [`LspFixture::start_with_snapshot`] on a server that prepares no host
    /// presentation, which takes about as long as loading the host. For a
    /// test of diagnostics or classified errors, which none changes; hover
    /// and completion show a host's types by name.
    pub fn start_unpresented(workspace: &'workspace LspWorkspace, snapshot: RequestSnapshot) -> Self {
        let hooks = dmls::StartupHooks { skip_presentations: true, ..dmls::StartupHooks::default() };
        Self::spawn_with_all_hooks(workspace, Duration::ZERO, snapshot, hooks)
    }

    /// Like [`LspFixture::start`], but the worker waits `epilogue_delay` after
    /// `run_server` returns and before it records completion and publishes its
    /// outcome.
    ///
    /// This exists so a failure-path test can distinguish "teardown waited for
    /// the worker" from "teardown happened to outrun a worker that was about to
    /// finish anyway". With a zero delay both look identical; with a non-zero
    /// one, only a teardown that genuinely blocks on the outcome can still
    /// observe the workspace intact. Every ordinary test uses `Duration::ZERO`
    /// and pays nothing.
    pub fn start_with_worker_epilogue_delay(
        workspace: &'workspace LspWorkspace,
        epilogue_delay: Duration,
    ) -> Self {
        Self::spawn(workspace, epilogue_delay, Self::fixture_snapshot(workspace))
    }

    /// Like [`LspFixture::start`], but the server's workspace file-list walk
    /// waits until [`LspFixture::release_file_list`], so a test can observe
    /// the server before the list is ready. Initialize it with
    /// [`LspFixture::initialize_unlisted`].
    pub fn start_with_file_list_gate(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::bounded(1);
        let mut fixture = Self::spawn_with_gate(
            workspace,
            Duration::ZERO,
            Self::fixture_snapshot(workspace),
            Some(gate_rx),
        );
        fixture.file_list_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start`], but each index build round, once its
    /// store pass has read its files, waits for [`LspFixture::release_index_round`]
    /// (or [`LspFixture::open_index_round_gate`]) before the server reconciles
    /// it, so a test can change the workspace while the round's reading is
    /// stale.
    pub fn start_with_index_round_gate(workspace: &'workspace LspWorkspace) -> Self {
        Self::start_with_index_round_gate_and_snapshot(workspace, Self::fixture_snapshot(workspace))
    }

    /// [`LspFixture::start_with_index_round_gate`] with the server's request
    /// snapshot supplied by the test.
    pub fn start_with_index_round_gate_and_snapshot(
        workspace: &'workspace LspWorkspace,
        snapshot: RequestSnapshot,
    ) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let mut fixture = Self::spawn_with_hooks(workspace, Duration::ZERO, snapshot, None, Some(gate_rx));
        fixture.index_round_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start`], but each trigger-registry job the server
    /// queues after startup waits for [`LspFixture::release_registry_job`]
    /// (or [`LspFixture::open_registry_gate`]) before it prepares anything,
    /// so a test can talk to the server while a preparation is held.
    pub fn start_with_registry_gate(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { registry_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.registry_gate = Some(gate_tx);
        fixture
    }

    /// [`LspFixture::start_with_registry_gate`] on a server timed by `clock`,
    /// so a test can advance time while a request is parked on a held job.
    pub fn start_with_registry_gate_and_clock(
        workspace: &'workspace LspWorkspace,
        clock: Arc<dyn dmls::clock::Clock>,
    ) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { registry_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture =
            Self::spawn_with_clock(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks, Some(clock));
        fixture.registry_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start`], on a server timed by `clock` whose changed
    /// host registrations wait the production settle window
    /// ([`REGISTRATION_SETTLE`](dmls::overlay::hosts::REGISTRATION_SETTLE))
    /// before reloading; every other fixture reloads them at once. Advance
    /// `clock` past the window, then make any round trip: the server queues
    /// the due reloads before answering it.
    pub fn start_with_registration_settle(
        workspace: &'workspace LspWorkspace,
        clock: Arc<dyn dmls::clock::Clock>,
    ) -> Self {
        let hooks = dmls::StartupHooks {
            registration_settle: Some(dmls::overlay::hosts::REGISTRATION_SETTLE),
            ..dmls::StartupHooks::default()
        };
        Self::spawn_with_clock(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks, Some(clock))
    }

    /// Like [`LspFixture::start_with_snapshot`], but each schema-slot job
    /// waits for [`LspFixture::release_slot_job`] (or
    /// [`LspFixture::open_slot_gate`]) before it resolves anything, so a test
    /// can talk to the server while a resolution is held.
    pub fn start_with_slot_gate(workspace: &'workspace LspWorkspace, snapshot: RequestSnapshot) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { slot_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, snapshot, hooks);
        fixture.slot_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start_with_snapshot`], but each symbol index
    /// refresh waits for [`LspFixture::release_symbol_refresh`] before it
    /// analyzes anything, so a test can talk to the server while the editor
    /// is answering from a cold or partial index.
    pub fn start_with_symbol_gate(workspace: &'workspace LspWorkspace, snapshot: RequestSnapshot) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { symbol_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, snapshot, hooks);
        fixture.symbol_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start_with_slot_gate`] (without a gate unless
    /// `gated`), with the slot worker answering remote reads from the
    /// transport cache under `cache_root` and the server timed by `clock`
    /// (wall and monotonic time together, for observation expiry). Prepares no
    /// host presentation, as [`LspFixture::start_unpresented`].
    pub fn start_with_slot_options(
        workspace: &'workspace LspWorkspace,
        snapshot: RequestSnapshot,
        gated: bool,
        cache_root: Option<std::path::PathBuf>,
        clock: Option<Arc<dyn dmls::clock::Clock>>,
    ) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks {
            slot_gate: gated.then_some(gate_rx),
            slot_cache_root: cache_root,
            skip_presentations: true,
            ..dmls::StartupHooks::default()
        };
        let mut fixture = Self::spawn_with_clock(workspace, Duration::ZERO, snapshot, hooks, clock);
        fixture.slot_gate = gated.then_some(gate_tx);
        fixture
    }

    /// [`LspFixture::start_with_inbox_gate`], with the slot worker reading
    /// the transport cache under `cache_root` and the server timed by
    /// `clock`, as [`LspFixture::start_with_slot_options`] sets them.
    pub fn start_with_inbox_gate_and_slot_cache(
        workspace: &'workspace LspWorkspace,
        snapshot: RequestSnapshot,
        cache_root: PathBuf,
        clock: Arc<dyn dmls::clock::Clock>,
    ) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks {
            inbox_gate: Some(gate_rx),
            slot_cache_root: Some(cache_root),
            ..dmls::StartupHooks::default()
        };
        let mut fixture = Self::spawn_with_clock(workspace, Duration::ZERO, snapshot, hooks, Some(clock));
        fixture.inbox_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start`], but [`LspFixture::hold_inbox`] blocks the
    /// server's dispatch until [`LspFixture::release_inbox_hold`], so a test
    /// can queue messages the server has read and not reached.
    pub fn start_with_inbox_gate(workspace: &'workspace LspWorkspace) -> Self {
        Self::start_with_inbox_gate_and_hooks(workspace, dmls::StartupHooks::default())
    }

    /// [`LspFixture::start_with_inbox_gate`] on a server timed by `clock`.
    pub fn start_with_inbox_gate_and_clock(
        workspace: &'workspace LspWorkspace,
        clock: Arc<dyn dmls::clock::Clock>,
    ) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { inbox_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture =
            Self::spawn_with_clock(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks, Some(clock));
        fixture.inbox_gate = Some(gate_tx);
        fixture
    }

    /// [`LspFixture::start_with_inbox_gate`] with each trigger-registry job
    /// held too, as [`LspFixture::start_with_registry_gate`] holds it.
    pub fn start_with_inbox_and_registry_gates(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { registry_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::start_with_inbox_gate_and_hooks(workspace, hooks);
        fixture.registry_gate = Some(gate_tx);
        fixture
    }

    /// [`LspFixture::start_with_inbox_gate`] with each index build round
    /// held too, as [`LspFixture::start_with_index_round_gate`] holds it.
    pub fn start_with_inbox_and_index_round_gates(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { index_round_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::start_with_inbox_gate_and_hooks(workspace, hooks);
        fixture.index_round_gate = Some(gate_tx);
        fixture
    }

    fn start_with_inbox_gate_and_hooks(workspace: &'workspace LspWorkspace, mut hooks: dmls::StartupHooks) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        hooks.inbox_gate = Some(gate_rx);
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.inbox_gate = Some(gate_tx);
        fixture
    }

    /// Blocks dispatch once it has handled every message sent so far, and
    /// returns when it is blocked.
    pub fn hold_inbox(&mut self) {
        self.queue_inbox_hold();
        self.wait_for_event(dmls::StartupEvent::InboxHeld);
    }

    /// Queues a hold behind the messages sent so far, for a server already
    /// held: dispatch blocks there once the earlier holds are released.
    pub fn queue_inbox_hold(&mut self) {
        assert!(self.inbox_gate.is_some(), "only a fixture with an inbox gate can hold its inbox");
        self.notify("dmls/test/hold", json!({}));
    }

    /// Lets dispatch past one hold.
    pub fn release_inbox_hold(&self) {
        if let Some(gate) = &self.inbox_gate {
            gate.send(()).expect("inbox gate open");
        }
    }

    /// Waits until the server has read a message with `method` ahead of
    /// dispatch. Each wait consumes the events before the one it finds, so
    /// wait for messages in the order they were sent.
    pub fn wait_for_admitted(&mut self, method: &str) {
        loop {
            match self.next_event() {
                Ok(dmls::StartupEvent::InboxAdmitted { method: seen }) if seen == method => return,
                Ok(_) => {}
                Err(error) => panic!("`{method}` not read within {MESSAGE_BOUND:?}: {error}"),
            }
        }
    }

    /// Waits until the server has handled every message sent so far,
    /// published the diagnostics then pending, and submitted the worker jobs
    /// they demanded, with every message it sent meanwhile buffered. Does not
    /// wait for those jobs.
    pub fn barrier(&mut self) {
        let token = self.send_barrier();
        self.wait_for_event(dmls::StartupEvent::Barrier(token));
        self.buffer_received();
    }

    /// [`LspFixture::barrier`], returning every startup event the server
    /// reported before it, in order.
    pub fn events_until_barrier(&mut self) -> Vec<dmls::StartupEvent> {
        let token = self.send_barrier();
        let mut events = self.startup_events_until(|event| *event == dmls::StartupEvent::Barrier(token));
        events.pop();
        self.buffer_received();
        events
    }

    /// Sends a barrier with a token no earlier one had.
    fn send_barrier(&mut self) -> u64 {
        self.last_barrier += 1;
        let token = self.last_barrier;
        self.notify("dmls/test/barrier", json!({ "token": token }));
        token
    }

    /// Buffers every message already received.
    fn buffer_received(&mut self) {
        let receiver = &self.client.as_ref().expect("client connection closed").receiver;
        for message in receiver.try_iter() {
            match message {
                Message::Notification(notification) => self.notifications.push(notification),
                Message::Request(request) => self.server_requests.push(request),
                Message::Response(response) => self.responses.push(response),
            }
        }
    }

    /// Lets one held schema-slot job through.
    pub fn release_slot_job(&self) {
        if let Some(gate) = &self.slot_gate {
            gate.send(()).expect("slot gate open");
        }
    }

    /// Lets every current and later schema-slot job through.
    pub fn open_slot_gate(&mut self) {
        self.slot_gate = None;
    }

    /// Lets one held symbol index refresh through.
    pub fn release_symbol_refresh(&self) {
        if let Some(gate) = &self.symbol_gate {
            gate.send(()).expect("symbol gate open");
        }
    }

    /// Waits for the next finished symbol index refresh the server handled
    /// and returns whether it was published.
    pub fn wait_for_symbols_refreshed(&mut self) -> bool {
        loop {
            match self.next_event() {
                Ok(dmls::StartupEvent::SymbolsRefreshed { published }) => return published,
                Ok(_) => {}
                Err(error) => panic!("no symbol refresh finished within {MESSAGE_BOUND:?}: {error}"),
            }
        }
    }

    /// Waits for the next finished schema-slot job the server handled and
    /// returns whether it was installed.
    pub fn wait_for_slot_prepared(&mut self) -> bool {
        loop {
            match self.next_event() {
                Ok(dmls::StartupEvent::SlotPrepared { installed }) => return installed,
                Ok(_) => {}
                Err(error) => panic!("no slot job finished within {MESSAGE_BOUND:?}: {error}"),
            }
        }
    }

    /// Lets one held trigger-registry job through.
    pub fn release_registry_job(&self) {
        if let Some(gate) = &self.registry_gate {
            gate.send(()).expect("registry gate open");
        }
    }

    /// Lets every current and later trigger-registry job through.
    pub fn open_registry_gate(&mut self) {
        self.registry_gate = None;
    }

    /// Like [`LspFixture::start`], but each probe of a workspace pass on the
    /// registry worker waits for [`LspFixture::release_registry_probe`] (or
    /// [`LspFixture::open_registry_probe_gate`]) before it is prepared, so a
    /// test can hold a pass between two probes. Document jobs are not held.
    pub fn start_with_registry_probe_gate(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { registry_probe_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.registry_probe_gate = Some(gate_tx);
        fixture
    }

    /// Lets one held workspace probe through.
    pub fn release_registry_probe(&self) {
        if let Some(gate) = &self.registry_probe_gate {
            gate.send(()).expect("registry probe gate open");
        }
    }

    /// Lets every current and later workspace probe through.
    pub fn open_registry_probe_gate(&mut self) {
        self.registry_probe_gate = None;
    }

    /// Like [`LspFixture::start`], but each probe preparation a startup
    /// phase runs on the registry worker, once it has read its inputs, waits
    /// for [`LspFixture::release_startup_probe`] (or
    /// [`LspFixture::open_startup_probe_gate`]) before installing its result,
    /// so a test can hold startup's preparation in flight while discovery,
    /// requests, and changes proceed. Initialize it with
    /// [`LspFixture::initialize_unlisted`].
    pub fn start_with_startup_probe_gate(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks { startup_probe_gate: Some(gate_rx), ..dmls::StartupHooks::default() };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.startup_probe_gate = Some(gate_tx);
        fixture
    }

    /// Like [`LspFixture::start_with_startup_probe_gate`], but the file-list
    /// walk also waits for [`LspFixture::release_file_list`], so a test
    /// decides whether discovery's repositories are found before or after
    /// the initial phase lists its probes.
    pub fn start_with_file_list_and_startup_probe_gates(workspace: &'workspace LspWorkspace) -> Self {
        let (file_list_tx, file_list_rx) = crossbeam_channel::bounded(1);
        let (probe_tx, probe_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks {
            file_list_gate: Some(file_list_rx),
            startup_probe_gate: Some(probe_rx),
            ..dmls::StartupHooks::default()
        };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.file_list_gate = Some(file_list_tx);
        fixture.startup_probe_gate = Some(probe_tx);
        fixture
    }

    /// Lets one held startup probe through.
    pub fn release_startup_probe(&self) {
        if let Some(gate) = &self.startup_probe_gate {
            gate.send(()).expect("startup probe gate open");
        }
    }

    /// Lets every current and later startup probe through.
    pub fn open_startup_probe_gate(&mut self) {
        self.startup_probe_gate = None;
    }

    /// The kinds of the trigger-registry preparations that finish, in the
    /// order the server handled them, until it has handled every message sent
    /// so far and no job is queued or running.
    ///
    /// The server reports a job's decremented count before its
    /// [`dmls::StartupEvent::RegistryPrepared`], so each decrement owes one
    /// completion still to read.
    pub fn registry_jobs_until_idle(&mut self) -> Vec<dmls::RegistryJobKind> {
        let mut jobs = Vec::new();
        let mut owed = 0usize;
        loop {
            // Publishing the diagnostics a job released can queue another,
            // so a round that saw one finish is followed by a second.
            let token = self.send_barrier();
            let finished = jobs.len();
            let mut acknowledged = false;
            while !(acknowledged && self.registry_jobs == 0 && owed == 0) {
                match self.startup_events.recv_timeout(MESSAGE_BOUND) {
                    Ok(dmls::StartupEvent::RegistryJobsOutstanding(outstanding)) => {
                        owed += self.registry_jobs.saturating_sub(outstanding);
                        self.registry_jobs = outstanding;
                    }
                    Ok(dmls::StartupEvent::RegistryPrepared { job, .. }) => {
                        owed = owed.saturating_sub(1);
                        jobs.push(job);
                    }
                    Ok(dmls::StartupEvent::PresentationJobsOutstanding(outstanding)) => {
                        self.presentation_jobs = outstanding;
                    }
                    Ok(event) => acknowledged |= event == dmls::StartupEvent::Barrier(token),
                    Err(error) => panic!(
                        "{} registry jobs still outstanding after {MESSAGE_BOUND:?}: {error}",
                        self.registry_jobs
                    ),
                }
            }
            if jobs.len() == finished {
                self.wait_for_presentations();
                self.buffer_received();
                return jobs;
            }
        }
    }

    /// Waits for a trigger-registry preparation of kind `job` to finish and
    /// its result to be handled, returning the thread it ran on.
    pub fn wait_for_registry_prepared(&mut self, job: dmls::RegistryJobKind) -> std::thread::ThreadId {
        loop {
            let (seen, thread) = self.next_registry_prepared();
            if seen == job {
                return thread;
            }
        }
    }

    /// Waits for the next trigger-registry preparation to finish and its
    /// result to be handled, returning its kind and the thread it ran on.
    pub fn next_registry_prepared(&mut self) -> (dmls::RegistryJobKind, std::thread::ThreadId) {
        loop {
            match self.next_event() {
                Ok(dmls::StartupEvent::RegistryPrepared { job, thread }) => return (job, thread),
                Ok(_) => {}
                Err(error) => panic!("no registry preparation within {MESSAGE_BOUND:?}: {error}"),
            }
        }
    }

    /// The thread running the server's dispatch loop.
    pub fn server_thread_id(&self) -> std::thread::ThreadId {
        self.server_thread.as_ref().expect("server running").thread().id()
    }

    /// Lets one held index build round through.
    pub fn release_index_round(&self) {
        if let Some(gate) = &self.index_round_gate {
            gate.send(()).expect("index round gate open");
        }
    }

    /// Lets every current and later index build round through.
    pub fn open_index_round_gate(&mut self) {
        self.index_round_gate = None;
    }

    /// Waits for the server to report `event`, skipping other startup events.
    pub fn wait_for_event(&mut self, event: dmls::StartupEvent) {
        loop {
            match self.next_event() {
                Ok(seen) if seen == event => return,
                Ok(_) => {}
                Err(error) => panic!("no {event:?} within {MESSAGE_BOUND:?}: {error}"),
            }
        }
    }

    /// The startup events the server reports, in order, up to and including
    /// the first that `last` accepts.
    pub fn startup_events_until(&mut self, last: impl Fn(&dmls::StartupEvent) -> bool) -> Vec<dmls::StartupEvent> {
        let mut events = Vec::new();
        loop {
            match self.next_event() {
                Ok(event) => {
                    let found = last(&event);
                    events.push(event);
                    if found {
                        return events;
                    }
                }
                Err(error) => panic!("no expected startup event within {MESSAGE_BOUND:?}: {error}; saw {events:?}"),
            }
        }
    }

    /// The next startup event, noting every job count it carries.
    fn next_event(&mut self) -> Result<dmls::StartupEvent, crossbeam_channel::RecvTimeoutError> {
        self.next_event_within(MESSAGE_BOUND)
    }

    fn next_event_within(&mut self, bound: Duration) -> Result<dmls::StartupEvent, crossbeam_channel::RecvTimeoutError> {
        let event = self.startup_events.recv_timeout(bound)?;
        match event {
            dmls::StartupEvent::RegistryJobsOutstanding(outstanding) => self.registry_jobs = outstanding,
            dmls::StartupEvent::PresentationJobsOutstanding(outstanding) => self.presentation_jobs = outstanding,
            _ => {}
        }
        Ok(event)
    }

    /// Waits until the server has handled every message sent so far and has
    /// no trigger-registry job queued or running, with every diagnostic and
    /// answer those jobs held buffered. Waits for the host presentations
    /// they queued too, unless the fixture holds the presentation gate.
    pub fn wait_for_registry_jobs(&mut self) {
        loop {
            // Publishing what a job released can queue another, whose count
            // the server reports before it acknowledges the barrier.
            self.barrier();
            if self.registry_jobs == 0 && !self.awaits_presentations() {
                return;
            }
            while self.registry_jobs > 0 {
                if let Err(error) = self.next_event() {
                    panic!("{} registry jobs still outstanding after {MESSAGE_BOUND:?}: {error}", self.registry_jobs);
                }
            }
            self.wait_for_presentations();
        }
    }

    /// Whether a host presentation the server reported is unfinished and
    /// this fixture does not hold it.
    fn awaits_presentations(&self) -> bool {
        self.presentation_gate.is_none() && self.presentation_jobs > 0
    }

    /// Waits for every host presentation the server has reported queued,
    /// unless the fixture holds the presentation gate.
    pub fn wait_for_presentations(&mut self) {
        while self.awaits_presentations() {
            if let Err(error) = self.next_event_within(PRESENTATION_BOUND) {
                panic!("{} presentations still outstanding after {PRESENTATION_BOUND:?}: {error}", self.presentation_jobs);
            }
        }
    }

    /// Waits until the server reports a host presentation queued or running.
    pub fn wait_for_queued_presentation(&mut self) {
        while self.presentation_jobs == 0 {
            if let Err(error) = self.next_event() {
                panic!("no presentation queued within {MESSAGE_BOUND:?}: {error}");
            }
        }
    }

    /// Like [`LspFixture::start`], but the registry worker holds each host
    /// presentation until [`LspFixture::release_presentation`] (or
    /// [`LspFixture::open_presentation_gate`]), and runs no other job while
    /// it holds one. Each startup probe is held too, as
    /// [`LspFixture::start_with_startup_probe_gate`] holds it, so a test can
    /// queue a document's job ahead of the first presentation.
    pub fn start_with_presentation_gate(workspace: &'workspace LspWorkspace) -> Self {
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let (probe_tx, probe_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks {
            presentation_gate: Some(gate_rx),
            startup_probe_gate: Some(probe_rx),
            ..dmls::StartupHooks::default()
        };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.presentation_gate = Some(gate_tx);
        fixture.startup_probe_gate = Some(probe_tx);
        fixture
    }

    /// [`LspFixture::start_with_registry_gate`], with each host presentation
    /// held too.
    pub fn start_with_registry_and_presentation_gates(workspace: &'workspace LspWorkspace) -> Self {
        let (registry_tx, registry_rx) = crossbeam_channel::unbounded();
        let (gate_tx, gate_rx) = crossbeam_channel::unbounded();
        let hooks = dmls::StartupHooks {
            registry_gate: Some(registry_rx),
            presentation_gate: Some(gate_rx),
            ..dmls::StartupHooks::default()
        };
        let mut fixture = Self::spawn_with_all_hooks(workspace, Duration::ZERO, Self::fixture_snapshot(workspace), hooks);
        fixture.registry_gate = Some(registry_tx);
        fixture.presentation_gate = Some(gate_tx);
        fixture
    }

    /// Lets one held host presentation run.
    pub fn release_presentation(&self) {
        if let Some(gate) = &self.presentation_gate {
            gate.send(()).expect("presentation gate open");
        }
    }

    /// Lets every current and later host presentation run.
    pub fn open_presentation_gate(&mut self) {
        self.presentation_gate = None;
    }

    /// Lets a gated file-list walk run.
    pub fn release_file_list(&mut self) {
        if let Some(gate) = self.file_list_gate.take() {
            let _ = gate.send(());
        }
    }

    /// Waits until the server has installed the workspace file list and
    /// refreshed open documents' diagnostics against it.
    pub fn wait_for_file_list(&mut self) {
        self.wait_for_event(dmls::StartupEvent::FileListInstalled);
    }

    fn spawn(
        workspace: &'workspace LspWorkspace,
        epilogue_delay: Duration,
        snapshot: RequestSnapshot,
    ) -> Self {
        Self::spawn_with_hooks(workspace, epilogue_delay, snapshot, None, None)
    }

    fn spawn_with_gate(
        workspace: &'workspace LspWorkspace,
        epilogue_delay: Duration,
        snapshot: RequestSnapshot,
        gate: Option<crossbeam_channel::Receiver<()>>,
    ) -> Self {
        Self::spawn_with_hooks(workspace, epilogue_delay, snapshot, gate, None)
    }

    fn spawn_with_hooks(
        workspace: &'workspace LspWorkspace,
        epilogue_delay: Duration,
        snapshot: RequestSnapshot,
        file_list_gate: Option<crossbeam_channel::Receiver<()>>,
        index_round_gate: Option<crossbeam_channel::Receiver<()>>,
    ) -> Self {
        let hooks = dmls::StartupHooks { file_list_gate, index_round_gate, ..dmls::StartupHooks::default() };
        Self::spawn_with_all_hooks(workspace, epilogue_delay, snapshot, hooks)
    }

    /// Starts the server with `hooks`' gates; the fixture supplies the
    /// observer.
    fn spawn_with_all_hooks(
        workspace: &'workspace LspWorkspace,
        epilogue_delay: Duration,
        snapshot: RequestSnapshot,
        hooks: dmls::StartupHooks,
    ) -> Self {
        Self::spawn_with_clock(workspace, epilogue_delay, snapshot, hooks, None)
    }

    /// [`LspFixture::spawn_with_all_hooks`], timed by `clock` when given.
    fn spawn_with_clock(
        workspace: &'workspace LspWorkspace,
        epilogue_delay: Duration,
        snapshot: RequestSnapshot,
        mut hooks: dmls::StartupHooks,
        clock: Option<Arc<dyn dmls::clock::Clock>>,
    ) -> Self {
        let (events_tx, events_rx) = crossbeam_channel::unbounded();
        hooks.observer = Some(events_tx);
        // A changed registration reloads on the next preparation, as it did
        // before reloads waited for quiet, unless the test drives the window
        // ([`LspFixture::start_with_registration_settle`]).
        hooks.registration_settle.get_or_insert(Duration::ZERO);
        let (server_side, client_side) = Connection::memory();
        let (outcome_tx, outcome_rx) = mpsc::channel();
        let observations = workspace.observations();
        let worker_observations = Arc::clone(&observations);
        let workspace_root: PathBuf = workspace.path().to_path_buf();
        let server_thread = std::thread::spawn(move || {
            let mut options = dmls::RunOptions::new(snapshot).with_startup_hooks(hooks);
            if let Some(clock) = clock {
                options = options.with_clock(clock);
            }
            let result = dmls::run_server(server_side, options).map_err(|error| error.to_string());
            if !epilogue_delay.is_zero() {
                std::thread::sleep(epilogue_delay);
            }
            // Recording and sending are the worker's last two acts, in this
            // order, so a teardown that observes the outcome has necessarily
            // observed everything the worker body did.
            worker_observations.record(TeardownEvent::WorkerFinished {
                workspace_present: workspace_root.exists(),
            });
            let _ = outcome_tx.send(result);
        });
        Self {
            workspace,
            client: Some(client_side),
            server_outcome: outcome_rx,
            server_thread: Some(server_thread),
            observations,
            clean_shutdown: false,
            next_id: 0,
            notifications: Vec::new(),
            server_requests: Vec::new(),
            startup_events: events_rx,
            file_list_gate: None,
            index_round_gate: None,
            registry_gate: None,
            registry_probe_gate: None,
            startup_probe_gate: None,
            slot_gate: None,
            symbol_gate: None,
            presentation_gate: None,
            inbox_gate: None,
            last_barrier: 0,
            responses: Vec::new(),
            registry_jobs: 0,
            presentation_jobs: 0,
        }
    }

    pub fn workspace_path(&self) -> &Path {
        self.workspace.path()
    }

    /// Server-initiated requests seen so far and not yet taken by
    /// [`LspFixture::take_server_request`].
    pub fn buffered_server_requests(&self) -> &[Request] {
        &self.server_requests
    }

    pub fn request(&mut self, method: &str, params: Value) -> Response {
        self.next_id += 1;
        let id = RequestId::from(self.next_id);
        self.send_request_with_id(id.clone(), method, params);
        self.expect_response(id)
    }

    pub fn send_request_with_id(&self, id: RequestId, method: &str, params: Value) {
        self.client
            .as_ref()
            .expect("client connection closed")
            .sender
            .send(Message::Request(Request::new(
                id,
                method.to_string(),
                params,
            )))
            .expect("send request");
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.client
            .as_ref()
            .expect("client connection closed")
            .sender
            .send(Message::Notification(Notification::new(
                method.to_string(),
                params,
            )))
            .expect("send notification");
    }

    pub fn expect_response(&mut self, id: RequestId) -> Response {
        if let Some(position) = self.responses.iter().position(|response| response.id == id) {
            return self.responses.remove(position);
        }
        loop {
            let message = self.recv("response");
            match message {
                Message::Response(response) if response.id == id => return response,
                Message::Notification(notification) => self.notifications.push(notification),
                // Server-initiated requests (progress create, watcher
                // registration, semantic-tokens refresh) are fire-and-forget;
                // buffer them so tests can observe what the server pushed.
                Message::Request(request) => self.server_requests.push(request),
                other => panic!("unexpected message while waiting for response: {other:?}"),
            }
        }
    }

    /// Waits for the latest `publishDiagnostics` for `uri`, returning its
    /// `diagnostics` array. Drains buffered notifications first.
    pub fn wait_for_diagnostics(&mut self, uri: &str) -> Vec<Value> {
        self.wait_for_diagnostics_params(uri)["diagnostics"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    pub fn wait_for_diagnostics_params(&mut self, uri: &str) -> Value {
        loop {
            if let Some(params) = self.take_buffered_diagnostics(uri) {
                return params;
            }
            let message = self.recv("diagnostics");
            match message {
                Message::Notification(notification) => self.notifications.push(notification),
                Message::Request(request) => self.server_requests.push(request),
                other => panic!("unexpected message while waiting for diagnostics: {other:?}"),
            }
        }
    }

    /// Removes every buffered `publishDiagnostics` whose URI ends with
    /// `suffix` and returns the last one's `diagnostics`; `None` when none
    /// is buffered. For a file the server publishes under a path spelled
    /// differently from the workspace's (a canonical temporary folder).
    pub fn take_latest_diagnostics_ending(&mut self, suffix: &str) -> Option<Vec<Value>> {
        let mut latest = None;
        self.notifications.retain(|notification| {
            let matches = notification.method == "textDocument/publishDiagnostics"
                && notification.params["uri"].as_str().is_some_and(|uri| uri.ends_with(suffix));
            if matches {
                latest = Some(notification.params["diagnostics"].as_array().cloned().unwrap_or_default());
            }
            !matches
        });
        latest
    }

    /// Removes and returns every buffered `window/showMessage`'s params.
    pub fn take_show_messages(&mut self) -> Vec<Value> {
        let (messages, rest) = std::mem::take(&mut self.notifications)
            .into_iter()
            .partition::<Vec<_>, _>(|notification| notification.method == "window/showMessage");
        self.notifications = rest;
        messages.into_iter().map(|notification| notification.params).collect()
    }

    pub fn take_buffered_diagnostics(&mut self, uri: &str) -> Option<Value> {
        let position = self.notifications.iter().rposition(|notification| {
            notification.method == "textDocument/publishDiagnostics"
                && notification.params["uri"] == json!(uri)
        })?;
        let notification = self.notifications.remove(position);
        Some(notification.params)
    }

    /// Drops every buffered `publishDiagnostics`.
    pub fn discard_diagnostics(&mut self) {
        self.notifications.retain(|notification| notification.method != "textDocument/publishDiagnostics");
    }

    /// Drains messages until the startup file-list walk's `workDoneProgress`
    /// `end` (token `dmls/startup-index`) arrives, guaranteeing the list is
    /// installed. Only usable when the client advertised
    /// `window.workDoneProgress`.
    pub fn wait_for_startup_complete(&mut self) {
        self.wait_for_progress_end("dmls/startup-index");
    }

    /// Drains messages until a `workDoneProgress` `end` for `token` arrives.
    pub fn wait_for_progress_end(&mut self, token: &str) {
        let is_end = |notification: &Notification| {
            notification.method == "$/progress"
                && notification.params["token"] == json!(token)
                && notification.params["value"]["kind"] == json!("end")
        };
        loop {
            if let Some(position) = self.notifications.iter().position(is_end) {
                self.notifications.remove(position);
                return;
            }
            let message = self.recv("startup progress");
            match message {
                Message::Notification(notification) => self.notifications.push(notification),
                Message::Request(request) => self.server_requests.push(request),
                other => panic!("unexpected message while waiting for startup: {other:?}"),
            }
        }
    }

    /// Initializes the session and waits for the workspace file list and
    /// for startup's trigger registries, so every later diagnostic is
    /// computed against both, then for the host presentations startup
    /// queued, so every later hover shows them. The list installs first; the
    /// startup registry line follows startup's last preparation phase.
    pub fn initialize(&mut self, params: Value) -> Value {
        let result = self.initialize_unlisted(params);
        self.wait_for_startup_events();
        self.wait_for_presentations();
        result
    }

    /// Waits for both [`dmls::StartupEvent::FileListInstalled`] and the
    /// startup [`dmls::StartupEvent::RegistryPrepared`], in either order.
    pub fn wait_for_startup_events(&mut self) {
        let (mut listed, mut prepared) = (false, false);
        while !(listed && prepared) {
            match self.next_event() {
                Ok(dmls::StartupEvent::FileListInstalled) => listed = true,
                Ok(dmls::StartupEvent::RegistryPrepared { job: dmls::RegistryJobKind::Startup, .. }) => {
                    prepared = true;
                }
                Ok(_) => {}
                Err(error) => panic!(
                    "startup incomplete within {MESSAGE_BOUND:?} (listed {listed}, prepared {prepared}): {error}"
                ),
            }
        }
    }

    /// Initializes the session without waiting for the file list or for the
    /// startup trigger registries, whose line follows the walk (so a gated
    /// walk would hold it). [`LspFixture::initialize`] waits for both.
    pub fn initialize_unlisted(&mut self, params: Value) -> Value {
        let response = self.request("initialize", params);
        assert!(
            response.error.is_none(),
            "initialize failed: {:?}",
            response.error
        );
        self.notify("initialized", json!({}));
        response.result.expect("initialize result")
    }

    /// Waits until the server has handled every message sent so far, and
    /// not for the trigger-registry jobs they queued (a held job would never
    /// finish) or the diagnostics they left pending (see
    /// [`LspFixture::barrier`]).
    pub fn round_trip(&mut self) {
        let response = self.request("workspace/symbol", json!({ "query": "" }));
        assert!(response.error.is_none(), "round-trip request failed: {:?}", response.error);
    }

    /// Waits until the server has handled every message sent so far and
    /// finished the trigger-registry jobs they queued, with every message
    /// the server sent meanwhile buffered.
    pub fn flush_server(&mut self) {
        self.flush_server_with("workspace/symbol", json!({ "query": "" }));
    }

    /// [`LspFixture::flush_server`] with `method` as the round trip, for a
    /// test that must not pay for `workspace/symbol`'s index build.
    pub fn flush_server_with(&mut self, method: &str, params: Value) {
        let response = self.request(method, params);
        assert!(response.error.is_none(), "server flush request failed: {:?}", response.error);
        self.wait_for_registry_jobs();
    }

    /// Pumps messages until a buffered server-initiated request with `method`
    /// is seen, removing and returning `true`; returns `false` if none arrives
    /// within a short window (the in-memory pair delivers immediately, so a
    /// miss reliably means the server never sent it).
    pub fn wait_for_server_request(&mut self, method: &str) -> bool {
        self.take_server_request(method).is_some()
    }

    /// Like [`LspFixture::wait_for_server_request`], but returns the matched
    /// `Request` so a caller can inspect its `id` (e.g. proving two refreshes
    /// carry distinct request ids); `None` on the same short-window miss.
    pub fn take_server_request(&mut self, method: &str) -> Option<Request> {
        loop {
            if let Some(position) = self
                .server_requests
                .iter()
                .position(|request| request.method == method)
            {
                return Some(self.server_requests.remove(position));
            }
            match self
                .client
                .as_ref()
                .expect("client connection closed")
                .receiver
                .recv_timeout(Duration::from_secs(1))
            {
                Ok(Message::Request(request)) => self.server_requests.push(request),
                Ok(Message::Notification(notification)) => self.notifications.push(notification),
                Ok(Message::Response(_)) => {}
                Err(_) => return None,
            }
        }
    }

    /// Sends a client → server response, e.g. answering a server-initiated
    /// `workspace/semanticTokens/refresh` so it routes through the loop's
    /// `Message::Response` arm and into the `RefreshLedger`.
    pub fn respond(&self, response: Response) {
        self.client
            .as_ref()
            .expect("client connection closed")
            .sender
            .send(Message::Response(response))
            .expect("send response");
    }

    fn recv(&self, awaiting: &str) -> Message {
        self.client
            .as_ref()
            .expect("client connection closed")
            .receiver
            .recv_timeout(MESSAGE_BOUND)
            .unwrap_or_else(|_| panic!("{awaiting} before timeout"))
    }

    /// Clean shutdown: the protocol handshake, then the shared bounded teardown.
    pub fn shutdown(mut self) {
        let response = self.request("shutdown", Value::Null);
        self.exit_after_shutdown(response);
    }

    /// The teardown of [`LspFixture::shutdown`] for a test that sent the
    /// `shutdown` request itself and holds its `response`.
    pub fn exit_after_shutdown(mut self, response: Response) {
        assert!(
            response.error.is_none(),
            "shutdown failed: {:?}",
            response.error
        );
        self.clean_shutdown = true;
        let problems = self.release_server();
        assert!(
            problems.is_empty(),
            "DMLS session teardown failed: {}",
            problems.join("; ")
        );
    }

    /// Bounded teardown shared by [`LspFixture::shutdown`] and `Drop`.
    ///
    /// Returns the problems observed instead of panicking on them, because the
    /// two callers must react differently: `shutdown` asserts (a clean exit is
    /// its contract) while `Drop` only reports, since panicking a second time
    /// during an unwind aborts the whole test process and destroys the
    /// assertion diagnostic the test exists to produce.
    fn release_server(&mut self) -> Vec<String> {
        let Some(server_thread) = self.server_thread.take() else {
            return Vec::new();
        };
        let mut problems = Vec::new();

        // A hold would keep dispatch from ever reaching the exit.
        self.inbox_gate = None;

        // Ask the server to exit, then close the client end, so a server still
        // blocked in `recv` observes the disconnect even if the notification
        // itself was never dequeued.
        if let Some(client) = self.client.as_ref() {
            let _ = client.sender.send(Message::Notification(Notification::new(
                "exit".to_string(),
                Value::Null,
            )));
        }
        self.client.take();

        match self.server_outcome.recv_timeout(SERVER_EXIT_BOUND) {
            Ok(outcome) => {
                match outcome {
                    Err(error) if self.clean_shutdown => {
                        problems.push(format!("server exited with error: {error}"));
                    }
                    // An aborted session never sent `shutdown`, so the server is
                    // right to complain about the bare `exit`; that is the
                    // cancellation path working, not a teardown failure.
                    Err(_) | Ok(()) => {}
                }
                // The outcome arrived, so the worker body is done and this join
                // waits only for the thread's own epilogue.
                if server_thread.join().is_err() {
                    problems.push("server thread panicked".to_string());
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                // The sender was dropped without sending: the worker unwound.
                // It is finished or finishing, so joining is still bounded.
                if server_thread.join().is_err() {
                    problems.push("server thread panicked".to_string());
                } else {
                    problems.push("server thread ended without reporting an outcome".to_string());
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                // Joining here would be unbounded — there is no timed join — so
                // the worker is deliberately detached and reported instead of
                // hanging the runner forever.
                self.observations.record(TeardownEvent::WorkerAbandoned);
                drop(server_thread);
                problems.push(format!(
                    "server worker did not finish within {SERVER_EXIT_BOUND:?}; detached rather than joined"
                ));
            }
        }
        problems
    }
}

impl Drop for LspFixture<'_> {
    fn drop(&mut self) {
        let problems = self.release_server();
        if problems.is_empty() {
            return;
        }
        let message = format!("DMLS session teardown failed: {}", problems.join("; "));
        if std::thread::panicking() {
            // Panicking while a panic is already unwinding aborts the process
            // and takes the real assertion diagnostic with it, so report and
            // let the original failure stand.
            eprintln!("{message}");
        } else {
            panic!("{message}");
        }
    }
}

/// Assert the published `diagnostic`'s event is one `producer`'s index
/// claims: its code is claimed, every detail leaf is supplied, the detail
/// meets its code's contract, and its message is the template's rather than the fallback.
pub fn assert_claimed(producer: &str, diagnostic: &serde_json::Value) {
    let event = &diagnostic["data"]["user_event"];
    darkmatter::user_events::producer_contracts::check_record(&[producer], event)
        .unwrap_or_else(|mismatch| panic!("{mismatch}: {diagnostic:#?}"));
    assert_ne!(event["message"], "The message for this event could not be prepared.", "{diagnostic:#?}");
}

/// Compare a captured baseline selector with its exact active replacement set.
/// A migrated selector must never accept the retired public spelling.
pub fn matches_event_code(actual: &serde_json::Value, expected: &str) -> bool {
    let diagnostic = actual.is_object().then_some(actual);
    let actual = actual.get("code").unwrap_or(actual);
    let Some(actual) = actual.as_str() else { return false };
    if let Some(diagnostic) = diagnostic {
        let member = diagnostic["data"]["user_event"]["detail"].get("member").is_some();
        if (expected == "dm.expression.undeclared_member" && !member)
            || (expected == "dm.expression.undeclared_property" && member)
        { return false; }
    }
    match darkmatter::user_events::migration::replacement(expected) {
        Some(replacement) if !replacement.classifications.is_empty() => replacement.classifications.contains(&actual),
        _ => actual == expected,
    }
}

/// Preserve a baseline checker's category assertion across exact code splits.
pub fn matches_event_prefix(actual: &str, prefix: &str) -> bool {
    darkmatter::user_events::migration::CROSSWALK.iter().filter(|entry| entry.legacy.starts_with(prefix)).any(|entry| {
        entry.classifications.contains(&actual) || (entry.routine.is_some() && actual == entry.legacy)
    })
}
