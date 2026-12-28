//! L1 tests for `evidence_client::plan_contract`.
//!
//! Every expected problem list below was produced by running
//! `scripts/ci/schema.py` on the same document, so each case pins the Rust
//! port to the Python's exact text and order. The exceptions are the
//! duplicate-identity problems, a rule the Rust validator adds; their text is
//! the Rust validator's own.

use std::path::Path;

use evidence_client::canonical::{Json, load_strict};
use evidence_client::plan_contract::fields::{self, Fields};
use evidence_client::plan_contract::{
    PolicyDate, blocking_evidence_problems, known_failure_problems, plan_generation_problem, policy_digest,
    release_verdict_problems, reporting_mode, validate_anchor_input, validate_resolved_plan,
};

/// The version-12 plan of `test_schema.plan()`, as
/// `json.dumps` writes it (member order is significant to messages that
/// render a whole object).
const FIXTURE: &str = r#"{"schema_version":12,"base":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","head":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","change_class":"package","change_inventory":{"diff_available":true,"paths":{"configuration":[],"documentation":[],"source":["claudine/lib/src/lib.rs"],"other":[]},"counts":{"configuration":0,"documentation":0,"source":1,"other":0,"total":1},"deleted":[]},"full_scope":false,"full_scope_gates":[],"areas":[{"area":"claudine","selection_reason":"source change under claudine/","packages":["claudine"],"execution_path":"rows"}],"packages":[{"package":"claudine","area":"claudine","selection_reason":"source change in claudine/lib/src/lib.rs","gates":["lint","check","L1"],"targets":["lib","test"],"tiers":["L1"],"test_args":"","check_args":"-p claudine","l2_backends":[],"runner_tools":[],"archive_includes":[],"sidecars":[],"companion_suites":[],"l1_include_slow":false,"native":{}}],"source_packages":["claudine"],"reverse_dependencies":["claudine-cli"],"environments":[{"name":"ubuntu-latest","runner":"ubuntu-latest","native_key":"ubuntu-latest","capabilities":{"tmux":true,"headless_browser":true,"node_pnpm":true,"archive_only":false}},{"name":"windows-latest","runner":"windows-latest","native_key":"windows-latest","capabilities":{"tmux":false,"headless_browser":false,"node_pnpm":false,"archive_only":false}},{"name":"macos-latest","runner":"macos-latest","native_key":"macos-latest","capabilities":{"tmux":true,"headless_browser":false,"node_pnpm":false,"archive_only":false}},{"name":"wsl2-ubuntu","runner":"windows-latest","native_key":"ubuntu-latest","capabilities":{"tmux":false,"headless_browser":false,"node_pnpm":false,"archive_only":true}}],"cells":[{"package":"claudine","area":"claudine","environment":"ubuntu-latest","gate":"L1","execution":"execute","origin":"ci","state":"pending","reusable":true,"target_kinds":["lib","test"],"compile_coverage_from":"L1","selection_reason":"source package on a required environment","build":"0123456789abcdef","profile":"ci"}],"builds":[{"key":"0123456789abcdef","package":"claudine","producer":"ubuntu-latest","artifact":"build-claudine-ubuntu-latest-0123456789abcdef","compatible_environments":["ubuntu-latest"],"compatibility_reason":"x86_64-unknown-linux-gnu archive produced on ubuntu-latest","consumers":[{"environment":"ubuntu-latest","gate":"L1"}],"identity":{"source_commit":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","lockfile":"fedcba9876543210","rust":"1.97.1","nextest":"latest","host":"x86_64-unknown-linux-gnu","target":"x86_64-unknown-linux-gnu","profile":"test","rustflags":"","cargo_config":[],"linker":"cc","archive_format":"tar.zst","package":"claudine","target_kinds":["lib","test"],"features":"","native":[],"archive_includes":[],"sidecars":[]}}],"accepted_evidence":[],"skip_policy":{"source":".github/ci/ci-baseline.toml","content_hash":"0123456789abcdef","entries":[]},"policy_gaps":[],"prohibited_cells":[],"job_estimate":3,"preflight_os":["ubuntu-latest"],"preflight_reason":"package-local change","flags":{}}"#;

fn read(path: &Path) -> Json {
    let bytes = std::fs::read(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
    load_strict(&bytes, 1 << 24).unwrap_or_else(|problem| panic!("load {}: {problem}", path.display()))
}

fn value(text: &str) -> Json {
    load_strict(text.as_bytes(), 1 << 20).unwrap_or_else(|problem| panic!("load {text}: {problem}"))
}

fn fixture() -> Json {
    value(FIXTURE)
}

fn today() -> PolicyDate {
    PolicyDate::parse("2026-11-25").expect("date")
}

/// The member an RFC 6901 pointer names, mutably.
fn target<'a>(document: &'a mut Json, pointer: &str) -> &'a mut Json {
    let mut current = document;
    for token in pointer.split('/').skip(1) {
        current = match current {
            Json::Object(object) => object.get_mut(token).unwrap_or_else(|| panic!("no member {token}")),
            Json::Array(items) => &mut items[token.parse::<usize>().expect("index")],
            other => panic!("cannot descend into {other:?}"),
        };
    }
    current
}

/// The parent of `pointer` and its last token.
fn split(pointer: &str) -> (&str, &str) {
    pointer.rsplit_once('/').expect("pointer")
}

/// Applies `(op, pointer, argument)` edits: `set` a JSON value, `remove` a
/// member, `append` a JSON value, append a `copy` of the member at
/// `argument`, or `reverse` an array.
fn edit(document: &Json, ops: &[(&str, &str, &str)]) -> Json {
    let mut document = document.clone();
    for (op, pointer, argument) in ops {
        match *op {
            "set" => {
                let (parent, last) = split(pointer);
                match target(&mut document, parent) {
                    Json::Object(object) => {
                        object.insert(last, value(argument));
                    }
                    Json::Array(items) => items[last.parse::<usize>().expect("index")] = value(argument),
                    other => panic!("cannot set into {other:?}"),
                }
            }
            "remove" => {
                let (parent, last) = split(pointer);
                let removed = target(&mut document, parent).as_object_mut().and_then(|object| object.remove(last));
                assert!(removed.is_some(), "no member at {pointer}");
            }
            "append" => target(&mut document, pointer).as_array_mut().expect("array").push(value(argument)),
            "copy" => {
                let copied = target(&mut document, argument).clone();
                target(&mut document, pointer).as_array_mut().expect("array").push(copied);
            }
            "reverse" => target(&mut document, pointer).as_array_mut().expect("array").reverse(),
            other => panic!("unknown op {other}"),
        }
    }
    document
}

fn check(name: &str, base: &Json, ops: &[(&str, &str, &str)], judged: &str, historical: bool, expected: &[&str]) {
    let document = edit(base, ops);
    let judged = PolicyDate::parse(judged).expect("date");
    assert_eq!(validate_resolved_plan(&document, judged, historical), expected, "{name}");
}

fn check_direct(name: &str, kind: &str, where_: &str, document: &str, keys: &[&str], expected: &[&str]) {
    let document = value(document);
    let found = match kind {
        "anchor" => validate_anchor_input(&document),
        "verdict" => release_verdict_problems(where_, &document),
        "blocking" => blocking_evidence_problems(where_, &document, keys),
        "known" => known_failure_problems(where_, &document),
        "generation" => plan_generation_problem(&document).into_iter().collect(),
        other => panic!("unknown validator {other}"),
    };
    assert_eq!(found, expected, "{name}");
}

#[test]
fn the_frozen_plan_list_is_the_reference_corpus() {
    let cases = biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases");
    let mut found: Vec<String> = std::fs::read_dir(&cases)
        .expect("read the reference corpus")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.join("plan.json").is_file())
        .map(|path| path.file_name().expect("name").to_string_lossy().into_owned())
        .collect();
    found.sort();
    assert_eq!(found, FROZEN_PLANS);
}

#[test]
fn field_tables_match_the_shipped_contract() {
    let contract = read(&biscuit_test_harness::manifest_dir!().join("../../.github/ci/schemas/contract.json"));
    let at = |section: &str, name: &str| -> Json {
        contract.as_object().and_then(|root| root.get(section)).and_then(Json::as_object)
            .and_then(|section| section.get(name)).cloned()
            .unwrap_or_else(|| panic!("contract.json has no {section}.{name}"))
    };
    let table = |section: &str, name: &str, fields: Fields| {
        let shipped: Vec<(String, bool)> = at(section, name).as_object().expect("table").iter()
            .map(|(key, required)| (key.to_string_lossy(), required.as_bool().expect("flag"))).collect();
        let ported: Vec<(String, bool)> = fields.iter().map(|(key, required)| ((*key).to_owned(), *required)).collect();
        assert_eq!(ported, shipped, "{section}.{name}");
    };
    let list = |section: &str, name: &str, items: &[&str]| {
        let shipped: Vec<String> = at(section, name).as_array().expect("list").iter()
            .map(|item| item.as_str().expect("string").to_owned()).collect();
        assert_eq!(items, shipped, "{section}.{name}");
    };
    for (name, fields) in [
        ("document", fields::RESOLVED_PLAN_FIELDS),
        ("reporting_document", fields::REPORTING_PLAN_FIELDS),
        ("historical_document", fields::HISTORICAL_PLAN_FIELDS),
        ("reporting_requirement", fields::REPORTING_REQUIREMENT_FIELDS),
        ("reporting_coverage", fields::REPORTING_COVERAGE_FIELDS),
        ("reporting_invocation", fields::REPORTING_INVOCATION_FIELDS),
        ("fresh_output_guard", fields::FRESH_OUTPUT_GUARD_FIELDS),
        ("area", fields::AREA_FIELDS),
        ("package", fields::PACKAGE_FIELDS),
        ("cell", fields::CELL_FIELDS),
        ("build", fields::BUILD_FIELDS),
        ("build_consumer", fields::BUILD_CONSUMER_FIELDS),
        ("build_identity", fields::BUILD_IDENTITY_FIELDS),
        ("change_inventory", fields::CHANGE_INVENTORY_FIELDS),
        ("skip_policy", fields::SKIP_POLICY_FIELDS),
        ("skip_entry", fields::SKIP_ENTRY_FIELDS),
        ("coverage_anchor", fields::COVERAGE_ANCHOR_FIELDS),
        ("coverage_source", fields::COVERAGE_SOURCE_FIELDS),
        ("inherited_probe", fields::INHERITED_PROBE_FIELDS),
        ("release_scope", fields::RELEASE_SCOPE_FIELDS),
        ("release_comparison", fields::RELEASE_COMPARISON_FIELDS),
        ("release_verdict", fields::RELEASE_VERDICT_FIELDS),
        ("release_verdict_package", fields::RELEASE_VERDICT_PACKAGE_FIELDS),
        ("release_verdict_violation", fields::RELEASE_VERDICT_VIOLATION_FIELDS),
    ] {
        table("resolved_plan", name, fields);
    }
    table("certification", "anchor", fields::CERTIFICATION_ANCHOR_FIELDS);
    table("certification", "anchor_source", fields::CERTIFICATION_SOURCE_FIELDS);
    list("resolved_plan", "row", fields::ROW_FIELDS);
    list("resolved_plan", "row_sets", fields::ROW_SET_NAMES);
    list("resolved_plan", "reporting_modes", fields::REPORTING_MODES);
    list("certification", "anchor_modes", fields::ANCHOR_MODES);
    list("certification", "anchor_reasons", fields::ANCHOR_REASONS);
    list("certification", "anchor_source_kinds", fields::ANCHOR_SOURCE_KINDS);
    for (name, items) in [
        ("environments", fields::ENVIRONMENTS),
        ("gates", fields::GATES),
        ("build_gates", fields::BUILD_GATES),
        ("target_kinds", fields::TARGET_KINDS),
        ("executions", fields::EXECUTIONS),
        ("origins", fields::ORIGINS),
        ("cell_states", fields::CELL_STATES),
        ("execution_paths", fields::EXECUTION_PATHS),
        ("change_buckets", fields::CHANGE_BUCKETS),
    ] {
        list("vocabulary", name, items);
    }
    assert_eq!(at("vocabulary", "ci_profile").as_str(), Some(fields::CI_PROFILE));
    assert_eq!(at("resolved_plan", "fresh_output_package").as_str(), Some(fields::FRESH_OUTPUT_PACKAGE));
    let reasons = at("resolved_plan", "release_comparison_reasons");
    let shipped: Vec<(String, Vec<String>)> = reasons.as_object().expect("table").iter()
        .map(|(outcome, reasons)| {
            let reasons = reasons.as_array().expect("list").iter().map(|item| item.as_str().expect("string").to_owned());
            (outcome.to_string_lossy(), reasons.collect())
        })
        .collect();
    let ported: Vec<(String, Vec<String>)> = fields::RELEASE_COMPARISON_REASONS.iter()
        .map(|(outcome, reasons)| ((*outcome).to_owned(), reasons.iter().map(|reason| (*reason).to_owned()).collect()))
        .collect();
    assert_eq!(ported, shipped);
}

