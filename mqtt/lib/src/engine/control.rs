//! Carrying out a permitted change, exactly once.
//!
//! ```text
//! authorize → record the intent → hand to the profile's supervisor → record the outcome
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
use super::{Handle, Shared, unavailable};
use crate::broker::{Failure, Fate, Notice, Outgoing, Unsent};
use crate::control::authorize::Mutation;
use crate::control::policy::Principal;
use crate::control::receipt::{Conclusion, Denial, Intent};
use crate::error::{ConnectionProblem, Error, ErrorCode, ErrorDetail, Violation};
use crate::model::{ConnectionGeneration, ControlOutcome, ControlReceipt};
use crate::query::Answer;
use crate::secret::ControlToken;
use crate::wire::{Operation, Request};

/// Changes under way at once, in all profiles. Each may occupy one of a
/// connection's spare request slots.
pub(super) const CONTROLS: usize = 4;

/// Commands waiting for one supervisor. No more than [`CONTROLS`] can.
pub(super) const COMMANDS: usize = CONTROLS;

/// What a profile's supervisor is asked to do. One whose `reply` is closed has
/// been given up on and must not be carried out.
pub(super) enum Command {
    Connect { reply: oneshot::Sender<()> },
    /// Answered once the connection is gone.
    Disconnect { reply: oneshot::Sender<()> },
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
    /// Change a broker or a connection, if the policy allows it to whoever
    /// holds `token`.
    ///
    /// `request_id` can cause one change only. It is also what to look up the
    /// receipt with, in [`status_as`](Self::status_as). Dropping the future does
    /// not stop a change that has begun.
    ///
    /// ## Errors
    ///
    /// - `mqtt.control.denied`: the policy does not allow it. Nothing was sent.
    /// - `mqtt.broker.unavailable`: the profile is not connected. Nothing was
    ///   sent.
    /// - `mqtt.broker.rejected`: the broker refused it.
    /// - `mqtt.publish.unknown`: the broker may or may not have it. Look at the
    ///   device before trying again.
    /// - `mqtt.request.invalid` for an ID that was used before, and the errors
    ///   of an archive that cannot be written, without which nothing is sent.
    pub async fn control(
        &self,
        request_id: Uuid,
        token: Option<&ControlToken>,
        request: Request,
    ) -> Result<Answer<ControlReceipt>, Error> {
        self.running()?;
        request.validate()?;
        let Some(mutation) = Mutation::of(&request) else {
            return Err(Error::request(Some("op"), Violation::UnknownVariant));
        };
        let shared = Arc::clone(&self.shared);
        let ops = shared.ops().ok_or_else(unavailable)?;
        let permit = Arc::clone(&shared.controls).try_acquire_owned().map_err(|_| {
            Error::new(ErrorCode::DaemonBusy, "too many changes are under way")
        })?;
        let principal = shared.authority.authenticate(token).cloned();
        let task = Task { shared, ops, request_id, started: Instant::now(), _permit: permit };
        let is_publish = mutation.message.is_some();
        let done = tokio::spawn(async move {
            match principal {
                Some(principal) if task.shared.authority.permits(&principal, &mutation) => {
                    task.carry_out(principal, mutation, request).await
                }
                principal => Err(task.deny(principal, mutation).await),
            }
        });
        let receipt = match done.await {
            Ok(result) => result?,
            Err(_) if is_publish => return Err(Error::publish_unknown(request_id)),
            Err(_) => return Err(unavailable()),
        };
        Ok(Answer { data: receipt, warnings: Vec::new() })
    }
}

struct Task {
    shared: Arc<Shared>,
    /// Keeps the writer waiting until the outcome is recorded.
    ops: mpsc::UnboundedSender<Op>,
    request_id: Uuid,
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

