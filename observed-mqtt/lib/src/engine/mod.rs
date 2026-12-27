//! Collecting from brokers, without a user interface.
//!
//! [`Engine::start`] takes ownership of the archive and connects every
//! enabled profile. Collection then runs in the background until
//! [`Engine::shutdown`]. A broker that is offline, or that refuses a
//! subscription, affects its own profile only.
//!
//! ```no_run
//! # async fn run() -> Result<(), Box<dyn std::error::Error>> {
//! use std::time::{Duration, Instant};
//!
//! let config = observed_mqtt::Config::load("mqtt.toml".as_ref())?;
//! let engine = observed_mqtt::engine::Engine::start(config).await?;
//! let query = serde_json::from_str(r#"{"profile":"venice","filter":"zigbee2mqtt/#"}"#)?;
//! let batch = engine.handle().watch(&query).await?;
//! println!("{} messages", batch.data.items.len());
//! engine.shutdown(Instant::now() + Duration::from_secs(20)).await?;
//! # Ok(())
//! # }
//! ```

mod control;
mod ingest;
mod reload;
mod supervisor;
mod watch;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{Semaphore, mpsc, oneshot, watch as channel};
use tokio::task::JoinSet;
use tokio::time::Instant;
use tracing::warn;

use crate::broker::{LinkOptions, Target};
use crate::config::{Config, Storage};
use crate::error::{Error, ErrorCode};
use crate::model::{
    ConfigIdentity, Connection, ConnectionPage, ConnectionState, FilterStatus, Gap, Grant, Message,
    MessageDetail, Page, SilentTopic, Stats, Status, TopicPage, WatchBatch,
};
use crate::profile::ProfileId;
use crate::query::{Answer, Reader, page_connections};
use crate::store::{self, HEARTBEAT_INTERVAL, Store, unknown_profile};
use crate::time::Timestamp;
use crate::wire::{
    ConfigIdentityQuery, ConnectionsQuery, ExportQuery, GapsQuery, HistoryQuery, LatestQuery,
    MessageQuery, SearchQuery, SilentQuery, StatsQuery, StatusQuery, TopicsQuery, WatchQuery,
};

use control::{COMMANDS, CONTROLS, Command};
use ingest::{LaneKey, Op, Queue, Writer};
use reload::{Baseline, Origin};
use supervisor::Supervisor;

/// Trying out a broker, for `mqttd probe`.
pub use crate::broker::{TRIAL_LIMIT, probe};

/// Tells the time. Replace it to replay or test.
pub type Clock = Arc<dyn Fn() -> Timestamp + Send + Sync>;

/// How an engine behaves, apart from its configuration file.
#[derive(Clone)]
pub struct Options {
    pub clock: Clock,
    pub store: store::Options,
    pub tuning: Tuning,
    /// See [`ConfigIdentity::managed`].
    pub managed: bool,
}

impl Options {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        Self {
            clock: Arc::new(Timestamp::now),
            store: store::Options::new(storage),
            tuning: Tuning::default(),
            managed: false,
        }
    }
}

