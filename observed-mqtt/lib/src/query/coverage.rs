//! What collection can vouch for, and the interruptions themselves.
//!
//! An empty result means nothing by itself. A window is *complete* for a filter
//! only when, at every instant of it, one accepted subscription covered the
//! whole filter, and no recorded gap could have lost a matching message.
//!
//! A refused or unanswered subscription is not a loss for its neighbors. If
//! the broker refuses `#` but accepts `home/#`, topics under `home` are still
//! fully observed. Those gaps therefore only cancel the coverage of their own
//! filter, while loss such as an overload counts against every filter that
//! shares a topic with it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sqlx::Row as _;

use super::{
    Answer, Ids, PageBuilder, Paged, Pruning, Reader, Session, Snapshot, Step, corrupt, count,
    cursor, failure, integer, qualify, timestamp,
};
use crate::error::Error;
use crate::model::{Coverage, Gap, GapReason, Page};
use crate::time::{TimeWindow, Timestamp};
use crate::topic::TopicFilter;
use crate::wire::{GapsQuery, Operation};

type Interval = (i64, i64);

struct Subscribed {
    filter: TopicFilter,
    interval: Interval,
}

struct Interruption {
    /// `None` for the whole profile.
    filter: Option<TopicFilter>,
    reason: GapReason,
    interval: Interval,
}

impl Interruption {
    /// Whether this only says that its own filter was not accepted.
    fn is_unaccepted(&self) -> bool {
        self.filter.is_some()
            && matches!(self.reason, GapReason::Subscribing | GapReason::SubscriptionRefused)
    }

    /// Whether the reason is something that happens to a message, so that even
    /// a gap of no length is a loss. The other reasons are states, and a state
    /// that lasted no time missed nothing.
    fn is_event(&self) -> bool {
        matches!(
            self.reason,
            GapReason::Overload | GapReason::StorageFailure | GapReason::Oversize | GapReason::Malformed
        )
    }

    fn may_lose(&self, requested: &TopicFilter) -> bool {
        !self.is_unaccepted()
            && self.filter.as_ref().is_none_or(|filter| filter.overlaps(requested))
    }
}

/// Everything recorded about collection during one window.
pub(super) struct Observed {
    window: Interval,
    subscribed: Vec<Subscribed>,
    interruptions: Vec<Interruption>,
}

impl Observed {
    /// Load the record of `window`. Nothing is known after `observed`, so an
    /// interval that is still open counts only up to there, or up to when the
    /// archive became unable to record its end.
    pub(super) async fn load(
        session: &mut Session,
        window: TimeWindow,
        observed: Timestamp,
    ) -> Result<Self, Error> {
        let (since, until) = (window.since.as_micros(), window.until.as_micros());
        let observed = observed.as_micros().min(session.blind_since);
        let rows = sqlx::query(
            "SELECT filter, start_us, end_us FROM filter_coverage INDEXED BY coverage_range
             WHERE profile_id = ?1 AND start_us < ?3 AND coalesce(end_us, ?4) > ?2",
        )
        .bind(session.profile.as_str())
        .bind(since)
        .bind(until)
        .bind(observed)
        .fetch_all(&mut *session.db)
        .await
        .map_err(failure)?;
        let mut subscribed = Vec::with_capacity(rows.len());
        for row in rows {
            let end: Option<i64> = row.try_get("end_us").map_err(failure)?;
            subscribed.push(Subscribed {
                filter: filter(&row)?.ok_or_else(corrupt)?,
                interval: (integer(&row, "start_us")?, end.unwrap_or(observed).min(observed)),
            });
        }
        // `start_us >= since` admits a gap of no length.
        let rows = sqlx::query(
            "SELECT filter, reason, start_us, end_us FROM gaps INDEXED BY gaps_range
             WHERE profile_id = ?1 AND start_us < ?3
               AND (end_us IS NULL OR end_us > ?2 OR start_us >= ?2)",
        )
        .bind(session.profile.as_str())
        .bind(since)
        .bind(until)
        .fetch_all(&mut *session.db)
        .await
        .map_err(failure)?;
        let mut interruptions = Vec::with_capacity(rows.len());
        for row in rows {
            let end: Option<i64> = row.try_get("end_us").map_err(failure)?;
            let gap = Interruption {
                filter: filter(&row)?,
                reason: reason(&row)?,
                interval: (integer(&row, "start_us")?, end.unwrap_or(i64::MAX)),
            };
            if gap.interval.0 < gap.interval.1 || gap.is_event() {
                interruptions.push(gap);
            }
        }
        Ok(Self { window: (since, until), subscribed, interruptions })
    }

