//! Totals over a filter and a window.

use serde::{Deserialize, Serialize};
use sqlx::Row as _;

use super::coverage::Observed;
use super::cursor::TopicKey;
use super::{
    Answer, Ids, PageBuilder, Paged, Pruning, Reader, Session, Snapshot, Step, TopicRange, count,
    cursor, failure, integer, last_hour, qualify, timestamp, topic,
};
use crate::error::{Error, ErrorCode};
use crate::model::Stats;
use crate::time::{TimeWindow, Timestamp};
use crate::topic::TopicName;
use crate::wire::{Operation, StatsQuery};

pub(super) const NEXT_TOPIC: &str =
    "SELECT topic FROM topics WHERE profile_id = ?1 AND topic >= ?2 AND topic < ?3 ORDER BY topic LIMIT 1";

pub(super) const TOPIC_ARRIVALS: &str =
    "SELECT received_us, seq, retained, dup, length(payload) AS bytes
     FROM messages INDEXED BY messages_arrivals
     WHERE profile_id = ?1 AND topic = ?2 AND received_us < ?3 AND (received_us, seq) > (?4, ?5)
     ORDER BY received_us, seq";

/// Totals so far. They travel in the cursor, so each page's totals include
/// those of the pages before it.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Totals {
    messages: u64,
    bytes: u64,
    retained: u64,
    dup: u64,
    first: Option<i64>,
    last: Option<i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StatsKey {
    topic: Option<TopicKey>,
    /// The last arrival counted in `topic`; `None` when `topic` is finished.
    arrival: Option<(i64, i64)>,
    totals: Totals,
}

/// How a topic's scan ended.
enum Progress {
    Finished,
    PausedAfter((i64, i64)),
}

impl Reader {
    /// Totals of the messages a filter matches in the window. Counting is
    /// bounded per call: while `next_cursor` is present the totals are partial,
    /// and the last page has the full ones.
    pub async fn stats(&self, query: &StatsQuery, now: Timestamp) -> Result<Answer<Stats>, Error> {
        let mut session = self.session(&query.profile).await?;
        let paged = Paged {
            operation: Operation::Stats,
            binding: cursor::binding(&StatsQuery { cursor: None, ..query.clone() })?,
            cursor: query.cursor.as_ref(),
            window: Some((query.since.map_or_else(last_hour, Ok)?, query.until)),
            pruning: Pruning::InWindow,
            ids: Ids::Messages,
        };
        let (snapshot, key) = session.resume::<StatsKey>(&paged, now).await?;
        let window = snapshot.window()?;
        let (mut current, mut arrival, mut totals) = match key {
            Some(key) => (key.topic.map(|key| key.topic()).transpose()?, key.arrival, key.totals),
            None => (None, None, Totals::default()),
        };

        let deadline = session.begin_scan().await?;
        // Only its counters are used; the result is not a list.
        let mut page = PageBuilder::<()>::new(&query.profile, None, deadline);
        let mut more = false;
        loop {
            if arrival.is_none() {
                if page.is_full() {
                    more = true;
                    break;
                }
                let range = TopicRange::of(&query.filter).after(current.as_ref());
                match next_topic(&mut session, &range).await {
                    Ok(Some(next)) => {
                        page.scanned += 1;
                        let wanted = query.filter.matches(&next);
                        current = Some(next);
                        if !wanted {
                            continue;
                        }
                    }
                    Ok(None) => break,
                    Err(error) if error.code() == ErrorCode::QueryTimeout && page.scanned > 0 => {
                        more = true;
                        break;
                    }
                    Err(error) => return Err(error),
                }
            }
            let Some(topic) = &current else { return Err(cursor::invalid()) };
            let after = arrival.unwrap_or((window.since.as_micros(), i64::MIN));
            match add_topic(&mut session, topic, window, &snapshot, after, &mut page, &mut totals).await? {
                Progress::Finished => arrival = None,
                Progress::PausedAfter(position) => {
                    arrival = Some(position);
                    more = true;
                    break;
                }
            }
        }

        session.end_scan().await?;
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let (coverage, warnings) =
            qualify(observed.coverage(&query.filter), session.is_pruned(window.since));
        let key = StatsKey { topic: current.as_ref().map(TopicKey::new), arrival, totals };
        let next_cursor = more
            .then(|| cursor::encode(paged.operation, &paged.binding, &snapshot, key))
            .transpose()?;
        let data = Stats {
            profile: query.profile.clone(),
            coverage,
            window,
            messages: totals.messages,
            payload_bytes: totals.bytes,
            retained: totals.retained,
            duplicates: totals.dup,
            first_received: totals.first.map(timestamp).transpose()?,
            last_received: totals.last.map(timestamp).transpose()?,
            next_cursor,
        };
        Ok(Answer { data, warnings })
    }
}

async fn next_topic(session: &mut Session, range: &TopicRange) -> Result<Option<TopicName>, Error> {
    let statement = sqlx::query(NEXT_TOPIC).bind(session.profile.as_str().to_string());
    let row = range.bind(statement).fetch_optional(&mut *session.db).await.map_err(failure)?;
    row.as_ref().map(topic).transpose()
}

/// Add one topic's arrivals after a position to `totals`.
async fn add_topic(
    session: &mut Session,
    topic: &TopicName,
    window: TimeWindow,
    snapshot: &Snapshot,
    mut position: (i64, i64),
    page: &mut PageBuilder<()>,
    totals: &mut Totals,
) -> Result<Progress, Error> {
    let mut rows = sqlx::query(TOPIC_ARRIVALS)
        .bind(session.profile.as_str())
        .bind(topic.as_str())
        .bind(window.until.as_micros())
        .bind(position.0)
        .bind(position.1)
        .fetch(&mut *session.db);
    loop {
        let row = match page.next(&mut rows).await? {
            Step::Row(row) => row,
            Step::Pause => return Ok(Progress::PausedAfter(position)),
            Step::End => return Ok(Progress::Finished),
        };
        page.scanned += 1;
        position = (integer(&row, "received_us")?, integer(&row, "seq")?);
        if position.1 > snapshot.high_water {
            continue;
        }
        let bytes: i64 = row.try_get("bytes").map_err(failure)?;
        // Saturating, because a caller can edit the totals in its cursor.
        totals.messages = totals.messages.saturating_add(1);
        totals.bytes = totals.bytes.saturating_add(count(bytes)?);
        totals.retained = totals.retained.saturating_add(count(integer(&row, "retained")?)?);
        totals.dup = totals.dup.saturating_add(count(integer(&row, "dup")?)?);
        totals.first = Some(totals.first.map_or(position.0, |first| first.min(position.0)));
        totals.last = Some(totals.last.map_or(position.0, |last| last.max(position.0)));
    }
}
