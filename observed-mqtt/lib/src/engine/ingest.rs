//! From the network to the archive: bounded queues and the one task that
//! writes.
//!
//! A session offers each message to the [`Queue`] and moves on; it never waits
//! for storage. The [`Writer`] takes batches from the queues, commits them, and
//! only then sends the acknowledgements that came with the messages. A message
//! holds its place in the budget until its fate is recorded.
//!
//! Every session has a lane of its own in the queue. When the session is retired,
//! its lane is closed first and removed only once the archive has everything
//! that was in it, so a later session never answers for it.
//!
//! Whatever is not stored is recorded as a gap by the same writer, so losses
//! and messages reach the archive in order.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::{Notify, mpsc, oneshot, watch};
use tokio::time::Instant;
use tracing::{info, warn};

use super::{Clock, Shared, control};
use crate::broker::{Ack, Publish};
use crate::config::{Limits, Storage};
use crate::control::receipt::{Conclusion, Intent};
use crate::error::{Error, ErrorCode, ErrorDetail, StorageProblem};
use crate::model::{ConnectionGeneration, Gap, GapReason, QueueStatus};
use crate::profile::{ProfileId, Qos};
use crate::store::{Delivery, Heartbeat, Store, Transition};
use crate::time::Timestamp;
use crate::topic::{TopicFilter, TopicName};

/// The most bytes that may wait in all queues together.
const MAX_QUEUED_BYTES: u64 = 128 * 1024 * 1024;

/// A batch is due at this much payload, however few messages carry it.
const BATCH_BYTES: u64 = 4 * 1024 * 1024;

/// Pruning steps in one attempt to recover from a full disk.
const RECOVERY_PRUNES: usize = 20;

/// Whether messages are being accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gate {
    /// The number changes whenever collection was halted in between, so a
    /// session that slept through a short halt still learns of it.
    Open(u64),
    /// The archive cannot be written.
    Halted,
    /// Shutting down: what was accepted is still being stored.
    Draining,
    /// Everything accepted is stored and its acknowledgements are queued.
    Drained,
}

/// What became of an offered message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Offer {
    /// It will be stored, or recorded as lost.
    Accepted,
    /// A QoS 0 message was dropped and counted.
    Dropped,
    /// There is no room for a QoS 1 message, received at this time. The caller
    /// must close the connection, since the message stays unacknowledged.
    Refused(Timestamp),
    /// A QoS 1 message was over a size limit. The caller must record the loss
    /// and close the connection, since the message stays unacknowledged.
    Oversize { topic: TopicName, at: Timestamp },
    /// The gate or the session's lane is closed.
    Closed,
}

pub(super) struct Queue {
    state: Mutex<State>,
    gate: watch::Sender<Gate>,
    /// Signaled when a lane may have become empty.
    settled: watch::Sender<()>,
    /// Signaled when the writer may have something to do sooner than it knows.
    work: Notify,
    limits: Limits,
    batch: Storage,
    clock: Clock,
}

/// Names the lane of one session. Never used again for another one.
pub(super) type LaneKey = u64;

struct State {
    lanes: BTreeMap<LaneKey, Lane>,
    next_key: LaneKey,
    /// The lane that the next batch starts with, or the first one after it.
    turn: LaneKey,
    /// Across all lanes, including what the writer has taken.
    bytes: u64,
    waiting: usize,
    waiting_payload: u64,
    open: bool,
    halts: u64,
    halted_at: Option<Timestamp>,
}

struct Lane {
    profile: ProfileId,
    /// The session is not being retired.
    open: bool,
    waiting: VecDeque<Item>,
    /// Including what the writer has taken but not finished.
    messages: usize,
    bytes: u64,
    drops: Option<Drops>,
}

impl Lane {
    fn is_settled(&self) -> bool {
        self.messages == 0 && self.drops.is_none()
    }
}

#[derive(Debug, Clone, Copy)]
struct Drops {
    since: Timestamp,
    count: u64,
    /// The gap is in the archive, still open.
    recorded: bool,
}

struct Item {
    lane: LaneKey,
    bytes: u64,
    queued: Instant,
    content: Content,
}

