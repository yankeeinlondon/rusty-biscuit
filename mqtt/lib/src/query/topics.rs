//! One row per topic: the topic list and the latest message of each.

use std::collections::BTreeMap;

use super::coverage::{Observed, since_seen};
use super::cursor::TopicKey;
use super::{
    Answer, Ids, PageBuilder, Paged, Pruning, Reader, Step, TopicRange, count, cursor, integer,
    message, message_columns, optional_time, qualify, seq, timestamp, topic,
};
use crate::error::{Error, Violation};
use crate::model::{BranchSummary, Message, Page, TopicPage, TopicSummary};
use crate::store::corrupt;
use crate::time::Timestamp;
use crate::topic::{TopicFilter, TopicPrefix};
use crate::wire::{LatestQuery, Operation, TopicDepth, TopicsQuery};

/// Selects topics between `?3` and `?4` as they were when `?2` was the newest
/// ID. `m` is the topic's latest message then. The summary row answers
/// directly unless newer messages have replaced it; a topic that did not exist
/// yet joins nothing. `CROSS JOIN` keeps the topics as the outer loop.
macro_rules! snapshot_topics {
    ($columns:expr) => {
        concat!(
            "SELECT ",
            $columns,
            " FROM topics t CROSS JOIN messages m ON m.seq = CASE
                 WHEN t.latest_seq <= ?2 THEN t.latest_seq
                 ELSE (SELECT max(seq) FROM messages WHERE profile_id = ?1 AND topic = t.topic AND seq <= ?2) END
             WHERE t.profile_id = ?1 AND t.topic >= ?3 AND t.topic < ?4 ORDER BY t.topic"
        )
    };
}

pub(super) const LATEST: &str = snapshot_topics!(message_columns!());

pub(super) const TOPICS: &str = snapshot_topics!(
    "t.topic, m.seq, m.received_us,
     t.n - CASE WHEN t.latest_seq <= ?2 THEN 0 ELSE
         (SELECT count(*) FROM messages WHERE profile_id = ?1 AND topic = t.topic AND seq > ?2) END AS n,
     CASE WHEN t.last_live_seq IS NULL OR t.last_live_seq <= ?2 THEN t.last_live_us ELSE
         (SELECT received_us FROM messages WHERE profile_id = ?1 AND topic = t.topic AND seq <= ?2
              AND retained = 0 ORDER BY seq DESC LIMIT 1) END AS last_live_us"
);

