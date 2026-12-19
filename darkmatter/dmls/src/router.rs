//! The LSP dispatch loop.
//!
//! The router *shape* — a plain `Connection` receiver loop with explicit
//! request/notification dispatch, `shutdown`/`exit` handling, and a panic
//! boundary at the dispatch call — is adapted from the Apache-2.0 `iwes`
//! language server (IWE project, Dmytro Halichenko,
//! <https://github.com/iwe-org/iwe>), per the AD-1 decision record. The
//! giant match stays deliberately small; the Phase 4 provider registry
//! replaces it.
//!
//! Nothing is emitted before `initialize` completes ([`run_server`] finishes
//! the handshake before constructing the router), so clients that cannot
//! decode positions until the encoding is negotiated (Helix) are safe by
//! construction.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender};
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, RequestId, Response};
use lsp_types::notification::{
    Cancel, DidChangeConfiguration, DidChangeTextDocument, DidChangeWatchedFiles,
    DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument, Initialized,
    Notification as _, Progress, ShowMessage,
};
use lsp_types::request::{
    CodeActionRequest, Completion, DocumentHighlightRequest, DocumentLinkRequest,
    DocumentSymbolRequest, FoldingRangeRequest, Formatting, GotoDefinition, HoverRequest,
    PrepareRenameRequest, References, RegisterCapability, Rename, Request as _,
    SemanticTokensFullRequest, SemanticTokensRangeRequest, SemanticTokensRefresh,
    WillRenameFiles, WorkDoneProgressCreate, WorkspaceSymbolRequest,
};
use lsp_types::{
    CodeActionParams, CompletionParams, CompletionResponse,
    DidChangeConfigurationParams, DidChangeTextDocumentParams, DidChangeWatchedFilesParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, DidSaveTextDocumentParams,
    DocumentFormattingParams, DocumentHighlightParams, DocumentLinkParams, DocumentSymbolParams,
    DocumentSymbolResponse, FileChangeType, FoldingRangeParams, GotoDefinitionParams,
    GotoDefinitionResponse, HoverParams, InitializeParams, InitializeResult, MessageType,
    NumberOrString,
    ProgressParams, ProgressParamsValue, ReferenceParams, RegistrationParams, RenameFilesParams,
    RenameParams, SemanticTokensParams, SemanticTokensRangeParams, SemanticTokensRangeResult,
    SemanticTokensResult, ServerInfo, ShowMessageParams, TextDocumentPositionParams, Uri,
    WorkDoneProgress,
    WorkDoneProgressBegin, WorkDoneProgressCreateParams, WorkDoneProgressEnd,
    WorkDoneProgressReport, WorkspaceSymbolParams, WorkspaceSymbolResponse,
};
use darkmatter::markdown::compose::RequestSnapshot;
use simplified_schema::ValidationStage;
use simplified_schema::resolve::observed;
use simplified_schema::triggers::{PayloadMemoCounts, PayloadMemoTally};
use thiserror::Error;

use crate::capabilities::{ClientProfile, negotiate_position_encoding, server_capabilities};
use crate::clock::{Clock, SystemClock};
use crate::config::{ConfigSeverity, ConfigState};
use crate::context::{DocumentResolution, RepositoryContexts};
use crate::diagnostics::DiagnosticsScheduler;
use crate::graph::{GraphFacts, WorkspaceGraph, WorkspaceIndex};
use crate::inbox::{Inbox, cancelled_request};
use crate::index_build::{Build, FactsPlan, IndexBuildState, PassTotals, Trigger, Waiter};
use crate::index_store::{PassReport, WorkspaceFacts};
use crate::overlay::hosts::PresentationJob;
use crate::overlay::{InputOwners, OverlayState, ProbeOutcome, RegistryNeed, RegistrySummary};
use crate::providers::{DocumentContext, ProviderRegistry};
use crate::registry_jobs::{
    PendingRegistries, RegistryJob, RegistryJobKind, RegistryQueue, StartupPhase, StartupReady,
};
use crate::validation_timing;
use crate::request_timing::{
    BatchEvent, CompletionEvent, MessageKind, Outcome, RequestTimings, Stage, Wait, document_uri,
};
use crate::workspace::snapshot::SharedSnapshot;
use crate::graph::Listing;
use crate::workspace::discover::{DiscoveryReport, ListedKind, ListedKinds};
use crate::workspace::startup::{ProgressReporter, list_files};
use crate::workspace::watch::{
    CoalescedChange, WatchMode, changed_discovery_inputs, coalesce_changes, discovery_watch_registration,
    is_config_file, is_git_metadata, is_ignore_file, scan_discovery_inputs, schema_watch_registration,
    watch_registration,
};
use crate::workspace::{DocumentStore, uri_to_file_path, workspace_identifier, workspace_roots};

mod analysis_memo;
mod facts;
mod pending_refresh;

use analysis_memo::{AnalysisInputs, AnalysisMemo};
use pending_refresh::{PendingRefresh, Refresh};

/// Fatal server errors (protocol violations, not per-request failures).
#[derive(Debug, Error)]
pub enum ServerError {
    /// The LSP handshake or framing failed.
    #[error("LSP protocol error: {0}")]
    Protocol(#[from] lsp_server::ProtocolError),
    /// An LSP payload could not be (de)serialized.
    #[error("failed to (de)serialize an LSP payload: {0}")]
    Json(#[from] serde_json::Error),
    /// The client sent `exit` without a prior `shutdown` request.
    #[error("client sent `exit` before `shutdown`")]
    ExitWithoutShutdown,
    /// The client disconnected without sending `exit`.
    #[error("client disconnected without `exit`")]
    ChannelClosed,
}

/// Server startup options carried from the CLI.
#[derive(Debug)]
pub struct RunOptions {
    /// Explicit `--config` path (wins over `.dmls.toml` discovery).
    pub config_path: Option<PathBuf>,
    /// `HOME`, the environment, and extra `@` roots every file-resolution
    /// context is built from, fixed for the server's lifetime. The binary
    /// takes it from the process once; tests pass a fixture snapshot.
    pub snapshot: RequestSnapshot,
    /// The monotonic clock request timing reads (the slow-request log).
    pub clock: Arc<dyn Clock>,
    /// Test seams over startup's background work.
    pub startup: StartupHooks,
}

impl RunOptions {
    /// Options with no `--config` override, timed by the system clock.
    pub fn new(snapshot: RequestSnapshot) -> Self {
        Self {
            config_path: None,
            snapshot,
            clock: Arc::new(SystemClock),
            startup: StartupHooks::default(),
        }
    }

    /// Replaces the clock request timing reads.
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Replaces the startup test seams.
    pub fn with_startup_hooks(mut self, hooks: StartupHooks) -> Self {
        self.startup = hooks;
        self
    }
}

/// Test seams over the server's background startup work. The binary uses
/// the default: no gate, no observer.
#[derive(Debug, Default)]
pub struct StartupHooks {
    /// When set, the workspace file-list walk starts only after this
    /// receives a message or disconnects, so a test can observe the server
    /// before the list is ready.
    pub file_list_gate: Option<Receiver<()>>,
    /// When set, every index build round waits, after its store pass and
    /// before handing its result to the dispatch thread, until this receives
    /// a message or disconnects, so a test can change the workspace while the
    /// round's reading goes stale.
    pub index_round_gate: Option<Receiver<()>>,
    /// When set, the registry worker waits, after reporting
    /// [`StartupEvent::RegistryPreparing`] and before preparing each job
    /// (startup's phases excepted), until this receives a message or
    /// disconnects, so a test can hold a preparation while it talks to the
    /// server.
    pub registry_gate: Option<Receiver<()>>,
    /// When set, the registry worker waits, after reporting
    /// [`StartupEvent::PresentationPreparing`] and before preparing each host
    /// presentation, until this receives a message or disconnects. While it
    /// waits the worker runs no other job.
    pub presentation_gate: Option<Receiver<()>>,
    /// When set, a workspace pass on the registry worker waits, after
    /// reporting [`StartupEvent::WorkspaceProbePreparing`] and before
    /// preparing each probe, until this receives a message or disconnects,
    /// so a test can hold a pass between two probes.
    pub registry_probe_gate: Option<Receiver<()>>,
    /// When set, each probe preparation a startup phase runs on the
    /// registry worker waits, after reading its inputs and reporting
    /// [`StartupEvent::StartupProbePreparing`] and before installing its
    /// result, until this receives a message or disconnects, so a test can
    /// hold startup's preparation in flight while discovery, requests, and
    /// changes proceed. A probe that is still fresh prepares nothing and
    /// does not wait.
    pub startup_probe_gate: Option<Receiver<()>>,
    /// When set, the slot worker waits, after reporting
    /// [`StartupEvent::SlotPreparing`] and before resolving each job, until
    /// this receives a message or disconnects, so a test can hold a
    /// schema-slot resolution while requests and edits proceed.
    pub slot_gate: Option<Receiver<()>>,
    /// When set, the symbol worker waits, after reporting
    /// [`StartupEvent::SymbolRefreshing`] and before running each symbol
    /// index refresh, until this receives a message or disconnects, so a test
    /// controls when a refresh completes while requests are served from what
    /// is stored.
    pub symbol_gate: Option<Receiver<()>>,
    /// When set, the slot worker answers property observations' remote
    /// reads from the transport cache under this cache root (as
    /// `md compose --cache-root` would) instead of each document's base
    /// folder, so a test can seed a temporary cache.
    pub slot_cache_root: Option<PathBuf>,
    /// Receives a [`StartupEvent`] as each background step completes.
    pub observer: Option<Sender<StartupEvent>>,
    /// Replaces [`REGISTRATION_SETTLE`](crate::overlay::hosts::REGISTRATION_SETTLE),
    /// how long changed host-registration inputs must be quiet before they
    /// reload, so a test can reload at once (`Duration::ZERO`) or drive the
    /// window with a [`ManualClock`](crate::clock::ManualClock).
    pub registration_settle: Option<Duration>,
    /// When set, and [`observer`](Self::observer) is too, a
    /// `dmls/test/hold` notification blocks dispatch until this receives a
    /// message or disconnects, so a test can queue messages behind it. While
    /// set, the inbox reports each message it reads ahead as
    /// [`StartupEvent::InboxAdmitted`].
    pub inbox_gate: Option<Receiver<()>>,
    /// When set, no host presentation is prepared, as if preparing each had
    /// failed, so a test of nothing one could change does not pay for it.
    pub skip_presentations: bool,
}

/// A background step that completed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupEvent {
    /// Every startup workspace scope's trigger registry is prepared,
    /// including those of the repositories the file-list walk found, and the
    /// registry line is logged. Follows
    /// [`FileListInstalled`](Self::FileListInstalled) and the last
    /// [`StartupPhaseFinished`](Self::StartupPhaseFinished), and precedes the
    /// startup [`RegistryPrepared`](Self::RegistryPrepared).
    RegistryReady,
    /// The workspace file list is installed and open documents' diagnostics
    /// were published against it.
    FileListInstalled,
    /// An index build round finished its store pass (sent from the worker,
    /// before the [`StartupHooks::index_round_gate`] wait).
    IndexRoundRead,
    /// The registry worker took a job (sent from the worker, before the
    /// [`StartupHooks::registry_gate`] wait).
    RegistryPreparing,
    /// A workspace pass on the registry worker is about to prepare its next
    /// probe (sent from the worker, after it ran the document jobs waiting
    /// then and before the [`StartupHooks::registry_probe_gate`] wait).
    WorkspaceProbePreparing,
    /// A startup phase on the registry worker read a probe's inputs and is
    /// about to install its result (sent from the worker, before the
    /// [`StartupHooks::startup_probe_gate`] wait).
    StartupProbePreparing(StartupPhase),
    /// The dispatch thread handled the end of a startup phase.
    StartupPhaseFinished(StartupPhase),
    /// A trigger-registry preparation finished on `thread` and the dispatch
    /// thread handled its result: answered the requests that waited on it,
    /// and asked for the diagnostics that did, which the next flush
    /// publishes.
    RegistryPrepared {
        job: RegistryJobKind,
        thread: std::thread::ThreadId,
    },
    /// The number of trigger-registry jobs queued or running changed to
    /// this (sent from the dispatch thread as it queues a job, and after it
    /// has handled a finished one). Diagnostics a finished job released may
    /// still be pending, and publishing them may queue another job.
    RegistryJobsOutstanding(usize),
    /// The registry worker took a host presentation (sent from the worker,
    /// before the [`StartupHooks::presentation_gate`] wait).
    PresentationPreparing,
    /// The dispatch thread handled a finished host presentation:
    /// `installed` when hover and completion now read it, `false` when the
    /// registrations it presents were replaced meanwhile or it failed.
    PresentationPrepared { installed: bool },
    /// The number of host presentations queued or running changed to this.
    /// They are never counted in
    /// [`RegistryJobsOutstanding`](Self::RegistryJobsOutstanding). One that
    /// a registry job caused is counted here before that job's end is.
    PresentationJobsOutstanding(usize),
    /// The dispatch thread queued a schema-slot job on the slot worker.
    SlotJobQueued,
    /// The slot worker took a job (sent from the worker, before the
    /// [`StartupHooks::slot_gate`] wait).
    SlotPreparing,
    /// The dispatch thread handled a finished slot job: `installed` when its
    /// snapshot replaced the document's (whose diagnostics the next
    /// flush republishes), `false` when a newer job or a cancellation superseded
    /// it.
    SlotPrepared { installed: bool },
    /// The dispatch thread queued a symbol index refresh on the symbol
    /// worker (one per checkout, selection, and database at a time).
    SymbolRefreshQueued,
    /// The symbol worker took a refresh (sent from the worker, before the
    /// [`StartupHooks::symbol_gate`] wait).
    SymbolRefreshing,
    /// The dispatch thread handled a finished symbol refresh: `published`
    /// when it changed what an answer may hold, so the documents whose
    /// resolutions listed its scope were marked stale and refreshed.
    SymbolsRefreshed { published: bool },
    /// The dispatch thread reached the `dmls/test/barrier` notification
    /// carrying this token: every message before it has been handled, the
    /// diagnostics pending then have been published (those waiting on a
    /// worker job excepted), and the worker jobs they demanded have been
    /// submitted.
    Barrier(u64),
    /// The inbox read a request or notification ahead of dispatch, which can
    /// now see it. Sent only while [`StartupHooks::inbox_gate`] is set, from
    /// the inbox thread.
    InboxAdmitted { method: String },
    /// The dispatch thread reached a `dmls/test/hold` and now waits on
    /// [`StartupHooks::inbox_gate`].
    InboxHeld,
}

/// A result background work hands to the dispatch thread, which owns every
/// index mutation.
enum Internal {
    /// The registry worker finished a startup phase, `preparing` long, after
    /// which the prepared registries summarize as `summary`.
    StartupPhase {
        phase: StartupPhase,
        preparing: Duration,
        summary: RegistrySummary,
        thread: std::thread::ThreadId,
    },
    /// The registry worker finished a job: `path` is the document a
    /// [`RegistryJob::Document`] prepared.
    RegistryPrepared {
        job: RegistryJobKind,
        path: Option<PathBuf>,
        thread: std::thread::ThreadId,
    },
    /// The registry worker finished a host presentation.
    PresentationPrepared { installed: bool },
    /// An index build round's store pass finished.
    IndexRound {
        build: u64,
        facts: PassReport,
    },
    /// The slot worker finished a job.
    SlotPrepared(Box<crate::slot_jobs::SlotResult>),
    /// The symbol worker finished a refresh.
    SymbolsRefreshed(Box<crate::symbol_jobs::SymbolJobResult>),
    /// The startup file-list walk finished. The dispatch thread ends the
    /// progress once the list is installed, so a client that sees the end
    /// sees diagnostics computed against the list.
    FileList {
        report: DiscoveryReport,
        elapsed_ms: u128,
        progress: LspProgress,
    },
}

/// Performs the `initialize` handshake and runs the router until `exit`.
///
/// ## Errors
///
/// Returns a [`ServerError`] for protocol-fatal conditions; per-request
/// failures are answered as LSP error responses instead.
pub fn run_server(connection: Connection, options: RunOptions) -> Result<(), ServerError> {
    let (initialize_id, initialize_params) = connection.initialize_start()?;
    let params: InitializeParams = serde_json::from_value(initialize_params)?;

    let encoding = negotiate_position_encoding(&params.capabilities);
    let profile = ClientProfile::from_initialize(&params, encoding);
    tracing::info!(
        client = profile.client_name.as_deref().unwrap_or("unknown"),
        version = profile.client_version.as_deref().unwrap_or("unknown"),
        ?encoding,
        "initializing"
    );

    let result = InitializeResult {
        capabilities: server_capabilities(&profile),
        server_info: Some(ServerInfo {
            name: "dmls".to_string(),
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
        }),
    };
    connection.initialize_finish(initialize_id, serde_json::to_value(result)?)?;

    let roots = workspace_roots(&params);
    let config = ConfigState::load(roots.clone(), options.config_path);
    show_config_diagnostics(&connection.sender, &config);

    let wiki_roots = crate::workspace::resolve_wiki_roots(
        &roots,
        config.effective().wiki.wiki_root.as_deref(),
    );
    let store_inputs = facts::StoreInputs::from_snapshot(&options.snapshot);
    let contexts = Arc::new(RepositoryContexts::new(options.snapshot));
    let index = Arc::new(Mutex::new(WorkspaceIndex::new(
        Arc::clone(&contexts) as Arc<dyn crate::graph::DocumentContexts>
    )));
    let snapshot = {
        let mut guard = index.lock().expect("fresh index lock");
        guard.set_wiki_roots(wiki_roots);
        SharedSnapshot::new(guard.snapshot())
    };

    let watch_mode = WatchMode::for_profile(&profile);
    // The rescan fallback learns of a changed discovery input by comparing
    // scans, so it needs a baseline from startup.
    let discovery_baseline = match watch_mode {
        WatchMode::ServerRescan => {
            roots.iter().map(|root| (root.clone(), scan_discovery_inputs(root))).collect()
        }
        WatchMode::ClientWatched => HashMap::new(),
    };
    let overlay = Arc::new(OverlayState::default());
    let (internal_tx, internal_rx) = crossbeam_channel::unbounded();
    // Background threads log through the server thread's subscriber.
    let dispatch = tracing::dispatcher::get_default(Clone::clone);
    let workspace = workspace_identifier(&params, &roots);
    let registry_jobs = spawn_registry_worker(RegistryWorker {
        internal: internal_tx.clone(),
        observer: options.startup.observer.clone(),
        gate: options.startup.registry_gate,
        presentation_gate: options.startup.presentation_gate,
        probe_gate: options.startup.registry_probe_gate,
        startup_probe_gate: options.startup.startup_probe_gate,
        roots: roots.clone(),
        overlay: Arc::clone(&overlay),
        contexts: Arc::clone(&contexts),
        clock: Arc::clone(&options.clock),
        workspace: workspace.clone(),
        dispatch: dispatch.clone(),
    });
    // The slot store's expiry deadlines and observation times read the
    // server's clock (wall and monotonic, paired).
    overlay.slots().set_clock(Arc::clone(&options.clock));
    overlay.slots().set_cache_root(options.startup.slot_cache_root.clone());
    // Host-registration settle deadlines are on the same clock.
    overlay.set_registration_settle(
        options.startup.registration_settle.unwrap_or(crate::overlay::hosts::REGISTRATION_SETTLE),
    );
    let slot_jobs = {
        let internal = internal_tx.clone();
        let observer = options.startup.observer.clone();
        crate::slot_jobs::spawn_slot_worker(
            move |result| {
                let _ = internal.send(Internal::SlotPrepared(Box::new(result)));
            },
            move || {
                if let Some(observer) = &observer {
                    let _ = observer.send(StartupEvent::SlotPreparing);
                }
            },
            crate::slot_jobs::SlotWorkerHooks { gate: options.startup.slot_gate },
            dispatch.clone(),
        )
    };
    let symbol_jobs = {
        let internal = internal_tx.clone();
        let observer = options.startup.observer.clone();
        crate::symbol_jobs::spawn_symbol_worker(
            move |result| {
                let _ = internal.send(Internal::SymbolsRefreshed(Box::new(result)));
            },
            move || {
                if let Some(observer) = &observer {
                    let _ = observer.send(StartupEvent::SymbolRefreshing);
                }
            },
            options.startup.symbol_gate,
            dispatch.clone(),
        )
    };
    let mut registries = PendingRegistries::new(registry_jobs, options.startup.observer.clone());
    registries.begin_startup();
    spawn_startup(StartupWork {
        internal: internal_tx.clone(),
        sender: connection.sender.clone(),
        roots: roots.clone(),
        workspace_config: config.effective().workspace.clone(),
        progress_enabled: profile.supports_work_done_progress,
        gate: options.startup.file_list_gate,
        clock: Arc::clone(&options.clock),
        dispatch,
    });

    let diagnostics = DiagnosticsScheduler::new(connection.sender.clone());
    let state = ServerState {
        documents: DocumentStore::new(encoding),
        config,
        profile,
        roots,
        index,
        snapshot,
        registry: ProviderRegistry::with_substrate(),
        diagnostics,
        overlay,
        watch_mode,
        contexts,
        repositories: BTreeSet::new(),
        outside_repositories: BTreeSet::new(),
        discovery_baseline,
        discovery_watch_fallback: false,
        schema_watch_fallback: false,
        registries: std::cell::RefCell::new(registries),
        timings: RequestTimings::start(Arc::clone(&options.clock)),
        clock: options.clock,
        workspace,
        facts: Arc::new(Mutex::new(None)),
        facts_events: std::cell::RefCell::new(facts::FactsEvents::default()),
        store_inputs,
        slot_jobs,
        symbol_jobs,
        symbol_refreshes: Default::default(),
        registration_files: std::cell::RefCell::default(),
        hosts_generation: std::cell::Cell::new(0),
        sequence_sources: Default::default(),
        pending: Default::default(),
        graph_facts: Default::default(),
        analyses: Default::default(),
        state_epoch: std::cell::Cell::new(0),
    };
    let mut router = Router::new(connection, state).with_internal(
        (internal_tx, internal_rx),
        options.startup.observer,
        options.startup.index_round_gate,
        options.startup.inbox_gate,
        options.startup.skip_presentations,
    );
    router.register_workspace_watchers(false);
    router.run()
}

/// Sends a `client/registerCapability` for one watcher registration under
/// `request_id`, replacing an earlier registration with the same id first
/// (`client/unregisterCapability`) when `replace` is set. Fire-and-forget:
/// the router reads the client's answer only to detect a rejection.
fn send_watch_registration(
    sender: &Sender<Message>,
    registration: lsp_types::Registration,
    request_id: &str,
    replace: bool,
) {
    if replace {
        send_watch_unregistration(sender, &registration.id, &registration.method, request_id);
    }
    let params = RegistrationParams {
        registrations: vec![registration],
    };
    let Ok(value) = serde_json::to_value(params) else {
        return;
    };
    let request = Request::new(
        RequestId::from(request_id.to_string()),
        RegisterCapability::METHOD.to_string(),
        value,
    );
    let _ = sender.send(Message::Request(request));
}

/// Withdraws the watcher registration `id` under `{request_id}/unregister`.
fn send_watch_unregistration(sender: &Sender<Message>, id: &str, method: &str, request_id: &str) {
    let params = lsp_types::UnregistrationParams {
        unregisterations: vec![lsp_types::Unregistration { id: id.to_string(), method: method.to_string() }],
    };
    if let Ok(value) = serde_json::to_value(params) {
        let request = Request::new(
            RequestId::from(format!("{request_id}/unregister")),
            lsp_types::request::UnregisterCapability::METHOD.to_string(),
            value,
        );
        let _ = sender.send(Message::Request(request));
    }
}

/// The watcher registrations DMLS has sent, so a client rejection can switch
/// the affected inputs to the save-driven fallback.
#[derive(Debug, Default)]
struct WatchLedger {
    /// Outstanding workspace-watcher registration request ids.
    workspace: HashSet<RequestId>,
    /// Outstanding schema-location registration request ids.
    schema: HashSet<RequestId>,
    /// The folders the last schema-location registration watches.
    schema_folders: std::collections::BTreeSet<crate::workspace::watch::WatchedFolder>,
    /// The folders it watches at any depth, for recursive references.
    search_roots: std::collections::BTreeSet<PathBuf>,
    /// Whether a schema-location registration was ever sent.
    schema_registered: bool,
    /// Outstanding schema-slot registration request ids.
    slot: HashSet<RequestId>,
    /// The paths the last schema-slot registration watches.
    slot_paths: std::collections::BTreeSet<PathBuf>,
    /// The folders it watches for source files, for symbol queries.
    symbol_roots: std::collections::BTreeSet<PathBuf>,
    /// Whether a schema-slot registration is in force.
    slot_registered: bool,
    /// Outstanding repository discovery-input registration request ids.
    discovery: HashSet<RequestId>,
    /// The repositories the last discovery-input registration watches.
    discovery_roots: std::collections::BTreeSet<PathBuf>,
    next: u64,
}

impl WatchLedger {
    fn issue(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("dmls/{prefix}/{}", self.next)
    }
}

/// What the background startup thread needs.
struct StartupWork {
    internal: Sender<Internal>,
    sender: Sender<Message>,
    roots: Vec<PathBuf>,
    workspace_config: crate::config::WorkspaceConfig,
    progress_enabled: bool,
    gate: Option<Receiver<()>>,
    clock: Arc<dyn Clock>,
    dispatch: tracing::Dispatch,
}

/// Spawns startup's file discovery: the file-list walk, which reads no file
/// contents, finds the repositories below the workspace folders, and
/// reports `window/workDoneProgress`. It starts at once and prepares no
/// registry; startup's preparation runs on the registry worker meanwhile
/// (see [`crate::registry_jobs`]). The dispatch thread installs the list as
/// soon as it arrives and, once the worker's initial phase is done too,
/// queues the discovered repositories' phase.
fn spawn_startup(work: StartupWork) {
    std::thread::spawn(move || {
        let _logging = tracing::dispatcher::set_default(&work.dispatch);
        if let Some(gate) = work.gate {
            let _ = gate.recv();
        }
        let reporter = LspProgress::new(work.sender, work.progress_enabled, LspProgress::STARTUP_TOKEN);
        reporter.begin("Listing workspace files");
        let started = work.clock.now();
        let report = list_files(&work.roots, &work.workspace_config);
        let elapsed_ms = work.clock.now().saturating_duration_since(started).as_millis();
        let _ = work.internal.send(Internal::FileList { report, elapsed_ms, progress: reporter });
    });
}

/// What the registry worker needs.
struct RegistryWorker {
    internal: Sender<Internal>,
    observer: Option<Sender<StartupEvent>>,
    gate: Option<Receiver<()>>,
    presentation_gate: Option<Receiver<()>>,
    probe_gate: Option<Receiver<()>>,
    startup_probe_gate: Option<Receiver<()>>,
    roots: Vec<PathBuf>,
    overlay: Arc<OverlayState>,
    contexts: Arc<RepositoryContexts>,
    clock: Arc<dyn Clock>,
    /// The workspace identifier the pass line reports.
    workspace: String,
    dispatch: tracing::Dispatch,
}

/// What one pass (a startup phase or a workspace pass) did. Document jobs
/// that interrupted it are not part of it.
#[derive(Default)]
struct RegistryPass {
    /// The time spent building the probe list and preparing probes.
    preparing: Duration,
    probes: usize,
    prepared: usize,
    fresh: usize,
    failed: usize,
    payload: PayloadMemoCounts,
}

/// Spawns the thread that prepares every trigger registry the server
/// prepares (see [`crate::registry_jobs`]) and reports each job's result
/// through the dispatch loop. One thread, one job at a time, so no two
/// server preparations overlap.
///
/// Document jobs come first, then startup phases, then a workspace pass,
/// then host presentations. A pass (startup phase or workspace) builds its
/// probe list when it starts, from the repositories and contexts current
/// then, and before each probe (the first included) runs every document job
/// waiting, reporting each as it finishes, so a request parked on its
/// document waits for at most the probe in progress. A probe is never
/// interrupted.
///
/// ## Returns
///
/// The job queue. The worker stops when the queue is closed (the server
/// state was dropped) or the dispatch loop no longer listens.
fn spawn_registry_worker(work: RegistryWorker) -> Arc<RegistryQueue> {
    let queue = Arc::new(RegistryQueue::new());
    let jobs = Arc::clone(&queue);
    std::thread::spawn(move || {
        let _logging = tracing::dispatcher::set_default(&work.dispatch);
        while let Some(job) = jobs.next() {
            let listening = match job {
                RegistryJob::Document(need) => work.run_document(*need),
                RegistryJob::Workspace => work.run_workspace(&jobs),
                RegistryJob::Startup(phase) => work.run_startup(phase, &jobs),
                RegistryJob::Presentation(job) => work.run_presentation(*job),
            };
            if !listening {
                return;
            }
        }
    });
    queue
}

impl RegistryWorker {
    /// Reports that a job was taken and waits on the test gate, if any.
    fn hold(&self) {
        if let Some(observer) = &self.observer {
            let _ = observer.send(StartupEvent::RegistryPreparing);
        }
        if let Some(gate) = &self.gate {
            let _ = gate.recv();
        }
    }