enum Content {
    /// With the acknowledgement of a QoS 1 message, to send once it is stored.
    Message(Delivery, Option<Ack>),
    /// A QoS 0 message over a size limit. Only the loss is recorded.
    Oversize { profile: ProfileId, topic: TopicName, at: Timestamp },
}

impl Item {
    fn payload(&self) -> u64 {
        match &self.content {
            Content::Message(delivery, _) => delivery.payload.len() as u64,
            Content::Oversize { .. } => 0,
        }
    }
}

impl Queue {
    pub fn new(limits: Limits, batch: Storage, clock: Clock) -> Self {
        let state = State {
            lanes: BTreeMap::new(),
            next_key: 0,
            turn: 0,
            bytes: 0,
            waiting: 0,
            waiting_payload: 0,
            open: true,
            halts: 0,
            halted_at: None,
        };
        Self {
            state: Mutex::new(state),
            gate: watch::Sender::new(Gate::Open(0)),
            settled: watch::Sender::new(()),
            work: Notify::new(),
            limits,
            batch,
            clock,
        }
    }

    pub fn gate(&self) -> watch::Receiver<Gate> {
        self.gate.subscribe()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Make a lane for a new session of `profile`.
    pub fn open_lane(&self, profile: ProfileId) -> LaneKey {
        let mut state = self.lock();
        let key = state.next_key;
        state.next_key += 1;
        let lane =
            Lane { profile, open: true, waiting: VecDeque::new(), messages: 0, bytes: 0, drops: None };
        state.lanes.insert(key, lane);
        key
    }

    /// Accept nothing more in a lane, and have the writer store what is in it
    /// without delay. Returns the moment that collection ended.
    pub fn close_lane(&self, key: LaneKey) -> Timestamp {
        let mut state = self.lock();
        if let Some(lane) = state.lanes.get_mut(&key) {
            lane.open = false;
        }
        self.work.notify_one();
        (self.clock)()
    }

    /// Wait until the fate of everything in a closed lane is recorded, and then
    /// remove the lane.
    pub async fn remove_lane(&self, key: LaneKey) {
        let mut settled = self.settled.subscribe();
        loop {
            {
                let mut state = self.lock();
                if state.lanes.get(&key).is_none_or(Lane::is_settled) {
                    state.lanes.remove(&key);
                    return;
                }
            }
            // The sender lives as long as `self`.
            let _ = settled.changed().await;
        }
    }

    /// Take responsibility for a message, if there is room.
    ///
    /// The receive time is read under the same lock that closes the gate, so a
    /// message stamped before a halt or a stop is always accepted.
    pub fn offer(
        &self,
        key: LaneKey,
        generation: ConnectionGeneration,
        publish: Publish,
    ) -> Offer {
        let mut state = self.lock();
        let is_open = state.open;
        let total = state.bytes;
        let Some(lane) = state.lanes.get_mut(&key).filter(|lane| is_open && lane.open) else {
            return Offer::Closed;
        };
        let at = (self.clock)();
        let topic_bytes = publish.topic.as_str().len() as u64;
        let fits = publish.payload.len() as u64 <= self.limits.message_bytes;
        let acknowledged = publish.ack.is_some();
        let qos = if acknowledged { Qos::AtLeastOnce } else { Qos::AtMostOnce };
        let (bytes, content) = match publish.properties {
            Some(properties) if fits => {
                let bytes = topic_bytes + publish.payload.len() as u64 + properties.size() as u64;
                let delivery = Delivery {
                    profile: lane.profile.clone(),
                    generation,
                    topic: publish.topic,
                    received_at: at,
                    qos,
                    retained: publish.retained,
                    dup: publish.dup,
                    payload: publish.payload,
                    properties,
                };
                (bytes, Content::Message(delivery, publish.ack))
            }
            _ if acknowledged => return Offer::Oversize { topic: publish.topic, at },
            _ => {
                let profile = lane.profile.clone();
                (topic_bytes, Content::Oversize { profile, topic: publish.topic, at })
            }
        };

        let room = lane.messages < self.limits.queue_messages as usize
            && lane.bytes + bytes <= self.limits.queue_bytes
            && total + bytes <= MAX_QUEUED_BYTES;
        if !room {
            if acknowledged {
                return Offer::Refused(at);
            }
            let drops = lane.drops.get_or_insert(Drops { since: at, count: 0, recorded: false });
            drops.count += 1;
            if drops.count == 1 {
                self.work.notify_one();
            }
            return Offer::Dropped;
        }

        let item = Item { lane: key, bytes, queued: Instant::now(), content };
        let payload = item.payload();
        lane.messages += 1;
        lane.bytes += bytes;
        lane.waiting.push_back(item);
        let was_due = self.is_full_batch(&state);
        let was_empty = state.waiting == 0;
        state.waiting += 1;
        state.waiting_payload += payload;
        state.bytes += bytes;
        if was_empty || (!was_due && self.is_full_batch(&state)) {
            self.work.notify_one();
        }
        Offer::Accepted
    }

    fn is_full_batch(&self, state: &State) -> bool {
        state.waiting >= self.batch.batch_messages as usize || state.waiting_payload >= BATCH_BYTES
    }

    /// When the next batch must be written: `None` with nothing waiting.
    fn due(&self) -> Option<Instant> {
        let state = self.lock();
        let waiting = || state.lanes.values().filter(|lane| !lane.waiting.is_empty());
        let oldest = waiting().filter_map(|lane| lane.waiting.front()).map(|item| item.queued).min()?;
        if self.is_full_batch(&state) || waiting().any(|lane| !lane.open) {
            return Some(oldest);
        }
        Some(oldest + Duration::from_millis(u64::from(self.batch.batch_ms)))
    }

    /// Remove the next batch, one message from each waiting lane in turn. Its
    /// messages keep their place in the budget until [`release`](Self::release).
    fn take(&self) -> Vec<Item> {
        let mut state = self.lock();
        let state = &mut *state;
        let (mut batch, mut payload) = (Vec::new(), 0);
        while batch.len() < self.batch.batch_messages as usize {
            let waits = |(_, lane): &(&LaneKey, &mut Lane)| !lane.waiting.is_empty();
            let later = state.lanes.range(state.turn..).find(|(_, lane)| !lane.waiting.is_empty());
            let from = later.map_or(0, |(key, _)| *key);
            let Some((key, lane)) = state.lanes.range_mut(from..).find(waits) else { break };
            let next = lane.waiting.front().map_or(0, Item::payload);
            if !batch.is_empty() && payload + next > BATCH_BYTES {
                break;
            }
            payload += next;
            batch.extend(lane.waiting.pop_front());
            state.turn = key + 1;
        }
        state.waiting -= batch.len();
        state.waiting_payload -= payload;
        batch
    }

    fn release(&self, held: &[(LaneKey, u64)]) {
        let mut state = self.lock();
        for (key, bytes) in held {
            state.bytes -= bytes;
            // A lane stays while anything of it is held.
            if let Some(lane) = state.lanes.get_mut(key) {
                lane.messages -= 1;
                lane.bytes -= bytes;
            }
        }
        self.settled.send_replace(());
    }

    pub fn status(&self) -> QueueStatus {
        let state = self.lock();
        let messages = state.lanes.values().map(|lane| lane.messages as u64).sum();
        QueueStatus { messages, bytes: state.bytes }
    }

    /// Stop accepting messages because the archive cannot be written.
    fn halt(&self) {
        let mut state = self.lock();
        if !state.open {
            return;
        }
        state.open = false;
        state.halts += 1;
        state.halted_at = Some((self.clock)());
        self.gate.send_replace(Gate::Halted);
    }

    fn reopen(&self) {
        let mut state = self.lock();
        if *self.gate.borrow() == Gate::Halted {
            state.open = true;
            self.gate.send_replace(Gate::Open(state.halts));
        }
    }

    /// When the latest halt began.
    pub fn halted_at(&self) -> Timestamp {
        self.lock().halted_at.unwrap_or_else(|| (self.clock)())
    }

    /// Stop accepting messages for good. Returns the moment that collection
    /// ended.
    pub fn drain(&self) -> Timestamp {
        let mut state = self.lock();
        state.open = false;
        let at = (self.clock)();
        self.gate.send_replace(Gate::Draining);
        self.work.notify_one();
        at
    }

    fn is_draining(&self) -> bool {
        matches!(*self.gate.borrow(), Gate::Draining | Gate::Drained)
    }
}

/// A change to the archive other than a message: what was being collected, which
/// sessions report in the order things happened, and what was changed on
/// request.
pub(super) enum Op {
    Connected {
        lane: LaneKey,
        profile: ProfileId,
        filters: Vec<TopicFilter>,
        at: Timestamp,
        reply: oneshot::Sender<ConnectionGeneration>,
    },
    Subscribed {
        profile: ProfileId,
        /// Each filter with the QoS asked for and the QoS granted.
        answers: Vec<(TopicFilter, Qos, Option<Qos>)>,
        at: Timestamp,
        reply: oneshot::Sender<()>,
    },
    Disconnected { lane: LaneKey, profile: ProfileId, reason: GapReason, at: Timestamp },
    Lost { profile: ProfileId, gap: Gap },
    /// Sessions have ended, and others are about to begin. Sent after the
    /// former have reported everything. Never tried again: the caller cannot
    /// go on without it.
    Transition { changes: Vec<Transition>, reply: oneshot::Sender<Result<(), Error>> },
    Audit(Audit),
}

/// The record of one requested change.
pub(super) enum Audit {
    /// Answered with whether the change may go ahead. Never tried again,
    /// because by then the caller has been told that it failed.
    Intent { intent: Intent, reply: oneshot::Sender<Result<(), Error>> },
    /// Kept until it is recorded, whether or not anyone still waits.
    Conclusion { conclusion: Conclusion, reply: oneshot::Sender<()> },
}

impl Op {
    /// Whoever asked is gone, and only they cared.
    fn is_abandoned(&self) -> bool {
        match self {
            Op::Connected { reply, .. } => reply.is_closed(),
            Op::Subscribed { reply, .. } => reply.is_closed(),
            Op::Audit(Audit::Intent { reply, .. }) => reply.is_closed(),
            _ => false,
        }
    }
}

/// A loss whose extent is known only roughly.
pub(super) fn unseen(reason: GapReason, at: Timestamp) -> Gap {
    Gap { filter: None, reason, start: at, end: Some(at), uncertain: true, lost_count: None }
}

/// The loss of one message that was over a size limit.
pub(super) fn oversize(topic: &TopicName, at: Timestamp) -> Gap {
    Gap {
        // `$share/x` is a topic, but no filter.
        filter: TopicFilter::new(topic.as_str()).ok(),
        uncertain: false,
        lost_count: Some(1),
        ..unseen(GapReason::Oversize, at)
    }
}

/// Messages taken from the queue whose fate is not yet recorded.
#[derive(Default)]
struct Batch {
    messages: Vec<Delivery>,
    oversize: VecDeque<(ProfileId, Gap)>,
    /// Of `messages`, in the order received.
    acks: Vec<Ack>,
    held: Vec<(LaneKey, u64)>,
}

/// The owner of the archive.
pub(super) struct Writer {
    store: Store,
    shared: Arc<Shared>,
    ops: mpsc::UnboundedReceiver<Op>,
    ops_open: bool,
    pending: VecDeque<Op>,
    batch: Batch,
    halted: Option<Halted>,
    heartbeat_due: Instant,
    prune_due: Instant,
}

struct Halted {
    low_space: bool,
    delay: Duration,
}

impl Writer {
    pub fn new(store: Store, shared: Arc<Shared>, ops: mpsc::UnboundedReceiver<Op>) -> Self {
        let now = Instant::now();
        Self {
            heartbeat_due: now + shared.tuning.heartbeat,
            prune_due: now,
            store,
            shared,
            ops,
            ops_open: true,
            pending: VecDeque::new(),
            batch: Batch::default(),
            halted: None,
        }
    }

