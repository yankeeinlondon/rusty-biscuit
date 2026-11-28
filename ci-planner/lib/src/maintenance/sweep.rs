//! The `sweep` registration: `scripts/sweep.sh`, the Bash target-directory
//! sweep `just sweep` and the Linux sweep launcher run on macOS, Linux, and
//! WSL2, and its isolated fixture runner `scripts/sweep-tests.sh`.
//!
//! Native Windows runs the separate PowerShell sweep
//! (`scripts/windows-cargo-sweep.ps1`), which this suite does not cover, so
//! no environment here is `windows-latest`. Syntax is checked once on the
//! lint host; the behavior cases run under each Bash the script supports.

use super::{MaintenanceGate, MaintenanceSuite};

/// The behavior cases `scripts/sweep-tests.sh` dispatches, one result each.
pub const CASES: &[&str] = &[
    "configuration_invalid_floor",
    "configuration_overrides",
    "incremental_at_budget",
    "incremental_empty",
    "incremental_one_kind",
    "incremental_over_budget",
    "incremental_per_target",
    "orphan_cdpath_relative_root",
    "orphan_cdpath_relative_target",
    "other_passes_preserve_artifacts",
    "space_above_floor",
    "space_at_floor",
    "space_below_floor",
    "space_empty",
    "space_malformed",
    "space_query_failed",
];

pub const SWEEP: MaintenanceSuite = MaintenanceSuite {
    name: "sweep",
    owner: "repo-deps",
    record_path: "ci-planner/lib/src/maintenance/sweep.rs",
    scripts: &["scripts/sweep.sh", "scripts/sweep-tests.sh"],
    supporting: &[
        ".github/workflows/_package-ci.yml",
        ".github/workflows/_wsl-ci.yml",
        "ci-planner/lib/src/maintenance.rs",
        "just/ci-local.just",
        "scripts/Cargo.toml",
        "scripts/ci/companion_suites.py",
        "scripts/ci/completion.py",
    ],
    gates: &[
        MaintenanceGate {
            gate: "lint",
            recipe: "bash -n scripts/sweep.sh",
            environments: &["ubuntu-latest"],
            cases: &[],
        },
        MaintenanceGate {
            gate: "L1",
            recipe: "bash scripts/sweep-tests.sh",
            environments: &["ubuntu-latest", "macos-latest", "wsl2-ubuntu"],
            cases: CASES,
        },
    ],
};
