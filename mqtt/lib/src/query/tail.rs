//! Reading a profile forward from an ID, over several short transactions.

use std::time::Instant;

use super::coverage::Observed;
use super::{
    Answer, PageBuilder, Reader, Step, failure, integer, message, message_columns, qualify, seq,
    timestamp,
};
use crate::error::{Error, ErrorCode, ErrorDetail};
use crate::model::{StopReason, WatchBatch};
use crate::time::{TimeWindow, Timestamp};
use crate::wire::{WatchCount, WatchQuery};

const DEFAULT_COUNT: usize = 5;

pub(super) const TAIL: &str = concat!(
    "SELECT ",
    message_columns!(),
    " FROM messages m INDEXED BY messages_timeline
     WHERE m.profile_id = ?1 AND m.seq > ?2 AND m.seq <= ?3 ORDER BY m.seq"
);

/// What one [`Tail::advance`] came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Advance {
    /// Everything committed so far has been examined.
    CaughtUp,
    /// More is already there to read.
    More,
    /// The batch is complete.
    Stop(StopReason),
}

/// Matching messages collected in commit order.
pub(crate) struct Tail {
    query: WatchQuery,
    page: PageBuilder<crate::model::Message>,
    /// The last ID examined.
    position: i64,
    since: Timestamp,
    pruned: bool,
}

impl Tail {
    /// Start after `query.after_seq`, or after `newest`, the newest ID that was
    /// announced when the caller registered.
    ///
    /// ## Errors
    ///
    /// `mqtt.message.unavailable` when `after_seq` has not been assigned yet.
    pub(crate) async fn start(
        reader: &Reader,
        query: &WatchQuery,
        newest: i64,
        now: Timestamp,
    ) -> Result<Self, Error> {
        let mut page = PageBuilder::new(&query.profile, None, Instant::now());
        page.limit = query.count.map_or(DEFAULT_COUNT, |count: WatchCount| count.get() as usize);
        let mut tail = Self { query: query.clone(), page, position: newest, since: now, pruned: false };
        if let Some(after) = query.after_seq {
            if after.get() > reader.newest_seq().await? {
                let detail = ErrorDetail::Message { profile: query.profile.clone(), id: after };
                return Err(Error::new(ErrorCode::MessageUnavailable, "no message has this ID yet")
                    .with_detail(detail));
            }
            tail.position = after.get();
            let received: Option<i64> = sqlx::query_scalar("SELECT received_us FROM messages WHERE seq = ?")
                .bind(after.get())
                .fetch_optional(&reader.pool)
                .await
                .map_err(failure)?;
            if let Some(received) = received {
                tail.since = timestamp(received)?.min(now);
            }
        }
        Ok(tail)
    }

    /// Examine what has been committed since the last call, within the limits
    /// of one page.
    pub(crate) async fn advance(&mut self, reader: &Reader) -> Result<Advance, Error> {
        let mut session = reader.session(&self.query.profile).await?;
        let pruned: Option<i64> = sqlx::query_scalar("SELECT max_pruned_seq FROM profiles WHERE id = ?")
            .bind(self.query.profile.as_str())
            .fetch_one(&mut *session.db)
            .await
            .map_err(failure)?;
        // Messages after the position are missing up to here. Return the ones
        // that survived, then stop and say so.
        let gap = pruned.filter(|pruned| *pruned > self.position);

        self.page.scanned = 0;
        self.page.deadline = session.begin_scan().await?;
        let mut rows = sqlx::query(TAIL)
            .bind(self.query.profile.as_str())
            .bind(self.position)
            .bind(gap.unwrap_or(i64::MAX))
            .fetch(&mut *session.db);
        loop {
            let row = match self.page.next(&mut rows).await? {
                Step::Row(row) => row,
                Step::Pause if self.page.items.len() >= self.page.limit => {
                    return Ok(Advance::Stop(StopReason::Count));
                }
                Step::Pause => return Ok(Advance::More),
                Step::End => break,
            };
            let position = integer(&row, "seq")?;
            if self.query.filter.matches(&super::topic(&row)?) {
                let message = message(&row)?;
                let seq = message.seq;
                self.since = self.since.min(message.received_at);
                if !self.page.offer(message, 0, Some(seq))? {
                    return Ok(Advance::Stop(StopReason::PageLimit));
                }
            }
            self.page.scanned += 1;
            self.position = position;
        }
        if self.page.items.len() >= self.page.limit {
            return Ok(Advance::Stop(StopReason::Count));
        }
        if let Some(gap) = gap {
            self.position = gap;
            self.pruned = true;
            return Ok(Advance::Stop(StopReason::Gap));
        }
        Ok(Advance::CaughtUp)
    }

    pub(crate) async fn finish(
        self,
        reader: &Reader,
        stop: StopReason,
        now: Timestamp,
    ) -> Result<Answer<WatchBatch>, Error> {
        let mut session = reader.session(&self.query.profile).await?;
        let until = now.max(timestamp(self.since.as_micros() + 1)?);
        let window = TimeWindow { since: self.since, until };
        let observed = Observed::load(&mut session, window, until).await?;
        let (coverage, warnings) = qualify(observed.coverage(&self.query.filter), self.pruned);
        let data = WatchBatch {
            profile: self.query.profile,
            coverage,
            items: self.page.items,
            stop,
            resume_seq: seq(self.position)?,
        };
        Ok(Answer { data, warnings })
    }
}
