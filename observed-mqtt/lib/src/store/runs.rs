//! What was being collected, and when: runs, subscriptions, and gaps.
//!
//! Two kinds of interval are stored. *Coverage* runs from the moment a broker
//! accepts a filter until that acceptance ends, whether or not a message
//! arrives. A *gap* is time for which messages may be missing. Every change is
//! one transaction, so a reader never sees a closed gap without the coverage
//! that replaced it.
//!
//! When the clock has moved backwards, an interval would end before it began.
//! It is stored as ending where it began, which claims nothing.

use std::time::Duration;

use sqlx::{Sqlite, SqliteConnection, Transaction};

use super::{Store, begin, commit, corrupt, failure, unknown_profile};
use crate::error::Error;
use crate::model::{ConnectionGeneration, Gap, GapReason};
use crate::profile::{Profile, ProfileId, Qos};
use crate::time::Timestamp;
use crate::topic::TopicFilter;

/// How often to call [`Store::heartbeat`]. After a crash, history is known to
/// be complete only up to the last one.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(10);

/// Heartbeats this far apart mean the process was not running in between.
const SUSPENDED: Duration = Duration::from_secs(30);

/// What a heartbeat found out about the time since the previous one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heartbeat {
    Steady,
    /// The host slept or the process stalled. A gap was recorded; reconnect
    /// every profile.
    Suspended,
    /// The clock moved backwards. A gap was recorded.
    ClockReversed,
}

/// A profile that begins to be collected, begins anew with other settings, or
/// stops being collected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transition {
    pub profile: ProfileId,
    /// Whether it is collected from now on.
    pub collects: bool,
    /// When its previous coverage ended.
    pub at: Timestamp,
}

/// The stored name of a reason, which is also its name in results.
pub(crate) fn reason_text(reason: GapReason) -> Result<String, Error> {
    match serde_json::to_value(reason) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        _ => Err(corrupt()),
    }
}

/// The profiles that collect.
pub(super) fn enabled(profiles: &[Profile]) -> Vec<ProfileId> {
    profiles.iter().filter(|profile| profile.enabled).map(|profile| profile.id.clone()).collect()
}

/// End the previous run and begin a new one. An archived profile that is
/// disabled, or that `profiles` does not name, is not being collected.
pub(super) async fn start(
    writer: &mut SqliteConnection,
    profiles: &[Profile],
    at: Timestamp,
) -> Result<i64, Error> {
    let now = at.as_micros();
    let mut tx = begin(writer).await?;
    let previous: Option<(i64, Option<i64>, bool)> =
        sqlx::query_as("SELECT heartbeat_us, stopped_us, clean FROM runs ORDER BY id DESC LIMIT 1")
            .fetch_optional(&mut *tx)
            .await
            .map_err(failure)?;
    if let Some((heartbeat, stopped, clean)) = previous {
        let last = stopped.unwrap_or(heartbeat);
        end_intervals(&mut tx, None, last, !clean).await?;
        sqlx::query(
            "INSERT INTO gaps (profile_id, reason, start_us, end_us, uncertain)
             SELECT id, ?1, min(?2, ?3), max(?2, ?3), ?4 FROM profiles",
        )
        .bind(reason_text(GapReason::CollectorDown)?)
        .bind(last)
        .bind(now)
        .bind(!clean || now < last)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        // The previous run never learned what came of these, and nobody will.
        sqlx::query(
            "UPDATE control_log SET outcome = 'unknown', finished_us = max(started_us, ?)
             WHERE finished_us IS NULL",
        )
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
    }

    for profile in profiles {
        register(&mut tx, &profile.id).await?;
    }
    let known: Vec<String> =
        sqlx::query_scalar("SELECT id FROM profiles").fetch_all(&mut *tx).await.map_err(failure)?;
    for id in known {
        let collects = profiles.iter().any(|profile| profile.enabled && profile.id.as_str() == id);
        let reason = if collects { GapReason::Startup } else { GapReason::Disabled };
        insert_gap(&mut tx, &id, &Gap::starting(None, reason, at)).await?;
    }
    let run = sqlx::query("INSERT INTO runs (started_us, heartbeat_us) VALUES (?1, ?1)")
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(failure)?
        .last_insert_rowid();
    commit(tx).await?;
    Ok(run)
}

