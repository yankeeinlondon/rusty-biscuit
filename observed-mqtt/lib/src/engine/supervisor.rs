//! Keeping one profile connected.
//!
//! Each profile has one task, which holds at most one connection. The task
//! never waits for the archive: it hands messages to the queue, reports changes
//! as [`Op`]s, and goes on polling while the writer answers.

use std::hash::BuildHasher as _;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use tracing::{info, warn};

use super::control::Command;
use super::ingest::{Gate, Offer, Op, oversize, unseen};
use super::{Shared, Tuning};
use crate::broker::{Accepts, Client, End, Event, Failure, Notice, Outgoing, Unsent};
use crate::error::ConnectionProblem;
use crate::model::{ConnectionGeneration, ConnectionState, GapReason, Grant};
use crate::profile::{Profile, Subscription};
use crate::time::Timestamp;

pub(super) struct Supervisor {
    pub shared: Arc<Shared>,
    pub lane: usize,
    /// Unbounded, but a session has at most a few reports under way at a time.
    pub ops: mpsc::UnboundedSender<Op>,
}

/// How long a stopping session may take to send its last packets. Everything is
/// stored by then, so a dead network must not make the stop unclean.
const GOODBYE: Duration = Duration::from_secs(3);

/// How a connection ended.
enum Exit {
    Stopped,
    Failed {
        failure: Failure,
        reason: GapReason,
        at: Timestamp,
        /// It had been working long enough to start over with short delays.
        healthy: bool,
    },
}

/// When to connect next.
#[derive(Clone, Copy)]
enum Next {
    At(Instant),
    /// Someone disconnected the profile, and has to connect it again.
    OnRequest,
}

/// A request to disconnect that is being carried out.
struct Leaving {
    /// When it was asked for. From then on messages are not collected.
    at: Timestamp,
    reply: oneshot::Sender<()>,
}

impl Supervisor {
    pub async fn run(self, mut commands: mpsc::Receiver<Command>) {
        let id = &self.profile().id;
        let mut gate = self.shared.queue.gate();
        let mut backoff = Backoff::new(&self.shared.tuning);
        let mut next = Next::At(Instant::now());
        while let Some(epoch) = self.rest(&mut gate, &mut commands, &mut backoff, next).await {
            self.set_state(ConnectionState::Connecting);
            let mut session = Session::new(&self, epoch);
            let exit = session.run(&mut commands).await;
            if let Some(Leaving { at, reply }) = session.leaving.take() {
                self.hold(at);
                let _ = reply.send(());
                next = Next::OnRequest;
                continue;
            }
            let Exit::Failed { failure, reason, at, healthy } = exit else { break };
            let error = self.shared.profiles[self.lane].target.error(failure);
            warn!(profile = %id, code = %error.code(), "{}", error.message());
            self.shared.profiles[self.lane].update(|status| {
                status.reconnects += 1;
                status.last_error = Some(error);
            });
            self.set_offline(ConnectionState::Backoff);
            self.report(Op::Disconnected { lane: self.lane, reason, at });
            if healthy {
                backoff.reset();
            }
            next = Next::At(Instant::now() + backoff.next());
        }
        self.set_offline(ConnectionState::Stopped);
    }

    /// Wait, without a connection, until it is time for the next one. `None`
    /// when there will be none.
    async fn rest(
        &self,
        gate: &mut watch::Receiver<Gate>,
        commands: &mut mpsc::Receiver<Command>,
        backoff: &mut Backoff,
        mut next: Next,
    ) -> Option<u64> {
        loop {
            let state = *gate.borrow_and_update();
            let due = match (state, next) {
                (Gate::Draining | Gate::Drained, _) => return None,
                (Gate::Open(epoch), Next::At(due)) if due <= Instant::now() => return Some(epoch),
                (Gate::Open(_), Next::At(due)) => Some(due),
                (Gate::Halted, _) | (_, Next::OnRequest) => None,
            };
            tokio::select! {
                biased;
                changed = gate.changed() => {
                    if changed.is_err() {
                        return None;
                    }
                }
                Some(command) = commands.recv() => match command {
                    Command::Publish { reply, .. } => {
                        let _ = reply.send(Err(Unsent::NoConnection));
                    }
                    Command::Connect { reply } if !reply.is_closed() => {
                        backoff.reset();
                        next = Next::At(Instant::now());
                        let _ = reply.send(());
                    }
                    Command::Disconnect { reply } if !reply.is_closed() => {
                        if !matches!(next, Next::OnRequest) {
                            self.hold((self.shared.clock)());
                            next = Next::OnRequest;
                        }
                        let _ = reply.send(());
                    }
                    Command::Connect { .. } | Command::Disconnect { .. } => {}
                },
                () = sleep_until(due) => {}
            }
        }
    }

