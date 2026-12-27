//! Reading the archive.
//!
//! A [`Reader`] answers the contract's observation requests. Each call is one
//! short read transaction, so it sees a single committed state and never
//! blocks the writer. Nothing is kept between calls: a cursor carries the
//! whole position, including the snapshot the first page was taken from.
//!
//! A page ends at the requested limit, at [`MAX_CANDIDATES`] examined rows, at
//! [`MAX_RESULT_BYTES`] encoded, or when the time budget runs out, whichever
//! comes first. A page that ends early has a cursor even when it is empty.
//!
//! Every method takes `now`, which resolves relative times. Later pages use the
//! first page's instant instead, so a window never moves.

mod connections;
mod coverage;
mod cursor;
mod history;
mod search;
mod silent;
mod stats;
mod tail;
mod topics;

pub(crate) use connections::page_connections;
pub(crate) use tail::{Advance, Tail};

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use futures_util::TryStreamExt as _;
use futures_util::stream::BoxStream;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sqlx::sqlite::{SqliteArguments, SqliteRow};
use sqlx::{Row as _, Sqlite, SqlitePool, Transaction};

use crate::error::{Error, ErrorCode, ErrorDetail, Violation, WarningCode};
use crate::model::{
    ConnectionGeneration, Coverage, Cursor, Message, MessageProperties, PayloadView, Seq,
    StorageStatus,
};
use crate::profile::{ProfileId, Qos};
use crate::store::{DATABASE_FILE, Options, corrupt, failure, unknown_profile};
use crate::time::{TimeBound, TimeWindow, Timestamp};
use crate::topic::{TopicFilter, TopicName};
use crate::wire::{MAX_RESULT_BYTES, Operation, PageLimit};

/// The most rows or topics one page examines.
pub const MAX_CANDIDATES: usize = 2_000;

/// The newest ID of a table. Unlike `max(id)`, it survives pruning of the
/// newest rows.
const NEWEST_SEQ: &str = "SELECT seq FROM sqlite_sequence WHERE name = ?";

const DEFAULT_LIMIT: usize = 50;

/// Room kept in every page for the envelope and a cursor without a topic.
const ENVELOPE_BYTES: usize = 2 * 1024;

/// SQLite instructions between checks of the time budget.
const PROGRESS_OPS: i32 = 1_000;

pub use crate::wire::Answer;

/// A cloneable, read-only view of an archive.
#[derive(Clone)]
pub struct Reader {
    pub(crate) pool: SqlitePool,
    data_dir: PathBuf,
    options: Options,
    /// When the archive stopped recording interruptions, in microseconds.
    /// `i64::MAX` while it can.
    blind_since: Arc<AtomicI64>,
}

impl Reader {
    pub(crate) fn new(pool: SqlitePool, data_dir: PathBuf, options: Options) -> Self {
        Self { pool, data_dir, options, blind_since: Arc::new(AtomicI64::new(i64::MAX)) }
    }

    /// Vouch for nothing after `at`, because interruptions from then on may be
    /// missing from the archive. `None` once they are recorded again.
    pub(crate) fn set_blind(&self, at: Option<Timestamp>) {
        self.blind_since.store(at.map_or(i64::MAX, Timestamp::as_micros), Ordering::SeqCst);
    }

    pub(crate) async fn close(&self) {
        self.pool.close().await;
    }

    /// Payload and disk usage. `writable` compares free space with the floor;
    /// it does not try a write.
    pub async fn storage(&self) -> Result<StorageStatus, Error> {
        let payload_bytes: i64 =
            sqlx::query_scalar("SELECT coalesce(sum(payload_bytes), 0) FROM profiles")
                .fetch_one(&self.pool)
                .await
                .map_err(failure)?;
        let file_bytes = ["", "-wal", "-shm"]
            .iter()
            .filter_map(|suffix| {
                let path = self.data_dir.join(format!("{DATABASE_FILE}{suffix}"));
                Some(std::fs::metadata(path).ok()?.len())
            })
            .sum();
        let free_bytes = (self.options.free_space)(&self.data_dir)
            .map_err(|_| Error::new(ErrorCode::StorageFailed, "free disk space cannot be read"))?;
        Ok(StorageStatus {
            writable: free_bytes >= self.options.storage.min_free_bytes,
            payload_bytes: count(payload_bytes)?,
            payload_budget_bytes: self.options.storage.max_payload_bytes,
            file_bytes,
            free_bytes,
        })
    }

