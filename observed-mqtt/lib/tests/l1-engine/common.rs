//! A temporary archive, with times given in seconds after a fixed instant.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use observed_mqtt::config::Storage;
use observed_mqtt::error::StorageProblem;
use observed_mqtt::model::{ConnectionGeneration, Cursor, Seq};
use observed_mqtt::profile::{Profile, ProfileId, Protocol, Qos, Subscription};
use observed_mqtt::query::Reader;
use observed_mqtt::store::{DATABASE_FILE, Delivery, Options, Store, StoredProperties};
use observed_mqtt::time::{TimeBound, Timestamp};
use observed_mqtt::topic::TopicFilter;
use observed_mqtt::{Error, ErrorDetail};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{Connection as _, Row as _};
use tempfile::TempDir;

/// 2026-12-24T02:00:00Z.
const EPOCH_US: i64 = 1_798_077_600_000_000;

pub fn at(seconds: i64) -> Timestamp {
    Timestamp::from_micros(EPOCH_US + seconds * 1_000_000).unwrap()
}

/// A fixed request bound at `seconds`.
pub fn bound(seconds: i64) -> Option<TimeBound> {
    Some(TimeBound::At(at(seconds)))
}

pub fn id(profile: &str) -> ProfileId {
    profile.parse().unwrap()
}

pub fn filter(filter: &str) -> TopicFilter {
    filter.parse().unwrap()
}

pub fn profile(name: &str, filters: &[&str]) -> Profile {
    Profile {
        id: id(name),
        enabled: true,
        url: format!("mqtts://{name}.example.com:8883").parse().unwrap(),
        protocol: Protocol::V5,
        client_id: format!("rb-{name}").parse().unwrap(),
        login: None,
        allow_plaintext: false,
        tls: Default::default(),
        subscriptions: filters
            .iter()
            .map(|text| Subscription { filter: filter(text), qos: Qos::AtLeastOnce })
            .collect(),
    }
}

/// `venice` and `london`, each subscribed to everything.
pub fn two_profiles() -> Vec<Profile> {
    vec![profile("venice", &["#"]), profile("london", &["#"])]
}

pub fn message(profile: &str, topic: &str, seconds: i64, payload: &[u8]) -> Delivery {
    Delivery {
        profile: id(profile),
        generation: ConnectionGeneration::new(1).unwrap(),
        topic: topic.parse().unwrap(),
        received_at: at(seconds),
        qos: Qos::AtLeastOnce,
        retained: false,
        dup: false,
        payload: payload.to_vec(),
        properties: StoredProperties::default(),
    }
}

pub fn retained(delivery: Delivery) -> Delivery {
    Delivery { retained: true, ..delivery }
}

pub struct Archive {
    pub dir: TempDir,
    pub options: Options,
    /// What the free-space probe reports.
    pub free: Arc<AtomicU64>,
}

impl Archive {
    pub fn new() -> Self {
        Self::with(Storage::default())
    }