    /// Prepares one document's registry and reports it.
    ///
    /// ## Returns
    ///
    /// Whether the dispatch loop still listens.
    fn run_document(&self, need: RegistryNeed) -> bool {
        // Takes over payload counting so a pass this job interrupts does not
        // count the job's lookups.
        let _own_tally = PayloadMemoTally::start();
        self.hold();
        self.overlay.prepare_need(&need, &self.roots);
        self.report(RegistryJobKind::Document, Some(need.path))
    }

    /// Runs one workspace pass, yielding to document jobs between probes.
    ///
    /// ## Returns
    ///
    /// Whether the dispatch loop still listens.
    fn run_workspace(&self, queue: &RegistryQueue) -> bool {
        self.hold();
        let before_probe = || {
            if let Some(observer) = &self.observer {
                let _ = observer.send(StartupEvent::WorkspaceProbePreparing);
            }
            if let Some(gate) = &self.probe_gate {
                let _ = gate.recv();
            }
        };
        let Some(pass) = self.run_pass(queue, &before_probe, &|| {}) else {
            return false;
        };
        log_workspace_pass(&pass, &self.workspace);
        queue.finish_workspace();
        self.report(RegistryJobKind::Workspace, None)
    }

    /// Runs one startup phase, yielding to document jobs between probes, and
    /// reports its preparation time and the registry summary after it.
    ///
    /// ## Returns
    ///
    /// Whether the dispatch loop still listens.
    fn run_startup(&self, phase: StartupPhase, queue: &RegistryQueue) -> bool {
        let before_install = || {
            if let Some(observer) = &self.observer {
                let _ = observer.send(StartupEvent::StartupProbePreparing(phase));
            }
            if let Some(gate) = &self.startup_probe_gate {
                let _ = gate.recv();
            }
        };
        let Some(RegistryPass { preparing, .. }) = self.run_pass(queue, &|| {}, &before_install) else {
            return false;
        };
        let summary = self.overlay.trigger_registry_summary();
        let thread = std::thread::current().id();
        self.internal.send(Internal::StartupPhase { phase, preparing, summary, thread }).is_ok()
    }

    /// Prepares and installs one host presentation and reports it.
    ///
    /// ## Returns
    ///
    /// Whether the dispatch loop still listens.
    fn run_presentation(&self, job: PresentationJob) -> bool {
        if let Some(observer) = &self.observer {
            let _ = observer.send(StartupEvent::PresentationPreparing);
        }
        if let Some(gate) = &self.presentation_gate {
            let _ = gate.recv();
        }
        let installed = self.overlay.prepare_presentation(job);
        self.internal.send(Internal::PresentationPrepared { installed }).is_ok()
    }

    /// Prepares every workspace probe, running the document jobs waiting
    /// before the probe list is built and before each probe. The test seams
    /// `before_probe` (before each probe) and `before_install` (inside a
    /// probe preparation that ran, before its install) report and wait on
    /// gates.
    ///
    /// ## Returns
    ///
    /// What the pass did, its preparation time including `before_install`
    /// (so a gated preparation reads long), or `None` once the dispatch loop
    /// no longer listens.
    fn run_pass(
        &self,
        queue: &RegistryQueue,
        before_probe: &dyn Fn(),
        before_install: &dyn Fn(),
    ) -> Option<RegistryPass> {
        if !self.run_waiting_documents(queue) {
            return None;
        }
        let tally = PayloadMemoTally::start();
        let started = self.clock.now();
        let probes = self.overlay.workspace_probes(&self.roots, &self.contexts);
        let mut pass = RegistryPass {
            preparing: self.clock.now().saturating_duration_since(started),
            probes: probes.len(),
            ..RegistryPass::default()
        };
        for probe in probes {
            if !self.run_waiting_documents(queue) {
                return None;
            }
            before_probe();
            let started = self.clock.now();
            let outcome = self.overlay.prepare_workspace_probe(&probe, &self.roots, &self.contexts, before_install);
            pass.preparing += self.clock.now().saturating_duration_since(started);
            match outcome {
                ProbeOutcome::Fresh => pass.fresh += 1,
                ProbeOutcome::Prepared => pass.prepared += 1,
                ProbeOutcome::Failed => pass.failed += 1,
            }
        }
        pass.payload = tally.counts();
        Some(pass)
    }

    /// Runs every document job queued now.
    fn run_waiting_documents(&self, queue: &RegistryQueue) -> bool {
        while let Some(need) = queue.next_document() {
            if !self.run_document(need) {
                return false;
            }
        }
        true
    }

    fn report(&self, job: RegistryJobKind, path: Option<PathBuf>) -> bool {
        let thread = std::thread::current().id();
        self.internal.send(Internal::RegistryPrepared { job, path, thread }).is_ok()
    }
}

/// The rename requests, which re-read the files they edit and, in fallback
/// watch mode, revalidate the index store first.
const RENAMES: &[&str] = &[Rename::METHOD, WillRenameFiles::METHOD];

/// The request methods whose handlers build a document's overlay, and so
/// wait for its trigger registry.
const SCHEMA_DEPENDENT: &[&str] = &[
    DocumentSymbolRequest::METHOD,
    GotoDefinition::METHOD,
    DocumentLinkRequest::METHOD,
    References::METHOD,
    DocumentHighlightRequest::METHOD,
    FoldingRangeRequest::METHOD,
    HoverRequest::METHOD,
    SemanticTokensFullRequest::METHOD,
    SemanticTokensRangeRequest::METHOD,
    Completion::METHOD,
    CodeActionRequest::METHOD,
    Formatting::METHOD,
];

/// Mutable server state shared by all handlers.
pub struct ServerState {
    /// Open documents (client buffer authoritative).
    pub documents: DocumentStore,
    /// Layered configuration.
    pub config: ConfigState,
    /// Per-client capability gates.
    pub profile: ClientProfile,
    /// Workspace roots (for watch rescans and path resolution).
    pub roots: Vec<PathBuf>,
    /// The workspace index (parse products + live snapshot).
    pub index: Arc<Mutex<WorkspaceIndex>>,
    /// The snapshot readers load.
    pub snapshot: SharedSnapshot,
    /// The ordered provider chain answering feature requests.
    pub registry: ProviderRegistry,
    /// Push-diagnostics scheduler/publisher.
    pub diagnostics: DiagnosticsScheduler,
    /// Frontmatter overlay caches (last-good AST + effective schema).
    pub overlay: Arc<OverlayState>,
    /// How this client learns about on-disk changes. `ServerRescan` drives a
    /// save-triggered rescan for unopened files; `ClientWatched` relies on
    /// `didChangeWatchedFiles`.
    pub watch_mode: WatchMode,
    /// One file-resolution context per repository, shared with the graph.
    pub contexts: Arc<RepositoryContexts>,
    /// The repository roots [`Self::track_repositories`] has seen.
    repositories: BTreeSet<PathBuf>,
    /// Those no workspace folder holds, which the workspace watches miss.
    outside_repositories: BTreeSet<PathBuf>,
    /// Discovery-input hashes from the last scan of each
    /// [compared root](Self::compared_discovery_roots).
    discovery_baseline: HashMap<PathBuf, HashMap<PathBuf, u64>>,
    /// The client rejected the watches of `outside_repositories`, so every
    /// save compares their discovery inputs instead.
    discovery_watch_fallback: bool,
    /// Schema inputs outside the workspace globs have no watcher (the client
    /// cannot root one at a folder, or rejected it), so every save marks the
    /// trigger registries stale.
    schema_watch_fallback: bool,
    /// Document registry preparations queued on the registry worker, and the
    /// requests and diagnostics refreshes waiting on them.
    registries: std::cell::RefCell<PendingRegistries>,
    /// The clock every message's [`RequestTimings`] reads.
    clock: Arc<dyn Clock>,
    /// The message being dispatched; the router replaces it at each dequeue.
    timings: RequestTimings,
    /// The workspace identifier every workspace log line carries.
    workspace: String,
    /// Every root's stored facts, opened by the first build round and
    /// written by build rounds' threads (see [`facts`]).
    facts: Arc<Mutex<Option<WorkspaceFacts>>>,
    /// Changes the facts have not applied yet.
    facts_events: std::cell::RefCell<facts::FactsEvents>,
    /// Where the stores live, from the request snapshot.
    store_inputs: facts::StoreInputs,
    /// The slot worker's job queue.
    slot_jobs: Sender<crate::slot_jobs::SlotJob>,
    /// The symbol worker's refresh queue.
    symbol_jobs: Sender<crate::symbol_jobs::SymbolJob>,
    /// The symbol scopes the open documents ask about.
    symbol_refreshes: crate::symbol_jobs::SymbolRefreshes,
    /// The configuration-level host registration warnings last published,
    /// by the normalized path of the file each names.
    registration_files: std::cell::RefCell<HashMap<PathBuf, Vec<lsp_types::Diagnostic>>>,
    /// The [`OverlayState::hosts_generation`] the open documents were last
    /// refreshed at.
    hosts_generation: std::cell::Cell<u64>,
    /// Current cross-file sequence findings published by each open owner.
    sequence_sources: std::cell::RefCell<HashMap<Uri, Vec<crate::overlay::sequence_states::Finding>>>,
    /// Edits to index and diagnostics to publish before the loop next idles.
    pending: std::cell::RefCell<PendingRefresh>,
    /// The [`GraphFacts`] each open document's diagnostics were last
    /// computed from.
    graph_facts: std::cell::RefCell<HashMap<Uri, u64>>,
    /// Each open document's overlay and provider diagnostics.
    analyses: AnalysisMemo,
    /// Advances whenever dispatch may have changed something an overlay or
    /// a diagnostic is computed from (see [`Self::state_changed`]).
    state_epoch: std::cell::Cell<u64>,
}

impl ServerState {
    /// Retires every kept analysis. Called before handling any message,
    /// background result, or timer that can change state; an edit counts
    /// once it is committed. Requests that only read never call it.
    fn state_changed(&self) {
        self.state_epoch.set(self.state_epoch.get() + 1);
    }

    /// Asks for `uri`'s diagnostics to be published again (see
    /// [`Router::flush_refresh`]).
    fn request_refresh(&self, uri: &Uri) {
        self.pending.borrow_mut().request(uri, self.clock.now());
    }

    /// Asks for every open document's diagnostics to be published again: for
    /// a change no record narrows to the documents it reaches.
    fn request_refresh_all(&self) {
        self.pending.borrow_mut().request_all(self.clock.now());
    }

    /// Asks for the diagnostics of every open document a change reaches to
    /// be published again: those in `owners`, whose recorded inputs it
    /// touched, and those whose graph facts differ from the ones their
    /// diagnostics were computed from. Call it once the change is applied
    /// everywhere.
    fn request_affected(&self, owners: &InputOwners) {
        if owners.registries_stale {
            self.request_refresh_all();
        }
        if self.pending.borrow().covers_all() {
            return;
        }
        let snapshot = self.snapshot.load();
        let facts = GraphFacts::new(&snapshot);
        let computed_from = self.graph_facts.borrow();
        for uri in self.documents.open_uris() {
            let owns = owners.uris.contains(uri.as_str())
                || (!owners.paths.is_empty()
                    && self.document_resolution(&uri).is_some_and(|(path, _)| owners.paths.contains(&path)));
            let moved =
                || uri_to_file_path(&uri).is_some_and(|path| computed_from.get(&uri) != Some(&facts.of(&path)));
            if owns || moved() {
                self.request_refresh(&uri);
            }
        }
    }

    /// Reads what every open document needs from the files it references
    /// ([`Self::prepare_document`]), so a file a change left unread is not
    /// taken for one whose contents changed, or missed as one.
    fn prepare_open_documents(&self) {
        for uri in self.documents.open_uris() {
            self.prepare_document(&uri);
        }
    }

