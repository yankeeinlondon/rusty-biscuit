//! L1 tests for `ci_planner::policy`.
//!
//! Ports of `scripts/ci/test_affected_scope.py`'s `PackagePolicyTests`,
//! `EnvironmentsTests`, `ArchiveIncludeAndSidecarPolicyTests`,
//! `BuildContractTests`, `SuiteOwnershipRegistryTests`,
//! `CompanionRecipeCheckTests`, `CompanionCountsDeclarationTests`,
//! `SkipPolicySnapshotTests`, and the policy halves of
//! `UnimplementedPackageTests` and `ReleaseEligibilityTests`; of
//! `test_resolved_plan.py`'s `SuiteOwnershipCorpusTests` (its registry
//! checks); and the loaders' input-robustness matrix.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use ci_planner::doc::{Json, Object, ObjectExt, compact, key_text};
use ci_planner::error::{PlanError, Result};
use ci_planner::host::{Entry, EntryKind, FsWorkspace, Workspace};
use ci_planner::policy::{
    applicable_skip_entries, archive_producers, backend_hostable, build_contract, capability, capability_gap,
    companion_counts_problems, companion_records, just_sources, load_environments, load_sidecars, load_skip_policy,
    lockfile_digest, native_environments, package_area, package_ci_policy, producer_of, release_eligible_packages,
    ownership_problems, rust_channel, validate_expiry, validate_package_ci, validate_sidecars, validate_suite_registry,
};
use ci_planner::inputs::recipes::declared_just_recipes;
use ci_planner::tables::{self, BASELINE_POLICY_PATH, SIDECAR_TABLE, suite_registry};
use evidence_client::plan_contract::PolicyDate;

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

fn today() -> PolicyDate {
    PolicyDate::new(2026, 7, 27).expect("a valid date")
}

fn json(text: &str) -> Json {
    evidence_client::canonical::load_strict(text.as_bytes(), 1 << 22).expect("valid JSON")
}

fn object(text: &str) -> Object {
    json(text).as_object().cloned().expect("a JSON object")
}

fn message(result: Result<impl std::fmt::Debug>) -> String {
    match result {
        Err(PlanError::Runtime(message)) => message,
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

/// A checkout held in memory: `files` by repository-relative path.
struct Memory {
    root: PathBuf,
    files: BTreeMap<String, Vec<u8>>,
}

impl Memory {
    fn new() -> Self {
        Self {
            root: PathBuf::from("/repo"),
            files: BTreeMap::new(),
        }
    }

    fn with(mut self, path: &str, content: impl AsRef<[u8]>) -> Self {
        self.files.insert(path.to_owned(), content.as_ref().to_vec());
        self
    }

    fn shown(&self, path: &str) -> String {
        path.split('/')
            .fold(self.root.clone(), |root, part| root.join(part))
            .display()
            .to_string()
    }
}

/// A path as Python's `repr` quotes it inside an `OSError` message: every
/// backslash doubled, which only a Windows spelling contains.
fn escaped(path: &str) -> String {
    path.replace('\\', "\\\\")
}

impl Workspace for Memory {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.files.get(path).cloned())
    }

    fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
        if self.kind(path)? != EntryKind::Dir {
            return Ok(None);
        }
        let prefix = if path == "." { String::new() } else { format!("{path}/") };
        let mut names = BTreeSet::new();
        for file in self.files.keys() {
            if let Some(rest) = file.strip_prefix(&prefix) {
                names.insert(rest.split('/').next().unwrap_or(rest).to_owned());
            }
        }
        let mut entries = Vec::new();
        for name in names {
            let child = format!("{prefix}{name}");
            entries.push(Entry {
                kind: self.kind(&child)?,
                name,
                link: false,
            });
        }
        Ok(Some(entries))
    }

    fn kind(&self, path: &str) -> Result<EntryKind> {
        if self.files.contains_key(path) {
            return Ok(EntryKind::File);
        }
        let prefix = format!("{path}/");
        if path == "." || self.files.keys().any(|file| file.starts_with(&prefix)) {
            return Ok(EntryKind::Dir);
        }
        Ok(EntryKind::Missing)
    }

    fn read_external(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

const ENVIRONMENTS_PATH: &str = ".github/ci/environments.json";

/// `environments_for_tests`, with the GUI backends declared unavailable as
/// `BuildContractTests.write` adds them.
fn environments_for_tests() -> Vec<Object> {
    let producer = |host: &str, arch: &str, abi: &str, libc: &str, executes: &str| {
        format!(
            r#"{{"host": "{host}", "target": "{host}", "profile": "test", "rustflags": "", "cargo_config": [],
            "linker": "cc", "archive_format": "tar.zst", "nextest": "latest", "executes": {executes},
            "runtime": {{"arch": "{arch}", "abi": "{abi}", "libc": "{libc}", "native_libraries": []}}}}"#
        )
    };
    let gui = r#""wezterm": false, "kitty": false, "apple-terminal": false"#;
    let events = r#"["pull_request", "push", "schedule", "workflow_dispatch"]"#;
    let text = format!(
        r#"[
        {{"name": "ubuntu-latest", "runner": "ubuntu-latest", "native_key": "ubuntu-latest", "events": {events},
          "capabilities": {{"tmux": true, "headless_browser": true, "node_pnpm": true, "cargo_toolchain": true,
                            "archive_only": false, {gui}}},
          "build": {ubuntu}}},
        {{"name": "windows-latest", "runner": "windows-latest", "native_key": "windows-latest", "events": {events},
          "capabilities": {{"tmux": {{"available": false, "reason": "no Windows port", "owner": "@yankeeinlondon",
                                      "expiry": "2027-01-31"}},
                            "headless_browser": false, "node_pnpm": false, "cargo_toolchain": true,
                            "archive_only": false, {gui}}},
          "build": {windows}}},
        {{"name": "macos-latest", "runner": "macos-latest", "native_key": "macos-latest", "events": {events},
          "capabilities": {{"tmux": true, "headless_browser": false, "node_pnpm": false, "cargo_toolchain": true,
                            "archive_only": false, {gui}}},
          "build": {macos}}},
        {{"name": "wsl2-ubuntu", "runner": "windows-latest", "native_key": "ubuntu-latest", "events": {events},
          "capabilities": {{"tmux": {{"available": false, "reason": "archive-only leg", "owner": "@yankeeinlondon",
                                      "expiry": "2026-12-31"}},
                            "headless_browser": false, "node_pnpm": false, "cargo_toolchain": false,
                            "archive_only": true, {gui}}},
          "build": {{"nextest": "latest",
                     "runtime": {{"arch": "x86_64", "abi": "gnu", "libc": "glibc", "native_libraries": []}}}}}}
        ]"#,
        ubuntu = producer("x86_64-unknown-linux-gnu", "x86_64", "gnu", "glibc", r#"["ubuntu-latest", "wsl2-ubuntu"]"#),
        windows = producer("x86_64-pc-windows-msvc", "x86_64", "msvc", "msvc", r#"["windows-latest"]"#),
        macos = producer("aarch64-apple-darwin", "aarch64", "darwin", "libSystem", r#"["macos-latest"]"#),
    );
    json(&text)
        .as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_object().cloned().expect("an object"))
        .collect()
}

fn environment<'a>(environments: &'a mut [Object], name: &str) -> &'a mut Object {
    environments
        .iter_mut()
        .find(|environment| environment.str_of("name") == Some(name))
        .expect("a named environment")
}

fn build_mut<'a>(environments: &'a mut [Object], name: &str) -> &'a mut Object {
    environment(environments, name)
        .get_mut("build")
        .and_then(Json::as_object_mut)
        .expect("a build contract")
}

/// A workspace whose environment table is `environments` at `version`.
fn table_workspace(environments: &[Object], version: u64) -> Memory {
    let mut document = Object::new();
    document.insert("schema_version", version);
    document.insert(
        "environments",
        Json::Array(environments.iter().cloned().map(Json::Object).collect()),
    );
    Memory::new().with(ENVIRONMENTS_PATH, compact(&Json::Object(document)))
}

fn load(environments: &[Object]) -> Result<Vec<Object>> {
    load_environments(&table_workspace(environments, 3), ENVIRONMENTS_PATH, today())
}

fn runner_labels() -> BTreeSet<String> {
    ["ubuntu-latest", "windows-latest", "macos-latest"]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

// ---------------------------------------------------------------------------
// EnvironmentsTests
// ---------------------------------------------------------------------------

#[test]
fn environments_the_checked_in_table_parses_and_is_well_governed() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments =
        load_environments(&repo, ".github/ci/environments.json", today()).expect("the shipped table loads");
    let names: Vec<&str> = environments.iter().filter_map(|environment| environment.str_of("name")).collect();
    assert_eq!(names, ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]);
    let windows = &environments[1];
    let wsl = &environments[3];
    assert!(!capability(windows, "tmux").expect("declared"));
    assert!(!capability(wsl, "tmux").expect("declared"));
    assert!(capability(wsl, "archive_only").expect("declared"));
}

#[test]
fn environments_a_missing_capability_is_rejected() {
    let mut environments = vec![environments_for_tests().remove(0)];
    let ubuntu = environment(&mut environments, "ubuntu-latest");
    ubuntu
        .get_mut("capabilities")
        .and_then(Json::as_object_mut)
        .expect("capabilities")
        .remove("tmux");
    let error = message(load(&environments));
    assert!(error.contains("missing"), "{error}");
    assert!(error.contains("'tmux'"), "{error}");
}

#[test]
fn environments_an_ungoverned_capability_expiry_fails() {
    let mut environments = environments_for_tests();
    let windows = environment(&mut environments, "windows-latest");
    let tmux = windows
        .get_mut("capabilities")
        .and_then(Json::as_object_mut)
        .and_then(|capabilities| capabilities.get_mut("tmux"))
        .and_then(Json::as_object_mut)
        .expect("a governed capability");
    tmux.insert("expiry", "2026-01-01");
    let error = message(load(&environments));
    assert_eq!(
        error,
        "environment 'windows-latest' capability 'tmux' field 'expiry' expired on 2026-01-01. Close the item, or \
         move the date out with a fresh justification — a lapsed bound is a permanent exclusion wearing a \
         temporary label."
    );
}

#[test]
fn environments_a_governed_gap_is_valid_through_its_expiry_day() {
    let mut environments = environments_for_tests();
    environment(&mut environments, "windows-latest")
        .get_mut("capabilities")
        .and_then(Json::as_object_mut)
        .and_then(|capabilities| capabilities.get_mut("tmux"))
        .and_then(Json::as_object_mut)
        .expect("a governed capability")
        .insert("expiry", "2026-07-27");
    let workspace = table_workspace(&environments, 3);
    assert!(load_environments(&workspace, ENVIRONMENTS_PATH, today()).is_ok());
    assert!(load_environments(&workspace, ENVIRONMENTS_PATH, today().next_day().expect("a later day")).is_err());
}

#[test]
fn environments_a_missing_table_is_refused_as_a_missing_file() {
    let workspace = Memory::new();
    let error = message(load_environments(&workspace, ENVIRONMENTS_PATH, today()));
    assert_eq!(
        error,
        format!("[Errno 2] No such file or directory: '{}'", escaped(&workspace.shown(ENVIRONMENTS_PATH)))
    );
}

#[test]
fn environments_a_duplicate_key_is_refused() {
    let workspace = Memory::new().with(
        ENVIRONMENTS_PATH,
        r#"{"schema_version": 3, "schema_version": 3, "environments": []}"#,
    );
    let error = message(load_environments(&workspace, ENVIRONMENTS_PATH, today()));
    assert!(error.starts_with(&workspace.shown(ENVIRONMENTS_PATH)), "{error}");
}

