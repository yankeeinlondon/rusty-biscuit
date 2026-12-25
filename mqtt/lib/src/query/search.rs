//! Literal text search over topics and the start of payloads.

use super::coverage::Observed;
use super::history::SeqRange;
use super::topics::LatestPage;
use super::{
    Answer, Ids, PageBuilder, Paged, Pruning, Reader, Step, cursor, last_hour, message,
    message_columns, qualify,
};
use crate::error::{Error, Violation};
use crate::model::{Encoding, Message, Page};
use crate::time::Timestamp;
use crate::topic::TopicFilter;
use crate::wire::{Operation, SearchQuery, SearchScope};

pub(super) const TIMELINE: &str = concat!(
    "SELECT ",
    message_columns!(),
    " FROM messages m INDEXED BY messages_timeline
     WHERE m.profile_id = ?1 AND m.seq <= ?2 AND m.seq >= ?3 ORDER BY m.seq DESC"
);

/// The text to look for. Only ASCII letters ignore case.
struct Needle(String);

impl Needle {
    fn is_in(&self, message: &Message) -> bool {
        let found = |text: &str| text.to_ascii_lowercase().contains(&self.0);
        // The preview is exactly the searched part of a payload.
        found(message.topic.as_str())
            || (message.payload.encoding == Encoding::Utf8 && found(&message.payload.payload))
    }
}

impl Reader {
    /// Messages whose topic, or text in the first 4 KiB of payload, contains
    /// the query. Scope `latest` looks at each topic's latest message, in topic
    /// order; scope `history` at every message in the window, newest first.
    pub async fn search(
        &self,
        query: &SearchQuery,
        now: Timestamp,
    ) -> Result<Answer<Page<Message>>, Error> {
        let needle = Needle(query.query.to_ascii_lowercase());
        let all = TopicFilter::new("#").map_err(|violation: Violation| Error::request(None, violation))?;
        let mut paged = Paged {
            operation: Operation::Search,
            binding: cursor::binding(&SearchQuery { limit: None, cursor: None, ..query.clone() })?,
            cursor: query.cursor.as_ref(),
            window: None,
            pruning: Pruning::Any,
            ids: Ids::Messages,
        };
        if query.scope.unwrap_or_default() == SearchScope::Latest {
            let page = LatestPage { profile: &query.profile, filter: &all, limit: query.limit };
            return self.latest_matching(&paged, page, now, |message| needle.is_in(message)).await;
        }

        paged.window = Some((query.since.map_or_else(last_hour, Ok)?, query.until));
        paged.pruning = Pruning::InWindow;
        let mut session = self.session(&query.profile).await?;
        let (snapshot, key) = session.resume::<SeqRange>(&paged, now).await?;
        let window = snapshot.window()?;
        let range = match key {
            Some(range) => Some(range),
            None => session.seq_range(None, window, &snapshot).await?,
        };

        let deadline = session.begin_scan().await?;
        let mut page = PageBuilder::new(&query.profile, query.limit, deadline);
        let mut remaining = None;
        if let Some(mut range) = range {
            let mut rows = sqlx::query(TIMELINE)
                .bind(query.profile.as_str())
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
                let wanted = window.contains(message.received_at) && needle.is_in(&message);
                if wanted && !page.offer(message, 0, Some(seq))? {
                    remaining = Some(range);
                    break;
                }
                page.scanned += 1;
                range.next = seq.get() - 1;
            }
        }

        session.end_scan().await?;
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let (coverage, warnings) = qualify(observed.coverage(&all), session.is_pruned(window.since));
        let next_cursor = remaining
            .map(|range| cursor::encode(paged.operation, &paged.binding, &snapshot, range))
            .transpose()?;
        let data = Page { profile: query.profile.clone(), coverage, items: page.items, next_cursor };
        Ok(Answer { data, warnings })
    }
}
