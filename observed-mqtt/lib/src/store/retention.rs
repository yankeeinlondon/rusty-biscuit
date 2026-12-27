//! Expiring old history and returning disk space.

use std::collections::BTreeMap;

use sqlx::{Sqlite, Transaction};

use super::{Store, commit, failure, unusable};
use crate::error::Error;
use crate::time::Timestamp;

/// The most rows one transaction deletes, so that ingestion never waits long.
const CHUNK: i64 = 500;

/// Free pages returned to the file system per [`Store::reclaim`]. At the
/// default page size this is 16 MiB.
const RECLAIM_PAGES: u32 = 4096;

const MICROS_PER_DAY: i64 = 86_400_000_000;

/// What one [`Store::prune`] step removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pruned {
    pub messages: u64,
    pub payload_bytes: u64,
    /// Expired data remains; call again.
    pub more: bool,
}

/// The effect of one [`Store::reclaim`] step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reclaimed {
    /// A reader kept the journal from being emptied; try again later.
    pub checkpoint_busy: bool,
    pub free_bytes: u64,
}

#[derive(sqlx::FromRow)]
struct Victim {
    seq: i64,
    profile_id: String,
    topic: String,
    received_us: i64,
    bytes: i64,
}

impl Store {
    /// Delete one bounded step of expired data: first messages older than the
    /// retention age, then the oldest messages while payloads exceed the
    /// budget, and at last closed gaps, coverage, runs, and audit records past
    /// the retention age.
    ///
    /// Call it until `more` is false, storing waiting messages in between.
    pub async fn prune(&mut self, now: Timestamp) -> Result<Pruned, Error> {
        let policy = self.options.storage;
        let cutoff = now.as_micros() - i64::from(policy.retention_days) * MICROS_PER_DAY;
        let budget = i64::try_from(policy.max_payload_bytes).unwrap_or(i64::MAX);
        let run = self.run;
        let mut tx = self.begin().await?;
        let mut victims = expired(&mut tx, cutoff).await?;
        if victims.is_empty() {
            victims = over_budget(&mut tx, budget).await?;
        }
        let pruned = if victims.is_empty() {
            Pruned { more: expire_records(&mut tx, cutoff, run).await?, ..Pruned::default() }
        } else {
            remove(&mut tx, &victims).await?;
            Pruned {
                messages: victims.len() as u64,
                payload_bytes: victims.iter().map(|victim| victim.bytes as u64).sum(),
                more: true,
            }
        };
        commit(tx).await?;
        Ok(pruned)
    }

    /// Return some free pages to the file system and empty the journal.
    /// Pruning alone only makes room inside the database file.
    pub async fn reclaim(&mut self) -> Result<Reclaimed, Error> {
        sqlx::query(&format!("PRAGMA incremental_vacuum({RECLAIM_PAGES})"))
            .execute(&mut self.writer)
            .await
            .map_err(failure)?;
        let checkpoint_busy = self.checkpoint().await?;
        let free_bytes = (self.options.free_space)(&self.data_dir).map_err(unusable)?;
        Ok(Reclaimed { checkpoint_busy, free_bytes })
    }

    /// Returns whether a reader got in the way.
    pub(super) async fn checkpoint(&mut self) -> Result<bool, Error> {
        let (busy, _, _): (i64, i64, i64) = sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
            .fetch_one(&mut self.writer)
            .await
            .map_err(failure)?;
        Ok(busy != 0)
    }
}

async fn expired(tx: &mut Transaction<'_, Sqlite>, cutoff: i64) -> Result<Vec<Victim>, Error> {
    let profiles: Vec<String> =
        sqlx::query_scalar("SELECT id FROM profiles").fetch_all(&mut **tx).await.map_err(failure)?;
    let mut victims = Vec::new();
    for profile in profiles {
        let room = CHUNK - victims.len() as i64;
        if room == 0 {
            break;
        }
        let found: Vec<Victim> = sqlx::query_as(
            "SELECT seq, profile_id, topic, received_us, length(payload) AS bytes
             FROM messages INDEXED BY messages_expiry
             WHERE profile_id = ? AND received_us < ? ORDER BY received_us, seq LIMIT ?",
        )
        .bind(profile)
        .bind(cutoff)
        .bind(room)
        .fetch_all(&mut **tx)
        .await
        .map_err(failure)?;
        victims.extend(found);
    }
    Ok(victims)
}

/// The oldest messages whose removal brings all profiles together within
/// `budget`, up to one chunk.
async fn over_budget(tx: &mut Transaction<'_, Sqlite>, budget: i64) -> Result<Vec<Victim>, Error> {
    let total: i64 = sqlx::query_scalar("SELECT coalesce(sum(payload_bytes), 0) FROM profiles")
        .fetch_one(&mut **tx)
        .await
        .map_err(failure)?;
    let mut excess = total - budget;
    if excess <= 0 {
        return Ok(Vec::new());
    }
    let mut victims: Vec<Victim> = sqlx::query_as(
        "SELECT seq, profile_id, topic, received_us, length(payload) AS bytes
         FROM messages ORDER BY seq LIMIT ?",
    )
    .bind(CHUNK)
    .fetch_all(&mut **tx)
    .await
    .map_err(failure)?;
    let mut needed = 0;
    for victim in &victims {
        if excess <= 0 {
            break;
        }
        excess -= victim.bytes;
        needed += 1;
    }
    victims.truncate(needed);
    Ok(victims)
}

