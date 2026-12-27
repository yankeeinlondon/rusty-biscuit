//! Collecting from brokers, without a user interface.
//!
//! [`Engine::start`] takes ownership of the archive and connects every
//! configured profile. Collection then runs in the background until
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
mod supervisor;
mod watch;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::{Semaphore, mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::Instant;
use tracing::warn;

use crate::broker::{LinkOptions, Target};
use crate::config::{Config, Storage};
use crate::control::authorize::Authority;
use crate::error::{Error, ErrorCode};
use crate::model::{
    CapabilitySet, Connection, ConnectionPage, ConnectionState, FilterStatus, Gap, Grant, Message,
    MessageDetail, Page, SilentTopic, Stats, Status, TopicPage, WatchBatch,
};
use crate::profile::ProfileId;
use crate::query::{Answer, Reader, page_connections};
use crate::secret::ControlToken;
use crate::store::{self, HEARTBEAT_INTERVAL, Store, unknown_profile};
use crate::time::Timestamp;
use crate::wire::{
    ConnectionsQuery, ExportQuery, GapsQuery, HistoryQuery, LatestQuery, MessageQuery, SearchQuery,
    SilentQuery, StatsQuery, StatusQuery, TopicsQuery, WatchQuery,
};

use control::{COMMANDS, CONTROLS, Command};
use ingest::{Op, Queue, Writer};
use supervisor::Supervisor;

/// Tells the time. Replace it to replay or test.
pub type Clock = Arc<dyn Fn() -> Timestamp + Send + Sync>;

/// How an engine behaves, apart from its configuration file.
#[derive(Clone)]
pub struct Options {
    pub clock: Clock,
    pub store: store::Options,
    pub tuning: Tuning,
}

impl Options {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        Self {
            clock: Arc::new(Timestamp::now),
            store: store::Options::new(storage),
            tuning: Tuning::default(),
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
    /// How long a change has to be carried out, such as a publish to be
    /// acknowledged. After that its outcome is unknown.
    pub publish_timeout: Duration,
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
    profiles: Vec<ProfileState>,
    queue: Queue,
    clock: Clock,
    tuning: Tuning,
    watches: Arc<Semaphore>,
    /// Counts the times the host was found to have been suspended.
    resumed: tokio::sync::watch::Sender<u64>,
    /// Why the archive cannot be written, while it cannot.
    fault: Mutex<Option<Error>>,
    /// In microseconds; negative before the first commit of this run.
    last_commit: AtomicI64,
    activity: ActivityCounters,
    authority: Authority,
    /// A place for each change under way.
    controls: Arc<Semaphore>,
    /// Lets a handle reach the writer. Taken away when the engine stops: the
    /// writer finishes when nobody can send to it any more.
    ops: Mutex<Option<mpsc::UnboundedSender<Op>>>,
    started: Instant,
    ended: tokio::sync::watch::Sender<bool>,
}

struct ProfileState {
    target: Target,
    status: Mutex<Connection>,
    /// The newest committed message ID.
    feed: tokio::sync::watch::Sender<i64>,
    watches: Arc<Semaphore>,
    commands: mpsc::Sender<Command>,
}

impl ProfileState {
    fn new(target: Target, newest: i64, commands: mpsc::Sender<Command>) -> Self {
        let profile = &target.profile;
        let filters = profile.subscriptions.iter().map(|wanted| FilterStatus {
            filter: wanted.filter.clone(),
            requested_qos: wanted.qos,
            grant: Grant::Pending,
        });
        let status = Connection {
            profile: profile.id.clone(),
            transport: profile.url.scheme(),
            protocol: profile.protocol,
            state: ConnectionState::Starting,
            filters: filters.collect(),
            reconnects: 0,
            generation: None,
            last_error: None,
        };
        Self {
            target,
            status: Mutex::new(status),
            feed: tokio::sync::watch::Sender::new(newest),
            watches: Arc::new(Semaphore::new(watch::PROFILE_WATCHES)),
            commands,
        }
    }

