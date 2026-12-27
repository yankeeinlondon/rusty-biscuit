//! The planner's module tables. They were generated from the retired Python
//! reference planner (and `scripts/ci/schema.py` for the environment and
//! event names), whose names the doc comments below keep; this file is now
//! their only source. A table that came from a Python `set` or `frozenset` is
//! listed sorted; one from a tuple keeps its order. The suite registry
//! (`tables/suite_registry.json`, the former `SUITE_REGISTRY`) keeps its
//! insertion order and is read once by [`suite_registry`].

use std::sync::OnceLock;

use crate::doc::Object;

/// `schema.ENVIRONMENTS`, in order.
pub const ENVIRONMENTS: &[&str] = &["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"];
/// `schema.EVENTS`, in order.
pub const EVENT_NAMES: &[&str] = &["pull_request", "push", "schedule", "workflow_dispatch"];
pub const GATES: &[&str] = &["lint", "check", "test"];
pub const ENVIRONMENTS_SCHEMA_VERSION: u64 = 3;
pub const INTERNAL_PROMPT_PREFIXES: &[&str] = &["prompts/", "darkmatter/prompts/", "claudine/prompts/"];
pub const SUITE_KINDS: &[&str] = &["cargo", "companion", "maintenance"];
pub const EVERY_DECLARED_ENVIRONMENT: &str = "*";
pub const COUNTS_STRATEGIES: &[&str] = &["json", "vitest"];
pub const COUNTS_OUT_PLACEHOLDER: &str = "{out}";
/// `SUITE_OWNER_PREFIXES`: a path prefix and the suite owners it selects, in order.
pub const SUITE_OWNER_PREFIXES: &[(&str, &[&str])] = &[(".github/ci/", &["repo-deps"]), (".github/workflows/", &["test-toolkit"]), ("tools/test-audit/", &["test-toolkit"])];
/// `SUITE_OWNER_PATHS`, in insertion order.
pub const SUITE_OWNER_PATHS: &[(&str, &[&str])] = &[(".github/ci/schemas/contract.json", &["repo-deps", "test-toolkit"]), ("pnpm-lock.yaml", &["test-toolkit"]), ("pnpm-workspace.yaml", &["test-toolkit"]), ("scripts/Cargo.toml", &["repo-deps"]), ("scripts/ci/gate-input-policy.json", &["repo-deps"]), ("tools/test-toolkit/Cargo.toml", &["test-toolkit"]), ("docs/deployment.yaml", &["repo-deps"]), ("dist-workspace.toml", &["repo-deps"]), ("about.toml", &["repo-deps"]), (".github/distribution/build-images.json", &["repo-deps"]), (".github/distribution/rollout.json", &["repo-deps"]), ("just/distribution.just", &["repo-deps"]), ("evidence-client/tests/fixtures/release-plan/plan.json", &["repo-deps"]), ("evidence-client/tests/fixtures/release-plan/release-packages.json", &["repo-deps"])];
/// The owner-trigger paths that are Just files: the trigger, the root Just
/// file its recipes run from, and those recipes. A change under which they
/// run the same selects no owner ([`crate::inputs::recipes`]).
pub const SUITE_OWNER_RECIPES: &[(&str, &str, &[&str])] = &[
    ("just/distribution.just", "justfile", &["distribution-test"]),
    ("tools/test-audit/justfile", "tools/test-audit/justfile", &["test", "typecheck"]),
];
pub const AREA_DRIFT_PREFIXES: &[&str] = &["sniff/"];
pub const AREA_DRIFT_PATHS: &[&str] = &["ci-planner/lib/src/policy/toolchain.rs", "scripts/ci/test_resolved_plan.py"];
pub const AREA_DRIFT_MANIFEST: &str = "Cargo.toml";
pub const ARCHIVE_GUARD_SUITE: &str = "archive-path-guard";
pub const ARCHIVE_GUARD_SKIPPED_DIRS: &[&str] = &[".git", ".gitnexus", "examples", "features", "fixes", "fuzz", "node_modules", "scripts", "target"];
pub const ARCHIVE_GUARD_OWN_INPUTS: &[&str] = &[".github/workflows/_package-ci.yml", "ci-planner/lib/src/tables/suite_registry.json", "scripts/ci/cell_contract.py", "tools/test-toolkit/Cargo.toml", "tools/test-toolkit/justfile", "tools/test-toolkit/src/archive_guard.rs", "tools/test-toolkit/src/archive_guard/matcher_tests.rs", "tools/test-toolkit/tests/archive_path_guard.rs"];
pub const TEST_INPUT_ENVIRONMENT: &str = "ubuntu-latest";
pub const SCOPE_HOST_OS: &str = "ubuntu-latest";
pub const KNOWN_L2_BACKENDS: &[&str] = &["apple-terminal", "kitty", "tmux", "wezterm"];
pub const KNOWN_TIERS: &[&str] = &["L1", "L2", "browser"];
pub const EXCLUSION_CLASSES: &[&str] = &["capability", "promotion-pending", "time-bounded"];
pub const KNOWN_RUNNER_TOOLS: &[&str] = &["ai-provider-stubs", "l2-serial", "neovim", "node-22", "pnpm-10", "zed-extension"];
pub const SIDECAR_TABLE: &str = ".github/ci/sidecars.json";
pub const SIDECAR_SCHEMA_VERSION: u64 = 1;
pub const CI_HOSTABLE_L2_BACKEND: &str = "tmux";
pub const HOSTABLE_L2_SIDECARS: &[&str] = &["backend-proof", "harness-broker"];
pub const INCLUDE_PLACEHOLDERS: &[&str] = &["{DLL_PREFIX}", "{DLL_SUFFIX}", "{EXE_SUFFIX}"];
pub const CI_FIELDS: &[&str] = &["exclusion-class", "expiry", "gates", "native", "owner", "reason", "tests"];
pub const CI_TEST_FIELDS: &[&str] = &["all-features", "archive-includes", "companion-suites", "features", "just-recipes", "l1-include-slow", "l2-backends", "l2-serial-reason", "local-features", "requires-toolchain", "runner-tools", "sidecars", "source-inputs", "tiers", "unimplemented"];
pub const EXCLUSION_FIELDS: &[&str] = &["exclusion-class", "expiry", "owner", "reason"];
pub const LINT_ENVIRONMENT: &str = "ubuntu-latest";
pub const CHECK_ENVIRONMENT: &str = "ubuntu-latest";
pub const L1_TARGET_KINDS: &[&str] = &["lib", "bin", "test"];
/// `CHECK_SELECTORS`, in insertion order.
pub const CHECK_SELECTORS: &[(&str, &str)] = &[("example", "--examples"), ("bench", "--benches")];
/// `DEPENDENT_SELECTORS`, in insertion order.
pub const DEPENDENT_SELECTORS: &[(&str, &str)] = &[("lib", "--lib"), ("bin", "--bins"), ("test", "--tests")];
pub const DEPENDENTS_ENVIRONMENT: &str = "ubuntu-latest";
pub const TARGET_KINDS: &[&str] = &["lib", "bin", "test", "example", "bench"];
pub const LIBRARY_TARGET_KINDS: &[&str] = &["cdylib", "dylib", "lib", "proc-macro", "rlib", "staticlib"];
pub const ROOT_AREA: &str = "root";
pub const MATRIX_LIMIT: usize = 256;
pub const AREA_ROW_SET_BUDGET: usize = 16384;
pub const TOTAL_ROW_SET_BUDGET: usize = 524288;
pub const BASELINE_POLICY_PATH: &str = ".github/ci/ci-baseline.toml";
pub const EXECUTION_PATH: &str = "rows";
pub const SOURCE_SUFFIXES: &[&str] = &[".bash", ".c", ".cc", ".cjs", ".cpp", ".cs", ".css", ".fish", ".go", ".h", ".hpp", ".html", ".java", ".js", ".jsx", ".kt", ".lua", ".mjs", ".nu", ".php", ".pl", ".proto", ".ps1", ".py", ".rb", ".rs", ".scala", ".scm", ".scss", ".sh", ".sql", ".svelte", ".swift", ".ts", ".tsx", ".vue", ".zsh"];