impl Reader {
    /// Concrete topics in byte order. `branches` totals this page's topics by
    /// their first `depth` levels below the prefix.
    pub async fn topics(&self, query: &TopicsQuery, now: Timestamp) -> Result<Answer<TopicPage>, Error> {
        let mut session = self.session(&query.profile).await?;
        let paged = Paged {
            operation: Operation::Topics,
            binding: cursor::binding(&TopicsQuery { limit: None, cursor: None, ..query.clone() })?,
            cursor: query.cursor.as_ref(),
            window: None,
            pruning: Pruning::Any,
            ids: Ids::Messages,
        };
        let (snapshot, key) = session.resume::<TopicKey>(&paged, now).await?;
        let mut last = key.map(|key| key.topic()).transpose()?;
        let prefix = query.prefix.as_ref().map_or("", TopicPrefix::as_str);
        let depth = query.depth.map_or(1, TopicDepth::get) as usize;
        let range = TopicRange::starting_with(prefix).after(last.as_ref());

        let deadline = session.begin_scan().await?;
        let mut page = PageBuilder::new(&query.profile, query.limit, deadline);
        let mut branches: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let mut more = false;
        let statement = sqlx::query(TOPICS).bind(query.profile.as_str()).bind(snapshot.high_water);
        let mut rows = range.bind(statement).fetch(&mut *session.db);
        loop {
            let row = match page.next(&mut rows).await? {
                Step::Row(row) => row,
                Step::Pause => {
                    more = true;
                    break;
                }
                Step::End => break,
            };
            let summary = TopicSummary {
                topic: topic(&row)?,
                count: count(integer(&row, "n")?)?,
                last_seq: seq(integer(&row, "seq")?)?,
                last_seen: timestamp(integer(&row, "received_us")?)?,
                last_live: optional_time(&row, "last_live_us")?,
            };
            let (name, messages, id) = (summary.topic.clone(), summary.count, summary.last_seq);
            let branch = branch(name.as_str(), prefix, depth);
            // A branch entry repeats the topic at most once more.
            let entry = match branch {
                Some(branch) if !branches.contains_key(branch) => {
                    serde_json::to_string(branch).map_err(|_| corrupt())?.len() + 80
                }
                _ => 0,
            };
            if !page.offer(summary, entry + TopicKey::cost(&name), Some(id))? {
                more = true;
                break;
            }
            page.bytes += entry;
            if let Some(branch) = branch {
                let totals = branches.entry(branch.to_string()).or_default();
                totals.0 += 1;
                totals.1 += messages;
            }
            page.scanned += 1;
            last = Some(name);
        }
        drop(rows);

        session.end_scan().await?;
        let oldest = page.items.iter().map(|item| item.last_seen).min();
        let window = since_seen(oldest, snapshot.observed)?;
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let (coverage, warnings) = qualify(observed.coverage(&filter_for_prefix(prefix)?), false);
        let next_cursor = last
            .filter(|_| more)
            .map(|last| cursor::encode(paged.operation, &paged.binding, &snapshot, TopicKey::new(&last)))
            .transpose()?;
        let branches = branches
            .into_iter()
            .map(|(prefix, (topics, messages))| {
                Ok(BranchSummary { prefix: TopicPrefix::new(prefix).map_err(|_| corrupt())?, topics, messages })
            })
            .collect::<Result<_, Error>>()?;
        let page = Page { profile: query.profile.clone(), coverage, items: page.items, next_cursor };
        Ok(Answer { data: TopicPage { page, branches }, warnings })
    }

    /// The latest message of every topic that matches the filter, in topic
    /// order. Coverage runs from the oldest message shown until now, so
    /// anything but `complete` means a newer message may have been missed.
    pub async fn latest(
        &self,
        query: &LatestQuery,
        now: Timestamp,
    ) -> Result<Answer<Page<Message>>, Error> {
        let binding = cursor::binding(&LatestQuery { limit: None, cursor: None, ..query.clone() })?;
        let paged = Paged {
            operation: Operation::Latest,
            binding,
            cursor: query.cursor.as_ref(),
            window: None,
            pruning: Pruning::Any,
            ids: Ids::Messages,
        };
        let page = LatestPage { profile: &query.profile, filter: &query.filter, limit: query.limit };
        self.latest_matching(&paged, page, now, |message| query.filter.matches(&message.topic)).await
    }

    /// The latest message of each topic in `page.filter` that `accept` admits.
    pub(super) async fn latest_matching(
        &self,
        paged: &Paged<'_>,
        page: LatestPage<'_>,
        now: Timestamp,
        accept: impl Fn(&Message) -> bool,
    ) -> Result<Answer<Page<Message>>, Error> {
        let LatestPage { profile, filter, limit } = page;
        let mut session = self.session(profile).await?;
        let (snapshot, key) = session.resume::<TopicKey>(paged, now).await?;
        let mut last = key.map(|key| key.topic()).transpose()?;
        let range = TopicRange::of(filter).after(last.as_ref());

        let deadline = session.begin_scan().await?;
        let mut page = PageBuilder::new(profile, limit, deadline);
        let mut more = false;
        let statement = sqlx::query(LATEST).bind(profile.as_str()).bind(snapshot.high_water);
        let mut rows = range.bind(statement).fetch(&mut *session.db);
        loop {
            let row = match page.next(&mut rows).await? {
                Step::Row(row) => row,
                Step::Pause => {
                    more = true;
                    break;
                }
                Step::End => break,
            };
            let message = message(&row)?;
            let (name, id) = (message.topic.clone(), message.seq);
            if accept(&message) && !page.offer(message, TopicKey::cost(&name), Some(id))? {
                more = true;
                break;
            }
            page.scanned += 1;
            last = Some(name);
        }
        drop(rows);

        session.end_scan().await?;
        let oldest = page.items.iter().map(|item| item.received_at).min();
        let window = since_seen(oldest, snapshot.observed)?;
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let (coverage, warnings) = qualify(observed.coverage(filter), false);
        let next_cursor = last
            .filter(|_| more)
            .map(|last| cursor::encode(paged.operation, &paged.binding, &snapshot, TopicKey::new(&last)))
            .transpose()?;
        let data = Page { profile: profile.clone(), coverage, items: page.items, next_cursor };
        Ok(Answer { data, warnings })
    }
}

