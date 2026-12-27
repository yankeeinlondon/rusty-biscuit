//! An engine with a temporary archive and short timeouts.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use observed_mqtt::config::Config;
use observed_mqtt::engine::{Engine, Handle, Options, ShutdownReport};
use observed_mqtt::model::{
    ConfigBinding, Connection, ConnectionState, Gap, GapReason, Grant, Message, ReloadResult, Status, WatchBatch,
};
use observed_mqtt::query::Answer;
use observed_mqtt::store::DATABASE_FILE;
use observed_mqtt::time::Timestamp;
use observed_mqtt::wire::RequestOrigin;
use observed_mqtt::{Error, ErrorCode};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{Connection as _, Executor as _};
use tempfile::TempDir;
use uuid::Uuid;

use crate::broker::{Broker, LIMIT, within};
use crate::private_temp::private_temp;

/// A request, written the way a client sends it.
pub fn request<T: DeserializeOwned>(arguments: Value) -> T {
    serde_json::from_value(arguments).unwrap()
}

/// One `[[profiles]]` table.
pub fn profile(id: &str, url: &str, protocol: &str, filters: &[(&str, u8)]) -> String {
    let filters: Vec<String> =
        filters.iter().map(|(filter, qos)| format!("{{ filter = '{filter}', qos = {qos} }}")).collect();
    format!(
        "[[profiles]]\nid = '{id}'\nurl = '{url}'\nprotocol = '{protocol}'\nclient_id = 'rb-{id}'\n\
         subscriptions = [{}]\n",
        filters.join(", ")
    )
}

/// The profile `venice`, subscribed to everything at QoS 1.
pub fn venice(broker: &Broker) -> String {
    profile("venice", &broker.url(), "3.1.1", &[("#", 1)])
}

pub struct Rig {
    pub dir: Arc<TempDir>,
    /// What the free-space probe reports.
    pub free: Arc<AtomicU64>,
    /// Microseconds the clock is ahead of real time.
    pub ahead: Arc<AtomicI64>,
    pub options: Options,
    /// Top-level tables of the configuration, such as `[limits]`.
    pub settings: String,
}

impl Rig {
    pub fn new() -> Self {
        let (free, ahead) = (Arc::new(AtomicU64::new(u64::MAX)), Arc::new(AtomicI64::new(0)));
        let mut options = Options::new(Default::default());
        let probe = free.clone();
        options.store.free_space = Arc::new(move |_| Ok(probe.load(Ordering::Relaxed)));
        // Paused writers must wait, and a loaded host must not cut reads short.
        options.store.busy_timeout = Duration::from_secs(30);
        options.store.query_budget = Duration::from_secs(30);
        let offset = ahead.clone();
        options.clock = Arc::new(move || {
            let now = Timestamp::now().as_micros() + offset.load(Ordering::Relaxed);
            Timestamp::from_micros(now).unwrap()
        });
        options.tuning.backoff = Duration::from_millis(10);
        options.tuning.backoff_max = Duration::from_millis(40);
        options.tuning.storage_retry = Duration::from_millis(10);
        options.tuning.storage_retry_max = Duration::from_millis(40);
        options.tuning.relief = Duration::from_millis(10);
        let dir = Arc::new(private_temp());
        Self { dir, free, ahead, options, settings: String::new() }
    }

    pub fn config(&self, profiles: &[String]) -> Config {
        let path = self.dir.path().join("mqtt.toml");
        let text = format!(
            "version = 1\ndata_dir = 'data'\nruntime_dir = 'run'\n{}\n{}",
            self.settings,
            profiles.join("\n")
        );
        std::fs::write(&path, text).unwrap();
        Config::load(&path).unwrap()
    }

    pub async fn start(&self, profiles: &[String]) -> Running {
        let config = self.config(profiles);
        let mut options = self.options.clone();
        options.store.storage = config.storage;
        let started = Instant::now();
        let engine = loop {
            match Engine::start_with(config.clone(), options.clone()).await {
                Ok(engine) => break engine,
                // An engine that was just dropped lets go of the archive a
                // moment later.
                Err(error) if error.code() == ErrorCode::StorageBusy && started.elapsed() < LIMIT => {
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
                Err(error) => panic!("{error:?}"),
            }
        };
        let database = self.dir.path().join("data").join(DATABASE_FILE);
        Running { handle: engine.handle(), engine, database, _dir: self.dir.clone() }
    }
}

pub struct Running {
    pub engine: Engine,
    pub handle: Handle,
    database: PathBuf,
    /// Kept so that a test may drop its rig.
    _dir: Arc<TempDir>,
}

impl Running {
    pub async fn connection(&self, profile: &str) -> Connection {
        let page = self.handle.connections(&request(json!({}))).await.unwrap().data;
        page.items.into_iter().find(|connection| connection.profile.as_str() == profile).unwrap()
    }