/// `SUITE_REGISTRY`: suite name to its declaration, in insertion order: the
/// JSON-declared suites, then each [`crate::maintenance::SUITES`]
/// registration as a `kind: "maintenance"` entry.
///
/// # Panics
///
/// When the embedded JSON is not an object or a maintenance registration is
/// defective ([`crate::maintenance::registry_problems`]); both are compiled
/// in, so every build either has a sound registry or fails its tests.
pub fn suite_registry() -> &'static Object {
    static REGISTRY: OnceLock<Object> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut registry = declared_suite_registry().clone();
        let problems = crate::maintenance::registry_problems(&registry, crate::maintenance::SUITES);
        assert!(problems.is_empty(), "the maintenance registrations are defective: {problems:?}");
        for suite in crate::maintenance::SUITES {
            registry.insert(suite.name, suite.registry_entry());
        }
        registry
    })
}

/// The JSON-declared part of [`suite_registry`]
/// (`tables/suite_registry.json`), without the maintenance registrations.
pub fn declared_suite_registry() -> &'static Object {
    static DECLARED: OnceLock<Object> = OnceLock::new();
    DECLARED.get_or_init(|| {
        evidence_client::canonical::load_strict(include_bytes!("tables/suite_registry.json"), 1 << 20)
            .ok()
            .and_then(|value| value.as_object().cloned())
            .expect("the embedded suite registry is a JSON object")
    })
}