    /// Write until the queue is drained, then record a clean stop at the time
    /// that `stopped` gives.
    pub async fn run(mut self, stopped: oneshot::Receiver<Timestamp>) -> Result<(), Error> {
        loop {
            match self.turn().await {
                Ok(()) => {
                    if self.halted.take().is_some() {
                        info!("the archive can be written again");
                        self.shared.set_fault(None);
                        self.store.reader().set_blind(None);
                        self.shared.queue.reopen();
                    } else if self.shared.queue.is_draining() && self.is_idle() {
                        break;
                    }
                }
                Err(error) => self.halt(error),
            }
            self.wait().await;
        }
        self.shared.queue.gate.send_replace(Gate::Drained);
        // The sessions now finish sending acknowledgements, and may still
        // report that they lost their connection before the stop.
        while let Some(op) = self.ops.recv().await {
            self.pending.push_back(op);
            self.apply_ops().await?;
        }
        let at = stopped.await.unwrap_or_else(|_| (self.shared.clock)());
        self.store.close(at).await
    }

    fn is_idle(&mut self) -> bool {
        while let Ok(op) = self.ops.try_recv() {
            self.pending.push_back(op);
        }
        let settled = self.shared.queue.lock().lanes.values().all(|lane| lane.drops.is_none());
        settled && self.pending.is_empty() && self.shared.queue.due().is_none()
    }