    /// Stay offline because someone asked for it, from `at` on.
    fn hold(&self, at: Timestamp) {
        info!(profile = %self.profile().id, "disconnected on request");
        self.report(Op::Disconnected { lane: self.lane, reason: GapReason::Disabled, at });
        self.shared.profiles[self.lane].update(|status| status.last_error = None);
        self.set_offline(ConnectionState::Stopped);
    }

    fn profile(&self) -> &Profile {
        &self.shared.profiles[self.lane].target.profile
    }

    fn set_state(&self, state: ConnectionState) {
        self.shared.profiles[self.lane].update(|status| status.state = state);
    }

    /// Without a connection there is no generation and nothing is granted.
    fn set_offline(&self, state: ConnectionState) {
        self.shared.profiles[self.lane].update(|status| {
            status.state = state;
            status.generation = None;
            for filter in &mut status.filters {
                filter.grant = Grant::Pending;
            }
        });
    }

    fn report(&self, op: Op) {
        // Without a writer the engine is gone, and so is whoever would read it.
        let _ = self.ops.send(op);
    }
}

/// What the writer has been asked to record.
enum Awaiting {
    Nothing,
    Generation(oneshot::Receiver<ConnectionGeneration>),
    /// The answers, by subscription, that become public once recorded.
    Answers(oneshot::Receiver<()>, Vec<(usize, Grant)>),
}

enum Recorded {
    Generation(ConnectionGeneration),
    Answers(Vec<(usize, Grant)>),
}

impl Awaiting {
    /// Never completes when there is nothing to wait for, or when the writer
    /// dropped the request, which it does only while halting or stopping.
    async fn recorded(&mut self) -> Recorded {
        let recorded = match self {
            Awaiting::Nothing => None,
            Awaiting::Generation(reply) => reply.await.ok().map(Recorded::Generation),
            Awaiting::Answers(reply, answers) => {
                reply.await.ok().map(|()| Recorded::Answers(std::mem::take(answers)))
            }
        };
        *self = Awaiting::Nothing;
        match recorded {
            Some(recorded) => recorded,
            None => std::future::pending().await,
        }
    }
}

struct Session<'a> {
    owner: &'a Supervisor,
    gate: watch::Receiver<Gate>,
    /// The gate this session was let through.
    epoch: u64,
    resumed: watch::Receiver<u64>,
    generation: Option<ConnectionGeneration>,
    /// The subscriptions asked for in the request under way.
    asked: Vec<usize>,
    grants: Vec<Grant>,
    accepts: Accepts,
    stopping: bool,
    leaving: Option<Leaving>,
    healthy_since: Option<Instant>,
    /// The connection, or an answer to a subscription, must arrive by then.
    answer_due: Option<Instant>,
    retry_due: Option<Instant>,
}

impl<'a> Session<'a> {
    fn new(owner: &'a Supervisor, epoch: u64) -> Self {
        Self {
            owner,
            gate: owner.shared.queue.gate(),
            epoch,
            resumed: owner.shared.resumed.subscribe(),
            generation: None,
            asked: Vec::new(),
            grants: vec![Grant::Pending; owner.profile().subscriptions.len()],
            accepts: Accepts::default(),
            stopping: false,
            leaving: None,
            healthy_since: None,
            answer_due: Some(Instant::now() + owner.shared.tuning.connect_timeout),
            retry_due: None,
        }
    }

