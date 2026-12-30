//! Performance SLA guard for the first `wt list` in a repository.
//!
//! Every store `wt` keeps is deleted before each timed run. The fixture is
//! deliberately mixed (divergent, fast-forward, and behind-only branches), and
//! the measured stage is `local_gather`, not the full command. The ratified
//! bound is documented in `worktree/docs/performance-testing.md` under
//! "Ratified SLA Targets".

mod perf_support;

use std::time::Duration;

use perf_support::MixedFixture;
use serial_test::serial;

/// Best-of-5 `local_gather` with empty stores must stay under this bound.
const COLD_LIST_GATHER_BOUND: Duration = Duration::from_millis(300);

#[test]
#[serial]
fn perf_first_list_gather_meets_sla() {
    let fixture = MixedFixture::new();
    fixture.warm_untracked_cache();

    let cold = (0..5)
        .map(|_| {
            fixture.clear_stores();
            fixture.list_gather_duration()
        })
        .min()
        .expect("at least one timed run");

    eprintln!("first-run `local_gather` (best of 5): {cold:.2?}");
    assert!(
        cold < COLD_LIST_GATHER_BOUND,
        "first-run `local_gather` best-of-5 was {cold:.2?}, exceeding the {COLD_LIST_GATHER_BOUND:.2?} SLA"
    );
}