    pub(super) fn coverage(&self, requested: &TopicFilter) -> Coverage {
        if !self.subscribed.iter().any(|s| self.is_seen(s) && s.filter.overlaps(requested)) {
            return Coverage::Unknown;
        }
        let covering: Vec<Interval> = self
            .subscribed
            .iter()
            .filter(|subscribed| subscribed.filter.covers(requested))
            .flat_map(|subscribed| self.accepted(subscribed))
            .collect();
        let lossless = !self.interruptions.iter().any(|gap| gap.may_lose(requested));
        if lossless && spans(covering, self.window) { Coverage::Complete } else { Coverage::Partial }
    }

    /// Coverage of all topics that start with `prefix`.
    ///
    /// `#` leaves out the topics that start with `$`, and no filter matches all
    /// of those. They are held to what the profile was meant to collect: a
    /// healthy subscription to `#` alone is complete for the empty prefix, but
    /// one to `$SYS/#` that was refused or lost something makes it partial.
    pub(super) fn coverage_of_prefix(&self, prefix: &str) -> Coverage {
        if prefix.is_empty() {
            return self.coverage_of_everything();
        }
        let level = prefix.rfind('/').map_or("", |slash| &prefix[..=slash]);
        match TopicFilter::new(format!("{level}#")) {
            Ok(filter) if !level.is_empty() || !prefix.starts_with('$') => self.coverage(&filter),
            _ if !prefix.starts_with('$') => self.coverage(&ordinary()),
            // No filter stands for this prefix, so nothing shows that all of
            // it was covered.
            _ => {
                let holds = |filter: &TopicFilter| {
                    let first = filter.as_str().split('/').next().unwrap_or_default();
                    match prefix.split_once('/') {
                        Some((level, _)) => first == level,
                        None => first.starts_with(prefix),
                    }
                };
                let seen = self.subscribed.iter().any(|s| self.is_seen(s) && holds(&s.filter));
                if seen { Coverage::Partial } else { Coverage::Unknown }
            }
        }
    }

    fn coverage_of_everything(&self) -> Coverage {
        let is_system = |filter: &TopicFilter| filter.as_str().starts_with('$');
        let lost = self.interruptions.iter().any(|gap| {
            !gap.is_unaccepted() && gap.filter.as_ref().is_some_and(is_system)
        });
        if lost {
            // A loss implies that something was collected.
            return Coverage::Partial;
        }
        let refused = self.interruptions.iter().filter(|gap| gap.is_unaccepted());
        let wanted: BTreeSet<&str> = self
            .subscribed
            .iter()
            .filter(|subscribed| self.is_seen(subscribed))
            .map(|subscribed| &subscribed.filter)
            .chain(refused.filter_map(|gap| gap.filter.as_ref()))
            .filter(|filter| is_system(filter))
            .map(TopicFilter::as_str)
            .collect();
        let system = wanted.into_iter().filter_map(|filter| TopicFilter::new(filter).ok());
        system.map(|filter| self.coverage(&filter)).fold(self.coverage(&ordinary()), |all, one| {
            if all == one { all } else { Coverage::Partial }
        })
    }

    /// Coverage of the profile as a whole: every configured filter was
    /// collected without a recorded interruption.
    fn profile_coverage(&self) -> Coverage {
        if !self.subscribed.iter().any(|subscribed| self.is_seen(subscribed)) {
            return Coverage::Unknown;
        }
        let all = self.subscribed.iter().map(|subscribed| subscribed.interval).collect();
        if self.interruptions.is_empty() && spans(all, self.window) {
            Coverage::Complete
        } else {
            Coverage::Partial
        }
    }