    fn halt(&mut self, error: Error) {
        let tuning = &self.shared.tuning;
        let delay = self.halted.as_ref().map_or(tuning.storage_retry, |halted| {
            (halted.delay * 2).min(tuning.storage_retry_max)
        });
        if self.halted.is_none() {
            warn!(code = %error.code(), "the archive cannot be written; collection is halted");
        }
        self.refuse_changes(&error);
        self.halted = Some(Halted { low_space: error.code() == ErrorCode::StorageLowSpace, delay });
        self.shared.set_fault(Some(error));
        self.shared.queue.halt();
        self.store.reader().set_blind(Some(self.shared.queue.halted_at()));
    }

    /// A change must not go ahead later, when nobody expects it any more.
    fn refuse_changes(&mut self, error: &Error) {
        while let Ok(op) = self.ops.try_recv() {
            self.pending.push_back(op);
        }
        for op in std::mem::take(&mut self.pending) {
            match op {
                Op::Audit(Audit::Intent { reply, .. }) => {
                    let _ = reply.send(Err(error.clone()));
                }
                Op::Transition { reply, .. } => {
                    let _ = reply.send(Err(error.clone()));
                }
                op => self.pending.push_back(op),
            }
        }
    }

    /// Do everything that is due. An error leaves the unfinished work in place
    /// for the next turn.
    async fn turn(&mut self) -> Result<(), Error> {
        let now = (self.shared.clock)();
        if let Some(halted) = &self.halted {
            if halted.low_space {
                for _ in 0..RECOVERY_PRUNES {
                    if !self.store.prune(now).await?.more {
                        break;
                    }
                }
                self.store.reclaim().await?;
            }
            self.heartbeat(now).await?;
        }
        self.apply_ops().await?;
        self.record_drops().await?;
        // Messages need more room than the record of who was listening.
        if self.halted.is_some() {
            self.store.check_space()?;
        }

        let flush = self.halted.is_some()
            || self.shared.queue.is_draining()
            || self.shared.queue.due().is_some_and(|due| due <= Instant::now());
        if self.batch.held.is_empty() && flush {
            self.batch = self.take();
        }
        self.store_batch().await?;

        if Instant::now() >= self.heartbeat_due {
            self.heartbeat(now).await?;
        }
        // One step at a time, so that messages never wait for a long cleanup.
        if Instant::now() >= self.prune_due && !self.store.prune(now).await?.more {
            self.prune_due = Instant::now() + self.shared.tuning.prune;
            self.store.reclaim().await?;
        }
        Ok(())
    }