/// Make a profile known to the archive. One that already is keeps its history
/// and its generations.
async fn register(tx: &mut Transaction<'_, Sqlite>, profile: &ProfileId) -> Result<(), Error> {
    sqlx::query("INSERT INTO profiles (id) VALUES (?) ON CONFLICT DO NOTHING")
        .bind(profile.as_str())
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
    Ok(())
}

/// End a profile's coverage, and every open gap but the one for `reason`, which
/// begins now unless it is open already.
async fn interrupt(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &ProfileId,
    reason: GapReason,
    at: Timestamp,
) -> Result<(), Error> {
    end_coverage(tx, Some(profile.as_str()), at.as_micros()).await?;
    sqlx::query(
        "UPDATE gaps SET end_us = max(start_us, ?2)
         WHERE profile_id = ?1 AND end_us IS NULL AND NOT (filter = '' AND reason = ?3)",
    )
    .bind(profile.as_str())
    .bind(at.as_micros())
    .bind(reason_text(reason)?)
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    insert_gap(tx, profile.as_str(), &Gap::starting(None, reason, at)).await
}

/// End every open interval, of one profile or of all.
async fn end_intervals(
    tx: &mut Transaction<'_, Sqlite>,
    profile: Option<&str>,
    at: i64,
    uncertain: bool,
) -> Result<(), Error> {
    end_coverage(tx, profile, at).await?;
    sqlx::query(
        "UPDATE gaps SET end_us = max(start_us, ?1), uncertain = max(uncertain, ?3)
         WHERE end_us IS NULL AND (?2 IS NULL OR profile_id = ?2)",
    )
    .bind(at)
    .bind(profile)
    .bind(uncertain)
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(())
}

async fn end_coverage(
    tx: &mut Transaction<'_, Sqlite>,
    profile: Option<&str>,
    at: i64,
) -> Result<(), Error> {
    sqlx::query(
        "UPDATE filter_coverage SET end_us = max(start_us, ?1)
         WHERE end_us IS NULL AND (?2 IS NULL OR profile_id = ?2)",
    )
    .bind(at)
    .bind(profile)
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(())
}

/// Record a gap. An open one that is already recorded stays as it is.
async fn insert_gap(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &str,
    gap: &Gap,
) -> Result<(), Error> {
    let start = gap.start.as_micros();
    sqlx::query(
        "INSERT INTO gaps (profile_id, filter, reason, start_us, end_us, uncertain, lost_count)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (profile_id, filter, reason) WHERE end_us IS NULL DO NOTHING",
    )
    .bind(profile)
    .bind(gap.filter.as_ref().map_or("", TopicFilter::as_str))
    .bind(reason_text(gap.reason)?)
    .bind(start)
    .bind(gap.end.map(|end| end.as_micros().max(start)))
    .bind(gap.uncertain)
    .bind(gap.lost_count.map(|count| i64::try_from(count).unwrap_or(i64::MAX)))
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(())
}

async fn end_gap(
    tx: &mut Transaction<'_, Sqlite>,
    profile: &ProfileId,
    filter: Option<&TopicFilter>,
    reason: GapReason,
    at: Timestamp,
    lost: Option<u64>,
) -> Result<(), Error> {
    sqlx::query(
        "UPDATE gaps SET end_us = max(start_us, ?4),
             lost_count = CASE WHEN ?5 IS NULL THEN lost_count ELSE coalesce(lost_count, 0) + ?5 END
         WHERE profile_id = ?1 AND filter = ?2 AND reason = ?3 AND end_us IS NULL",
    )
    .bind(profile.as_str())
    .bind(filter.map_or("", TopicFilter::as_str))
    .bind(reason_text(reason)?)
    .bind(at.as_micros())
    .bind(lost.map(|count| i64::try_from(count).unwrap_or(i64::MAX)))
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(())
}

