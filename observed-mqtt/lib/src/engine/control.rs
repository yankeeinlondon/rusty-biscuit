//! Carrying out a requested change, exactly once.
//!
//! ```text
//! record the intent → change the connection or the configuration → record the outcome
//! ```
//!
//! The work runs in a task of its own, so a caller that leaves does not leave a
//! half-finished record. Nothing here ever tries twice: a message belongs to
//! the connection that was current when it was admitted, and an outcome that
//! nobody learned is reported as unknown.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, mpsc, oneshot};
use tokio::time::{Instant, timeout};
use tracing::{info, warn};
use uuid::Uuid;

use super::ingest::{Audit, Op};
use super::reload::{self, Failed};
use super::{Handle, ProfileState, Shared, unavailable};
use crate::broker::{Fate, Notice, Outgoing, Unsent};
use crate::control::Mutation;
use crate::control::receipt::{Conclusion, Intent, Outcome, Subject};
use crate::error::{ConfigMismatch, ConnectionProblem, Error, ErrorCode, ErrorDetail, Violation};
use crate::model::{
    ConfigBinding, ConnectionGeneration, ControlOutcome, ControlReceipt, ReloadResult,
};
use crate::query::Answer;
use crate::time::Timestamp;
use crate::wire::{Operation, Request, RequestOrigin};

/// Changes under way at once, in all profiles. Each may occupy one of a
/// connection's spare request slots.
pub(super) const CONTROLS: usize = 4;

/// Commands waiting for one supervisor. No more than [`CONTROLS`] can.
pub(super) const COMMANDS: usize = CONTROLS;

/// What a profile's supervisor is asked to do.
pub(super) enum Command {
    /// Connect now instead of later. Changes nothing about a connection.
    Retry,
    /// Must not be carried out once `reply` is closed: it was given up on.
    Publish {
        message: Outgoing,
        /// The only connection it may be sent on.
        generation: ConnectionGeneration,
        reply: oneshot::Sender<Result<Notice, Unsent>>,
    },
}

/// What came of a request, and what its caller is told.
type Conclude = (ControlOutcome, Result<(), Error>);

impl Handle {
    /// Publish a message, delete a retained one, or enable or disable a
    /// profile. `origin` is recorded and decides nothing.
    ///
    /// `request_id` can cause one change only. It is also what to look up the
    /// receipt with, in [`status`](Self::status). Dropping the future does not
    /// stop a change that has begun.
    ///
    /// ## Errors
    ///
    /// - `mqtt.broker.unavailable`: the profile is not connected. Nothing was
    ///   sent.
    /// - `mqtt.broker.rejected`: the broker refused it.
    /// - `mqtt.publish.unknown`: the broker may or may not have it. Look at the
    ///   device before trying again.
    /// - `mqtt.config.stale_edit`: the configuration has edits that are not in
    ///   use, and enabling or disabling a profile would apply them too.
    /// - `mqtt.request.invalid` for an ID that was used before, and the errors
    ///   of an archive that cannot be written, without which nothing is sent.
    pub async fn control(
        &self,
        request_id: Uuid,
        origin: RequestOrigin,
        request: Request,
    ) -> Result<Answer<ControlReceipt>, Error> {
        self.running()?;
        request.validate()?;
        let Some(mutation) = Mutation::of(&request) else {
            return Err(Error::request(Some("op"), Violation::UnknownVariant));
        };
        let task = self.admit(request_id, origin)?;
        let is_publish = mutation.message.is_some();
        let done = tokio::spawn(async move { task.carry_out(mutation, request).await });
        let receipt = match done.await {
            Ok(result) => result?,
            Err(_) if is_publish => return Err(Error::publish_unknown(request_id)),
            Err(_) => return Err(unavailable()),
        };
        Ok(Answer { data: receipt, warnings: Vec::new() })
    }

    /// Read the configuration again and apply it, if it differs only in its
    /// profiles. `expected` is what [`config_identity`](Self::config_identity)
    /// answered.
    ///
    /// A broker that cannot be reached is not an error. Dropping the future does
    /// not stop a reload that has begun.
    ///
    /// ## Errors
    ///
    /// After any of these the previous settings stay in use.
    ///
    /// - `mqtt.daemon.config_mismatch`: the caller means another configuration,
    ///   or the path of this one leads elsewhere now.
    /// - `mqtt.config.invalid`: the file, or one that it names, is not usable.
    /// - The errors of an archive that cannot be written. When it fails half-way,
    ///   the engine [fails](super::Engine::failed) as a whole.
    pub async fn reload(
        &self,
        request_id: Uuid,
        origin: RequestOrigin,
        expected: &ConfigBinding,
    ) -> Result<Answer<ReloadResult>, Error> {
        self.running()?;
        if *expected != self.shared.origin.binding {
            return Err(Error::config_mismatch(ConfigMismatch::OtherFile));
        }
        let task = self.admit(request_id, origin)?;
        let done = tokio::spawn(async move { task.reload().await });
        let data = done.await.map_err(|_| unavailable())??;
        Ok(Answer { data, warnings: Vec::new() })
    }

