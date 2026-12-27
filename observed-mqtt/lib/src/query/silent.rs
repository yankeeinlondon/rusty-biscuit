//! Topics that were heard from before but not live in the window.

use super::coverage::Observed;
use super::cursor::TopicKey;
use super::{
    Answer, Ids, PageBuilder, Paged, Pruning, Reader, Step, TopicRange, cursor, integer,
    optional_time, qualify, topic,
};
use crate::error::Error;
use crate::model::{Coverage, Page, Silence, SilentTopic};
use crate::time::Timestamp;
use crate::wire::{Operation, SilentQuery};

/// For each topic between `?3` and `?4`: whether it had any message before the
/// window's end `?5`, and its last live arrival before then.
pub(super) const ARRIVALS: &str = "SELECT t.topic,
         EXISTS (SELECT 1 FROM messages INDEXED BY messages_arrivals
             WHERE profile_id = ?1 AND topic = t.topic AND received_us < ?5 AND seq <= ?2) AS observed,
         (SELECT received_us FROM messages INDEXED BY messages_arrivals
             WHERE profile_id = ?1 AND topic = t.topic AND received_us < ?5 AND seq <= ?2 AND retained = 0
             ORDER BY received_us DESC LIMIT 1) AS last_live_us
     FROM topics t WHERE t.profile_id = ?1 AND t.topic >= ?3 AND t.topic < ?4 ORDER BY t.topic";

impl Reader {
    /// Matching topics with no live message in the window, and what that
    /// absence means. A retained replay is not a sign of life. Topics never
    /// observed before the window's end cannot be listed.
    pub async fn silent(
        &self,
        query: &SilentQuery,
        now: Timestamp,
    ) -> Result<Answer<Page<SilentTopic>>, Error> {
        let mut session = self.session(&query.profile).await?;
        let paged = Paged {
            operation: Operation::Silent,
            binding: cursor::binding(&SilentQuery { limit: None, cursor: None, ..query.clone() })?,
            cursor: query.cursor.as_ref(),
            window: Some((query.since, query.until)),
            pruning: Pruning::Any,
            ids: Ids::Messages,
        };
        let (snapshot, key) = session.resume::<TopicKey>(&paged, now).await?;
        let window = snapshot.window()?;
        let mut last = key.map(|key| key.topic()).transpose()?;
        let range = TopicRange::of(&query.filter).after(last.as_ref());
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let pruned = session.is_pruned(window.since);

        let deadline = session.begin_scan().await?;
        let mut page = PageBuilder::new(&query.profile, query.limit, deadline);
        let mut more = false;
        let statement = sqlx::query(ARRIVALS).bind(query.profile.as_str()).bind(snapshot.high_water);
        let mut rows =
            range.bind(statement).bind(window.until.as_micros()).fetch(&mut *session.db);
        loop {
            let row = match page.next(&mut rows).await? {
                Step::Row(row) => row,
                Step::Pause => {
                    more = true;
                    break;
                }
                Step::End => break,
            };
            let topic = topic(&row)?;
            let last_live = optional_time(&row, "last_live_us")?;
            let heard = last_live.is_some_and(|at| window.contains(at));
            if integer(&row, "observed")? != 0 && !heard && query.filter.matches(&topic) {
                let certain = !pruned && observed.coverage(&topic.clone().into()) == Coverage::Complete;
                let status = match last_live {
                    _ if !certain => Silence::Uncertain,
                    None => Silence::RetainedOnly,
                    Some(_) => Silence::Silent,
                };
                let reserve = TopicKey::cost(&topic);
                let item = SilentTopic { topic: topic.clone(), status, last_live };
                if !page.offer(item, reserve, None)? {
                    more = true;
                    break;
                }
            }
            page.scanned += 1;
            last = Some(topic);
        }
        drop(rows);

        let (coverage, warnings) = qualify(observed.coverage(&query.filter), pruned);
        let next_cursor = last
            .filter(|_| more)
            .map(|last| cursor::encode(paged.operation, &paged.binding, &snapshot, TopicKey::new(&last)))
            .transpose()?;
        let data = Page { profile: query.profile.clone(), coverage, items: page.items, next_cursor };
        Ok(Answer { data, warnings })
    }
}