    /// Brings the index and the schema buffers up to date with every edit
    /// applied since the last commit, and asks for the refresh of every
    /// document the edits reach. Nothing that reads or changes document
    /// state may run before it, or positions would not match the text.
    fn commit_edits(&self) {
        let edited = self.pending.borrow_mut().take_unindexed();
        if edited.is_empty() {
            return;
        }
        self.state_changed();
        let mut owners = InputOwners::default();
        for uri in edited {
            let Some(text) = self.documents.get(&uri).map(|open| open.text()) else {
                continue;
            };
            if catch_unwind(AssertUnwindSafe(|| {
                owners.extend(self.note_schema_buffer(&uri, Some(text)));
                self.index_buffer(&uri, text);
            }))
            .is_err()
            {
                tracing::error!(uri = uri.as_str(), "indexing an edit panicked");
            }
        }
        self.request_affected(&owners);
    }

    /// Re-indexes an open buffer into the workspace index and publishes the
    /// resulting snapshot. A URI without a filesystem path is ignored.
    fn index_buffer(&self, uri: &lsp_types::Uri, text: &str) {
        let Some(path) = uri_to_file_path(uri) else {
            return;
        };
        self.timings.time(Stage::IndexBuild, || {
            let mut index = self.index.lock().expect("index lock poisoned");
            index.open_buffer(&path, text);
            self.snapshot.store(index.snapshot());
        });
    }

    /// Records an open buffer's unsaved text (`None` once it closes), whatever
    /// its extension, for the kind registries, YAML documents' schema
    /// resolution, and slot jobs, which read a buffer in place of its file; a registry that read other text
    /// goes stale and is prepared again before the documents it serves are
    /// refreshed.
    ///
    /// ## Returns
    ///
    /// The documents that read the buffer.
    fn note_schema_buffer(&self, uri: &Uri, text: Option<&str>) -> InputOwners {
        let Some(path) = uri_to_file_path(uri) else {
            return InputOwners::default();
        };
        self.timings.time(Stage::IndexBuild, || {
            let mut owners = self.overlay.set_schema_buffer(&path, text);
            // A slot reads an open buffer in place of its file.
            owners.paths.extend(self.overlay.slots().invalidate_paths(&[path]));
            owners
        })
    }

    /// Applies on-disk changes at `paths` to the slot resolutions that read
    /// them and to the symbol scopes they lie in.
    ///
    /// A `.darkmatter.yaml` holds the permissions every slot read is judged
    /// by, and no resolution records having read one, so a change to it
    /// makes every resolution stale.
    ///
    /// ## Returns
    ///
    /// The documents whose resolutions went stale.
    fn slot_inputs_changed(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        let slots = self.overlay.slots();
        if paths.iter().any(|path| path.ends_with(darkmatter::config::schema::CONFIG_FILE_NAME)) {
            self.symbol_refreshes.clear();
            return slots.invalidate_all();
        }
        let stale = slots.invalidate_paths(paths);
        self.symbol_refreshes.documents_stale(&stale);
        self.symbol_refreshes.source_changed(paths);
        stale
    }

    /// Restores the disk view of a closed buffer in the workspace index,
    /// and hands the path to the index store, whose row the buffer had
    /// overridden until now.
    fn close_buffer(&self, uri: &Uri) {
        let Some(path) = uri_to_file_path(uri) else {
            return;
        };
        self.timings.time(Stage::IndexBuild, || {
            let mut index = self.index.lock().expect("index lock poisoned");
            index.close_buffer(&path);
            self.snapshot.store(index.snapshot());
        });
        self.facts_changed([path]);
    }

    /// Records a repository a watched change inside a `.git` entry created
    /// or removed below a workspace folder, so the workspace scopes'
    /// preparation queued next covers it without waiting for a relist.
    fn note_repository_change(&self, path: &Path) {
        let mut repository = PathBuf::new();
        for component in path.components() {
            if component.as_os_str() == ".git" {
                if self.roots.iter().any(|root| repository.starts_with(root)) {
                    let present = std::fs::symlink_metadata(repository.join(".git")).is_ok();
                    self.overlay.note_workspace_repository(&repository, present);
                }
                return;
            }
            repository.push(component);
        }
    }

    /// Installs a file-list walk's result in the workspace index, and
    /// records the repositories it found below the workspace folders,
    /// queuing the workspace scopes' preparation when that set changed (a
    /// relist that found a new repository).
    ///
    /// ## Returns
    ///
    /// The Markdown paths that joined or left the list.
    fn install_listing(&self, report: DiscoveryReport) -> Vec<PathBuf> {
        let (repositories_changed, changed) = self.install_file_list(report);
        if repositories_changed {
            self.prepare_workspace_registries();
        }
        changed
    }

    /// [`install_listing`](Self::install_listing) without queuing any
    /// preparation, for startup, whose discovered-scopes phase covers a
    /// changed repository set.
    ///
    /// ## Returns
    ///
    /// Whether the repository set changed, and the Markdown paths that
    /// joined or left the list.
    fn install_file_list(&self, report: DiscoveryReport) -> (bool, Vec<PathBuf>) {
        let complete = report.is_complete();
        let repositories_changed = self.overlay.set_workspace_repositories(report.repositories);
        let markdown = report.files.into_iter().collect();
        let yaml = report.yaml.into_iter().collect();
        let changed = {
            let mut index = self.index.lock().expect("index lock poisoned");
            let changed = index.install_listing(markdown, yaml, complete);
            self.snapshot.store(index.snapshot());
            changed
        };
        self.facts_changed(changed.iter().cloned());
        (repositories_changed, changed)
    }

    /// Lists the workspace again on the dispatch thread (a rescan, or a
    /// discovery configuration or ignore-file change) and installs the list.
    ///
    /// ## Returns
    ///
    /// The Markdown paths that joined or left the list.
    fn relist(&self) -> Vec<PathBuf> {
        let started = std::time::Instant::now();
        let report = list_files(&self.roots, &self.config.effective().workspace);
        tracing::info!(
            markdown = report.files.len(),
            yaml = report.yaml.len(),
            duplicates = report.duplicates.len(),
            elapsed_ms = started.elapsed().as_millis(),
            workspace = %self.workspace,
            "workspace rescan complete"
        );
        self.install_listing(report)
    }

    /// Parses what the open document at `uri` needs from the documents it
    /// references (see [`WorkspaceIndex::prepare_targets`]), publishing a new
    /// snapshot when anything was read.
    fn prepare_document(&self, uri: &Uri) {
        let Some(path) = uri_to_file_path(uri) else {
            return;
        };
        let mut index = self.index.lock().expect("index lock poisoned");
        if index.prepare_targets(&path) {
            self.snapshot.store(index.snapshot());
        }
    }

    /// Parses one referenced document whose headings a request needs (a
    /// hover preview, a definition, a heading completion), unless it is
    /// already parsed and current.
    fn prepare_target(&self, target: Option<PathBuf>) {
        let Some(target) = target else {
            return;
        };
        let mut index = self.index.lock().expect("index lock poisoned");
        if !index.ensure_parsed(&[target]).is_empty() {
            self.snapshot.store(index.snapshot());
        }
    }

    /// The document a request at `position` in `uri` points into: the
    /// target of the link, wiki link, or transclusion under the cursor, or
    /// the document an anchor completion there names.
    fn target_at(&self, uri: &Uri, position: lsp_types::Position) -> Option<PathBuf> {
        let path = uri_to_file_path(uri)?;
        let offset = self.documents.get(uri)?.source_map().lsp_to_byte(position)?;
        let snapshot = self.snapshot.load();
        if let Some(target) = crate::providers::reference_target_at(&snapshot, &path, offset) {
            return Some(target);
        }
        self.with_document(uri, |ctx| crate::providers::completion_heading_target(ctx, offset))
            .flatten()
    }

    /// The documents a references request at `position` in `uri` is about:
    /// the document itself (a heading under the cursor) and the target of
    /// the link, wiki link, or transclusion under the cursor.
    fn reference_targets(&self, uri: &Uri, position: lsp_types::Position) -> Vec<PathBuf> {
        let Some(path) = uri_to_file_path(uri) else {
            return Vec::new();
        };
        let snapshot = self.snapshot.load();
        let target = self
            .documents
            .get(uri)
            .and_then(|open| open.source_map().lsp_to_byte(position))
            .and_then(|offset| crate::providers::reference_target_at(&snapshot, &path, offset));
        std::iter::once(path).chain(target).collect()
    }

    /// The folders holding parsed Markdown dependencies, which the
    /// schema-location watches also cover.
    fn dependency_folders(&self) -> Vec<PathBuf> {
        let index = self.index.lock().expect("index lock poisoned");
        index.dependencies().filter_map(|path| path.parent().map(Path::to_path_buf)).collect()
    }

    /// Re-reads every parsed Markdown dependency (see
    /// [`WorkspaceIndex::recheck_dependencies`]) and, when none changed,
    /// re-resolves every reference so a dependency created since is found;
    /// then publishes the new snapshot.
    fn recheck_dependencies(&self) {
        let mut index = self.index.lock().expect("index lock poisoned");
        if index.recheck_dependencies().is_empty() {
            index.reresolve();
        }
        self.snapshot.store(index.snapshot());
    }

    /// Builds a [`DocumentContext`] for an open document and runs `f` against
    /// it. Returns `None` when the document is not open, or is neither a
    /// `file:` nor an `untitled:` document.
    fn with_document<R>(&self, uri: &Uri, f: impl FnOnce(&DocumentContext) -> R) -> Option<R> {
        let snapshot = self.snapshot.load();
        self.with_document_over(uri, snapshot.as_ref(), f)
    }

    /// [`with_document`](Self::with_document) over `graph` in place of the
    /// live snapshot (a request graph).
    fn with_document_over<R>(
        &self,
        uri: &Uri,
        graph: &WorkspaceGraph,
        f: impl FnOnce(&DocumentContext) -> R,
    ) -> Option<R> {
        let open = self.documents.get(uri)?;
        let (path, resolution) = self.document_resolution(uri)?;
        let doc_id = graph.document_id(&path);
        let inputs = AnalysisInputs {
            epoch: self.state_epoch.get(),
            installed: self.overlay.installed_stamp(&path),
            context: resolution.generation(),
        };
        let kept = self.analyses.overlay(uri, &inputs).or_else(|| {
            let overlay = match self.analyses.outdated_presentation(uri, &inputs)? {
                Some(overlay) => Some(self.overlay.present_again(
                    uri,
                    Some(open.version()),
                    open.text(),
                    &path,
                    &self.roots,
                    &resolution,
                    &overlay,
                )?),
                None => None,
            };
            self.analyses.keep_presentation(uri, inputs, overlay.clone());
            Some(overlay)
        });
        let overlay = kept.unwrap_or_else(|| {
            let (built, unlogged) = validation_timing::carry(|| {
                self.timings.time(Stage::OverlayBuild, || {
                    self.overlay.for_document_timed(
                        uri,
                        Some(open.version()),
                        open.text(),
                        &path,
                        self.config.effective(),
                        &self.roots,
                        &resolution,
                        &self.timings,
                    )
                })
            });
            let overlay = built.map(Arc::new);
            let installed = self.overlay.after_build(inputs.installed, &path);
            self.analyses.keep_overlay(uri, AnalysisInputs { installed, ..inputs }, overlay.clone(), unlogged);
            overlay
        });
        let host = match overlay.as_ref().and_then(|overlay| overlay.host.as_ref()) {
            Some(_) => None,
            None => self.overlay.unframed_host(&path, &resolution),
        };
        let ctx = DocumentContext {
            events: Some(open.events()),
            uri,
            path: &path,
            text: open.text(),
            source_map: open.source_map().as_ref(),
            graph,
            doc_id,
            config: self.config.effective(),
            profile: &self.profile,
            overlay: overlay.as_deref(),
            resolution: &resolution,
            host,
        };
        Some(self.timings.time(Stage::ProviderChain, || f(&ctx)))
    }

    /// The provider chain's diagnostics for the document `ctx` describes,
    /// from the last run when its overlay and the workspace graph are still
    /// the ones it ran over. Publication adds its own findings to a copy.
    fn provider_diagnostics(&self, ctx: &DocumentContext) -> Rc<[lsp_types::Diagnostic]> {
        let live = self.snapshot.load();
        // A request graph is built for one answer, so nothing is kept for it.
        let live = std::ptr::eq(Arc::as_ptr(&live), ctx.graph).then_some(live);
        if let Some(kept) = live.as_ref().and_then(|graph| self.analyses.diagnostics(ctx.uri, graph)) {
            return kept;
        }
        let ((diagnostics, observed), unlogged) =
            validation_timing::carry(|| observed::collect(|| self.registry.diagnostics(ctx)));
        // Here rather than where they are published: a refresh that reuses a
        // request's run observes nothing itself.
        self.overlay.record_schema_reads(ctx.uri, observed);
        let diagnostics: Rc<[_]> = diagnostics.into();
        if let Some(graph) = &live {
            self.analyses.keep_diagnostics(ctx.uri, graph, Rc::clone(&diagnostics), unlogged);
        }
        diagnostics
    }

    /// The path a document is analyzed at and its file-resolution context.
    ///
    /// A `file:` document uses its repository's context. An `untitled:`
    /// buffer borrows the context of the single repository the workspace
    /// folders lie in, and is analyzed as if it sat at that repository's
    /// root; with no single repository it gets the context failure.
    fn document_resolution(&self, uri: &Uri) -> Option<(PathBuf, DocumentResolution)> {
        if let Some(path) = uri_to_file_path(uri) {
            let resolution = self.contexts.for_document(&path);
            return Some((path, resolution));
        }
        let name = untitled_name(uri)?;
        let resolution = self.contexts.for_untitled(&self.roots);
        let path = match resolution.context() {
            Ok(context) => context.request_cwd().join(&name),
            Err(_) => PathBuf::from(&name),
        };
        Some((path, resolution))
    }

    /// The trigger registry the open document at `uri` needs prepared, or
    /// `None` when it needs none or its
    /// registry is fresh (see [`OverlayState::registry_demand`]). A lookup:
    /// it reads nothing from disk.
    fn registry_need(&self, uri: &Uri) -> Option<RegistryNeed> {
        let open = self.documents.get(uri)?;
        let (path, resolution) = self.document_resolution(uri)?;
        self.overlay.registry_demand(open.text(), &path, &self.roots, &resolution)
    }

    /// Takes note of the repositories contexts have been built for since the
    /// last call, scanning those whose discovery inputs no watch reports. A
    /// repository's first scan is its baseline, so it reports no change.
    fn track_repositories(&mut self) {
        let repositories = self.contexts.repository_roots();
        if repositories != self.repositories {
            let canonical =
                |path: &PathBuf| biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.clone());
            let folders: Vec<PathBuf> = self.roots.iter().map(canonical).collect();
            self.outside_repositories = repositories
                .iter()
                .filter(|root| {
                    let root = canonical(root);
                    !folders.iter().any(|folder| root.starts_with(folder))
                })
                .cloned()
                .collect();
            self.repositories = repositories;
        }
        for root in self.compared_discovery_roots() {
            self.discovery_baseline.entry(root).or_insert_with_key(|root| scan_discovery_inputs(root));
        }
    }

    /// The roots whose discovery inputs no client watch reports, so a save
    /// compares them with the last scan.
    fn compared_discovery_roots(&self) -> BTreeSet<PathBuf> {
        if self.watch_mode == WatchMode::ServerRescan {
            self.roots.iter().chain(&self.repositories).cloned().collect()
        } else if self.discovery_watch_fallback || !self.profile.supports_relative_watch_patterns {
            self.outside_repositories.clone()
        } else {
            BTreeSet::new()
        }
    }

    /// The discovery inputs created, changed, or deleted since the last scan
    /// of each [compared root](Self::compared_discovery_roots).
    fn rescan_discovery_inputs(&mut self) -> Vec<PathBuf> {
        let mut changed = BTreeSet::new();
        for root in self.compared_discovery_roots() {
            let found = scan_discovery_inputs(&root);
            if let Some(before) = self.discovery_baseline.get(&root) {
                changed.extend(changed_discovery_inputs(before, &found));
            }
            self.discovery_baseline.insert(root, found);
        }
        changed.into_iter().collect()
    }