    /// The newest message ID ever assigned, in any profile.
    pub(crate) async fn newest_seq(&self) -> Result<i64, Error> {
        let newest: Option<i64> = sqlx::query_scalar(NEWEST_SEQ)
            .bind("messages")
            .fetch_optional(&self.pool)
            .await
            .map_err(failure)?;
        Ok(newest.unwrap_or(0))
    }

    /// How many gaps are open now, apart from profiles that are not collected.
    pub(crate) async fn open_gaps(&self) -> Result<u64, Error> {
        let open: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM gaps WHERE end_us IS NULL AND reason <> 'disabled'",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(failure)?;
        count(open)
    }

    /// Start a call: one snapshot of one profile, with the clock running.
    async fn session(&self, profile: &ProfileId) -> Result<Session, Error> {
        let started = Instant::now();
        // Read on both sides of the snapshot: one from before the gap was
        // recorded must not be judged by the flag that recovery has cleared.
        let blind_before = self.blind_since.load(Ordering::SeqCst);
        let mut db = self.pool.begin().await.map_err(failure)?;
        let budget = self.options.query_budget;
        interrupt_at(&mut db, started + budget).await?;
        let row = sqlx::query(
            "SELECT prune_epoch, max(coalesce(max_pruned_us, max_expired_us),
                                     coalesce(max_expired_us, max_pruned_us)) AS lost_us, max_pruned_us
             FROM profiles WHERE id = ?",
        )
        .bind(profile.as_str())
        .fetch_optional(&mut *db)
        .await
        .map_err(failure)?
        .ok_or_else(|| unknown_profile(profile))?;
        Ok(Session {
            epoch: row.try_get("prune_epoch").map_err(failure)?,
            lost_us: row.try_get("lost_us").map_err(failure)?,
            pruned_us: row.try_get("max_pruned_us").map_err(failure)?,
            blind_since: blind_before.min(self.blind_since.load(Ordering::SeqCst)),
            profile: profile.clone(),
            started,
            budget,
            db,
        })
    }
}

/// Stop whatever this connection runs once `deadline` has passed.
async fn interrupt_at(db: &mut Transaction<'static, Sqlite>, deadline: Instant) -> Result<(), Error> {
    db.lock_handle()
        .await
        .map_err(failure)?
        .set_progress_handler(PROGRESS_OPS, move || Instant::now() < deadline);
    Ok(())
}

/// One call's read transaction.
struct Session {
    db: Transaction<'static, Sqlite>,
    profile: ProfileId,
    epoch: i64,
    /// The latest receive time or interval end that retention has removed.
    lost_us: Option<i64>,
    /// The latest receive time that retention has removed.
    pruned_us: Option<i64>,
    /// See [`Reader::set_blind`].
    blind_since: i64,
    started: Instant,
    budget: Duration,
}

/// The state a paged query was first asked about. Later pages repeat it.
#[derive(Debug, Clone, Copy)]
struct Snapshot {
    observed: Timestamp,
    window: Option<TimeWindow>,
    /// The newest ID that existed; later rows are ignored.
    high_water: i64,
    epoch: i64,
}

impl Snapshot {
    /// The window of an operation that always has one.
    fn window(&self) -> Result<TimeWindow, Error> {
        self.window.ok_or_else(cursor::invalid)
    }
}

/// Which pruning makes an unfinished query impossible to continue faithfully.
#[derive(Clone, Copy)]
enum Pruning {
    /// Any: the result summarizes whole topics.
    Any,
    /// Only pruning that reached into the window.
    InWindow,
    /// None: the result holds no messages.
    Irrelevant,
}

/// The table whose IDs bound a snapshot.
#[derive(Clone, Copy)]
enum Ids {
    Messages,
    Gaps,
}

/// The parts of a request that paging handles the same way everywhere.
struct Paged<'a> {
    operation: Operation,
    /// Identifies the request apart from its cursor and limit.
    binding: String,
    cursor: Option<&'a Cursor>,
    /// `since` and `until` as given, or `None` for a query without a window.
    window: Option<(TimeBound, Option<TimeBound>)>,
    pruning: Pruning,
    ids: Ids,
}