    async fn run(&mut self, commands: &mut mpsc::Receiver<Command>) -> Exit {
        let tuning = &self.owner.shared.tuning;
        let target = &self.owner.shared.profiles[self.owner.lane].target;
        let Some((client, mut events)) = target.open(tuning.link()) else {
            return self.fail(ConnectionProblem::Protocol, GapReason::TransportOutage);
        };
        let mut awaiting = Awaiting::Nothing;
        let mut connected = false;
        // The gate may have moved since the supervisor looked at it.
        self.gate.mark_changed();
        loop {
            let mut next = pin!(events.next());
            // The network comes last, or a flood of messages would hide
            // everything else. Its future stays alive across the others.
            let event = loop {
                let due = [self.answer_due, self.retry_due].into_iter().flatten().min();
                tokio::select! {
                    biased;
                    _ = self.gate.changed() => {
                        if let Some(exit) = self.gate_moved(&client, connected) {
                            return exit;
                        }
                    }
                    _ = self.resumed.changed() => {
                        return self.fail(ConnectionProblem::Suspended, GapReason::TransportOutage);
                    }
                    () = client.overflowed() => {
                        return self.fail(ConnectionProblem::Overload, GapReason::Overload);
                    }
                    Some(command) = commands.recv(), if self.leaving.is_none() => {
                        if let Some(exit) = self.obey(command, &client, connected) {
                            return exit;
                        }
                    }
                    recorded = awaiting.recorded() => match recorded {
                        Recorded::Generation(_) if self.stopping => {}
                        Recorded::Generation(generation) => {
                            self.generation = Some(generation);
                            self.owner.shared.profiles[self.owner.lane].update(|status| {
                                status.generation = Some(generation);
                                status.state = ConnectionState::Subscribing;
                            });
                            let everything = (0..self.grants.len()).collect();
                            if !self.subscribe(&client, everything) {
                                return self.fail(ConnectionProblem::Closed, GapReason::TransportOutage);
                            }
                        }
                        Recorded::Answers(answers) => self.settle(answers),
                    },
                    () = sleep_until(due) => {
                        if self.stopping {
                            return Exit::Stopped;
                        }
                        if self.answer_due.is_some_and(|due| due <= Instant::now()) {
                            let problem = if connected {
                                ConnectionProblem::SubscribeTimeout
                            } else {
                                ConnectionProblem::Timeout
                            };
                            return self.fail(problem, GapReason::TransportOutage);
                        }
                        self.retry_due = None;
                        let refused = (0..self.grants.len())
                            .filter(|index| matches!(self.grants[*index], Grant::Refused { .. }))
                            .collect();
                        if !self.subscribe(&client, refused) {
                            return self.fail(ConnectionProblem::Closed, GapReason::TransportOutage);
                        }
                    }
                    event = &mut next => break event,
                }
            };
            match event {
                Ok(Event::Connected(accepts)) => {
                    connected = true;
                    self.accepts = accepts;
                    self.answer_due = None;
                    let (reply, generation) = oneshot::channel();
                    let subscriptions = &self.owner.profile().subscriptions;
                    self.owner.report(Op::Connected {
                        lane: self.owner.lane,
                        filters: subscriptions.iter().map(|wanted| wanted.filter.clone()).collect(),
                        at: self.now(),
                        reply,
                    });
                    awaiting = Awaiting::Generation(generation);
                }
                Ok(Event::Subscribed(grants)) => match self.answered(&grants) {
                    Some(waiting) => awaiting = waiting,
                    None => return self.fail(ConnectionProblem::Protocol, GapReason::TransportOutage),
                },
                Ok(Event::Published(_)) if self.stopping => {}
                Ok(Event::Published(publish)) => {
                    // Nothing was subscribed to before there was a generation.
                    let Some(generation) = self.generation else {
                        return self.lost(ConnectionProblem::Protocol.into(), GapReason::Malformed);
                    };
                    let profile = &self.owner.profile().id;
                    match self.owner.shared.queue.offer(self.owner.lane, profile, generation, publish) {
                        Offer::Accepted | Offer::Dropped | Offer::Closed => {}
                        Offer::Refused(at) => {
                            return self.fail_at(at, ConnectionProblem::Overload, GapReason::Overload);
                        }
                        Offer::Oversize { topic, at } => {
                            let gap = oversize(&topic, at);
                            self.owner.report(Op::Lost { lane: self.owner.lane, gap });
                            self.owner.shared.activity.oversize.fetch_add(1, Ordering::Relaxed);
                            return self.fail_at(at, ConnectionProblem::Oversize, GapReason::TransportOutage);
                        }
                    }
                }
                Ok(Event::Unusable) => {
                    return self.lost(ConnectionProblem::Protocol.into(), GapReason::Malformed);
                }
                Err(_) if self.stopping => return Exit::Stopped,
                Err(End::Closed) => {
                    return self.fail(ConnectionProblem::Closed, GapReason::TransportOutage);
                }
                Err(End::Failed { failure, loss: Some(reason) }) if connected => {
                    return self.lost(failure, reason);
                }
                Err(End::Failed { failure, .. }) => {
                    return self.fail(failure, GapReason::TransportOutage);
                }
            }
        }
    }