    /// Drops the cached contexts `changed` can affect and, when any dropped,
    /// rebuilds the graph so every path reference re-resolves.
    ///
    /// ## Returns
    ///
    /// `true` when a context was dropped.
    fn invalidate_contexts<'p>(&self, changed: impl IntoIterator<Item = &'p Path>) -> bool {
        let mut dropped = false;
        for path in changed {
            dropped |= self.contexts.invalidate(path);
        }
        if dropped {
            self.relink();
        }
        dropped
    }

    /// Rebuilds the graph against the current contexts.
    fn relink(&self) {
        let mut index = self.index.lock().expect("index lock poisoned");
        index.relink();
        self.snapshot.store(index.snapshot());
    }

    /// Applies one schema-slot approval: a `once` one is kept in memory for
    /// this server process; a `persisted` one ("always allow" a file) is
    /// saved to the user's `permissions.file-read` and kept for this process
    /// too. Every slot snapshot then goes stale.
    ///
    /// ## Errors
    ///
    /// A message naming why the choice is not an approval, or why it could
    /// not be saved (it still applies for this process).
    fn grant_slot_read(&self, choice: &crate::diagnostics::slots::SlotGrantChoice) -> Result<(), String> {
        use darkmatter::markdown::schemas::slots::grants::{Grant, GrantDecision, GrantScope, GrantTarget};
        let decision = match choice.decision.as_str() {
            "allow" => GrantDecision::Allow,
            "deny" => GrantDecision::Deny,
            other => return Err(format!("unknown decision `{other}`; expected `allow` or `deny`")),
        };
        let target = GrantTarget::parse(&choice.kind, &choice.target)?;
        let scope = match choice.scope.as_str() {
            "once" => GrantScope::Once,
            "persisted" => GrantScope::Persisted,
            other => return Err(format!("unknown scope `{other}`; expected `once` or `persisted`")),
        };
        let grant = Grant { decision, target, scope };
        if !grant.is_applicable() {
            return Err("only one file or one exact URL can be approved, and only a file can be always allowed".to_string());
        }
        self.overlay.slots().add_once(Grant { scope: GrantScope::Once, ..grant.clone() });
        if let (GrantScope::Persisted, GrantTarget::File(path)) = (scope, &grant.target) {
            self.save_slot_read_approval(path)?;
        }
        Ok(())
    }

    /// Saves an "always allow" of `path` to the user's `permissions.file-read`.
    ///
    /// The file is judged from its own document context (the builder's, so
    /// its repository's exclusions still refuse the save), with the
    /// configuration that context names loaded passively.
    fn save_slot_read_approval(&self, path: &std::path::Path) -> Result<(), String> {
        use darkmatter::config::permissions::persist::{PersistentApproval, save_user_approval};
        use darkmatter::markdown::schemas::slots::session::load_passively;
        let resolution = self.contexts.for_document(path);
        let context = resolution.context().map_err(ToString::to_string)?;
        let snapshot = load_passively(context).map_err(|error| error.to_string())?;
        let policy = snapshot.policy().map_err(|error| error.to_string())?;
        let approval = PersistentApproval::FileRead { target: path.to_path_buf(), reading: Box::new(context.clone()) };
        let saved = save_user_approval(policy, &approval).map_err(|error| error.to_string())?;
        tracing::info!(file = %saved.file.display(), entry = %saved.entry, "schema-slot read approval saved");
        Ok(())
    }

    /// Recomputes and publishes diagnostics for one open document (empty when
    /// it is unknown, which clears the client's markers).
    ///
    /// The document's referenced targets are parsed first, as far as its
    /// diagnostics need them. Until the file list is ready, findings that
    /// depend on which paths exist are withheld (see [`listing_gates`]); the
    /// list's arrival refreshes every open document. An open document whose
    /// trigger registry is not prepared keeps its published diagnostics: its
    /// preparation is queued, and the refresh runs when it is installed.
    ///
    /// A refresh that publishes a schema lookup no refresh has logged logs
    /// one slow-validation event ([`crate::validation_timing`]).
    fn refresh_diagnostics(&self, uri: &Uri) {
        let mut pending = std::collections::VecDeque::from([uri.clone()]);
        while let Some(uri) = pending.pop_front() {
            pending.extend(self.refresh_one_document(&uri).into_iter().filter(|target| self.documents.is_open(target)));
        }
    }

    fn refresh_one_document(&self, uri: &Uri) -> Vec<Uri> {
        let version = self.documents.get(uri).map(|doc| doc.version());
        let (computed, validation) = validation_timing::collect(|| {
            if self.documents.is_open(uri) {
                let need = validation_timing::part(|| {
                    ValidationStage::Discover.time(|| self.registry_need(uri))
                });
                if let Some(need) = need {
                    self.registries.borrow_mut().wait_for(need, Some(uri.clone()), None);
                    return None;
                }
                self.prepare_document(uri);
            }
            Some(self.with_document(uri, |ctx| {
                if let Some(path) = uri_to_file_path(uri) {
                    self.graph_facts.borrow_mut().insert(uri.clone(), GraphFacts::new(ctx.graph).of(&path));
                }
                let mut diagnostics = self.provider_diagnostics(ctx).to_vec();
                if let Some(work) = self.analyses.take_unlogged(uri) {
                    validation_timing::absorb(work);
                }
                let path = biscuit_file::PathIdentity::new(ctx.path);
                let cross_file = self.sequence_sources.borrow();
                for (owner, findings) in cross_file.iter() {
                    let Some(open) = self.documents.get(owner) else { continue };
                    for finding in findings {
                        if biscuit_file::PathIdentity::new(&finding.primary.path) == path
                            && finding.reference.as_ref().is_some_and(|site| site.text.as_ref() == open.text())
                            && let Some(finding) = crate::diagnostics::observed::sequence_diagnostic(ctx, finding, false)
                        {
                            if let Some(existing) = diagnostics.iter_mut().find(|existing| {
                                existing.range == finding.range && existing.code == finding.code && existing.data == finding.data
                            }) {
                                let related = existing.related_information.get_or_insert_default();
                                for location in finding.related_information.into_iter().flatten() {
                                    if !related.contains(&location) {
                                        related.push(location);
                                    }
                                }
                            } else {
                                diagnostics.push(finding);
                            }
                        }
                    }
                }
                (diagnostics, ctx.path.to_path_buf(), crate::diagnostics::observed::sequence_observations(ctx))
            }))
        });
        let Some(computed) = computed else {
            return Vec::new();
        };
        if let (Some(validation), Some((_, path, _))) = (validation, &computed) {
            let threshold = Duration::from_millis(self.config.effective().schema.slow_validation_ms);
            validation.emit(path, threshold);
        }
        let listing = self.snapshot.load().listing();
        // A file a host registration names (a configuration, a manifest, a
        // member) keeps those warnings beside its own diagnostics.
        let registration = computed.as_ref().map(|(_, path, _)| self.registration_file_diagnostics(path)).unwrap_or_default();
        let (diagnostics, _, findings) = computed.unwrap_or_default();
        let targets = {
            let mut published = self.sequence_sources.borrow_mut();
            if published.get(uri).map(Vec::as_slice).unwrap_or_default() == findings {
                Vec::new()
            } else {
                let previous = published.remove(uri).unwrap_or_default();
                let mut targets: Vec<_> = previous.iter().chain(&findings)
                    .filter_map(|finding| crate::workspace::file_path_to_uri(&finding.primary.path))
                    .collect();
                targets.sort_unstable();
                targets.dedup();
                if !findings.is_empty() {
                    published.insert(uri.clone(), findings);
                }
                targets
            }
        };
        let diagnostics = diagnostics.into_iter()
            .filter(|diagnostic| !listing_gates(listing, diagnostic))
            .chain(registration)
            .collect();
        self.diagnostics.publish(uri.clone(), version, diagnostics);
        targets
    }

    /// Builds the environment the rename providers need beyond the request
    /// payload (open buffers, the request graph, config/profile, roots,
    /// encoding).
    fn rename_env<'a>(
        &'a self,
        graph: &'a WorkspaceGraph,
    ) -> crate::providers::rename::RenameEnv<'a> {
        crate::providers::rename::RenameEnv {
            documents: &self.documents,
            graph,
            config: self.config.effective(),
            profile: &self.profile,
            roots: &self.roots,
            encoding: self.profile.position_encoding,
        }
    }

    /// Refreshes diagnostics for every open document.
    fn refresh_all_diagnostics(&self) {
        self.sequence_sources.borrow_mut().retain(|uri, _| self.documents.is_open(uri));
        for uri in self.documents.open_uris() {
            self.refresh_diagnostics(&uri);
        }
    }

    /// Publishes the skipped-trigger warnings registry preparations changed
    /// since the last call (see
    /// [`OverlayState::take_trigger_diagnostic_transitions`]), then the host
    /// registration warnings ([`Self::publish_registration_files`]). An open
    /// document they reach joins the pending refresh.
    fn publish_trigger_transitions(&self) {
        self.publish_transitions(&|uri| self.request_refresh(uri));
    }

    /// [`Self::publish_trigger_transitions`], refreshing each open document
    /// it reaches through `refresh`.
    fn publish_transitions(&self, refresh: &dyn Fn(&Uri)) {
        // A changed registration reaches documents that did not wait for it
        // (those without frontmatter) and every other open document of its
        // configuration.
        let generation = self.overlay.hosts_generation();
        if self.hosts_generation.replace(generation) != generation {
            for uri in self.documents.open_uris() {
                refresh(&uri);
            }
        }
        let mut trigger_transitions = HashMap::new();
        for transition in self.overlay.take_trigger_diagnostic_transitions() {
            trigger_transitions.insert(transition.path, transition.finding);
        }
        for (path, finding) in trigger_transitions {
            let Some(uri) = crate::workspace::file_path_to_uri(&path) else {
                continue;
            };
            // Open-buffer diagnostics are versioned and derive from the
            // authoritative in-memory text. Recompute them after every scan
            // has settled because a later document can publish or clear the
            // trigger's warning after the envelope's first refresh.
            if self.documents.is_open(&uri) {
                refresh(&uri);
                continue;
            }
            let diagnostics = finding
                .as_ref()
                .map(crate::diagnostics::frontmatter::invalid_trigger_diagnostic)
                .into_iter()
                .chain(self.registration_file_diagnostics(&path))
                .collect();
            self.diagnostics.publish(uri, None, diagnostics);
        }
        self.publish_registration_files(refresh);
    }

    /// Publishes each configuration-level host registration warning (a
    /// refused entry, a same-host conflict) on the file it names: the
    /// declaring configuration file, the manifest, or the member; one in a
    /// compiled-in source on the copy of it a known repository or workspace
    /// folder holds, else on its first related file on disk
    /// ([`crate::diagnostics::frontmatter::registration_publication`]). Only
    /// a file whose warnings changed since the last call is published again,
    /// an open one through its full refresh, so its own diagnostics stay
    /// beside them; a file that no longer has any is cleared.
    fn publish_registration_files(&self, refresh: &dyn Fn(&Uri)) {
        let mut current: HashMap<PathBuf, Vec<lsp_types::Diagnostic>> = HashMap::new();
        // Read only when a warning names a compiled-in source: a checkout
        // of Darkmatter is a repository DMLS built a context for, or a
        // workspace folder.
        let searched = std::cell::OnceCell::new();
        let copies = |source: &Path| {
            searched
                .get_or_init(|| {
                    let mut roots: Vec<PathBuf> = self.contexts.repository_roots().into_iter().collect();
                    for root in &self.roots {
                        if !roots.contains(root) {
                            roots.push(root.clone());
                        }
                    }
                    roots
                })
                .iter()
                .find_map(|root| crate::workspace::shipped_checkout_copy(root, source))
        };
        for found in self.overlay.host_registration_diagnostics() {
            let Some((file, diagnostic)) =
                crate::diagnostics::frontmatter::registration_publication(&found, self.profile.position_encoding, &copies)
            else {
                continue;
            };
            current.entry(crate::overlay::registry::normalized(&file)).or_default().push(diagnostic);
        }
        let changed: std::collections::BTreeSet<PathBuf> = {
            let mut published = self.registration_files.borrow_mut();
            let changed = current
                .keys()
                .chain(published.keys())
                .filter(|file| current.get(*file) != published.get(*file))
                .cloned()
                .collect();
            *published = current;
            changed
        };
        for file in changed {
            let open = self
                .documents
                .open_uris()
                .into_iter()
                .find(|uri| uri_to_file_path(uri).is_some_and(|path| crate::overlay::registry::normalized(&path) == file));
            match open {
                Some(uri) => refresh(&uri),
                None => {
                    let Some(uri) = crate::workspace::file_path_to_uri(&file) else {
                        continue;
                    };
                    let kept = self.closed_file_diagnostics(&uri);
                    self.diagnostics.publish(uri, None, kept);
                }
            }
        }
    }

    /// The host registration warnings last published for the file at
    /// `path`.
    fn registration_file_diagnostics(&self, path: &Path) -> Vec<lsp_types::Diagnostic> {
        let published = self.registration_files.borrow();
        if published.is_empty() {
            return Vec::new();
        }
        published.get(&crate::overlay::registry::normalized(path)).cloned().unwrap_or_default()
    }

    /// The diagnostics a closed file keeps: the skipped-trigger warning a
    /// prepared registry still reports for it and the host registration
    /// warnings that name it, or none.
    fn closed_file_diagnostics(&self, uri: &Uri) -> Vec<lsp_types::Diagnostic> {
        let Some(path) = uri_to_file_path(uri) else {
            return Vec::new();
        };
        self.overlay
            .trigger_finding(&path)
            .map(|finding| crate::diagnostics::frontmatter::invalid_trigger_diagnostic(&finding))
            .into_iter()
            .chain(self.registration_file_diagnostics(&path))
            .collect()
    }

    /// Rescans the workspace from disk and reconciles the index for
    /// [`WatchMode::ServerRescan`] clients (no reliable file watcher).
    ///
    /// This is the save-driven fallback that keeps unopened files current for
    /// clients like Neovim on Linux: it lists the workspace again (adopting
    /// created and dropping deleted files), then re-reads and re-hashes the
    /// closed documents already parsed, re-parsing only those whose bytes
    /// changed, listed documents and Markdown dependencies alike, and hands
    /// the listed ones that changed to the index store. Unparsed files stay
    /// unparsed. Open buffers stay authoritative. It reads disk but never
    /// composes, executes, or fetches.
    ///
    /// The scan also re-hashes every discovery input, and one it finds
    /// changed drops the cached contexts built from it, as a watched event
    /// would. Every trigger registry is marked stale, since the
    /// scan cannot tell which schema-root files changed, and the workspace
    /// scopes' preparation is queued (see
    /// [`prepare_workspace_registries`](Self::prepare_workspace_registries)).
    ///
    /// ## Returns
    ///
    /// The changed document and discovery-input paths.
    fn rescan_workspace(&mut self) -> Vec<PathBuf> {
        let mut changed = self.relist();
        let rechecked = {
            let mut index = self.index.lock().expect("index lock poisoned");
            let rechecked = index.recheck_parsed();
            self.snapshot.store(index.snapshot());
            rechecked
        };
        // Bytes the index saw replaced are a known change the store must
        // not answer from stale rows for.
        self.facts_changed(rechecked.iter().cloned());
        changed.extend(rechecked);
        changed.extend(self.rescan_discovery_inputs());
        self.invalidate_contexts(changed.iter().map(PathBuf::as_path));
        // The rescan cannot say which schema-root files changed.
        self.overlay.invalidate_all_trigger_registries();
        self.prepare_workspace_registries();
        changed
    }

    /// Queues, on the registry worker, the preparation of every workspace
    /// scope's trigger registry a refresh marked stale, over the contexts
    /// and package catalogs current when it runs, so a package a manifest
    /// change added is prepared without a document opening there and a
    /// fixed trigger in an unopened scope recovers. Fresh registries do no
    /// work. A pass already queued absorbs this one, and one running gets a
    /// single follow-up (see [`crate::registry_jobs`]). The trigger-file
    /// diagnostics it changes are published when it finishes.
    fn prepare_workspace_registries(&self) {
        self.registries.borrow_mut().schedule_workspace();
    }

    /// Reloads configuration after a `workspace/didChangeConfiguration` and
    /// re-derives every part of the analysis universe that depends on it, so a
    /// settings change takes effect without a server restart.
    ///
    /// Beyond storing the new settings, this recomputes the wiki resolution
    /// roots (`wiki.wiki_root`) and rebuilds the graph against them, lists
    /// the workspace again against the new discovery globs
    /// (`workspace.include`/`exclude`, without reading files), and
    /// re-publishes diagnostics for every
    /// open document. Schema-extension activation (`schema.extensions`) flows
    /// through the overlay's content-and-config-keyed schema cache, so it
    /// re-assembles on the diagnostics refresh by construction. Every cached
    /// file-resolution context is dropped, even when the effective config is
    /// unchanged, so a repository change no event reported is picked up; a
    /// document whose context rebuilds differently re-prepares its trigger
    /// registry when it next needs it, since a registry is fresh only for
    /// the context it was prepared in. When the effective config is
    /// unchanged nothing else runs: no registry is marked stale and no
    /// workspace pass is queued, so a routine notification costs no
    /// preparation. When it changed, every trigger registry is marked
    /// stale and one workspace pass is queued after the new config applies;
    /// the re-listing runs only when the `workspace` section changed.
    ///
    /// ## Returns
    ///
    /// `true` when a token-affecting change occurred and the client honors
    /// `workspace/semanticTokens/refresh`, so the caller (which owns the
    /// connection) sends the refresh. The new config already applies to every
    /// later request regardless of this signal.
    fn reload_config(&mut self, settings: serde_json::Value) -> bool {
        self.update_config(|config| config.apply_client_settings(settings))
    }

    /// [`reload_config`](Self::reload_config) for a change to the config
    /// file on disk (a watched `.dmls.toml`).
    fn reload_config_file(&mut self) -> bool {
        self.update_config(ConfigState::reload)
    }

    /// Applies `update` to the configuration and re-derives what depends on
    /// it; see [`reload_config`](Self::reload_config).
    fn update_config(&mut self, update: impl FnOnce(&mut ConfigState)) -> bool {
        let contexts_dropped = self.contexts.clear();
        let before = self.config.effective().clone();
        update(&mut self.config);
        let after = self.config.effective();
        if *after == before {
            if contexts_dropped {
                self.relink();
                self.request_refresh_all();
            }
            return false;
        }
        let refresh_semantic_tokens =
            should_request_semantic_tokens_refresh(&self.profile, &before, after);

        let wiki_roots = (after.wiki.wiki_root != before.wiki.wiki_root).then(|| {
            crate::workspace::resolve_wiki_roots(&self.roots, after.wiki.wiki_root.as_deref())
        });
        let workspace_changed = after.workspace != before.workspace;

        // Each of these rebuilds the graph, which also re-resolves every
        // reference against the fresh contexts.
        let mut rebuilt = false;
        if workspace_changed {
            self.relist();
            rebuilt = true;
        }
        {
            let mut index = self.index.lock().expect("index lock poisoned");
            if let Some(wiki_roots) = wiki_roots {
                index.set_wiki_roots(wiki_roots);
                rebuilt = true;
            }
            if contexts_dropped && !rebuilt {
                index.relink();
                rebuilt = true;
            }
            if rebuilt {
                self.snapshot.store(index.snapshot());
            }
        }
        // Conservative: any effective change may reach what a registry read.
        self.overlay.invalidate_all_trigger_registries();
        self.prepare_workspace_registries();
        self.request_refresh_all();
        refresh_semantic_tokens
    }

    /// Whether any of `changes`, not yet applied to the index, makes a file
    /// exist or stop existing. A report that only repeats what the index
    /// knows, or a deletion something has since replaced, is a change of
    /// contents; one that a folder changed says nothing about what is in it,
    /// so it counts.
    fn changes_existence(&self, changes: &[CoalescedChange]) -> bool {
        let index = self.index.lock().expect("index lock poisoned");
        changes.iter().any(|change| match change.kind {
            FileChangeType::CREATED => !index.holds_on_disk(&change.path),
            FileChangeType::DELETED => !change.path.exists(),
            _ => change.path.is_dir(),
        })
    }

    /// Applies one notification's coalesced on-disk changes to the file list
    /// and index, rebuilding the graph at most once for all of them.
    ///
    /// A Markdown file the walk would list joins the list; a parsed closed
    /// copy is marked stale rather than re-read. A deletion drops it. YAML files only update the
    /// list. A path the walk would not list is marked stale when it is a
    /// parsed dependency, and a created one rebuilds the graph only when a
    /// reference failed to resolve to it (see
    /// [`WorkspaceIndex::unlisted_changed`]). `reresolve` rebuilds it whatever
    /// the changes, for a file in no list (an image, a data file) that a
    /// reference gains or loses.
    fn apply_disk_changes(&self, changes: &[(&Path, FileChangeType)], reresolve: bool) {
        let mut kinds = ListedKinds::new(&self.roots, &self.config.effective().workspace);
        let mut index = self.index.lock().expect("index lock poisoned");
        index.begin_batch();
        let mut changed = reresolve;
        if reresolve {
            index.reresolve();
        }
        for &(path, kind) in changes {
            changed |= if kind == FileChangeType::DELETED {
                index.yaml_changed(path, false);
                index.disk_deleted(path)
            } else {
                match kinds.kind(path) {
                    Some(ListedKind::Markdown) => index.disk_changed(path),
                    Some(ListedKind::Yaml) => {
                        index.yaml_changed(path, true);
                        false
                    }
                    None => index.unlisted_changed(path, kind == FileChangeType::CREATED),
                }
            };
        }
        index.end_batch();
        if changed {
            self.snapshot.store(index.snapshot());
        }
    }
}

/// Logs one workspace pass at `debug`: its probe outcomes, the payload memo's
/// hits and misses during its own preparations, and its preparation time.
/// Counts and identifiers only; never a payload, schema, or environment
/// value.
fn log_workspace_pass(pass: &RegistryPass, workspace: &str) {
    tracing::debug!(
        probes = pass.probes,
        prepared = pass.prepared,
        fresh = pass.fresh,
        failed = pass.failed,
        payload_hits = pass.payload.hits,
        payload_misses = pass.payload.misses,
        elapsed_ms = pass.preparing.as_millis(),
        workspace = %workspace,
        "trigger registries prepared"
    );
}

/// Logs the startup registry line: `schema registry ready`, or
/// `schema registry initialized with failures` when a prepared registry
/// failed.
fn log_registry_ready(summary: &RegistrySummary, elapsed_ms: u128, workspace: &str) {
    macro_rules! registry_line {
        ($message:literal) => {
            tracing::info!(
                roots = summary.roots,
                tree_schemas = summary.tree_schemas,
                scoped_schemas = summary.scoped_schemas,
                trigger_schemas = summary.trigger_schemas,
                unclassified = summary.unclassified,
                failed_triggers = summary.failed_triggers,
                failed_scopes = summary.failed_scopes,
                elapsed_ms,
                workspace = %workspace,
                $message
            )
        };
    }
    if summary.failed_scopes > 0 {
        registry_line!("schema registry initialized with failures");
    } else {
        registry_line!("schema registry ready");
    }
}

/// Whether a diagnostic is withheld under the file list's `listing` state.
///
/// Until the list is ready, every finding that depends on which paths exist
/// waits: broken and missing-anchor links, broken transclusions, and wiki
/// links that do not resolve to one file. An incomplete list keeps
/// withholding the wiki findings, because wiki resolution is decided by the
/// list alone; the others are decided by disk.
fn listing_gates(listing: Listing, diagnostic: &lsp_types::Diagnostic) -> bool {
    use crate::diagnostics::codes::code;
    let Some(NumberOrString::String(code)) = &diagnostic.code else {
        return false;
    };
    let wiki = [code::WIKI_UNRESOLVED_TARGET, code::WIKI_AMBIGUOUS_TARGET, code::WIKI_HEADING_MISSING];
    match listing {
        Listing::Pending => [
            code::BROKEN_PATH,
            code::MISSING_ANCHOR,
            code::TRANSCLUSION_BROKEN_PATH,
            code::TRANSCLUSION_CYCLE,
        ]
        .iter()
        .chain(&wiki)
        .any(|gated| gated == code),
        Listing::Ready { complete: false } => wiki.contains(&code.as_str()),
        Listing::Ready { complete: true } => false,
    }
}

/// A [`ProgressReporter`] that drives `window/workDoneProgress` over the LSP
/// connection, throttled to 5% steps so a large workspace does not flood the
/// client with notifications.
struct LspProgress {
    sender: Sender<Message>,
    enabled: bool,
    token: &'static str,
    last_step: AtomicUsize,
}

impl LspProgress {
    /// The startup file-list walk.
    const STARTUP_TOKEN: &'static str = "dmls/startup-index";
    /// An index build (the index store revalidating), across all of its
    /// rounds.
    const INDEX_TOKEN: &'static str = "dmls/index";

    fn new(sender: Sender<Message>, enabled: bool, token: &'static str) -> Self {
        Self {
            sender,
            enabled,
            token,
            last_step: AtomicUsize::new(usize::MAX),
        }
    }