impl Session {
    /// The snapshot to answer from, and where to continue. The position is
    /// `None` on a first page.
    async fn resume<K: DeserializeOwned>(
        &mut self,
        paged: &Paged<'_>,
        now: Timestamp,
    ) -> Result<(Snapshot, Option<K>), Error> {
        let table = match paged.ids {
            Ids::Messages => "messages",
            Ids::Gaps => "gaps",
        };
        let newest: Option<i64> = sqlx::query_scalar(NEWEST_SEQ)
            .bind(table)
            .fetch_optional(&mut *self.db)
            .await
            .map_err(failure)?;
        let newest = newest.unwrap_or(0);

        let Some(cursor) = paged.cursor else {
            let window = paged.window.map(|(since, until)| {
                TimeWindow::resolve(since, until, now).map_err(|violation| {
                    let field = match violation {
                        Violation::TimeOrder if until.is_some() => "args.until",
                        _ => "args.since",
                    };
                    Error::request(Some(field), violation)
                })
            });
            let window = window.transpose()?;
            let snapshot = Snapshot { observed: now, window, high_water: newest, epoch: self.epoch };
            return Ok((snapshot, None));
        };

        let (snapshot, key) = cursor::decode::<K>(cursor, paged.operation, &paged.binding)?;
        if snapshot.window.is_some() != paged.window.is_some()
            || snapshot.high_water > newest
            || snapshot.epoch > self.epoch
        {
            return Err(cursor::invalid());
        }
        let expired = snapshot.epoch != self.epoch
            && match (paged.pruning, snapshot.window) {
                (Pruning::Irrelevant, _) => false,
                (Pruning::InWindow, Some(window)) => {
                    self.pruned_us.is_some_and(|pruned| pruned >= window.since.as_micros())
                }
                _ => true,
            };
        if expired {
            let message = "retention removed records this query needs; start it again";
            return Err(Error::new(ErrorCode::CursorExpired, message)
                .with_detail(ErrorDetail::Profile { profile: self.profile.clone() }));
        }
        Ok((snapshot, Some(key)))
    }

    /// Give the scan three quarters of the budget and keep the rest for the
    /// queries that qualify its result.
    async fn begin_scan(&mut self) -> Result<Instant, Error> {
        let deadline = self.started + self.budget * 3 / 4;
        interrupt_at(&mut self.db, deadline).await?;
        Ok(deadline)
    }

    async fn end_scan(&mut self) -> Result<(), Error> {
        // At least a moment, so that a scan that used up its share can still
        // return what it found.
        let deadline = (self.started + self.budget).max(Instant::now() + Duration::from_millis(250));
        interrupt_at(&mut self.db, deadline).await
    }

    /// Whether retention may have removed something from a window that starts
    /// at `since`.
    fn is_pruned(&self, since: Timestamp) -> bool {
        self.lost_us.is_some_and(|lost| lost >= since.as_micros())
    }
}

/// Combine subscription coverage with what retention removed.
fn qualify(coverage: Coverage, pruned: bool) -> (Coverage, Vec<WarningCode>) {
    let mut warnings = Vec::new();
    if coverage != Coverage::Complete {
        warnings.push(WarningCode::CoverageGap);
    }
    if pruned {
        warnings.push(WarningCode::HistoryPruned);
    }
    let coverage = if pruned && coverage == Coverage::Complete { Coverage::Partial } else { coverage };
    (coverage, warnings)
}

/// What the scan loop should do next.
enum Step {
    Row(SqliteRow),
    /// Candidates remain, but this page is over.
    Pause,
    End,
}

/// The page being filled and the limits on it.
struct PageBuilder<T> {
    items: Vec<T>,
    limit: usize,
    bytes: usize,
    scanned: usize,
    deadline: Instant,
    profile: ProfileId,
}

impl<T: Serialize> PageBuilder<T> {
    fn new(profile: &ProfileId, limit: Option<PageLimit>, deadline: Instant) -> Self {
        Self {
            items: Vec::new(),
            limit: limit.map_or(DEFAULT_LIMIT, |limit| limit.get() as usize),
            bytes: ENVELOPE_BYTES,
            scanned: 0,
            deadline,
            profile: profile.clone(),
        }
    }

    fn is_full(&self) -> bool {
        self.items.len() >= self.limit || self.scanned >= MAX_CANDIDATES || self.is_late()
    }

    /// Out of time, with something to show for it. A page always examines at
    /// least one row that it managed to read, so a slow query still advances.
    fn is_late(&self) -> bool {
        self.scanned > 0 && Instant::now() >= self.deadline
    }

    /// The next candidate, which the caller must count in `scanned` once it is
    /// dealt with.
    async fn next(
        &self,
        rows: &mut BoxStream<'_, Result<SqliteRow, sqlx::Error>>,
    ) -> Result<Step, Error> {
        match rows.try_next().await.map_err(failure) {
            Ok(None) => Ok(Step::End),
            Ok(Some(_)) if self.is_full() => Ok(Step::Pause),
            Ok(Some(row)) => Ok(Step::Row(row)),
            Err(error) if error.code() == ErrorCode::QueryTimeout && self.scanned > 0 => Ok(Step::Pause),
            Err(error) => Err(error),
        }
    }