#[test]
fn reporting_mode_follows_the_gate_and_the_archive_capability() {
    assert_eq!(reporting_mode("lint", true, false), "native");
    assert_eq!(reporting_mode("L1", true, false), "archive");
    assert_eq!(reporting_mode("L2", false, false), "native-or-archive");
    // A companion-only L1 runs on the environment itself, archive-only or not.
    assert_eq!(reporting_mode("L1", true, true), "native");
    assert_eq!(reporting_mode("L1", false, true), "native");
}

#[test]
fn policy_digest_reads_only_the_name_and_the_scheduling_events() {
    // `identity(canonical({"name": ..., "events": sorted(...)}))` from schema.py.
    let scheduled = value(r#"{"name": "windows-latest", "events": ["push", "pull_request"], "runner": "x"}"#);
    let every = value(r#"{"name": "windows-latest", "events": []}"#);
    assert_eq!(
        policy_digest(scheduled.as_object().expect("object")),
        "913c9cfaf2688dbb8044ea236177aec00119aadabaf9705cbbbfe4b24e6866d9"
    );
    assert_eq!(policy_digest(every.as_object().expect("object")), "1d71de2cbe54acf596ce093faf8ec188b41da7890ec9848cc119a8fbd05c77a5");
}

#[test]
fn frozen_plan_a816f1447_proven_push_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/a816f1447-proven-push/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_a816f1447_unproven_push_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/a816f1447-unproven-push/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_apply_hook_evidence_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/apply-hook-evidence/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_dispatch_full_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/dispatch-full/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_post_merge_certified_anchor_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/post-merge-certified-anchor/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_post_merge_full_recovery_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/post-merge-full-recovery/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_post_merge_reopened_cell_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/post-merge-reopened-cell/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_pr_claudine_all_os_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-claudine-all-os/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_pr_darkmatter_ci_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_pr_docs_hook_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-docs-hook/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_pr_feature_resolved_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-feature-resolved/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_push_darkmatter_proven_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/push-darkmatter-proven/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_push_tooling_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/push-tooling/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_release_guard_error_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/release-guard-error/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_release_guard_rejected_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/release-guard-rejected/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_release_readiness_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/release-readiness/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

#[test]
fn frozen_plan_seed_windows_wsl2_validates() {
    let plan = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/seed-windows-wsl2/plan.json"));
    assert_eq!(validate_resolved_plan(&plan, today(), false), Vec::<String>::new());
}

/// The cases above, one `#[test]` each.
const FROZEN_PLANS: &[&str] = &[
    "a816f1447-proven-push",
    "a816f1447-unproven-push",
    "apply-hook-evidence",
    "dispatch-full",
    "post-merge-certified-anchor",
    "post-merge-full-recovery",
    "post-merge-reopened-cell",
    "pr-claudine-all-os",
    "pr-darkmatter-ci",
    "pr-docs-hook",
    "pr-feature-resolved",
    "push-darkmatter-proven",
    "push-tooling",
    "release-guard-error",
    "release-guard-rejected",
    "release-readiness",
    "seed-windows-wsl2",
];

#[test]
fn duplicate_plan_identities_are_refused() {
    let frozen = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json"));
    assert_eq!(validate_resolved_plan(&frozen, today(), false), Vec::<String>::new(), "the unedited control");
    type Ops = &'static [(&'static str, &'static str, &'static str)];
    let cases: &[(&str, Ops, &str)] = &[
        (
            "cell",
            &[("copy", "/cells", "/cells/0")],
            "malformed-receipt: resolved plan cells name cell darkmatter/ubuntu-latest/lint twice; one {package, environment, gate} is exactly one cell",
        ),
        ("package", &[("copy", "/packages", "/packages/0")], "malformed-receipt: resolved plan packages names package 'darkmatter' twice"),
        (
            "environment",
            &[("copy", "/environments", "/environments/0")],
            "malformed-receipt: resolved plan environments names environment 'ubuntu-latest' twice",
        ),
        ("area", &[("copy", "/areas", "/areas/0")], "malformed-receipt: resolved plan areas names area 'darkmatter' twice"),
        (
            "deferred environment",
            &[("copy", "/deferred_environments", "/deferred_environments/0")],
            "malformed-receipt: resolved plan deferred_environments names 'windows-latest' twice",
        ),
        (
            "source package",
            &[("append", "/source_packages", r#""darkmatter""#)],
            "malformed-receipt: resolved plan source_packages names 'darkmatter' twice",
        ),
        (
            "reverse dependency",
            &[("copy", "/reverse_dependencies", "/reverse_dependencies/0")],
            "malformed-receipt: resolved plan reverse_dependencies names 'biscuit-icon-cli' twice",
        ),
        (
            "area package",
            &[("append", "/areas/0/packages", r#""darkmatter""#)],
            "malformed-receipt: area darkmatter packages names 'darkmatter' twice",
        ),
        (
            "build owner",
            &[("copy", "/builds", "/builds/0")],
            "malformed-receipt: build key ",
        ),
        (
            "dispatch row",
            &[("copy", "/rows/darkmatter/test", "/rows/darkmatter/test/0")],
            "conflicting-evidence: resolved plan rows dispatch darkmatter/",
        ),
    ];
    for (name, ops, expected) in cases {
        let problems = validate_resolved_plan(&edit(&frozen, ops), today(), false);
        assert!(problems.iter().any(|problem| problem.starts_with(expected)), "{name}: {problems:#?}");
    }
}

#[test]
fn producing_and_proven_environments_are_refused_when_repeated() {
    let frozen = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-darkmatter-ci/plan.json"));
    let proven = edit(
        &frozen,
        &[("set", "/proven_environments", r#"[{"name":"wsl2-ubuntu","event":"push"},{"name":"wsl2-ubuntu","event":"push"}]"#)],
    );
    let producing = edit(
        &frozen,
        &[(
            "set",
            "/producing_environments",
            r#"[{"name":"ubuntu-latest","for":["macos-latest"]},{"name":"ubuntu-latest","for":["macos-latest"]}]"#,
        )],
    );
    for (field, plan) in [("proven_environments", proven), ("producing_environments", producing)] {
        let problems = validate_resolved_plan(&plan, today(), false);
        let wanted = format!("malformed-receipt: resolved plan {field} names ");
        assert!(
            problems.iter().any(|problem| problem.starts_with(&wanted) && problem.ends_with(" twice")),
            "{field}: {problems:#?}"
        );
    }
}

#[test]
fn frozen_plan_mutations_name_their_rule() {
    let frozen = read(&biscuit_test_harness::manifest_dir!().join("../../ci-planner/tests/fixtures/reference/cases/pr-claudine-all-os/plan.json"));
    check(
        "duplicate cell key",
        &frozen,
        &[(r#"copy"#, r#"/cells"#, r#"/cells/0"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan cells name cell claudine-cli/ubuntu-latest/lint twice; one {package, environment, gate} is exactly one cell"#,
        ],
    );
    check(
        "duplicate dispatch row",
        &frozen,
        &[(r#"copy"#, r#"/rows/claudine/test"#, r#"/rows/claudine/test/0"#)],
        "2026-11-25",
        false,
        &[
            r#"conflicting-evidence: resolved plan rows dispatch claudine/ubuntu-latest/L1 from both claudine/test and claudine/test; one executing cell is exactly one row"#,
        ],
    );
    check(
        "unknown environment",
        &frozen,
        &[(r#"set"#, r#"/cells/0/environment"#, r#""solaris""#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-environment: cell claudine-cli/solaris/lint environment is 'solaris', expected one of ['ubuntu-latest', 'windows-latest', 'macos-latest', 'wsl2-ubuntu']"#,
            r#"malformed-receipt: cell claudine-cli/solaris/lint names environment 'solaris', which the plan's environment table does not carry"#,
        ],
    );
    check(
        "environment dropped from the table",
        &frozen,
        &[(r#"set"#, r#"/environments"#, r#"[{"build": {"archive_format": "tar.zst", "cargo_config": [], "executes": ["ubuntu-latest", "wsl2-ubuntu"], "host": "x86_64-unknown-linux-gnu", "linker": "cc", "nextest": "latest", "profile": "test", "runtime": {"abi": "gnu", "arch": "x86_64", "libc": "glibc", "native_libraries": []}, "rustflags": "", "target": "x86_64-unknown-linux-gnu"}, "capabilities": {"apple-terminal": {"available": false, "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator: WezTerm/Kitty/Apple Terminal need a live desktop session (or a cold-started remote-control server) that no CI runner provides. Packages whose L2 suites drive only these backends render POLICY GAP here and are covered by local test-l2 runs."}, "archive_only": false, "cargo_toolchain": true, "headless_browser": true, "kitty": {"available": false, "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator: WezTerm/Kitty/Apple Terminal need a live desktop session (or a cold-started remote-control server) that no CI runner provides. Packages whose L2 suites drive only these backends render POLICY GAP here and are covered by local test-l2 runs."}, "node_pnpm": true, "tmux": true, "wezterm": {"available": false, "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator: WezTerm/Kitty/Apple Terminal need a live desktop session (or a cold-started remote-control server) that no CI runner provides. Packages whose L2 suites drive only these backends render POLICY GAP here and are covered by local test-l2 runs."}}, "events": ["pull_request", "push", "workflow_dispatch"], "name": "ubuntu-latest", "native_key": "ubuntu-latest", "runner": "ubuntu-latest"}, {"build": {"archive_format": "tar.zst", "cargo_config": [], "executes": ["windows-latest"], "host": "x86_64-pc-windows-msvc", "linker": "link.exe", "nextest": "latest", "profile": "test", "runtime": {"abi": "msvc", "arch": "x86_64", "libc": "msvc", "native_libraries": []}, "rustflags": "", "target": "x86_64-pc-windows-msvc"}, "capabilities": {"apple-terminal": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator: WezTerm/Kitty/Apple Terminal need a live desktop session (or a cold-started remote-control server) that no CI runner provides. Packages whose L2 suites drive only these backends render POLICY GAP here and are covered by local test-l2 runs."}, "archive_only": false, "cargo_toolchain": true, "headless_browser": {"available": false, "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "no headless browser is provisioned on Windows runners; the browser tier is Linux-hosted in CI. Provisioning and validating a Windows browser leg is separately scoped work."}, "kitty": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator: WezTerm/Kitty/Apple Terminal need a live desktop session (or a cold-started remote-control server) that no CI runner provides. Packages whose L2 suites drive only these backends render POLICY GAP here and are covered by local test-l2 runs."}, "node_pnpm": false, "tmux": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "no L2 terminal backend is provisionable on Windows: TmuxHarness::available() is which(\"tmux\") and tmux has no Windows port, while WezTerm/Kitty/Apple Terminal need a live GUI session. The headless wezterm-mux-server spike (plan 2.3) is deferred, separately scoped work."}, "wezterm": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2027-01-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator: WezTerm/Kitty/Apple Terminal need a live desktop session (or a cold-started remote-control server) that no CI runner provides. Packages whose L2 suites drive only these backends render POLICY GAP here and are covered by local test-l2 runs."}}, "events": ["push", "workflow_dispatch"], "name": "windows-latest", "native_key": "windows-latest", "runner": "windows-latest"}, {"build": {"nextest": "latest", "runtime": {"abi": "gnu", "arch": "x86_64", "libc": "glibc", "native_libraries": []}}, "capabilities": {"apple-terminal": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2026-12-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator; the WSL2 guest runs a prebuilt archive with no desktop session. Same class as the tmux gap."}, "archive_only": true, "cargo_toolchain": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2026-12-31", "owner": "@yankeeinlondon", "reason": "the WSL2 leg runs a prebuilt nextest archive: the guest has no cargo or rustc, and its /bin/sh is dash. A suite that shells out to `cargo` or a `just` recipe therefore cannot run here, however its binaries got into the archive. Installing a toolchain in the guest would defeat the archive design the leg exists to exercise."}, "headless_browser": {"available": false, "expiry": "2026-12-31", "owner": "@yankeeinlondon", "reason": "the WSL2 leg runs a prebuilt nextest archive in a guest with no browser provisioning; the browser tier is Linux-hosted in CI."}, "kitty": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2026-12-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator; the WSL2 guest runs a prebuilt archive with no desktop session. Same class as the tmux gap."}, "node_pnpm": false, "tmux": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2026-12-31", "owner": "@yankeeinlondon", "reason": "the WSL2 leg runs a prebuilt nextest archive (plan 2.2): the guest has no cargo or rustc, so it cannot build the biscuit-harness-broker binary the L2 tier needs, and no terminal server runs there. Installing tmux in the guest would satisfy which(\"tmux\") while executing zero L2 tests \u2014 the non-evidence plan 1.1 rejects. Closes when the broker ships inside the archive and the guest starts a tmux server; tractable without solving the Windows backend problem, hence the earlier expiry."}, "wezterm": {"available": false, "closes": "features/2026-10-26-next-gen-pipeline", "expiry": "2026-12-31", "owner": "@yankeeinlondon", "reason": "GUI terminal emulator; the WSL2 guest runs a prebuilt archive with no desktop session. Same class as the tmux gap."}}, "events": ["push", "workflow_dispatch"], "name": "wsl2-ubuntu", "native_key": "ubuntu-latest", "runner": "windows-latest"}]"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-environment: build claudine-cli/macos-latest/c467bbedda67ac47 names producer 'macos-latest', which is not in the plan's environment table"#,
            r#"malformed-receipt: cell claudine-cli/macos-latest/L1 names environment 'macos-latest', which the plan's environment table does not carry"#,
            r#"malformed-receipt: cell claudine-cli/macos-latest/L2 names environment 'macos-latest', which the plan's environment table does not carry"#,
        ],
    );
    check(
        "digest spelled in uppercase",
        &frozen,
        &[(r#"set"#, r#"/skip_policy/content_hash"#, r#""AAD7F88C35EA411C""#)],
        "2026-11-25",
        false,
        &[
            r#"skip-policy-provenance: resolved plan skip_policy content_hash 'AAD7F88C35EA411C' is not a content digest"#,
        ],
    );
    check(
        "dangling build reference",
        &frozen,
        &[(r#"set"#, r#"/cells/1/build"#, r#""ffffffffffffffff""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine-cli/ubuntu-latest/L1 references build 'ffffffffffffffff', which the plan does not carry"#,
            r#"malformed-receipt: build claudine-cli/171559490505079c lists consumers [('ubuntu-latest', 'L1'), ('ubuntu-latest', 'L2'), ('wsl2-ubuntu', 'L1')] but the cells referencing it are [('ubuntu-latest', 'L2'), ('wsl2-ubuntu', 'L1')]"#,
        ],
    );
    check(
        "approval valid through its expiry day",
        &frozen,
        &[(r#"append"#, r#"/skip_policy/entries"#, r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "owner": "ken", "reason": "flaky", "source_run": "123", "expiry": "2026-12-01"}"#)],
        "2026-12-01",
        false,
        &[
        ],
    );
    check(
        "approval expired the day after",
        &frozen,
        &[(r#"append"#, r#"/skip_policy/entries"#, r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "owner": "ken", "reason": "flaky", "source_run": "123", "expiry": "2026-12-01"}"#)],
        "2026-12-02",
        false,
        &[
            r#"skip-policy-expired: resolved plan skip_policy entry 0 expired on 2026-12-01; an expired approval is refused at planning time, not discovered by a producer"#,
        ],
    );
    check(
        "unsorted bucket",
        &frozen,
        &[(r#"reverse"#, r#"/change_inventory/paths/source"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory source is not sorted"#,
        ],
    );
    check(
        "unknown schema version",
        &frozen,
        &[(r#"set"#, r#"/schema_version"#, r#"16"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-schema-version: resolved plan is version 16, this tool writes 14 and reads 10, 11, 12, 13, 14, 15"#,
        ],
    );
    check(
        "reporting arrays on version 10",
        &frozen,
        &[(r#"set"#, r#"/reporting_environments"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan version 10 carries 'reporting_environments', which only version 11 defines"#,
        ],
    );
    check(
        "historical generation read as current",
        &frozen,
        &[(r#"set"#, r#"/schema_version"#, r#"8"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-schema-version: resolved plan is version 8, this tool writes 14 and reads 10, 11, 12, 13, 14, 15"#,
        ],
    );
    check(
        "boolean is not a version",
        &frozen,
        &[(r#"set"#, r#"/schema_version"#, r#"true"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-schema-version: resolved plan is version True, this tool writes 14 and reads 10, 11, 12, 13, 14, 15"#,
        ],
    );
}

#[test]
fn document_shape_refusals_match_schema_py() {
    let fixture = fixture();
    check(
        "well-formed fixture",
        &fixture,
        &[],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "future version",
        &fixture,
        &[(r#"set"#, r#"/schema_version"#, r#"99"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-schema-version: resolved plan is version 99, this tool writes 14 and reads 10, 11, 12, 13, 14, 15"#,
        ],
    );
    check(
        "missing field",
        &fixture,
        &[(r#"remove"#, r#"/cells"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan is missing required field 'cells'"#,
        ],
    );
    check(
        "unknown field",
        &fixture,
        &[(r#"set"#, r#"/excluded_environment"#, r#""macos-latest""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan has unknown field 'excluded_environment'"#,
        ],
    );
    check(
        "area record not an object",
        &fixture,
        &[(r#"set"#, r#"/areas"#, r#"["claudine"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: area record must be an object"#,
            r#"unknown-package: package 'claudine' names area 'claudine', which the plan does not select"#,
        ],
    );
    check(
        "short head",
        &fixture,
        &[(r#"set"#, r#"/head"#, r#""abc1234""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan head is not a full Git object ID: 'abc1234'"#,
        ],
    );
    check(
        "source packages not a list",
        &fixture,
        &[(r#"set"#, r#"/source_packages"#, r#""claudine""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan source_packages must be a list of strings"#,
        ],
    );
    check(
        "unnamed environment",
        &fixture,
        &[(r#"set"#, r#"/environments"#, r#"[{"runner": "ubuntu-latest"}]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan environments must be a list of named records"#,
            r#"unknown-environment: build claudine/ubuntu-latest/0123456789abcdef names producer 'ubuntu-latest', which is not in the plan's environment table"#,
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 names environment 'ubuntu-latest', which the plan's environment table does not carry"#,
        ],
    );
    check(
        "negative job estimate",
        &fixture,
        &[(r#"set"#, r#"/job_estimate"#, r#"-1"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan job_estimate must be a non-negative integer"#,
        ],
    );
    check(
        "boolean job estimate",
        &fixture,
        &[(r#"set"#, r#"/job_estimate"#, r#"true"#)],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "float job estimate",
        &fixture,
        &[(r#"set"#, r#"/job_estimate"#, r#"3.0"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan job_estimate must be a non-negative integer"#,
        ],
    );
    check(
        "reverse dependency holds a record",
        &fixture,
        &[(r#"set"#, r#"/reverse_dependencies"#, r#"["claudine"]"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-package: 'claudine' is reported as an unchanged reverse dependency and must not also hold a package record"#,
        ],
    );
    check(
        "unknown event",
        &fixture,
        &[(r#"set"#, r#"/event"#, r#""release""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan event is 'release', expected one of ['pull_request', 'push', 'schedule', 'workflow_dispatch']"#,
        ],
    );
    check(
        "blank toolchain",
        &fixture,
        &[(r#"set"#, r#"/rust_toolchain"#, r#"" ""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan rust_toolchain must be a non-empty string"#,
        ],
    );
    check(
        "empty deferred list",
        &fixture,
        &[(r#"set"#, r#"/deferred_environments"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan deferred_environments must be a non-empty list"#,
        ],
    );
    check(
        "deferred environment also scheduled",
        &fixture,
        &[(r#"set"#, r#"/deferred_environments"#, r#"[{"name": "macos-latest", "events": ["push", "nightly"]}]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan deferred_environments names 'macos-latest', which the plan also schedules"#,
            r#"malformed-receipt: resolved plan deferred_environments events contains unknown value 'nightly'"#,
        ],
    );
}

#[test]
fn package_and_cell_refusals_match_schema_py() {
    let fixture = fixture();
    check(
        "package names an unselected area",
        &fixture,
        &[(r#"set"#, r#"/packages/0/area"#, r#""playa""#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-package: package 'claudine' names area 'playa', which the plan does not select"#,
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 claims area 'claudine' but its package record says 'playa'; area is derived from package, never independently assigned"#,
        ],
    );
    check(
        "non-boolean l1_include_slow",
        &fixture,
        &[(r#"set"#, r#"/packages/0/l1_include_slow"#, r#""yes""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: package claudine l1_include_slow must be a boolean"#,
        ],
    );
    check(
        "gates nothing without exclusion",
        &fixture,
        &[(r#"set"#, r#"/packages/0/gates"#, r#"[]"#), (r#"set"#, r#"/cells"#, r#"[]"#), (r#"set"#, r#"/builds"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: package claudine gates nothing without an exclusion"#,
        ],
    );
    check(
        "fully proven push gates nothing",
        &fixture,
        &[(r#"set"#, r#"/packages/0/gates"#, r#"[]"#), (r#"set"#, r#"/cells"#, r#"[]"#), (r#"set"#, r#"/builds"#, r#"[]"#), (r#"set"#, r#"/environments"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "unimplemented with tiers",
        &fixture,
        &[(r#"set"#, r#"/packages/0/unimplemented"#, r#"{"reason": "todo", "tests_found": false}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: package claudine unimplemented has no tests but declares tiers ['L1']"#,
        ],
    );
    check(
        "unimplemented malformed",
        &fixture,
        &[(r#"set"#, r#"/packages/0/unimplemented"#, r#"{"reason": " "}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: package claudine unimplemented must be {reason, tests_found}"#,
        ],
    );
    check(
        "seam not an object",
        &fixture,
        &[(r#"set"#, r#"/packages/0/dependent_seam"#, r#"["claudine-cli"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: package claudine dependent_seam must be an object"#,
        ],
    );
    check(
        "seam with no dependent",
        &fixture,
        &[(r#"set"#, r#"/packages/0/dependent_seam"#, r#"{"dependents": [], "check_args": "", "native": []}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: package claudine dependent_seam names no dependent; a record with none to compile carries no seam at all"#,
            r#"malformed-receipt: package claudine dependent_seam check_args must be a non-empty string"#,
        ],
    );
    check(
        "dependents outside check",
        &fixture,
        &[(r#"set"#, r#"/cells/0/dependents"#, r#"["claudine-cli"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 carries dependents but only a check cell compiles them"#,
        ],
    );
    check(
        "cell area drift",
        &fixture,
        &[(r#"set"#, r#"/cells/0/area"#, r#""playa""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 claims area 'playa' but its package record says 'claudine'; area is derived from package, never independently assigned"#,
        ],
    );
    check(
        "cell without package record",
        &fixture,
        &[(r#"set"#, r#"/cells/0/package"#, r#""ghost""#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-package: cell ghost/ubuntu-latest/L1 has no package record; package is the stored identity and every cell must carry one"#,
            r#"malformed-receipt: cell ghost/ubuntu-latest/L1 references build '0123456789abcdef', which compiles 'claudine'"#,
        ],
    );
    check(
        "reused without evidence",
        &fixture,
        &[(r#"set"#, r#"/cells/0/execution"#, r#""reuse""#), (r#"set"#, r#"/cells/0/origin"#, r#""local""#), (r#"set"#, r#"/cells/0/state"#, r#""reused""#), (r#"remove"#, r#"/cells/0/build"#, r#""#), (r#"remove"#, r#"/cells/0/profile"#, r#""#), (r#"set"#, r#"/builds"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"missing-receipt: cell claudine/ubuntu-latest/L1 is reused but carries no evidence; a reused cell must name the receipt that satisfied it"#,
        ],
    );
    check(
        "accepted gap without policy",
        &fixture,
        &[(r#"set"#, r#"/cells/0/state"#, r#""accepted-gap""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 is an accepted gap with no governing policy entry; an ungoverned gap can never excuse missing coverage"#,
        ],
    );
    check(
        "prohibited yet executing",
        &fixture,
        &[(r#"set"#, r#"/cells/0/state"#, r#""prohibited""#), (r#"set"#, r#"/cells/0/prohibition"#, r#"{"source": "x"}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 is prohibited yet scheduled to execute"#,
        ],
    );
    check(
        "non-boolean reusable",
        &fixture,
        &[(r#"set"#, r#"/cells/0/reusable"#, r#""yes""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 reusable must be a boolean"#,
        ],
    );
    check(
        "unknown environment and gate",
        &fixture,
        &[(r#"set"#, r#"/cells/0/environment"#, r#""solaris""#), (r#"set"#, r#"/cells/0/gate"#, r#""L9""#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-environment: cell claudine/solaris/L9 environment is 'solaris', expected one of ['ubuntu-latest', 'windows-latest', 'macos-latest', 'wsl2-ubuntu']"#,
            r#"unknown-gate: cell claudine/solaris/L9 gate is 'L9', expected one of ['lint', 'check', 'L1', 'L2', 'browser']"#,
            r#"malformed-receipt: cell claudine/solaris/L9 carries a nextest profile but runs no nextest selection"#,
            r#"malformed-receipt: cell claudine/solaris/L9 references build '0123456789abcdef', but only an executing L1, L2, or browser cell consumes one"#,
            r#"malformed-receipt: build claudine/0123456789abcdef lists consumers [('ubuntu-latest', 'L1')] but the cells referencing it are []"#,
            r#"malformed-receipt: cell claudine/solaris/L9 names environment 'solaris', which the plan's environment table does not carry"#,
        ],
    );
    check(
        "blanket all-targets",
        &fixture,
        &[(r#"set"#, r#"/cells/0/target_kinds"#, r#"["all-targets"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 target_kinds contains unknown value 'all-targets'"#,
        ],
    );
    check(
        "profile on a lint cell",
        &fixture,
        &[(r#"set"#, r#"/cells/0/gate"#, r#""lint""#), (r#"set"#, r#"/builds"#, r#"[]"#), (r#"remove"#, r#"/cells/0/build"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/lint carries a nextest profile but runs no nextest selection"#,
        ],
    );
    check(
        "executing L2 without backends",
        &fixture,
        &[(r#"set"#, r#"/cells/0/gate"#, r#""L2""#), (r#"set"#, r#"/builds/0/consumers/0/gate"#, r#""L2""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L2 will execute the L2 tier but names no required backend; the producer could not know what to prove"#,
        ],
    );
    check(
        "backend the package does not declare",
        &fixture,
        &[(r#"set"#, r#"/cells/0/gate"#, r#""L2""#), (r#"set"#, r#"/builds/0/consumers/0/gate"#, r#""L2""#), (r#"set"#, r#"/cells/0/backends"#, r#"["tmux"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L2 requires backend 'tmux', which its package does not declare in l2_backends"#,
        ],
    );
    check(
        "empty test filter on a check cell",
        &fixture,
        &[(r#"set"#, r#"/cells/0/test_filter"#, r#"" ""#), (r#"set"#, r#"/cells/0/gate"#, r#""check""#), (r#"remove"#, r#"/cells/0/build"#, r#""#), (r#"remove"#, r#"/cells/0/profile"#, r#""#), (r#"set"#, r#"/builds"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/check carries an empty test_filter, which would narrow the tier to nothing"#,
            r#"malformed-receipt: cell claudine/ubuntu-latest/check carries a test_filter, which only an L1 cell that runs or reuses a selection has to narrow"#,
        ],
    );
    check(
        "companions-only without companions",
        &fixture,
        &[(r#"set"#, r#"/cells/0/companions_only"#, r#"false"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 carries companions_only, which is present only to assert the cell's work IS its companions"#,
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 is companions-only and names no companion, so it would run nothing at all"#,
        ],
    );
}

#[test]
fn build_record_refusals_match_schema_py() {
    let fixture = fixture();
    check(
        "execution without a build",
        &fixture,
        &[(r#"remove"#, r#"/cells/0/build"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 will execute but references no build; a test execution without one would compile its own"#,
            r#"malformed-receipt: build claudine/0123456789abcdef lists consumers [('ubuntu-latest', 'L1')] but the cells referencing it are []"#,
        ],
    );
    check(
        "dangling reference",
        &fixture,
        &[(r#"set"#, r#"/cells/0/build"#, r#""ffffffffffffffff""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 references build 'ffffffffffffffff', which the plan does not carry"#,
            r#"malformed-receipt: build claudine/0123456789abcdef lists consumers [('ubuntu-latest', 'L1')] but the cells referencing it are []"#,
        ],
    );
    check(
        "unconsumed build",
        &fixture,
        &[(r#"copy"#, r#"/builds"#, r#"/builds/0"#), (r#"set"#, r#"/builds/1/key"#, r#""aaaaaaaaaaaaaaaa""#), (r#"set"#, r#"/builds/1/artifact"#, r#""build-claudine-ubuntu-latest-aaaaaaaaaaaaaaaa""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/aaaaaaaaaaaaaaaa lists consumers [('ubuntu-latest', 'L1')] but the cells referencing it are []"#,
        ],
    );
    check(
        "two owners",
        &fixture,
        &[(r#"copy"#, r#"/builds"#, r#"/builds/0"#), (r#"set"#, r#"/builds/1/producer"#, r#""macos-latest""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build key 0123456789abcdef has two owners, 'ubuntu-latest' and 'macos-latest'; one key is compiled exactly once"#,
        ],
    );
    check(
        "artifact not package keyed",
        &fixture,
        &[(r#"set"#, r#"/builds/0/artifact"#, r#""build-ubuntu-latest-0123456789abcdef""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789abcdef artifact is 'build-ubuntu-latest-0123456789abcdef', expected 'build-claudine-ubuntu-latest-0123456789abcdef'"#,
        ],
    );
    check(
        "consumer outside compatibility",
        &fixture,
        &[(r#"set"#, r#"/builds/0/compatible_environments"#, r#"["ubuntu-latest"]"#), (r#"set"#, r#"/cells/0/environment"#, r#""wsl2-ubuntu""#), (r#"set"#, r#"/builds/0/consumers/0/environment"#, r#""wsl2-ubuntu""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789abcdef is consumed in 'wsl2-ubuntu', which its producer's contract does not declare compatible"#,
        ],
    );
    check(
        "unsorted consumers",
        &fixture,
        &[(r#"copy"#, r#"/cells"#, r#"/cells/0"#), (r#"set"#, r#"/cells/1/environment"#, r#""wsl2-ubuntu""#), (r#"set"#, r#"/builds/0/consumers"#, r#"[{"environment": "wsl2-ubuntu", "gate": "L1"}, {"environment": "ubuntu-latest", "gate": "L1"}]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789abcdef is consumed in 'wsl2-ubuntu', which its producer's contract does not declare compatible"#,
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789abcdef consumers must be sorted by {environment, gate} and free of duplicates"#,
        ],
    );
    check(
        "build on a lint cell",
        &fixture,
        &[(r#"set"#, r#"/cells/0/gate"#, r#""lint""#), (r#"remove"#, r#"/cells/0/profile"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: cell claudine/ubuntu-latest/lint references build '0123456789abcdef', but only an executing L1, L2, or browser cell consumes one"#,
            r#"malformed-receipt: build claudine/0123456789abcdef lists consumers [('ubuntu-latest', 'L1')] but the cells referencing it are []"#,
        ],
    );
    check(
        "key not sixteen hex digits",
        &fixture,
        &[(r#"set"#, r#"/builds/0/key"#, r#""0123456789ABCDEF""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789ABCDEF key is not a 16-digit hex build key; the key is computed only through `ci-build key`"#,
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789ABCDEF artifact is 'build-claudine-ubuntu-latest-0123456789abcdef', expected 'build-claudine-ubuntu-latest-0123456789ABCDEF'"#,
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 references build '0123456789abcdef', which the plan does not carry"#,
            r#"malformed-receipt: build claudine/0123456789ABCDEF lists consumers [('ubuntu-latest', 'L1')] but the cells referencing it are []"#,
        ],
    );
    check(
        "identity missing a field",
        &fixture,
        &[(r#"remove"#, r#"/builds/0/identity/linker"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789abcdef identity is missing required field 'linker'"#,
        ],
    );
    check(
        "identity list unsorted",
        &fixture,
        &[(r#"set"#, r#"/builds/0/identity/native"#, r#"["b", "a"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: build claudine/ubuntu-latest/0123456789abcdef identity native must be sorted"#,
        ],
    );
    check(
        "builds not a list",
        &fixture,
        &[(r#"set"#, r#"/builds"#, r#"{"key": "x"}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan builds must be a list"#,
        ],
    );
    check(
        "producer outside the table",
        &fixture,
        &[(r#"set"#, r#"/environments"#, r#"[{"name": "windows-latest", "runner": "windows-latest", "native_key": "windows-latest", "capabilities": {"tmux": false, "headless_browser": false, "node_pnpm": false, "archive_only": false}}, {"name": "macos-latest", "runner": "macos-latest", "native_key": "macos-latest", "capabilities": {"tmux": true, "headless_browser": false, "node_pnpm": false, "archive_only": false}}, {"name": "wsl2-ubuntu", "runner": "windows-latest", "native_key": "ubuntu-latest", "capabilities": {"tmux": false, "headless_browser": false, "node_pnpm": false, "archive_only": true}}]"#)],
        "2026-11-25",
        false,
        &[
            r#"unknown-environment: build claudine/ubuntu-latest/0123456789abcdef names producer 'ubuntu-latest', which is not in the plan's environment table"#,
            r#"malformed-receipt: cell claudine/ubuntu-latest/L1 names environment 'ubuntu-latest', which the plan's environment table does not carry"#,
        ],
    );
}

#[test]
fn change_inventory_refusals_match_schema_py() {
    let fixture = fixture();
    check(
        "no diff with a reason",
        &fixture,
        &[(r#"set"#, r#"/change_inventory"#, r#"{"diff_available": false, "reason": "manual full run"}"#)],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "no diff without a reason",
        &fixture,
        &[(r#"set"#, r#"/change_inventory"#, r#"{"diff_available": false}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory reports no diff and must state why"#,
        ],
    );
    check(
        "no diff with buckets",
        &fixture,
        &[(r#"set"#, r#"/change_inventory"#, r#"{"diff_available": false, "reason": "x", "paths": {}, "deleted": []}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory reports no diff and must not carry 'paths'"#,
            r#"malformed-receipt: resolved plan change_inventory reports no diff and must not carry 'deleted'"#,
        ],
    );
    check(
        "diff with an absence reason",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/reason"#, r#""x""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory carries a diff inventory and must not also carry an absence reason"#,
        ],
    );
    check(
        "diff missing deletions",
        &fixture,
        &[(r#"remove"#, r#"/change_inventory/deleted"#, r#""#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory carries a diff and is missing 'deleted'"#,
        ],
    );
    check(
        "unsorted windows deletion",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/deleted"#, r#"["b\\x.rs", "a.rs", "a.rs", "../out.rs"]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory deleted is not sorted"#,
            r#"malformed-receipt: resolved plan change_inventory deleted repeats a path"#,
            r#"malformed-receipt: resolved plan change_inventory deleted carries 'b\\x.rs', which is not a normalized repository-relative path"#,
            r#"malformed-receipt: resolved plan change_inventory deleted carries '../out.rs', which is not a normalized repository-relative path"#,
        ],
    );
    check(
        "unknown bucket",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/paths/extra"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory paths must name exactly ['configuration', 'documentation', 'source', 'other']"#,
        ],
    );
    check(
        "path in two buckets",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/paths/other"#, r#"["claudine/lib/src/lib.rs"]"#), (r#"set"#, r#"/change_inventory/counts/other"#, r#"1"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory places 'claudine/lib/src/lib.rs' in more than one bucket"#,
        ],
    );
    check(
        "count disagrees",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/counts/source"#, r#"2"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory counts source is 2 but the bucket holds 1"#,
        ],
    );
    check(
        "boolean count equals one",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/counts/source"#, r#"true"#), (r#"set"#, r#"/change_inventory/counts/total"#, r#"1.0"#)],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "drive-relative and padded paths",
        &fixture,
        &[(r#"set"#, r#"/change_inventory/paths/source"#, r#"[" a.rs", "C:rel.rs", "claudine/lib/src/lib.rs"]"#), (r#"set"#, r#"/change_inventory/counts/source"#, r#"3"#), (r#"set"#, r#"/change_inventory/counts/total"#, r#"3"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory source carries ' a.rs', which is not a normalized repository-relative path"#,
            r#"malformed-receipt: resolved plan change_inventory source carries 'C:rel.rs', which is not a normalized repository-relative path"#,
        ],
    );
    check(
        "not an object",
        &fixture,
        &[(r#"set"#, r#"/change_inventory"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan change_inventory must be an object"#,
        ],
    );
}

#[test]
fn skip_policy_and_rows_refusals_match_schema_py() {
    let fixture = fixture();
    check(
        "approval for an absent cell",
        &fixture,
        &[(r#"append"#, r#"/skip_policy/entries"#, r#"{"package": "claudine", "environment": "macos-latest", "gate": "L2", "owner": "o", "reason": "r", "source_run": "1"}"#)],
        "2026-11-25",
        false,
        &[
            r#"skip-policy-cell: resolved plan skip_policy entry 0 approves claudine/macos-latest/L2, which this plan does not carry; an approval nothing can bind to is a policy the audit would never apply"#,
        ],
    );
    check(
        "unparseable expiry",
        &fixture,
        &[(r#"append"#, r#"/skip_policy/entries"#, r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "owner": "o", "reason": "r", "source_run": "1", "expiry": "next week"}"#)],
        "2026-11-25",
        false,
        &[
            r#"skip-policy-provenance: resolved plan skip_policy entry 0 expiry 'next week' is not a YYYY-MM-DD date"#,
        ],
    );
    check(
        "ISO week expiry",
        &fixture,
        &[(r#"append"#, r#"/skip_policy/entries"#, r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "owner": "", "reason": "r", "source_run": "1", "expiry": "2026-W01-1", "backend": ""}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan skip_policy entry 0 has no owner"#,
            r#"malformed-receipt: resolved plan skip_policy entry 0 names an empty backend"#,
            r#"skip-policy-expired: resolved plan skip_policy entry 0 expired on 2026-W01-1; an expired approval is refused at planning time, not discovered by a producer"#,
        ],
    );
    check(
        "basic-form expiry",
        &fixture,
        &[(r#"append"#, r#"/skip_policy/entries"#, r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "owner": "o", "reason": "r", "source_run": "1", "expiry": "20261124"}"#)],
        "2026-11-25",
        false,
        &[
            r#"skip-policy-expired: resolved plan skip_policy entry 0 expired on 20261124; an expired approval is refused at planning time, not discovered by a producer"#,
        ],
    );
    check(
        "provenance",
        &fixture,
        &[(r#"set"#, r#"/skip_policy/source"#, r#""""#), (r#"set"#, r#"/skip_policy/content_hash"#, r#""xyz""#)],
        "2026-11-25",
        false,
        &[
            r#"skip-policy-provenance: resolved plan skip_policy names no source file"#,
            r#"skip-policy-provenance: resolved plan skip_policy content_hash 'xyz' is not a content digest"#,
        ],
    );
    check(
        "provenance shape",
        &fixture,
        &[(r#"set"#, r#"/skip_policy"#, r#"{"entries": []}"#)],
        "2026-11-25",
        false,
        &[
            r#"skip-policy-provenance: resolved plan skip_policy is missing required field 'source'"#,
            r#"skip-policy-provenance: resolved plan skip_policy is missing required field 'content_hash'"#,
        ],
    );
    check(
        "well-formed rows",
        &fixture,
        &[(r#"set"#, r#"/rows"#, r#"{"claudine": {"test": [{"package": "claudine", "gate": "L1", "environment": "ubuntu-latest", "runner": "ubuntu-latest"}], "check": [], "lint": [], "wsl": [], "has_test_rows": true, "has_check_rows": false, "has_lint_rows": false, "has_wsl_rows": false}}"#)],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "malformed rows",
        &fixture,
        &[(r#"set"#, r#"/rows"#, r#"{"claudine": {"test": [{"package": "claudine", "gate": "L1", "environment": "ubuntu-latest", "runner": "ubuntu-latest"}], "check": [], "lint": [{"package": 7, "gate": "L9", "environment": "x", "runner": "r"}, ["x"]], "wsl": [], "has_test_rows": true, "has_check_rows": 0, "has_lint_rows": false, "has_wsl_rows": false}, "playa": []}"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan rows claudine has_check_rows must be true exactly when the row set is nonempty"#,
            r#"malformed-receipt: resolved plan rows claudine has_lint_rows must be true exactly when the row set is nonempty"#,
            r#"unknown-environment: resolved plan rows claudine lint environment is 'x', expected one of ['ubuntu-latest', 'windows-latest', 'macos-latest', 'wsl2-ubuntu']"#,
            r#"unknown-gate: resolved plan rows claudine lint gate is 'L9', expected one of ['lint', 'check', 'L1', 'L2', 'browser']"#,
            r#"malformed-receipt: resolved plan rows claudine lint package is 7, not a package name"#,
            r#"malformed-receipt: resolved plan rows claudine lint carries ['x'], which is not a ['package', 'gate', 'environment', 'runner'] dispatch row"#,
            r#"malformed-receipt: resolved plan rows name area 'playa', which the plan does not select"#,
            r#"malformed-receipt: resolved plan rows playa must be an object"#,
        ],
    );
}

#[test]
fn coverage_anchor_refusals_match_schema_py() {
    let fixture = fixture();
    check(
        "certified anchor validates",
        &fixture,
        &[(r#"set"#, r#"/coverage_anchors"#, r#"[{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 7, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": null, "plan_sha256": null}, "policy_delta": [], "inherited_cells": [], "reopened_cells": [{"package": "claudine", "gate": "L1"}], "required_cells": [{"package": "claudine", "gate": "L1", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}, {"package": "claudine", "gate": "L2", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}], "inherited_probe": {"packages": [], "cells": [], "builds": []}}]"#)],
        "2026-11-25",
        false,
        &[
        ],
    );
    check(
        "reopened and inherited",
        &fixture,
        &[(r#"set"#, r#"/coverage_anchors"#, r#"[{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 7, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": null, "plan_sha256": null}, "policy_delta": [], "inherited_cells": [{"package": "claudine", "gate": "L2"}], "reopened_cells": [{"package": "claudine", "gate": "L2"}], "required_cells": [{"package": "claudine", "gate": "L1", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}, {"package": "claudine", "gate": "L2", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}], "inherited_probe": {"packages": [], "cells": [], "builds": []}}, {"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 7, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": null, "plan_sha256": null}, "policy_delta": [], "inherited_cells": [], "reopened_cells": [{"package": "claudine", "gate": "L1"}], "required_cells": [{"package": "claudine", "gate": "L1", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}, {"package": "claudine", "gate": "L2", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}], "inherited_probe": {"packages": [], "cells": [], "builds": []}}]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan coverage_anchors entry both inherits and reopens a cell"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_probe cells are [], but the row inherits [('claudine', 'L2')]"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry 'ubuntu-latest' reopens a cell the plan does not schedule"#,
            r#"malformed-receipt: resolved plan coverage_anchors names 'ubuntu-latest' twice"#,
        ],
    );
    check(
        "contradictory fallback",
        &fixture,
        &[(r#"set"#, r#"/coverage_anchors"#, r#"[{"environment": "ubuntu-latest", "mode": "full", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "bootstrap-no-run", "source": {"kind": "none", "run_id": 3, "head": null, "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}, "policy_delta": [], "inherited_cells": [{"package": "claudine", "gate": "lint"}], "reopened_cells": [{"package": "claudine", "gate": "L1"}], "required_cells": [{"package": "claudine", "gate": "L1", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}, {"package": "claudine", "gate": "L2", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}], "inherited_probe": {"packages": [], "cells": [], "builds": []}}]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan coverage_anchors entry source of kind 'none' carries neither a run_id nor a head"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry source carries certification_sha256 without plan_sha256"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry is a full-scope fallback and cannot carry an anchor"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry is a full-scope fallback and inherits no cells"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry is a full-scope fallback and reopens no cells"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_probe cells are [], but the row inherits [('claudine', 'lint')]"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_cells names a cell absent from required_cells"#,
        ],
    );
    check(
        "probe disagrees with the row",
        &fixture,
        &[(r#"set"#, r#"/coverage_anchors"#, r#"[{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 7, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": null, "plan_sha256": null}, "policy_delta": [], "inherited_cells": [{"package": "claudine", "gate": "L2"}], "reopened_cells": [], "required_cells": [{"package": "claudine", "gate": "L1", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}, {"package": "claudine", "gate": "L2", "contract": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"}], "inherited_probe": {"packages": [], "cells": [{"package": "claudine", "area": "claudine", "environment": "macos-latest", "gate": "L1", "execution": "execute", "origin": "ci", "state": "pending", "reusable": true, "target_kinds": ["lib", "test"], "compile_coverage_from": "L1", "selection_reason": "source package on a required environment", "build": "0123456789abcdef", "profile": "ci"}], "builds": []}}]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_probe cells are [('claudine', 'L1')], but the row inherits [('claudine', 'L2')]"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_probe cell claudine/L1 is in 'macos-latest', not the row's 'ubuntu-latest'"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_probe packages are [], but its cells name ['claudine']"#,
            r#"malformed-receipt: resolved plan coverage_anchors entry inherited_probe builds are [], but its cells reference ['0123456789abcdef']"#,
        ],
    );
    check(
        "empty anchors",
        &fixture,
        &[(r#"set"#, r#"/coverage_anchors"#, r#"[]"#)],
        "2026-11-25",
        false,
        &[
            r#"malformed-receipt: resolved plan coverage_anchors must be a non-empty list"#,
        ],
    );
}

#[test]
fn reporting_generation_refusals_match_schema_py() {
    let v11 = read(&biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"));
    let v9 = read(&biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/resolved-plan/plan-v9-reporting.json"));
    check(
        "version 11 fixture validates",
        &v11,
        &[],
        "2026-11-21",
        false,
        &[
        ],
    );
    check(
        "version 9 is historical only",
        &v9,
        &[],
        "2026-11-21",
        false,
        &[
            r#"unknown-schema-version: resolved plan is version 9, this tool writes 14 and reads 10, 11, 12, 13, 14, 15"#,
        ],
    );
    check(
        "version 9 read historically",
        &v9,
        &[],
        "2026-11-21",
        true,
        &[
        ],
    );
    check(
        "missing reporting array",
        &v11,
        &[(r#"remove"#, r#"/fresh_output_guards"#, r#""#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: resolved plan is missing required field 'fresh_output_guards'"#,
        ],
    );
    check(
        "duplicate requirement",
        &v11,
        &[(r#"copy"#, r#"/reporting_requirements"#, r#"/reporting_requirements/0"#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: resolved plan reporting_requirements names cell ('alpha', 'macos-latest', 'L1') twice"#,
            r#"malformed-receipt: resolved plan reporting_requirements must be sorted by cell"#,
        ],
    );
    check(
        "unsorted requirements",
        &v11,
        &[(r#"reverse"#, r#"/reporting_requirements"#, r#""#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: resolved plan reporting_requirements must be sorted by cell"#,
        ],
    );
    check(
        "empty requirements",
        &v11,
        &[(r#"set"#, r#"/reporting_requirements"#, r#"[]"#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: cell alpha/macos-latest/L1 has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell alpha/macos-latest/check has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell alpha/ubuntu-latest/L1 has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell alpha/ubuntu-latest/check has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell alpha/ubuntu-latest/lint has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell gamma/macos-latest/browser has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell gamma/ubuntu-latest/browser has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell schematic-gen/macos-latest/L1 has no reporting requirement; the dispatch view is a projection of the requirements"#,
            r#"malformed-receipt: cell schematic-gen/ubuntu-latest/L1 has no reporting requirement; the dispatch view is a projection of the requirements"#,
        ],
    );
    check(
        "empty view",
        &v11,
        &[(r#"set"#, r#"/reporting_environments"#, r#"[]"#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: resolved plan reporting_environments omits the dispatch environment 'macos-latest'"#,
            r#"malformed-receipt: resolved plan reporting_environments omits the dispatch environment 'ubuntu-latest'"#,
            r#"unknown-environment: reporting requirement alpha/macos-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/macos-latest/check names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/ubuntu-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/ubuntu-latest/check names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/ubuntu-latest/lint names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/windows-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/windows-latest/check names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/wsl2-ubuntu/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement delta/windows-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement delta/wsl2-ubuntu/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement gamma/macos-latest/browser names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement gamma/ubuntu-latest/browser names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement gamma/windows-latest/browser names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/macos-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/ubuntu-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/windows-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/wsl2-ubuntu/L1 names an environment outside reporting_environments"#,
        ],
    );
    check(
        "null arrays",
        &v11,
        &[(r#"set"#, r#"/reporting_environments"#, r#"null"#), (r#"set"#, r#"/fresh_output_guards"#, r#"{}"#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: resolved plan reporting_environments must be a list"#,
            r#"unknown-environment: reporting requirement alpha/macos-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/macos-latest/check names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/ubuntu-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/ubuntu-latest/check names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/ubuntu-latest/lint names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/windows-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/windows-latest/check names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement alpha/wsl2-ubuntu/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement delta/windows-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement delta/wsl2-ubuntu/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement gamma/macos-latest/browser names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement gamma/ubuntu-latest/browser names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement gamma/windows-latest/browser names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/macos-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/ubuntu-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/windows-latest/L1 names an environment outside reporting_environments"#,
            r#"unknown-environment: reporting requirement schematic-gen/wsl2-ubuntu/L1 names an environment outside reporting_environments"#,
            r#"malformed-receipt: resolved plan fresh_output_guards must be a list"#,
        ],
    );
    check(
        "reporting-only package dispatched",
        &v11,
        &[(r#"set"#, r#"/packages/0/reporting_only"#, r#"true"#)],
        "2026-11-21",
        false,
        &[
            r#"malformed-receipt: cell alpha/macos-latest/L1 dispatches the reporting-only package 'alpha'"#,
            r#"malformed-receipt: cell alpha/macos-latest/check dispatches the reporting-only package 'alpha'"#,
            r#"malformed-receipt: cell alpha/ubuntu-latest/L1 dispatches the reporting-only package 'alpha'"#,
            r#"malformed-receipt: cell alpha/ubuntu-latest/check dispatches the reporting-only package 'alpha'"#,
            r#"malformed-receipt: cell alpha/ubuntu-latest/lint dispatches the reporting-only package 'alpha'"#,
            r#"malformed-receipt: area 'alpha' selects the reporting-only package 'alpha'"#,
        ],
    );
    check(
        "historical blocking evidence",
        &v9,
        &[(r#"set"#, r#"/cells/0/blocking_evidence"#, r#"{"kind": "conflict", "reason": "r", "references": [{"identifier": "i", "source": "s"}]}"#)],
        "2026-11-21",
        true,
        &[
            r#"malformed-receipt: cell alpha/macos-latest/L1 carries blocking_evidence, which no version before 10 defines"#,
        ],
    );
}

#[test]
fn anchor_input_refusals_match_schema_py() {
    check_direct(
        "certified and bootstrap anchors",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}, {"environment": "macos-latest", "mode": "full", "anchor": null, "reason": "bootstrap-no-run", "source": {"kind": "none", "run_id": null, "head": null}, "covered_cells": null}]}"#,
        &[],
        &[
        ],
    );
    check_direct(
        "future version",
        "anchor",
        r#""#,
        r#"{"schema_version": 2, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}]}"#,
        &[],
        &[
            r#"unknown-schema-version: anchor input is version 2, this tool reads 1"#,
        ],
    );
    check_direct(
        "float version",
        "anchor",
        r#""#,
        r#"{"schema_version": 1.0, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}]}"#,
        &[],
        &[
            r#"unknown-schema-version: anchor input is version 1.0, this tool reads 1"#,
        ],
    );
    check_direct(
        "empty anchors",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": []}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input anchors must be a non-empty list"#,
        ],
    );
    check_direct(
        "unbound certified digests",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": null, "plan_sha256": null}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}]}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input entry source certification_sha256 must be 64 lowercase hex digits, not None"#,
            r#"malformed-receipt: anchor input entry source plan_sha256 must be 64 lowercase hex digits, not None"#,
        ],
    );
    check_direct(
        "one digest",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}]}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input entry source carries certification_sha256 without plan_sha256"#,
        ],
    );
    check_direct(
        "twice and covered on a fallback",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}, {"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}, {"environment": "macos-latest", "mode": "full", "anchor": null, "reason": "bootstrap-no-run", "source": {"kind": "none", "run_id": null, "head": null}, "covered_cells": []}]}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input names 'ubuntu-latest' twice"#,
            r#"malformed-receipt: anchor input entry 'macos-latest' covered_cells is null for reason 'bootstrap-no-run'"#,
        ],
    );
    check_direct(
        "repeated covered cell",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}, {"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}]}]}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input entry 'ubuntu-latest' covered_cells repeats claudine/L1"#,
        ],
    );
    check_direct(
        "malformed covered cell",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L9", "contract": "c"}]}]}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input entry 'ubuntu-latest' covered_cells entries are exactly {package, gate, contract} with a known gate and a coverage contract digest"#,
        ],
    );
    check_direct(
        "unknown entry field",
        "anchor",
        r#""#,
        r#"{"schema_version": 1, "anchors": [{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "dddddddddddddddddddddddddddddddddddddddd", "reason": "certified-ancestor", "source": {"kind": "nightly-certified", "run_id": 41, "head": "dddddddddddddddddddddddddddddddddddddddd", "certification_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "plan_sha256": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}, "covered_cells": [{"package": "claudine", "gate": "L1", "contract": "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"}], "extra": 1}]}"#,
        &[],
        &[
            r#"malformed-receipt: anchor input entry has unknown field 'extra'"#,
        ],
    );
}

#[test]
fn blocking_evidence_refusals_match_schema_py() {
    check_direct(
        "well-formed",
        "blocking",
        r#"f /0"#,
        r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "kind": "failure", "reason": "verified failure on main", "references": [{"identifier": "obs-1", "source": "r2"}]}"#,
        &["package", "environment", "gate"],
        &[
        ],
    );
    check_direct(
        "not an object",
        "blocking",
        r#"f /0"#,
        r#"[]"#,
        &["package", "environment", "gate"],
        &[
            r#"f /0 must be an object, got list"#,
        ],
    );
    check_direct(
        "null",
        "blocking",
        r#"f /0"#,
        r#"null"#,
        &["package", "environment", "gate"],
        &[
            r#"f /0 must be an object, got NoneType"#,
        ],
    );
    check_direct(
        "absent key and references",
        "blocking",
        r#"f /0"#,
        r#"{"environment": "ubuntu-latest", "gate": "L1", "kind": "failure", "reason": "verified failure on main"}"#,
        &["package", "environment", "gate"],
        &[
            r#"f /0/package must be a nonempty string"#,
            r#"f /0/references must be a nonempty list"#,
        ],
    );
    check_direct(
        "wrong types",
        "blocking",
        r#"f /0"#,
        r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "kind": "pass", "reason": 1, "references": "obs-1"}"#,
        &["package", "environment", "gate"],
        &[
            r#"f /0/reason must be a nonempty string"#,
            r#"f /0/kind must be one of failure, conflict, got 'pass'"#,
            r#"f /0/references must be a nonempty list"#,
        ],
    );
    check_direct(
        "bad references",
        "blocking",
        r#"f /0"#,
        r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "kind": "failure", "reason": "verified failure on main", "references": [{"identifier": "obs-1", "source": "r2"}, {"identifier": "", "source": "x", "rank": 0}, 1, null, {"identifier": "obs-1", "source": "r2"}]}"#,
        &["package", "environment", "gate"],
        &[
            r#"f /0/references/1/rank is not a reference member"#,
            r#"f /0/references/1/identifier must be a nonempty string"#,
            r#"f /0/references/2 must be an object, got int"#,
            r#"f /0/references/3 must be an object, got NoneType"#,
            r#"f /0/references/4 repeats an earlier reference"#,
        ],
    );
    check_direct(
        "unknown member",
        "blocking",
        r#"f /0"#,
        r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "kind": "failure", "reason": "verified failure on main", "references": [{"identifier": "obs-1", "source": "r2"}], "outcome": "fail", "zeta": 1}"#,
        &["package", "environment", "gate"],
        &[
            r#"f /0/outcome is not a blocking-evidence member"#,
            r#"f /0/zeta is not a blocking-evidence member"#,
        ],
    );
}

#[test]
fn known_failure_refusals_match_schema_py() {
    check_direct(
        "legacy locator",
        "known",
        r#"cell x"#,
        r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "outcome": "fail", "origin": "local", "reason": "r", "evidence": {"ref": "r2:rb/main/claudine#obs-1", "observation": "obs-1", "commit": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}}"#,
        &[],
        &[
        ],
    );
    check_direct(
        "not an object",
        "known",
        r#"cell x"#,
        r#"null"#,
        &[],
        &[
            r#"malformed-receipt: cell x known failure evidence must be an object"#,
        ],
    );
    check_direct(
        "hosted origin and short commit",
        "known",
        r#"cell x"#,
        r#"{"package": "claudine", "environment": "ubuntu-latest", "gate": "L1", "outcome": "fail", "origin": "ci", "reason": " ", "evidence": {"ref": "gh:1", "observation": "", "commit": "bbbbbbb"}}"#,
        &[],
        &[
            r#"malformed-receipt: cell x /reason must be a nonempty string"#,
            r#"malformed-receipt: cell x must name a verified off-run failure"#,
            r#"malformed-receipt: cell x /evidence must cite an R2 or inbox observation at a full commit"#,
        ],
    );
}

#[test]
fn release_verdict_refusals_match_schema_py() {
    check_direct(
        "conforming",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": 1, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "dddddddddddddddddddddddddddddddddddddddd", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "conforming", "packages": [{"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}], "paths": ["Cargo.lock", "alpha/CHANGELOG.md"], "violations": []}"#,
        &[],
        &[
        ],
    );
    check_direct(
        "missing field",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": 1, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "dddddddddddddddddddddddddddddddddddddddd", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "conforming", "packages": [{"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}], "violations": []}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan release_comparison verdict is missing required field 'paths'"#,
        ],
    );
    check_direct(
        "boolean version and short trees",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": true, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "d", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "conforming", "packages": [{"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}], "paths": ["Cargo.lock", "alpha/CHANGELOG.md"], "violations": []}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan release_comparison verdict schema_version must be 1"#,
            r#"malformed-receipt: resolved plan release_comparison verdict base_tree is not a full Git object ID: 'd'"#,
        ],
    );
    check_direct(
        "unsorted packages and paths",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": 1, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "dddddddddddddddddddddddddddddddddddddddd", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "conforming", "packages": [{"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}, {"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}], "paths": ["b", "a", ""], "violations": []}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan release_comparison verdict packages must be sorted by distinct name"#,
            r#"malformed-receipt: resolved plan release_comparison verdict paths must be a list of non-empty strings"#,
        ],
    );
    check_direct(
        "conforming with a violation",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": 1, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "dddddddddddddddddddddddddddddddddddddddd", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "conforming", "packages": [{"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": "0.1.1"}], "paths": ["Cargo.lock", "alpha/CHANGELOG.md"], "violations": [{"path": "", "code": "x", "detail": "y"}, {"path": "", "code": "a", "detail": "y"}]}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan release_comparison verdict violations must be sorted"#,
            r#"malformed-receipt: resolved plan release_comparison verdict is conforming and must name packages and paths with no violation"#,
        ],
    );
    check_direct(
        "rejected without violation",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": 1, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "dddddddddddddddddddddddddddddddddddddddd", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "rejected", "packages": "x", "paths": ["Cargo.lock", "alpha/CHANGELOG.md"], "violations": {}}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan release_comparison verdict packages must be a list"#,
            r#"malformed-receipt: resolved plan release_comparison verdict violations must be a list"#,
            r#"malformed-receipt: resolved plan release_comparison verdict is rejected and must locate a violation"#,
        ],
    );
    check_direct(
        "malformed package and violation",
        "verdict",
        r#"resolved plan release_comparison verdict"#,
        r#"{"schema_version": 1, "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "head": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "base_tree": "dddddddddddddddddddddddddddddddddddddddd", "head_tree": "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee", "outcome": "conforming", "packages": [{"name": "alpha", "manifest": "alpha/Cargo.toml", "changelog": "alpha/CHANGELOG.md", "from": "0.1.0", "to": ""}], "paths": ["Cargo.lock", "alpha/CHANGELOG.md"], "violations": [{"path": 1, "code": "c", "detail": "d"}]}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan release_comparison verdict package {'name': 'alpha', 'manifest': 'alpha/Cargo.toml', 'changelog': 'alpha/CHANGELOG.md', 'from': '0.1.0', 'to': ''} must hold non-empty strings"#,
            r#"malformed-receipt: resolved plan release_comparison verdict violation {'path': 1, 'code': 'c', 'detail': 'd'} must hold a path, code, and detail"#,
            r#"malformed-receipt: resolved plan release_comparison verdict is conforming and must name packages and paths with no violation"#,
        ],
    );
}

#[test]
fn plan_generation_refusals_match_schema_py() {
    check_direct(
        "version 10 without arrays",
        "generation",
        r#""#,
        r#"{"schema_version": 10}"#,
        &[],
        &[
        ],
    );
    check_direct(
        "version 11 with arrays",
        "generation",
        r#""#,
        r#"{"schema_version": 11, "reporting_environments": [], "reporting_requirements": [], "fresh_output_guards": []}"#,
        &[],
        &[
        ],
    );
    check_direct(
        "version 11 missing an array",
        "generation",
        r#""#,
        r#"{"schema_version": 11, "reporting_environments": [], "reporting_requirements": null}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan version 11 requires the list 'reporting_requirements'"#,
        ],
    );
    check_direct(
        "version 10 carrying an array",
        "generation",
        r#""#,
        r#"{"schema_version": 10, "fresh_output_guards": []}"#,
        &[],
        &[
            r#"malformed-receipt: resolved plan version 10 carries 'fresh_output_guards', which only version 11 defines"#,
        ],
    );
    check_direct(
        "historical version",
        "generation",
        r#""#,
        r#"{"schema_version": 9}"#,
        &[],
        &[
            r#"unknown-schema-version: resolved plan is version 9, this tool reads 10, 11, 12, 13, 14, 15"#,
        ],
    );
    check_direct(
        "not an object",
        "generation",
        r#""#,
        r#"[]"#,
        &[],
        &[
            r#"unknown-schema-version: the resolved plan is not an object"#,
        ],
    );
}

/// Golden canonical bytes, each pair computed by
/// `json.dumps(json.loads(text), sort_keys=True, separators=(",", ":"))` and
/// its SHA-256: escaped non-ASCII (ensure_ascii), surrogate pairs for astral
/// characters, key order by code point (not UTF-16 unit), integer shape.
mod golden {
    use evidence_client::canonical::{canonical, compact, identity, load_strict};
    use evidence_client::plan_contract::plan_sha256;

    const VECTORS: &[(&str, &str, &str)] = &[
        (
            "{\"b\":1,\"a\":\"\u{e9}\",\"c\":\"\u{1F600}\",\"d\":\"\u{2028}\\u0000\\\"\\\\\",\"\u{e9}\":[0,-1,9007199254740993,true,null]}",
            r#"{"a":"\u00e9","b":1,"c":"\ud83d\ude00","d":"\u2028\u0000\"\\","\u00e9":[0,-1,9007199254740993,true,null]}"#,
            "23a7780cde2dcb9095094df01debdb6688ffd29eb9a0d01d9c853ba958ef481d",
        ),
        (
            "{\"z\":{\"y\":[],\"x\":{}},\"A\":\"\",\"a\":\"tab\\there\"}",
            r#"{"A":"","a":"tab\there","z":{"x":{},"y":[]}}"#,
            "30a06abcd51501b26ae27244727ba63593c43b79e037c67c20bfb84c030b31a6",
        ),
        (
            "{\"\u{ffff}\":1,\"\u{1F600}\":2,\"~\":3}",
            r#"{"~":3,"\uffff":1,"\ud83d\ude00":2}"#,
            "01af03a3a94a1f8428e0c604069fbde3b083961e80d0640ca8edb8e7e01230be",
        ),
        (
            "[-0,0,18446744073709551616,-9223372036854775809]",
            "[0,0,18446744073709551616,-9223372036854775809]",
            "7ab7b9fc50b775d0bfb57ea7e3ff8b2172305fc98b8fb6bba42ddf66e3bbc80c",
        ),
    ];

    #[test]
    fn canonical_text_matches_the_python_reference() {
        for (input, text, digest) in VECTORS {
            let value = load_strict(input.as_bytes(), 1 << 20).unwrap_or_else(|problem| panic!("{input}: {problem:?}"));
            assert_eq!(canonical(&value), *text, "{input}");
            assert_eq!(identity(&canonical(&value)), *digest, "{input}");
            assert_eq!(plan_sha256(&value), *digest, "{input}");
        }
    }

    #[test]
    fn compact_text_keeps_insertion_order() {
        let value = load_strict(VECTORS[1].0.as_bytes(), 1 << 20).unwrap();
        assert_eq!(compact(&value), r#"{"z":{"y":[],"x":{}},"A":"","a":"tab\there"}"#);
    }
}

/// Companion-only lint and L1 cells, maintenance attachments, and the Cargo
/// gap beside a companion-only L1. These rules are the Rust contract's own
/// (the Python mirror follows them in the producer-contract join), so each
/// expected text is the Rust validator's.
mod maintenance_attachments {
    use super::{edit, fixture, today, validate_resolved_plan};
    use evidence_client::canonical::Json;

    const CELL: &str = "cell claudine/ubuntu-latest/L1";

    /// The fixture's L1 cell turned into a companion-only cell with one
    /// maintenance attachment: no build, profile, or target kind.
    fn companion_only() -> Json {
        edit(
            &fixture(),
            &[
                ("set", "/cells/0/target_kinds", "[]"),
                ("set", "/cells/0/compile_coverage_from", r#""""#),
                ("remove", "/cells/0/build", ""),
                ("remove", "/cells/0/profile", ""),
                ("set", "/builds", "[]"),
                ("set", "/cells/0/reusable", "false"),
                (
                    "set",
                    "/cells/0/companions",
                    r#"[{"name":"sweep","recipe":"bash scripts/sweep-tests.sh","environment":"ubuntu-latest","counts":null,"counts_reason":"a maintenance suite reports one result per listed case","maintenance":{"cases":["space_above_floor","space_at_floor"],"inputs":["scripts/sweep-tests.sh","scripts/sweep.sh"]}}]"#,
                ),
                ("set", "/cells/0/companions_only", "true"),
            ],
        )
    }

    const GAP: &str = r#"{"capability":"cargo_toolchain","governed":true,"policy":".github/ci/environments.json","owner":"@o","reason":"no Rust toolchain in the guest","expiry":"2027-01-31"}"#;

    fn problems(ops: &[(&str, &str, &str)]) -> Vec<String> {
        validate_resolved_plan(&edit(&companion_only(), ops), today(), false)
    }

    fn only(ops: &[(&str, &str, &str)], expected: &str) {
        assert_eq!(problems(ops), [format!("malformed-receipt: {CELL} {expected}")], "{ops:?}");
    }

    #[test]
    fn a_companion_only_l1_with_a_maintenance_attachment_is_valid() {
        assert_eq!(problems(&[]), Vec::<String>::new());
    }

    #[test]
    fn a_companion_only_lint_with_a_case_free_attachment_is_valid() {
        let lint = [
            ("set", "/cells/0/gate", r#""lint""#),
            ("set", "/cells/0/companions/0/recipe", r#""bash -n scripts/sweep.sh""#),
            ("set", "/cells/0/companions/0/maintenance/cases", "[]"),
        ];
        assert_eq!(problems(&lint), Vec::<String>::new());
        let mut with_cases = lint.to_vec();
        with_cases[2] = ("set", "/cells/0/companions/0/maintenance/cases", r#"["a"]"#);
        assert_eq!(
            problems(&with_cases),
            ["malformed-receipt: cell claudine/ubuntu-latest/lint companions[0] maintenance lists cases on a lint cell; a syntax check reports one outcome"]
        );
    }

    #[test]
    fn the_companions_only_marker_is_present_only_as_true_on_lint_or_l1_with_companions() {
        let marker = "carries companions_only, which is present only to assert the cell's work IS its companions";
        // Anything but `true` is refused, and the cell is then an ordinary L1
        // that would run nextest without a profile or build.
        for shape in ["null", "false", r#""yes""#] {
            let refused = problems(&[("set", "/cells/0/companions_only", shape)]);
            assert!(refused.contains(&format!("malformed-receipt: {CELL} {marker}")), "{shape}: {refused:?}");
            assert!(refused.iter().any(|problem| problem.contains("names no nextest profile")), "{shape}: {refused:?}");
            assert!(refused.iter().any(|problem| problem.contains("references no build")), "{shape}: {refused:?}");
        }
        let empty = problems(&[("set", "/cells/0/companions", "[]")]);
        assert_eq!(
            empty,
            [format!("malformed-receipt: {CELL} is companions-only and names no companion, so it would run nothing at all")]
        );
        let check = problems(&[("set", "/cells/0/gate", r#""check""#)]);
        assert!(
            check.contains(&"malformed-receipt: cell claudine/ubuntu-latest/check is companions-only, which only a lint or L1 cell can be".to_owned()),
            "{check:?}"
        );
    }

    #[test]
    fn a_companion_only_l1_carries_no_cargo_work() {
        only(&[("set", "/cells/0/target_kinds", r#"["lib"]"#)], "is a companion-only L1 cell, so it compiles no target kind");
        only(
            &[("set", "/cells/0/test_filter", r#""test(=x)""#)],
            "is a companion-only L1 cell and carries test_filter, which only Cargo work uses",
        );
        let profile = problems(&[("set", "/cells/0/profile", r#""ci""#)]);
        assert!(profile.contains(&format!(
            "malformed-receipt: {CELL} is a companion-only L1 cell and carries profile, which only Cargo work uses"
        )), "{profile:?}");
        let build = problems(&[("set", "/cells/0/build", r#""0123456789abcdef""#)]);
        assert!(build.iter().any(|problem| problem.contains("carries build, which only Cargo work uses")), "{build:?}");
        assert!(build.iter().any(|problem| problem.contains("only an executing L1, L2, or browser cell consumes one")), "{build:?}");
    }

    #[test]
    fn a_maintenance_attachment_is_refused_in_every_malformed_shape() {
        let at = "companions[0] maintenance";
        only(&[("set", "/cells/0/companions/0/maintenance", "null")], &format!("{at} must be an object"));
        only(&[("set", "/cells/0/companions/0/maintenance", "[]")], &format!("{at} must be an object"));
        only(&[("remove", "/cells/0/companions/0/maintenance/inputs", "")], &format!("{at} is missing required field 'inputs'"));
        only(&[("remove", "/cells/0/companions/0/maintenance/cases", "")], &format!("{at} is missing required field 'cases'"));
        only(&[("set", "/cells/0/companions/0/maintenance/extra", "1")], &format!("{at} has unknown field 'extra'"));
        only(&[("set", "/cells/0/companions/0/maintenance/inputs", r#""scripts/sweep.sh""#)], &format!("{at} inputs must be a list of strings"));
        only(&[("set", "/cells/0/companions/0/maintenance/inputs", r#"["scripts/sweep.sh", 1]"#)], &format!("{at} inputs must be a list of strings"));
        only(&[("set", "/cells/0/companions/0/maintenance/inputs", "[1]")], &format!("{at} inputs must be a list of strings"));
        only(&[("set", "/cells/0/companions/0/maintenance/inputs", "[]")], &format!("{at} inputs is empty, so its result would be bound to nothing"));
        only(
            &[("set", "/cells/0/companions/0/maintenance/inputs", r#"["scripts/sweep.sh", "scripts/sweep.sh"]"#)],
            &format!("{at} inputs repeats a path"),
        );
        only(
            &[("set", "/cells/0/companions/0/maintenance/inputs", r#"["scripts/sweep.sh", "a.sh"]"#)],
            &format!("{at} inputs is not sorted"),
        );
        for escaping in [r#"["../sweep.sh"]"#, r#"["/scripts/sweep.sh"]"#, r#"["./scripts/sweep.sh"]"#, r#"["scripts\\sweep.sh"]"#] {
            let found = problems(&[("set", "/cells/0/companions/0/maintenance/inputs", escaping)]);
            assert_eq!(found.len(), 1, "{escaping}: {found:?}");
            assert!(found[0].contains("which is not a normalized repository-relative path"), "{escaping}: {found:?}");
        }
        only(&[("set", "/cells/0/companions/0/maintenance/cases", "null")], &format!("{at} cases must be a list of strings"));
        only(&[("set", "/cells/0/companions/0/maintenance/cases", r#"["a", 2]"#)], &format!("{at} cases must be a list of strings"));
        only(&[("set", "/cells/0/companions/0/maintenance/cases", "[]")], &format!("{at} lists no case on an L1 cell, so its result could prove no behavior"));
        only(&[("set", "/cells/0/companions/0/maintenance/cases", r#"["b", "a"]"#)], &format!("{at} cases must be sorted and unique"));
        only(&[("set", "/cells/0/companions/0/maintenance/cases", r#"["a", "a"]"#)], &format!("{at} cases must be sorted and unique"));
        only(&[("set", "/cells/0/companions/0/maintenance/cases", r#"["Space-Above"]"#)], &format!("{at} cases must be nonempty lowercase identifiers"));
        only(
            &[("set", "/cells/0/companions/0/recipe", r#"" ""#)],
            "companions[0] is a maintenance attachment with no recipe, so nothing could run it",
        );
        only(&[("set", "/cells/0/companions/0", r#""sweep""#)], "companions[0] must be an object");
    }

    #[test]
    fn an_ordinary_companion_without_the_member_is_not_an_attachment() {
        let ordinary = [(
            "set",
            "/cells/0/companions",
            r#"[{"name":"test_schema.py","recipe":"python3 x","environment":"ubuntu-latest","counts":"json","counts_args":"--counts-out {out}"}]"#,
        )];
        assert_eq!(problems(&ordinary), Vec::<String>::new());
    }

    #[test]
    fn a_cargo_gap_stands_only_beside_a_companion_only_l1_and_must_be_governed_and_current() {
        assert_eq!(problems(&[("set", "/cells/0/cargo_gap", GAP)]), Vec::<String>::new());
        only(&[("set", "/cells/0/cargo_gap", "null")], "cargo_gap must be an object, got None");
        only(&[("set", "/cells/0/cargo_gap", r#""cargo_toolchain""#)], "cargo_gap must be an object, got 'cargo_toolchain'");
        let ungoverned = GAP.replace(r#""governed":true"#, r#""governed":false"#);
        only(
            &[("set", "/cells/0/cargo_gap", &ungoverned)],
            "cargo_gap is not governed; only an accepted gap may excuse the Cargo half",
        );
        let nameless = GAP.replace(r#""capability":"cargo_toolchain","#, "");
        only(&[("set", "/cells/0/cargo_gap", &nameless)], "cargo_gap capability must be a nonempty string");
        let undated = GAP.replace("2027-01-31", "soon");
        only(&[("set", "/cells/0/cargo_gap", &undated)], "cargo_gap expiry must be a YYYY-MM-DD date, got 'soon'");
        let expired = GAP.replace("2027-01-31", "2026-11-24");
        only(&[("set", "/cells/0/cargo_gap", &expired)], "cargo_gap expired on '2026-11-24'; an expired gap excuses nothing");
        // The last valid day still excuses.
        let boundary = GAP.replace("2027-01-31", "2026-11-25");
        assert_eq!(problems(&[("set", "/cells/0/cargo_gap", &boundary)]), Vec::<String>::new());
        let on_lint = problems(&[
            ("set", "/cells/0/gate", r#""lint""#),
            ("set", "/cells/0/companions/0/maintenance/cases", "[]"),
            ("set", "/cells/0/cargo_gap", GAP),
        ]);
        assert_eq!(
            on_lint,
            ["malformed-receipt: cell claudine/ubuntu-latest/lint carries cargo_gap, which only a companion-only L1 cell stands beside"]
        );
        let ordinary = validate_resolved_plan(&edit(&fixture(), &[("set", "/cells/0/cargo_gap", GAP)]), today(), false);
        assert_eq!(
            ordinary,
            [format!("malformed-receipt: {CELL} carries cargo_gap, which only a companion-only L1 cell stands beside")]
        );
    }
}

/// The maintenance shapes are versions 12 and 13's alone: each validates on
/// the current generation, and every earlier one, the readable 10 and 11 and
/// the historical 7, 8, and 9, refuses it by generation before the field set.
/// The texts are `test_schema.MaintenanceGenerationTests`'s.
mod maintenance_generations {
    use super::{edit, fixture, read, today, validate_resolved_plan};
    use evidence_client::canonical::Json;
    use evidence_client::plan_contract::coverage::component_contract;
    use evidence_client::plan_contract::fields::MAINTENANCE_PLAN_SHAPES;

    const DEFINES: &str = "which no version before 12 defines";
    const GAP: &str = r#"{"capability":"cargo_toolchain","governed":true,"policy":".github/ci/environments.json","owner":"@o","reason":"no Rust toolchain in the guest","expiry":"2027-01-31"}"#;
    const RETIRED_SCOPE: &str = r#"{"selected":"never read"}"#;

    fn companion_only(version: &str) -> Json {
        let gap = GAP;
        edit(
            &fixture(),
            &[
                ("set", "/schema_version", version),
                ("set", "/cells/0/target_kinds", "[]"),
                ("set", "/cells/0/compile_coverage_from", r#""""#),
                ("remove", "/cells/0/build", ""),
                ("remove", "/cells/0/profile", ""),
                ("set", "/builds", "[]"),
                ("set", "/cells/0/reusable", "false"),
                ("set", "/cells/0/companions_only", "true"),
                (
                    "set",
                    "/cells/0/companions",
                    r#"[{"name":"sweep","recipe":"bash scripts/sweep-tests.sh","environment":"ubuntu-latest","counts":null,"counts_reason":"a maintenance suite reports one result per listed case","maintenance":{"cases":["space_above_floor"],"inputs":["scripts/sweep.sh"]}}]"#,
                ),
                ("set", "/cells/0/cargo_gap", gap),
            ],
        )
    }

    fn anchored(version: &str) -> Json {
        let components = [("maintenance", "a".repeat(64)), ("ordinary", "b".repeat(64))]
            .map(|(name, digest)| (name.to_owned(), digest))
            .into_iter()
            .collect();
        let contract = component_contract(&components);
        let (a, b, d) = ("a".repeat(64), "b".repeat(64), "d".repeat(64));
        let sha = "a".repeat(40);
        let row = format!(
            r#"[{{"environment":"wsl2-ubuntu","mode":"incremental","anchor":"{sha}","reason":"certified-ancestor","source":{{"kind":"nightly-certified","run_id":7,"head":"{sha}"}},"policy_delta":[{{"package":"claudine","gate":"L1"}}],"inherited_cells":[{{"package":"sniff","gate":"L1"}}],"reopened_cells":[],"required_cells":[{{"package":"claudine","gate":"L1","contract":"{contract}","components":{{"maintenance":"{a}","ordinary":"{b}"}}}},{{"package":"sniff","gate":"L1","contract":"{d}"}}],"component_coverage":[{{"package":"claudine","gate":"L1","selected":{{"maintenance":"{a}","ordinary":"{b}"}},"inherited":{{}}}}]}}]"#
        );
        edit(&fixture(), &[("set", "/schema_version", version), ("set", "/coverage_anchors", &row)])
    }

    #[test]
    fn the_current_generation_admits_each_shape() {
        assert_eq!(validate_resolved_plan(&companion_only("12"), today(), false), Vec::<String>::new());
        assert_eq!(validate_resolved_plan(&anchored("12"), today(), false), Vec::<String>::new());
    }

    #[test]
    fn an_earlier_generation_refuses_each_cell_shape_by_generation() {
        for (version, historical) in [("10", false), ("8", true)] {
            let mut document = companion_only(version);
            if historical {
                document = edit(&document, &[("set", "/archive_guard", RETIRED_SCOPE)]);
            }
            let at = format!("malformed-receipt: resolved plan version {version} cell claudine/ubuntu-latest/L1");
            assert_eq!(
                validate_resolved_plan(&document, today(), historical),
                [
                    format!("{at} carries companions_only, {DEFINES}"),
                    format!("{at} companions[0] carries maintenance, {DEFINES}"),
                    format!("{at} carries cargo_gap, {DEFINES}"),
                ],
                "{version}"
            );
        }
    }

    #[test]
    fn an_earlier_generation_refuses_each_anchor_shape_by_generation() {
        assert_eq!(
            validate_resolved_plan(&anchored("10"), today(), false),
            [
                format!(
                    "malformed-receipt: resolved plan version 10 coverage anchor wsl2-ubuntu required cell claudine/L1 \
                     carries components, {DEFINES}"
                ),
                format!("malformed-receipt: resolved plan version 10 coverage anchor wsl2-ubuntu carries component_coverage, {DEFINES}"),
            ]
        );
    }

    #[test]
    fn an_earlier_reporting_generation_refuses_each_row_shape_by_generation() {
        let mut document =
            read(&biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/resolved-plan/plan-v11-reporting.json"));
        let Json::Object(root) = &mut document else { panic!("an object") };
        let Some(Json::Array(rows)) = root.get_mut("reporting_requirements") else { panic!("rows") };
        let row = rows
            .iter_mut()
            .find(|row| row.as_object().and_then(|row| row.get("gate")).and_then(Json::as_str) == Some("L1"))
            .expect("an L1 row");
        let Json::Object(row) = row else { panic!("an object") };
        let label = format!(
            "reporting requirement {}/{}/L1 coverage",
            row.get("package").and_then(Json::as_str).expect("package"),
            row.get("environment").and_then(Json::as_str).expect("environment")
        );
        let Some(Json::Object(coverage)) = row.get_mut("coverage") else { panic!("coverage") };
        coverage.insert("companions_only", Json::Bool(true));
        coverage.insert("cargo_gap", super::value(GAP));
        assert_eq!(
            validate_resolved_plan(&document, today(), false),
            [
                format!("malformed-receipt: resolved plan version 11 {label} carries companions_only, {DEFINES}"),
                format!("malformed-receipt: resolved plan version 11 {label} carries cargo_gap, {DEFINES}"),
            ]
        );
    }

    #[test]
    fn a_companion_only_lint_cell_is_as_old_as_version_7() {
        let lint = edit(
            &companion_only("10"),
            &[
                ("set", "/cells/0/gate", r#""lint""#),
                ("set", "/cells/0/companions", r#"[{"name":"archive-path-guard","recipe":"x","environment":"ubuntu-latest"}]"#),
                ("remove", "/cells/0/cargo_gap", ""),
            ],
        );
        let problems = validate_resolved_plan(&lint, today(), false);
        assert!(!problems.iter().any(|problem| problem.contains(DEFINES)), "{problems:?}");
    }

    #[test]
    fn the_shape_table_is_the_contract_artifacts() {
        let contract = read(&biscuit_test_harness::manifest_dir!().join("../../.github/ci/schemas/contract.json"));
        let shipped = contract
            .as_object()
            .and_then(|root| root.get("resolved_plan"))
            .and_then(Json::as_object)
            .and_then(|plan| plan.get("maintenance_shapes"))
            .and_then(Json::as_object)
            .expect("resolved_plan.maintenance_shapes");
        let shipped: Vec<(String, Vec<String>)> = shipped
            .iter()
            .map(|(location, members)| {
                let members = members.as_array().expect("a list").iter().map(|member| member.as_str().expect("text").to_owned());
                (location.to_string_lossy(), members.collect())
            })
            .collect();
        let ported: Vec<(String, Vec<String>)> = MAINTENANCE_PLAN_SHAPES
            .iter()
            .map(|(location, members)| ((*location).to_owned(), members.iter().map(|member| (*member).to_owned()).collect()))
            .collect();
        assert_eq!(ported, shipped);
    }
}

mod refined_generations {
    use super::{PolicyDate, edit, read, validate_resolved_plan};
    use evidence_client::canonical::{Json, Object};
    use evidence_client::plan_contract::fields::REFINED_PLAN_SHAPES;

    fn member<'a>(object: &'a Object, name: &str) -> &'a Json {
        object.get(name).unwrap_or_else(|| panic!("no member {name}"))
    }

    fn text<'a>(object: &'a Object, name: &str) -> &'a str {
        member(object, name).as_str().expect("text")
    }

    /// `test_schema.RefinedPlanTests` replays the same file, so the two
    /// validators cannot differ on a case or in its text.
    #[test]
    fn each_case_is_judged_as_the_shared_file_states() {
        let fixture = read(&biscuit_test_harness::manifest_dir!().join("../../scripts/ci/fixtures/resolved-plan/refined-plan-cases.json"));
        let fixture = fixture.as_object().expect("an object");
        let judged = PolicyDate::parse(text(fixture, "judged")).expect("a date");
        let cases = member(fixture, "cases").as_array().expect("cases");
        assert!(cases.len() > 80, "the file lost cases: {}", cases.len());
        for case in cases {
            let case = case.as_object().expect("a case");
            let mut document = member(fixture, "plan").clone();
            for change in member(case, "edits").as_array().expect("edits") {
                let change = change.as_object().expect("an edit");
                let value = change.get("value").map(evidence_client::canonical::canonical);
                document = edit(&document, &[(text(change, "op"), text(change, "at"), value.as_deref().unwrap_or_default())]);
            }
            let expected: Vec<&str> =
                member(case, "problems").as_array().expect("problems").iter().map(|problem| problem.as_str().expect("text")).collect();
            assert_eq!(validate_resolved_plan(&document, judged, false), expected, "{}", text(case, "name"));
        }
    }

    #[test]
    fn the_shape_table_is_the_contract_artifacts() {
        let contract = read(&biscuit_test_harness::manifest_dir!().join("../../.github/ci/schemas/contract.json"));
        let plan = member(contract.as_object().expect("an object"), "resolved_plan").as_object().expect("an object");
        let shipped: Vec<(String, Vec<&str>)> = member(plan, "refined_shapes")
            .as_object()
            .expect("an object")
            .iter()
            .map(|(location, members)| {
                let members = members.as_array().expect("a list").iter().map(|member| member.as_str().expect("text"));
                (location.to_string_lossy(), members.collect())
            })
            .collect();
        let ported: Vec<(String, Vec<&str>)> =
            REFINED_PLAN_SHAPES.iter().map(|(location, members)| ((*location).to_owned(), members.to_vec())).collect();
        assert_eq!(ported, shipped);
    }
}

/// A plan of open work joins several lists, so a package one of them changed
/// may be a dependent another compiles; any other plan refuses that pair.
#[test]
fn only_open_work_may_schedule_a_compiled_dependent() {
    let anchor = |reason: &str, kind: &str| {
        format!(
            r#"[{{"environment": "ubuntu-latest", "mode": "incremental", "anchor": "{commit}", "reason": "{reason}", "source": {{"kind": "{kind}", "run_id": {run}, "head": {head}, "certification_sha256": null, "plan_sha256": null}}, "policy_delta": [], "inherited_cells": [], "reopened_cells": [], "required_cells": [{{"package": "claudine", "gate": "L1", "contract": "{contract}"}}], "inherited_probe": {{"packages": [], "cells": [], "builds": []}}}}]"#,
            commit = "d".repeat(40),
            run = if kind == "none" { "null" } else { "7" },
            head = if kind == "none" { "null".to_owned() } else { format!("\"{}\"", "d".repeat(40)) },
            contract = "e".repeat(64),
        )
    };
    let seam = r#"{"dependents": ["claudine"], "check_args": "-p claudine", "native": []}"#;
    let problem = "unknown-package: 'claudine' is compiled as a dependent of 'claudine' and must not also hold a package record";
    let open = anchor("open-work", "none");
    let certified = anchor("certified-ancestor", "nightly-certified");
    let sets = |anchors: &str| edit(&fixture(), &[("set", "/packages/0/dependent_seam", seam), ("set", "/coverage_anchors", anchors)]);
    assert_eq!(validate_resolved_plan(&sets(&open), today(), false), Vec::<String>::new());
    assert_eq!(validate_resolved_plan(&sets(&certified), today(), false), [problem]);
    let contradiction = anchor("open-work", "nightly-certified");
    assert!(
        validate_resolved_plan(&edit(&fixture(), &[("set", "/coverage_anchors", &contradiction)]), today(), false)
            .iter()
            .any(|problem| problem.contains("open-work")),
        "open work has no certified source"
    );
}