#[test]
fn environments_trailing_content_is_refused() {
    let workspace = Memory::new().with(ENVIRONMENTS_PATH, r#"{"schema_version": 3, "environments": []} {}"#);
    assert!(load_environments(&workspace, ENVIRONMENTS_PATH, today()).is_err());
}

#[test]
fn environments_the_version_is_checked_before_any_field() {
    let workspace = Memory::new().with(ENVIRONMENTS_PATH, r#"{"schema_version": 1, "environments": "x"}"#);
    let error = message(load_environments(&workspace, ENVIRONMENTS_PATH, today()));
    assert_eq!(error, format!("{}: schema_version must be 3", workspace.shown(ENVIRONMENTS_PATH)));
}

#[test]
fn environments_a_document_that_is_not_an_object_is_refused() {
    for text in ["[]", "null", r#"{"schema_version": 3}"#, r#"{"schema_version": 3, "environments": {}}"#] {
        let workspace = Memory::new().with(ENVIRONMENTS_PATH, text);
        let error = message(load_environments(&workspace, ENVIRONMENTS_PATH, today()));
        assert!(error.ends_with("must be an object with an 'environments' list"), "{text}: {error}");
    }
}

#[test]
fn environments_an_empty_table_is_valid() {
    let workspace = Memory::new().with(ENVIRONMENTS_PATH, r#"{"schema_version": 3, "environments": []}"#);
    assert_eq!(load_environments(&workspace, ENVIRONMENTS_PATH, today()), Ok(Vec::new()));
}

#[test]
fn environments_absent_null_or_empty_events_mean_every_event_and_are_kept_as_written() {
    for events in [None, Some(Json::Null), Some(Json::Array(Vec::new()))] {
        let mut environments = environments_for_tests();
        let macos = environment(&mut environments, "macos-latest");
        match &events {
            None => {
                macos.remove("events");
            }
            Some(value) => {
                macos.insert("events", value.clone());
            }
        }
        let loaded = load(&environments).expect("accepted");
        assert_eq!(loaded[2].get("events"), events.as_ref(), "{events:?}");
    }
}

#[test]
fn environments_a_malformed_events_list_is_refused() {
    for events in [
        json(r#""push""#),
        json(r#"{"push": true}"#),
        json(r#"["push", "deploy"]"#),
        json(r#"["push", "push"]"#),
        json(r#"["push", 1]"#),
    ] {
        let mut environments = environments_for_tests();
        environment(&mut environments, "macos-latest").insert("events", events.clone());
        let error = message(load(&environments));
        assert_eq!(
            error,
            "environment 'macos-latest' must give a non-empty 'events' list drawn from ['pull_request', 'push', \
             'schedule', 'workflow_dispatch'] without repeats",
            "{events:?}"
        );
    }
}

#[test]
fn environments_a_record_that_is_not_an_object_is_refused() {
    let workspace = Memory::new().with(ENVIRONMENTS_PATH, r#"{"schema_version": 3, "environments": [1]}"#);
    let error = message(load_environments(&workspace, ENVIRONMENTS_PATH, today()));
    assert_eq!(error, "environments[0] must be an object");
}

#[test]
fn environments_name_runner_and_native_key_must_be_non_empty_strings() {
    for field in ["name", "runner", "native_key"] {
        for value in [None, Some(Json::Null), Some(Json::string("  ")), Some(Json::uint(1))] {
            let mut environments = environments_for_tests();
            let macos = environment(&mut environments, "macos-latest");
            match &value {
                None => {
                    macos.remove(field);
                }
                Some(value) => {
                    macos.insert(field, value.clone());
                }
            }
            let error = message(load(&environments));
            assert!(error.ends_with(&format!("must give a non-empty '{field}'")), "{field} {value:?}: {error}");
        }
    }
}

#[test]
fn environments_an_unknown_field_and_a_duplicate_name_are_refused() {
    let mut environments = environments_for_tests();
    environment(&mut environments, "macos-latest").insert("zone", "x");
    assert_eq!(
        message(load(&environments)),
        "environment 'macos-latest' has unknown field(s): ['zone']"
    );
    let mut environments = environments_for_tests();
    let copy = environments[2].clone();
    environments.push(copy);
    assert_eq!(message(load(&environments)), "duplicate environment 'macos-latest'");
}

#[test]
fn environments_a_capability_must_be_a_boolean_or_a_governed_unavailability() {
    let cases = [
        (r#""yes""#, "must be a boolean or an object with 'available': false"),
        (r#"null"#, "must be a boolean or an object with 'available': false"),
        (r#"{"available": true}"#, "must be a boolean or an object with 'available': false"),
        (
            r#"{"available": false, "reason": "r", "owner": "@o", "expiry": "2027-01-01", "why": 1}"#,
            "has unknown field(s): ['why']",
        ),
        (
            r#"{"available": false, "owner": "@o", "expiry": "2027-01-01"}"#,
            "is a governed unavailability and must give a non-empty 'reason'",
        ),
        (
            r#"{"available": false, "reason": "r", "owner": "@o"}"#,
            "field 'expiry' must be an ISO date string (YYYY-MM-DD)",
        ),
        (
            r#"{"available": false, "reason": "r", "owner": "@o", "expiry": "2027-02-30"}"#,
            "field 'expiry' must be an ISO date (YYYY-MM-DD), got '2027-02-30'",
        ),
    ];
    for (value, expected) in cases {
        let mut environments = environments_for_tests();
        environment(&mut environments, "macos-latest")
            .get_mut("capabilities")
            .and_then(Json::as_object_mut)
            .expect("capabilities")
            .insert("kitty", json(value));
        let error = message(load(&environments));
        assert_eq!(error, format!("environment 'macos-latest' capability 'kitty' {expected}"), "{value}");
    }
}

#[test]
fn environments_archive_only_must_be_a_boolean() {
    let mut environments = environments_for_tests();
    environment(&mut environments, "wsl2-ubuntu")
        .get_mut("capabilities")
        .and_then(Json::as_object_mut)
        .expect("capabilities")
        .insert("archive_only", json(r#"{"available": false}"#));
    assert_eq!(
        message(load(&environments)),
        "environment 'wsl2-ubuntu' capability 'archive_only' must be a boolean"
    );
}

#[test]
fn environments_an_unknown_capability_is_refused() {
    let mut environments = environments_for_tests();
    environment(&mut environments, "macos-latest")
        .get_mut("capabilities")
        .and_then(Json::as_object_mut)
        .expect("capabilities")
        .insert("gpu", true);
    let error = message(load(&environments));
    assert!(error.starts_with("environment 'macos-latest' has unknown capabilities: ['gpu']; known: ['apple-terminal'"));
}

#[test]
fn environments_a_native_key_must_be_a_runner_label() {
    let mut environments = environments_for_tests();
    environment(&mut environments, "wsl2-ubuntu").insert("native_key", "fedora");
    assert_eq!(
        message(load(&environments)),
        "environment 'wsl2-ubuntu' native_key 'fedora' is not a runner label (['macos-latest', 'ubuntu-latest', \
         'windows-latest'])"
    );
}

#[test]
fn environments_an_archive_only_environment_cannot_be_its_own_runner() {
    let mut environments = environments_for_tests();
    let wsl = environment(&mut environments, "wsl2-ubuntu");
    wsl.insert("runner", "wsl2-ubuntu");
    assert!(message(load(&environments)).contains("is archive-only but names itself as its runner"));
}

// ---------------------------------------------------------------------------
// BuildContractTests
// ---------------------------------------------------------------------------

#[test]
fn build_the_shipped_table_declares_one_contract_per_producer() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments = load_environments(&repo, ".github/ci/environments.json", today()).expect("loads");
    for name in ["ubuntu-latest", "windows-latest", "macos-latest"] {
        let contract = build_contract(&environments, name).expect("a producer");
        let mut keys: Vec<String> = contract.keys().map(key_text).collect();
        keys.sort();
        assert_eq!(keys, tables::PRODUCER_BUILD_FIELDS);
        assert!(contract.strings_of("executes").expect("a list").contains(&name.to_owned()));
    }
}

#[test]
fn build_linux_to_wsl2_is_the_only_cross_environment_edge() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments = load_environments(&repo, ".github/ci/environments.json", today()).expect("loads");
    let mut edges = BTreeMap::new();
    for environment in &environments {
        let name = environment.str_of("name").expect("named");
        if let Some(executes) = environment.object_of("build").and_then(|build| build.strings_of("executes")) {
            edges.insert(name.to_owned(), executes.into_iter().filter(|other| other != name).collect::<Vec<_>>());
        }
    }
    let expected: BTreeMap<String, Vec<String>> = [
        ("ubuntu-latest", vec!["wsl2-ubuntu".to_owned()]),
        ("windows-latest", vec![]),
        ("macos-latest", vec![]),
    ]
    .into_iter()
    .map(|(name, edges)| (name.to_owned(), edges))
    .collect();
    assert_eq!(edges, expected);
}

#[test]
fn build_the_wsl2_guest_is_compiled_for_by_its_native_key() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments = load_environments(&repo, ".github/ci/environments.json", today()).expect("loads");
    assert_eq!(producer_of(&environments, "wsl2-ubuntu"), Ok("ubuntu-latest".to_owned()));
    for name in ["ubuntu-latest", "windows-latest", "macos-latest"] {
        assert_eq!(producer_of(&environments, name), Ok(name.to_owned()));
    }
}

#[test]
fn build_the_archive_only_guest_declares_only_its_runtime_predicates() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments = load_environments(&repo, ".github/ci/environments.json", today()).expect("loads");
    let guest = environments
        .iter()
        .find(|environment| environment.str_of("name") == Some("wsl2-ubuntu"))
        .expect("the guest");
    let mut keys: Vec<String> = guest.object_of("build").expect("a contract").keys().map(key_text).collect();
    keys.sort();
    assert_eq!(keys, tables::CONSUMER_BUILD_FIELDS);
    assert_eq!(
        message(build_contract(&environments, "wsl2-ubuntu")),
        "'wsl2-ubuntu' declares no producer build contract in the plan's environment table"
    );
}

#[test]
fn build_every_producer_in_the_shipped_table_owns_an_archive() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments = load_environments(&repo, ".github/ci/environments.json", today()).expect("loads");
    let producers: BTreeSet<String> = ["ubuntu-latest", "macos-latest", "windows-latest"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(archive_producers(&environments), producers);
    let native: BTreeSet<String> = native_environments(&environments)
        .expect("valid")
        .into_iter()
        .filter_map(|environment| environment.str_of("name").map(str::to_owned))
        .collect();
    assert_eq!(native, producers);
}

#[test]
fn build_a_producer_carries_its_guest_with_it() {
    let repo = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
    let environments = load_environments(&repo, ".github/ci/environments.json", today()).expect("loads");
    for producer in archive_producers(&environments) {
        build_contract(&environments, &producer).expect("a contract");
        assert_eq!(producer_of(&environments, &producer), Ok(producer.clone()));
    }
}

#[test]
fn build_a_contract_carrying_a_retired_migration_field_is_refused() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "ubuntu-latest").insert("archive_cutover", true);
    let error = message(load(&environments));
    assert!(error.contains("archive_cutover"), "{error}");
}

#[test]
fn build_native_windows_cannot_be_paired_with_the_wsl2_guest() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "windows-latest")
        .insert("executes", ci_planner::doc::strings(["windows-latest", "wsl2-ubuntu"]));
    assert_eq!(
        message(load(&environments)),
        "environment 'windows-latest' declares it executes 'wsl2-ubuntu', but a producer may only serve an \
         archive-only environment it hosts (native_key 'windows-latest'); 'wsl2-ubuntu' names 'ubuntu-latest'"
    );
}

#[test]
fn build_a_producer_may_not_execute_in_another_native_environment() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "ubuntu-latest").insert(
        "executes",
        ci_planner::doc::strings(["macos-latest", "ubuntu-latest", "wsl2-ubuntu"]),
    );
    assert!(message(load(&environments)).contains("archive-only"));
}

#[test]
fn build_an_execution_of_an_unknown_environment_is_refused() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "ubuntu-latest")
        .insert("executes", ci_planner::doc::strings(["ubuntu-latest", "zz-guest"]));
    assert_eq!(
        message(load(&environments)),
        "environment 'ubuntu-latest' declares it executes 'zz-guest', which is not an environment in this table"
    );
}

#[test]
fn build_a_mismatched_abi_refuses_the_edge() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "wsl2-ubuntu")
        .get_mut("runtime")
        .and_then(Json::as_object_mut)
        .expect("runtime")
        .insert("abi", "musl");
    assert_eq!(
        message(load(&environments)),
        "environment 'ubuntu-latest' cannot execute in 'wsl2-ubuntu': abi is 'gnu' on the producer and 'musl' on \
         the consumer"
    );
}

#[test]
fn build_a_consumer_missing_a_required_native_library_refuses_the_edge() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "ubuntu-latest").insert(
        "runtime",
        json(r#"{"arch": "x86_64", "abi": "gnu", "libc": "glibc", "native_libraries": ["libasound2"]}"#),
    );
    assert_eq!(
        message(load(&environments)),
        "environment 'ubuntu-latest' cannot execute in 'wsl2-ubuntu': the consumer does not provide ['libasound2']"
    );
}

#[test]
fn build_a_nextest_skew_between_producer_and_guest_refuses_the_edge() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "wsl2-ubuntu").insert("nextest", "0.9.100");
    assert_eq!(
        message(load(&environments)),
        "environment 'ubuntu-latest' cannot execute in 'wsl2-ubuntu': the archive is produced with nextest 'latest' \
         and run with '0.9.100'"
    );
}

#[test]
fn build_a_producer_that_does_not_execute_its_own_archive_is_refused() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "macos-latest").insert("executes", Json::Array(Vec::new()));
    assert!(message(load(&environments)).contains("always executes what it compiles"));
}

#[test]
fn build_an_environment_without_a_build_contract_is_refused() {
    let mut environments = environments_for_tests();
    environments[0].remove("build");
    assert!(message(load(&environments)).contains("must declare a 'build' contract"));
}

#[test]
fn build_an_unknown_build_field_is_refused() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "macos-latest").insert("sccache", true);
    let error = message(load(&environments));
    assert!(error.contains("sccache"), "{error}");
    assert!(error.starts_with("environment 'macos-latest' build contract must declare exactly ['archive_format'"));
}

#[test]
fn build_a_version_one_table_is_refused_rather_than_read_without_contracts() {
    let workspace = table_workspace(&environments_for_tests(), 1);
    let error = message(load_environments(&workspace, ENVIRONMENTS_PATH, today()));
    assert!(error.contains("schema_version must be 3"), "{error}");
}

#[test]
fn build_an_unsorted_executes_list_is_refused() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "ubuntu-latest")
        .insert("executes", ci_planner::doc::strings(["wsl2-ubuntu", "ubuntu-latest"]));
    assert_eq!(
        message(load(&environments)),
        "environment 'ubuntu-latest' build executes must be sorted and free of duplicates"
    );
}

#[test]
fn build_a_guest_no_producer_executes_is_refused() {
    let mut environments = environments_for_tests();
    build_mut(&mut environments, "ubuntu-latest").insert("executes", ci_planner::doc::strings(["ubuntu-latest"]));
    assert_eq!(
        message(load(&environments)),
        "archive-only environment 'wsl2-ubuntu' must be executed by exactly its native_key 'ubuntu-latest'; the \
         table says no producer"
    );
}