    /// Find a place for one more change.
    fn admit(&self, request_id: Uuid, origin: RequestOrigin) -> Result<Task, Error> {
        let shared = Arc::clone(&self.shared);
        let ops = shared.ops().ok_or_else(unavailable)?;
        let permit = Arc::clone(&shared.controls).try_acquire_owned().map_err(|_| {
            Error::new(ErrorCode::DaemonBusy, "too many changes are under way")
        })?;
        Ok(Task { shared, ops, request_id, origin, started: Instant::now(), _permit: permit })
    }
}

struct Task {
    shared: Arc<Shared>,
    /// Keeps the writer waiting until the outcome is recorded.
    ops: mpsc::UnboundedSender<Op>,
    request_id: Uuid,
    origin: RequestOrigin,
    started: Instant,
    _permit: OwnedSemaphorePermit,
}

impl Task {
    /// Have the writer record something, and wait a limited time for it.
    async fn record<T>(&self, audit: impl FnOnce(oneshot::Sender<T>) -> Audit) -> Option<T> {
        let (reply, recorded) = oneshot::channel();
        // Without a writer the reply is dropped, which ends the wait.
        let _ = self.ops.send(Op::Audit(audit(reply)));
        timeout(self.shared.tuning.audit_timeout, recorded).await.ok()?.ok()
    }

    /// Record what is about to happen, without which nothing may. Returns when
    /// it began. `abandoned` is recorded if the archive took too long.
    async fn intend(&self, subject: Subject, abandoned: Outcome) -> Result<Timestamp, Error> {
        if let Some(fault) = self.shared.fault() {
            return Err(fault);
        }
        let (request_id, origin, at) = (self.request_id, self.origin, (self.shared.clock)());
        let intent = Intent { request_id, origin, subject, at };
        match self.record(|reply| Audit::Intent { intent, reply }).await {
            Some(recorded) => recorded.map(|()| at),
            None => {
                // The writer may still have recorded it at the last moment.
                self.conclude(abandoned).await;
                Err(Error::new(ErrorCode::StorageBusy, "the archive did not record the request in time"))
            }
        }
    }

    async fn reload(&self) -> Result<ReloadResult, Error> {
        self.intend(Subject::Reload, Outcome::ReloadFailed(ErrorCode::StorageBusy)).await?;
        let result = reload::reload(&self.shared, &self.ops).await;
        let (outcome, result) = match result {
            Ok(result) => (Outcome::Reloaded(result.clone()), Ok(result)),
            Err(Failed::Refused(error)) => (Outcome::ReloadFailed(error.code()), Err(error)),
            // The next start records it as unknown.
            Err(Failed::Broken(error)) => return Err(error),
        };
        self.conclude(outcome).await;
        let code = result.as_ref().err().map(Error::code);
        info!(id = %self.request_id, ?code, "a reload was carried out");
        result
    }

    async fn carry_out(&self, mutation: Mutation, request: Request) -> Result<ControlReceipt, Error> {
        // Whatever cannot succeed is refused before its ID is used up.
        let state = self.shared.profile(&mutation.profile)?;
        let publish = match message(&mutation, &request)? {
            Some(message) => {
                let generation = state.connection().generation;
                let generation = generation.ok_or_else(|| self.not_sent(&mutation, Unsent::NoConnection))?;
                Some((message, generation))
            }
            None => None,
        };
        let abandoned = Outcome::Profile(ControlOutcome::Rejected);
        let started_at = self.intend(Subject::Profile(mutation.clone()), abandoned).await?;
        let (outcome, result) = match publish {
            Some((message, generation)) => self.publish(&mutation, &state, message, generation).await,
            None => {
                let enabled = mutation.action == Operation::Connect;
                match reload::set_enabled(&self.shared, &self.ops, &mutation.profile, enabled).await {
                    Ok(()) if enabled => (ControlOutcome::SessionRequested, Ok(())),
                    Ok(()) => (ControlOutcome::Disconnected, Ok(())),
                    Err(Failed::Refused(error)) => (ControlOutcome::Rejected, Err(error)),
                    // The next start records it as unknown.
                    Err(Failed::Broken(error)) => return Err(error),
                }
            }
        };
        let finished_at = self.conclude(Outcome::Profile(outcome)).await;
        let (profile, action) = (&mutation.profile, mutation.action.wire_name());
        info!(id = %self.request_id, %profile, action, ?outcome, "a change was carried out");
        result?;
        Ok(ControlReceipt {
            request_id: self.request_id,
            origin: self.origin,
            action: mutation.action,
            profile: mutation.profile,
            topic: mutation.message.map(|message| message.topic),
            outcome,
            started_at,
            finished_at: Some(finished_at),
        })
    }