    fn is_seen(&self, subscribed: &Subscribed) -> bool {
        let (start, end) = subscribed.interval;
        start.max(self.window.0) < end.min(self.window.1)
    }

    /// The parts of a subscription's interval in which its filter was accepted
    /// at the QoS it asked for.
    fn accepted(&self, subscribed: &Subscribed) -> Vec<Interval> {
        let mut parts = vec![subscribed.interval];
        for gap in &self.interruptions {
            if !gap.is_unaccepted() || gap.filter.as_ref() != Some(&subscribed.filter) {
                continue;
            }
            let (from, to) = gap.interval;
            parts = parts
                .into_iter()
                .flat_map(|(start, end)| [(start, end.min(from)), (start.max(to), end)])
                .filter(|(start, end)| start < end)
                .collect();
        }
        parts
    }
}

/// Matches every topic that does not start with `$`.
fn ordinary() -> TopicFilter {
    TopicFilter::new("#").unwrap_or_else(|_| unreachable!("a valid filter"))
}

/// Whether `intervals` together cover every instant of `window`.
fn spans(mut intervals: Vec<Interval>, (mut reached, until): Interval) -> bool {
    intervals.sort_unstable();
    for (start, end) in intervals {
        if start > reached {
            return false;
        }
        reached = reached.max(end);
        if reached >= until {
            return true;
        }
    }
    false
}

/// The window that decides whether something last seen at `oldest` could have
/// been superseded unnoticed.
pub(super) fn since_seen(oldest: Option<Timestamp>, observed: Timestamp) -> Result<TimeWindow, Error> {
    let latest = observed.as_micros() - 1;
    let since = oldest.map_or(latest, |oldest| oldest.as_micros().min(latest));
    Ok(TimeWindow { since: timestamp(since)?, until: observed })
}

fn filter(row: &sqlx::sqlite::SqliteRow) -> Result<Option<TopicFilter>, Error> {
    let text: String = row.try_get("filter").map_err(failure)?;
    if text.is_empty() {
        return Ok(None);
    }
    TopicFilter::new(text).map(Some).map_err(|_| corrupt())
}