#[test]
fn build_runtime_predicates_and_producer_fields_are_typed() {
    let cases: [(&str, &str, Json, &str); 7] = [
        (
            "ubuntu-latest",
            "runtime",
            json(r#"{"arch": "x86_64"}"#),
            "build.runtime must declare exactly ['abi', 'arch', 'libc', 'native_libraries']",
        ),
        (
            "ubuntu-latest",
            "runtime",
            json(r#"{"arch": "", "abi": "gnu", "libc": "glibc", "native_libraries": []}"#),
            "build.runtime 'arch' must be a non-empty string",
        ),
        (
            "ubuntu-latest",
            "runtime",
            json(r#"{"arch": "x", "abi": "gnu", "libc": "glibc", "native_libraries": ["b", "a"]}"#),
            "build.runtime native_libraries must be sorted",
        ),
        ("macos-latest", "nextest", Json::Null, "build contract must give a non-empty 'nextest' version specifier"),
        ("macos-latest", "linker", Json::uint(1), "build 'linker' must be a non-empty string"),
        ("macos-latest", "rustflags", Json::Null, "build rustflags must be a string; declare '' for none"),
        (
            "macos-latest",
            "cargo_config",
            ci_planner::doc::strings(["b", "a"]),
            "build cargo_config must be sorted",
        ),
    ];
    for (name, field, value, expected) in cases {
        let mut environments = environments_for_tests();
        build_mut(&mut environments, name).insert(field, value);
        assert_eq!(message(load(&environments)), format!("environment '{name}' {expected}"), "{field}");
    }
}

#[test]
fn build_capability_gap_carries_governance_and_closes_only_when_declared() {
    let mut environments = environments_for_tests();
    let gap = capability_gap(&environments[1], "tmux").expect("declared").expect("a gap");
    assert_eq!(
        compact(&Json::Object(gap)),
        r#"{"owner":"@yankeeinlondon","reason":"no Windows port","expiry":"2027-01-31"}"#
    );
    assert_eq!(capability_gap(&environments[0], "tmux"), Ok(None));
    environment(&mut environments, "windows-latest")
        .get_mut("capabilities")
        .and_then(Json::as_object_mut)
        .and_then(|capabilities| capabilities.get_mut("tmux"))
        .and_then(Json::as_object_mut)
        .expect("governed")
        .insert("closes", "2026-12-01-windows-tmux");
    let gap = capability_gap(&environments[1], "tmux").expect("declared").expect("a gap");
    assert_eq!(gap.str_of("closes"), Some("2026-12-01-windows-tmux"));
    assert!(capability_gap(&environments[1], "gpu").is_err());
}

#[test]
fn build_backend_hostable_reads_the_backends_own_capability() {
    let environments = environments_for_tests();
    assert!(backend_hostable(&environments[0], "tmux"));
    assert!(!backend_hostable(&environments[1], "tmux"));
    assert!(!backend_hostable(&environments[0], "wezterm"));
    assert!(!backend_hostable(&environments[0], "xterm"));
}

// ---------------------------------------------------------------------------
// PackagePolicyTests
// ---------------------------------------------------------------------------

fn validate(ci: &str) -> Result<()> {
    validate_package_ci("a", &object(ci), &runner_labels(), &Memory::new(), today())
}

/// A workspace holding the shipped sidecar table, for declarations that name one.
fn with_sidecars() -> Memory {
    Memory::new().with(SIDECAR_TABLE, include_bytes!("../../../../.github/ci/sidecars.json"))
}

fn package(name: &str, manifest: &str, ci: Option<&str>) -> Object {
    let metadata = ci.map_or_else(|| "null".to_owned(), |ci| format!(r#"{{"ci": {ci}}}"#));
    object(&format!(
        r#"{{"id": "{name}", "name": "{name}", "manifest_path": "/repo/{manifest}", "metadata": {metadata},
            "dependencies": [], "features": {{}}}}"#
    ))
}

fn policy_of(workspace: &Memory, packages: &[Object]) -> Result<Object> {
    package_ci_policy(packages.iter(), &runner_labels(), workspace, today())
}

#[test]
fn package_no_metadata_defaults_to_gating_l1() {
    let policy = policy_of(&Memory::new(), &[package("a", "x/Cargo.toml", None)]).expect("valid");
    assert_eq!(
        compact(policy.get("a").expect("a record")),
        r#"{"package":"a","gates":true,"tiers":["L1"],"l2_backends":[],"features":[],"all_features":false,"l1_include_slow":false,"companion_suites":[],"requires_toolchain":false,"native":{},"archive_includes":[],"sidecars":[],"source_inputs":[],"unimplemented":null,"runner_tools":[]}"#
    );
}

#[test]
fn package_empty_or_null_ci_tables_take_the_same_defaults() {
    let expected = policy_of(&Memory::new(), &[package("a", "x/Cargo.toml", None)]).expect("valid");
    for ci in ["{}", "null", "false"] {
        let policy = policy_of(&Memory::new(), &[package("a", "x/Cargo.toml", Some(ci))]).expect("valid");
        assert_eq!(policy, expected, "{ci}");
    }
    let empty_metadata = object(r#"{"name": "a", "manifest_path": "/repo/x/Cargo.toml", "metadata": {}}"#);
    assert_eq!(policy_of(&Memory::new(), &[empty_metadata]).expect("valid"), expected);
}

#[test]
fn package_a_ci_table_that_is_not_an_object_is_refused() {
    for ci in ["true", r#""x""#, "[1]"] {
        let error = message(policy_of(&Memory::new(), &[package("a", "x/Cargo.toml", Some(ci))]));
        assert_eq!(error, "package 'a' [package.metadata.ci] must be an object", "{ci}");
    }
}

#[test]
fn package_records_keep_package_order_and_carry_declared_values() {
    let packages = [
        package("zeta", "zeta/Cargo.toml", Some(r#"{"tests": {"runner-tools": ["pnpm-10", "node-22"]}}"#)),
        package("alpha", "alpha/Cargo.toml", None),
    ];
    let policy = policy_of(&Memory::new(), &packages).expect("valid");
    let names: Vec<String> = policy.keys().map(key_text).collect();
    assert_eq!(names, ["zeta", "alpha"]);
    let zeta = policy.object_of("zeta").expect("a record");
    assert_eq!(zeta.strings_of("runner_tools"), Some(vec!["node-22".to_owned(), "pnpm-10".to_owned()]));
}

#[test]
fn package_unknown_field_is_rejected() {
    let error = message(validate(r#"{"gates": true, "nope": 1}"#));
    assert_eq!(
        error,
        "package 'a' [package.metadata.ci] has unknown field(s): ['nope']; allowed: ['exclusion-class', 'expiry', \
         'gates', 'native', 'owner', 'reason', 'tests']"
    );
}

#[test]
fn package_exclusion_requires_owner_reason_and_class() {
    for missing in ["reason", "owner", "exclusion-class"] {
        let mut ci = object(r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "promotion-pending"}"#);
        ci.remove(missing);
        assert!(
            validate_package_ci("a", &ci, &runner_labels(), &Memory::new(), today()).is_err(),
            "{missing}"
        );
    }
}

#[test]
fn package_an_unknown_exclusion_class_is_rejected() {
    let error = message(validate(
        r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "not-a-class", "expiry": "2027-01-31"}"#,
    ));
    assert_eq!(
        error,
        "package 'a' [package.metadata.ci] sets 'gates = false' and must give an 'exclusion-class' from \
         ['capability', 'promotion-pending', 'time-bounded']"
    );
}

#[test]
fn package_promotion_pending_remains_a_legal_exclusion_class() {
    assert!(tables::EXCLUSION_CLASSES.contains(&"promotion-pending"));
    let ci = r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "promotion-pending"}"#;
    validate(ci).expect("valid");
    let policy = policy_of(&Memory::new(), &[package("a", "x/Cargo.toml", Some(ci))]).expect("valid");
    let record = policy.object_of("a").expect("a record");
    assert_eq!(record.bool_of("gates"), Some(false));
    assert_eq!(
        compact(record.get("exclusion").expect("an exclusion")),
        r#"{"exclusion_class":"promotion-pending","owner":"@o","reason":"x","expiry":null}"#
    );
}

#[test]
fn package_an_expired_exclusion_fails() {
    let error = message(validate(
        r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "time-bounded", "expiry": "2026-01-01"}"#,
    ));
    assert!(error.contains("expired"), "{error}");
}

#[test]
fn package_an_exclusion_is_valid_through_its_expiry_day() {
    let ci = r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "time-bounded", "expiry": "2026-07-27"}"#;
    validate(ci).expect("valid on the day it names");
    let next = validate_package_ci("a", &object(ci), &runner_labels(), &Memory::new(), today().next_day().expect("a later day"));
    assert!(next.is_err());
}

#[test]
fn package_a_time_bounded_exclusion_requires_expiry() {
    let error = message(validate(r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "time-bounded"}"#));
    assert!(error.contains("must give an 'expiry'"), "{error}");
}

#[test]
fn package_a_promotion_pending_exclusion_must_not_carry_expiry() {
    let error = message(validate(
        r#"{"gates": false, "reason": "x", "owner": "@o", "exclusion-class": "promotion-pending", "expiry": "2027-01-31"}"#,
    ));
    assert!(error.contains("no end date"), "{error}");
}

#[test]
fn package_a_capability_exclusion_must_not_carry_expiry() {
    let error = message(validate(
        r#"{"gates": false, "reason": "physical hardware", "owner": "@o", "exclusion-class": "capability", "expiry": "2027-01-31"}"#,
    ));
    assert!(error.contains("no end date"), "{error}");
}

#[test]
fn package_exclusion_governance_only_applies_to_non_gating() {
    let error = message(validate(r#"{"gates": true, "owner": "@o", "reason": "x"}"#));
    assert_eq!(
        error,
        "package 'a' [package.metadata.ci] sets exclusion field(s) ['owner', 'reason'] while 'gates' is true; \
         exclusion governance only exists for a non-gating package"
    );
}

#[test]
fn package_l2_tier_requires_backends() {
    assert!(validate(r#"{"tests": {"tiers": ["L1", "L2"]}}"#).is_err());
}

#[test]
fn package_l2_backends_without_l2_tier_is_rejected() {
    assert!(validate(r#"{"tests": {"tiers": ["L1"], "l2-backends": ["tmux"]}}"#).is_err());
}

#[test]
fn package_unknown_l2_backend_is_rejected() {
    assert!(validate(r#"{"tests": {"tiers": ["L1", "L2"], "l2-backends": ["xterm"]}}"#).is_err());
}

#[test]
fn package_unknown_tier_is_rejected() {
    let error = message(validate(r#"{"tests": {"tiers": ["L1", "L3"]}}"#));
    assert_eq!(
        error,
        "package 'a' [package.metadata.ci].tests names unknown tier(s) ['L3']; known: ['L1', 'L2', 'browser']. L3 \
         and 'real' are opt-in local tiers, not CI tiers."
    );
}

#[test]
fn package_l1_is_always_present_when_tiers_declared() {
    assert!(validate(r#"{"tests": {"tiers": ["L2"]}}"#).is_err());
}

#[test]
fn package_features_and_all_features_conflict() {
    assert!(validate(r#"{"tests": {"features": ["x"], "all-features": true}}"#).is_err());
}

#[test]
fn package_local_features_are_accepted_as_local_runner_policy() {
    validate(r#"{"tests": {"features": ["ci-helper"], "local-features": []}}"#).expect("valid");
}

#[test]
fn package_local_features_must_be_a_string_list() {
    assert!(validate(r#"{"tests": {"local-features": "fast"}}"#).is_err());
}

#[test]
fn package_unknown_runner_tool_is_rejected() {
    assert!(validate(r#"{"tests": {"runner-tools": ["arbitrary-script"]}}"#).is_err());
}

#[test]
fn package_messenger_desktop_stubs_is_a_build_sidecar_not_a_runner_tool() {
    let workspace = with_sidecars();
    let sidecar = object(r#"{"tests": {"sidecars": ["messenger-desktop-stubs"]}}"#);
    validate_package_ci("messenger", &sidecar, &runner_labels(), &workspace, today()).expect("valid");
    let tool = object(r#"{"tests": {"runner-tools": ["messenger-desktop-stubs"]}}"#);
    assert!(validate_package_ci("messenger", &tool, &runner_labels(), &workspace, today()).is_err());
}

#[test]
fn package_zed_extension_runner_tool_is_accepted() {
    validate_package_ci(
        "dmls",
        &object(r#"{"tests": {"runner-tools": ["zed-extension"]}}"#),
        &runner_labels(),
        &Memory::new(),
        today(),
    )
    .expect("valid");
}

#[test]
fn package_l2_serial_requires_a_reason() {
    let serial = r#""tiers": ["L1", "L2"], "l2-backends": ["tmux"], "runner-tools": ["l2-serial"]"#;
    for reason in ["", r#", "l2-serial-reason": """#, r#", "l2-serial-reason": "   ""#, r#", "l2-serial-reason": null"#] {
        assert!(validate(&format!(r#"{{"tests": {{{serial}{reason}}}}}"#)).is_err(), "{reason}");
    }
    validate(&format!(r#"{{"tests": {{{serial}, "l2-serial-reason": "drives one visible window"}}}}"#)).expect("valid");
}

#[test]
fn package_l2_serial_reason_without_the_marker_is_rejected() {
    let error = message(validate(
        r#"{"tests": {"tiers": ["L1", "L2"], "l2-backends": ["tmux"], "l2-serial-reason": "stale"}}"#,
    ));
    assert!(error.ends_with("sets 'l2-serial-reason' without the 'l2-serial' runner tool"), "{error}");
    validate(r#"{"tests": {"l2-serial-reason": null}}"#).expect("an explicit null is no reason at all");
}

#[test]
fn package_unknown_companion_suite_is_rejected() {
    let error = message(validate(r#"{"tests": {"companion-suites": ["mystery-suite"]}}"#));
    assert!(
        error.starts_with(
            "package 'a' [package.metadata.ci].tests names unknown companion suite 'mystery-suite'; registered: \
             ['archive-path-guard', 'artifact-publisher'"
        ),
        "{error}"
    );
}

#[test]
fn package_unknown_native_os_is_rejected() {
    let error = message(validate(r#"{"native": {"fedora": ["foo"]}}"#));
    assert_eq!(
        error,
        "package 'a' [package.metadata.ci] field 'native' names unsupported OS 'fedora'; runner labels: \
         ['macos-latest', 'ubuntu-latest', 'windows-latest']"
    );
}

#[test]
fn package_a_marker_that_is_not_a_reason_is_refused() {
    for value in [r#""""#, r#""   ""#, "true", r#"["x"]"#] {
        let error = message(validate(&format!(r#"{{"tests": {{"unimplemented": {value}}}}}"#)));
        assert!(error.contains("unimplemented"), "{value}: {error}");
    }
    validate(r#"{"tests": {"unimplemented": null}}"#).expect("null is undeclared");
    let policy = policy_of(
        &Memory::new(),
        &[package("a", "x/Cargo.toml", Some(r#"{"tests": {"unimplemented": "not yet"}}"#))],
    )
    .expect("valid");
    assert_eq!(policy.object_of("a").and_then(|record| record.str_of("unimplemented")), Some("not yet"));
}

// -- input robustness: absent, null, wrong type, one bad element, empty -----

#[test]
fn package_ci_fields_refuse_an_explicit_null_where_absence_is_a_default() {
    let cases = [
        (r#"{"gates": null}"#, "field 'gates' must be a boolean"),
        (r#"{"native": null}"#, "field 'native' must be an OS->packages map"),
        (r#"{"tests": null}"#, "field 'tests' must be an object"),
        (r#"{"tests": {"tiers": null}}"#, ".tests field 'tiers' must be a list of tier names"),
        (r#"{"tests": {"l2-backends": null}}"#, ".tests field 'l2-backends' must be a list of backend names"),
        (r#"{"tests": {"features": null}}"#, ".tests field 'features' must be a list of feature names"),
        (r#"{"tests": {"local-features": null}}"#, ".tests field 'local-features' must be a list of feature names"),
        (r#"{"tests": {"all-features": null}}"#, ".tests field 'all-features' must be a boolean"),
        (r#"{"tests": {"l1-include-slow": null}}"#, ".tests field 'l1-include-slow' must be a boolean"),
        (r#"{"tests": {"requires-toolchain": null}}"#, ".tests field 'requires-toolchain' must be a boolean"),
        (r#"{"tests": {"runner-tools": null}}"#, ".tests field 'runner-tools' must be a list of tool names"),
        (r#"{"tests": {"archive-includes": null}}"#, ".tests field 'archive-includes' must be a list of paths"),
        (r#"{"tests": {"sidecars": null}}"#, ".tests field 'sidecars' must be a list of sidecar names"),
        (r#"{"tests": {"source-inputs": null}}"#, ".tests field 'source-inputs' must be a list of repository paths"),
        (r#"{"tests": {"just-recipes": null}}"#, ".tests field 'just-recipes' must be a list of tables"),
        (r#"{"tests": {"companion-suites": null}}"#, ".tests field 'companion-suites' must be a list of suite names"),
    ];
    for (ci, expected) in cases {
        let error = message(validate(ci));
        assert_eq!(error, format!("package 'a' [package.metadata.ci]{}{expected}", if expected.starts_with('.') { "" } else { " " }), "{ci}");
    }
}

#[test]
fn package_ci_fields_refuse_a_wrong_type() {
    let cases = [
        r#"{"gates": "yes"}"#,
        r#"{"native": ["ubuntu-latest"]}"#,
        r#"{"native": {"ubuntu-latest": "libfoo"}}"#,
        r#"{"tests": []}"#,
        r#"{"tests": {"tiers": "L1"}}"#,
        r#"{"tests": {"all-features": 1}}"#,
        r#"{"tests": {"l1-include-slow": "true"}}"#,
        r#"{"tests": {"runner-tools": {"node-22": true}}}"#,
    ];
    for ci in cases {
        assert!(validate(ci).is_err(), "{ci}");
    }
}

#[test]
fn package_ci_lists_refuse_one_bad_element() {
    let cases = [
        (r#"{"tests": {"tiers": ["L1", 2]}}"#, "field 'tiers' must be a list of tier names"),
        (r#"{"tests": {"l2-backends": ["tmux", null]}}"#, "field 'l2-backends' must be a list of backend names"),
        (r#"{"tests": {"features": ["a", {}]}}"#, "field 'features' must be a list of feature names"),
        (r#"{"tests": {"runner-tools": ["node-22", 1]}}"#, "field 'runner-tools' must be a list of tool names"),
        (r#"{"tests": {"archive-includes": ["examples/x", 1]}}"#, "field 'archive-includes' must be a list of paths"),
        (r#"{"tests": {"companion-suites": [true]}}"#, "field 'companion-suites' must be a list of suite names"),
        (r#"{"native": {"ubuntu-latest": ["libfoo", 1]}}"#, "field 'native.ubuntu-latest' must be a list of package names"),
    ];
    for (ci, expected) in cases {
        let error = message(validate(ci));
        assert!(error.ends_with(expected), "{ci}: {error}");
    }
}

#[test]
fn package_ci_empty_lists_are_valid_except_an_empty_tier_list() {
    for field in [
        "l2-backends",
        "features",
        "local-features",
        "runner-tools",
        "archive-includes",
        "sidecars",
        "source-inputs",
        "just-recipes",
        "companion-suites",
    ] {
        validate(&format!(r#"{{"tests": {{"{field}": []}}}}"#)).unwrap_or_else(|error| panic!("{field}: {error}"));
    }
    validate(r#"{"native": {}}"#).expect("an empty native map");
    let error = message(validate(r#"{"tests": {"tiers": []}}"#));
    assert!(error.contains("declares [] without L1"), "{error}");
}

#[test]
fn package_ci_duplicate_tiers_are_refused() {
    let error = message(validate(r#"{"tests": {"tiers": ["L1", "L1"]}}"#));
    assert_eq!(error, "package 'a' [package.metadata.ci].tests field 'tiers' has duplicates: ['L1', 'L1']");
}

#[test]
fn package_ci_expiry_must_be_an_iso_date_string() {
    let base = r#""gates": false, "reason": "x", "owner": "@o", "exclusion-class": "time-bounded""#;
    let error = message(validate(&format!(r#"{{{base}, "expiry": 20270131}}"#)));
    assert_eq!(error, "package 'a' [package.metadata.ci] field 'expiry' must be an ISO date string (YYYY-MM-DD)");
    let error = message(validate(&format!(r#"{{{base}, "expiry": "31/01/2027"}}"#)));
    assert_eq!(
        error,
        "package 'a' [package.metadata.ci] field 'expiry' must be an ISO date (YYYY-MM-DD), got '31/01/2027'"
    );
}

#[test]
fn package_a_source_input_inside_the_declaring_package_is_refused() {
    let workspace = Memory::new().with("alpha/src/gen.rs", "").with("beta/src/lib.rs", "");
    let own = package("alpha", "alpha/Cargo.toml", Some(r#"{"tests": {"source-inputs": ["alpha/src/gen.rs"]}}"#));
    assert_eq!(
        message(policy_of(&workspace, &[own])),
        "package 'alpha' [package.metadata.ci].tests source input 'alpha/src/gen.rs' is its own source, which \
         already selects its tests"
    );
    let other = package("alpha", "alpha/Cargo.toml", Some(r#"{"tests": {"source-inputs": ["beta/src/lib.rs"]}}"#));
    let policy = policy_of(&workspace, &[other]).expect("another package's source");
    assert_eq!(
        policy.object_of("alpha").and_then(|record| record.strings_of("source_inputs")),
        Some(vec!["beta/src/lib.rs".to_owned()])
    );
    let root = package("top", "Cargo.toml", Some(r#"{"tests": {"source-inputs": ["beta/src/lib.rs"]}}"#));
    assert!(message(policy_of(&workspace, &[root])).contains("is its own source"));
}

/// Each malformed shape of one entry, one edit from the control. What the
/// entry names need not exist: that is judged against the files, later.
#[test]
fn package_a_malformed_just_recipes_entry_is_named_with_its_field() {
    const VALID: &str = r#"{"path": "just/x.just", "binary": "b", "test": "m::t", "recipes": ["one", "two"]}"#;
    let check = |entries: &str| validate(&format!(r#"{{"tests": {{"just-recipes": {entries}}}}}"#));
    check(&format!("[{VALID}]")).expect("the control");
    check(&format!("[{}]", VALID.replace(r#"["one", "two"]"#, r#"["two", "one"]"#))).expect("a set has no order");
    check(&format!("[{VALID}, {}]", VALID.replace("m::t", "m::u"))).expect("two tests of one file");
    let path = "field 'path' must be the canonical repository path of a Just file, not";
    for (from, to, expected) in [
        (VALID, "1", "entry 0 must be a table".to_owned()),
        (r#""path": "just/x.just", "#, "", "entry 0 field 'path' must be a non-empty string".to_owned()),
        (r#""just/x.just""#, "null", "entry 0 field 'path' must be a non-empty string".to_owned()),
        (r#""just/x.just""#, r#""""#, "entry 0 field 'path' must be a non-empty string".to_owned()),
        ("just/x.just", "./just/x.just", format!("entry 0 {path} \"./just/x.just\"")),
        ("just/x.just", "/justfile", format!("entry 0 {path} \"/justfile\"")),
        ("just/x.just", "just/x.rs", format!("entry 0 {path} \"just/x.rs\"")),
        (r#""binary": "b", "#, "", "entry 0 field 'binary' must be a non-empty string".to_owned()),
        (r#""b""#, "7", "entry 0 field 'binary' must be a non-empty string".to_owned()),
        (r#""m::t""#, r#"" ""#, "entry 0 field 'test' must be a non-empty string".to_owned()),
        (r#", "recipes": ["one", "two"]"#, "", "entry 0 field 'recipes' must be a list of recipe names".to_owned()),
        (r#"["one", "two"]"#, r#""one""#, "entry 0 field 'recipes' must be a list of recipe names".to_owned()),
        (r#"["one", "two"]"#, "null", "entry 0 field 'recipes' must be a list of recipe names".to_owned()),
        (r#"["one", "two"]"#, "[]", "entry 0 field 'recipes' names no recipe".to_owned()),
        (r#""two""#, "2", "entry 0 field 'recipes' item 1 must be a recipe name".to_owned()),
        (
            r#"["one", "two"]"#,
            "[1]",
            "entry 0 field 'recipes' item 0 must be a recipe name".to_owned(),
        ),
        (r#""two""#, r#""one""#, "entry 0 field 'recipes' names 'one' twice".to_owned()),
        (r#""binary""#, r#""extra": 1, "binary""#, "entry 0 has unknown field 'extra'".to_owned()),
    ] {
        assert_eq!(VALID.matches(from).count(), 1, "{from}");
        let error = message(check(&format!("[{}]", VALID.replacen(from, to, 1))));
        assert_eq!(error, format!("package 'a' [package.metadata.ci].tests field 'just-recipes' {expected}"));
    }
    let error = message(check(&format!("[{VALID}, {VALID}]")));
    assert!(error.ends_with("entry 1 repeats an earlier entry's path, binary, and test"), "{error}");
}

#[test]
fn package_just_recipes_reach_the_policy_record_only_when_declared() {
    let entry = r#"[{"path": "justfile", "binary": "b", "test": "t", "recipes": ["one"]}]"#;
    let declaring = package("alpha", "alpha/Cargo.toml", Some(&format!(r#"{{"tests": {{"just-recipes": {entry}}}}}"#)));
    let policy = policy_of(&Memory::new(), &[declaring, package("beta", "beta/Cargo.toml", None)]).expect("a policy");
    assert!(!policy.object_of("beta").expect("beta").contains("just_recipes"));
    let declared = declared_just_recipes(&policy).expect("declarations");
    assert_eq!(declared.len(), 1);
    assert_eq!((declared[0].package.as_str(), declared[0].path.as_str()), ("alpha", "justfile"));
    assert_eq!(declared[0].recipes, ["one"]);
}

#[test]
fn package_source_inputs_must_be_normalized_existing_source() {
    let workspace = Memory::new().with("beta/src/lib.rs", "").with("beta/README.md", "");
    let check = |paths: &str| {
        validate_package_ci(
            "a",
            &object(&format!(r#"{{"tests": {{"source-inputs": {paths}}}}}"#)),
            &runner_labels(),
            &workspace,
            today(),
        )
    };
    check(r#"["beta/src/lib.rs"]"#).expect("valid");
    assert!(message(check(r#"["beta/src/lib.rs", "beta/src/lib.rs"]"#)).contains("has duplicates"));
    assert!(message(check(r#"["./beta/src/lib.rs"]"#)).contains("must be a repository-relative path"));
    assert!(message(check(r#"["beta\\src\\lib.rs"]"#)).contains("must be a repository-relative path"));
    assert!(message(check(r#"["beta/README.md"]"#)).contains("is not source"));
    assert_eq!(
        message(check(r#"["beta/src/gone.rs"]"#)),
        "package 'a' [package.metadata.ci].tests source input 'beta/src/gone.rs' does not exist; drop or rename the \
         stale declaration"
    );
}

// ---------------------------------------------------------------------------
// ArchiveIncludeAndSidecarPolicyTests
// ---------------------------------------------------------------------------

fn validate_tests(tests: &str) -> Result<()> {
    validate_package_ci(
        "alpha",
        &object(&format!(r#"{{"tests": {tests}}}"#)),
        &runner_labels(),
        &with_sidecars(),
        today(),
    )
}

#[test]
fn archive_a_profile_relative_include_with_platform_placeholders_is_accepted() {
    validate_tests(
        r#"{"archive-includes": ["examples/discovery_probe", "{DLL_PREFIX}archive_portability_dylib{DLL_SUFFIX}",
            "tools/probe{EXE_SUFFIX}"]}"#,
    )
    .expect("valid");
}

#[test]
fn archive_an_absolute_include_is_refused() {
    for entry in ["/etc/passwd", "C:/Windows/system32/cmd.exe"] {
        let error = message(validate_tests(&format!(r#"{{"archive-includes": ["{entry}"]}}"#)));
        assert!(error.contains("relative"), "{entry}: {error}");
    }
}

#[test]
fn archive_an_include_that_escapes_the_target_directory_is_refused() {
    let error = message(validate_tests(r#"{"archive-includes": ["../../etc/passwd"]}"#));
    assert_eq!(
        error,
        "package 'alpha' [package.metadata.ci].tests archive include '../../etc/passwd' escapes the target directory"
    );
}

#[test]
fn archive_a_backslash_spelling_is_refused() {
    let error = message(validate_tests(r#"{"archive-includes": ["examples\\probe"]}"#));
    assert!(error.contains("forward slashes"), "{error}");
    assert!(error.contains(r"'examples\\probe'"), "the entry is quoted as Python's repr: {error}");
}

#[test]
fn archive_an_unknown_placeholder_is_refused() {
    let error = message(validate_tests(r#"{"archive-includes": ["{PROFILE}/probe"]}"#));
    assert!(error.ends_with("uses an unknown placeholder; known: ['{DLL_PREFIX}', '{DLL_SUFFIX}', '{EXE_SUFFIX}']"));
}

#[test]
fn archive_an_include_that_names_its_own_profile_directory_is_refused() {
    for entry in ["debug/examples/probe", "release/probe", "target/debug/probe"] {
        let error = message(validate_tests(&format!(r#"{{"archive-includes": ["{entry}"]}}"#)));
        assert!(error.contains("profile directory"), "{entry}: {error}");
    }
}

#[test]
fn archive_an_empty_or_padded_include_is_refused() {
    for entry in ["", " examples/probe"] {
        let error = message(validate_tests(&format!(r#"{{"archive-includes": ["{entry}"]}}"#)));
        assert!(error.contains("is empty or padded with whitespace"), "{entry:?}: {error}");
    }
}

#[test]
fn archive_includes_must_be_a_list_of_strings() {
    for value in [r#""examples/probe""#, "[1]", r#"{"path": "examples/probe"}"#] {
        assert!(validate_tests(&format!(r#"{{"archive-includes": {value}}}"#)).is_err(), "{value}");
    }
}

#[test]
fn archive_a_sidecar_outside_the_closed_table_is_refused() {
    let error = message(validate_tests(r#"{"sidecars": ["build-whatever-i-like"]}"#));
    assert!(error.contains("unknown build sidecar"), "{error}");
    assert!(error.contains("['build-whatever-i-like']; the vocabulary is closed by .github/ci/sidecars.json: ["));
}

#[test]
fn archive_a_duplicated_sidecar_is_refused() {
    let error = message(validate_tests(r#"{"sidecars": ["harness-broker", "harness-broker"]}"#));
    assert!(error.contains("duplicates"), "{error}");
}

#[test]
fn archive_every_shipped_sidecar_name_is_accepted() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    assert!(repo.join(".github/ci/sidecars.json").is_file());
    let sidecars = load_sidecars(&FsWorkspace::new(repo)).expect("the shipped table loads");
    for name in sidecars.keys().map(key_text) {
        validate_tests(&format!(r#"{{"sidecars": ["{name}"]}}"#)).unwrap_or_else(|error| panic!("{name}: {error}"));
    }
}

#[test]
fn archive_declaring_no_sidecars_never_reads_the_table() {
    validate_sidecars("alpha", &Json::Array(Vec::new()), &Memory::new()).expect("no table needed");
}

#[test]
fn archive_the_shipped_sidecar_table_is_a_closed_well_formed_vocabulary() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    assert!(repo.join(".github/ci/sidecars.json").is_file());
    let sidecars = load_sidecars(&FsWorkspace::new(repo)).expect("the shipped table loads");
    assert!(!sidecars.is_empty());
    for (name, spec) in sidecars.iter() {
        let spec = spec.as_object().expect("a sidecar spec");
        assert!(spec.str_of("package").is_some_and(|package| !package.is_empty()), "{name:?}");
        let bins = spec.strings_of("bins").expect("a list of strings");
        assert!(!bins.is_empty(), "{name:?}");
        assert!(spec.get("features").is_none_or(|features| features.as_array().is_some()), "{name:?}");
        assert!(spec.str_of("reason").is_some_and(|reason| reason.chars().count() > 40), "{name:?}");
    }
}

#[test]
fn archive_a_sidecar_table_from_another_generation_is_refused() {
    let workspace = Memory::new().with(SIDECAR_TABLE, r#"{"schema_version": 99, "sidecars": {}}"#);
    let error = message(load_sidecars(&workspace));
    assert_eq!(
        error,
        format!("{} is sidecar schema version 99, this planner reads 1", workspace.shown(SIDECAR_TABLE))
    );
}

#[test]
fn archive_a_sidecar_table_is_read_strictly() {
    let workspace = Memory::new();
    let shown = workspace.shown(SIDECAR_TABLE);
    assert_eq!(
        message(load_sidecars(&workspace)),
        format!("cannot read the build-sidecar table {shown}: [Errno 2] No such file or directory: '{}'", escaped(&shown))
    );
    for text in [r#"{"schema_version": 1, "sidecars": {}, "sidecars": {}}"#, r#"{"schema_version": 1} x"#] {
        let workspace = Memory::new().with(SIDECAR_TABLE, text);
        assert!(message(load_sidecars(&workspace)).starts_with("cannot read the build-sidecar table"), "{text}");
    }
    for text in [r#"{"schema_version": 1}"#, r#"{"schema_version": 1, "sidecars": null}"#] {
        let workspace = Memory::new().with(SIDECAR_TABLE, text);
        assert_eq!(message(load_sidecars(&workspace)), format!("{shown} field 'sidecars' must be an object"));
    }
    let workspace = Memory::new().with(SIDECAR_TABLE, r#"{"sidecars": {}}"#);
    assert_eq!(
        message(load_sidecars(&workspace)),
        format!("{shown} is sidecar schema version None, this planner reads 1")
    );
}

#[test]
fn archive_a_compile_time_sidecar_never_reappears_as_a_runner_tool() {
    let workspace = with_sidecars();
    let alpha = package(
        "alpha",
        "alpha/Cargo.toml",
        Some(r#"{"tests": {"sidecars": ["darkmatter-md-fixture", "harness-broker"], "runner-tools": ["ai-provider-stubs"]}}"#),
    );
    let policy = policy_of(&workspace, &[alpha]).expect("valid");
    let record = policy.object_of("alpha").expect("a record");
    assert_eq!(
        record.strings_of("sidecars"),
        Some(vec!["darkmatter-md-fixture".to_owned(), "harness-broker".to_owned()])
    );
    assert_eq!(record.strings_of("runner_tools"), Some(vec!["ai-provider-stubs".to_owned()]));
}

// ---------------------------------------------------------------------------
// CompanionRecipeCheckTests
// ---------------------------------------------------------------------------

fn validate_homelab(justfile: &str) -> Result<()> {
    let workspace = Memory::new().with("homelab/justfile", justfile);
    validate_package_ci(
        "a",
        &object(r#"{"tests": {"companion-suites": ["homelab-frontend"]}}"#),
        &runner_labels(),
        &workspace,
        today(),
    )
}

#[test]
fn companion_recipe_a_watch_recipe_does_not_satisfy_the_check() {
    let error = message(validate_homelab("test-frontend-watch:\n    echo watch\n"));
    assert_eq!(
        error,
        "companion suite 'homelab-frontend' expects the canonical recipe 'test-frontend' in homelab/justfile, which \
         does not exist"
    );
}

#[test]
fn companion_recipe_the_real_recipe_definition_satisfies_the_check() {
    validate_homelab("test-frontend:\n    echo test\nlint-frontend:\n    echo lint\n").expect("valid");
}

#[test]
fn companion_recipe_a_recipe_with_parameters_satisfies_the_check() {
    validate_homelab("test-frontend *args=\"\":\n    echo test\nlint-frontend:\n    echo lint\n").expect("valid");
}

#[test]
fn companion_recipe_a_missing_justfile_defines_nothing() {
    let error = message(validate_package_ci(
        "a",
        &object(r#"{"tests": {"companion-suites": ["homelab-frontend"]}}"#),
        &runner_labels(),
        &Memory::new(),
        today(),
    ));
    assert!(error.contains("'test-frontend' in homelab/justfile"), "{error}");
}

#[test]
fn just_sources_lists_the_just_directory_before_the_root_justfile() {
    let workspace = Memory::new()
        .with("justfile", "root:\n")
        .with("just/b.just", "b:\n")
        .with("just/a.just", "a:\n")
        .with("just/notes.md", "no\n")
        .with("just/nested.just/x", "a directory named like a module\n");
    let sources = just_sources(&workspace).expect("readable");
    let paths: Vec<&str> = sources.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["just/a.just", "just/b.just", "justfile"]);
    assert_eq!(just_sources(&Memory::new()), Ok(Vec::new()));
}

// ---------------------------------------------------------------------------
// SuiteOwnershipRegistryTests and CompanionCountsDeclarationTests
// ---------------------------------------------------------------------------

fn declarations(pairs: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    pairs
        .iter()
        .map(|(package, suites)| ((*package).to_owned(), suites.iter().map(|suite| (*suite).to_owned()).collect()))
        .collect()
}

fn companion_entries() -> Vec<(String, Object)> {
    suite_registry()
        .iter()
        .filter_map(|(name, entry)| Some((key_text(name), entry.as_object()?.clone())))
        .filter(|(_, entry)| entry.str_of("kind") == Some("companion"))
        .collect()
}

/// The registry with `fields` merged into `suite`'s entry.
fn mutated(suite: &str, fields: &str) -> Object {
    let mut registry = suite_registry().clone();
    let entry = registry
        .get_mut(suite)
        .and_then(Json::as_object_mut)
        .expect("a registered suite");
    for (key, value) in object(fields).iter() {
        entry.insert(&key_text(key), value.clone());
    }
    registry
}

fn homelab_claims() -> BTreeMap<String, Vec<String>> {
    declarations(&[("homelab-server", &["homelab-frontend"])])
}

#[test]
fn suites_every_registered_suite_has_exactly_one_owner() {
    let expected: BTreeMap<&str, &str> = [
        ("archive-path-guard", "test-toolkit"),
        ("artifact-publisher", "repo-deps"),
        ("distribution", "repo-deps"),
        ("homelab-frontend", "homelab-server"),
        ("test_artifact_binding.py", "repo-deps"),
        ("test_artifact_dirs.py", "repo-deps"),
        ("test_build_status.py", "repo-deps"),
        ("test_ci_local.py", "repo-deps"),
        ("test_ci_planner_launcher.py", "repo-deps"),
        ("test_companion_suites.py", "repo-deps"),
        ("test_completion.py", "repo-deps"),
        ("test_constraints.py", "repo-deps"),
        ("test_cross_check.py", "repo-deps"),
        ("test_diff_scope.py", "repo-deps"),
        ("test_evidence_client.py", "repo-deps"),
        ("test_evidence_cutover.py", "repo-deps"),
        ("test_evidence_retirement.py", "repo-deps"),
        ("test_evidence_reuse.py", "repo-deps"),
        ("test_hosted_observations.py", "repo-deps"),
        ("test_local_evidence.py", "repo-deps"),
        ("test_permission_scope.py", "repo-deps"),
        ("test_post_merge_report.py", "repo-deps"),
        ("test_publish_gaps.py", "repo-deps"),
        ("test_release_path.py", "repo-deps"),
        ("test_resolved_plan.py", "repo-deps"),
        ("test_reuse_validation.py", "repo-deps"),
        ("test_runner_loss.py", "repo-deps"),
        ("test_schema.py", "repo-deps"),
        ("test_seed.py", "repo-deps"),
        ("test_setup_ci_planner.py", "repo-deps"),
        ("test_setup_evidence_client.py", "repo-deps"),
        ("test_start_list.py", "repo-deps"),
        ("test_storage_sample.py", "repo-deps"),
        ("test-audit-typecheck", "test-toolkit"),
        ("test-audit-vitest", "test-toolkit"),
    ]
    .into_iter()
    .collect();
    let entries = companion_entries();
    let owners: BTreeMap<&str, &str> = entries
        .iter()
        .map(|(name, entry)| (name.as_str(), entry.str_of("owner").expect("an owner")))
        .collect();
    assert_eq!(owners, expected);
    let recipeless: Vec<&str> = entries
        .iter()
        .filter(|(_, entry)| {
            entry.str_of("recipe").unwrap_or("").trim().is_empty()
                && entry.str_of("lint_recipe").unwrap_or("").trim().is_empty()
        })
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(recipeless.is_empty(), "{recipeless:?}");
    let environments: BTreeSet<&str> = entries.iter().filter_map(|(_, entry)| entry.str_of("environment")).collect();
    assert_eq!(environments, BTreeSet::from(["ubuntu-latest"]));
}

#[test]
fn suites_an_unknown_suite_name_fails_validation() {
    let problems = validate_suite_registry(suite_registry(), &declarations(&[("homelab-server", &["no-such-suite"])]));
    let problem = problems
        .iter()
        .find(|problem| problem.contains("no-such-suite"))
        .expect("named");
    assert!(
        problem.starts_with(
            "package(s) ['homelab-server'] declare suite 'no-such-suite', which is not registered; registered: \
             ['archive-path-guard', "
        ),
        "{problem}"
    );
}

#[test]
fn suites_a_doubly_owned_suite_fails_validation() {
    let problems = validate_suite_registry(
        suite_registry(),
        &declarations(&[("homelab-server", &["homelab-frontend"]), ("repo-deps", &["homelab-frontend"])]),
    );
    assert!(problems.contains(
        &"suite 'homelab-frontend' is declared by ['homelab-server', 'repo-deps']; a suite has exactly one owner, \
          or one owner's success hides another's skip"
            .to_owned()
    ));
}

#[test]
fn suites_a_recipe_less_suite_fails_validation() {
    let registry = mutated("homelab-frontend", r#"{"recipe": "", "lint_recipe": ""}"#);
    let problems = validate_suite_registry(&registry, &homelab_claims());
    assert!(problems.contains(
        &"suite 'homelab-frontend' declares no canonical recipe, so it would be registered and silently never run"
            .to_owned()
    ));
}

#[test]
fn suites_a_lint_only_suite_is_a_valid_registration() {
    let entry = suite_registry().object_of("archive-path-guard").expect("registered").clone();
    assert!(!entry.contains("recipe"));
    assert!(entry.str_of("lint_recipe").is_some_and(|recipe| !recipe.trim().is_empty()));
    let mut registry = Object::new();
    registry.insert("archive-path-guard", entry);
    assert!(
        validate_suite_registry(&registry, &declarations(&[("test-toolkit", &["archive-path-guard"])])).is_empty()
    );
    assert!(companion_records(&["archive-path-guard".to_owned()], "ubuntu-latest", "L1").is_empty());
}

#[test]
fn suites_a_registered_suite_nobody_declares_fails_validation() {
    let problems = validate_suite_registry(suite_registry(), &BTreeMap::new());
    assert!(problems.contains(
        &"companion suite 'homelab-frontend' is registered to 'homelab-server' but no package declares it, so \
          nothing schedules it"
            .to_owned()
    ));
}

#[test]
fn suites_every_registered_python_suite_names_a_shipped_file() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    let scripts = repo.join("scripts/ci");
    let missing: Vec<String> = companion_entries()
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| name.ends_with(".py") && !scripts.join(name).is_file())
        .collect();
    assert!(missing.is_empty(), "the registry names Python suites that do not exist: {missing:?}");
}

#[test]
fn suites_a_suite_declared_by_someone_other_than_its_owner_fails_validation() {
    let problems = validate_suite_registry(suite_registry(), &declarations(&[("repo-deps", &["homelab-frontend"])]));
    assert!(problems.contains(
        &"suite 'homelab-frontend' is declared by 'repo-deps' but registered to 'homelab-server'".to_owned()
    ));
}

#[test]
fn suites_an_unknown_suite_kind_fails_validation() {
    let problems = validate_suite_registry(&mutated("homelab-frontend", r#"{"kind": "typescript"}"#), &homelab_claims());
    assert!(problems.contains(
        &"suite 'homelab-frontend' declares kind 'typescript'; the vocabulary is closed: ['cargo', 'companion', 'maintenance']"
            .to_owned()
    ));
}

#[test]
fn suites_a_companion_on_an_unknown_environment_fails_validation() {
    let problems = validate_suite_registry(
        &mutated("homelab-frontend", r#"{"environment": "ubuntu-24.04"}"#),
        &homelab_claims(),
    );
    assert!(problems.contains(
        &"companion suite 'homelab-frontend' declares environment 'ubuntu-24.04', which is not a policy \
          environment: ['macos-latest', 'ubuntu-latest', 'windows-latest', 'wsl2-ubuntu']"
            .to_owned()
    ));
}

#[test]
fn suites_a_cargo_suite_pinned_to_one_environment_fails_validation() {
    let problems = validate_suite_registry(
        &mutated("repo-deps-l1", r#"{"environment": "ubuntu-latest"}"#),
        &homelab_claims(),
    );
    assert!(problems.contains(
        &"cargo suite 'repo-deps-l1' declares environment 'ubuntu-latest'; a cargo suite runs wherever its owner's \
          policy places its cells, spelled '*'"
            .to_owned()
    ));
}

#[test]
fn suites_an_ownerless_entry_fails_validation() {
    let problems = validate_suite_registry(&mutated("test-audit-vitest", r#"{"owner": "  "}"#), &homelab_claims());
    assert!(problems.contains(&"suite 'test-audit-vitest' declares no owning package".to_owned()));
}

#[test]
fn suites_a_missing_kind_and_environment_are_named_as_python_none_and_empty() {
    let mut registry = Object::new();
    registry.insert("bare", object(r#"{"owner": "x", "recipe": "r"}"#));
    let problems = validate_suite_registry(&registry, &BTreeMap::new());
    assert_eq!(
        problems,
        [
            "suite 'bare' declares kind None; the vocabulary is closed: ['cargo', 'companion', 'maintenance']",
            "cargo suite 'bare' declares environment ''; a cargo suite runs wherever its owner's policy places its \
             cells, spelled '*'",
        ]
    );
}

fn counts_entry(overrides: &str) -> Object {
    let mut entry = object(
        r#"{"owner": "homelab-server", "kind": "companion", "environment": "ubuntu-latest",
            "recipe": "cd homelab && just test-frontend", "counts": "vitest",
            "counts_args": "--reporter=json --outputFile={out}"}"#,
    );
    for (key, value) in object(overrides).iter() {
        entry.insert(&key_text(key), value.clone());
    }
    let mut registry = Object::new();
    registry.insert("homelab-frontend", entry);
    registry
}

#[test]
fn counts_every_shipped_companion_declares_one_of_the_two_states() {
    for (name, entry) in companion_entries() {
        assert_eq!(companion_counts_problems(&name, &entry), Vec::<String>::new(), "{name}");
    }
}

#[test]
fn counts_a_strategy_with_no_output_argument_fails_validation() {
    let problems = validate_suite_registry(&counts_entry(r#"{"counts_args": "--reporter=json"}"#), &homelab_claims());
    assert_eq!(
        problems,
        ["companion suite 'homelab-frontend' declares a counts strategy but no `counts_args` naming {out}, so its \
          runner has nowhere to read counts from"]
    );
}

#[test]
fn counts_an_unknown_counts_strategy_fails_validation() {
    let problems = validate_suite_registry(&counts_entry(r#"{"counts": "tap"}"#), &homelab_claims());
    assert_eq!(
        problems,
        ["companion suite 'homelab-frontend' declares counts strategy 'tap'; the vocabulary is closed: ['json', \
          'vitest']"]
    );
}

#[test]
fn counts_an_unmeasurable_suite_without_a_reason_fails_validation() {
    let problems = validate_suite_registry(&counts_entry(r#"{"counts": null, "counts_args": null}"#), &homelab_claims());
    assert!(problems.iter().any(|problem| problem.contains("never `0`")), "{problems:?}");
    let reasoned = counts_entry(r#"{"counts": null, "counts_reason": "typecheck gate reports no test counts"}"#);
    assert!(validate_suite_registry(&reasoned, &homelab_claims()).is_empty());
}

// ---------------------------------------------------------------------------
// companion_records
// ---------------------------------------------------------------------------

#[test]
fn companion_records_attach_to_the_declared_environment_sorted_and_deduplicated() {
    let names = ["test_schema.py", "homelab-frontend", "test_schema.py"].map(str::to_owned);
    let records = companion_records(&names, "ubuntu-latest", "L1");
    let attached: Vec<&str> = records.iter().filter_map(|record| record.str_of("name")).collect();
    assert_eq!(attached, ["homelab-frontend", "test_schema.py"]);
    assert_eq!(
        compact(&Json::Object(records[0].clone())),
        r#"{"name":"homelab-frontend","recipe":"cd homelab && just test-frontend","environment":"ubuntu-latest","counts":"vitest","counts_args":"--reporter=json --outputFile={out}"}"#
    );
    assert!(companion_records(&names, "macos-latest", "L1").is_empty());
    assert!(companion_records(&["repo-deps-l1".to_owned(), "nope".to_owned()], "ubuntu-latest", "L1").is_empty());
}

#[test]
fn companion_records_a_lint_half_expects_no_counts() {
    let records = companion_records(&["homelab-frontend".to_owned(), "test_schema.py".to_owned()], "ubuntu-latest", "lint");
    assert_eq!(records.len(), 1, "a suite without a lint_recipe has no lint half");
    assert_eq!(
        compact(&Json::Object(records[0].clone())),
        r#"{"name":"homelab-frontend","recipe":"cd homelab && just lint-frontend","environment":"ubuntu-latest","counts":null,"counts_reason":"a lint gate reports no test counts"}"#
    );
}

#[test]
fn companion_records_an_uncounted_suite_carries_its_reason() {
    let records = companion_records(&["test-audit-typecheck".to_owned()], "ubuntu-latest", "L1");
    assert_eq!(records[0].get("counts"), Some(&Json::Null));
    assert_eq!(records[0].str_of("counts_reason"), Some("typecheck gate reports no test counts"));
}

// ---------------------------------------------------------------------------
// SuiteOwnershipCorpusTests: the registry against the workspace's manifests
// ---------------------------------------------------------------------------

/// The live checkout's package policy, from the `cargo metadata` the frozen
/// `dispatch-full` corpus case recorded, rebased onto the real root.
///
/// Each member's `companion-suites` is read from its live manifest instead:
/// the registry under test is the live one, and the frozen metadata still
/// declares the suites retired with the Python planner.
fn corpus_policy(repo: &Path, case: &Path, blobs: &Path) -> Object {
    let case = json(&std::fs::read_to_string(case).expect("the corpus case"));
    let tape = case
        .as_object()
        .and_then(|case| case.array_of("tapes"))
        .and_then(|tapes| {
            tapes.iter().filter_map(Json::as_object).find(|tape| {
                tape.array_of("argv").and_then(|argv| argv.first()).and_then(Json::as_str) == Some("cargo")
            })
        })
        .expect("a cargo metadata tape");
    let digest = tape.str_of("stdout").expect("a stdout blob");
    let text = std::fs::read_to_string(blobs.join(digest)).expect("the metadata blob");
    let root_text = compact(&Json::string(&repo.display().to_string()));
    let metadata = object(&text.replace("{root}", &root_text[1..root_text.len() - 1]));
    let members: BTreeSet<String> = metadata.strings_of("workspace_members").expect("members").into_iter().collect();
    let packages: Vec<Object> = metadata
        .array_of("packages")
        .expect("packages")
        .iter()
        .filter_map(Json::as_object)
        .filter(|package| package.str_of("id").is_some_and(|id| members.contains(id)))
        .cloned()
        .map(with_live_companions)
        .collect();
    let environments = load_environments(&FsWorkspace::new(repo), ".github/ci/environments.json", today())
        .expect("the shipped table loads");
    let labels: BTreeSet<String> = environments
        .iter()
        .filter_map(|environment| environment.str_of("runner").map(str::to_owned))
        .collect();
    package_ci_policy(packages.iter(), &labels, &FsWorkspace::new(repo), today()).expect("the workspace's policy")
}

/// `package` with its `metadata.ci.tests.companion-suites` replaced by the
/// list its manifest (at the rebased `manifest_path`) declares now.
fn with_live_companions(mut package: Object) -> Object {
    let manifest = package.str_of("manifest_path").expect("a manifest path").to_owned();
    let text = std::fs::read_to_string(&manifest).expect("the live manifest");
    let table: toml::Table = toml::from_str(&text).expect("a TOML manifest");
    let live: Vec<String> = ["package", "metadata", "ci", "tests", "companion-suites"]
        .iter()
        .try_fold(&toml::Value::Table(table.clone()), |value, key| value.get(key))
        .and_then(toml::Value::as_array)
        .map(|suites| suites.iter().filter_map(toml::Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let tests = ["metadata", "ci", "tests"].iter().try_fold(&mut package, |object, key| {
        object.get_mut(key).and_then(Json::as_object_mut)
    });
    if let Some(tests) = tests {
        if live.is_empty() {
            tests.remove("companion-suites");
        } else {
            tests.insert("companion-suites", ci_planner::doc::strings(live));
        }
    }
    package
}

fn declared_companions(policy: &Object) -> BTreeMap<String, Vec<String>> {
    policy
        .iter()
        .filter_map(|(name, record)| {
            let suites = record.as_object()?.strings_of("companion_suites")?;
            (!suites.is_empty()).then(|| (key_text(name), suites))
        })
        .collect()
}

#[test]
fn corpus_every_registered_owner_is_a_workspace_member_and_claims_its_suites() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    let fixtures = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let policy = corpus_policy(&repo, &fixtures.join("cases/dispatch-full/case.json"), &fixtures.join("blobs"));
    let members: BTreeSet<String> = policy.keys().map(key_text).collect();
    let orphans: BTreeSet<&str> = suite_registry()
        .iter()
        .filter_map(|(_, entry)| entry.as_object()?.str_of("owner"))
        .filter(|owner| !members.contains(*owner))
        .collect();
    assert!(orphans.is_empty(), "suites owned by non-members: {orphans:?}");

    let claims = declared_companions(&policy);
    for (package, suites) in &claims {
        for suite in suites {
            let owner = suite_registry().object_of(suite).and_then(|entry| entry.str_of("owner"));
            assert_eq!(owner, Some(package.as_str()), "{package} declares companion suite '{suite}'");
        }
    }
    let mut declared = Object::new();
    for (name, entry) in suite_registry().iter() {
        let name = key_text(name);
        if claims.values().any(|suites| suites.contains(&name)) {
            declared.insert(&name, entry.clone());
        }
    }
    assert_eq!(validate_suite_registry(&declared, &claims), Vec::<String>::new());
}

/// The shipped registry judged against the workspace manifests' real
/// `companion-suites` claims, as planning judges it: every registered
/// companion and maintenance suite is claimed exactly once, by its owner.
#[test]
fn suites_the_shipped_registry_validates_against_the_workspace_manifests_claims() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    let fixtures = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let policy = corpus_policy(&repo, &fixtures.join("cases/dispatch-full/case.json"), &fixtures.join("blobs"));
    let problems = ownership_problems(&policy, &FsWorkspace::new(&repo)).expect("stat the checkout");
    assert_eq!(problems, Vec::<String>::new());
}

/// The whole shipped registry against the `companion-suites` the
/// repository's claiming manifests declare now, read by literal path so an
/// edit to any of them reschedules this test: every companion and
/// maintenance suite is claimed exactly once, by its registered owner.
#[test]
fn suites_the_whole_shipped_registry_validates_against_the_repository_manifests() {
    let manifests = [
        std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join("../../scripts/Cargo.toml")),
        std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join("../../tools/test-toolkit/Cargo.toml")),
        std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join("../../homelab/server/Cargo.toml")),
    ];
    let mut claims: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for manifest in manifests {
        let table: toml::Value = toml::from_str(&manifest.expect("a claiming manifest")).expect("TOML");
        let name = table.get("package").and_then(|package| package.get("name")).and_then(toml::Value::as_str);
        let suites: Vec<String> = ["package", "metadata", "ci", "tests", "companion-suites"]
            .iter()
            .try_fold(&table, |value, key| value.get(key))
            .and_then(toml::Value::as_array)
            .expect("a companion-suites list")
            .iter()
            .filter_map(toml::Value::as_str)
            .map(str::to_owned)
            .collect();
        claims.insert(name.expect("a package name").to_owned(), suites);
    }
    let owners: BTreeSet<&str> =
        suite_registry().iter().filter_map(|(_, entry)| entry.as_object()?.str_of("owner")).collect();
    let read: BTreeSet<&str> = claims.keys().map(String::as_str).collect();
    assert_eq!(owners, read, "every registered owner's manifest is read here");
    assert_eq!(validate_suite_registry(suite_registry(), &claims), Vec::<String>::new());
}

// ---------------------------------------------------------------------------
// Suite ownership at the planning boundary: `calculate_scope` over an
// in-memory checkout
// ---------------------------------------------------------------------------

mod ownership {
    use ci_planner::PlanError;
    use ci_planner::doc::ObjectExt;
    use ci_planner::selection::scope::ScopeInputs;

    use crate::selection::scope::{
        DISTRIBUTION_RECIPE, Fixture, Member, cell, inputs, member, read, registered_companions, suite_list,
    };

    const REFUSAL: &str = "the suite registrations are not claimed as registered: ";
    const SUITE: &str = "test_schema.py";
    const OWNER_SOURCE: &str = "scripts/src/lib.rs";

    fn claiming(name: &'static str, directory: &'static str, claims: &[String]) -> Member {
        member(name, directory, &["lib", "bin", "test"])
            .ci(&format!(r#"{{"tests": {{"tiers": ["L1"], "companion-suites": {}}}}}"#, suite_list(claims)))
    }

    /// `repo-deps` claiming every companion the registry gives it, except
    /// those in `except`.
    fn repo_deps_without(except: &[&str]) -> Member {
        let claims: Vec<String> = registered_companions("repo-deps").into_iter().filter(|name| !except.contains(&name.as_str())).collect();
        claiming("repo-deps", "scripts", &claims)
    }

    /// A checkout of `members` holding the root recipe the `distribution`
    /// suite names.
    fn registered(members: &[Member]) -> Fixture {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let (path, recipe) = DISTRIBUTION_RECIPE;
        Fixture::new(&table, members).file(path, recipe)
    }

    /// A diff, a full run, and a release plan of every member.
    fn every_mode(members: &[Member]) -> Vec<(&'static str, ScopeInputs)> {
        let names: Vec<String> = members.iter().map(|member| member.name.to_owned()).collect();
        let mut full = inputs(&[], Some("push"));
        full.force_all = true;
        let release = ScopeInputs {
            release_packages: Some(names.clone()),
            release_eligible: names.into_iter().collect(),
            ..inputs(&[], None)
        };
        vec![("diff", inputs(&[OWNER_SOURCE], Some("pull_request"))), ("full run", full), ("release readiness", release)]
    }

    #[track_caller]
    fn refused_everywhere(members: &[Member], expected: &str) {
        let fixture = registered(members);
        for (label, scope) in every_mode(members) {
            match fixture.scope(&scope) {
                Err(PlanError::Runtime(message)) => {
                    assert!(message.starts_with(REFUSAL), "{label}: {message}");
                    assert!(message.contains(expected), "{label}: {message}");
                }
                other => panic!("{label}: expected a refusal naming {expected:?}, got {other:?}"),
            }
        }
    }

    fn companion_names(cell: &ci_planner::doc::Object) -> Vec<String> {
        cell.array_of("companions")
            .unwrap_or_default()
            .iter()
            .filter_map(|companion| companion.as_object()?.str_of("name").map(str::to_owned))
            .collect()
    }

    #[test]
    fn every_suite_claimed_once_by_its_owner_plans_every_mode() {
        let members = [repo_deps_without(&[]), member("alpha-core", "alpha/lib", &["lib"])];
        let fixture = registered(&members);
        for (label, scope) in every_mode(&members) {
            assert!(fixture.scope(&scope).is_ok(), "{label}: {:?}", fixture.scope(&scope).err());
        }
        let plan = fixture.plan(&inputs(&[OWNER_SOURCE], Some("pull_request")));
        let l1 = cell(&plan, "repo-deps", "ubuntu-latest", "L1").expect("the owner's L1 cell");
        assert!(companion_names(l1).contains(&SUITE.to_owned()), "{l1:?}");
    }

    #[test]
    fn a_suite_its_present_owner_does_not_claim_refuses_every_plan() {
        refused_everywhere(
            &[repo_deps_without(&[SUITE])],
            "companion suite 'test_schema.py' is registered to 'repo-deps' but no package declares it",
        );
    }

    #[test]
    fn a_suite_claimed_by_another_package_refuses_every_plan_naming_both() {
        refused_everywhere(
            &[repo_deps_without(&[SUITE]), claiming("alpha-core", "alpha/lib", &[SUITE.to_owned()])],
            "suite 'test_schema.py' is declared by 'alpha-core' but registered to 'repo-deps'",
        );
    }

    #[test]
    fn a_suite_claimed_twice_refuses_every_plan_naming_each_claimant() {
        refused_everywhere(
            &[repo_deps_without(&[]), claiming("alpha-core", "alpha/lib", &[SUITE.to_owned()])],
            "suite 'test_schema.py' is declared by ['alpha-core', 'repo-deps']",
        );
    }

    /// A checkout without a suite's owner models part of the repository: the
    /// unclaimed suite is not judged there.
    #[test]
    fn an_unclaimed_suite_whose_owner_is_absent_is_not_judged() {
        let members = [member("alpha-core", "alpha/lib", &["lib"])];
        let fixture = registered(&members);
        for (label, scope) in every_mode(&members) {
            assert!(fixture.scope(&scope).is_ok(), "{label}: {:?}", fixture.scope(&scope).err());
        }
    }
}

// ---------------------------------------------------------------------------
// SkipPolicySnapshotTests and the baseline's input robustness
// ---------------------------------------------------------------------------

const SKIP_ENTRY: &str = r#"
schema_version = 3

[[skip]]
package = "alpha-core"
environment = "ubuntu-latest"
tier = "L2"
backend = "tmux"
tests = ["alpha-core::level2_renders"]
owner = "@ken"
reason = "no tmux socket on a headless runner"
source_run = "30791562395"
expiry = "2027-10-31"
"#;

fn baseline(text: &str) -> Memory {
    Memory::new().with(BASELINE_POLICY_PATH, text)
}

fn skip_policy(text: &str) -> Result<Object> {
    load_skip_policy(&baseline(text), today())
}

#[test]
fn skip_an_absent_file_and_an_empty_one_snapshot_identically() {
    let absent = load_skip_policy(&Memory::new(), today()).expect("an empty policy");
    let empty = skip_policy("").expect("an empty policy");
    assert_eq!(absent, empty);
    assert_eq!(absent.array_of("entries"), Some(&[][..]));
    assert_eq!(absent.str_of("source"), Some(BASELINE_POLICY_PATH));
    let hash = absent.str_of("content_hash").expect("a hash");
    assert_eq!(hash, biscuit_hash::planned_build_key(""));
    assert!(hash.len() == 16 && hash.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
}

#[test]
fn skip_an_entry_is_carried_with_its_governance_and_the_plans_vocabulary() {
    let policy = skip_policy(SKIP_ENTRY).expect("valid");
    assert_eq!(
        compact(policy.get("entries").expect("entries")),
        r#"[{"package":"alpha-core","environment":"ubuntu-latest","gate":"L2","owner":"@ken","reason":"no tmux socket on a headless runner","source_run":"30791562395","tests":["alpha-core::level2_renders"],"backend":"tmux","expiry":"2027-10-31"}]"#
    );
    let keys: Vec<String> = policy.keys().map(key_text).collect();
    assert_eq!(keys, ["source", "content_hash", "entries"]);
    assert_eq!(policy.str_of("content_hash"), Some(biscuit_hash::planned_build_key(SKIP_ENTRY).as_str()));
}

#[test]
fn skip_the_content_hash_tracks_the_file_and_is_stable() {
    let first = skip_policy(SKIP_ENTRY).expect("valid");
    let again = skip_policy(SKIP_ENTRY).expect("valid");
    assert_eq!(first.get("content_hash"), again.get("content_hash"));
    let edited = skip_policy(&format!("{SKIP_ENTRY}\n# a later owner explains themselves\n")).expect("valid");
    assert_ne!(first.get("content_hash"), edited.get("content_hash"));
}

#[test]
fn skip_an_expired_approval_fails_planning_rather_than_a_producer() {
    let error = message(skip_policy(&SKIP_ENTRY.replace("2027-10-31", "2026-01-31")));
    assert_eq!(
        error,
        ".github/ci/ci-baseline.toml [[skip]] #0 field 'expiry' expired on 2026-01-31. Close the item, or move the \
         date out with a fresh justification — a lapsed bound is a permanent exclusion wearing a temporary label."
    );
}

#[test]
fn skip_an_approval_is_valid_through_its_expiry_day() {
    let text = SKIP_ENTRY.replace("2027-10-31", "2026-07-27");
    load_skip_policy(&baseline(&text), today()).expect("valid on the day it names");
    assert!(load_skip_policy(&baseline(&text), today().next_day().expect("a later day")).is_err());
}

#[test]
fn skip_a_malformed_or_ungoverned_entry_is_refused_by_name() {
    let cases = [
        ("owner", SKIP_ENTRY.replace(r#"owner = "@ken""#, r#"owner = """#), ".github/ci/ci-baseline.toml [[skip]] #0: missing owner"),
        ("source_run", SKIP_ENTRY.replace(r#"source_run = "30791562395""#, ""), ".github/ci/ci-baseline.toml [[skip]] #0: missing source_run"),
        (
            "environment",
            SKIP_ENTRY.replace(r#"environment = "ubuntu-latest""#, r#"environment = "ubuntu-24.04""#),
            ".github/ci/ci-baseline.toml [[skip]] #0: names environment 'ubuntu-24.04', which is not one of \
             ['ubuntu-latest', 'windows-latest', 'macos-latest', 'wsl2-ubuntu']",
        ),
        (
            "tier",
            SKIP_ENTRY.replace(r#"tier = "L2""#, r#"tier = "L4""#),
            ".github/ci/ci-baseline.toml [[skip]] #0: names tier 'L4', which is not one of ['lint', 'check', 'L1', \
             'L2', 'browser']",
        ),
        (
            "schema_version",
            SKIP_ENTRY.replace("schema_version = 3", "schema_version = 2"),
            ".github/ci/ci-baseline.toml: schema_version must be 3, got 2",
        ),
    ];
    for (field, text, expected) in cases {
        let error = message(skip_policy(&text));
        assert!(error.contains(field), "{field}: {error}");
        assert_eq!(error, expected);
    }
}

#[test]
fn skip_unparseable_toml_is_refused_rather_than_read_as_empty() {
    let error = message(skip_policy("schema_version = 3\n[[skip]\n"));
    assert!(error.starts_with(".github/ci/ci-baseline.toml: cannot be parsed: "), "{error}");
}

#[test]
fn skip_the_toml_reader_is_strict() {
    for text in [
        "schema_version = 3\nschema_version = 3\n",
        "schema_version = 3\n[a]\nx = 1\n[a]\ny = 2\n",
        "schema_version = 3\n[[skip]]\npackage = \"a\"\npackage = \"b\"\n",
        "schema_version = 3\ngarbage here\n",
        "schema_version = 3 3\n",
    ] {
        let error = message(skip_policy(text));
        assert!(error.contains("cannot be parsed"), "{text:?}: {error}");
        assert!(error.contains("(at line "), "a located error: {error}");
    }
    let error = message(load_skip_policy(&Memory::new().with(BASELINE_POLICY_PATH, [0xffu8, 0x00]), today()));
    assert!(error.starts_with(".github/ci/ci-baseline.toml: cannot be parsed: 'utf-8' codec"), "{error}");
}

#[test]
fn skip_comments_and_toml_dates_are_accepted() {
    let text = SKIP_ENTRY.replace(r#"expiry = "2027-10-31""#, "expiry = 2027-10-31 # a bare TOML date");
    let policy = skip_policy(&format!("# leading comment\n{text}")).expect("valid");
    let entry = policy.array_of("entries").and_then(|entries| entries[0].as_object()).expect("an entry");
    assert_eq!(entry.str_of("expiry"), Some("2027-10-31"));
    let expired = SKIP_ENTRY.replace(r#"expiry = "2027-10-31""#, "expiry = 2026-01-31");
    assert!(message(skip_policy(&expired)).contains("expired on 2026-01-31"));
    let timed = SKIP_ENTRY.replace(r#"expiry = "2027-10-31""#, "expiry = 2027-10-31T10:00:00");
    assert_eq!(
        message(skip_policy(&timed)),
        ".github/ci/ci-baseline.toml [[skip]] #0 field 'expiry' must be an ISO date (YYYY-MM-DD), got '2027-10-31 \
         10:00:00'"
    );
}

#[test]
fn skip_a_supported_document_with_no_entries_is_valid() {
    for text in ["schema_version = 3\n", "schema_version = 3\nskip = []\n", "# only a comment\n"] {
        let policy = skip_policy(text).expect("valid");
        assert_eq!(policy.array_of("entries"), Some(&[][..]), "{text:?}");
    }
    assert_eq!(message(skip_policy("skip = []\n")), ".github/ci/ci-baseline.toml: schema_version must be 3, got None");
    assert!(message(skip_policy("schema_version = \"3\"\n")).ends_with("got '3'"));
}

#[test]
fn skip_a_non_table_entry_or_skip_list_is_refused() {
    assert_eq!(
        message(skip_policy("schema_version = 3\nskip = [\"x\"]\n")),
        ".github/ci/ci-baseline.toml [[skip]] #0: must be a table"
    );
    assert_eq!(
        message(skip_policy("schema_version = 3\nskip = \"x\"\n")),
        ".github/ci/ci-baseline.toml [[skip]] #0: must be a table"
    );
    assert_eq!(message(skip_policy("schema_version = 3\nskip = 1\n")), "'int' object is not iterable");
}

#[test]
fn skip_optional_fields_are_carried_only_when_present() {
    let bare = SKIP_ENTRY
        .replace("backend = \"tmux\"\n", "backend = \"\"\n")
        .replace("tests = [\"alpha-core::level2_renders\"]\n", "")
        .replace("expiry = \"2027-10-31\"\n", "");
    let policy = skip_policy(&bare).expect("valid");
    let entry = policy.array_of("entries").and_then(|entries| entries[0].as_object()).expect("an entry");
    let keys: Vec<String> = entry.keys().map(key_text).collect();
    assert_eq!(keys, ["package", "environment", "gate", "owner", "reason", "source_run"]);
    let empty_tests = SKIP_ENTRY.replace("tests = [\"alpha-core::level2_renders\"]", "tests = []");
    let policy = skip_policy(&empty_tests).expect("valid");
    let entry = policy.array_of("entries").and_then(|entries| entries[0].as_object()).expect("an entry");
    assert_eq!(entry.array_of("tests"), Some(&[][..]));
}

#[test]
fn skip_the_snapshot_is_narrowed_to_the_cells_the_plan_carries() {
    let policy = skip_policy(SKIP_ENTRY).expect("valid");
    let carried = applicable_skip_entries(
        &policy,
        &[object(r#"{"package": "alpha-core", "environment": "ubuntu-latest", "gate": "L2"}"#)],
    )
    .expect("valid cells");
    assert_eq!(carried.array_of("entries").map(<[Json]>::len), Some(1));
    let elsewhere = applicable_skip_entries(
        &policy,
        &[object(r#"{"package": "web-server", "environment": "ubuntu-latest", "gate": "L1"}"#)],
    )
    .expect("valid cells");
    assert_eq!(elsewhere.array_of("entries"), Some(&[][..]));
    for document in [&carried, &elsewhere] {
        assert_eq!(document.get("source"), policy.get("source"));
        assert_eq!(document.get("content_hash"), policy.get("content_hash"));
        let keys: Vec<String> = document.keys().map(key_text).collect();
        assert_eq!(keys, ["source", "content_hash", "entries"]);
    }
}

#[test]
fn skip_the_shipped_baseline_snapshots() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    assert!(repo.join(".github/ci/ci-baseline.toml").is_file());
    let policy = load_skip_policy(&FsWorkspace::new(repo), today()).expect("the shipped baseline loads");
    assert_eq!(policy.str_of("source"), Some(BASELINE_POLICY_PATH));
    assert!(policy.array_of("entries").is_some());
}

// ---------------------------------------------------------------------------
// validate_expiry
// ---------------------------------------------------------------------------

#[test]
fn expiry_shapes_are_judged_through_the_named_day() {
    let check = |value: Json| validate_expiry("record", "expiry", &value, today());
    assert_eq!(check(Json::string("2026-07-27")), Ok(()));
    assert_eq!(check(Json::string("2027-01-01")), Ok(()));
    assert!(message(check(Json::string("2026-07-26"))).contains("expired on 2026-07-26"));
    for value in [Json::Null, Json::uint(20270101), Json::Bool(true), json("[]")] {
        assert_eq!(
            message(check(value)),
            "record field 'expiry' must be an ISO date string (YYYY-MM-DD)"
        );
    }
    for text in ["", "2027-1-01", "2027-13-01", "2027/01/01", " 2027-01-01"] {
        assert_eq!(
            message(check(Json::string(text))),
            format!("record field 'expiry' must be an ISO date (YYYY-MM-DD), got '{text}'")
        );
    }
}

// ---------------------------------------------------------------------------
// Toolchain, lockfile, package area
// ---------------------------------------------------------------------------

#[test]
fn toolchain_the_channel_is_read_from_rust_toolchain_toml() {
    let workspace = Memory::new().with("rust-toolchain.toml", "[toolchain]\nchannel = \"1.97.1\"\n");
    assert_eq!(rust_channel(&workspace), Ok("1.97.1".to_owned()));
    let indented = Memory::new().with("rust-toolchain.toml", "# pin\n[toolchain]\n  channel=\"nightly-2026-01-01\"\n");
    assert_eq!(rust_channel(&indented), Ok("nightly-2026-01-01".to_owned()));
}

#[test]
fn toolchain_a_missing_file_or_channel_is_refused() {
    let workspace = Memory::new();
    let shown = workspace.shown("rust-toolchain.toml");
    assert_eq!(
        message(rust_channel(&workspace)),
        format!("cannot read the pinned toolchain from {shown}: [Errno 2] No such file or directory: '{}'", escaped(&shown))
    );
    let unpinned = Memory::new().with("rust-toolchain.toml", "[toolchain]\nprofile = \"minimal\"\n");
    assert_eq!(message(rust_channel(&unpinned)), format!("{shown} declares no [toolchain] channel"));
}

#[test]
fn toolchain_the_shipped_pin_is_readable() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    assert!(repo.join("rust-toolchain.toml").is_file());
    let channel = rust_channel(&FsWorkspace::new(repo)).expect("pinned");
    assert!(channel.chars().next().is_some_and(|first| first.is_ascii_digit()), "{channel}");
}

#[test]
fn toolchain_the_lockfile_digest_is_its_planned_build_key() {
    let workspace = Memory::new().with("Cargo.lock", "version = 4\n");
    assert_eq!(lockfile_digest(&workspace), Ok(biscuit_hash::planned_build_key("version = 4\n")));
    let missing = Memory::new();
    assert_eq!(
        message(lockfile_digest(&missing)),
        format!("[Errno 2] No such file or directory: '{}'", escaped(&missing.shown("Cargo.lock")))
    );
}

#[test]
fn area_is_the_manifest_directorys_parent() {
    assert_eq!(package_area("claudine/lib"), Ok("claudine".to_owned()));
    assert_eq!(package_area("claudine/rendezvous/core"), Ok("claudine/rendezvous".to_owned()));
    assert_eq!(package_area("renderable"), Ok("root".to_owned()));
    assert_eq!(package_area("."), Ok("root".to_owned()));
}

#[test]
fn area_a_real_directory_named_root_is_refused() {
    assert_eq!(
        message(package_area("root/lib")),
        "PurePosixPath('root/lib') sits in a directory named 'root', the planner's name for the repository-root \
         area; the two would share one area"
    );
    assert_eq!(package_area("root/deeper/lib"), Ok("root/deeper".to_owned()));
}

// ---------------------------------------------------------------------------
// ReleaseEligibilityTests
// ---------------------------------------------------------------------------

const RELEASE_CONFIG: &str = r#"
[workspace]
release = false
git_only = true
publish = false
release_always = false
pr_branch_prefix = "release-plz-"
git_tag_name = "{{ package }}-v{{ version }}"
git_release_draft = false

[[package]]
name = "git-wt-cli"
release = true

[[package]]
name = "sniff-detection-cli"
release = true
changelog_path = "sniff/cli/CHANGELOG.md"

[[package]]
name = "evidence-client-cli"
release = true

[[package]]
name = "ci-planner-cli"
release = true

[[package]]
name = "darkmatter"
"#;

fn release(text: &str) -> Result<BTreeSet<String>> {
    release_eligible_packages(&Memory::new().with("release-plz.toml", text))
}

#[test]
fn release_the_shipped_configuration_enables_the_approved_set() {
    let repo = biscuit_test_harness::manifest_dir!().join("../..");
    assert!(repo.join("release-plz.toml").is_file());
    let enabled = release_eligible_packages(&FsWorkspace::new(repo)).expect("the shipped configuration loads");
    let expected: BTreeSet<String> = ["ci-planner-cli", "evidence-client-cli", "git-wt-cli", "sniff-detection-cli"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(enabled, expected);
}

#[test]
fn release_a_valid_configuration_enables_exactly_the_released_packages() {
    let enabled = release(RELEASE_CONFIG).expect("valid");
    assert_eq!(enabled.len(), 4);
    assert!(!enabled.contains("darkmatter"));
}

#[test]
fn release_an_invalid_configuration_is_refused_by_that_loader() {
    assert_eq!(
        message(release("[workspace]\nrelease = true\n")),
        "release-plz.toml:workspace.release: must be False, found True"
    );
}

#[test]
fn release_the_workspace_settings_are_located_when_refused() {
    let cases = [
        ("release = false\n", "release = \"no\"\n", "release-plz.toml:workspace.release: must be a boolean, found str"),
        ("git_only = true\n", "", "release-plz.toml:workspace.git_only: is absent"),
        (
            "pr_branch_prefix = \"release-plz-\"\n",
            "pr_branch_prefix = \"rp-\"\n",
            "release-plz.toml:workspace.pr_branch_prefix: must be 'release-plz-', found 'rp-'",
        ),
        (
            "pr_branch_prefix = \"release-plz-\"\n",
            "pr_branch_prefix = \"\"\n",
            "release-plz.toml:workspace.pr_branch_prefix: must not be empty",
        ),
        (
            "git_release_draft = false\n",
            "git_release_draft = 1\n",
            "release-plz.toml:workspace.git_release_draft: must be a string or boolean, found int",
        ),
        (
            "git_release_draft = false\n",
            "git_release_draft = true\n",
            "release-plz.toml:workspace.git_release_draft: must be false; publication refuses draft Releases",
        ),
    ];
    for (from, to, expected) in cases {
        assert_eq!(message(release(&RELEASE_CONFIG.replacen(from, to, 1))), expected, "{to:?}");
    }
    assert_eq!(message(release("[[package]]\nname = \"a\"\n")), "workspace: is absent");
}

#[test]
fn release_package_entries_are_located_when_refused() {
    let head = &RELEASE_CONFIG[..RELEASE_CONFIG.find("[[package]]").expect("packages")];
    let cases = [
        (format!("package = 1\n{head}"), "release-plz.toml:package: must be a list of tables, found int"),
        (format!("package = [1]\n{head}"), "release-plz.toml:package[0]: must be a table, found int"),
        (format!("{head}[[package]]\nrelease = true\n"), "release-plz.toml:package[0].name: is absent"),
        (format!("{head}[[package]]\nname = 3\n"), "release-plz.toml:package[0].name: must be a string, found int"),
        (
            format!("{head}[[package]]\nname = \"a\"\nrelease = \"yes\"\n"),
            "release-plz.toml:package[0].release: must be a boolean, found str",
        ),
        (
            format!("{head}[[package]]\nname = \"a\"\nchangelog_path = \"\"\n"),
            "release-plz.toml:package[0].changelog_path: must not be empty",
        ),
        (
            format!("{head}[[package]]\nname = \"a\"\n[[package]]\nname = \"a\"\n"),
            "release-plz.toml:package[1].name: duplicate package 'a'",
        ),
        (
            format!("{head}[[package]]\nname = \"a\"\nrelease = true\n"),
            "release-plz.toml:package: release-eligible packages must be exactly ['ci-planner-cli', \
             'evidence-client-cli', 'git-wt-cli', 'sniff-detection-cli'], found ['a']",
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(message(release(&text)), expected, "{text}");
    }
    assert_eq!(message(release(head)), "package: is absent");
}

#[test]
fn release_unparseable_or_missing_configuration_is_refused() {
    let error = message(release("[workspace]\nrelease = false\nrelease = false\n"));
    assert!(error.starts_with("release-plz.toml: invalid TOML: "), "{error}");
    let missing = Memory::new();
    assert_eq!(
        message(release_eligible_packages(&missing)),
        format!("[Errno 2] No such file or directory: '{}'", escaped(&missing.shown("release-plz.toml")))
    );
}
