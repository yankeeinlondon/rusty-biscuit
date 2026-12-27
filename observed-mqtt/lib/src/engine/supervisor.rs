//! Keeping one profile connected.
//!
//! Each enabled profile has one task, which holds at most one connection. The
//! task ends when the engine stops or when the profile is retired, because it
//! was disabled, removed, or given other settings. It never waits for the archive: it hands messages to the queue, reports changes as
//! [`Op`]s, and goes on polling while the writer answers.

use std::hash::BuildHasher as _;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::Instant;
use tracing::{info, warn};

use super::control::Command;
use super::ingest::{Gate, LaneKey, Offer, Op, oversize, unseen};
use super::{Phase, ProfileState, Shared, Tuning};
use crate::broker::{Accepts, Client, End, Event, Failure, Notice, Outgoing, Unsent};
use crate::error::ConnectionProblem;
use crate::model::{ConnectionGeneration, ConnectionState, Gap, GapReason, Grant};
use crate::profile::{Profile, Subscription};
use crate::time::Timestamp;

pub(super) struct Supervisor {
    pub shared: Arc<Shared>,
    pub state: Arc<ProfileState>,
    pub lane: LaneKey,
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

impl Supervisor {
    pub async fn run(self, mut commands: mpsc::Receiver<Command>) {
        let id = &self.profile().id;
        let mut gate = self.shared.queue.gate();
        let mut backoff = Backoff::new(&self.shared.tuning);
        let mut next = Instant::now();
        while let Some(epoch) = self.rest(&mut gate, &mut commands, &mut backoff, next).await {
            self.set_state(ConnectionState::Connecting);
            let exit = Session::new(&self, epoch).run(&mut commands).await;
            let Exit::Failed { failure, reason, at, healthy } = exit else { break };
            let error = self.state.target.error(failure);
            warn!(profile = %id, code = %error.code(), "{}", error.message());
            self.state.update(|status| {
                status.reconnects += 1;
                status.last_error = Some(error);
            });
            self.set_offline(ConnectionState::Backoff);
            self.report(Op::Disconnected { lane: self.lane, profile: id.clone(), reason, at });
            if healthy {
                backoff.reset();
            }
            next = Instant::now() + backoff.next();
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
        mut next: Instant,
    ) -> Option<u64> {
        let mut phase = self.state.phase.subscribe();
        loop {
            if *phase.borrow_and_update() != Phase::Active {
                return None;
            }
            let due = match *gate.borrow_and_update() {
                Gate::Draining | Gate::Drained => return None,
                Gate::Open(epoch) if next <= Instant::now() => return Some(epoch),
                Gate::Open(_) => Some(next),
                Gate::Halted => None,
            };
            tokio::select! {
                biased;
                changed = gate.changed() => {
                    if changed.is_err() {
                        return None;
                    }
                }
                // The sender lives in `self.state`.
                _ = phase.changed() => {}
                Some(command) = commands.recv() => match command {
                    Command::Publish { reply, .. } => {
                        let _ = reply.send(Err(Unsent::NoConnection));
                    }
                    Command::Retry => {
                        backoff.reset();
                        next = Instant::now();
                    }
                },
                () = sleep_until(due) => {}
            }
        }
    }

    fn profile(&self) -> &Profile {
        &self.state.target.profile
    }

    fn set_state(&self, state: ConnectionState) {
        self.state.update(|status| status.state = state);
    }

    /// Without a connection there is no generation and nothing is granted.
    fn set_offline(&self, state: ConnectionState) {
        self.state.update(|status| {
            status.state = state;
            status.generation = None;
            for filter in &mut status.filters {
                filter.grant = Grant::Pending;
            }
        });
    }

    fn report_loss(&self, gap: Gap) {
        self.report(Op::Lost { profile: self.profile().id.clone(), gap });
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
    phase: watch::Receiver<Phase>,
    /// The gate this session was let through.
    epoch: u64,
    resumed: watch::Receiver<u64>,
    generation: Option<ConnectionGeneration>,
    /// The subscriptions asked for in the request under way.
    asked: Vec<usize>,
    grants: Vec<Grant>,
    accepts: Accepts,
    /// Nothing is collected any more, and the connection is kept only to finish
    /// what was begun.
    stopping: bool,
    /// The connection is being closed.
    leaving: bool,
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
            phase: owner.state.phase.subscribe(),
            epoch,
            resumed: owner.shared.resumed.subscribe(),
            generation: None,
            asked: Vec::new(),
            grants: vec![Grant::Pending; owner.profile().subscriptions.len()],
            accepts: Accepts::default(),
            stopping: false,
            leaving: false,
            healthy_since: None,
            answer_due: Some(Instant::now() + owner.shared.tuning.connect_timeout),
            retry_due: None,
        }
    }