/// Timeouts and intervals. The defaults suit every deployment; tests shorten
/// them.
#[derive(Debug, Clone, Copy)]
pub struct Tuning {
    /// How long a broker has to accept a connection.
    pub connect_timeout: Duration,
    pub keep_alive: Duration,
    /// How long a broker has to answer a subscription request.
    pub subscribe_timeout: Duration,
    /// How long to wait before asking again for a refused filter.
    pub refused_retry: Duration,
    /// The first delay between connection attempts, and the longest.
    pub backoff: Duration,
    pub backoff_max: Duration,
    /// How long a connection must work before the delay starts over.
    pub healthy_reset: Duration,
    /// How many acknowledgements may wait for the network, per connection.
    pub ack_queue: u16,
    pub heartbeat: Duration,
    pub prune: Duration,
    /// The first delay between attempts to write to a failed archive, and the
    /// longest. The longest must stay well below 30 seconds, or the outage
    /// itself looks like a suspended host.
    pub storage_retry: Duration,
    pub storage_retry_max: Duration,
    /// How often to check whether an overloaded queue has room again.
    pub relief: Duration,
    /// How long a change to a broker waits for its record in the archive.
    pub audit_timeout: Duration,
    /// How long a broker has to acknowledge a publish. After that its outcome
    /// is unknown.
    pub publish_timeout: Duration,
    /// How long the sessions that a new configuration ends may take to store
    /// what they accepted and to close. After that the engine fails.
    pub retire_timeout: Duration,
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(10),
            keep_alive: Duration::from_secs(30),
            subscribe_timeout: Duration::from_secs(10),
            refused_retry: Duration::from_secs(60),
            backoff: Duration::from_secs(1),
            backoff_max: Duration::from_secs(60),
            healthy_reset: Duration::from_secs(30),
            ack_queue: 1024,
            heartbeat: HEARTBEAT_INTERVAL,
            prune: Duration::from_secs(60),
            storage_retry: Duration::from_secs(1),
            storage_retry_max: Duration::from_secs(10),
            relief: Duration::from_millis(250),
            audit_timeout: control::AUDIT_TIMEOUT,
            publish_timeout: control::PUBLISH_TIMEOUT,
            retire_timeout: Duration::from_secs(15),
        }
    }
}

impl Tuning {
    fn link(&self) -> LinkOptions {
        LinkOptions {
            connect_timeout: self.connect_timeout,
            keep_alive: self.keep_alive,
            ack_queue: self.ack_queue,
        }
    }
}

/// How a shutdown went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShutdownReport {
    /// Everything accepted was stored and a clean stop was recorded. Otherwise
    /// the next start treats this run like a crash.
    pub clean: bool,
    /// Messages that were accepted but may not have been stored.
    pub unsaved: u64,
}

/// What the writer has done since the engine started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Activity {
    /// Messages stored.
    pub stored: u64,
    /// Messages dropped because they were over a size limit.
    pub oversize: u64,
    /// How long the latest batch took to commit.
    pub commit_time: Duration,
}

#[derive(Default)]
struct ActivityCounters {
    stored: AtomicU64,
    oversize: AtomicU64,
    commit_micros: AtomicU64,
}

/// Everything the tasks and the handles share.
struct Shared {
    /// Every configured profile, in the order of the configuration.
    registry: Mutex<Vec<Arc<ProfileState>>>,
    origin: Origin,
    managed: bool,
    /// Held while a configuration is being applied.
    baseline: tokio::sync::Mutex<Baseline>,
    /// `None` once the engine is gone.
    sessions: Mutex<Option<JoinSet<()>>>,
    /// A part of the engine ended that must not.
    broken: channel::Sender<bool>,
    queue: Queue,
    clock: Clock,
    tuning: Tuning,
    watches: Arc<Semaphore>,
    /// Counts the times the host was found to have been suspended.
    resumed: channel::Sender<u64>,
    /// Why the archive cannot be written, while it cannot.
    fault: Mutex<Option<Error>>,
    /// The newest committed message ID of all profiles.
    newest: AtomicI64,
    /// In microseconds; negative before the first commit of this run.
    last_commit: AtomicI64,
    activity: ActivityCounters,
    /// A place for each change under way.
    controls: Arc<Semaphore>,
    /// Lets a handle reach the writer. Taken away when the engine stops: the
    /// writer finishes when nobody can send to it any more.
    ops: Mutex<Option<mpsc::UnboundedSender<Op>>>,
    started: Instant,
    ended: channel::Sender<bool>,
}

/// How far the end of a session is, which a new configuration brings about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Active,
    /// Nothing is collected any more, and what was accepted is being finished.
    Retiring,
    /// Everything is finished, so the connection can be closed.
    Retired,
}

/// One configured profile, with its session if it is enabled. Other settings
/// make another one; it never changes sessions.
struct ProfileState {
    target: Target,
    /// `None` for a disabled profile.
    lane: Option<LaneKey>,
    phase: channel::Sender<Phase>,
    status: Mutex<Connection>,
    /// The newest committed message ID.
    feed: channel::Sender<i64>,
    watches: Arc<Semaphore>,
    /// Closed when the session has ended or there is none.
    commands: mpsc::Sender<Command>,
    /// How many publishes wait for their outcome.
    publishing: channel::Sender<usize>,
}