    fn now(&self) -> Timestamp {
        (self.owner.shared.clock)()
    }

    fn fail(&self, failure: impl Into<Failure>, reason: GapReason) -> Exit {
        self.fail_at(self.now(), failure, reason)
    }

    fn fail_at(&self, at: Timestamp, failure: impl Into<Failure>, reason: GapReason) -> Exit {
        let healthy_reset = self.owner.shared.tuning.healthy_reset;
        Exit::Failed {
            failure: failure.into(),
            reason,
            at,
            healthy: self.healthy_since.is_some_and(|since| since.elapsed() >= healthy_reset),
        }
    }

    /// Fail after receiving something that could not be read.
    fn lost(&self, failure: Failure, reason: GapReason) -> Exit {
        self.owner.report(Op::Lost { lane: self.owner.lane, gap: unseen(reason, self.now()) });
        self.fail(failure, GapReason::TransportOutage)
    }

    /// Carry out a command, unless whoever sent it has given up.
    fn obey(&mut self, command: Command, client: &Client, connected: bool) -> Option<Exit> {
        match command {
            Command::Publish { message, generation, reply } if !reply.is_closed() => {
                // If nobody hears the answer now, the outcome is recorded as
                // unknown, which it is.
                let _ = reply.send(self.publish(message, generation, client));
            }
            Command::Connect { reply } if !reply.is_closed() => {
                let _ = reply.send(());
            }
            Command::Disconnect { reply } if !reply.is_closed() => {
                self.leaving = Some(Leaving { at: self.now(), reply });
                if !connected || !client.close() {
                    return Some(Exit::Stopped);
                }
                self.stop();
                self.answer_due = Some(Instant::now() + GOODBYE);
            }
            _ => {}
        }
        None
    }

    fn publish(
        &self,
        message: Outgoing,
        generation: ConnectionGeneration,
        client: &Client,
    ) -> Result<Notice, Unsent> {
        if self.stopping || self.generation != Some(generation) {
            return Err(Unsent::NoConnection);
        }
        if let Some(reason_code) = self.accepts.refusal(&message) {
            return Err(Unsent::Refused { reason_code });
        }
        client.publish(message)
    }

    fn gate_moved(&mut self, client: &Client, connected: bool) -> Option<Exit> {
        let gate = *self.gate.borrow_and_update();
        match gate {
            Gate::Open(epoch) if epoch == self.epoch => return None,
            Gate::Open(_) | Gate::Halted => {}
            Gate::Draining | Gate::Drained if !connected => return Some(Exit::Stopped),
            // It is saying goodbye already.
            Gate::Draining | Gate::Drained if self.leaving.is_some() => return None,
            Gate::Draining => {
                self.stop();
                return None;
            }
            Gate::Drained => {
                self.stop();
                self.answer_due = Some(Instant::now() + GOODBYE);
                return (!client.close()).then_some(Exit::Stopped);
            }
        }
        Some(Exit::Failed {
            failure: ConnectionProblem::Storage.into(),
            reason: GapReason::StorageFailure,
            at: self.owner.shared.queue.halted_at(),
            healthy: true,
        })
    }

    /// Keep the connection only to finish sending acknowledgements.
    fn stop(&mut self) {
        self.stopping = true;
        self.answer_due = None;
        self.retry_due = None;
        self.owner.set_state(ConnectionState::Stopping);
    }

