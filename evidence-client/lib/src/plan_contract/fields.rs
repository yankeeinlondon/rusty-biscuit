//! The resolved-plan field tables and vocabularies of `scripts/ci/schema.py`.
//!
//! Each table is `(name, required)` in the Python dict's insertion order,
//! which is the order missing-field problems are reported in. The L1 suite
//! asserts every table against `.github/ci/schemas/contract.json`, the
//! artifact `schema.contract()` dumps, so these cannot drift from the Python.

/// A field table: `(name, required)` in report order.
pub type Fields = &'static [(&'static str, bool)];

pub const ENVIRONMENTS: &[&str] = &["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"];
pub const EVENTS: &[&str] = &["pull_request", "push", "schedule", "workflow_dispatch"];
pub const GATES: &[&str] = &["lint", "check", "L1", "L2", "browser"];
pub const BUILD_GATES: &[&str] = &["L1", "L2", "browser"];
/// The gates a `companions_only` cell may have: lint (no Clippy) and L1 (no
/// Cargo build or tests).
pub const MAINTENANCE_COMPANION_GATES: &[&str] = &["lint", "L1"];
/// A maintenance attachment's members (`companions[].maintenance`): the
/// sorted inputs its result is bound to and the sorted cases it reports.
pub const MAINTENANCE_ATTACHMENT_FIELDS: Fields = &[("cases", true), ("inputs", true)];
/// The members only the maintenance generations (12 and later) define, by the
/// record that carries them (`schema.MAINTENANCE_PLAN_SHAPES`).
/// `companions_only` is new only on an L1 cell or row; a companion-only lint
/// cell is as old as version 7.
pub const MAINTENANCE_PLAN_SHAPES: &[(&str, &[&str])] = &[
    ("cell", &["companions_only", "cargo_gap"]),
    ("companion", &["maintenance"]),
    ("reporting_coverage", &["companions_only", "cargo_gap"]),
    ("coverage_anchor", &["component_coverage"]),
    ("coverage_required_cell", &["components"]),
];
/// The members only the change-aware generations (14 and 15) define, by the
/// record that carries them (`schema.REFINED_PLAN_SHAPES`).
pub const REFINED_PLAN_SHAPES: &[(&str, &[&str])] = &[
    ("document", &["reductions", "reduced_packages", "restored", "lint_suppliers"]),
    ("package", &["input_exclusions", "input_additions"]),
    ("cell", &["filter_kind", "selectors", "native_lint", "clippy_evidence"]),
    ("cell_evidence", &["supplied_by"]),
    ("reporting_coverage", &["filter_kind", "selectors"]),
];
/// Why a cell is filtered: its tests read a changed file, or compile one.
pub const FILTER_KINDS: &[&str] = &["test-input", "test-code"];
/// The environment and gate a plan may carry a `test-input` filter for
/// (`schema.TEST_INPUT_CELL`).
pub const TEST_INPUT_CELL: (&str, &str) = ("ubuntu-latest", "L1");
pub const SELECTOR_MATCHES: &[&str] = &["exact", "family", "binary"];
pub const REDUCTION_STATES: &[&str] = &["filtered", "omitted"];
/// The environments whose local lint can stand for Linux lint.
pub const NATIVE_LINT_ENVIRONMENTS: &[&str] = &["macos-latest", "windows-latest"];
pub const NATIVE_LINT_STATES: &[&str] = &["eligible", "refused"];
pub const TARGET_KINDS: &[&str] = &["lib", "bin", "test", "example", "bench"];
pub const EXECUTIONS: &[&str] = &["execute", "reuse", "omit"];
pub const ORIGINS: &[&str] = &["ci", "local", "prior-local", "none"];
pub const CELL_STATES: &[&str] = &["pending", "reused", "accepted-gap", "prohibited", "known-failure"];
pub const EXECUTION_PATHS: &[&str] = &["rows"];
pub const ROW_FIELDS: &[&str] = &["package", "gate", "environment", "runner"];
pub const ROW_SET_NAMES: &[&str] = &["test", "check", "lint", "wsl"];
pub const CI_PROFILE: &str = "ci";
pub const CHANGE_BUCKETS: &[&str] = &["configuration", "documentation", "source", "other"];
pub const CHANGE_CLASSES: &[&str] = &["full", "package", "documentation"];
pub const ANCHOR_MODES: &[&str] = &["incremental", "full"];
pub const ANCHOR_SOURCE_KINDS: &[&str] = &["nightly-certified", "nightly-legacy", "none"];
pub const ANCHOR_REASONS: &[&str] = &[
    "bootstrap-no-run",
    "api-failure",
    "search-exhausted",
    "policy-uncertified",
    "no-qualifying-ancestor",
    "certified-ancestor",
    "legacy-wsl2-ancestor",
];

/// The `(mode, source.kind)` each anchor reason implies.
pub const ANCHOR_REASON_SHAPES: &[(&str, (&str, &str))] = &[
    ("bootstrap-no-run", ("full", "none")),
    ("api-failure", ("full", "none")),
    ("search-exhausted", ("full", "none")),
    ("policy-uncertified", ("full", "none")),
    ("no-qualifying-ancestor", ("full", "none")),
    ("certified-ancestor", ("incremental", "nightly-certified")),
    ("legacy-wsl2-ancestor", ("incremental", "nightly-legacy")),
];