    fn send_progress(&self, value: WorkDoneProgress) {
        let params = ProgressParams {
            token: NumberOrString::String(self.token.to_string()),
            value: ProgressParamsValue::WorkDone(value),
        };
        if let Ok(value) = serde_json::to_value(params) {
            let notification = Notification::new(Progress::METHOD.to_string(), value);
            let _ = self.sender.send(Message::Notification(notification));
        }
    }
}

impl ProgressReporter for LspProgress {
    fn begin(&self, title: &str) {
        if !self.enabled {
            return;
        }
        // Server-initiated progress requires a create round-trip; the client's
        // response is ignored by the loop.
        let create = WorkDoneProgressCreateParams {
            token: NumberOrString::String(self.token.to_string()),
        };
        if let Ok(value) = serde_json::to_value(create) {
            let request = Request::new(
                RequestId::from(format!("{}/create", self.token)),
                WorkDoneProgressCreate::METHOD.to_string(),
                value,
            );
            let _ = self.sender.send(Message::Request(request));
        }
        self.send_progress(WorkDoneProgress::Begin(WorkDoneProgressBegin {
            title: title.to_string(),
            cancellable: Some(false),
            message: None,
            percentage: Some(0),
        }));
    }

    fn report(&self, done: usize, total: usize) {
        if !self.enabled || total == 0 {
            return;
        }
        let step = done * 20 / total;
        let previous = self.last_step.swap(step, Ordering::SeqCst);
        if step == previous && done != total {
            return;
        }
        self.send_progress(WorkDoneProgress::Report(WorkDoneProgressReport {
            cancellable: Some(false),
            message: Some(format!("{done}/{total} files")),
            percentage: Some((done * 100 / total) as u32),
        }));
    }

    fn end(&self) {
        if !self.enabled {
            return;
        }
        self.send_progress(WorkDoneProgress::End(WorkDoneProgressEnd { message: None }));
    }
}

/// Bounded `$/cancelRequest` bookkeeping for requests not yet dequeued.
///
/// Dispatch is synchronous, so a cancellation can beat its request only when
/// the client sends it first; the ledger lets such a request be answered
/// `RequestCanceled` without running. A request waiting for the index build
/// or a trigger registry is cancelled directly instead (see
/// [`crate::index_build`] and [`crate::registry_jobs`]).
#[derive(Debug, Default)]
struct CancelLedger {
    ids: Vec<RequestId>,
}

impl CancelLedger {
    const CAPACITY: usize = 64;

    fn record(&mut self, id: RequestId) {
        // One entry however often a request is cancelled, so `take` leaves
        // nothing for a later request to inherit.
        if self.contains(&id) {
            return;
        }
        if self.ids.len() == Self::CAPACITY {
            self.ids.remove(0);
        }
        self.ids.push(id);
    }

    fn contains(&self, id: &RequestId) -> bool {
        self.ids.contains(id)
    }

    fn take(&mut self, id: &RequestId) -> bool {
        match self.ids.iter().position(|candidate| candidate == id) {
            Some(index) => {
                self.ids.remove(index);
                true
            }
            None => false,
        }
    }
}

/// Tracks outstanding server-initiated `workspace/semanticTokens/refresh`
/// requests.
///
/// Each send gets a unique id (`dmls/semantic-tokens-refresh/<n>`) so two
/// config changes in flight before the first response do not collide on one
/// id and make the client's responses ambiguous. The loop retires responses by
/// id and logs a client rejection.
#[derive(Debug, Default)]
struct RefreshLedger {
    next: u64,
    outstanding: HashSet<RequestId>,
}

impl RefreshLedger {
    const PREFIX: &'static str = "dmls/semantic-tokens-refresh";

    /// Allocates a unique refresh request id and records it as outstanding.
    fn issue(&mut self) -> RequestId {
        let id = RequestId::from(format!("{}/{}", Self::PREFIX, self.next));
        self.next += 1;
        self.outstanding.insert(id.clone());
        id
    }

    /// Consumes a client response addressed to a refresh request.
    ///
    /// A matching outstanding id is retired; a carried error is logged at
    /// `warn` (a client refusing the refresh must surface, but must not fail
    /// the loop), a success is retired quietly at `debug`.
    ///
    /// ## Returns
    ///
    /// `true` when the response matched a tracked refresh id (now retired);
    /// `false` when the id is not a refresh request the caller should keep its
    /// existing handling for.
    fn consume(&mut self, response: &Response) -> bool {
        if !self.outstanding.remove(&response.id) {
            return false;
        }
        match &response.error {
            Some(error) => tracing::warn!(
                id = %response.id,
                code = error.code,
                "client rejected semantic-tokens refresh: {}",
                error.message
            ),
            None => tracing::debug!(id = %response.id, "semantic-tokens refresh acknowledged"),
        }
        true
    }
}

/// The dispatch loop.
pub struct Router {
    /// Every message after the handshake comes from here; nothing reads
    /// `connection.receiver` once [`run`](Router::run) starts.
    inbox: Inbox,
    connection: Connection,
    state: ServerState,
    cancelled: CancelLedger,
    refresh: RefreshLedger,
    /// Results from background work, handled between client messages.
    internal: Receiver<Internal>,
    /// Where index build rounds send their results.
    internal_tx: Option<Sender<Internal>>,
    /// The [`StartupHooks::observer`].
    observer: Option<Sender<StartupEvent>>,
    /// The [`StartupHooks::index_round_gate`].
    index_round_gate: Option<Receiver<()>>,
    /// The [`StartupHooks::inbox_gate`].
    inbox_gate: Option<Receiver<()>>,
    /// The [`StartupHooks::skip_presentations`].
    skip_presentations: bool,
    watches: WatchLedger,
    index_build: IndexBuildState,
    /// The id the next index build gets.
    next_build: u64,
    /// Renames whose build just revalidated the index store for them, in
    /// fallback watch mode (see [`Router::needs_index_build`]).
    revalidated: HashSet<RequestId>,
    /// The configuration notices already shown this session, by code and
    /// file (by code alone for `dm.config.missing`).
    config_notices_shown: HashSet<(&'static str, PathBuf)>,
}

impl Router {
    /// Builds a router over an initialized connection.
    pub fn new(connection: Connection, state: ServerState) -> Self {
        Self {
            inbox: Inbox::default(),
            connection,
            state,
            cancelled: CancelLedger::default(),
            refresh: RefreshLedger::default(),
            internal: crossbeam_channel::never(),
            internal_tx: None,
            observer: None,
            index_round_gate: None,
            inbox_gate: None,
            skip_presentations: false,
            watches: WatchLedger::default(),
            index_build: IndexBuildState::NotStarted,
            next_build: 0,
            revalidated: HashSet::new(),
            config_notices_shown: HashSet::new(),
        }
    }

    fn with_internal(
        mut self,
        (internal_tx, internal): (Sender<Internal>, Receiver<Internal>),
        observer: Option<Sender<StartupEvent>>,
        index_round_gate: Option<Receiver<()>>,
        inbox_gate: Option<Receiver<()>>,
        skip_presentations: bool,
    ) -> Self {
        self.internal = internal;
        self.internal_tx = Some(internal_tx);
        self.observer = observer;
        self.index_round_gate = index_round_gate;
        self.inbox_gate = inbox_gate;
        self.skip_presentations = skip_presentations;
        self
    }

    /// Runs until `shutdown`/`exit` (Ok) or a protocol-fatal error.
    pub fn run(mut self) -> Result<(), ServerError> {
        // Returning or unwinding drops `self`, which stops and joins the
        // inbox's thread.
        self.inbox = Inbox::start(
            self.connection.receiver.clone(),
            self.inbox_gate.as_ref().and(self.observer.clone()),
        );
        loop {
            self.inbox.fill();
            let message = match self.inbox.next_admitted() {
                Some(message) => Some(message),
                None => self.wait_for_message()?,
            };
            if let Some(message) = message
                && self.dispatch(message)?.is_break()
            {
                return Ok(());
            }
            self.service_ready_work();
            self.flush_if_due();
        }
    }

    /// Publishes the pending refresh once no message waits behind it, or
    /// once it has waited
    /// [`MAX_PENDING_REFRESH_WAIT`](pending_refresh::MAX_PENDING_REFRESH_WAIT)
    /// on an inbox that stays busy.
    fn flush_if_due(&mut self) {
        if self.state.pending.borrow().is_empty() {
            return;
        }
        self.inbox.fill();
        if self.inbox.is_empty() || self.state.pending.borrow().is_overdue(self.state.clock.now()) {
            self.flush_refresh();
        }
    }

    /// Publishes the pending refresh now, if there is one, at the newest
    /// text of each document.
    fn flush_refresh(&mut self) {
        if self.state.pending.borrow().is_empty() {
            return;
        }
        crate::work_counters::record_refresh_batch();
        self.state.timings = RequestTimings::start(Arc::clone(&self.state.clock));
        // First, so the documents the edits reach join this batch.
        self.state.commit_edits();
        let Some(refresh) = self.state.pending.borrow_mut().take() else {
            return;
        };
        if let Some(indexing) = self.state.pending.borrow_mut().take_indexing() {
            self.state.timings.add(Stage::IndexBuild, indexing);
        }
        let state = &self.state;
        let documents = match &refresh {
            Refresh::All => state.documents.open_uris().len(),
            Refresh::Documents(uris) => uris.len(),
        };
        let refreshed = catch_unwind(AssertUnwindSafe(|| {
            match &refresh {
                Refresh::All => state.refresh_all_diagnostics(),
                Refresh::Documents(uris) => {
                    for uri in uris {
                        state.refresh_diagnostics(uri);
                    }
                }
            }
            state.publish_transitions(&|uri| state.refresh_diagnostics(uri));
        }));
        if refreshed.is_err() {
            tracing::error!("diagnostics refresh panicked");
        }
        BatchEvent { documents }.emit(&state.timings);
        self.after_message();
    }

    /// [`ServerState::commit_edits`] ahead of work that is no message of the
    /// client's, whose indexing time the next flush reports.
    fn commit_edits_between_messages(&mut self) {
        if !self.state.pending.borrow().has_unindexed() {
            return;
        }
        self.state.timings = RequestTimings::start(Arc::clone(&self.state.clock));
        self.state.commit_edits();
        let indexing = self.state.timings.stage(Stage::IndexBuild);
        self.state.pending.borrow_mut().add_indexing(indexing);
    }

    /// Blocks until a message arrives (`Some`) or a background result or
    /// timer is ready, which it handles (`None`).
    fn wait_for_message(&mut self) -> Result<Option<Message>, ServerError> {
        // An installed property observation whose cached remote response
        // expires is refreshed at that instant, by its document's own
        // refresh path.
        // The deadline is on the store's clock, which a test advances by
        // hand, so the wait is measured from that clock's now.
        let slots = self.state.overlay.slots();
        let now = slots.clock().now();
        let expiry = match slots.next_deadline() {
            Some(deadline) => crossbeam_channel::after(deadline.saturating_duration_since(now)),
            None => crossbeam_channel::never(),
        };
        // A changed host registration reloads once its inputs have been
        // quiet for the settle window, on the same clock.
        let host_reload = match self.state.overlay.next_host_reload() {
            Some(deadline) => crossbeam_channel::after(deadline.saturating_duration_since(now)),
            None => crossbeam_channel::never(),
        };
        crossbeam_channel::select! {
            recv(self.inbox.receiver()) -> message => {
                return message.map(Some).map_err(|_| ServerError::ChannelClosed);
            }
            recv(self.internal) -> event => match event {
                Ok(event) => self.handle_internal(event),
                // The background worker is gone; stop selecting on it.
                Err(_) => self.internal = crossbeam_channel::never(),
            },
            recv(expiry) -> _ => self.expire_observations(),
            recv(host_reload) -> _ => {
                self.start_due_host_reloads();
                self.after_message();
            }
        }
        Ok(None)
    }

    /// Handles one ready background result and any due timer without
    /// waiting. Runs between messages, so a queue that never empties cannot
    /// hold them back.
    fn service_ready_work(&mut self) {
        if let Ok(event) = self.internal.try_recv() {
            self.handle_internal(event);
        }
        let slots = self.state.overlay.slots();
        let now = slots.clock().now();
        if slots.next_deadline().is_some_and(|deadline| deadline <= now) {
            self.expire_observations();
        }
        if self.state.overlay.next_host_reload().is_some_and(|deadline| deadline <= now) {
            self.start_due_host_reloads();
            self.after_message();
        }
    }

    /// Handles one message; `Break` after a completed `shutdown`/`exit`.
    fn dispatch(&mut self, message: Message) -> Result<ControlFlow<()>, ServerError> {
        // Before the message, so a reload whose window ended (on a
        // clock a test advances) is queued ahead of the message's reply.
        self.start_due_host_reloads();
        match message {
            Message::Request(request) => {
                if request.method == lsp_types::request::Shutdown::METHOD {
                    // Leaving the loop without a flush drops the pending
                    // refresh, as `exit` and a disconnect do.
                    self.abandon_index_build();
                    self.abandon_registry_waiters();
                    self.answer_shutdown(&request)?;
                    return Ok(ControlFlow::Break(()));
                }
                self.state.timings = RequestTimings::start(Arc::clone(&self.state.clock));
                self.state.commit_edits();
                self.handle_request(request);
            }
            Message::Notification(notification) => {
                if notification.method == "exit" {
                    return Err(ServerError::ExitWithoutShutdown);
                }
                if self.handle_test_message(&notification) {
                    return Ok(ControlFlow::Continue(()));
                }
                self.state.timings = RequestTimings::start(Arc::clone(&self.state.clock));
                if !matches!(notification.method.as_str(), DidChangeTextDocument::METHOD | Cancel::METHOD) {
                    self.state.commit_edits();
                    self.state.state_changed();
                }
                self.handle_notification(notification);
            }
            Message::Response(response) => {
                self.commit_edits_between_messages();
                // Retire an outstanding refresh (logging a client rejection);
                // an untracked id keeps the original ignore behavior.
                if !self.refresh.consume(&response) && !self.consume_watch_response(&response) {
                    tracing::debug!(id = %response.id, "ignoring client response");
                }
            }
        }
        self.after_message();
        Ok(ControlFlow::Continue(()))
    }

    /// Answers `shutdown` and waits for the `exit` that must follow it.
    ///
    /// `lsp-server` implements that wait against a connection's receiver. It
    /// is handed the inbox here, because the pump may already have taken the
    /// `exit` off the transport.
    fn answer_shutdown(&mut self, request: &Request) -> Result<(), ServerError> {
        self.inbox.fill();
        let receiver = match self.inbox.next_admitted() {
            Some(message) => {
                let (sender, receiver) = crossbeam_channel::bounded(1);
                let _ = sender.send(message);
                receiver
            }
            None => self.inbox.receiver().clone(),
        };
        Connection { sender: self.connection.sender.clone(), receiver }.handle_shutdown(request)?;
        Ok(())
    }

    /// Handles a test fixture's `dmls/test/barrier` or `dmls/test/hold` (see
    /// [`StartupEvent::Barrier`] and [`StartupHooks::inbox_gate`]), which
    /// only a server with an observer honors.
    ///
    /// ## Returns
    ///
    /// Whether `notification` was one; otherwise it is an ordinary (unknown)
    /// notification.
    fn handle_test_message(&mut self, notification: &Notification) -> bool {
        if self.observer.is_none() {
            return false;
        }
        match notification.method.as_str() {
            "dmls/test/barrier" => {
                let Some(token) = notification.params["token"].as_u64() else {
                    return false;
                };
                self.flush_refresh();
                self.after_message();
                self.notify_observer(StartupEvent::Barrier(token));
                true
            }
            "dmls/test/hold" => {
                let Some(gate) = &self.inbox_gate else {
                    return false;
                };
                self.notify_observer(StartupEvent::InboxHeld);
                let _ = gate.recv();
                true
            }
            _ => false,
        }
    }

    /// Registers the workspace watchers for a [`WatchMode::ClientWatched`]
    /// client (`replace` after a discovery-configuration change).
    ///
    /// A [`WatchMode::ServerRescan`] client (no reliable watcher — e.g.
    /// Neovim on Linux) is served by [`ServerState::rescan_workspace`] on save
    /// instead, so it needs no registration.
    fn register_workspace_watchers(&mut self, replace: bool) {
        if self.state.watch_mode != WatchMode::ClientWatched {
            return;
        }
        let Some(registration) = watch_registration(&self.state.config.effective().workspace) else {
            return;
        };
        let id = self.watches.issue("register-watchers");
        self.watches.workspace.insert(RequestId::from(id.clone()));
        send_watch_registration(&self.connection.sender, registration, &id, replace);
    }

    /// Keeps the schema-location watches equal to the folders the
    /// prepared trigger registries and the installed host registrations
    /// read (configuration files present or absent, manifests, members, and
    /// their imports and artifacts, whatever their extension), the folders
    /// recursive references searched, and the folders holding parsed Markdown dependencies (which may lie outside
    /// every workspace folder, beyond the workspace globs), re-registering
    /// when that set changes. A client without `relativePatternSupport` gets
    /// none and is served by the save-driven fallback.
    fn sync_schema_watches(&mut self) {
        if self.state.watch_mode != WatchMode::ClientWatched || self.state.schema_watch_fallback {
            return;
        }
        if !self.state.profile.supports_relative_watch_patterns {
            tracing::debug!("client cannot root watchers at a folder; schema inputs use the save fallback");
            self.state.schema_watch_fallback = true;
            return;
        }
        let mut folders = self.state.overlay.trigger_watch_folders();
        folders.extend(self.state.overlay.host_watch_folders());
        folders.extend(
            self.state
                .dependency_folders()
                .into_iter()
                .map(crate::workspace::watch::WatchedFolder::present),
        );
        let search_roots = self.state.overlay.watched_search_roots();
        if folders == self.watches.schema_folders && search_roots == self.watches.search_roots {
            return;
        }
        let Some(registration) =
            schema_watch_registration(&folders, &search_roots)
        else {
            return;
        };
        let replace = self.watches.schema_registered;
        let id = self.watches.issue("register-schema-watchers");
        self.watches.schema.insert(RequestId::from(id.clone()));
        self.watches.schema_registered = true;
        self.watches.schema_folders = folders;
        self.watches.search_roots = search_roots;
        send_watch_registration(&self.connection.sender, registration, &id, replace);
    }

    /// The work every handled message ends with: queuing the presentation of
    /// newly installed hosts, keeping the watches equal to what the overlay
    /// and slot snapshots read, and handing the slot jobs the message
    /// demanded to the slot worker.
    fn after_message(&mut self) {
        self.queue_presentations();
        self.sync_schema_watches();
        self.dispatch_slot_jobs();
        self.dispatch_symbol_jobs();
        self.sync_slot_watches();
        self.sync_discovery_watches();
        self.show_config_notices();
    }

    /// Queues the presentation of every host registration installed without
    /// one, behind everything else the registry worker has to do. None is
    /// queued until startup is done: between its phases the worker is idle,
    /// and a presentation it took then would hold the second one up.
    fn queue_presentations(&self) {
        if self.skip_presentations || self.state.registries.borrow().starting() {
            return;
        }
        for job in self.state.overlay.take_presentation_jobs() {
            self.state.registries.borrow_mut().queue_presentation(job);
        }
    }

    /// Shows each session-level notice of the passive configuration loads
    /// once per session as a `window/showMessage`: the missing user file
    /// (`dm.config.missing`, a warning naming the file and `md init`) once
    /// however many configurations report it, and each legacy policy file
    /// awaiting migration (`dm.config.migration`, information) once. DMLS
    /// only reports them: it never creates, migrates, or prompts.
    fn show_config_notices(&mut self) {
        for notice in self.state.overlay.host_config_notices() {
            let missing = notice.code == darkmatter::config::load::CONFIG_MISSING_CODE;
            let key = (notice.code, if missing { PathBuf::new() } else { notice.file.clone() });
            if !self.config_notices_shown.insert(key) {
                continue;
            }
            let typ = if missing { MessageType::WARNING } else { MessageType::INFO };
            show_message(&self.connection.sender, typ, format!("dmls: {}: {}", notice.code, notice.message));
        }
    }

    /// Queues the reload of every host registration whose settle window has
    /// ended: the workspace scopes' pass and each open document's own
    /// preparation. Until a reload installs, documents keep the view they
    /// have; its completion republishes them.
    fn start_due_host_reloads(&mut self) {
        if self.state.overlay.take_due_host_reloads() {
            self.commit_edits_between_messages();
            self.state.state_changed();
            self.state.prepare_workspace_registries();
            self.state.request_refresh_all();
        }
    }

    /// Withdraws every installed property observation whose cached remote
    /// response has expired and refreshes its open document, which demands
    /// a new observation.
    fn expire_observations(&mut self) {
        self.commit_edits_between_messages();
        self.state.state_changed();
        for uri in self.state.overlay.slots().expire_due() {
            if self.state.documents.is_open(&uri) {
                self.state.request_refresh(&uri);
            }
        }
        self.dispatch_slot_jobs();
    }