    /// Add an item if the reply still fits, with `reserve` more bytes for
    /// whatever else it brings, such as a topic in the cursor.
    ///
    /// ## Errors
    ///
    /// `mqtt.limit.exceeded` when the item cannot fit even alone.
    fn offer(&mut self, item: T, reserve: usize, id: Option<Seq>) -> Result<bool, Error> {
        let encoded = serde_json::to_vec(&item).map_err(|_| corrupt())?.len() + 1;
        if self.bytes + encoded + reserve > MAX_RESULT_BYTES {
            if self.items.is_empty() {
                let error = Error::new(ErrorCode::LimitExceeded, "one record is too large for a page");
                let profile = self.profile.clone();
                return Err(match id {
                    Some(id) => error.with_detail(ErrorDetail::Message { profile, id }),
                    None => error.with_detail(ErrorDetail::Profile { profile }),
                });
            }
            return Ok(false);
        }
        self.bytes += encoded;
        self.items.push(item);
        Ok(true)
    }
}

type Query<'q> = sqlx::query::Query<'q, Sqlite, SqliteArguments<'q>>;

/// A range of topics in byte order, for narrowing an index scan.
struct TopicRange {
    /// Inclusive. No topic contains a NUL, so `topic + "\0"` is the first
    /// string after `topic`.
    low: String,
    /// Exclusive; `None` has no end.
    high: Option<String>,
}

impl TopicRange {
    fn starting_with(prefix: &str) -> Self {
        Self { low: prefix.to_string(), high: after_prefix(prefix) }
    }

    fn of(filter: &TopicFilter) -> Self {
        let prefix = filter.literal_prefix();
        if prefix == filter.as_str() {
            Self { low: prefix.to_string(), high: Some(format!("{prefix}\0")) }
        } else {
            Self::starting_with(prefix)
        }
    }

    fn after(mut self, topic: Option<&TopicName>) -> Self {
        if let Some(topic) = topic {
            self.low = self.low.max(format!("{topic}\0"));
        }
        self
    }

    fn bind<'q>(&'q self, query: Query<'q>) -> Query<'q> {
        let query = query.bind(self.low.as_str());
        match &self.high {
            Some(high) => query.bind(high.as_str()),
            // SQLite sorts every blob after every text.
            None => query.bind(&[] as &[u8]),
        }
    }
}

/// The first string after every string that starts with `prefix`. UTF-8 sorts
/// by code point, so this is the prefix with its last character incremented.
fn after_prefix(prefix: &str) -> Option<String> {
    let mut rest = prefix.to_string();
    while let Some(last) = rest.pop() {
        let next = match last {
            '\u{D7FF}' => Some('\u{E000}'),
            last => char::from_u32(last as u32 + 1),
        };
        if let Some(next) = next {
            rest.push(next);
            return Some(rest);
        }
    }
    None
}

fn count(value: i64) -> Result<u64, Error> {
    u64::try_from(value).map_err(|_| corrupt())
}

fn seq(value: i64) -> Result<Seq, Error> {
    Seq::new(value).ok_or_else(corrupt)
}

fn timestamp(micros: i64) -> Result<Timestamp, Error> {
    Timestamp::from_micros(micros).ok_or_else(corrupt)
}

fn topic(row: &SqliteRow) -> Result<TopicName, Error> {
    let topic: String = row.try_get("topic").map_err(failure)?;
    TopicName::new(topic).map_err(|_| corrupt())
}

fn integer(row: &SqliteRow, column: &str) -> Result<i64, Error> {
    row.try_get(column).map_err(failure)
}

fn optional_time(row: &SqliteRow, column: &str) -> Result<Option<Timestamp>, Error> {
    let micros: Option<i64> = row.try_get(column).map_err(failure)?;
    micros.map(timestamp).transpose()
}

/// The columns [`message`] reads, from a `messages m`. `4096` is
/// [`PREVIEW_BYTES`](crate::model::PREVIEW_BYTES).
macro_rules! message_columns {
    () => {
        "m.seq, m.topic, m.received_us, m.qos, m.retained, m.dup, m.generation, m.props_json, m.utf8,
         length(m.payload) AS bytes, substr(m.payload, 1, 4096) AS preview"
    };
}
use message_columns;