pub const ANCHOR_SOURCE_DIGESTS: &[&str] = &["certification_sha256", "plan_sha256"];
pub const ANCHOR_INPUT_SCHEMA_VERSION: u32 = 1;
pub const REPORTING_MODES: &[&str] = &["native-or-archive", "archive", "native"];
pub const FRESH_OUTPUT_PACKAGE: &str = "schematic-gen";
pub const BLOCKING_KINDS: &[&str] = &["failure", "conflict"];
pub const BLOCKING_EVIDENCE_FIELDS: &[&str] = &["kind", "reason", "references"];
pub const BLOCKING_REFERENCE_FIELDS: &[&str] = &["identifier", "source"];

/// The reasons each `release_comparison` outcome admits, in outcome order.
pub const RELEASE_COMPARISON_REASONS: &[(&str, &[&str])] = &[
    ("conforming", &["verified"]),
    ("rejected", &["guard-rejected", "package-selection", "changelog-input"]),
    (
        "unavailable",
        &[
            "record-missing",
            "record-invalid",
            "association-mismatch",
            "stale-base",
            "tree-mismatch",
            "comparison-unavailable",
        ],
    ),
];

pub const RESOLVED_PLAN_FIELDS: Fields = &[
    ("schema_version", true),
    ("base", true),
    ("head", true),
    ("change_class", true),
    ("change_inventory", true),
    ("full_scope", true),
    ("full_scope_gates", true),
    ("areas", true),
    ("packages", true),
    ("source_packages", true),
    ("reverse_dependencies", true),
    ("environments", true),
    ("cells", true),
    ("builds", true),
    ("accepted_evidence", true),
    ("skip_policy", true),
    ("rows", false),
    ("evidence_rejections", false),
    ("policy_gaps", true),
    ("prohibited_cells", true),
    ("job_estimate", true),
    ("preflight_os", true),
    ("preflight_reason", true),
    ("flags", true),
    ("event", false),
    ("rust_toolchain", false),
    ("deferred_environments", false),
    ("proven_environments", false),
    ("producing_environments", false),
    ("coverage_anchors", false),
    ("release_scope", false),
    ("release_comparison", false),
];

pub const REPORTING_PLAN_FIELDS: Fields = &[
    ("reporting_environments", true),
    ("reporting_requirements", true),
    ("fresh_output_guards", true),
];

/// The document fields the change-aware generations add.
pub const REFINED_PLAN_FIELDS: Fields =
    &[("reductions", true), ("reduced_packages", true), ("restored", false), ("lint_suppliers", false)];

pub const SELECTOR_FIELDS: Fields = &[("binary_id", true), ("match", true), ("test", false)];

pub const REDUCTION_FIELDS: Fields = &[
    ("package", true),
    ("environment", true),
    ("gate", true),
    ("state", true),
    ("reasons", true),
];

pub const NATIVE_LINT_FIELDS: Fields = &[("state", true), ("reason", false)];

pub const HISTORICAL_PLAN_FIELDS: Fields = &[("archive_guard", true)];

pub const RELEASE_COMPARISON_FIELDS: Fields = &[
    ("head", true),
    ("outcome", true),
    ("reason", true),
    ("applied_environments", true),
    ("pr", false),
    ("base", false),
    ("verdict", false),
    ("path", false),
];

pub const RELEASE_VERDICT_FIELDS: Fields = &[
    ("schema_version", true),
    ("base", true),
    ("head", true),
    ("base_tree", true),
    ("head_tree", true),
    ("outcome", true),
    ("packages", true),
    ("paths", true),
    ("violations", true),
];

pub const RELEASE_VERDICT_PACKAGE_FIELDS: Fields = &[
    ("name", true),
    ("manifest", true),
    ("changelog", true),
    ("from", true),
    ("to", true),
];

pub const RELEASE_VERDICT_VIOLATION_FIELDS: Fields = &[("path", true), ("code", true), ("detail", true)];

pub const RELEASE_SCOPE_FIELDS: Fields = &[
    ("packages", true),
    ("ineligible_packages", true),
    ("environments_without_cells", true),
];

pub const COVERAGE_ANCHOR_FIELDS: Fields = &[
    ("environment", true),
    ("mode", true),
    ("anchor", true),
    ("reason", true),
    ("source", true),
    ("policy_delta", true),
    ("inherited_cells", true),
    ("reopened_cells", true),
    ("required_cells", true),
    ("inherited_probe", false),
    ("component_coverage", false),
];

pub const INHERITED_PROBE_FIELDS: Fields = &[("packages", true), ("cells", true), ("builds", true)];

/// `COVERAGE_ANCHOR_FIELDS` without `required_cells`, `inherited_probe`, and
/// `component_coverage`.
pub const CERTIFICATION_ANCHOR_FIELDS: Fields = &[
    ("environment", true),
    ("mode", true),
    ("anchor", true),
    ("reason", true),
    ("source", true),
    ("policy_delta", true),
    ("inherited_cells", true),
    ("reopened_cells", true),
];