    async fn deny(&self, principal: Option<Principal>, mutation: Mutation) -> Error {
        let reason = match &principal {
            _ if !self.shared.authority.is_enabled() => "broker control is disabled",
            None => "this needs a valid control token",
            Some(_) => "no grant allows this action",
        };
        warn!(id = %self.request_id, action = mutation.action.wire_name(), "a change was denied");
        let denial = Denial {
            request_id: self.request_id,
            profile: self.shared.profile(&mutation.profile).is_ok().then_some(mutation.profile),
            action: mutation.action,
            message: mutation.message.filter(|_| principal.is_some()),
            principal,
            at: (self.shared.clock)(),
        };
        // An archive that is out of order changes nothing about the answer.
        if self.shared.has_fault()
            || self.record(|reply| Audit::Denial { denial, reply }).await.is_none()
        {
            warn!(id = %self.request_id, "the denial could not be recorded");
        }
        Error::new(ErrorCode::ControlDenied, reason)
    }

    async fn carry_out(
        &self,
        principal: Principal,
        mutation: Mutation,
        request: Request,
    ) -> Result<ControlReceipt, Error> {
        if let Some(fault) = self.shared.fault() {
            return Err(fault);
        }
        // Whatever cannot succeed is refused before its ID is used up.
        let publish = match message(&mutation, &request)? {
            Some(message) => Some((message, self.generation(&mutation)?)),
            None => None,
        };
        let started_at = (self.shared.clock)();
        let intent =
            Intent { request_id: self.request_id, principal, mutation: mutation.clone(), at: started_at };
        match self.record(|reply| Audit::Intent { intent, reply }).await {
            Some(recorded) => recorded?,
            None => {
                // The writer may still have recorded it at the last moment.
                self.conclude(ControlOutcome::Rejected).await;
                return Err(Error::new(ErrorCode::StorageBusy, "the archive did not record the request in time"));
            }
        }
        let (outcome, result) = match publish {
            Some((message, generation)) => self.publish(&mutation, message, generation).await,
            None => self.change_session(&mutation).await,
        };
        let finished_at = self.conclude(outcome).await;
        let (profile, action) = (&mutation.profile, mutation.action.wire_name());
        info!(id = %self.request_id, %profile, action, ?outcome, "a change was carried out");
        result?;
        Ok(ControlReceipt {
            request_id: self.request_id,
            action: mutation.action,
            profile: mutation.profile,
            topic: mutation.message.map(|message| message.topic),
            outcome,
            started_at,
            finished_at: Some(finished_at),
        })
    }

    fn generation(&self, mutation: &Mutation) -> Result<ConnectionGeneration, Error> {
        let connection = self.shared.profile(&mutation.profile)?.connection();
        connection.generation.ok_or_else(|| self.not_sent(mutation, Unsent::NoConnection))
    }

    /// Record the outcome, and return when it was reached. The caller learns it
    /// even if the archive cannot take it any more.
    async fn conclude(&self, outcome: ControlOutcome) -> crate::time::Timestamp {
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
        message: Outgoing,
        generation: ConnectionGeneration,
    ) -> Conclude {
        let sending = async {
            let (reply, taken) = oneshot::channel();
            self.command(mutation, Command::Publish { message, generation, reply }).await;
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

    async fn change_session(&self, mutation: &Mutation) -> Conclude {
        let (reply, done) = oneshot::channel();
        let (command, outcome) = match mutation.action {
            Operation::Connect => (Command::Connect { reply }, ControlOutcome::SessionRequested),
            _ => (Command::Disconnect { reply }, ControlOutcome::Disconnected),
        };
        let changing = async {
            self.command(mutation, command).await;
            done.await
        };
        match timeout(self.shared.tuning.publish_timeout, changing).await {
            Ok(Ok(())) => (outcome, Ok(())),
            // The engine is stopping, and the connection with it.
            Ok(Err(_)) => (ControlOutcome::Rejected, Err(unavailable())),
            Err(_) => (ControlOutcome::Unknown, Err(self.slow(mutation))),
        }
    }

    async fn command(&self, mutation: &Mutation, command: Command) {
        // On failure the command is dropped, and its reply with it.
        if let Ok(profile) = self.shared.profile(&mutation.profile) {
            let _ = profile.commands.send(command).await;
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

    fn slow(&self, mutation: &Mutation) -> Error {
        match self.shared.profile(&mutation.profile) {
            Ok(profile) => profile.target.error(Failure::from(ConnectionProblem::Timeout)),
            Err(error) => error,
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