fn message(row: &SqliteRow) -> Result<Message, Error> {
    let preview: Vec<u8> = row.try_get("preview").map_err(failure)?;
    let properties: String = row.try_get("props_json").map_err(failure)?;
    let properties: MessageProperties = serde_json::from_str(&properties).map_err(|_| corrupt())?;
    Ok(Message {
        seq: seq(integer(row, "seq")?)?,
        topic: topic(row)?,
        received_at: timestamp(integer(row, "received_us")?)?,
        qos: Qos::try_from(integer(row, "qos")?).map_err(|_| corrupt())?,
        retained: integer(row, "retained")? != 0,
        dup: integer(row, "dup")? != 0,
        generation: ConnectionGeneration::new(integer(row, "generation")?),
        payload: PayloadView::from_start(&preview, count(integer(row, "bytes")?)?, integer(row, "utf8")? != 0),
        properties: (properties != MessageProperties::default()).then_some(properties),
    })
}

/// "The last hour", the default window of most operations.
fn last_hour() -> Result<TimeBound, Error> {
    "1h".parse().map_err(|violation| Error::request(Some("args.since"), violation))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_columns_read_the_documented_preview_size() {
        assert!(message_columns!().contains(&format!("1, {})", crate::model::PREVIEW_BYTES)));
    }

    /// Every query must seek through an index and never sort, or its cost would
    /// grow with the archive instead of with the page.
    #[tokio::test]
    async fn queries_seek_and_never_sort() {
        let mut db = <sqlx::SqliteConnection as sqlx::Connection>::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./migrations").run(&mut db).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO profiles (id, origin) VALUES ('p', 'o'), ('q', 'o');
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000)
             INSERT INTO messages (profile_id, generation, topic, received_us, qos, retained, dup, utf8, payload)
             SELECT iif(i % 2, 'p', 'q'), 1, 't/' || (i % 50), i, 0, i % 3 = 0, 0, 1, x'41' FROM n;
             INSERT INTO topics SELECT profile_id, topic, max(seq), max(seq), max(received_us), count(*)
             FROM messages GROUP BY profile_id, topic;
             ANALYZE;",
        )
        .execute(&mut db)
        .await
        .unwrap();
        for (sql, expected) in [
            (history::HISTORY, &["m USING INDEX messages_history (profile_id=? AND topic=? AND seq>? AND seq<?)"][..]),
            (history::TOPIC_BOUNDS, &["messages_arrivals (profile_id=? AND topic=? AND received_us>? AND received_us<?)"]),
            (history::PROFILE_BOUNDS, &["messages_expiry (profile_id=? AND received_us>? AND received_us<?)"]),
            (search::TIMELINE, &["m USING INDEX messages_timeline (profile_id=? AND seq>? AND seq<?)"]),
            (tail::TAIL, &["m USING INDEX messages_timeline (profile_id=? AND seq>? AND seq<?)"]),
            (topics::LATEST, &["t USING INDEX sqlite_autoindex_topics_1 (profile_id=? AND topic>? AND topic<?)", "m USING INTEGER PRIMARY KEY (rowid=?)"]),
            (topics::TOPICS, &["t USING INDEX sqlite_autoindex_topics_1 (profile_id=? AND topic>? AND topic<?)", "m USING INTEGER PRIMARY KEY (rowid=?)"]),
            (silent::ARRIVALS, &["messages_arrivals (profile_id=? AND topic=? AND received_us<?)"]),
            (stats::NEXT_TOPIC, &["(profile_id=? AND topic>? AND topic<?)"]),
            (stats::TOPIC_ARRIVALS, &["messages_arrivals (profile_id=? AND topic=? AND received_us>? AND received_us<?)"]),
            (coverage::GAPS, &["gaps_range (profile_id=? AND start_us<?)"]),
        ] {
            let rows = sqlx::query(&format!("EXPLAIN QUERY PLAN {sql}")).fetch_all(&mut db).await.unwrap();
            let plan: Vec<String> = rows.iter().map(|row| row.get("detail")).collect();
            let plan = plan.join("\n");
            for search in expected {
                assert!(plan.contains(search), "missing {search:?} in:\n{plan}\nfor {sql}");
            }
            assert!(!plan.contains("TEMP B-TREE"), "sorts:\n{plan}");
            assert!(!plan.lines().any(|line| line.starts_with("SCAN") && !line.contains("subquery")), "{plan}");
        }
    }

    #[test]
    fn a_topic_range_holds_exactly_its_prefix() {
        for (prefix, high) in [
            ("home", Some("homf")),
            ("home/", Some("home0")),
            ("a\u{D7FF}", Some("a\u{E000}")),
            ("a\u{10FFFF}", Some("b")),
            ("\u{10FFFF}", None),
            ("", None),
        ] {
            assert_eq!(after_prefix(prefix).as_deref(), high, "{prefix:?}");
        }
        let exact = TopicRange::of(&"home/a".parse().unwrap());
        assert_eq!((exact.low.as_str(), exact.high.as_deref()), ("home/a", Some("home/a\0")));
    }
}