async fn require_profile(tx: &mut Transaction<'_, Sqlite>, profile: &ProfileId) -> Result<(), Error> {
    let found: Option<i64> = sqlx::query_scalar("SELECT 1 FROM profiles WHERE id = ?")
        .bind(profile.as_str())
        .fetch_optional(&mut **tx)
        .await
        .map_err(failure)?;
    found.map(|_| ()).ok_or_else(|| unknown_profile(profile))
}

impl Gap {
    /// An open gap that starts at an observed moment.
    fn starting(filter: Option<TopicFilter>, reason: GapReason, start: Timestamp) -> Self {
        Self { filter, reason, start, end: None, uncertain: false, lost_count: None }
    }
}

impl Store {
    /// Record that the process is alive, and any time it was not.
    pub async fn heartbeat(&mut self, at: Timestamp) -> Result<Heartbeat, Error> {
        let (now, last) = (at.as_micros(), self.heartbeat.as_micros());
        let outcome = if now < last {
            Heartbeat::ClockReversed
        } else if (now - last) as u128 > SUSPENDED.as_micros() {
            Heartbeat::Suspended
        } else {
            Heartbeat::Steady
        };
        let gap = |reason, start, end| Gap {
            end: Some(end),
            uncertain: true,
            ..Gap::starting(None, reason, start)
        };
        let gap = match outcome {
            Heartbeat::Steady => None,
            Heartbeat::Suspended => Some(gap(GapReason::CollectorDown, self.heartbeat, at)),
            Heartbeat::ClockReversed => Some(gap(GapReason::ClockChanged, at, self.heartbeat)),
        };
        let (run, profiles) = (self.run, self.profiles.clone());
        if outcome == Heartbeat::Steady {
            // The process is alive even if the archive cannot say so. Without
            // this, a storage outage would look like a suspended host.
            self.heartbeat = at;
        }
        let mut tx = self.begin().await?;
        sqlx::query("UPDATE runs SET heartbeat_us = ? WHERE id = ?")
            .bind(now)
            .bind(run)
            .execute(&mut *tx)
            .await
            .map_err(failure)?;
        if let Some(gap) = gap {
            for profile in &profiles {
                insert_gap(&mut tx, profile.as_str(), &gap).await?;
            }
        }
        commit(tx).await?;
        self.heartbeat = at;
        Ok(outcome)
    }

    /// Record a new broker connection and return its generation. Until the
    /// broker answers, every filter in `filters` is a `subscribing` gap.
    pub async fn connected(
        &mut self,
        profile: &ProfileId,
        filters: &[TopicFilter],
        at: Timestamp,
    ) -> Result<ConnectionGeneration, Error> {
        let mut tx = self.begin().await?;
        let generation: Option<i64> = sqlx::query_scalar(
            "UPDATE profiles SET generation = generation + 1 WHERE id = ? RETURNING generation",
        )
        .bind(profile.as_str())
        .fetch_optional(&mut *tx)
        .await
        .map_err(failure)?;
        let generation = generation.ok_or_else(|| unknown_profile(profile))?;
        end_intervals(&mut tx, Some(profile.as_str()), at.as_micros(), false).await?;
        for filter in filters {
            let gap = Gap::starting(Some(filter.clone()), GapReason::Subscribing, at);
            insert_gap(&mut tx, profile.as_str(), &gap).await?;
        }
        commit(tx).await?;
        ConnectionGeneration::new(generation).ok_or_else(corrupt)
    }

