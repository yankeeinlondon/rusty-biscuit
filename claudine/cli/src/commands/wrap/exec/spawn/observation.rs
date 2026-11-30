//! What one launch observed of its provider children.
//!
//! Every provider spawn goes through [`spawn_observed`], which records the
//! child in the launch's [`SpawnObservation`] before any protocol setup that
//! could fail. The observation carries two facts that answer different
//! questions and are kept apart on purpose:
//!
//! - the attempt's visible child ID (`current.agent_pid`), held in the shared
//!   [`AttemptPid`] cell so the attempt's terminal events read it even when
//!   execution returns an error;
//! - whether any child started at all, which routes a later failure to
//!   `failure` rather than `blocked`. It stays set when a retained child is
//!   replaced by a fallback launch that then fails to spawn, although that
//!   leaves no child ID to expose.

use std::process::{Child, Command};

use claudine::invocation_context::AttemptPid;

/// One launch's record of its provider children.
#[derive(Debug, Default)]
pub(crate) struct SpawnObservation {
    attempt: AttemptPid,
    any_child_spawned: bool,
}

impl SpawnObservation {
    /// An observation publishing into `attempt`.
    pub(crate) fn new(attempt: AttemptPid) -> Self {
        Self {
            attempt,
            any_child_spawned: false,
        }
    }

    /// Records `child` as the attempt's visible child and returns its ID.
    pub(crate) fn record_spawn(&mut self, child: &Child) -> u32 {
        let pid = child.id();
        self.attempt.set(Some(pid));
        self.any_child_spawned = true;
        pid
    }

    /// Empties the visible child ID before a fallback launch replaces a
    /// retained child that never became ready. The sticky launch bit stays.
    pub(crate) fn clear_visible(&self) {
        self.attempt.set(None);
    }

    /// Whether any child of this launch started, including one a fallback
    /// replaced.
    pub(crate) fn any_child_spawned(&self) -> bool {
        self.any_child_spawned
    }
}

/// Spawns `command` and records the child in `observation`.
pub(crate) fn spawn_observed(command: &mut Command, observation: &mut SpawnObservation) -> std::io::Result<Child> {
    #[cfg(test)]
    if let Some(SpawnFault::RefuseSpawn) = faults::next() {
        return Err(std::io::Error::other("injected spawn failure"));
    }
    let child = command.spawn()?;
    observation.record_spawn(&child);
    #[cfg(test)]
    if let Some(SpawnFault::FailAfterPublish) = faults::next_after_publish() {
        let mut child = child;
        let _ = child.kill();
        let _ = child.wait();
        return Err(std::io::Error::other("injected post-spawn setup failure"));
    }
    Ok(child)
}

/// A deterministic failure a test injects at [`spawn_observed`].
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpawnFault {
    /// The next spawn proceeds normally (a placeholder in the queue).
    Pass,
    /// The next spawn fails before any child exists.
    RefuseSpawn,
    /// The next spawn succeeds and is recorded, then fails as protocol setup
    /// would, after killing the child.
    FailAfterPublish,
}

/// The per-thread queue of injected spawn faults, one entry per spawn call.
#[cfg(test)]
pub(crate) mod faults {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::SpawnFault;

    thread_local! {
        static QUEUE: RefCell<VecDeque<SpawnFault>> = const { RefCell::new(VecDeque::new()) };
        static PENDING_AFTER: RefCell<Option<SpawnFault>> = const { RefCell::new(None) };
    }

    /// Queues `faults` for this thread's next spawn calls, in order.
    pub(crate) fn inject(faults: &[SpawnFault]) {
        QUEUE.with(|queue| queue.borrow_mut().extend(faults.iter().copied()));
    }

    /// Takes this spawn's fault: a pre-spawn fault is returned, a
    /// post-publish fault is held for [`next_after_publish`].
    pub(super) fn next() -> Option<SpawnFault> {
        let fault = QUEUE.with(|queue| queue.borrow_mut().pop_front())?;
        match fault {
            SpawnFault::FailAfterPublish => {
                PENDING_AFTER.with(|pending| *pending.borrow_mut() = Some(fault));
                None
            }
            SpawnFault::Pass => None,
            other => Some(other),
        }
    }

    pub(super) fn next_after_publish() -> Option<SpawnFault> {
        PENDING_AFTER.with(|pending| pending.borrow_mut().take())
    }
}