    fn connection(&self) -> Connection {
        self.status.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn update(&self, change: impl FnOnce(&mut Connection)) {
        change(&mut self.status.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

impl Shared {
    fn profile_id(&self, lane: usize) -> &ProfileId {
        &self.profiles[lane].target.profile.id
    }

    fn profile(&self, id: &ProfileId) -> Result<&ProfileState, Error> {
        let found = self.profiles.iter().find(|profile| profile.target.profile.id == *id);
        found.ok_or_else(|| unknown_profile(id))
    }

    /// Announce committed messages: the newest ID of each profile.
    fn committed(&self, newest: &BTreeMap<&ProfileId, i64>) {
        self.last_commit.store((self.clock)().as_micros(), Ordering::Relaxed);
        for profile in &self.profiles {
            if let Some(id) = newest.get(&profile.target.profile.id) {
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
    supervisors: JoinSet<()>,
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
        config.check_files()?;
        let targets: Vec<Target> =
            config.profiles.iter().cloned().map(Target::prepare).collect::<Result<_, _>>()?;
        let authority = Authority::load(&config)?;
        let Options { clock, store: store_options, tuning } = options;
        let batch = store_options.storage;
        let store = Store::open(&config.data_dir, store_options, &config.profiles, clock()).await?;
        let reader = store.reader();
        let newest = reader.newest_seq().await?;

        let (ops, reports) = mpsc::unbounded_channel();
        let (commands, inboxes): (Vec<_>, Vec<_>) =
            targets.iter().map(|_| mpsc::channel(COMMANDS)).unzip();
        let shared = Arc::new(Shared {
            queue: Queue::new(targets.len(), config.limits, batch, Arc::clone(&clock)),
            profiles: targets
                .into_iter()
                .zip(commands)
                .map(|(target, commands)| ProfileState::new(target, newest, commands))
                .collect(),
            clock,
            tuning,
            watches: Arc::new(Semaphore::new(watch::WATCHES)),
            resumed: tokio::sync::watch::Sender::new(0),
            fault: Mutex::new(None),
            last_commit: AtomicI64::new(-1),
            activity: ActivityCounters::default(),
            authority,
            controls: Arc::new(Semaphore::new(CONTROLS)),
            ops: Mutex::new(Some(ops.clone())),
            started: Instant::now(),
            ended: tokio::sync::watch::Sender::new(false),
        });
        let (stop, stopped) = oneshot::channel();
        let mut writer = JoinSet::new();
        writer.spawn(Writer::new(store, Arc::clone(&shared), reports).run(stopped));
        let mut supervisors = JoinSet::new();
        for (lane, inbox) in inboxes.into_iter().enumerate() {
            let supervisor = Supervisor { shared: Arc::clone(&shared), lane, ops: ops.clone() };
            supervisors.spawn(supervisor.run(inbox));
        }
        Ok(Self { shared: Running(shared), reader, supervisors, writer, stop })
    }

    /// A way to query the engine. Clones are cheap and may outlive it, but then
    /// answer only `mqtt.daemon.unavailable`.
    #[must_use]
    pub fn handle(&self) -> Handle {
        Handle { shared: Arc::clone(&self.shared.0), reader: self.reader.clone() }
    }

    /// Wait until part of the engine ends by itself, which only a defect in it
    /// can cause. Collection is then incomplete and does not recover, so shut
    /// down and start again. Safe to cancel.
    pub async fn failed(&mut self) {
        tokio::select! {
            Some(_) = self.writer.join_next() => {}
            Some(_) = self.supervisors.join_next() => {}
            else => {}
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
        let finish = async {
            while self.supervisors.join_next().await.is_some() {}
            self.writer.join_next().await
        };
        match tokio::time::timeout_at(deadline.into(), finish).await {
            Ok(Some(Ok(result))) => result.map(|()| ShutdownReport { clean: true, unsaved: 0 }),
            // Out of time, or the writer panicked.
            _ => {
                self.supervisors.shutdown().await;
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
    }
}

/// Reads from a running [`Engine`], and changes what its policy allows.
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

    /// The collector's own condition. `ready` needs every profile connected
    /// with all of its subscriptions, and an archive that can be written.
    pub async fn status(&self, query: &StatusQuery) -> Result<Answer<Status>, Error> {
        self.status_as(query, None).await
    }

    /// Like [`status`](Self::status), for whoever holds `token`: with what they
    /// may do, and the receipt of a request of theirs.
    ///
    /// ## Errors
    ///
    /// `mqtt.control.denied` for a token that is not valid, and for a receipt
    /// without one. A receipt that belongs to someone else, or that no grant
    /// covers any more, is absent, exactly like one that never was.
    pub async fn status_as(
        &self,
        query: &StatusQuery,
        token: Option<&ControlToken>,
    ) -> Result<Answer<Status>, Error> {
        self.running()?;
        let authority = &self.shared.authority;
        let principal = authority.authenticate(token);
        if principal.is_none() && (token.is_some() || query.request_id.is_some()) {
            return Err(Error::new(ErrorCode::ControlDenied, "this needs a valid control token"));
        }
        let receipt = match (principal, query.request_id) {
            (Some(principal), Some(id)) => {
                let record = self.reader.control_record(id).await.map_err(|error| self.explain(error))?;
                record
                    .filter(|record| {
                        record.principal == principal.as_str()
                            && authority.permits(principal, &record.mutation)
                    })
                    .map(|record| record.receipt)
            }
            _ => None,
        };
        let mut storage = self.reader.storage().await.map_err(|error| self.explain(error))?;
        storage.writable &= !self.shared.has_fault();
        let profiles = &self.shared.profiles;
        let connected =
            profiles.iter().all(|profile| profile.connection().state == ConnectionState::Ready);
        let data = Status {
            version: env!("CARGO_PKG_VERSION").to_string(),
            uptime_seconds: self.shared.started.elapsed().as_secs(),
            ready: connected && storage.writable,
            storage,
            queue: self.shared.queue.status(),
            active_gaps: self.reader.open_gaps().await.map_err(|error| self.explain(error))?,
            last_commit: Some(self.shared.last_commit.load(Ordering::Relaxed))
                .filter(|micros| *micros >= 0)
                .and_then(Timestamp::from_micros),
            capabilities: principal
                .map_or_else(CapabilitySet::read_only, |principal| authority.capabilities(principal)),
            receipt,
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
        let connections = self.shared.profiles.iter().map(ProfileState::connection).collect();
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
        watch::watch(&self.shared, profile, &self.reader, query)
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