    async fn heartbeat(&mut self, now: Timestamp) -> Result<(), Error> {
        let found = self.store.heartbeat(now).await?;
        self.heartbeat_due = Instant::now() + self.shared.tuning.heartbeat;
        if found == Heartbeat::Suspended {
            warn!("collection was suspended; every connection will be renewed");
            self.shared.resumed.send_modify(|times| *times += 1);
        }
        Ok(())
    }

    async fn apply_ops(&mut self) -> Result<(), Error> {
        while let Ok(op) = self.ops.try_recv() {
            self.pending.push_back(op);
        }
        while let Some(op) = self.pending.front() {
            if op.is_abandoned() {
                self.pending.pop_front();
                continue;
            }
            match op {
                Op::Connected { lane, profile, filters, at, .. } => {
                    // The archive ends a profile's open gaps when its connection
                    // changes, so the count has to be there first.
                    close_drops(&mut self.store, &self.shared, *lane).await?;
                    let generation = self.store.connected(profile, filters, *at).await?;
                    if let Some(Op::Connected { reply, .. }) = self.pending.pop_front() {
                        // A session that is gone needs no answer.
                        let _ = reply.send(generation);
                    }
                }
                Op::Subscribed { profile, answers, at, .. } => {
                    for (filter, requested, granted) in answers {
                        self.store.subscribed(profile, filter, *requested, *granted, *at).await?;
                    }
                    if let Some(Op::Subscribed { reply, .. }) = self.pending.pop_front() {
                        let _ = reply.send(());
                    }
                }
                Op::Disconnected { lane, profile, reason, at } => {
                    close_drops(&mut self.store, &self.shared, *lane).await?;
                    self.store.disconnected(profile, *reason, *at).await?;
                    self.pending.pop_front();
                }
                Op::Lost { profile, gap } => {
                    self.store.record_gap(profile, gap).await?;
                    self.pending.pop_front();
                }
                Op::Transition { .. } | Op::Audit(_) => self.answer_next().await?,
            }
        }
        Ok(())
    }