    /// Sends every schema-slot job demanded since the last message to the
    /// slot worker. Never waits for one.
    fn dispatch_slot_jobs(&mut self) {
        for job in self.state.overlay.slots().take_demands() {
            if self.state.slot_jobs.send(job).is_ok() {
                self.notify_observer(StartupEvent::SlotJobQueued);
            }
        }
    }

    /// Sends every symbol index refresh queued since the last message to the
    /// symbol worker. Never waits for one.
    fn dispatch_symbol_jobs(&mut self) {
        for job in self.state.symbol_refreshes.take_demands() {
            if self.state.symbol_jobs.send(job).is_ok() {
                self.notify_observer(StartupEvent::SymbolRefreshQueued);
            }
        }
    }

    /// Keeps the schema-slot watches equal to the paths the installed slot
    /// resolutions read, plus each repository `HEAD` (and the branch ref it
    /// names) the installed host registrations depend on: one watcher per
    /// path, whatever its extension. The source files behind a symbol query
    /// are watched by one pattern per folder it searched. A client that cannot root a watcher at
    /// a folder (or rejected one) is served by the save-driven `stat`
    /// re-check instead.
    fn sync_slot_watches(&mut self) {
        if self.state.watch_mode != WatchMode::ClientWatched || self.state.schema_watch_fallback {
            return;
        }
        if !self.state.profile.supports_relative_watch_patterns {
            return;
        }
        let mut paths = self.state.overlay.slots().watched_paths();
        paths.extend(self.state.overlay.host_head_paths());
        let symbol_roots = self.state.symbol_refreshes.roots();
        if paths == self.watches.slot_paths && symbol_roots == self.watches.symbol_roots {
            return;
        }
        let replace = self.watches.slot_registered;
        let id = self.watches.issue("register-slot-watchers");
        self.watches.symbol_roots = symbol_roots;
        let Some(registration) = crate::workspace::watch::slot_watch_registration(&paths, &self.watches.symbol_roots) else {
            self.watches.slot_paths = paths;
            self.watches.slot_registered = false;
            if replace {
                send_watch_unregistration(
                    &self.connection.sender,
                    crate::workspace::watch::SLOT_WATCH_REGISTRATION_ID,
                    DidChangeWatchedFiles::METHOD,
                    &id,
                );
            }
            return;
        };
        self.watches.slot.insert(RequestId::from(id.clone()));
        self.watches.slot_registered = true;
        self.watches.slot_paths = paths;
        send_watch_registration(&self.connection.sender, registration, &id, replace);
    }

    /// Keeps watching the discovery inputs of every repository that has a
    /// context and is rooted outside the workspace folders. A client that
    /// cannot root a watcher at a folder (or rejected one) is served by a
    /// comparison on each save instead.
    fn sync_discovery_watches(&mut self) {
        self.state.track_repositories();
        if self.state.watch_mode != WatchMode::ClientWatched
            || self.state.discovery_watch_fallback
            || !self.state.profile.supports_relative_watch_patterns
            || self.state.outside_repositories == self.watches.discovery_roots
        {
            return;
        }
        let Some(registration) = discovery_watch_registration(&self.state.outside_repositories) else {
            return;
        };
        let replace = !self.watches.discovery_roots.is_empty();
        let id = self.watches.issue("register-discovery-watchers");
        self.watches.discovery.insert(RequestId::from(id.clone()));
        self.watches.discovery_roots = self.state.outside_repositories.clone();
        send_watch_registration(&self.connection.sender, registration, &id, replace);
    }

    /// Retires a watcher-registration response. A rejected workspace
    /// registration switches the server to [`WatchMode::ServerRescan`]; a
    /// rejected schema-location or repository registration switches those
    /// inputs to the save-driven fallback.
    ///
    /// ## Returns
    ///
    /// Whether the response answered a watcher registration.
    fn consume_watch_response(&mut self, response: &Response) -> bool {
        let rejected = response.error.as_ref().map(|error| error.message.clone());
        if self.watches.workspace.remove(&response.id) {
            if let Some(message) = rejected {
                tracing::warn!(%message, "client rejected file watchers; rescanning on save instead");
                self.state.watch_mode = WatchMode::ServerRescan;
            }
            return true;
        }
        if self.watches.slot.remove(&response.id) {
            if let Some(message) = rejected {
                tracing::warn!(%message, "client rejected schema-slot watchers; re-checking slot inputs on save instead");
                self.state.schema_watch_fallback = true;
            }
            return true;
        }
        if self.watches.schema.remove(&response.id) {
            if let Some(message) = rejected {
                tracing::warn!(%message, "client rejected schema-location watchers; rescanning schemas on save instead");
                self.state.schema_watch_fallback = true;
            }
            return true;
        }
        if self.watches.discovery.remove(&response.id) {
            if let Some(message) = rejected {
                tracing::warn!(%message, "client rejected repository watchers; comparing package manifests on save instead");
                self.state.discovery_watch_fallback = true;
            }
            return true;
        }
        // An unregistration's answer carries no state.
        response.id.to_string().contains("/unregister")
    }

    /// Installs a background result. Runs on the dispatch thread, between
    /// client messages, like any notification.
    fn handle_internal(&mut self, event: Internal) {
        self.commit_edits_between_messages();
        // A presentation changes what hover shows and nothing a diagnostic
        // is computed from; the installed stamp tells an overlay about it.
        if !matches!(event, Internal::PresentationPrepared { .. }) {
            self.state.state_changed();
        }
        self.state.timings = RequestTimings::start(Arc::clone(&self.state.clock));
        if catch_unwind(AssertUnwindSafe(|| self.install_internal(event))).is_err() {
            tracing::error!("background result handler panicked");
        }
        self.after_message();
    }

    fn install_internal(&mut self, event: Internal) {
        match event {
            Internal::StartupPhase { phase, preparing, summary, thread } => {
                self.state.publish_trigger_transitions();
                self.notify_observer(StartupEvent::StartupPhaseFinished(phase));
                let ready = self.state.registries.borrow_mut().startup_phase_finished(phase, preparing, summary, thread);
                if let Some(ready) = ready {
                    self.finish_startup(ready);
                }
            }
            Internal::RegistryPrepared { job, path, thread } => {
                self.finish_registry_job(path);
                self.notify_observer(StartupEvent::RegistryPrepared { job, thread });
            }
            Internal::FileList { report, elapsed_ms, progress } => {
                tracing::info!(
                    markdown = report.files.len(),
                    yaml = report.yaml.len(),
                    duplicates = report.duplicates.len(),
                    elapsed_ms,
                    workspace = %self.state.workspace,
                    "workspace files listed"
                );
                // Installed now, whatever startup's preparation is doing:
                // the list releases withheld path diagnostics and the index
                // build.
                let (repositories_changed, _) = self.state.install_file_list(report);
                let starting = self.state.registries.borrow().starting();
                if repositories_changed && !starting {
                    self.state.prepare_workspace_registries();
                }
                // Published now, so the progress end and the event both
                // follow diagnostics computed against the list.
                self.state.request_refresh_all();
                self.flush_refresh();
                progress.end();
                self.notify_observer(StartupEvent::FileListInstalled);
                if matches!(&self.index_build, IndexBuildState::Building(build) if build.awaiting_list) {
                    self.start_index_round();
                }
                let ready = self.state.registries.borrow_mut().startup_discovered(repositories_changed);
                if let Some(ready) = ready {
                    self.finish_startup(ready);
                }
            }
            Internal::PresentationPrepared { installed } => {
                self.state.registries.borrow_mut().presentation_finished();
                self.notify_observer(StartupEvent::PresentationPrepared { installed });
            }
            Internal::IndexRound { build, facts } => self.finish_index_round(build, facts),
            Internal::SlotPrepared(mut result) => {
                let uri = result.uri.clone();
                // Whatever became of the job, the scopes it answered from are
                // verified in the background. One that was canceled may not
                // have reached all of its queries.
                if self.state.documents.is_open(&uri) {
                    use crate::symbol_jobs::Part;
                    let refreshes = &self.state.symbol_refreshes;
                    if let Some(slots) = result.slot_symbols.take() {
                        refreshes.request(&result.path, Part::Slots, slots, !result.canceled);
                    }
                    refreshes.request(&result.path, Part::Properties, std::mem::take(&mut result.property_symbols), !result.canceled);
                }
                let outcome = self.state.overlay.slots().install_checked(*result);
                let installed = outcome == crate::slot_jobs::InstallOutcome::Installed;
                // An outdated result left its entry stale: refreshing the
                // document demands the job again.
                let refresh = installed || outcome == crate::slot_jobs::InstallOutcome::Outdated;
                if refresh && self.state.documents.is_open(&uri) {
                    self.state.request_refresh(&uri);
                }
                self.notify_observer(StartupEvent::SlotPrepared { installed });
            }
            Internal::SymbolsRefreshed(result) => {
                let published = match self.state.symbol_refreshes.finish(*result) {
                    Some(roots) => {
                        let mut owners = InputOwners::default();
                        owners.paths.extend(self.state.overlay.slots().publish_symbols(&roots));
                        self.state.request_affected(&owners);
                        true
                    }
                    None => false,
                };
                self.notify_observer(StartupEvent::SymbolsRefreshed { published });
            }
        }
    }

    /// Logs the startup registry line once startup's last phase is done and
    /// publishes the trigger-file diagnostics preparation found, then
    /// retires startup's outstanding job.
    fn finish_startup(&mut self, ready: StartupReady) {
        log_registry_ready(&ready.summary, ready.preparing.as_millis(), &self.state.workspace);
        self.state.request_refresh_all();
        self.queue_presentations();
        self.state.registries.borrow_mut().finished();
        self.notify_observer(StartupEvent::RegistryReady);
        self.notify_observer(StartupEvent::RegistryPrepared { job: RegistryJobKind::Startup, thread: ready.thread });
    }

    fn notify_observer(&self, event: StartupEvent) {
        if let Some(observer) = &self.observer {
            let _ = observer.send(event);
        }
    }

    /// Holds a request that needs the index store until the build finishes,
    /// starting a build when none is running.
    fn wait_for_index_build(&mut self, waiter: Waiter, trigger: Trigger) {
        waiter.timings.record_wait(Wait::Index);
        if let IndexBuildState::Building(build) = &mut self.index_build {
            if build.awaiting_list {
                waiter.timings.record_wait(Wait::FileList);
            }
            build.waiters.push(waiter);
            return;
        }
        self.next_build += 1;
        let progress = Arc::new(LspProgress::new(
            self.connection.sender.clone(),
            self.state.profile.supports_work_done_progress,
            LspProgress::INDEX_TOKEN,
        ));
        progress.begin("Indexing the workspace");
        let awaiting_list = self.state.snapshot.load().listing() == Listing::Pending;
        if awaiting_list {
            waiter.timings.record_wait(Wait::FileList);
        }
        tracing::debug!(trigger = %trigger.as_str(), awaiting_list, "index build started");
        self.index_build = IndexBuildState::Building(Build {
            id: self.next_build,
            trigger,
            started: self.state.clock.now(),
            cancel: Arc::new(AtomicBool::new(false)),
            progress,
            waiters: vec![waiter],
            awaiting_list,
            facts: FactsPlan::Full,
            totals: PassTotals::default(),
        });
        if !awaiting_list {
            self.start_index_round();
        }
    }

    /// Starts the building build's next round on a background thread, which
    /// runs the round's store pass (opening the stores on the first round in
    /// the process). Open buffers are offered as known parses: a buffer
    /// whose bytes equal the file's is a parse of those bytes.
    fn start_index_round(&mut self) {
        let IndexBuildState::Building(build) = &mut self.index_build else {
            return;
        };
        build.awaiting_list = false;
        let plan = std::mem::replace(&mut build.facts, FactsPlan::Paths(Vec::new()));
        let (files, known) = {
            let index = self.state.index.lock().expect("index lock poisoned");
            let files: Vec<PathBuf> = match &plan {
                FactsPlan::Full => index.listed().iter().cloned().collect(),
                FactsPlan::Paths(paths) => paths.clone(),
            };
            let known: BTreeMap<PathBuf, crate::graph::DocumentIndex> =
                index.open_buffers().map(|buffer| (buffer.path.clone(), buffer.clone())).collect();
            (files, known)
        };
        self.state.facts_events.borrow_mut().begin_round();
        let Some(internal) = self.internal_tx.clone() else {
            return;
        };
        let id = build.id;
        let cancel = Arc::clone(&build.cancel);
        let progress = Arc::clone(&build.progress);
        let observer = self.observer.clone();
        let gate = self.index_round_gate.clone();
        let facts = Arc::clone(&self.state.facts);
        let inputs = self.state.store_inputs.clone();
        let roots = self.state.store_roots();
        let clock = Arc::clone(&self.state.clock);
        let workspace = self.state.workspace.clone();
        std::thread::spawn(move || {
            let pass = {
                let mut facts = facts.lock().expect("facts lock poisoned");
                if facts.as_ref().is_none_or(|facts| !facts.roots().eq(roots.iter().map(PathBuf::as_path))) {
                    *facts = Some(WorkspaceFacts::open(&roots, &inputs.location(), clock, &workspace));
                }
                let facts = facts.as_mut().expect("facts just opened");
                match plan {
                    FactsPlan::Full => facts.revalidate(&files, &known, progress.as_ref(), &cancel),
                    FactsPlan::Paths(_) if files.is_empty() => PassReport::default(),
                    FactsPlan::Paths(_) => facts.refresh(&files, &known),
                }
            };
            if let Some(observer) = observer {
                let _ = observer.send(StartupEvent::IndexRoundRead);
            }
            if let Some(gate) = gate {
                let _ = gate.recv();
            }
            let _ = internal.send(Internal::IndexRound { build: id, facts: pass });
        });
    }

    /// Reconciles a round's store pass and moves the build on: another
    /// round, ready (answering every waiter), or failed (answering every
    /// waiter with the error). A round from a cancelled build is discarded.
    ///
    /// Another round runs when a Markdown file changed while the pass read
    /// (that round re-reads only those) or when a store switched to memory
    /// (that round re-reads everything). A listed file the pass could not
    /// read, or found missing, fails the build unless it changed meanwhile.
    fn finish_index_round(&mut self, id: u64, facts: PassReport) {
        let current = matches!(&self.index_build, IndexBuildState::Building(build) if build.id == id);
        if !current || facts.cancelled {
            return;
        }
        let touched = self.state.facts_events.borrow_mut().finish_round();
        let failure: Vec<(PathBuf, String)> = {
            let index = self.state.index.lock().expect("index lock poisoned");
            let listed = index.listed();
            facts
                .failed
                .iter()
                .cloned()
                .chain(facts.missing.iter().map(|path| (path.clone(), "the file is missing".to_string())))
                .filter(|(path, _)| listed.contains(path) && !touched.contains(path))
                .collect()
        };
        if let IndexBuildState::Building(build) = &mut self.index_build {
            build.totals.add(&facts);
        }
        if failure.is_empty() {
            let next = if facts.switched {
                Some(FactsPlan::Full)
            } else if !touched.is_empty() {
                Some(FactsPlan::Paths(touched.into_iter().collect()))
            } else {
                None
            };
            if let Some(next) = next {
                if let IndexBuildState::Building(build) = &mut self.index_build {
                    build.facts = next;
                }
                self.start_index_round();
                return;
            }
        }
        self.state.facts_events.borrow_mut().end_build();
        let IndexBuildState::Building(mut build) = std::mem::take(&mut self.index_build) else {
            return;
        };
        build.progress.end();
        let waiters = std::mem::take(&mut build.waiters);
        if failure.is_empty() {
            if let Some(facts) = self.state.facts.lock().expect("facts lock poisoned").as_mut() {
                facts.mark_ready();
            }
            self.log_revalidated(&build);
            self.index_build = IndexBuildState::Ready;
            for waiter in waiters {
                if RENAMES.contains(&waiter.request.method.as_str()) {
                    self.revalidated.insert(waiter.request.id.clone());
                }
                self.proceed(waiter);
            }
            return;
        }
        let (first, error) = &failure[0];
        tracing::warn!(
            unreadable = failure.len(),
            first = %first.display(),
            %error,
            trigger = %build.trigger.as_str(),
            workspace = %self.state.workspace,
            "index build failed"
        );
        let message = format!(
            "dmls could not build the workspace index: {} could not be read ({error}){}",
            first.display(),
            match failure.len() {
                1 => String::new(),
                more => format!(", and {} more file(s)", more - 1),
            }
        );
        self.index_build = IndexBuildState::Failed;
        for waiter in waiters {
            self.answer_waiter(waiter, ErrorCode::RequestFailed, &message, Outcome::Error);
        }
    }

    /// Logs `index store revalidated` for a build that became ready: the
    /// listed Markdown files, and what its rounds' store passes did.
    fn log_revalidated(&self, build: &Build) {
        let markdown = self.state.index.lock().expect("index lock poisoned").listed().len();
        let elapsed_ms = self.state.clock.now().saturating_duration_since(build.started).as_millis();
        tracing::info!(
            markdown,
            unchanged = build.totals.unchanged,
            reparsed = build.totals.reparsed,
            removed = build.totals.removed,
            trigger = %build.trigger.as_str(),
            elapsed_ms,
            workspace = %self.state.workspace,
            "index store revalidated"
        );
    }

    /// Answers a waiting request with an error and emits its completion
    /// event.
    fn answer_waiter(&mut self, waiter: Waiter, code: ErrorCode, message: &str, outcome: Outcome) {
        waiter.timings.end_registry_wait();
        let id = waiter.request.id.clone();
        self.respond(Response::new_err(id.clone(), code as i32, message.to_string()));
        CompletionEvent {
            kind: MessageKind::Request { id: &id },
            method: &waiter.request.method,
            uri: document_uri(&waiter.request.params).as_deref(),
            outcome,
        }
        .emit(&waiter.timings);
    }

    /// Cancels a request waiting for the index build. The build continues for
    /// any other waiter; a build nobody waits for any more is cancelled and
    /// never becomes ready.
    ///
    /// ## Returns
    ///
    /// Whether `id` was waiting.
    fn cancel_index_waiter(&mut self, id: &RequestId) -> bool {
        let IndexBuildState::Building(build) = &mut self.index_build else {
            return false;
        };
        let Some(position) = build.waiters.iter().position(|waiter| waiter.request.id == *id) else {
            return false;
        };
        let waiter = build.waiters.remove(position);
        if build.waiters.is_empty() {
            build.progress.end();
            tracing::debug!(trigger = %build.trigger.as_str(), "index build cancelled");
            // Dropping the build stops its workers.
            self.index_build = IndexBuildState::NotStarted;
            self.state.facts_events.borrow_mut().end_build();
        }
        self.answer_waiter(waiter, ErrorCode::RequestCanceled, "request was cancelled", Outcome::Cancelled);
        true
    }

    /// Handles a finished registry job: publishes the diagnostics refresh
    /// held for its document and the trigger-file diagnostics it changed,
    /// then lets its waiting requests proceed. A registry a change made
    /// stale again meanwhile is queued again by whichever of them needs it.
    fn finish_registry_job(&mut self, path: Option<PathBuf>) {
        let pending = path.and_then(|path| self.state.registries.borrow_mut().take(&path));
        if let Some(uri) = pending.as_ref().and_then(|pending| pending.refresh.as_ref())
            && self.state.documents.is_open(uri)
        {
            self.state.request_refresh(uri);
        }
        self.state.publish_trigger_transitions();
        for waiter in pending.into_iter().flat_map(|pending| pending.waiters) {
            self.proceed(waiter);
        }
        self.queue_presentations();
        self.state.registries.borrow_mut().finished();
    }

    /// Cancels a request waiting for a trigger registry. The preparation
    /// continues: its result is cached, and other needs may wait on it.
    ///
    /// ## Returns
    ///
    /// Whether `id` was waiting.
    fn cancel_registry_waiter(&mut self, id: &RequestId) -> bool {
        let Some(waiter) = self.state.registries.borrow_mut().cancel(id) else {
            return false;
        };
        self.answer_waiter(waiter, ErrorCode::RequestCanceled, "request was cancelled", Outcome::Cancelled);
        true
    }

    /// Stops the registry worker at shutdown, releases startup's
    /// coordination, and answers every request waiting for a trigger
    /// registry once.
    fn abandon_registry_waiters(&mut self) {
        let waiters = self.state.registries.borrow_mut().shut_down();
        for waiter in waiters {
            self.answer_waiter(waiter, ErrorCode::ServerCancelled, "the server is shutting down", Outcome::Cancelled);
        }
    }