    fn subscribe(&mut self, client: &Client, wanted: Vec<usize>) -> bool {
        let all = &self.owner.profile().subscriptions;
        let filters: Vec<&Subscription> = wanted.iter().map(|index| &all[*index]).collect();
        self.asked = wanted;
        self.answer_due = Some(Instant::now() + self.owner.shared.tuning.subscribe_timeout);
        client.subscribe(&filters)
    }

    /// Have the broker's answers recorded. `None` when they do not fit what was
    /// asked.
    fn answered(&mut self, grants: &[Grant]) -> Option<Awaiting> {
        let asked = std::mem::take(&mut self.asked);
        if asked.is_empty() || asked.len() != grants.len() {
            return None;
        }
        self.answer_due = None;
        let all = &self.owner.profile().subscriptions;
        let answers = asked
            .iter()
            .zip(grants)
            .map(|(index, grant)| {
                let wanted = &all[*index];
                let granted = match grant {
                    Grant::Granted { qos } => Some(*qos),
                    _ => None,
                };
                (wanted.filter.clone(), wanted.qos, granted)
            })
            .collect();
        let (reply, recorded) = oneshot::channel();
        self.owner.report(Op::Subscribed { lane: self.owner.lane, answers, at: self.now(), reply });
        Some(Awaiting::Answers(recorded, asked.into_iter().zip(grants.iter().copied()).collect()))
    }

    /// Publish recorded answers, and plan to ask again for refused filters.
    fn settle(&mut self, answers: Vec<(usize, Grant)>) {
        for (index, grant) in answers {
            self.grants[index] = grant;
        }
        let wanted = &self.owner.profile().subscriptions;
        let accepted = self.grants.iter().any(|grant| matches!(grant, Grant::Granted { .. }));
        let satisfied = self.grants.iter().zip(wanted).all(|(grant, wanted)| {
            matches!(grant, Grant::Granted { qos } if *qos >= wanted.qos)
        });
        let refused = self.grants.iter().find_map(|grant| match grant {
            Grant::Refused { reason_code } => Some(*reason_code),
            _ => None,
        });
        if refused.is_some() && !self.stopping {
            self.retry_due = Some(Instant::now() + self.owner.shared.tuning.refused_retry);
        }
        if accepted {
            self.healthy_since.get_or_insert_with(Instant::now);
        }
        let profile = &self.owner.shared.profiles[self.owner.lane];
        let error = refused.map(|reason_code| profile.target.error(Failure::Rejected { reason_code }));
        let state = if satisfied { ConnectionState::Ready } else { ConnectionState::Degraded };
        info!(profile = %self.owner.profile().id, ?state, "subscriptions answered");
        profile.update(|status| {
            for (filter, grant) in status.filters.iter_mut().zip(&self.grants) {
                filter.grant = *grant;
            }
            status.last_error = error;
            if !self.stopping {
                status.state = state;
            }
        });
    }
}

async fn sleep_until(due: Option<Instant>) {
    match due {
        Some(due) => tokio::time::sleep_until(due).await,
        None => std::future::pending().await,
    }
}

/// Growing delays between attempts, each shortened by up to a quarter so that
/// profiles and collectors do not retry in step.
struct Backoff {
    first: Duration,
    longest: Duration,
    next: Duration,
}

impl Backoff {
    fn new(tuning: &Tuning) -> Self {
        Self { first: tuning.backoff, longest: tuning.backoff_max, next: tuning.backoff }
    }

    fn reset(&mut self) {
        self.next = self.first;
    }

    fn next(&mut self) -> Duration {
        let delay = self.next;
        self.next = (delay * 2).min(self.longest);
        // Every `RandomState` has its own random keys.
        let random = std::hash::RandomState::new().hash_one(()) % 1000;
        delay.mul_f64(1.0 - random as f64 / 4000.0).max(self.first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_double_to_a_limit_and_start_over_after_a_reset() {
        let tuning = Tuning::default();
        let mut backoff = Backoff::new(&tuning);
        for full in [1, 2, 4, 8, 16, 32, 60, 60] {
            let full = Duration::from_secs(full);
            let delay = backoff.next();
            assert!(delay <= full && delay >= full.mul_f64(0.75), "{delay:?} of {full:?}");
        }
        backoff.reset();
        assert_eq!(backoff.next(), Duration::from_secs(1));
    }
}