/// What to page through in [`Reader::latest_matching`].
pub(super) struct LatestPage<'a> {
    pub(super) profile: &'a crate::profile::ProfileId,
    pub(super) filter: &'a TopicFilter,
    pub(super) limit: Option<crate::wire::PageLimit>,
}

/// The branch that holds `topic`: its first `depth` levels below the last `/`
/// in `prefix`, with a trailing `/`. `None` when the topic has no level deeper
/// than that.
fn branch<'t>(topic: &'t str, prefix: &str, depth: usize) -> Option<&'t str> {
    let base = prefix.rfind('/').map_or(0, |slash| slash + 1);
    let (slash, _) = topic[base..].match_indices('/').nth(depth - 1)?;
    Some(&topic[..=base + slash])
}

/// The narrowest filter that matches every topic starting with `prefix`.
fn filter_for_prefix(prefix: &str) -> Result<TopicFilter, Error> {
    let level = prefix.rfind('/').map_or("", |slash| &prefix[..=slash]);
    // A literal `$share/` is an ordinary topic start but not a valid filter;
    // `#` never covers `$` topics, so such a page is never called complete.
    TopicFilter::new(format!("{level}#"))
        .or_else(|_| TopicFilter::new("#"))
        .map_err(|violation: Violation| Error::request(Some("args.prefix"), violation))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::topic::TopicName;

    #[test]
    fn a_branch_ends_at_a_level_boundary_below_the_prefix() {
        for (topic, prefix, depth, expected) in [
            ("home/kitchen/light", "", 1, Some("home/")),
            ("home/kitchen/light", "", 2, Some("home/kitchen/")),
            ("home/kitchen/light", "", 3, None),
            ("home", "", 1, None),
            ("homeassistant/x", "home", 1, Some("homeassistant/")),
            ("home/kitchen/light", "home/", 1, Some("home/kitchen/")),
            ("home/kitchen/light", "home/kit", 1, Some("home/kitchen/")),
            ("home/kitchen", "home/", 1, None),
            ("/a//b", "", 1, Some("/")),
            ("/a//b", "", 3, Some("/a//")),
        ] {
            assert_eq!(branch(topic, prefix, depth), expected, "{topic} {prefix} {depth}");
        }
    }

    #[test]
    fn a_prefix_filter_matches_everything_under_the_prefix() {
        for (prefix, filter) in
            [("", "#"), ("home/", "home/#"), ("home/kit", "home/#"), ("zig", "#"), ("/", "/#")]
        {
            assert_eq!(filter_for_prefix(prefix).unwrap().as_str(), filter);
        }
    }

    #[test]
    fn a_cursor_cost_is_an_upper_bound() {
        for length in [1, 2, 3, 100, 65_535] {
            let topic = TopicName::new("x".repeat(length)).unwrap();
            let encoded = length.div_ceil(3) * 4;
            assert!(TopicKey::cost(&topic) >= encoded.div_ceil(3) * 4 - 4, "{length}");
        }
    }
}