fn reason(row: &sqlx::sqlite::SqliteRow) -> Result<GapReason, Error> {
    let text: String = row.try_get("reason").map_err(failure)?;
    serde_json::from_value(text.into()).map_err(|_| corrupt())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GapKey {
    start: i64,
    id: i64,
}

pub(super) const GAPS: &str = "SELECT id, filter, reason, start_us, end_us, uncertain, lost_count
     FROM gaps INDEXED BY gaps_range
     WHERE profile_id = ?1 AND start_us < ?3 AND (start_us, id) < (?4, ?5)
       AND id <= ?6 AND (end_us IS NULL OR end_us > ?2 OR start_us >= ?2)
     ORDER BY start_us DESC, id DESC";

impl Reader {
    /// Interruptions that overlap the window, the latest start first.
    pub async fn gaps(&self, query: &GapsQuery, now: Timestamp) -> Result<Answer<Page<Gap>>, Error> {
        let day = "1d".parse().map_err(|violation| Error::request(Some("args.since"), violation))?;
        let mut session = self.session(&query.profile).await?;
        let paged = Paged {
            operation: Operation::Gaps,
            binding: cursor::binding(&GapsQuery { limit: None, cursor: None, ..query.clone() })?,
            cursor: query.cursor.as_ref(),
            window: Some((query.since.unwrap_or(day), query.until)),
            pruning: Pruning::Irrelevant,
            ids: Ids::Gaps,
        };
        let (snapshot, key) = session.resume::<GapKey>(&paged, now).await?;
        let window = snapshot.window()?;
        let mut key = key.unwrap_or(GapKey { start: i64::MAX, id: i64::MAX });

        let deadline = session.begin_scan().await?;
        let mut page = PageBuilder::new(&query.profile, query.limit, deadline);
        let mut more = false;
        let mut rows = sqlx::query(GAPS)
            .bind(query.profile.as_str())
            .bind(window.since.as_micros())
            .bind(window.until.as_micros())
            .bind(key.start)
            .bind(key.id)
            .bind(snapshot.high_water)
            .fetch(&mut *session.db);
        loop {
            let row = match page.next(&mut rows).await? {
                Step::Row(row) => row,
                Step::Pause => {
                    more = true;
                    break;
                }
                Step::End => break,
            };
            let next = GapKey { start: integer(&row, "start_us")?, id: integer(&row, "id")? };
            if !page.offer(gap(&row, &snapshot)?, 0, None)? {
                more = true;
                break;
            }
            page.scanned += 1;
            key = next;
        }
        drop(rows);

        session.end_scan().await?;
        let observed = Observed::load(&mut session, window, snapshot.observed).await?;
        let (coverage, warnings) = qualify(observed.profile_coverage(), session.is_pruned(window.since));
        let next_cursor = more
            .then(|| cursor::encode(paged.operation, &paged.binding, &snapshot, key))
            .transpose()?;
        let data = Page { profile: query.profile.clone(), coverage, items: page.items, next_cursor };
        Ok(Answer { data, warnings })
    }
}

fn gap(row: &sqlx::sqlite::SqliteRow, snapshot: &Snapshot) -> Result<Gap, Error> {
    let end: Option<i64> = row.try_get("end_us").map_err(failure)?;
    let lost: Option<i64> = row.try_get("lost_count").map_err(failure)?;
    Ok(Gap {
        filter: filter(row)?,
        reason: reason(row)?,
        start: timestamp(integer(row, "start_us")?)?,
        // Closed after the first page was read, so still open in its snapshot.
        end: end.filter(|end| *end <= snapshot.observed.as_micros()).map(timestamp).transpose()?,
        uncertain: integer(row, "uncertain")? != 0,
        lost_count: lost.map(count).transpose()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(subscribed: &[(&str, i64, i64)], gaps: &[(&str, GapReason, i64, i64)]) -> Observed {
        Observed {
            window: (100, 200),
            subscribed: subscribed
                .iter()
                .map(|(filter, start, end)| Subscribed {
                    filter: filter.parse().unwrap(),
                    interval: (*start, *end),
                })
                .collect(),
            interruptions: gaps
                .iter()
                .map(|(filter, reason, start, end)| Interruption {
                    filter: (!filter.is_empty()).then(|| filter.parse().unwrap()),
                    reason: *reason,
                    interval: (*start, *end),
                })
                .collect(),
        }
    }

    fn coverage(observed: &Observed, requested: &str) -> Coverage {
        observed.coverage(&requested.parse().unwrap())
    }

    #[test]
    fn coverage_needs_one_covering_subscription_at_every_instant() {
        use Coverage::{Complete, Partial, Unknown};
        for (subscribed, requested, expected) in [
            (&[("home/#", 100, 200)][..], "home/+", Complete),
            (&[("home/#", 0, 150), ("#", 150, 200)], "home/+", Complete),
            (&[("home/#", 0, 150), ("#", 151, 200)], "home/+", Partial),
            (&[("home/#", 101, 200)], "home/+", Partial),
            (&[("home/#", 100, 199)], "home/+", Partial),
            (&[("home/kitchen", 0, 300)], "home/#", Partial),
            (&[("home/a", 0, 300), ("home/b", 0, 300)], "home/+", Partial),
            (&[("home/#", 0, 100)], "home/+", Unknown),
            (&[("home/#", 200, 300)], "home/+", Unknown),
            (&[("garden/#", 0, 300)], "home/+", Unknown),
            (&[], "home/+", Unknown),
        ] {
            assert_eq!(coverage(&observed(subscribed, &[]), requested), expected, "{subscribed:?}");
        }
    }

    #[test]
    fn a_prefix_is_covered_by_a_filter_for_all_of_it() {
        use Coverage::{Complete, Partial, Unknown};
        for (subscribed, prefix, expected) in [
            ("home/#", "home/", Complete),
            ("home/#", "home/kit", Complete),
            ("home/#", "home", Partial),
            ("#", "zig", Complete),
            ("/#", "/", Complete),
            ("#", "$", Unknown),
            ("#", "$SYS/", Unknown),
            ("$SYS/#", "$SYS/", Complete),
            ("$SYS/#", "$SYS/bro", Complete),
            ("$SYS/broker/+", "$SYS/", Partial),
            // There may be other topics, such as `$SYSTEM/x`.
            ("$SYS/#", "$SYS", Partial),
            ("$SYS/#", "$", Partial),
            ("$SYS/#", "$SYSTEM", Unknown),
            ("#", "$share/", Unknown),
            ("$SYS/#", "$share/group/", Unknown),
            ("$SYS/#", &format!("$SYS/{}/", "x".repeat(65_529)), Partial),
        ] {
            let observed = observed(&[(subscribed, 0, 300)], &[]);
            assert_eq!(observed.coverage_of_prefix(prefix), expected, "{subscribed} {:.20}", prefix);
        }
    }

    #[test]
    fn everything_includes_the_system_topics_that_were_to_be_collected() {
        use Coverage::{Complete, Partial, Unknown};
        use GapReason::{Oversize, Subscribing, SubscriptionRefused, TransportOutage};
        const BOTH: &[(&str, i64, i64)] = &[("#", 0, 300), ("$SYS/#", 0, 300)];
        for (subscribed, gaps, expected) in [
            (&BOTH[..1], &[][..], Complete),
            (BOTH, &[], Complete),
            (&BOTH[1..], &[], Partial),
            (&[("home/#", 0, 300)], &[], Partial),
            (&[], &[], Unknown),
            // No longer subscribed, before the window and within it.
            (&[("#", 0, 300), ("$SYS/#", 0, 100)], &[], Complete),
            (&[("#", 0, 300), ("$SYS/#", 0, 150)], &[], Partial),
            (BOTH, &[("$SYS/a", Oversize, 150, 150)], Partial),
            (BOTH, &[("home/a", Oversize, 150, 150)], Partial),
            (BOTH, &[("", TransportOutage, 150, 160)], Partial),
            (BOTH, &[("$SYS/#", SubscriptionRefused, 0, 300)], Partial),
            (&BOTH[..1], &[("$SYS/#", SubscriptionRefused, 0, 300)], Partial),
            (&[], &[("#", Subscribing, 0, 300), ("$SYS/#", Subscribing, 0, 300)], Unknown),
            // Another accepted filter covers the refused one.
            (BOTH, &[("$SYS/broker/#", SubscriptionRefused, 0, 300)], Complete),
        ] {
            assert_eq!(observed(subscribed, gaps).coverage_of_prefix(""), expected, "{subscribed:?} {gaps:?}");
        }
    }

    #[test]
    fn loss_counts_against_every_filter_it_touches_but_a_refusal_only_against_its_own() {
        use Coverage::{Complete, Partial};
        use GapReason::{Overload, SubscriptionRefused, TransportOutage};
        let both = &[("home/#", 0, 300), ("garden/#", 0, 300)];
        for (gap, requested, expected) in [
            (("", TransportOutage, 150, 160), "home/a", Partial),
            // A single drop has no length but still counts.
            (("", Overload, 150, 150), "home/a", Partial),
            (("home/+", Overload, 150, 160), "home/a", Partial),
            (("home/+", Overload, 150, 160), "garden/a", Complete),
            (("#", SubscriptionRefused, 0, 300), "home/a", Complete),
            // Granted below the requested QoS: covered, but with loss allowed.
            (("home/#", SubscriptionRefused, 0, 300), "home/a", Partial),
            (("home/#", SubscriptionRefused, 0, 300), "garden/a", Complete),
            (("home/#", SubscriptionRefused, 0, 100), "home/a", Complete),
        ] {
            assert_eq!(coverage(&observed(both, &[gap]), requested), expected, "{gap:?} {requested}");
        }
    }
}