impl ProfileState {
    /// Also returns the commands for the supervisor of an enabled profile.
    fn new(target: Target, queue: &Queue) -> (Arc<Self>, Option<mpsc::Receiver<Command>>) {
        let profile = &target.profile;
        let filters = profile.subscriptions.iter().map(|wanted| FilterStatus {
            filter: wanted.filter.clone(),
            requested_qos: wanted.qos,
            grant: Grant::Pending,
        });
        let enabled = profile.enabled;
        let status = Connection {
            profile: profile.id.clone(),
            transport: profile.url.scheme(),
            protocol: profile.protocol,
            state: if enabled { ConnectionState::Starting } else { ConnectionState::Disabled },
            filters: filters.collect(),
            reconnects: 0,
            generation: None,
            last_error: None,
        };
        let (commands, inbox) = mpsc::channel(COMMANDS);
        let state = Self {
            lane: enabled.then(|| queue.open_lane(profile.id.clone())),
            target,
            phase: channel::Sender::new(Phase::Active),
            status: Mutex::new(status),
            feed: channel::Sender::new(0),
            watches: Arc::new(Semaphore::new(watch::PROFILE_WATCHES)),
            commands,
            publishing: channel::Sender::new(0),
        };
        (Arc::new(state), enabled.then_some(inbox))
    }

    fn id(&self) -> &ProfileId {
        &self.target.profile.id
    }

    fn is_enabled(&self) -> bool {
        self.lane.is_some()
    }

