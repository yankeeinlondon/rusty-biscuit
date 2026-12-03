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
    #[cfg(any(test, feature = "test-fixtures"))]
    let fault = faults::next();
    #[cfg(any(test, feature = "test-fixtures"))]
    if fault == Some(SpawnFault::RefuseSpawn) {
        return Err(std::io::Error::other("injected spawn failure"));
    }
    let child = command.spawn()?;
    observation.record_spawn(&child);
    #[cfg(any(test, feature = "test-fixtures"))]
    if let Some(fault @ (SpawnFault::FailAfterPublish | SpawnFault::FailAfterExit)) = fault {
        let mut child = child;
        if fault == SpawnFault::FailAfterPublish {
            let _ = child.kill();
        }
        // Closing the pipes lets a child that waits on its input, or writes
        // more than a pipe holds, finish on its own.
        drop((child.stdin.take(), child.stdout.take(), child.stderr.take()));
        let _ = child.wait();
        return Err(std::io::Error::other("injected post-spawn setup failure"));
    }
    Ok(child)
}

/// A deterministic failure a test injects at [`spawn_observed`].
#[cfg(any(test, feature = "test-fixtures"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpawnFault {
    /// The next spawn proceeds normally (a placeholder in the queue).
    Pass,
    /// The next spawn fails before any child exists.
    RefuseSpawn,
    /// The next spawn succeeds and is recorded, then fails as protocol setup
    /// would, after killing the child.
    FailAfterPublish,
    /// As [`SpawnFault::FailAfterPublish`], but the child runs to its own exit
    /// first, so a fixture provider can record what it observed of itself.
    FailAfterExit,
}

/// The queue of injected spawn faults, one entry per spawn call.
///
/// Unit tests queue faults per thread with [`inject`]. A `test-fixtures`
/// build also reads `CLAUDINE_TEST_SPAWN_FAULTS` once per process, a comma
/// list of `pass`, `refuse`, `fail-after-publish`, and `fail-after-exit`
/// consumed in spawn order across threads, so CLI tests can fail a launch at
/// this boundary and observe the lifecycle events that follow.
#[cfg(any(test, feature = "test-fixtures"))]
pub(crate) mod faults {
    use std::collections::VecDeque;

    use super::SpawnFault;

    #[cfg(test)]
    thread_local! {
        static QUEUE: std::cell::RefCell<VecDeque<SpawnFault>> = const { std::cell::RefCell::new(VecDeque::new()) };
    }

    /// Queues `faults` for this thread's next spawn calls, in order.
    #[cfg(test)]
    pub(crate) fn inject(faults: &[SpawnFault]) {
        QUEUE.with(|queue| queue.borrow_mut().extend(faults.iter().copied()));
    }

    /// Takes this spawn's fault, if any.
    pub(super) fn next() -> Option<SpawnFault> {
        #[cfg(test)]
        if let Some(fault) = QUEUE.with(|queue| queue.borrow_mut().pop_front()) {
            return Some(fault);
        }
        #[cfg(feature = "test-fixtures")]
        {
            process_queue().lock().ok()?.pop_front()
        }
        #[cfg(not(feature = "test-fixtures"))]
        None
    }

    #[cfg(feature = "test-fixtures")]
    const SPAWN_FAULTS: &str = "CLAUDINE_TEST_SPAWN_FAULTS";

    #[cfg(feature = "test-fixtures")]
    fn process_queue() -> &'static std::sync::Mutex<VecDeque<SpawnFault>> {
        static QUEUE: std::sync::OnceLock<std::sync::Mutex<VecDeque<SpawnFault>>> = std::sync::OnceLock::new();
        QUEUE.get_or_init(|| {
            let spec = std::env::var(SPAWN_FAULTS).unwrap_or_default();
            let faults = spec
                .split(',')
                .map(str::trim)
                .filter(|token| !token.is_empty())
                .map(|token| match token {
                    "pass" => SpawnFault::Pass,
                    "refuse" => SpawnFault::RefuseSpawn,
                    "fail-after-publish" => SpawnFault::FailAfterPublish,
                    "fail-after-exit" => SpawnFault::FailAfterExit,
                    other => panic!("{SPAWN_FAULTS}: unknown fault `{other}`"),
                })
                .collect();
            std::sync::Mutex::new(faults)
        })
    }
}
