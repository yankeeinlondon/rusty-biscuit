//! The durable record of what was asked and what came of it.
//!
//! A row is written before anything is sent, and its key is the request's ID.
//! A second request with that ID finds the row and goes no further, so an ID
//! can cause at most one change while its row is kept. A payload is never
//! recorded.

use std::time::Duration;

use sqlx::Row as _;
use uuid::Uuid;

use super::authorize::{Mutation, Target};
use super::policy::{ANONYMOUS, Principal};
use crate::error::Error;
use crate::model::{ControlOutcome, ControlReceipt};
use crate::profile::{ProfileId, Qos};
use crate::query::Reader;
use crate::store::{Store, commit, corrupt, failure};
use crate::time::Timestamp;
use crate::topic::TopicName;
use crate::wire::Operation;

/// What is about to happen, and for whom.
#[derive(Debug, Clone)]
pub(crate) struct Intent {
    pub request_id: Uuid,
    pub principal: Principal,
    pub mutation: Mutation,
    pub at: Timestamp,
}

/// What came of it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Conclusion {
    pub request_id: Uuid,
    pub outcome: ControlOutcome,
    pub at: Timestamp,
    pub elapsed: Duration,
}

/// A request that the policy did not allow.
#[derive(Debug, Clone)]
pub(crate) struct Denial {
    pub request_id: Uuid,
    /// `None` when the request came without a valid token.
    pub principal: Option<Principal>,
    pub action: Operation,
    /// `None` when no profile has that name.
    pub profile: Option<ProfileId>,
    /// Left out for a stranger, who could fill the archive with it.
    pub message: Option<Target>,
    pub at: Timestamp,
}

/// A recorded request, as only its principal may see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    pub principal: String,
    pub mutation: Mutation,
    pub receipt: ControlReceipt,
}

/// The stored name of an outcome, which is also its name in results.
fn outcome_text(outcome: ControlOutcome) -> Result<String, Error> {
    match serde_json::to_value(outcome) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        _ => Err(corrupt()),
    }
}

impl Store {
    /// Record that a request is about to be carried out. `false` when its ID
    /// was used before, and then nothing may be sent.
    pub(crate) async fn record_intent(&mut self, intent: &Intent) -> Result<bool, Error> {
        let mutation = &intent.mutation;
        let message = mutation.message.as_ref();
        let pending = outcome_text(ControlOutcome::Pending)?;
        let mut tx = self.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO control_log
                 (request_id, profile_id, principal, action, topic, started_us, qos, retained, outcome)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT DO NOTHING",
        )
        .bind(intent.request_id.to_string())
        .bind(mutation.profile.as_str())
        .bind(intent.principal.as_str())
        .bind(mutation.action.wire_name())
        .bind(message.map(|message| message.topic.as_str()))
        .bind(intent.at.as_micros())
        .bind(message.map(|message| i64::from(message.qos)))
        .bind(message.map(|message| message.retained))
        .bind(pending)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        commit(tx).await?;
        Ok(inserted.rows_affected() == 1)
    }

    /// Record what came of a request. The first outcome stands.
    pub(crate) async fn record_conclusion(&mut self, conclusion: &Conclusion) -> Result<(), Error> {
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE control_log SET outcome = ?2, finished_us = max(started_us, ?3), elapsed_ms = ?4
             WHERE request_id = ?1 AND finished_us IS NULL",
        )
        .bind(conclusion.request_id.to_string())
        .bind(outcome_text(conclusion.outcome)?)
        .bind(conclusion.at.as_micros())
        .bind(i64::try_from(conclusion.elapsed.as_millis()).unwrap_or(i64::MAX))
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        commit(tx).await
    }

    /// Record a refusal. An ID that is already recorded keeps its record.
    pub(crate) async fn record_denial(&mut self, denial: &Denial) -> Result<(), Error> {
        let message = denial.message.as_ref();
        let mut tx = self.begin().await?;
        sqlx::query(
            "INSERT INTO control_log
                 (request_id, profile_id, principal, action, topic, started_us, finished_us, qos,
                  retained, outcome, elapsed_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7, ?8, ?9, 0) ON CONFLICT DO NOTHING",
        )
        .bind(denial.request_id.to_string())
        .bind(denial.profile.as_ref().map(ProfileId::as_str))
        .bind(denial.principal.as_ref().map_or(ANONYMOUS, Principal::as_str))
        .bind(denial.action.wire_name())
        .bind(message.map(|message| message.topic.as_str()))
        .bind(denial.at.as_micros())
        .bind(message.map(|message| i64::from(message.qos)))
        .bind(message.map(|message| message.retained))
        .bind(outcome_text(ControlOutcome::Denied)?)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        commit(tx).await
    }
}

impl Reader {
    /// The record of a request that named a known profile.
    pub(crate) async fn control_record(&self, request_id: Uuid) -> Result<Option<Record>, Error> {
        let row = sqlx::query(
            "SELECT principal, action, profile_id, topic, qos, retained, outcome, started_us, finished_us
             FROM control_log WHERE request_id = ? AND profile_id IS NOT NULL",
        )
        .bind(request_id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        let Some(row) = row else { return Ok(None) };
        let named = |column: &str| row.try_get::<String, _>(column).map_err(failure);
        let time = |micros: i64| Timestamp::from_micros(micros).ok_or_else(corrupt);
        let action = serde_json::from_value(named("action")?.into()).map_err(|_| corrupt())?;
        let outcome = serde_json::from_value(named("outcome")?.into()).map_err(|_| corrupt())?;
        let profile = ProfileId::new(named("profile_id")?).map_err(|_| corrupt())?;
        let topic: Option<String> = row.try_get("topic").map_err(failure)?;
        let message = match topic {
            None => None,
            Some(topic) => Some(Target {
                topic: TopicName::new(topic).map_err(|_| corrupt())?,
                qos: Qos::try_from(row.try_get::<i64, _>("qos").map_err(failure)?).map_err(|_| corrupt())?,
                retained: row.try_get("retained").map_err(failure)?,
            }),
        };
        let finished: Option<i64> = row.try_get("finished_us").map_err(failure)?;
        Ok(Some(Record {
            principal: named("principal")?,
            receipt: ControlReceipt {
                request_id,
                action,
                profile: profile.clone(),
                topic: message.as_ref().map(|message| message.topic.clone()),
                outcome,
                started_at: time(row.try_get("started_us").map_err(failure)?)?,
                finished_at: finished.map(time).transpose()?,
            },
            mutation: Mutation { action, profile, message },
        }))
    }
}
