//! The `sweep` registration: `scripts/sweep.sh`, the launcher `just sweep`
//! and the schedulers run on macOS, Linux, and WSL2, the Python files that
//! hold its policy, and the runner for its tests, `scripts/sweep-tests.sh`.
//!
//! Native Windows runs the separate PowerShell sweep
//! (`scripts/windows-cargo-sweep.ps1`), which this suite does not cover, so
//! no environment here is `windows-latest`. Syntax is checked once on the
//! lint host. The cells install no Cargo, so the cases are only the test
//! groups that need none.

use super::{MaintenanceGate, MaintenanceSuite};

/// The test groups `scripts/sweep-tests.sh` dispatches, one result each.
pub const CASES: &[&str] = &[
    "estimate",
    "fingerprint_search",
    "launcher",
    "mirror_parent",
    "preflight",
    "remote_quoting",
    "worktree_list_shape",
];

pub const SWEEP: MaintenanceSuite = MaintenanceSuite {
    name: "sweep",
    owner: "repo-deps",
    record_path: "ci-planner/lib/src/maintenance/sweep.rs",
    scripts: &[
        "scripts/sweep.sh",
        "scripts/sweep-tests.sh",
        "scripts/sweep-host.sh",
        "scripts/sweep-report.py",
        "scripts/sweep_scope.py",
        "scripts/sweep-schedule.py",
        "scripts/test-sweep.py",
    ],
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
