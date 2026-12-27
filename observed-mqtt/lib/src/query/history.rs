//! Individual messages: the history of one topic, and one message by ID.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use sqlx::Row as _;

use super::coverage::Observed;
use super::{
    Answer, Ids, PageBuilder, Paged, Pruning, Reader, Session, Snapshot, Step, cursor, failure,
    integer, interrupt_at, last_hour, message, message_columns, qualify,
};
use crate::error::{Error, ErrorCode, ErrorDetail, Violation};
use crate::model::{Message, MessageDetail, Page, PayloadRange};
use crate::time::{TimeWindow, Timestamp};
use crate::topic::TopicName;
use crate::wire::{ExportQuery, HistoryQuery, MessageQuery, Operation, RangeLength};

/// Counting a window's rows to find where it starts and ends stops here. The
/// scan is still correct without the answer, only less direct.
const BOUNDS_ROWS: i64 = 1_000_000;

/// The IDs still to read, newest first: `next` down to `floor`.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeqRange {
    pub(super) next: i64,
    pub(super) floor: i64,
}

// No condition on the time: a row outside the window must still be returned,
// or a scan past many of them could neither progress nor stop.
pub(super) const HISTORY: &str = concat!(
    "SELECT ",
    message_columns!(),
    " FROM messages m INDEXED BY messages_history
     WHERE m.profile_id = ?1 AND m.topic = ?2 AND m.seq <= ?3 AND m.seq >= ?4 ORDER BY m.seq DESC"
);

pub(super) const TOPIC_BOUNDS: &str = "SELECT min(seq), max(seq), count(*) FROM (
     SELECT seq FROM messages INDEXED BY messages_arrivals
     WHERE profile_id = ?1 AND topic = ?2 AND received_us >= ?3 AND received_us < ?4 LIMIT ?5)";

pub(super) const PROFILE_BOUNDS: &str = "SELECT min(seq), max(seq), count(*) FROM (
     SELECT seq FROM messages INDEXED BY messages_expiry
     WHERE profile_id = ?1 AND ?2 IS NULL AND received_us >= ?3 AND received_us < ?4 LIMIT ?5)";

impl Session {
    /// The IDs that can hold the window's messages, or `None` when it has none.
    ///
    /// IDs follow time only while the clock does, so this finds the range from
    /// the times themselves. It stays within a quarter of the time budget and
    /// falls back to every ID.
    pub(super) async fn seq_range(
        &mut self,
        topic: Option<&TopicName>,
        window: TimeWindow,
        snapshot: &Snapshot,
    ) -> Result<Option<SeqRange>, Error> {
        let everything = SeqRange { next: snapshot.high_water, floor: 1 };
        interrupt_at(&mut self.db, self.started + self.budget / 4).await?;
        let sql = if topic.is_some() { TOPIC_BOUNDS } else { PROFILE_BOUNDS };
        let found: Result<(Option<i64>, Option<i64>, i64), _> = sqlx::query_as(sql)
            .bind(self.profile.as_str())
            .bind(topic.map(TopicName::as_str))
            .bind(window.since.as_micros())
            .bind(window.until.as_micros())
            .bind(BOUNDS_ROWS + 1)
            .fetch_one(&mut *self.db)
            .await;
        match found.map_err(failure) {
            Ok((_, _, rows)) if rows > BOUNDS_ROWS => Ok(Some(everything)),
            Ok((Some(floor), Some(newest), _)) if floor <= snapshot.high_water => {
                Ok(Some(SeqRange { next: newest.min(snapshot.high_water), floor }))
            }
            Ok(_) => Ok(None),
            Err(error) if error.code() == ErrorCode::QueryTimeout => Ok(Some(everything)),
            Err(error) => Err(error),
        }
    }
}

impl Reader {
    /// The messages of one topic, newest first.
    pub async fn history(
        &self,
        query: &HistoryQuery,
        now: Timestamp,
    ) -> Result<Answer<Page<Message>>, Error> {
        self.messages(Operation::History, query, now).await
    }

    /// One page of an export: the same records as [`history`](Self::history).
    /// Fetch what a preview leaves out with [`message`](Self::message).
    pub async fn export(
        &self,
        query: &ExportQuery,
        now: Timestamp,
    ) -> Result<Answer<Page<Message>>, Error> {
        let ExportQuery { profile, topic, since, until, limit, cursor } = query.clone();
        let query = HistoryQuery { profile, topic, since, until, limit, cursor };
        self.messages(Operation::Export, &query, now).await
    }

