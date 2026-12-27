//! Storing deliveries.

use std::collections::BTreeMap;

use super::{Store, commit, failure, unknown_profile, unusable};
use crate::config::MAX_PROPERTIES_BYTES;
use crate::error::{Error, ErrorCode, ErrorDetail, Violation};
use crate::model::{ConnectionGeneration, MessageProperties, Seq};
use crate::profile::{ProfileId, Qos};
use crate::time::Timestamp;
use crate::topic::TopicName;

/// One delivery to store, exactly as it was received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub profile: ProfileId,
    pub generation: ConnectionGeneration,
    pub topic: TopicName,
    pub received_at: Timestamp,
    pub qos: Qos,
    pub retained: bool,
    pub dup: bool,
    pub payload: Vec<u8>,
    pub properties: StoredProperties,
}

/// MQTT 5 properties, serialized and known to fit the size limit. The default
/// is no properties.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredProperties(String);

impl StoredProperties {
    /// ## Errors
    ///
    /// [`Violation::OutOfRange`] above [`MAX_PROPERTIES_BYTES`] serialized.
    pub fn new(properties: &MessageProperties) -> Result<Self, Violation> {
        let text = serde_json::to_string(properties).map_err(|_| Violation::Syntax)?;
        if text.len() as u64 > MAX_PROPERTIES_BYTES {
            return Err(Violation::OutOfRange { min: 0, max: MAX_PROPERTIES_BYTES as i64 });
        }
        Ok(Self(text))
    }

    /// The serialized size, for accounting against a byte budget.
    #[must_use]
    pub fn size(&self) -> usize {
        self.0.len()
    }
}

impl Default for StoredProperties {
    fn default() -> Self {
        Self("{}".to_string())
    }
}

impl Store {
    /// Store a batch in order, all of it or none, and return each message's
    /// ID. The IDs exist only once the batch is committed, so holding one
    /// proves that its message is durable.
    ///
    /// ## Errors
    ///
    /// `mqtt.storage.low_space` below the free-space floor. After
    /// `mqtt.storage.busy` nothing was stored and the batch may be repeated.
    /// When the detail says the outcome is unknown, it must not be.
    pub async fn append(&mut self, batch: &[Delivery]) -> Result<Vec<Seq>, Error> {
        if batch.is_empty() {
            return Ok(Vec::new());
        }
        self.check_space()?;
        let mut added: BTreeMap<&ProfileId, i64> = BTreeMap::new();
        for delivery in batch {
            *added.entry(&delivery.profile).or_default() += delivery.payload.len() as i64;
        }

        let mut tx = self.begin().await?;
        for (profile, bytes) in added {
            let updated = sqlx::query("UPDATE profiles SET payload_bytes = payload_bytes + ? WHERE id = ?")
                .bind(bytes)
                .bind(profile.as_str())
                .execute(&mut *tx)
                .await
                .map_err(failure)?;
            if updated.rows_affected() == 0 {
                return Err(unknown_profile(profile));
            }
        }
        let mut ids = Vec::with_capacity(batch.len());
        for delivery in batch {
            let received = delivery.received_at.as_micros();
            let seq = sqlx::query(
                "INSERT INTO messages
                     (profile_id, generation, topic, received_us, qos, retained, dup, utf8, props_json, payload)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(delivery.profile.as_str())
            .bind(delivery.generation.get())
            .bind(delivery.topic.as_str())
            .bind(received)
            .bind(i64::from(delivery.qos))
            .bind(delivery.retained)
            .bind(delivery.dup)
            .bind(std::str::from_utf8(&delivery.payload).is_ok())
            .bind(delivery.properties.0.as_str())
            .bind(delivery.payload.as_slice())
            .execute(&mut *tx)
            .await
            .map_err(failure)?
            .last_insert_rowid();
            let live = (!delivery.retained).then_some((seq, received));
            sqlx::query(
                "INSERT INTO topics (profile_id, topic, latest_seq, last_live_seq, last_live_us, n)
                 VALUES (?, ?, ?, ?, ?, 1)
                 ON CONFLICT (profile_id, topic) DO UPDATE SET
                     latest_seq = excluded.latest_seq,
                     last_live_seq = coalesce(excluded.last_live_seq, last_live_seq),
                     last_live_us = coalesce(excluded.last_live_us, last_live_us),
                     n = n + 1",
            )
            .bind(delivery.profile.as_str())
            .bind(delivery.topic.as_str())
            .bind(seq)
            .bind(live.map(|(seq, _)| seq))
            .bind(live.map(|(_, received)| received))
            .execute(&mut *tx)
            .await
            .map_err(failure)?;
            ids.push(Seq::new(seq).ok_or_else(super::corrupt)?);
        }
        commit(tx).await?;
        Ok(ids)
    }

    /// Whether there is room to store more.
    ///
    /// ## Errors
    ///
    /// `mqtt.storage.low_space` below the configured floor.
    pub fn check_space(&self) -> Result<(), Error> {
        let free_bytes = (self.options.free_space)(&self.data_dir).map_err(unusable)?;
        let required_bytes = self.options.storage.min_free_bytes;
        if free_bytes >= required_bytes {
            return Ok(());
        }
        Err(Error::new(ErrorCode::StorageLowSpace, "free disk space is below the configured floor")
            .with_detail(ErrorDetail::Space { free_bytes, required_bytes }))
    }
}
