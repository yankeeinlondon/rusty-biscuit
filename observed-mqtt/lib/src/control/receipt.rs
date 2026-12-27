//! The durable record of what was asked and what came of it.
//!
//! A row is written before anything is changed, and its key is the request's
//! ID. A second request with that ID finds the row and goes no further, whatever
//! it asks for, so an ID can cause at most one change while its row is kept. A
//! payload is never recorded.

use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sqlx::Row as _;
use sqlx::sqlite::SqliteRow;
use uuid::Uuid;

use super::Mutation;
use crate::error::{Error, ErrorCode};
use crate::model::{
    Application, ControlOutcome, ControlReceipt, Receipt, ReloadOutcome, ReloadReceipt, ReloadResult,
};
use crate::profile::ProfileId;
use crate::query::Reader;
use crate::store::{Store, commit, corrupt, failure};
use crate::time::Timestamp;
use crate::topic::TopicName;
use crate::wire::{Operation, RequestOrigin};

/// What is about to happen.
#[derive(Debug, Clone)]
pub(crate) struct Intent {
    pub request_id: Uuid,
    pub origin: RequestOrigin,
    pub subject: Subject,
    pub at: Timestamp,
}

#[derive(Debug, Clone)]
pub(crate) enum Subject {
    Profile(Mutation),
    Reload,
}

/// What came of it.
#[derive(Debug, Clone)]
pub(crate) struct Conclusion {
    pub request_id: Uuid,
    pub outcome: Outcome,
    pub at: Timestamp,
    pub elapsed: Duration,
}

#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    Profile(ControlOutcome),
    Reloaded(ReloadResult),
    ReloadFailed(ErrorCode),
}

/// What is stored about a finished reload beside its outcome.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Details {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    result: Option<ReloadResult>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<ErrorCode>,
}

/// The stored name of a value, which is also its name in results.
fn text(value: impl Serialize) -> Result<String, Error> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        _ => Err(corrupt()),
    }
}

fn column<T: DeserializeOwned>(row: &SqliteRow, name: &str) -> Result<T, Error> {
    let text: String = row.try_get(name).map_err(failure)?;
    serde_json::from_value(text.into()).map_err(|_| corrupt())
}

impl Outcome {
    /// The outcome as stored, with the details of a reload.
    fn stored(self) -> Result<(String, Option<String>), Error> {
        let (outcome, details) = match self {
            Outcome::Profile(outcome) => return Ok((text(outcome)?, None)),
            Outcome::Reloaded(result) => {
                let outcome = match result.application {
                    Application::Applied => ReloadOutcome::Applied,
                    Application::RestartRequired => ReloadOutcome::RestartRequired,
                };
                (outcome, Details { result: Some(result), error: None })
            }
            Outcome::ReloadFailed(code) => {
                (ReloadOutcome::Failed, Details { result: None, error: Some(code) })
            }
        };
        let details = serde_json::to_string(&details).map_err(|_| corrupt())?;
        Ok((text(outcome)?, Some(details)))
    }
}

impl Store {
    /// Record that a request is about to be carried out. `false` when its ID
    /// was used before, and then nothing may be changed.
    pub(crate) async fn record_intent(&mut self, intent: &Intent) -> Result<bool, Error> {
        let (action, profile, message) = match &intent.subject {
            Subject::Profile(mutation) => {
                (mutation.action, Some(&mutation.profile), mutation.message.as_ref())
            }
            Subject::Reload => (Operation::Reload, None, None),
        };
        let mut tx = self.begin().await?;
        let inserted = sqlx::query(
            "INSERT INTO control_log
                 (request_id, profile_id, origin, action, topic, started_us, qos, retained, outcome)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'pending') ON CONFLICT DO NOTHING",
        )
        .bind(intent.request_id.to_string())
        .bind(profile.map(ProfileId::as_str))
        .bind(text(intent.origin)?)
        .bind(action.wire_name())
        .bind(message.map(|message| message.topic.as_str()))
        .bind(intent.at.as_micros())
        .bind(message.map(|message| i64::from(message.qos)))
        .bind(message.map(|message| message.retained))
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        commit(tx).await?;
        Ok(inserted.rows_affected() == 1)
    }

    /// Record what came of a request. The first outcome stands.
    pub(crate) async fn record_conclusion(&mut self, conclusion: &Conclusion) -> Result<(), Error> {
        let (outcome, details) = conclusion.outcome.clone().stored()?;
        let mut tx = self.begin().await?;
        sqlx::query(
            "UPDATE control_log
             SET outcome = ?2, finished_us = max(started_us, ?3), elapsed_ms = ?4, details = ?5
             WHERE request_id = ?1 AND finished_us IS NULL",
        )
        .bind(conclusion.request_id.to_string())
        .bind(outcome)
        .bind(conclusion.at.as_micros())
        .bind(i64::try_from(conclusion.elapsed.as_millis()).unwrap_or(i64::MAX))
        .bind(details)
        .execute(&mut *tx)
        .await
        .map_err(failure)?;
        commit(tx).await
    }
}

impl Reader {
    /// The record of a request. `None` for one that never was, or that
    /// retention removed.
    pub(crate) async fn receipt(&self, request_id: Uuid) -> Result<Option<Receipt>, Error> {
        let row = sqlx::query(
            "SELECT origin, action, profile_id, topic, outcome, details, started_us, finished_us
             FROM control_log WHERE request_id = ?",
        )
        .bind(request_id.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(failure)?;
        let Some(row) = row else { return Ok(None) };
        let time = |micros: i64| Timestamp::from_micros(micros).ok_or_else(corrupt);
        let started_at = time(row.try_get("started_us").map_err(failure)?)?;
        let finished: Option<i64> = row.try_get("finished_us").map_err(failure)?;
        let finished_at = finished.map(time).transpose()?;
        let origin = column(&row, "origin")?;
        let action = column(&row, "action")?;
        if action == Operation::Reload {
            let details: Option<String> = row.try_get("details").map_err(failure)?;
            let details = details.map(|text| serde_json::from_str(&text)).transpose();
            let Details { result, error } = details.map_err(|_| corrupt())?.unwrap_or_default();
            let outcome = column(&row, "outcome")?;
            let receipt =
                ReloadReceipt { request_id, origin, outcome, result, error, started_at, finished_at };
            return Ok(Some(Receipt::Reload(receipt)));
        }
        let profile: String = row.try_get("profile_id").map_err(failure)?;
        let topic: Option<String> = row.try_get("topic").map_err(failure)?;
        Ok(Some(Receipt::Profile(ControlReceipt {
            request_id,
            origin,
            action,
            profile: ProfileId::new(profile).map_err(|_| corrupt())?,
            topic: topic.map(TopicName::new).transpose().map_err(|_| corrupt())?,
            outcome: column(&row, "outcome")?,
            started_at,
            finished_at,
        })))
    }
}