    /// Count a publish until the result is dropped.
    fn begin_publish(&self) -> UnderWay<'_> {
        self.publishing.send_modify(|count| *count += 1);
        UnderWay(&self.publishing)
    }

    fn connection(&self) -> Connection {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn update(&self, change: impl FnOnce(&mut Connection)) {
        change(&mut self.status.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

struct UnderWay<'a>(&'a channel::Sender<usize>);

impl Drop for UnderWay<'_> {
    fn drop(&mut self) {
        self.0.send_modify(|count| *count -= 1);
    }
}

/// Reports that the engine is broken unless it is disarmed. This covers a panic
/// and an early return alike.
struct Alarm(Option<Arc<Shared>>);

impl Alarm {
    fn arm(shared: &Arc<Shared>) -> Self {
        Self(Some(Arc::clone(shared)))
    }

    fn disarm(mut self) {
        self.0 = None;
    }
}

impl Drop for Alarm {
    fn drop(&mut self) {
        if let Some(shared) = &self.0 {
            shared.broken.send_replace(true);
        }
    }
}

impl Shared {
    fn profiles(&self) -> Vec<Arc<ProfileState>> {
        self.registry.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn profile(&self, id: &ProfileId) -> Result<Arc<ProfileState>, Error> {
        let found = self.profiles().into_iter().find(|profile| profile.id() == id);
        found.ok_or_else(|| unknown_profile(id))
    }

    /// Replace the configured profiles. The new ones have no session yet.
    fn publish_registry(&self, profiles: Vec<Arc<ProfileState>>) {
        let mut registry = self.registry.lock().unwrap_or_else(PoisonError::into_inner);
        for profile in &profiles {
            if !registry.iter().any(|known| Arc::ptr_eq(known, profile)) {
                // A watch must not take older messages for new ones.
                profile.feed.send_replace(self.newest.load(Ordering::Relaxed));
            }
        }
        *registry = profiles;
    }

    fn start_session(
        self: &Arc<Self>,
        state: Arc<ProfileState>,
        inbox: mpsc::Receiver<Command>,
        ops: mpsc::UnboundedSender<Op>,
    ) {
        let Some(lane) = state.lane else { return };
        let alarm = Alarm::arm(self);
        let supervisor = Supervisor { shared: Arc::clone(self), state, lane, ops };
        if let Some(sessions) = &mut *self.sessions.lock().unwrap_or_else(PoisonError::into_inner) {
            while sessions.try_join_next().is_some() {}
            sessions.spawn(async move {
                supervisor.run(inbox).await;
                alarm.disarm();
            });
        }
    }

    /// End every session at once.
    fn abort_sessions(&self) {
        // Dropping the set aborts its tasks.
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner).take();
    }

    /// Announce committed messages: the newest ID of each profile.
    fn committed(&self, newest: &BTreeMap<&ProfileId, i64>) {
        self.last_commit.store((self.clock)().as_micros(), Ordering::Relaxed);
        self.newest.fetch_max(newest.values().copied().max().unwrap_or(0), Ordering::Relaxed);
        for profile in self.profiles() {
            if let Some(id) = newest.get(profile.id()) {
                profile.feed.send_replace(*id);
            }
        }
    }

    fn set_fault(&self, fault: Option<Error>) {
        *self.fault.lock().unwrap_or_else(PoisonError::into_inner) = fault;
    }

    fn fault(&self) -> Option<Error> {
        self.fault.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn has_fault(&self) -> bool {
        self.fault().is_some()
    }

    fn ops(&self) -> Option<mpsc::UnboundedSender<Op>> {
        self.ops.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn end(&self) {
        self.ended.send_replace(true);
        self.ops.lock().unwrap_or_else(PoisonError::into_inner).take();
    }

    fn has_ended(&self) -> bool {
        *self.ended.borrow()
    }

    /// Wait for the engine to stop.
    async fn stopped(&self) {
        let mut ended = self.ended.subscribe();
        // An error means that the engine is gone, which is also a stop.
        let _ = ended.wait_for(|ended| *ended).await;
    }
}

fn unavailable() -> Error {
    Error::new(ErrorCode::DaemonUnavailable, "collection has stopped")
}

/// A running collector. It owns the archive; only one may run per data
/// directory.
///
/// Dropping it without [`shutdown`](Self::shutdown) stops at once, which the
/// next start treats like a crash.
pub struct Engine {
    shared: Running,
    reader: Reader,
    writer: JoinSet<Result<(), Error>>,
    stop: oneshot::Sender<Timestamp>,
}

impl Engine {
    /// Start collecting as `config` says.
    ///
    /// ## Errors
    ///
    /// `mqtt.config.invalid` for an unusable credential or certificate file,
    /// and whatever [`Store::open`] refuses. An unreachable broker is not an
    /// error; [`Handle::connections`] reports it.
    pub async fn start(config: Config) -> Result<Self, Error> {
        let options = Options::new(config.storage);
        Self::start_with(config, options).await
    }

    /// Like [`start`](Self::start), with `options` in place of the defaults.
    /// The retention rules are those in `options.store`.
    pub async fn start_with(config: Config, options: Options) -> Result<Self, Error> {
        let (origin, baseline) = Origin::of(&config)?;
        let targets = reload::prepare(&config)?;
        let Options { clock, store: store_options, tuning, managed } = options;
        let batch = store_options.storage;
        let store = Store::open(&config.data_dir, store_options, &config.profiles, clock()).await?;
        let reader = store.reader();
        let newest = reader.newest_seq().await?;

        let (ops, reports) = mpsc::unbounded_channel();
        let shared = Arc::new(Shared {
            registry: Mutex::default(),
            origin,
            managed,
            baseline: tokio::sync::Mutex::new(baseline),
            sessions: Mutex::new(Some(JoinSet::new())),
            broken: channel::Sender::new(false),
            queue: Queue::new(config.limits, batch, Arc::clone(&clock)),
            clock,
            tuning,
            watches: Arc::new(Semaphore::new(watch::WATCHES)),
            resumed: channel::Sender::new(0),
            fault: Mutex::new(None),
            newest: AtomicI64::new(newest),
            last_commit: AtomicI64::new(-1),
            activity: ActivityCounters::default(),
            controls: Arc::new(Semaphore::new(CONTROLS)),
            ops: Mutex::new(Some(ops.clone())),
            started: Instant::now(),
            ended: channel::Sender::new(false),
        });
        let (stop, stopped) = oneshot::channel();
        let mut writer = JoinSet::new();
        writer.spawn(Writer::new(store, Arc::clone(&shared), reports).run(stopped));
        let profiles: Vec<_> =
            targets.into_iter().map(|target| ProfileState::new(target, &shared.queue)).collect();
        shared.publish_registry(profiles.iter().map(|(state, _)| Arc::clone(state)).collect());
        for (state, inbox) in profiles {
            if let Some(inbox) = inbox {
                shared.start_session(state, inbox, ops.clone());
            }
        }
        Ok(Self { shared: Running(shared), reader, writer, stop })
    }

    /// A way to query the engine. Clones are cheap and may outlive it, but then
    /// answer only `mqtt.daemon.unavailable`.
    #[must_use]
    pub fn handle(&self) -> Handle {
        Handle { shared: Arc::clone(&self.shared.0), reader: self.reader.clone() }
    }

    /// Wait until part of the engine ends by itself. Only a defect can cause
    /// that, or a new configuration that could not be recorded once its old
    /// sessions had begun to end. Collection is then incomplete and does not
    /// recover, so shut down and start again. Safe to cancel.
    pub async fn failed(&mut self) {
        let mut broken = self.shared.0.broken.subscribe();
        tokio::select! {
            Some(_) = self.writer.join_next() => {}
            () = async { let _ = broken.wait_for(|broken| *broken).await; } => {}
        }
    }

    /// Stop collecting: store what was accepted, send its acknowledgements,
    /// disconnect, and record a clean stop.
    ///
    /// Handles and watches end at once. At `deadline` the rest is abandoned and
    /// the report says so.
    ///
    /// ## Errors
    ///
    /// When everything was stored but the clean stop could not be recorded.
    pub async fn shutdown(mut self, deadline: std::time::Instant) -> Result<ShutdownReport, Error> {
        let shared = Arc::clone(&self.shared.0);
        let at = shared.queue.drain();
        shared.end();
        // The writer cannot have finished: it waits for this.
        let _ = self.stop.send(at);
        // It ends after every session and every change under way, because each
        // of them can still have something to report.
        match tokio::time::timeout_at(deadline.into(), self.writer.join_next()).await {
            Ok(Some(Ok(result))) => result.map(|()| ShutdownReport { clean: true, unsaved: 0 }),
            // Out of time, or the writer panicked.
            _ => {
                shared.abort_sessions();
                self.writer.shutdown().await;
                // A handle's unfinished read can hold this up, but not for long.
                let _ = tokio::time::timeout(Duration::from_secs(1), self.reader.close()).await;
                let unsaved = shared.queue.status().messages;
                warn!(unsaved, "collection did not stop in time");
                Ok(ShutdownReport { clean: false, unsaved })
            }
        }
    }
}

/// The engine's own hold on the shared state. Losing it, in whatever way, ends
/// every handle and watch.
struct Running(Arc<Shared>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.end();
        self.0.abort_sessions();
    }
}

/// Reads from a running [`Engine`], and changes its brokers and connections.
#[derive(Clone)]
pub struct Handle {
    shared: Arc<Shared>,
    reader: Reader,
}

/// Defines the operations that only read the archive.
macro_rules! archive_reads {
    ($($(#[$doc:meta])* $name:ident($query:ty) -> $output:ty;)+) => {$(
        $(#[$doc])*
        pub async fn $name(&self, query: &$query) -> Result<Answer<$output>, Error> {
            self.running()?;
            self.reader.$name(query, (self.shared.clock)()).await.map_err(|error| self.explain(error))
        }
    )+};
}

impl Handle {
    archive_reads! {
        /// Topics below a prefix, with their latest activity.
        topics(TopicsQuery) -> TopicPage;
        /// The latest message of each matching topic.
        latest(LatestQuery) -> Page<Message>;
        /// Messages that contain a text.
        search(SearchQuery) -> Page<Message>;
        /// The messages of one topic, newest first.
        history(HistoryQuery) -> Page<Message>;
        /// Counts over a window.
        stats(StatsQuery) -> Stats;
        /// Topics that have gone quiet.
        silent(SilentQuery) -> Page<SilentTopic>;
        /// Interruptions of collection.
        gaps(GapsQuery) -> Page<Gap>;
        /// One page of an export.
        export(ExportQuery) -> Page<Message>;
    }

    /// One message by ID.
    pub async fn message(&self, query: &MessageQuery) -> Result<Answer<MessageDetail>, Error> {
        self.running()?;
        self.reader.message(query).await.map_err(|error| self.explain(error))
    }

    /// The collector's own condition, and the receipt of a change if the query
    /// names one.
    pub async fn status(&self, query: &StatusQuery) -> Result<Answer<Status>, Error> {
        self.running()?;
        let receipt = match query.request_id {
            Some(id) => self.reader.receipt(id).await.map_err(|error| self.explain(error))?,
            None => None,
        };
        let mut storage = self.reader.storage().await.map_err(|error| self.explain(error))?;
        storage.writable &= !self.shared.has_fault();
        let enabled = self.shared.profiles().into_iter().filter(|profile| profile.is_enabled());
        let states: Vec<_> = enabled.map(|profile| profile.connection().state).collect();
        let ready = states.iter().filter(|state| **state == ConnectionState::Ready).count();
        let data = Status {
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_seconds: self.shared.started.elapsed().as_secs(),
            ready: ready > 0 && ready == states.len() && storage.writable,
            idle: states.is_empty(),
            profiles_ready: ready as u64,
            storage,
            queue: self.shared.queue.status(),
            active_gaps: self.reader.open_gaps().await.map_err(|error| self.explain(error))?,
            last_commit: Some(self.shared.last_commit.load(Ordering::Relaxed))
                .filter(|micros| *micros >= 0)
                .and_then(Timestamp::from_micros),
            receipt,
        };
        Ok(Answer { data, warnings: Vec::new() })
    }

    /// Which configuration the engine was started with, for
    /// [`reload`](Self::reload).
    pub async fn config_identity(
        &self,
        _query: &ConfigIdentityQuery,
    ) -> Result<Answer<ConfigIdentity>, Error> {
        self.running()?;
        let data = ConfigIdentity {
            binding: self.shared.origin.binding.clone(),
            managed: self.shared.managed,
        };
        Ok(Answer { data, warnings: Vec::new() })
    }

    /// The state of every configured profile, in the order of the
    /// configuration.
    pub async fn connections(
        &self,
        query: &ConnectionsQuery,
    ) -> Result<Answer<ConnectionPage>, Error> {
        self.running()?;
        let connections = self.shared.profiles().iter().map(|profile| profile.connection()).collect();
        page_connections(connections, query, (self.shared.clock)())
    }

    /// Wait for matching messages to be stored. Subscribes to nothing: an
    /// accepted subscription must already cover the filter. Drop the future to
    /// cancel.
    ///
    /// ## Errors
    ///
    /// `mqtt.watch.uncovered` without such a subscription, and
    /// `mqtt.limit.exceeded` when too many watches are running.
    pub async fn watch(&self, query: &WatchQuery) -> Result<Answer<WatchBatch>, Error> {
        self.running()?;
        let profile = self.shared.profile(&query.profile)?;
        watch::watch(&self.shared, &profile, &self.reader, query)
            .await
            .map_err(|error| self.explain(error))
    }

    /// Totals for a log or a monitor. Reads no archive.
    #[must_use]
    pub fn activity(&self) -> Activity {
        let counters = &self.shared.activity;
        Activity {
            stored: counters.stored.load(Ordering::Relaxed),
            oversize: counters.oversize.load(Ordering::Relaxed),
            commit_time: Duration::from_micros(counters.commit_micros.load(Ordering::Relaxed)),
        }
    }

    fn running(&self) -> Result<(), Error> {
        if self.shared.has_ended() { Err(unavailable()) } else { Ok(()) }
    }

    /// A read that fails because the archive was closed under it says so.
    fn explain(&self, error: Error) -> Error {
        if self.shared.has_ended() { unavailable() } else { error }
    }
}
