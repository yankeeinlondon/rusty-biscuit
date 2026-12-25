//! The wait a `retry` or `resume` takes before its next attempt.
//!
//! The wait is cancellable through the invocation's cancellation path, which
//! sees both a user interrupt and a parent or sibling token
//! ([`claudine::composition::lifecycle::cancellation::requested`]). It checks
//! on entry, while it waits, and once more immediately before the loop
//! re-enters, so a cancelled run starts no further attempt.

use std::time::{Duration, Instant};

use claudine::composition::lifecycle::cancellation;

/// How long a pending wait sleeps between cancellation checks.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// How a recovery wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RecoveryWait {
    /// The delay passed (or was zero) and nothing cancelled the run.
    Elapsed,
    /// The invocation was cancelled before re-entry.
    Cancelled,
}

/// Wait `delay` before a recovery re-enters the loop.
///
/// A zero delay does not reach the waiter, but cancellation is still checked.
pub(super) fn wait_before_reentry(delay: Duration) -> RecoveryWait {
    if cancellation::requested() {
        return RecoveryWait::Cancelled;
    }
    if !delay.is_zero() {
        wait(delay);
    }
    if cancellation::requested() { RecoveryWait::Cancelled } else { RecoveryWait::Elapsed }
}

fn wait(delay: Duration) {
    #[cfg(test)]
    if test_waiter::run(delay) {
        return;
    }
    #[cfg(feature = "test-fixtures")]
    if scripted::run(delay) {
        return;
    }
    poll(delay);
}

/// Sleep in bounded slices measured from a monotonic start. No deadline is
/// built by adding `delay` to an instant: a saturated delay such as
/// [`Duration::MAX`] would overflow it.
fn poll(delay: Duration) {
    let started = Instant::now();
    while !cancellation::requested() {
        let Some(remaining) = delay.checked_sub(started.elapsed()).filter(|left| !left.is_zero()) else {
            return;
        };
        std::thread::sleep(remaining.min(POLL_INTERVAL));
    }
}

/// A per-thread replacement for the real wait, so unit tests can record the
/// requested delays, edit files, or request cancellation without sleeping.
#[cfg(test)]
pub(crate) mod test_waiter {
    use std::cell::RefCell;
    use std::time::Duration;

    type Waiter = Box<dyn FnMut(Duration)>;

    thread_local! {
        static WAITER: RefCell<Option<Waiter>> = const { RefCell::new(None) };
    }

    /// Removes the installed waiter when dropped.
    pub(crate) struct Installed(());

    impl Drop for Installed {
        fn drop(&mut self) {
            WAITER.with(|waiter| waiter.borrow_mut().take());
        }
    }

    /// Replace this thread's recovery waits with `waiter` until the returned
    /// value drops.
    pub(crate) fn install(waiter: impl FnMut(Duration) + 'static) -> Installed {
        WAITER.with(|slot| *slot.borrow_mut() = Some(Box::new(waiter)));
        Installed(())
    }

    /// Run the installed waiter, if any, and return whether one ran.
    pub(super) fn run(delay: Duration) -> bool {
        // Taken out for the call, so a waiter may itself reach code that
        // consults the slot.
        let Some(mut waiter) = WAITER.with(|slot| slot.borrow_mut().take()) else {
            return false;
        };
        waiter(delay);
        WAITER.with(|slot| {
            slot.borrow_mut().get_or_insert(waiter);
        });
        true
    }
}

/// Test seam, compiled only with the `test-fixtures` feature (never into a
/// default or installed build): with `CLAUDINE_TEST_RECOVERY_WAITS=<dir>` set,
/// each recovery wait appends its requested delay in milliseconds as one line
/// to `<dir>/waits.txt` and returns at once instead of waiting. When
/// `<dir>/wait-<n>.json` exists for the `n`th wait (1-based), the wait first
/// applies it: `{"write": [[path, contents], ...], "interrupt": true}` writes
/// each file and then marks a user interrupt, so a spawned test can change the
/// document or cancel the run while the wait is pending.
#[cfg(feature = "test-fixtures")]
mod scripted {
    use std::io::Write as _;
    use std::path::PathBuf;
    use std::time::Duration;

    pub(super) fn run(delay: Duration) -> bool {
        let Some(dir) = crate::request::snapshot().env().get("CLAUDINE_TEST_RECOVERY_WAITS") else {
            return false;
        };
        let dir = PathBuf::from(dir);
        let log = dir.join("waits.txt");
        let ordinal = std::fs::read_to_string(&log).map(|text| text.lines().count()).unwrap_or(0) + 1;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .expect("open the recovery wait log");
        writeln!(file, "{}", delay.as_millis()).expect("record the recovery wait");
        let Ok(script) = std::fs::read_to_string(dir.join(format!("wait-{ordinal}.json"))) else {
            return true;
        };
        let script: serde_json::Value =
            serde_json::from_str(&script).expect("a recovery wait script is JSON");
        for pair in script["write"].as_array().into_iter().flatten() {
            let (Some(path), Some(contents)) = (pair[0].as_str(), pair[1].as_str()) else {
                panic!("a recovery wait write is [path, contents]: {pair}");
            };
            std::fs::write(path, contents).expect("apply the recovery wait write");
        }
        if script["interrupt"].as_bool() == Some(true) {
            claudine::interrupt::mark_interrupted();
        }
        true
    }
}