#[derive(Default)]
struct ProfileLoss {
    bytes: i64,
    max_seq: i64,
    max_us: i64,
}

/// Delete `victims` and bring every summary of them up to date.
async fn remove(tx: &mut Transaction<'_, Sqlite>, victims: &[Victim]) -> Result<(), Error> {
    let seqs: Vec<i64> = victims.iter().map(|victim| victim.seq).collect();
    let seqs = serde_json::to_string(&seqs).map_err(|_| super::corrupt())?;
    sqlx::query("DELETE FROM messages WHERE seq IN (SELECT value FROM json_each(?))")
        .bind(seqs)
        .execute(&mut **tx)
        .await
        .map_err(failure)?;

    let mut topics: BTreeMap<(&str, &str), i64> = BTreeMap::new();
    let mut profiles: BTreeMap<&str, ProfileLoss> = BTreeMap::new();
    for victim in victims {
        *topics.entry((&victim.profile_id, &victim.topic)).or_default() += 1;
        let loss = profiles.entry(&victim.profile_id).or_insert(ProfileLoss { max_us: i64::MIN, ..Default::default() });
        loss.bytes += victim.bytes;
        loss.max_seq = loss.max_seq.max(victim.seq);
        loss.max_us = loss.max_us.max(victim.received_us);
    }
    for ((profile, topic), removed) in topics {
        let emptied = sqlx::query("DELETE FROM topics WHERE profile_id = ? AND topic = ? AND n = ?")
            .bind(profile)
            .bind(topic)
            .bind(removed)
            .execute(&mut **tx)
            .await
            .map_err(failure)?;
        if emptied.rows_affected() > 0 {
            continue;
        }
        // Expiry goes by receive time, so after a clock change the newest
        // message can go while older-numbered ones stay.
        sqlx::query(
            "UPDATE topics SET n = n - ?3, latest_seq = (
                 SELECT max(seq) FROM messages WHERE profile_id = ?1 AND topic = ?2)
             WHERE profile_id = ?1 AND topic = ?2",
        )
        .bind(profile)
        .bind(topic)
        .bind(removed)
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
        sqlx::query(
            "UPDATE topics SET (last_live_seq, last_live_us) = (
                 SELECT seq, received_us FROM messages
                 WHERE profile_id = ?1 AND topic = ?2 AND retained = 0 ORDER BY seq DESC LIMIT 1)
             WHERE profile_id = ?1 AND topic = ?2
               AND NOT EXISTS (SELECT 1 FROM messages WHERE seq = topics.last_live_seq)
               AND last_live_seq IS NOT NULL",
        )
        .bind(profile)
        .bind(topic)
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
    }
    for (profile, loss) in profiles {
        sqlx::query(
            "UPDATE profiles SET
                 payload_bytes = payload_bytes - ?2,
                 prune_epoch = prune_epoch + 1,
                 max_pruned_seq = max(max_pruned_seq, ?3),
                 max_pruned_us = max(coalesce(max_pruned_us, ?4), ?4)
             WHERE id = ?1",
        )
        .bind(profile)
        .bind(loss.bytes)
        .bind(loss.max_seq)
        .bind(loss.max_us)
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
    }
    Ok(())
}

/// Delete a chunk of each kind of finished record older than `cutoff`.
/// Returns whether any kind filled its chunk.
///
/// The current run stays, and so does the one before it, because the next
/// start needs to know when collection last stopped.
async fn expire_records(
    tx: &mut Transaction<'_, Sqlite>,
    cutoff: i64,
    run: i64,
) -> Result<bool, Error> {
    let mut more = false;
    for table in ["gaps", "filter_coverage"] {
        // Remember how far back the record is now incomplete.
        sqlx::query(&format!(
            "UPDATE profiles SET max_expired_us = max(coalesce(max_expired_us, lost.end_us), lost.end_us)
             FROM (SELECT profile_id, max(end_us) AS end_us FROM
                       (SELECT profile_id, end_us FROM {table} WHERE end_us < ?1 ORDER BY id LIMIT ?2)
                   GROUP BY profile_id) AS lost
             WHERE profiles.id = lost.profile_id"
        ))
        .bind(cutoff)
        .bind(CHUNK)
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
        let deleted = sqlx::query(&format!(
            "DELETE FROM {table} WHERE id IN (SELECT id FROM {table} WHERE end_us < ?1 ORDER BY id LIMIT ?2)"
        ))
        .bind(cutoff)
        .bind(CHUNK)
        .execute(&mut **tx)
        .await
        .map_err(failure)?;
        more |= deleted.rows_affected() == CHUNK as u64;
    }
    let runs = sqlx::query(
        "DELETE FROM runs WHERE id IN (
             SELECT id FROM runs WHERE coalesce(stopped_us, heartbeat_us) < ?1
                 AND id < (SELECT max(id) FROM runs WHERE id < ?3) ORDER BY id LIMIT ?2)",
    )
    .bind(cutoff)
    .bind(CHUNK)
    .bind(run)
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    let audits = sqlx::query(
        "DELETE FROM control_log WHERE request_id IN (
             SELECT request_id FROM control_log WHERE finished_us < ?1 LIMIT ?2)",
    )
    .bind(cutoff)
    .bind(CHUNK)
    .execute(&mut **tx)
    .await
    .map_err(failure)?;
    Ok(more || runs.rows_affected() == CHUNK as u64 || audits.rows_affected() == CHUNK as u64)
}