pub const KNOWN_CAPABILITIES: &[&str] = &["apple-terminal", "archive_only", "cargo_toolchain", "headless_browser", "kitty", "node_pnpm", "tmux", "wezterm"];
pub const PRODUCER_BUILD_FIELDS: &[&str] = &["archive_format", "cargo_config", "executes", "host", "linker", "nextest", "profile", "runtime", "rustflags", "target"];
pub const CONSUMER_BUILD_FIELDS: &[&str] = &["nextest", "runtime"];
pub const RUNTIME_PREDICATE_FIELDS: &[&str] = &["abi", "arch", "libc", "native_libraries"];
pub const RUNTIME_EQUAL_PREDICATES: &[&str] = &["arch", "abi", "libc"];
pub const BASELINE_SCHEMA_VERSION: u64 = 3;
/// `_DEPENDENCY_KINDS`: Cargo dependency kinds, `None` being a normal dependency.
pub const DEPENDENCY_KINDS: &[Option<&str>] = &[None, Some("dev"), Some("build")];
pub const POLICY_LINK: &str = ".github/ci/environments.json";
pub const FULL_RECOVERY_REASONS: &[&str] = &["bootstrap-no-run", "api-failure", "search-exhausted", "policy-uncertified", "no-qualifying-ancestor"];
pub const DOCUMENTATION_SUFFIXES: &[&str] = &[".adoc", ".markdown", ".md", ".mdx", ".rst", ".txt"];
pub const CONFIGURATION_SUFFIXES: &[&str] = &[".cfg", ".conf", ".ini", ".json", ".json5", ".jsonc", ".just", ".lock", ".properties", ".toml", ".xml", ".yaml", ".yml"];
pub const CONFIGURATION_NAMES: &[&str] = &[".dockerignore", ".editorconfig", ".env", ".gitattributes", ".gitignore", ".npmrc", ".nvmrc", "dockerfile", "justfile", "makefile"];
pub const RELEASE_PACKAGES_KIND: &str = "release_packages";
pub const RELEASE_PACKAGES_SCHEMA_VERSION: u64 = 1;
pub const RELEASE_PACKAGES_FIELDS: &[&str] = &["kind", "schema_version", "packages"];
/// `COMPARISON_REASONS`, in insertion order.
pub const COMPARISON_REASONS: &[(&str, &[&str])] = &[("ordinary", &["ordinary-change"]), ("verified", &["verified"]), ("unavailable", &["record-missing", "record-invalid", "association-mismatch", "stale-base", "tree-mismatch", "comparison-unavailable"])];