    /// Stops a running build at shutdown, answering its waiters.
    fn abandon_index_build(&mut self) {
        let IndexBuildState::Building(mut build) = std::mem::take(&mut self.index_build) else {
            return;
        };
        build.progress.end();
        self.state.facts_events.borrow_mut().end_build();
        for waiter in std::mem::take(&mut build.waiters) {
            self.answer_waiter(waiter, ErrorCode::ServerCancelled, "the server is shutting down", Outcome::Cancelled);
        }
    }

    /// Panic boundary: a panicking handler answers `InternalError` instead
    /// of taking down the request loop.
    ///
    /// Every path ends in exactly one completion event, emitted after the
    /// response is sent so the figure covers the send. A request that needs
    /// the index store while it is not ready, or a trigger registry that is
    /// not prepared, waits for it instead (see [`crate::index_build`] and
    /// [`crate::registry_jobs`]); its event is emitted when it is answered.
    fn handle_request(&mut self, request: Request) {
        let timings = std::mem::replace(
            &mut self.state.timings,
            RequestTimings::start(Arc::clone(&self.state.clock)),
        );
        self.proceed(Waiter { request, timings });
    }

    /// Answers a request once its prerequisites are in place, parking it on
    /// the first one that is not: the index build, then the trigger registry
    /// of its document. A cancellation already in the inbox answers it first. A parked request comes back here when that
    /// prerequisite finishes, so each is checked again.
    fn proceed(&mut self, waiter: Waiter) {
        waiter.timings.end_registry_wait();
        // Handled now rather than in their turn, so the request is answered
        // before it starts or waits for anything.
        for cancellation in self.inbox.take_cancellations(&waiter.request.id) {
            self.state.timings = RequestTimings::start(Arc::clone(&self.state.clock));
            self.handle_notification(cancellation);
        }
        if !self.cancelled.contains(&waiter.request.id) {
            if let Some(trigger) = Trigger::for_method(&waiter.request.method)
                && self.needs_index_build(&waiter.request)
            {
                self.wait_for_index_build(waiter, trigger);
                return;
            }
            if let Some(need) = self.request_registry_need(&waiter.request) {
                waiter.timings.begin_registry_wait();
                self.state.registries.borrow_mut().wait_for(need, None, Some(waiter));
                return;
            }
        }
        self.state.timings = waiter.timings;
        self.answer_request(waiter.request);
    }

    /// Whether a request that needs the index store must wait for a build:
    /// one is running, the store is not ready, or (in fallback watch mode,
    /// where no event reports a file changed outside the editor) it is a
    /// rename that has not had its own revalidation yet.
    fn needs_index_build(&mut self, request: &Request) -> bool {
        if matches!(self.index_build, IndexBuildState::Building(_)) {
            return true;
        }
        if !self.state.facts_ready() {
            return true;
        }
        self.state.watch_mode == WatchMode::ServerRescan
            && RENAMES.contains(&request.method.as_str())
            && !self.revalidated.remove(&request.id)
    }

    /// The trigger registry a schema-dependent request's document needs
    /// prepared (see [`ServerState::registry_need`]).
    fn request_registry_need(&self, request: &Request) -> Option<RegistryNeed> {
        if !SCHEMA_DEPENDENT.contains(&request.method.as_str()) {
            return None;
        }
        let uri: Uri = document_uri(&request.params)?.parse().ok()?;
        self.state.registry_need(&uri)
    }

    /// Dispatches a request and answers it, under the panic boundary; see
    /// [`handle_request`](Self::handle_request).
    fn answer_request(&mut self, request: Request) {
        let id = request.id.clone();
        let method = request.method.clone();
        let uri = document_uri(&request.params);
        let outcome = if self.cancelled.take(&id) {
            self.respond(Response::new_err(
                id.clone(),
                ErrorCode::RequestCanceled as i32,
                "request was cancelled".to_string(),
            ));
            Outcome::Cancelled
        } else {
            match catch_unwind(AssertUnwindSafe(|| self.dispatch_request(request))) {
                Ok(response) => {
                    let outcome = response_outcome(&response);
                    self.respond(response);
                    outcome
                }
                Err(_) => {
                    tracing::error!(id = %id, "request handler panicked");
                    self.respond(Response::new_err(
                        id.clone(),
                        ErrorCode::InternalError as i32,
                        "request handler panicked".to_string(),
                    ));
                    Outcome::Panic
                }
            }
        };
        CompletionEvent {
            kind: MessageKind::Request { id: &id },
            method: &method,
            uri: uri.as_deref(),
            outcome,
        }
        .emit(&self.state.timings);
    }

    fn dispatch_request(&mut self, request: Request) -> Response {
        let id = request.id.clone();
        match request.method.as_str() {
            DocumentSymbolRequest::METHOD => self.document_symbol(id, request.params),
            WorkspaceSymbolRequest::METHOD => self.workspace_symbol(id, request.params),
            GotoDefinition::METHOD => self.definition(id, request.params),
            DocumentLinkRequest::METHOD => self.document_link(id, request.params),
            References::METHOD => self.references(id, request.params),
            DocumentHighlightRequest::METHOD => self.document_highlight(id, request.params),
            FoldingRangeRequest::METHOD => self.folding_range(id, request.params),
            HoverRequest::METHOD => self.hover(id, request.params),
            SemanticTokensFullRequest::METHOD => self.semantic_tokens_full(id, request.params),
            SemanticTokensRangeRequest::METHOD => self.semantic_tokens_range(id, request.params),
            Completion::METHOD => self.completion(id, request.params),
            CodeActionRequest::METHOD => self.code_action(id, request.params),
            Formatting::METHOD => self.formatting(id, request.params),
            PrepareRenameRequest::METHOD => self.prepare_rename(id, request.params),
            Rename::METHOD => self.rename(id, request.params),
            WillRenameFiles::METHOD => self.will_rename_files(id, request.params),
            lsp_types::request::ExecuteCommand::METHOD => self.execute_command(id, request.params),
            #[cfg(test)]
            logging_tests::PANIC_METHOD => panic!("test handler panic"),
            other => {
                tracing::debug!(method = other, "unhandled request");
                Response::new_err(
                    id,
                    ErrorCode::MethodNotFound as i32,
                    format!("dmls does not support `{other}` yet"),
                )
            }
        }
    }

    fn document_symbol(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<DocumentSymbolParams>(params) else {
            return invalid_params(id);
        };
        let symbols = self
            .state
            .with_document(&params.text_document.uri, |ctx| {
                self.state.registry.document_symbols(ctx)
            })
            .unwrap_or_default();
        Response::new_ok(id, DocumentSymbolResponse::Nested(symbols))
    }

    fn workspace_symbol(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<WorkspaceSymbolParams>(params) else {
            return invalid_params(id);
        };
        let symbols = self.state.timings.time(Stage::ProviderChain, || {
            let documents = self.state.symbol_documents();
            self.state.registry.workspace_symbols(&params.query, &documents)
        });
        Response::new_ok(id, WorkspaceSymbolResponse::Nested(symbols))
    }

    fn definition(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<GotoDefinitionParams>(params) else {
            return invalid_params(id);
        };
        let position = params.text_document_position_params.position;
        let uri = params.text_document_position_params.text_document.uri;
        self.state.prepare_target(self.state.target_at(&uri, position));
        let locations = self
            .state
            .with_document(&uri, |ctx| match ctx.source_map.lsp_to_byte(position) {
                Some(offset) => self.state.registry.definition(ctx, offset),
                None => Vec::new(),
            })
            .unwrap_or_default();
        Response::new_ok(id, GotoDefinitionResponse::Array(locations))
    }

    fn document_link(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<DocumentLinkParams>(params) else {
            return invalid_params(id);
        };
        let links = self
            .state
            .with_document(&params.text_document.uri, |ctx| {
                self.state.registry.document_links(ctx)
            })
            .unwrap_or_default();
        Response::new_ok(id, links)
    }

    fn references(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<ReferenceParams>(params) else {
            return invalid_params(id);
        };
        let position = params.text_document_position.position;
        let uri = params.text_document_position.text_document.uri;
        let include = params.context.include_declaration;
        let graph = self.state.request_graph(&self.state.reference_targets(&uri, position));
        let locations = self
            .state
            .with_document_over(&uri, &graph, |ctx| match ctx.source_map.lsp_to_byte(position) {
                Some(offset) => self.state.registry.references(ctx, offset, include),
                None => Vec::new(),
            })
            .unwrap_or_default();
        Response::new_ok(id, locations)
    }

    fn document_highlight(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<DocumentHighlightParams>(params) else {
            return invalid_params(id);
        };
        let position = params.text_document_position_params.position;
        let uri = params.text_document_position_params.text_document.uri;
        let highlights = self
            .state
            .with_document(&uri, |ctx| match ctx.source_map.lsp_to_byte(position) {
                Some(offset) => self.state.registry.document_highlights(ctx, offset),
                None => Vec::new(),
            })
            .unwrap_or_default();
        Response::new_ok(id, highlights)
    }

    fn folding_range(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<FoldingRangeParams>(params) else {
            return invalid_params(id);
        };
        let folds = self
            .state
            .with_document(&params.text_document.uri, |ctx| {
                self.state.registry.folding_ranges(ctx)
            })
            .unwrap_or_default();
        Response::new_ok(id, folds)
    }

    fn hover(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<HoverParams>(params) else {
            return invalid_params(id);
        };
        let position = params.text_document_position_params.position;
        let uri = params.text_document_position_params.text_document.uri;
        self.state.prepare_target(self.state.target_at(&uri, position));
        let hover = self
            .state
            .with_document(&uri, |ctx| {
                let authoring = ctx.source_map.lsp_to_byte(position)
                    .and_then(|offset| self.state.registry.hover(ctx, offset));
                {
                    for diagnostic in self.state.provider_diagnostics(ctx).iter() {
                        if diagnostic.range.start <= position && position <= diagnostic.range.end
                            && let Some(event) = diagnostic.data.as_ref().and_then(|data| data.get("user_event"))
                            && let Some(occurrence) = ctx.occurrence_for(event)
                        {
                            if let Some(range) = authoring.as_ref().and_then(|hover| hover.range)
                                && diagnostic.range.start <= range.start && range.end <= diagnostic.range.end
                            { continue; }
                            let entry = darkmatter::user_events::presentation::LogEntry::new(&occurrence, None);
                            let mut hover = self.state.profile.user_event_hover(&entry, Some(diagnostic.range));
                            if let Some(lsp_types::Hover { contents: lsp_types::HoverContents::Markup(help), .. }) = &authoring
                                && let lsp_types::HoverContents::Markup(content) = &mut hover.contents
                            {
                                content.value.push_str("\n\n");
                                content.value.push_str(&help.value);
                            }
                            return Some(hover);
                        }
                    }
                }
                authoring
            })
            .flatten();
        Response::new_ok(id, hover)
    }

    fn semantic_tokens_full(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<SemanticTokensParams>(params) else {
            return invalid_params(id);
        };
        // A missing document answers `null` (no tokens), the same empty-result
        // convention neighboring providers use for an unknown document.
        let result = self
            .state
            .with_document(&params.text_document.uri, |ctx| {
                SemanticTokensResult::Tokens(crate::providers::semantic_tokens::semantic_tokens_full(
                    ctx,
                ))
            });
        Response::new_ok(id, result)
    }

    fn semantic_tokens_range(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<SemanticTokensRangeParams>(params) else {
            return invalid_params(id);
        };
        let range = params.range;
        let result = self
            .state
            .with_document(&params.text_document.uri, |ctx| {
                SemanticTokensRangeResult::Tokens(
                    crate::providers::semantic_tokens::semantic_tokens_range(ctx, range),
                )
            });
        Response::new_ok(id, result)
    }

    fn completion(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<CompletionParams>(params) else {
            return invalid_params(id);
        };
        let position = params.text_document_position.position;
        let uri = params.text_document_position.text_document.uri;
        self.state.prepare_target(self.state.target_at(&uri, position));
        let items = self
            .state
            .with_document(&uri, |ctx| match ctx.source_map.lsp_to_byte(position) {
                Some(offset) => self.state.registry.completion(ctx, offset),
                None => Vec::new(),
            })
            .unwrap_or_default();
        Response::new_ok(id, CompletionResponse::Array(items))
    }

    /// Runs a `workspace/executeCommand`: a schema-slot grant (saved to the
    /// user's `permissions.file-read`, or kept for this server process) or a
    /// slot refresh. Either marks every slot snapshot stale; the refreshes it
    /// demands run on the slot worker, so the answer never waits for one.
    fn execute_command(&mut self, id: RequestId, params: serde_json::Value) -> Response {
        use crate::diagnostics::slots::{GRANT_SLOT_READ_COMMAND, REFRESH_SCHEMA_SLOTS_COMMAND, SlotGrantChoice};
        let Ok(params) = serde_json::from_value::<lsp_types::ExecuteCommandParams>(params) else {
            return invalid_params(id);
        };
        self.state.state_changed();
        // Both commands resolve every slot again, a grant under other
        // permissions; each resolution asks for its symbol scopes anew.
        self.state.symbol_refreshes.clear();
        match params.command.as_str() {
            GRANT_SLOT_READ_COMMAND => {
                let Some(choice) = params
                    .arguments
                    .first()
                    .and_then(|argument| serde_json::from_value::<SlotGrantChoice>(argument.clone()).ok())
                else {
                    return invalid_params(id);
                };
                if let Err(message) = self.state.grant_slot_read(&choice) {
                    return Response::new_err(id, ErrorCode::InvalidParams as i32, message);
                }
            }
            REFRESH_SCHEMA_SLOTS_COMMAND => {
                self.state.overlay.slots().invalidate_all();
            }
            other => {
                return Response::new_err(id, ErrorCode::InvalidParams as i32, format!("dmls has no command `{other}`"));
            }
        }
        self.state.request_refresh_all();
        Response::new_ok(id, serde_json::Value::Null)
    }

    fn code_action(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<CodeActionParams>(params) else {
            return invalid_params(id);
        };
        let uri = params.text_document.uri;
        let diagnostics = params.context.diagnostics;
        let actions = self
            .state
            .with_document(&uri, |ctx| {
                let current = self.state.provider_diagnostics(ctx);
                let diagnostics: Vec<_> = diagnostics.iter().filter_map(|supplied| {
                    current.iter().find(|candidate| {
                        candidate.range == supplied.range
                            && (supplied.data.is_none() || candidate.data == supplied.data)
                            && crate::diagnostics::user_events::publish((*candidate).clone()).code == supplied.code
                    }).cloned()
                }).collect();
                let mut actions = crate::providers::code_actions::code_actions(ctx, &diagnostics);
                for action in &mut actions {
                    if let lsp_types::CodeActionOrCommand::CodeAction(action) = action
                        && let Some(diagnostics) = &mut action.diagnostics
                    {
                        for diagnostic in diagnostics {
                            *diagnostic = crate::diagnostics::user_events::publish(diagnostic.clone());
                        }
                    }
                }
                actions
            })
            .unwrap_or_default();
        Response::new_ok(id, actions)
    }

    /// Answers with the provider's edits after showing its warnings (a
    /// declined or impossible format) as `Warning` messages, so the client
    /// sees why nothing changed before the empty edit list arrives.
    fn formatting(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<DocumentFormattingParams>(params) else {
            return invalid_params(id);
        };
        let outcome = self
            .state
            .with_document(&params.text_document.uri, |ctx| {
                crate::providers::formatting::formatting(ctx)
            })
            .unwrap_or_default();
        for warning in outcome.warnings {
            show_message(&self.connection.sender, MessageType::WARNING, warning);
        }
        Response::new_ok(id, outcome.edits)
    }

    fn prepare_rename(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<TextDocumentPositionParams>(params) else {
            return invalid_params(id);
        };
        let snapshot = self.state.snapshot.load();
        let env = self.state.rename_env(snapshot.as_ref());
        let response = self.state.timings.time(Stage::ProviderChain, || {
            crate::providers::rename::prepare_rename(
                &env,
                &params.text_document.uri,
                params.position,
            )
        });
        Response::new_ok(id, response)
    }

    fn rename(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<RenameParams>(params) else {
            return invalid_params(id);
        };
        let position = params.text_document_position.position;
        let uri = params.text_document_position.text_document.uri;
        let targets: Vec<PathBuf> = uri_to_file_path(&uri).into_iter().collect();
        self.state.refresh_rename_referrers(&targets);
        let graph = self.state.request_graph(&targets);
        let env = self.state.rename_env(&graph);
        let renamed = self.state.timings.time(Stage::ProviderChain, || {
            crate::providers::rename::rename(&env, &uri, position, &params.new_name)
        });
        match renamed {
            Ok(edit) => Response::new_ok(id, edit),
            // Refuse unsafe/ambiguous renames with an error the client surfaces,
            // rather than applying a partial edit (spec criterion 9).
            Err(error) => Response::new_err(
                id,
                ErrorCode::InvalidRequest as i32,
                error.message().to_string(),
            ),
        }
    }

    fn will_rename_files(&self, id: RequestId, params: serde_json::Value) -> Response {
        let Ok(params) = serde_json::from_value::<RenameFilesParams>(params) else {
            return invalid_params(id);
        };
        let renamed: Vec<PathBuf> = params
            .files
            .iter()
            .filter_map(|file| file.old_uri.parse::<Uri>().ok().as_ref().and_then(uri_to_file_path))
            .collect();
        self.state.refresh_rename_referrers(&renamed);
        let graph = self.state.request_graph(&renamed);
        let env = self.state.rename_env(&graph);
        let edit = self.state.timings.time(Stage::ProviderChain, || {
            crate::providers::rename::will_rename_files(&env, &params.files)
        });
        Response::new_ok(id, edit)
    }