    pub fn with(storage: Storage) -> Self {
        let free = Arc::new(AtomicU64::new(u64::MAX));
        let probe = free.clone();
        let mut options = Options::new(storage);
        options.free_space = Arc::new(move |_| Ok(probe.load(Ordering::Relaxed)));
        // Only the busy test waits for this, and nothing else holds a lock.
        options.busy_timeout = Duration::from_millis(100);
        // A loaded host must not cut a page short.
        options.query_budget = Duration::from_secs(60);
        Self { dir: tempfile::tempdir().unwrap(), options, free }
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    pub async fn open(&self, profiles: &[Profile], seconds: i64) -> Store {
        self.try_open(profiles, seconds).await.unwrap()
    }

    pub async fn try_open(&self, profiles: &[Profile], seconds: i64) -> Result<Store, Error> {
        Store::open(&self.data(), self.options.clone(), profiles, at(seconds)).await
    }

    /// Open with every profile connected and every filter granted.
    pub async fn collecting(&self, profiles: &[Profile], seconds: i64) -> Store {
        let mut store = self.open(profiles, seconds).await;
        for profile in profiles {
            connect(&mut store, profile, seconds).await;
        }
        store
    }

    /// Store many messages without properties in an archive that has none yet,
    /// and return their IDs. The result is what [`Store::append`] leaves, but it
    /// takes a few statements instead of two per message, each of which waits
    /// for another thread. That adds up to seconds on Windows.
    pub async fn fill(&self, batch: &[Delivery]) -> Vec<i64> {
        let rows: Vec<serde_json::Value> = batch
            .iter()
            .map(|delivery| {
                assert_eq!(delivery.properties, StoredProperties::default());
                let payload: String = delivery.payload.iter().map(|byte| format!("{byte:02x}")).collect();
                serde_json::json!([
                    delivery.profile, delivery.generation.get(), delivery.topic, delivery.received_at.as_micros(),
                    i64::from(delivery.qos), i64::from(delivery.retained), i64::from(delivery.dup),
                    i64::from(std::str::from_utf8(&delivery.payload).is_ok()), payload,
                ])
            })
            .collect();
        let mut db = self.raw().await;
        let mut tx = db.begin().await.unwrap();
        let stored: i64 = sqlx::query_scalar("SELECT count(*) FROM messages").fetch_one(&mut *tx).await.unwrap();
        assert_eq!(stored, 0, "only an empty archive can be filled");
        sqlx::query(
            "INSERT INTO messages (profile_id, generation, topic, received_us, qos, retained, dup, utf8, payload)
             SELECT value ->> 0, value ->> 1, value ->> 2, value ->> 3, value ->> 4, value ->> 5, value ->> 6,
                 value ->> 7, unhex(value ->> 8)
             FROM json_each(?) ORDER BY key",
        )
        .bind(serde_json::to_string(&rows).unwrap())
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO topics (profile_id, topic, latest_seq, last_live_seq, last_live_us, n)
             SELECT m.profile_id, m.topic, m.latest, m.live, l.received_us, m.n FROM (
                 SELECT profile_id, topic, max(seq) AS latest, max(iif(retained, NULL, seq)) AS live, count(*) AS n
                 FROM messages GROUP BY profile_id, topic
             ) m LEFT JOIN messages l ON l.seq = m.live",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query(
            "UPDATE profiles SET payload_bytes =
                 coalesce((SELECT sum(length(payload)) FROM messages WHERE profile_id = id), 0)",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        let ids = sqlx::query_scalar("SELECT seq FROM messages ORDER BY seq").fetch_all(&mut *tx).await.unwrap();
        tx.commit().await.unwrap();
        assert_consistent(&mut db).await;
        ids
    }

    /// A second connection that can break the rules the store keeps.
    pub async fn raw(&self) -> SqliteConnection {
        let options = SqliteConnectOptions::new().filename(self.data().join(DATABASE_FILE));
        SqliteConnection::connect_with(&options).await.unwrap()
    }
}

pub async fn connect(store: &mut Store, profile: &Profile, seconds: i64) -> ConnectionGeneration {
    let filters: Vec<TopicFilter> = profile.subscriptions.iter().map(|s| s.filter.clone()).collect();
    let generation = store.connected(&profile.id, &filters, at(seconds)).await.unwrap();
    for subscription in &profile.subscriptions {
        let qos = subscription.qos;
        store.subscribed(&profile.id, &subscription.filter, qos, Some(qos), at(seconds)).await.unwrap();
    }
    generation
}

/// Everything stored, as text, for comparing two states.
pub async fn contents(db: &mut SqliteConnection) -> String {
    let mut all = String::new();
    for (table, order) in [
        ("messages", "seq"),
        ("topics", "profile_id, topic"),
        ("profiles", "id"),
        ("gaps", "id"),
        ("filter_coverage", "id"),
        ("runs", "id"),
        ("sqlite_sequence", "name"),
    ] {
        let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info(?)")
            .bind(table)
            .fetch_all(&mut *db)
            .await
            .unwrap();
        let columns: Vec<String> = columns.iter().map(|column| format!("quote({column})")).collect();
        let sql = format!("SELECT {} AS row FROM {table} ORDER BY {order}", columns.join(" || ',' || "));
        for row in sqlx::query(&sql).fetch_all(&mut *db).await.unwrap() {
            all += &format!("{table}: {}\n", row.get::<String, _>("row"));
        }
    }
    all
}

/// Every summary must equal what the messages themselves say.
pub async fn assert_consistent(db: &mut SqliteConnection) {
    let integrity: String = sqlx::query_scalar("PRAGMA integrity_check").fetch_one(&mut *db).await.unwrap();
    assert_eq!(integrity, "ok");
    assert!(sqlx::query("PRAGMA foreign_key_check").fetch_all(&mut *db).await.unwrap().is_empty());
    let topics = "SELECT profile_id, topic, latest_seq, last_live_seq, last_live_us, n FROM topics";
    let recomputed = "SELECT profile_id, topic, max(seq),
             max(iif(retained, NULL, seq)),
             (SELECT received_us FROM messages l WHERE l.profile_id = m.profile_id AND l.topic = m.topic
                 AND retained = 0 ORDER BY seq DESC LIMIT 1),
             count(*)
         FROM messages m GROUP BY profile_id, topic";
    let bytes = "SELECT id, payload_bytes FROM profiles";
    let summed = "SELECT id, coalesce((SELECT sum(length(payload)) FROM messages WHERE profile_id = id), 0) FROM profiles";
    for (kept, actual) in [(topics, recomputed), (bytes, summed)] {
        for (left, right) in [(kept, actual), (actual, kept)] {
            let sql = format!("SELECT count(*) FROM ({left} EXCEPT {right})");
            let extra: i64 = sqlx::query_scalar(&sql).fetch_one(&mut *db).await.unwrap();
            assert_eq!(extra, 0, "{left}\nEXCEPT\n{right}");
        }
    }
}

pub fn problem(error: &Error) -> Option<StorageProblem> {
    match error.detail() {
        Some(ErrorDetail::Storage { problem, .. }) => Some(*problem),
        _ => None,
    }
}

pub fn numbers(ids: impl IntoIterator<Item = Seq>) -> Vec<i64> {
    ids.into_iter().map(Seq::get).collect()
}

/// Follow a paged query to its end and return every page's data. The closure
/// makes one call with the cursor it is given.
pub async fn pages<T>(
    reader: &Reader,
    mut call: impl AsyncFnMut(&Reader, Option<Cursor>) -> (T, Option<Cursor>),
) -> Vec<T> {
    let (first, mut cursor) = call(reader, None).await;
    let mut pages = vec![first];
    while let Some(next) = cursor {
        assert!(pages.len() < 10_000, "a cursor that never ends");
        let (page, following) = call(reader, Some(next)).await;
        pages.push(page);
        cursor = following;
    }
    pages
}
