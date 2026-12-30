//! Performance SLA guard for repeated `wt list` runs.
//!
//! Builds the shared mixed multi-worktree fixture (several divergent branches
//! plus fast-forward and behind-only ones), lists it once, then measures the
//! `local_gather` stage of the runs that follow. No comparison is kept between
//! runs, so each one tries every divergent branch's merge again and must still
//! meet the bound. The bound is documented in
//! `worktree/docs/performance-testing.md` under "Ratified SLA Targets".

mod perf_support;

use std::time::Duration;

use perf_support::MixedFixture;
use serial_test::serial;

/// Best-of-5 repeated `local_gather` must stay under this bound: one
/// `git status` per worktree beside one `merge-tree` per divergent branch.
const WARM_LIST_GATHER_BOUND: Duration = Duration::from_millis(120);

#[test]
#[serial]
fn perf_repeated_list_gather_meets_sla() {
    let fixture = MixedFixture::new();
    fixture.warm_untracked_cache();
    fixture.list_gather_duration();

    let warm = (0..5)
        .map(|_| fixture.list_gather_duration())
        .min()
        .expect("at least one timed run");

    eprintln!("repeated `local_gather` (best of 5): {warm:.2?}");
    assert!(
        warm < WARM_LIST_GATHER_BOUND,
        "repeated `local_gather` best-of-5 was {warm:.2?}, exceeding the {WARM_LIST_GATHER_BOUND:.2?} SLA"
    );
}