    /// Record the next entry, which is one that is answered even when it fails.
    async fn answer_next(&mut self) -> Result<(), Error> {
        match self.pending.pop_front() {
            Some(Op::Transition { changes, reply }) => {
                let recorded = self.store.transition(&changes).await;
                let _ = reply.send(recorded.clone());
                recorded
            }
            Some(Op::Audit(Audit::Intent { intent, reply })) => {
                let recorded = match self.store.check_space() {
                    Ok(()) => self.store.record_intent(&intent).await,
                    // Not a failure yet: the messages decide when to halt.
                    Err(error) => {
                        let _ = reply.send(Err(error));
                        return Ok(());
                    }
                };
                let answer = match &recorded {
                    Ok(true) => Ok(()),
                    Ok(false) => Err(control::used()),
                    Err(error) => Err(error.clone()),
                };
                let _ = reply.send(answer);
                recorded.map(drop)
            }
            Some(Op::Audit(Audit::Conclusion { conclusion, reply })) => {
                if let Err(error) = self.store.record_conclusion(&conclusion).await {
                    self.pending.push_front(Op::Audit(Audit::Conclusion { conclusion, reply }));
                    return Err(error);
                }
                let _ = reply.send(());
                Ok(())
            }
            other => {
                self.pending.extend(other);
                Ok(())
            }
        }
    }

    /// Record new drops at once, and their number when the queue has room.
    async fn record_drops(&mut self) -> Result<(), Error> {
        let limits = &self.shared.queue.limits;
        let dropped: Vec<_> = {
            let state = self.shared.queue.lock();
            let dropped = state.lanes.iter().filter_map(|(key, lane)| {
                let relieved = lane.messages <= limits.queue_messages as usize / 2
                    && lane.bytes <= limits.queue_bytes / 2;
                Some((*key, lane.profile.clone(), lane.drops?, relieved))
            });
            dropped.collect()
        };
        for (key, profile, drops, relieved) in dropped {
            if !drops.recorded {
                open_drops(&mut self.store, &self.shared, key, &profile, drops).await?;
            }
            if relieved {
                close_drops(&mut self.store, &self.shared, key).await?;
            }
        }
        Ok(())
    }

    fn take(&self) -> Batch {
        let mut batch = Batch::default();
        for item in self.shared.queue.take() {
            batch.held.push((item.lane, item.bytes));
            match item.content {
                Content::Message(delivery, ack) => {
                    batch.messages.push(delivery);
                    batch.acks.extend(ack);
                }
                Content::Oversize { profile, topic, at } => {
                    batch.oversize.push_back((profile, oversize(&topic, at)));
                }
            }
        }
        batch
    }