pub const CERTIFICATION_SOURCE_FIELDS: Fields = &[("kind", true), ("run_id", true), ("head", true)];

pub const COVERAGE_SOURCE_FIELDS: Fields = &[
    ("kind", true),
    ("run_id", true),
    ("head", true),
    ("certification_sha256", false),
    ("plan_sha256", false),
];

pub const ANCHOR_INPUT_FIELDS: Fields = &[("schema_version", true), ("anchors", true)];

pub const ANCHOR_INPUT_ENTRY_FIELDS: Fields = &[
    ("environment", true),
    ("mode", true),
    ("anchor", true),
    ("reason", true),
    ("source", true),
    ("covered_cells", true),
];

pub const CHANGE_INVENTORY_FIELDS: Fields = &[
    ("diff_available", true),
    ("paths", false),
    ("counts", false),
    ("deleted", false),
    ("reason", false),
];

pub const AREA_FIELDS: Fields = &[
    ("area", true),
    ("selection_reason", true),
    ("packages", true),
    ("execution_path", true),
];

pub const SKIP_POLICY_FIELDS: Fields = &[("source", true), ("content_hash", true), ("entries", true)];

pub const SKIP_ENTRY_FIELDS: Fields = &[
    ("package", true),
    ("environment", true),
    ("gate", true),
    ("owner", true),
    ("reason", true),
    ("source_run", true),
    ("tests", false),
    ("backend", false),
    ("expiry", false),
];

pub const PACKAGE_FIELDS: Fields = &[
    ("package", true),
    ("area", true),
    ("selection_reason", true),
    ("gates", true),
    ("targets", true),
    ("tiers", true),
    ("test_args", true),
    ("check_args", true),
    ("l2_backends", true),
    ("runner_tools", true),
    ("companion_suites", true),
    ("archive_includes", true),
    ("sidecars", true),
    ("l1_include_slow", true),
    ("native", true),
    ("requires_toolchain", false),
    ("exclusion", false),
    ("input_paths", false),
    ("input_exclusions", false),
    ("input_additions", false),
    ("dependent_seam", false),
    ("unimplemented", false),
    ("reporting_only", false),
];

pub const CELL_FIELDS: Fields = &[
    ("package", true),
    ("area", true),
    ("environment", true),
    ("gate", true),
    ("execution", true),
    ("origin", true),
    ("state", true),
    ("reusable", true),
    ("target_kinds", true),
    ("compile_coverage_from", true),
    ("selection_reason", true),
    ("evidence", false),
    ("failure_reason", false),
    ("blocking_evidence", false),
    ("gap", false),
    ("prohibition", false),
    ("dependents", false),
    ("companions", false),
    ("companions_only", false),
    ("cargo_gap", false),
    ("build", false),
    ("profile", false),
    ("requires_node", false),
    ("backends", false),
    ("test_filter", false),
    ("filter_kind", false),
    ("selectors", false),
    ("native_lint", false),
    ("clippy_evidence", false),
];

pub const REPORTING_REQUIREMENT_FIELDS: Fields = &[
    ("package", true),
    ("area", true),
    ("environment", true),
    ("gate", true),
    ("coverage", true),
];

pub const REPORTING_COVERAGE_FIELDS: Fields = &[
    ("mode", true),
    ("target_kinds", true),
    ("features", true),
    ("invocation", true),
    ("companions", true),
    ("gap", true),
    ("profile", false),
    ("test_filter", false),
    ("filter_kind", false),
    ("selectors", false),
    ("backends", false),
    ("dependents", false),
    ("companions_only", false),
    ("cargo_gap", false),
];

pub const REPORTING_INVOCATION_FIELDS: Fields = &[("check_args", true), ("runner_tools", true)];

pub const FRESH_OUTPUT_GUARD_FIELDS: Fields = &[("producer", true), ("native", true)];

pub const BUILD_FIELDS: Fields = &[
    ("key", true),
    ("package", true),
    ("producer", true),
    ("artifact", true),
    ("compatible_environments", true),
    ("compatibility_reason", true),
    ("consumers", true),
    ("identity", true),
];

pub const BUILD_CONSUMER_FIELDS: Fields = &[("environment", true), ("gate", true)];

pub const BUILD_IDENTITY_FIELDS: Fields = &[
    ("source_commit", true),
    ("lockfile", true),
    ("rust", true),
    ("nextest", true),
    ("host", true),
    ("target", true),
    ("profile", true),
    ("rustflags", true),
    ("cargo_config", true),
    ("linker", true),
    ("archive_format", true),
    ("package", true),
    ("target_kinds", true),
    ("features", true),
    ("native", true),
    ("archive_includes", true),
    ("sidecars", true),
];

/// `{dependents, check_args, native}`, the `_dependent_seam` literal.
pub const DEPENDENT_SEAM_FIELDS: Fields = &[("dependents", true), ("check_args", true), ("native", true)];