    /// Record the outcome, and return when it was reached. The caller learns it
    /// even if the archive cannot take it any more.
    async fn conclude(&self, outcome: Outcome) -> Timestamp {
        let (request_id, at, elapsed) = (self.request_id, (self.shared.clock)(), self.started.elapsed());
        let conclusion = Conclusion { request_id, outcome, at, elapsed };
        if self.record(|reply| Audit::Conclusion { conclusion, reply }).await.is_none() {
            warn!(id = %request_id, "the outcome of a change is not recorded yet");
        }
        at
    }

    async fn publish(
        &self,
        mutation: &Mutation,
        state: &ProfileState,
        message: Outgoing,
        generation: ConnectionGeneration,
    ) -> Conclude {
        // Keeps the connection open until the outcome is known.
        let _under_way = state.begin_publish();
        let sending = async {
            let (reply, taken) = oneshot::channel();
            // On failure the command is dropped, and its reply with it.
            let _ = state.commands.send(Command::Publish { message, generation, reply }).await;
            match taken.await {
                Ok(Ok(notice)) => Ok(notice.fate().await),
                Ok(Err(unsent)) => Err(unsent),
                // The supervisor ended without looking at it.
                Err(_) => Err(Unsent::NoConnection),
            }
        };
        let limit = self.shared.tuning.publish_timeout;
        match timeout(limit, sending).await.unwrap_or(Ok(Fate::Unknown)) {
            Ok(Fate::Sent) => (ControlOutcome::Sent, Ok(())),
            Ok(Fate::Acknowledged) => (ControlOutcome::Acknowledged, Ok(())),
            Ok(Fate::NoSubscribers) => (ControlOutcome::AcknowledgedNoSubscribers, Ok(())),
            Ok(Fate::Refused { reason_code }) => {
                (ControlOutcome::Rejected, Err(self.not_sent(mutation, Unsent::Refused { reason_code })))
            }
            Ok(Fate::Unknown) => (ControlOutcome::Unknown, Err(Error::publish_unknown(self.request_id))),
            Err(unsent) => (ControlOutcome::Rejected, Err(self.not_sent(mutation, unsent))),
        }
    }

    fn not_sent(&self, mutation: &Mutation, reason: Unsent) -> Error {
        let profile = mutation.profile.clone();
        match reason {
            Unsent::NoConnection => {
                Error::new(ErrorCode::BrokerUnavailable, "the profile is not connected; nothing was sent")
                    .with_detail(ErrorDetail::Connection {
                        profile,
                        problem: ConnectionProblem::Closed,
                        http_status: None,
                    })
            }
            Unsent::Refused { reason_code } => {
                Error::new(ErrorCode::BrokerRejected, "the broker does not accept this message")
                    .with_detail(ErrorDetail::Broker { profile, reason_code })
            }
        }
    }
}

/// The message to send, for a request that sends one.
fn message(mutation: &Mutation, request: &Request) -> Result<Option<Outgoing>, Error> {
    let Some(target) = mutation.message.clone() else { return Ok(None) };
    let payload = match request {
        Request::Publish(publish) => publish
            .payload_bytes()
            .map_err(|(field, violation)| Error::request(Some(&format!("args.{field}")), violation))?,
        // An empty retained message is how MQTT deletes one.
        _ => Vec::new(),
    };
    Ok(Some(Outgoing { target, payload }))
}

/// The answer to an ID that is already recorded, whoever used it.
pub(super) fn used() -> Error {
    Error::request(Some("request_id"), Violation::RequestIdUsed)
}

/// Defaults for [`Tuning`](super::Tuning). Together they stay below the time
/// that a caller waits for an answer.
pub(super) const AUDIT_TIMEOUT: Duration = Duration::from_secs(3);
pub(super) const PUBLISH_TIMEOUT: Duration = Duration::from_secs(5);