    /// Wait until the profile's connection looks as expected.
    pub async fn until(&self, profile: &str, expected: impl Fn(&Connection) -> bool) -> Connection {
        let started = Instant::now();
        loop {
            let connection = self.connection(profile).await;
            if expected(&connection) {
                return connection;
            }
            assert!(started.elapsed() < LIMIT, "still {connection:#?}");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    pub async fn ready(&self, profile: &str) -> Connection {
        self.until(profile, |connection| connection.state == ConnectionState::Ready).await
    }

    /// What a reload of this engine has to name.
    pub async fn binding(&self) -> ConfigBinding {
        self.handle.config_identity(&request(json!({}))).await.unwrap().data.binding
    }

    pub async fn reload(&self, id: Uuid) -> Result<ReloadResult, Error> {
        let binding = self.binding().await;
        let reload = self.handle.reload(id, RequestOrigin::Library, &binding);
        within("a reload", reload).await.map(|answer| answer.data)
    }

    pub async fn status(&self) -> Status {
        self.handle.status(&request(json!({}))).await.unwrap().data
    }

    pub async fn until_status(&self, expected: impl Fn(&Status) -> bool) -> Status {
        let started = Instant::now();
        loop {
            let status = self.status().await;
            if expected(&status) {
                return status;
            }
            assert!(started.elapsed() < LIMIT, "still {status:#?}");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    pub async fn watch(&self, arguments: Value) -> Result<Answer<WatchBatch>, Error> {
        within("a watch", self.handle.watch(&request(arguments))).await
    }

    /// The first `count` messages ever stored, once there are that many.
    pub async fn stored(&self, profile: &str, count: usize) -> Vec<Message> {
        self.stored_below(profile, "#", count).await
    }

    pub async fn stored_below(&self, profile: &str, filter: &str, count: usize) -> Vec<Message> {
        self.until(profile, |connection| {
            connection.filters.iter().any(|filter| matches!(filter.grant, Grant::Granted { .. }))
        })
        .await;
        let arguments = json!({
            "profile": profile, "filter": filter, "count": count, "after_seq": "0", "timeout": "30s",
        });
        self.watch(arguments).await.unwrap().data.items
    }

    /// Recorded losses and interruptions for one reason, oldest first.
    pub async fn gaps(&self, profile: &str, reason: GapReason) -> Vec<Gap> {
        let query = json!({ "profile": profile, "limit": 200 });
        let page = self.handle.gaps(&request(query)).await.unwrap().data;
        page.items.into_iter().rev().filter(|gap| gap.reason == reason).collect()
    }

    /// Wait for closed gaps with this reason, at least `count` of them.
    pub async fn until_gaps(&self, profile: &str, reason: GapReason, count: usize) -> Vec<Gap> {
        let started = Instant::now();
        loop {
            let gaps = self.gaps(profile, reason).await;
            if gaps.iter().filter(|gap| gap.end.is_some()).count() >= count {
                return gaps;
            }
            assert!(started.elapsed() < LIMIT, "still {gaps:#?}");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    /// A second connection to the database, outside the engine.
    pub async fn raw(&self) -> SqliteConnection {
        let options = SqliteConnectOptions::new().filename(&self.database).busy_timeout(LIMIT);
        SqliteConnection::connect_with(&options).await.unwrap()
    }

    /// Hold the write lock, so that the engine can commit nothing.
    pub async fn pause_writer(&self) -> Pause {
        let mut db = self.raw().await;
        db.execute("BEGIN IMMEDIATE").await.unwrap();
        Pause(db)
    }

    pub async fn stop(self) -> ShutdownReport {
        within("shutdown", self.engine.shutdown(Instant::now() + LIMIT)).await.unwrap()
    }
}

/// While this lives, the engine's writer waits.
pub struct Pause(SqliteConnection);

impl Pause {
    pub async fn release(mut self) {
        self.0.execute("ROLLBACK").await.unwrap();
        self.0.close().await.unwrap();
    }
}

pub fn payloads(messages: &[Message]) -> Vec<&str> {
    messages.iter().map(|message| message.payload.payload.as_str()).collect()
}