    fn handle_notification(&mut self, notification: Notification) {
        let method = notification.method.clone();
        let uri = document_uri(&notification.params);
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            self.dispatch_notification(notification)
        }));
        let outcome = match outcome {
            Ok(()) => Outcome::Ok,
            Err(_) => {
                tracing::error!(method = %method, "notification handler panicked");
                Outcome::Panic
            }
        };
        CompletionEvent {
            kind: MessageKind::Notification,
            method: &method,
            uri: uri.as_deref(),
            outcome,
        }
        .emit(&self.state.timings);
    }

    fn dispatch_notification(&mut self, notification: Notification) {
        match notification.method.as_str() {
            DidOpenTextDocument::METHOD => {
                let Some(params) =
                    parse_params::<DidOpenTextDocumentParams>(notification.params)
                else {
                    return;
                };
                let document = params.text_document;
                tracing::debug!(uri = document.uri.as_str(), version = document.version, "didOpen");
                let uri = document.uri;
                let text = document.text;
                self.state
                    .documents
                    .open(uri.clone(), document.version, text.clone());
                let owners = self.state.note_schema_buffer(&uri, Some(&text));
                self.state.index_buffer(&uri, &text);
                self.state.request_refresh(&uri);
                if is_unsaved_file(&uri) {
                    self.state.request_refresh_all();
                }
                self.state.request_affected(&owners);
            }
            DidChangeTextDocument::METHOD => {
                let Some(params) =
                    parse_params::<DidChangeTextDocumentParams>(notification.params)
                else {
                    return;
                };
                self.apply_change(params);
            }
            DidCloseTextDocument::METHOD => {
                let Some(params) =
                    parse_params::<DidCloseTextDocumentParams>(notification.params)
                else {
                    return;
                };
                let uri = params.text_document.uri;
                tracing::debug!(uri = uri.as_str(), "didClose");
                if let Err(error) = self.state.documents.close(&uri) {
                    tracing::warn!("{error}");
                }
                self.state.close_buffer(&uri);
                if let Some(path) = uri_to_file_path(&uri) {
                    self.state.symbol_refreshes.forget(&path);
                }
                let owners = self.state.note_schema_buffer(&uri, None);
                self.state.overlay.forget(&uri);
                self.state.graph_facts.borrow_mut().remove(&uri);
                self.state.analyses.forget(&uri);
                let reported_on = self.state.sequence_sources.borrow_mut().remove(&uri).unwrap_or_default();
                // Replace the closed document's markers with what a closed file
                // keeps (a skipped trigger's warning).
                let kept = self.state.closed_file_diagnostics(&uri);
                self.state.pending.borrow_mut().closed(&uri);
                let unsaved = is_unsaved_file(&uri);
                self.state.diagnostics.publish(uri, None, kept);
                // A finding it published on another document goes with it.
                let reported_on: HashSet<_> = reported_on
                    .iter()
                    .map(|finding| biscuit_file::PathIdentity::new(&finding.primary.path))
                    .collect();
                if !reported_on.is_empty() {
                    for open in self.state.documents.open_uris() {
                        if uri_to_file_path(&open)
                            .is_some_and(|path| reported_on.contains(&biscuit_file::PathIdentity::new(&path)))
                        {
                            self.state.request_refresh(&open);
                        }
                    }
                }
                if unsaved {
                    self.state.request_refresh_all();
                } else {
                    self.state.prepare_open_documents();
                }
                self.state.request_affected(&owners);
            }
            DidSaveTextDocument::METHOD => {
                let Some(params) =
                    parse_params::<DidSaveTextDocumentParams>(notification.params)
                else {
                    return;
                };
                // Full sync keeps the saved buffer itself authoritative, so the
                // save carries no new state for that document. It is, however,
                // the trigger for the server-side rescan fallback: a
                // `ServerRescan` client (no reliable watcher) learns about
                // *other* files that were created/changed/deleted on disk only
                // here — a `ClientWatched` client gets that from
                // `didChangeWatchedFiles`, so it skips the scan.
                tracing::debug!(uri = params.text_document.uri.as_str(), "didSave");
                let mut owners = InputOwners::default();
                let saved = uri_to_file_path(&params.text_document.uri);
                if let Some(path) = &saved {
                    owners.paths.extend(self.state.slot_inputs_changed(std::slice::from_ref(path)));
                }
                // Without watches, a save is when a slot's other inputs are
                // re-checked: by `stat`, not by content.
                if self.state.watch_mode == WatchMode::ServerRescan || self.state.schema_watch_fallback {
                    let stale = self.state.overlay.slots().recheck_stats();
                    self.state.symbol_refreshes.documents_stale(&stale);
                    owners.paths.extend(stale);
                    if let Some(path) = &saved {
                        self.state.symbol_refreshes.saved_unwatched(path);
                    }
                }
                // Schemas are read from disk, so saving one (open or not) is an
                // input change; unsaved edits are not.
                if let Some(path) = uri_to_file_path(&params.text_document.uri)
                    && crate::overlay::is_schema_source_path(&path)
                {
                    owners.extend(self.state.overlay.invalidate_trigger_inputs(&[path]));
                    self.state.prepare_workspace_registries();
                }
                if self.state.watch_mode == WatchMode::ClientWatched && self.state.schema_watch_fallback {
                    // No watcher covers schema inputs or Markdown
                    // dependencies outside the workspace. Host
                    // registrations reload after the settle window, as a
                    // watched change would.
                    self.state.overlay.invalidate_unwatched_inputs();
                    self.state.prepare_workspace_registries();
                    self.state.recheck_dependencies();
                    self.state.request_refresh_all();
                }
                if self.state.watch_mode == WatchMode::ClientWatched {
                    let changed = self.state.rescan_discovery_inputs();
                    if self.state.invalidate_contexts(changed.iter().map(PathBuf::as_path)) {
                        self.state.overlay.invalidate_all_trigger_registries();
                        self.state.prepare_workspace_registries();
                        self.state.request_refresh_all();
                    }
                }
                if self.state.watch_mode == WatchMode::ServerRescan {
                    // The relist reports what joined or left the list; the
                    // index store then re-reads those and the saved file.
                    self.state.rescan_workspace();
                    if let Some(saved) = uri_to_file_path(&params.text_document.uri) {
                        self.state.facts_saved(&saved);
                    }
                    // Schema-root YAML is intentionally outside Markdown
                    // workspace discovery, but a save is also the watcher-less
                    // trigger-registry rescan boundary.
                    self.state.request_refresh_all();
                }
                self.state.request_affected(&owners);
            }
            DidChangeConfiguration::METHOD => {
                let Some(params) =
                    parse_params::<DidChangeConfigurationParams>(notification.params)
                else {
                    return;
                };
                tracing::debug!("didChangeConfiguration");
                let workspace = self.state.config.effective().workspace.clone();
                let refresh = self.state.reload_config(params.settings);
                self.after_config_change(&workspace, refresh);
                // A slot can read the environment or context, which no file
                // event reports: every snapshot is refreshed.
                self.state.symbol_refreshes.clear();
                self.state.overlay.slots().invalidate_all();
                self.state.request_refresh_all();
            }
            DidChangeWatchedFiles::METHOD => {
                let Some(params) =
                    parse_params::<DidChangeWatchedFilesParams>(notification.params)
                else {
                    return;
                };
                self.apply_watched_changes(params);
            }
            Cancel::METHOD => {
                let Some(id) = cancelled_request(&notification.params) else {
                    tracing::warn!("malformed notification params: `$/cancelRequest` names no request");
                    return;
                };
                tracing::debug!(id = %id, "cancelRequest");
                if !self.cancel_index_waiter(&id) && !self.cancel_registry_waiter(&id) {
                    self.cancelled.record(id);
                }
            }
            Initialized::METHOD => {}
            other => {
                tracing::debug!(method = other, "ignoring notification");
            }
        }
    }

    /// Publishes config diagnostics, re-registers the workspace watchers
    /// when the discovery globs changed from `workspace`, and requests a
    /// semantic-token refresh when `refresh` says so.
    fn after_config_change(&mut self, workspace: &crate::config::WorkspaceConfig, refresh: bool) {
        show_config_diagnostics(&self.connection.sender, &self.state.config);
        if self.state.config.effective().workspace != *workspace {
            self.register_workspace_watchers(true);
        }
        if refresh {
            self.send_semantic_tokens_refresh();
        }
    }

    /// Applies a change to the document's text. Indexing it waits for
    /// [`ServerState::commit_edits`], so a burst indexes its last text only.
    fn apply_change(&mut self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        let version = params.text_document.version;
        tracing::debug!(uri = uri.as_str(), version, "didChange");
        // Full-document sync: only whole-text replacement events are valid.
        let mut applied = false;
        for change in params.content_changes {
            if change.range.is_some() {
                tracing::warn!(
                    uri = uri.as_str(),
                    "ignoring ranged change: dmls advertises full document sync"
                );
                continue;
            }
            match self.state.documents.change(&uri, version, change.text) {
                Ok(()) => applied = true,
                Err(error) => tracing::warn!("{error}"),
            }
        }
        if applied {
            let now = self.state.clock.now();
            self.state.pending.borrow_mut().edited(&uri, now);
        }
    }

    /// Applies coalesced `didChangeWatchedFiles` events to the workspace index.
    ///
    /// Every event drops the cached contexts built from its file, if any
    /// (see [`RepositoryContexts::invalidate`]), and invalidates the trigger
    /// registries it affects (every registry, when a context dropped or Git
    /// metadata changed, which can move a schema root), then queues the
    /// preparation of the workspace scopes' stale registries. Git metadata
    /// does nothing else. A config file or ignore file change re-lists the
    /// workspace (the config file also reloads the configuration). Any other
    /// change, a workspace file such as `pnpm-workspace.yaml` included,
    /// updates the file list unless the document is open; see
    /// [`ServerState::apply_disk_changes`].
    ///
    /// Only a batch of changes to files' contents is narrowed to the
    /// documents it reaches. One that can create or remove a file, or that
    /// changes a context, the configuration, or an ignore file, refreshes
    /// every open document: nothing records which documents asked whether a
    /// file exists.
    fn apply_watched_changes(&mut self, params: DidChangeWatchedFilesParams) {
        let events = params.changes.into_iter().filter_map(|event| {
            uri_to_file_path(&event.uri).map(|path| (path, event.typ))
        });
        let changes = coalesce_changes(events);
        let dropped = self
            .state
            .invalidate_contexts(changes.iter().map(|change| change.path.as_path()));
        let unlisted =
            |path: &Path| is_git_metadata(path) || is_config_file(path) || is_ignore_file(path);
        let exists = self.state.changes_existence(&changes);
        let all = dropped || exists || changes.iter().any(|change| unlisted(&change.path));
        let changed: Vec<PathBuf> = changes.iter().map(|change| change.path.clone()).collect();
        let mut owners = InputOwners::default();
        owners.extend(self.state.overlay.invalidate_trigger_inputs(&changed));
        // A manifest can add, remove, or move a schema root of any document.
        if dropped || changes.iter().any(|change| is_git_metadata(&change.path)) {
            self.state.overlay.invalidate_all_trigger_registries();
        }
        for change in &changes {
            self.state.note_repository_change(&change.path);
        }
        owners.paths.extend(self.state.slot_inputs_changed(&changed));
        self.state.prepare_workspace_registries();
        // These rebuild the list (and, for the config file, everything the
        // configuration shapes).
        if changes.iter().any(|change| is_config_file(&change.path)) {
            let workspace = self.state.config.effective().workspace.clone();
            let refresh = self.state.reload_config_file();
            self.after_config_change(&workspace, refresh);
        } else if changes.iter().any(|change| is_ignore_file(&change.path)) {
            self.state.relist();
        }
        let facts_paths: Vec<PathBuf> = changes
            .iter()
            .filter(|change| !unlisted(&change.path))
            .map(|change| change.path.clone())
            .collect();
        let mut applied: Vec<(&Path, FileChangeType)> = Vec::with_capacity(changes.len());
        for change in &changes {
            if unlisted(&change.path) {
                continue;
            }
            // An open buffer is authoritative over disk; skip its watch events.
            if let Some(uri) = crate::workspace::file_path_to_uri(&change.path)
                && self.state.documents.is_open(&uri)
            {
                continue;
            }
            tracing::debug!(path = %change.path.display(), "watched change");
            applied.push((&change.path, change.kind));
        }
        // A dropped context has already re-resolved every reference.
        self.state.apply_disk_changes(&applied, exists && !dropped);
        // After the index, so its parse of the new bytes serves the row. Rows
        // hold disk state, so an open document's disk change reaches the
        // store even though its buffer stays authoritative.
        self.state.facts_changed(facts_paths);
        if all {
            self.state.request_refresh_all();
        } else {
            self.state.prepare_open_documents();
        }
        self.state.request_affected(&owners);
    }

    fn respond(&self, response: Response) {
        if let Err(error) = self.connection.sender.send(Message::Response(response)) {
            tracing::warn!("failed to send response: {error}");
        }
    }

    /// Requests `workspace/semanticTokens/refresh` with a freshly allocated,
    /// unique id, tracked as outstanding until the client responds.
    fn send_semantic_tokens_refresh(&mut self) {
        let id = self.refresh.issue();
        send_refresh_request(&self.connection.sender, id);
    }
}

/// Whether `uri` names a file that is not on disk, so opening or closing its
/// buffer makes a file appear or disappear for the documents that refer to
/// it.
fn is_unsaved_file(uri: &Uri) -> bool {
    uri_to_file_path(uri).is_some_and(|path| !path.exists())
}

/// The buffer name of an `untitled:` URI (`untitled:Untitled-1` gives
/// `Untitled-1`); `None` for any other scheme.
fn untitled_name(uri: &Uri) -> Option<String> {
    let rest = uri.as_str().strip_prefix("untitled:")?;
    let name = rest.rsplit(['/', '\\']).find(|segment| !segment.is_empty()).unwrap_or("untitled");
    Some(name.to_string())
}

/// How a dispatched request's response reads in the completion event.
fn response_outcome(response: &Response) -> Outcome {
    match &response.error {
        None => Outcome::Ok,
        Some(error) if error.code == ErrorCode::RequestCanceled as i32 => Outcome::Cancelled,
        Some(_) => Outcome::Error,
    }
}

/// Builds an `InvalidParams` error response for a malformed request payload.
fn invalid_params(id: RequestId) -> Response {
    Response::new_err(
        id,
        ErrorCode::InvalidParams as i32,
        "malformed request params".to_string(),
    )
}

/// Whether a config change affects the semantic-token stream.
///
/// Only two knobs change the emitted tokens: the `semantic_tokens.enable`
/// master switch and `wiki.enable` (which gates the F4 wiki family). Any other
/// config change leaves the token stream identical, so no refresh is warranted.
fn semantic_tokens_refresh_needed(before: &crate::DmlsConfig, after: &crate::DmlsConfig) -> bool {
    before.semantic_tokens != after.semantic_tokens || before.wiki.enable != after.wiki.enable
}

/// Whether the server should send `workspace/semanticTokens/refresh` after a
/// config change: the change must be token-affecting **and** the client must
/// honor the refresh request. An incapable client still gets the new config on
/// its next full/range request — it just is not proactively nudged.
fn should_request_semantic_tokens_refresh(
    profile: &ClientProfile,
    before: &crate::DmlsConfig,
    after: &crate::DmlsConfig,
) -> bool {
    profile.supports_semantic_tokens_refresh && semantic_tokens_refresh_needed(before, after)
}

/// Sends a `workspace/semanticTokens/refresh` request under a pre-allocated id.
///
/// The client's response is retired later by the loop via [`RefreshLedger`]; a
/// send failure (the client is gone) is logged rather than propagated, so a
/// token-config change never fails the `didChangeConfiguration` notification
/// that triggered it.
fn send_refresh_request(sender: &Sender<Message>, id: RequestId) {
    let request = Request::new(
        id,
        SemanticTokensRefresh::METHOD.to_string(),
        serde_json::Value::Null,
    );
    if let Err(error) = sender.send(Message::Request(request)) {
        tracing::warn!("failed to request semantic-tokens refresh: {error}");
    }
}

/// Sends one `window/showMessage` notification; a send failure (the client
/// is gone) is logged.
fn show_message(sender: &Sender<Message>, typ: MessageType, message: String) {
    let Ok(params) = serde_json::to_value(ShowMessageParams { typ, message }) else {
        return;
    };
    let notification = Notification::new(ShowMessage::METHOD.to_string(), params);
    if let Err(error) = sender.send(Message::Notification(notification)) {
        tracing::warn!("failed to show a message: {error}");
    }
}

/// Shows every finding of the configuration just loaded or changed, one
/// message each. The findings are recomputed on every load, so a migration
/// warning appears once per load or change and never per request.
fn show_config_diagnostics(sender: &Sender<Message>, config: &ConfigState) {
    for diagnostic in config.diagnostics() {
        let typ = match diagnostic.severity {
            ConfigSeverity::Error => MessageType::ERROR,
            ConfigSeverity::Warning => MessageType::WARNING,
        };
        show_message(sender, typ, format!("dmls: {diagnostic}"));
    }
}

/// Deserializes notification params, logging (not crashing) on mismatch.
fn parse_params<P: serde::de::DeserializeOwned>(params: serde_json::Value) -> Option<P> {
    match serde_json::from_value(params) {
        Ok(parsed) => Some(parsed),
        Err(error) => {
            tracing::warn!("malformed notification params: {error}");
            None
        }
    }
}

#[cfg(test)]
mod logging_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_untitled_name_reads_only_untitled_uris() {
        let name = |text: &str| untitled_name(&text.parse::<Uri>().unwrap());
        assert_eq!(name("untitled:Untitled-1").as_deref(), Some("Untitled-1"));
        assert_eq!(name("untitled:/scratch/notes.md").as_deref(), Some("notes.md"));
        assert_eq!(name("untitled:").as_deref(), Some("untitled"));
        assert_eq!(name("file:///w/a.md"), None);
    }

    #[test]
    fn test_cancel_ledger_take_removes() {
        let mut ledger = CancelLedger::default();
        ledger.record(RequestId::from(7));
        assert!(ledger.take(&RequestId::from(7)));
        assert!(!ledger.take(&RequestId::from(7)));
    }

    #[test]
    fn test_cancel_ledger_bounded() {
        let mut ledger = CancelLedger::default();
        for id in 0..(CancelLedger::CAPACITY as i32 + 10) {
            ledger.record(RequestId::from(id));
        }
        assert_eq!(ledger.ids.len(), CancelLedger::CAPACITY);
        // The oldest entries were evicted; the newest survive.
        assert!(!ledger.take(&RequestId::from(0)));
        assert!(ledger.take(&RequestId::from(CancelLedger::CAPACITY as i32 + 9)));
    }

    #[test]
    fn test_cancel_ledger_string_and_number_ids_distinct() {
        let mut ledger = CancelLedger::default();
        ledger.record(RequestId::from("42".to_string()));
        assert!(!ledger.take(&RequestId::from(42)));
        assert!(ledger.take(&RequestId::from("42".to_string())));
    }

    #[test]
    fn test_cancel_ledger_keeps_one_entry_per_request() {
        let mut ledger = CancelLedger::default();
        ledger.record(RequestId::from(7));
        ledger.record(RequestId::from(7));
        assert!(ledger.take(&RequestId::from(7)));
        assert!(!ledger.take(&RequestId::from(7)));
    }

    /// A client profile whose only interesting bit is refresh support.
    fn profile_with_refresh(refresh: bool) -> ClientProfile {
        let caps = if refresh {
            serde_json::json!({ "workspace": { "semanticTokens": { "refreshSupport": true } } })
        } else {
            serde_json::json!({})
        };
        let params: InitializeParams =
            serde_json::from_value(serde_json::json!({ "capabilities": caps })).unwrap();
        ClientProfile::from_initialize(&params, crate::source_map::PositionEncoding::Utf16)
    }

    #[test]
    fn test_semantic_tokens_refresh_needed_detects_token_knobs() {
        let base = crate::DmlsConfig::default();

        let mut enable_off = base.clone();
        enable_off.semantic_tokens.enable = false;
        assert!(semantic_tokens_refresh_needed(&base, &enable_off));

        let mut wiki_off = base.clone();
        wiki_off.wiki.enable = false;
        assert!(semantic_tokens_refresh_needed(&base, &wiki_off));

        // A non-token change is not token-affecting.
        let mut slow_validation = base.clone();
        slow_validation.schema.slow_validation_ms = 999;
        assert!(!semantic_tokens_refresh_needed(&base, &slow_validation));

        assert!(!semantic_tokens_refresh_needed(&base, &base));
    }

    #[test]
    fn test_should_request_refresh_gated_on_capability() {
        let before = crate::DmlsConfig::default();
        let mut after = before.clone();
        after.semantic_tokens.enable = false;

        // Capable client + token-affecting change → send refresh.
        let capable = profile_with_refresh(true);
        assert!(should_request_semantic_tokens_refresh(
            &capable, &before, &after
        ));

        // Incapable client: config still applies to later requests, but no
        // proactive refresh is sent.
        let incapable = profile_with_refresh(false);
        assert!(!should_request_semantic_tokens_refresh(
            &incapable, &before, &after
        ));

        // Capable client + no token-affecting change → nothing to refresh.
        assert!(!should_request_semantic_tokens_refresh(
            &capable, &before, &before
        ));
    }

    #[test]
    fn test_send_refresh_request_isolates_failure() {
        let (sender, receiver) = crossbeam_channel::unbounded::<Message>();
        // The client is gone: the send fails and is swallowed rather than
        // panicking or failing the notification.
        drop(receiver);
        send_refresh_request(
            &sender,
            RequestId::from("dmls/semantic-tokens-refresh/0".to_string()),
        );
    }

    #[test]
    fn test_refresh_ledger_issues_distinct_tracked_ids() {
        let mut ledger = RefreshLedger::default();
        let first = ledger.issue();
        let second = ledger.issue();
        // Two sends before any response must not collide on one id, or the
        // client's responses become ambiguous.
        assert_ne!(first, second);
        assert!(ledger.outstanding.contains(&first));
        assert!(ledger.outstanding.contains(&second));
        assert_eq!(ledger.outstanding.len(), 2);
    }

    #[test]
    fn test_refresh_ledger_consumes_error_response() {
        let mut ledger = RefreshLedger::default();
        let id = ledger.issue();
        let response = Response::new_err(
            id.clone(),
            ErrorCode::InternalError as i32,
            "client refused refresh".to_string(),
        );
        // A rejection is consumed (and logged) without failing the loop, and
        // the id is retired from tracking.
        assert!(ledger.consume(&response));
        assert!(!ledger.outstanding.contains(&id));
    }

    #[test]
    fn test_refresh_ledger_consumes_success_response() {
        let mut ledger = RefreshLedger::default();
        let id = ledger.issue();
        let response = Response::new_ok(id.clone(), serde_json::Value::Null);
        assert!(ledger.consume(&response));
        assert!(!ledger.outstanding.contains(&id));
    }

    #[test]
    fn test_refresh_ledger_ignores_unrelated_response() {
        let mut ledger = RefreshLedger::default();
        let tracked = ledger.issue();
        let response = Response::new_ok(RequestId::from(999), serde_json::Value::Null);
        // An unrelated id is not a refresh response: the caller keeps its own
        // handling and the outstanding set is undisturbed.
        assert!(!ledger.consume(&response));
        assert!(ledger.outstanding.contains(&tracked));
        assert_eq!(ledger.outstanding.len(), 1);
    }
}