    async fn messages(
        &self,
        operation: Operation,
        query: &HistoryQuery,
        now: Timestamp,
    ) -> Result<Answer<Page<Message>>, Error> {
        let mut session = self.session(&query.profile).await?;
        let paged = Paged {
            operation,
            binding: cursor::binding(&HistoryQuery { limit: None, cursor: None, ..query.clone() })?,
            cursor: query.cursor.as_ref(),
            window: Some((query.since.map_or_else(last_hour, Ok)?, query.until)),
            pruning: Pruning::InWindow,
            ids: Ids::Messages,
        };
        let (snapshot, key) = session.resume::<SeqRange>(&paged, now).await?;
        let window = snapshot.window()?;
        let range = match key {
            Some(range) => Some(range),
            None => session.seq_range(Some(&query.topic), window, &snapshot).await?,
        };

        let deadline = session.begin_scan().await?;
        let mut page = PageBuilder::new(&query.profile, query.limit, deadline);
        let mut remaining = None;
        if let Some(mut range) = range {
            let mut rows = sqlx::query(HISTORY)
                .bind(query.profile.as_str())
                .bind(query.topic.as_str())
                .bind(range.next.min(snapshot.high_water))
                .bind(range.floor)
                .fetch(&mut *session.db);
            loop {
                let row = match page.next(&mut rows).await? {
                    Step::Row(row) => row,
                    Step::Pause => {
                        remaining = Some(range);
                        break;
                    }
                    Step::End => break,
                };
                let message = message(&row)?;
                let seq = message.seq;
                if window.contains(message.received_at) && !page.offer(message, 0, Some(seq))? {
                    remaining = Some(range);
                    break;
                }
                page.scanned += 1;
                range.next = seq.get() - 1;
            }
        }

        session.end_scan().await?;
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let coverage = observed.coverage(&query.topic.clone().into());
        let (coverage, warnings) = qualify(coverage, session.is_pruned(window.since));
        let next_cursor = remaining
            .map(|range| cursor::encode(operation, &paged.binding, &snapshot, range))
            .transpose()?;
        let data = Page { profile: query.profile.clone(), coverage, items: page.items, next_cursor };
        Ok(Answer { data, warnings })
    }

    /// One message by ID, with a range of its original bytes when `offset` or
    /// `length` is given.
    ///
    /// ## Errors
    ///
    /// `mqtt.message.unavailable` when the profile has no such message, whether
    /// it expired, never existed, or belongs to another profile.
    pub async fn message(&self, query: &MessageQuery) -> Result<Answer<MessageDetail>, Error> {
        let mut session = self.session(&query.profile).await?;
        let row = sqlx::query(concat!(
            "SELECT ",
            message_columns!(),
            " FROM messages m WHERE m.seq = ? AND m.profile_id = ?"
        ))
        .bind(query.id.get())
        .bind(query.profile.as_str())
        .fetch_optional(&mut *session.db)
        .await
        .map_err(failure)?
        .ok_or_else(|| {
            let detail = ErrorDetail::Message { profile: query.profile.clone(), id: query.id };
            Error::new(ErrorCode::MessageUnavailable, "the message expired or never existed")
                .with_detail(detail)
        })?;
        let total = integer(&row, "bytes")?;
        let mut range = None;
        if query.offset.is_some() || query.length.is_some() {
            let offset = i64::try_from(query.offset.unwrap_or(0)).ok().filter(|offset| *offset <= total);
            let offset = offset.ok_or_else(|| {
                Error::request(Some("args.offset"), Violation::OutOfRange { min: 0, max: total })
            })?;
            let length = query.length.map_or(128 * 1024, RangeLength::get);
            let bytes: Vec<u8> = sqlx::query("SELECT substr(payload, ?, ?) FROM messages WHERE seq = ?")
                .bind(offset + 1)
                .bind(length)
                .bind(query.id.get())
                .fetch_one(&mut *session.db)
                .await
                .and_then(|row| row.try_get(0))
                .map_err(failure)?;
            let end = offset + bytes.len() as i64;
            range = Some(PayloadRange {
                offset: offset as u64,
                payload_b64: STANDARD.encode(&bytes),
                next_offset: (end < total).then_some(end as u64),
            });
        }
        let data = MessageDetail { profile: query.profile.clone(), message: message(&row)?, range };
        Ok(Answer { data, warnings: Vec::new() })
    }
}