    async fn run(&mut self, commands: &mut mpsc::Receiver<Command>) -> Exit {
        let tuning = &self.owner.shared.tuning;
        let target = &self.owner.state.target;
        let Some((client, mut events)) = target.open(tuning.link()) else {
            return self.fail(ConnectionProblem::Protocol, GapReason::TransportOutage);
        };
        let mut awaiting = Awaiting::Nothing;
        let mut connected = false;
        // Either may have moved since the supervisor looked at it.
        self.gate.mark_changed();
        self.phase.mark_changed();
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
                    _ = self.phase.changed() => {
                        if let Some(exit) = self.phase_moved(&client, connected) {
                            return exit;
                        }
                    }
                    _ = self.resumed.changed() => {
                        return self.fail(ConnectionProblem::Suspended, GapReason::TransportOutage);
                    }
                    () = client.overflowed() => {
                        return self.fail(ConnectionProblem::Overload, GapReason::Overload);
                    }
                    Some(command) = commands.recv(), if !self.leaving => match command {
                        // It is trying already, or needs no other attempt.
                        Command::Retry => {}
                        Command::Publish { message, generation, reply } if !reply.is_closed() => {
                            // If nobody hears the answer now, the outcome is
                            // recorded as unknown, which it is.
                            let _ = reply.send(self.publish(message, generation, &client));
                        }
                        Command::Publish { .. } => {}
                    },
                    recorded = awaiting.recorded() => match recorded {
                        Recorded::Generation(_) if self.stopping => {}
                        Recorded::Generation(generation) => {
                            self.generation = Some(generation);
                            self.owner.state.update(|status| {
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
                        profile: self.owner.profile().id.clone(),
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
                    match self.owner.shared.queue.offer(self.owner.lane, generation, publish) {
                        Offer::Accepted | Offer::Dropped | Offer::Closed => {}
                        Offer::Refused(at) => {
                            return self.fail_at(at, ConnectionProblem::Overload, GapReason::Overload);
                        }
                        Offer::Oversize { topic, at } => {
                            self.owner.report_loss(oversize(&topic, at));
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
        self.owner.report_loss(unseen(reason, self.now()));
        self.fail(failure, GapReason::TransportOutage)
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
            Gate::Draining => return self.stop(connected),
            Gate::Drained => return self.leave(client, connected),
        }
        Some(Exit::Failed {
            failure: ConnectionProblem::Storage.into(),
            reason: GapReason::StorageFailure,
            at: self.owner.shared.queue.halted_at(),
            healthy: true,
        })
    }

    fn phase_moved(&mut self, client: &Client, connected: bool) -> Option<Exit> {
        let phase = *self.phase.borrow_and_update();
        match phase {
            Phase::Active => None,
            Phase::Retiring => self.stop(connected),
            Phase::Retired => self.leave(client, connected),
        }
    }

    /// Keep the connection only to finish sending acknowledgements and to learn
    /// what became of messages that were sent.
    fn stop(&mut self, connected: bool) -> Option<Exit> {
        if !connected {
            return Some(Exit::Stopped);
        }
        if !self.stopping {
            self.stopping = true;
            self.answer_due = None;
            self.retry_due = None;
            self.owner.set_state(ConnectionState::Stopping);
        }
        None
    }

    /// Close the connection after the packets that are under way.
    fn leave(&mut self, client: &Client, connected: bool) -> Option<Exit> {
        if self.leaving {
            return None;
        }
        if self.stop(connected).is_some() || !client.close() {
            return Some(Exit::Stopped);
        }
        self.leaving = true;
        self.answer_due = Some(Instant::now() + GOODBYE);
        None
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
        let profile = self.owner.profile().id.clone();
        self.owner.report(Op::Subscribed { profile, answers, at: self.now(), reply });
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
        let profile = &self.owner.state;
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