    /// Record the broker's answer to one subscription: the QoS it granted, or
    /// `None` for a refusal.
    ///
    /// Coverage begins with any grant. A grant below `requested` also stays a
    /// `subscription_refused` gap, since a lower QoS allows loss.
    pub async fn subscribed(
        &mut self,
        profile: &ProfileId,
        filter: &TopicFilter,
        requested: Qos,
        granted: Option<Qos>,
        at: Timestamp,
    ) -> Result<(), Error> {
        let now = at.as_micros();
        let mut tx = self.begin().await?;
        require_profile(&mut tx, profile).await?;
        end_gap(&mut tx, profile, Some(filter), GapReason::Subscribing, at, None).await?;
        // A repeated answer with the same grant extends the open interval.
        sqlx::query(
            "UPDATE filter_coverage SET end_us = max(start_us, ?3)
             WHERE profile_id = ?1 AND filter = ?2 AND end_us IS NULL AND granted_qos IS NOT ?4",
        )
        .bind(profile.as_str())
        .bind(filter.as_str())
        .bind(now)
        .bind(granted.map(i64::from))
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        if let Some(granted) = granted {
            sqlx::query(
                "INSERT INTO filter_coverage (profile_id, filter, granted_qos, start_us)
                 VALUES (?, ?, ?, ?)
                 ON CONFLICT (profile_id, filter) WHERE end_us IS NULL DO NOTHING",
            )
            .bind(profile.as_str())
            .bind(filter.as_str())
            .bind(i64::from(granted))
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(failure)?;
        }
        if granted.is_some_and(|granted| granted >= requested) {
            end_gap(&mut tx, profile, Some(filter), GapReason::SubscriptionRefused, at, None).await?;
        } else {
            let gap = Gap::starting(Some(filter.clone()), GapReason::SubscriptionRefused, at);
            insert_gap(&mut tx, profile.as_str(), &gap).await?;
        }
        commit(tx).await
    }

    /// Record that a profile stopped receiving, and why. Repeating it with the
    /// same reason changes nothing; a new reason ends the previous gap.
    pub async fn disconnected(
        &mut self,
        profile: &ProfileId,
        reason: GapReason,
        at: Timestamp,
    ) -> Result<(), Error> {
        let mut tx = self.begin().await?;
        require_profile(&mut tx, profile).await?;
        interrupt(&mut tx, profile, reason, at).await?;
        commit(tx).await
    }

    /// Record, all at once, which profiles start and stop being collected
    /// while the run goes on. A profile that is new to the archive is added to
    /// it.
    pub async fn transition(&mut self, changes: &[Transition]) -> Result<(), Error> {
        let mut tx = self.begin().await?;
        for Transition { profile, collects, at } in changes {
            register(&mut tx, profile).await?;
            let reason = if *collects { GapReason::Startup } else { GapReason::Disabled };
            interrupt(&mut tx, profile, reason, *at).await?;
        }
        commit(tx).await?;
        for Transition { profile, collects, .. } in changes {
            self.profiles.retain(|known| known != profile);
            if *collects {
                self.profiles.push(profile.clone());
            }
        }
        Ok(())
    }

    /// Record possible loss while a profile stays connected, such as dropped
    /// messages. A gap without an `end` stays open until
    /// [`close_gap`](Self::close_gap); a second one like it is ignored.
    pub async fn record_gap(&mut self, profile: &ProfileId, gap: &Gap) -> Result<(), Error> {
        let mut tx = self.begin().await?;
        require_profile(&mut tx, profile).await?;
        insert_gap(&mut tx, profile.as_str(), gap).await?;
        commit(tx).await
    }

    /// End an open gap, adding `lost` messages to its count. Does nothing when
    /// no such gap is open.
    pub async fn close_gap(
        &mut self,
        profile: &ProfileId,
        filter: Option<&TopicFilter>,
        reason: GapReason,
        at: Timestamp,
        lost: Option<u64>,
    ) -> Result<(), Error> {
        let mut tx = self.begin().await?;
        end_gap(&mut tx, profile, filter, reason, at, lost).await?;
        commit(tx).await
    }

    pub(super) async fn stop_run(&mut self, at: Timestamp) -> Result<(), Error> {
        let run = self.run;
        let mut tx = self.begin().await?;
        end_intervals(&mut tx, None, at.as_micros(), false).await?;
        sqlx::query("UPDATE runs SET heartbeat_us = ?1, stopped_us = ?1, clean = 1 WHERE id = ?2")
            .bind(at.as_micros())
            .bind(run)
            .execute(&mut *tx)
            .await
            .map_err(failure)?;
        commit(tx).await
    }
}
