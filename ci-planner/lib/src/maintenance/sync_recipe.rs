//! The `sync-recipe` registration: `scripts/sync-recipe.sh`, which
//! `just sync-recipe` runs to copy one recipe into every justfile that has
//! it. Nothing in CI runs or tests it, so its one check is that it parses.

use super::{MaintenanceGate, MaintenanceSuite};

pub const SYNC_RECIPE: MaintenanceSuite = MaintenanceSuite {
    name: "sync-recipe",
    owner: "repo-deps",
    record_path: "ci-planner/lib/src/maintenance/sync_recipe.rs",
    scripts: &["scripts/sync-recipe.sh"],
    supporting: &[
        ".github/workflows/_package-ci.yml",
        "ci-planner/lib/src/maintenance.rs",
        "just/ci-local.just",
        "scripts/Cargo.toml",
        "scripts/ci/companion_suites.py",
        "scripts/ci/completion.py",
    ],
    gates: &[MaintenanceGate {
        gate: "lint",
        recipe: "bash -n scripts/sync-recipe.sh",
        environments: &["ubuntu-latest"],
        cases: &[],
    }],
};