    async fn store_batch(&mut self) -> Result<(), Error> {
        if !self.batch.messages.is_empty() {
            let started = Instant::now();
            let stored = self.store.append(&self.batch.messages).await;
            match stored {
                Ok(ids) => {
                    let activity = &self.shared.activity;
                    let took = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
                    activity.commit_micros.store(took, Ordering::Relaxed);
                    activity.stored.fetch_add(ids.len() as u64, Ordering::Relaxed);
                    let mut newest = BTreeMap::new();
                    for (delivery, id) in self.batch.messages.iter().zip(ids) {
                        newest.insert(&delivery.profile, id.get());
                    }
                    self.shared.committed(&newest);
                    self.batch.messages.clear();
                }
                Err(error) => {
                    if !error.retryable() {
                        self.give_up(&error);
                    }
                    return Err(error);
                }
            }
        }
        while let Some((profile, gap)) = self.batch.oversize.front() {
            self.store.record_gap(profile, gap).await?;
            self.batch.oversize.pop_front();
            self.shared.activity.oversize.fetch_add(1, Ordering::Relaxed);
        }
        let batch = std::mem::take(&mut self.batch);
        for ack in batch.acks {
            ack.send();
        }
        self.shared.queue.release(&batch.held);
        Ok(())
    }

    /// Replace messages that cannot be stored, or that may already have been,
    /// with the record of their loss. They stay unacknowledged.
    fn give_up(&mut self, error: &Error) {
        let unknown = matches!(
            error.detail(),
            Some(ErrorDetail::Storage { problem: StorageProblem::OutcomeUnknown, .. })
        );
        let mut losses: BTreeMap<ProfileId, (Timestamp, Timestamp, u64)> = BTreeMap::new();
        for delivery in self.batch.messages.drain(..) {
            let at = delivery.received_at;
            let loss = losses.entry(delivery.profile).or_insert((at, at, 0));
            *loss = (loss.0.min(at), loss.1.max(at), loss.2 + 1);
        }
        for (profile, (start, end, count)) in losses {
            let gap = Gap {
                filter: None,
                reason: GapReason::StorageFailure,
                start,
                end: Some(end),
                uncertain: unknown,
                lost_count: (!unknown).then_some(count),
            };
            self.pending.push_back(Op::Lost { profile, gap });
        }
        self.batch.acks.clear();
    }

    /// Wait until something may be due.
    async fn wait(&mut self) {
        let now = Instant::now();
        let queue = &self.shared.queue;
        let until = match &self.halted {
            Some(halted) => now + halted.delay,
            None => {
                let has_drops = queue.lock().lanes.values().any(|lane| lane.drops.is_some());
                let relief = has_drops.then(|| now + self.shared.tuning.relief);
                let due = [queue.due(), relief, Some(self.heartbeat_due), Some(self.prune_due)];
                due.into_iter().flatten().min().unwrap_or(now)
            }
        };
        if self.halted.is_some() {
            return tokio::time::sleep_until(until).await;
        }
        tokio::select! {
            op = self.ops.recv(), if self.ops_open => match op {
                Some(op) => self.pending.push_back(op),
                None => self.ops_open = false,
            },
            () = queue.work.notified() => {}
            () = tokio::time::sleep_until(until) => {}
        }
    }
}

async fn open_drops(
    store: &mut Store,
    shared: &Shared,
    key: LaneKey,
    profile: &ProfileId,
    drops: Drops,
) -> Result<(), Error> {
    let gap = Gap { end: None, uncertain: false, ..unseen(GapReason::Overload, drops.since) };
    store.record_gap(profile, &gap).await?;
    if let Some(lane) = shared.queue.lock().lanes.get_mut(&key)
        && let Some(drops) = &mut lane.drops
    {
        drops.recorded = true;
    }
    Ok(())
}

async fn close_drops(store: &mut Store, shared: &Shared, key: LaneKey) -> Result<(), Error> {
    let found = shared.queue.lock().lanes.get(&key).map(|lane| (lane.profile.clone(), lane.drops));
    let Some((profile, Some(drops))) = found else { return Ok(()) };
    if !drops.recorded {
        open_drops(store, shared, key, &profile, drops).await?;
    }
    let at = (shared.clock)();
    store.close_gap(&profile, None, GapReason::Overload, at, Some(drops.count)).await?;
    warn!(%profile, lost = drops.count, "messages were dropped because the queue was full");
    if let Some(lane) = shared.queue.lock().lanes.get_mut(&key) {
        // More may have been dropped since the count was read.
        lane.drops = lane
            .drops
            .filter(|current| current.count > drops.count)
            .map(|current| Drops { since: at, count: current.count - drops.count, recorded: false });
    }
    shared.queue.settled.send_replace(());
    Ok(())
}
