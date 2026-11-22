//! Contract tests for the resolved-plan renderer.
//!
//! The renderer is a projection of the canonical plan, so the fixtures assert
//! that every cell and every governed reason survives the projection. A
//! reviewer who cannot see a cell cannot reconcile it with a constraint.

use super::*;

fn plan_json(prohibited: bool) -> String {
    let wsl = if prohibited {
        r#"{"package":"alpha","area":"pkg","environment":"wsl2-ubuntu","gate":"L1",
            "execution":"omit","origin":"none","state":"prohibited",
            "target_kinds":[],"compile_coverage_from":"","selection_reason":"constrained",
            "prohibition":{"owner":"ken","reason":"do not rerun WSL for this branch",
            "expiry":"2099-01-01"}}"#
    } else {
        r#"{"package":"alpha","area":"pkg","environment":"wsl2-ubuntu","gate":"L1",
            "execution":"reuse","origin":"prior-local","state":"reused",
            "target_kinds":[],"compile_coverage_from":"L1","selection_reason":"prior receipt",
            "evidence":{"measurements":"12 test(s), 0 failed, 61s",
            "evidence":{"ref":"refs/notes/ci-local/wsl2-ubuntu"}}}"#
    };
    format!(
        r#"{{
        "schema_version":8,"base":"{a}","head":"{b}","change_class":"package",
        "full_scope":false,"full_scope_gates":[],
        "areas":[{{"area":"pkg","selection_reason":"source change","packages":["alpha"],
            "execution_path":"rows"}}],
        "rows":{{"pkg":{{
          "test":[{{"package":"alpha","gate":"L1","environment":"ubuntu-latest",
            "runner":"ubuntu-latest"}}],
          "check":[],"lint":[],"wsl":[],
          "has_test_rows":true,"has_check_rows":false,"has_lint_rows":false,
          "has_wsl_rows":false}}}},
        "skip_policy":{{"source":".github/ci/ci-baseline.toml",
          "content_hash":"0123456789abcdef",
          "entries":[{{"package":"alpha","environment":"ubuntu-latest","gate":"L1",
            "owner":"@ken","reason":"flaky under load","source_run":"12345678901",
            "backend":"tmux","expiry":"2027-06-30"}}]}},
        "packages":[],"source_packages":["alpha"],"reverse_dependencies":[],
        "cells":[
          {{"package":"alpha","area":"pkg","environment":"macos-latest","gate":"L1",
            "execution":"reuse","origin":"local","state":"reused","target_kinds":["lib"],
            "compile_coverage_from":"L1","selection_reason":"this host's receipt",
            "evidence":{{"measurements":"7 test(s), 0 failed, 3s",
            "evidence":{{"ref":"refs/notes/ci-local/macos-latest"}}}}}},
          {{"package":"alpha","area":"pkg","environment":"ubuntu-latest","gate":"L1",
            "execution":"execute","origin":"ci","state":"pending","target_kinds":["lib"],
            "compile_coverage_from":"L1","selection_reason":"no evidence here",
            "build":"0123456789abcdef"}},
          {{"package":"alpha","area":"pkg","environment":"windows-latest","gate":"L2",
            "execution":"omit","origin":"none","state":"accepted-gap","target_kinds":[],
            "compile_coverage_from":"","selection_reason":"no backend",
            "gap":{{"owner":"@yankeeinlondon","reason":"no L2 backend on Windows",
            "expiry":"2027-01-31"}}}},
          {wsl}
        ],
        "builds":[
          {{"key":"0123456789abcdef","package":"alpha","producer":"ubuntu-latest",
            "artifact":"build-alpha-ubuntu-latest-0123456789abcdef",
            "compatible_environments":["ubuntu-latest","wsl2-ubuntu"],
            "compatibility_reason":"x86_64-unknown-linux-gnu archive produced on ubuntu-latest (x86_64/gnu/glibc); wsl2-ubuntu declares the same architecture, ABI, and libc",
            "consumers":[{{"environment":"ubuntu-latest","gate":"L1"}}],
            "identity":{{"package":"alpha"}}}}
        ],
        "accepted_evidence":[],"evidence_rejections":["gate-inputs-changed: alpha/macos-latest/L1"],
        "policy_gaps":[],"prohibited_cells":{prohibited_cells},
        "job_estimate":4,"preflight_os":["ubuntu-latest"],
        "preflight_reason":"package-local change","flags":{{}}}}"#,
        a = "a".repeat(40),
        b = "b".repeat(40),
        wsl = wsl,
        prohibited_cells = if prohibited {
            r#"["alpha/wsl2-ubuntu/L1"]"#
        } else {
            "[]"
        },
    )
}

fn parsed(prohibited: bool) -> Plan {
    serde_json::from_str(&plan_json(prohibited)).expect("fixture plan parses")
}

/// One cell's row, found by its key.
///
/// Asserting on rows rather than on rendered text is deliberate: the table
/// wraps and hyphenates to the terminal's width, so a text assertion would be
/// testing the layout engine instead of the projection.
fn row(prohibited: bool, key: &str) -> Vec<String> {
    rows(&parsed(prohibited))
        .into_iter()
        .find(|row| row[0] == key)
        .unwrap_or_else(|| panic!("no row for {key}"))
}

/// The detail line for one cell, from the narrative list under the table.
fn detail_of(prohibited: bool, key: &str) -> String {
    details(&parsed(prohibited))
        .into_iter()
        .find(|line| line.starts_with(&format!("`{key}`")))
        .unwrap_or_else(|| panic!("no detail line for {key}"))
}

#[test]
fn every_cell_appears_in_the_rendered_plan() {
    let output = render(&parsed(false), &Terminal::new());
    for key in [
        "alpha/macos-latest/L1",
        "alpha/ubuntu-latest/L1",
        "alpha/windows-latest/L2",
        "alpha/wsl2-ubuntu/L1",
    ] {
        assert!(output.contains(key), "the plan omits {key}:\n{output}");
    }
}

#[test]
fn every_disposition_is_visible() {
    let projected = rows(&parsed(false));
    let executions = projected.iter().map(|row| row[1].as_str()).collect::<Vec<_>>();
    let states = projected.iter().map(|row| row[3].as_str()).collect::<Vec<_>>();
    assert!(executions.contains(&"reuse") && executions.contains(&"execute"));
    assert!(executions.contains(&"omit"));
    assert!(states.contains(&"reused") && states.contains(&"pending"));
    assert!(states.contains(&"accepted-gap"));
    assert!(projected.iter().any(|row| row[2] == "prior-local"));
}

#[test]
fn a_reused_cell_shows_its_evidence_and_measurements() {
    let detail = detail_of(false, "alpha/macos-latest/L1");
    assert!(detail.contains("refs/notes/ci-local/macos-latest"), "{detail}");
    assert!(detail.contains("7 test(s), 0 failed, 3s"), "{detail}");
}

#[test]
fn a_reused_cell_from_the_evidence_store_shows_its_locator_and_revision() {
    let locator = "r2:rb/main/alpha/macos-latest/L1/0123abcd.json#obs-1";
    let text = plan_json(false).replace(
        r#""ref":"refs/notes/ci-local/macos-latest""#,
        &format!(r#""ref":"{locator}","revision":"rev-7""#),
    );
    let plan: Plan = serde_json::from_str(&text).expect("fixture plan parses");
    let detail = details(&plan)
        .into_iter()
        .find(|line| line.starts_with("`alpha/macos-latest/L1`"))
        .expect("a detail line for the reused cell");
    assert!(detail.contains(&format!("{locator} (revision rev-7)")), "{detail}");
    assert!(detail.contains("7 test(s), 0 failed, 3s"), "{detail}");
}

#[test]
fn an_ordinary_executing_cell_needs_no_detail_line() {
    // "it will run" is the whole story; a reason per executing cell would bury
    // the two kinds a reviewer must actually reconcile.
    assert!(!details(&parsed(false))
        .iter()
        .any(|line| line.starts_with("`alpha/ubuntu-latest/L1`")));
    assert_eq!("pending", row(false, "alpha/ubuntu-latest/L1")[3]);
}

#[test]
fn an_accepted_gap_shows_its_owner_and_expiry() {
    let detail = detail_of(false, "alpha/windows-latest/L2");
    assert!(detail.contains("@yankeeinlondon"), "{detail}");
    assert!(detail.contains("2027-01-31"), "{detail}");
    assert!(detail.contains("no L2 backend on Windows"), "{detail}");
}

#[test]
fn a_prohibited_cell_names_its_constraint_and_the_owning_area() {
    let detail = detail_of(true, "alpha/wsl2-ubuntu/L1");
    assert!(detail.contains("do not rerun WSL for this branch"), "{detail}");
    assert!(detail.contains("ken"), "{detail}");
    assert!(detail.contains("2099-01-01"), "{detail}");

    let banner = prohibition_summary(&parsed(true)).expect("a prohibition banner");
    assert!(banner.contains("1 prohibited cell(s)"), "{banner}");
    assert!(banner.contains("pkg"), "{banner}");
}

#[test]
fn a_plan_with_no_prohibition_says_nothing_about_one() {
    assert!(prohibition_summary(&parsed(false)).is_none());
    assert!(!render(&parsed(false), &Terminal::new()).contains("prohibited"));
}

#[test]
fn rejected_evidence_is_reported_rather_than_dropped() {
    // A refused receipt must be visible, or a reviewer cannot tell a missing
    // receipt from a rejected one.
    let output = render(&parsed(false), &Terminal::new());
    assert!(output.contains("gate-inputs-changed"), "{output}");
}

// ---------------------------------------------------------------------------
// The change inventory (spec section 7)
// ---------------------------------------------------------------------------

/// A plan carrying [`FIXTURE_INVENTORY`], otherwise minimal.
fn inventoried(inventory: &str, cells: &str) -> Plan {
    let text = format!(
        r#"{{"base":"{a}","head":"{b}","change_class":"documentation",
        "change_inventory":{inventory},"areas":[],"cells":[{cells}],
        "prohibited_cells":[],"job_estimate":0}}"#,
        a = "a".repeat(40),
        b = "b".repeat(40)
    );
    serde_json::from_str(&text).expect("the fixture plan parses")
}

#[test]
fn the_inventory_projection_names_every_changed_path() {
    let plan = inventoried(change_inventory::FIXTURE_INVENTORY, "");
    assert_eq!(
        change_inventory::FIXTURE_PLAIN_ENTRIES.map(str::to_owned).to_vec(),
        plan.change_inventory.plain_entries(),
        "the terminal renderer must project the shared payload unchanged"
    );
    assert_eq!(
        "**Change inventory** — 5 changed path(s).",
        plan.change_inventory.headline()
    );

    // And the projection actually reaches the rendered surface, spelled the way
    // the plan spells it: an entry the renderer computes and never prints is
    // not a report, and one the inline Markdown ate an underscore from names a
    // path that does not exist.
    let output = render(&plan, &Terminal::new());
    for path in change_inventory::FIXTURE_PATHS {
        assert!(output.contains(path), "the plan omits {path}:\n{output}");
    }
}

#[test]
fn an_empty_bucket_is_not_rendered_as_a_finding() {
    let plan = inventoried(change_inventory::FIXTURE_INVENTORY, "");
    assert!(
        !plan.change_inventory.plain_entries().iter().any(|entry| entry.contains("other")),
        "a bucket with no path must not be listed"
    );
}

#[test]
fn a_full_scope_plan_records_that_no_diff_was_consulted() {
    // `--all` reports the absence of a diff, never empty buckets a reader
    // would take for "nothing changed".
    let plan = inventoried(
        r#"{"diff_available":false,"reason":"explicit full-scope request"}"#,
        "",
    );
    assert!(plan.change_inventory.plain_entries().is_empty());
    let headline = plan.change_inventory.headline();
    assert!(headline.contains("no diff was consulted"), "{headline}");
    assert!(headline.contains("explicit full-scope request"), "{headline}");
}

#[test]
fn a_consulted_diff_that_named_no_path_says_so() {
    let plan = inventoried(r#"{"diff_available":true,"paths":{},"counts":{"total":0}}"#, "");
    assert_eq!(
        "**Change inventory** — the diff named no path.",
        plan.change_inventory.headline()
    );
}

#[test]
fn a_plan_that_schedules_nothing_states_that_no_package_test_is_required() {
    let output = render(
        &inventoried(change_inventory::FIXTURE_INVENTORY, ""),
        &Terminal::new(),
    );
    assert!(output.contains("No package test is required"), "{output}");
    // An affirmative scheduling decision, not a warning or a merge claim.
    for forbidden in ["WARN", "warning", "failed", "merge"] {
        assert!(!output.contains(forbidden), "{forbidden:?} in:\n{output}");
    }
}

#[test]
fn a_plan_that_schedules_a_cell_makes_no_such_statement() {
    let output = render(&parsed(false), &Terminal::new());
    assert!(!output.contains("No package test is required"), "{output}");
}

#[test]
fn a_plan_written_before_the_inventory_existed_still_renders() {
    // Schema 2 carried no `change_inventory`; the renderer must degrade to
    // "no diff was consulted" rather than refusing the document.
    let plan: Plan = serde_json::from_str(&format!(
        r#"{{"base":"{a}","head":"{b}","change_class":"package","areas":[],
        "cells":[],"prohibited_cells":[],"job_estimate":0}}"#,
        a = "a".repeat(40),
        b = "b".repeat(40)
    ))
    .expect("a schema-2 plan parses");
    assert!(plan.change_inventory.plain_entries().is_empty());
    assert!(render(&plan, &Terminal::new()).contains("no diff was consulted"));
}

// ---------------------------------------------------------------------------
// The archive-path guard's intent, from the dispatch cells
// ---------------------------------------------------------------------------

const GUARD_PLANNED: &str = "Archive-path guard — full-tree scan of the eligible corpus planned.";
const GUARD_PROHIBITED: &str = "Archive-path guard — full-tree scan prohibited.";
const GUARD_NOT_PLANNED: &str = "Archive-path guard — no guard execution planned.";

/// One ubuntu-latest lint cell in an otherwise minimal plan. `companions` is
/// spliced in verbatim as the cell's trailing members, so a case can omit the
/// member, mistype it, or repeat it.
fn lint_plan(execution: &str, state: &str, companions: &str) -> String {
    format!(
        r#"{{"base":"{a}","head":"{b}","change_class":"package","areas":[],
        "cells":[{{"package":"test-toolkit","area":"tools","environment":"ubuntu-latest",
            "gate":"lint","execution":"{execution}","origin":"ci","state":"{state}",
            "selection_reason":"source change"{companions}}}],
        "prohibited_cells":[],"job_estimate":1}}"#,
        a = "a".repeat(40),
        b = "b".repeat(40)
    )
}

const GUARD_RECORD: &str = r#","companions":[{"name":"archive-path-guard"}]"#;

fn intent_of(text: &str) -> &'static str {
    let plan = serde_json::from_str::<Plan>(text).expect("the fixture plan parses");
    let intent = guard_intent(&plan);
    let rendered = render_document(text.as_bytes(), &Terminal::new()).expect("the plan renders");
    assert!(rendered.contains(intent), "{intent:?} is not rendered:\n{rendered}");
    intent
}

fn refused(text: &str) -> String {
    match render_document(text.as_bytes(), &Terminal::new()) {
        Ok(rendered) => panic!("the plan rendered:\n{rendered}"),
        Err(error) => error.to_string(),
    }
}

#[test]
fn an_executing_guard_cell_plans_a_full_tree_scan() {
    assert_eq!(GUARD_PLANNED, intent_of(&lint_plan("execute", "pending", GUARD_RECORD)));
}

#[test]
fn a_prohibited_guard_cell_reads_as_prohibited_not_as_absent() {
    assert_eq!(GUARD_PROHIBITED, intent_of(&lint_plan("omit", "prohibited", GUARD_RECORD)));
}

#[test]
fn an_executing_guard_cell_outranks_a_prohibited_one() {
    let text = lint_plan("execute", "pending", GUARD_RECORD).replace(
        r#""cells":["#,
        r#""cells":[{"package":"other","area":"tools","environment":"ubuntu-latest",
            "gate":"lint","execution":"omit","origin":"none","state":"prohibited",
            "selection_reason":"constrained","companions":[{"name":"archive-path-guard"}]},"#,
    );
    assert_eq!(GUARD_PLANNED, intent_of(&text));
}

#[test]
fn a_missing_or_empty_companion_list_attaches_no_guard() {
    for companions in ["", r#","companions":[]"#] {
        assert_eq!(
            GUARD_NOT_PLANNED,
            intent_of(&lint_plan("execute", "pending", companions)),
            "{companions:?}"
        );
    }
}

#[test]
fn a_guard_off_the_ubuntu_lint_cell_is_not_planned() {
    let elsewhere = lint_plan("execute", "pending", GUARD_RECORD)
        .replace(r#""environment":"ubuntu-latest""#, r#""environment":"macos-latest""#);
    assert_eq!(GUARD_NOT_PLANNED, intent_of(&elsewhere));
    let another_gate =
        lint_plan("execute", "pending", GUARD_RECORD).replace(r#""gate":"lint""#, r#""gate":"L1""#);
    assert_eq!(GUARD_NOT_PLANNED, intent_of(&another_gate));
}

#[test]
fn another_or_empty_companion_name_matches_no_guard() {
    for companions in [
        r#","companions":[{"name":""}]"#,
        r#","companions":[{"name":"homelab-frontend"}]"#,
    ] {
        assert_eq!(
            GUARD_NOT_PLANNED,
            intent_of(&lint_plan("execute", "pending", companions)),
            "{companions:?}"
        );
    }
}

#[test]
fn a_guard_record_with_other_companion_fields_is_accepted() {
    let companions = r#","companions":[{"name":"archive-path-guard",
        "recipe":"cd tools/test-toolkit && just archive-path-guard",
        "environment":"ubuntu-latest","counts":null,
        "counts_reason":"a lint gate reports no test counts"}]"#;
    assert_eq!(GUARD_PLANNED, intent_of(&lint_plan("execute", "pending", companions)));
}

#[test]
fn a_malformed_companion_list_is_refused_rather_than_read_as_no_guard() {
    for companions in [
        r#","companions":null"#,
        r#","companions":{"name":"archive-path-guard"}"#,
        r#","companions":"archive-path-guard""#,
        r#","companions":[{"name":"archive-path-guard"},"archive-path-guard"]"#,
        r#","companions":[{"name":"archive-path-guard"},{"recipe":"x"}]"#,
        r#","companions":[1,null]"#,
        r#","companions":[{}]"#,
        r#","companions":[{"name":null}]"#,
        r#","companions":[{"name":7}]"#,
        r#","companions":[{"name":["archive-path-guard"]}]"#,
    ] {
        let error = refused(&lint_plan("execute", "pending", companions));
        assert!(!error.is_empty(), "{companions:?}");
    }
}

#[test]
fn a_duplicated_companion_member_is_refused() {
    let doubled_list = format!("{GUARD_RECORD}{GUARD_RECORD}");
    let error = refused(&lint_plan("execute", "pending", &doubled_list));
    assert!(error.contains("duplicate field `companions`"), "{error}");

    let doubled_name = r#","companions":[{"name":"archive-path-guard","name":"other"}]"#;
    let error = refused(&lint_plan("execute", "pending", doubled_name));
    assert!(error.contains("duplicate field `name`"), "{error}");
}

#[test]
fn a_plan_that_is_not_strict_json_is_refused() {
    let valid = lint_plan("execute", "pending", GUARD_RECORD);
    let trailing_garbage = format!("{valid} {{}}");
    let trailing_comma = valid.replace(r#""job_estimate":1}"#, r#""job_estimate":1,}"#);
    let comment = valid.replacen('{', "{ // a plan\n", 1);
    for text in [trailing_garbage, trailing_comma, comment] {
        refused(&text);
    }
}

#[test]
fn a_retired_top_level_guard_scope_is_ignored() {
    // Plans before generation 10 carried the scan scope at the top level.
    // The renderer is generation-tolerant: it reads the cells and nothing else.
    let text = lint_plan("execute", "pending", "").replace(
        r#""areas":[],"#,
        r#""areas":[],"archive_guard":{"selected":true,"mode":"full","paths":null,
            "reason":"a push"},"#,
    );
    assert_eq!(GUARD_NOT_PLANNED, intent_of(&text));
}

#[test]
fn every_build_shows_its_key_producer_and_consumers() {
    let projected = build_rows(&parsed(false));
    assert_eq!(1, projected.len(), "{projected:?}");
    assert_eq!("0123456789abcdef", projected[0][0]);
    assert_eq!("alpha", projected[0][1]);
    assert_eq!("ubuntu-latest", projected[0][2]);
    assert_eq!("ubuntu-latest/L1", projected[0][3]);
}

#[test]
fn a_build_states_why_its_consumers_are_compatible() {
    let detail = build_details(&parsed(false))
        .into_iter()
        .find(|line| line.starts_with("`0123456789abcdef`"))
        .expect("a compatibility reason");
    assert!(detail.contains("x86_64-unknown-linux-gnu"), "{detail}");
    assert!(detail.contains("wsl2-ubuntu"), "{detail}");
}

#[test]
fn the_build_table_is_rendered_beside_the_cells_not_inside_them() {
    // Build plumbing is never a result cell: a reviewer must be able to see
    // that the owner produces no gate outcome of its own.
    let output = render(&parsed(false), &Terminal::new());
    assert!(output.contains("Build records"), "{output}");
    assert!(output.contains("0123456789abcdef"), "{output}");
    assert_eq!(
        4,
        rows(&parsed(false)).len(),
        "the cell table must still hold exactly the plan's cells"
    );
}

#[test]
fn a_plan_that_schedules_no_owner_says_nothing_about_builds() {
    // An all-reused plan derives no build. Rendering an empty table would
    // suggest an owner ran and produced nothing.
    let mut plan = parsed(false);
    plan.builds.clear();
    let output = render(&plan, &Terminal::new());
    assert!(!output.contains("Build records"), "{output}");
}

#[test]
fn a_plan_without_the_optional_fields_still_renders() {
    // `evidence_rejections` is optional in the schema; a plan resolved with no
    // evidence at all omits it, and the renderer must not require it.
    let minimal = format!(
        r#"{{"base":"{a}","head":"{b}","change_class":"documentation","areas":[],
        "cells":[],"prohibited_cells":[],"job_estimate":0}}"#,
        a = "a".repeat(40),
        b = "b".repeat(40)
    );
    let plan: Plan = serde_json::from_str(&minimal).expect("a minimal plan parses");
    let output = render(&plan, &Terminal::new());
    assert!(output.contains("documentation"), "{output}");
    assert!(rows(&plan).is_empty());
    assert!(details(&plan).is_empty());
}

#[test]
fn the_dispatch_rows_are_rendered_as_the_plan_carries_them() {
    // The reviewer's question before triggering CI is what will actually be
    // dispatched. One row per executing cell, named by its cell key so it
    // reconciles against the table above it.
    let dispatched = dispatch_rows(&parsed(false));
    assert_eq!(
        vec![vec![
            "pkg".to_owned(),
            "test".to_owned(),
            "alpha/ubuntu-latest/L1".to_owned(),
            "ubuntu-latest".to_owned(),
        ]],
        dispatched
    );
    let output = render(&parsed(false), &Terminal::new());
    assert!(output.contains("Dispatch rows"), "{output}");
}

#[test]
fn a_plan_carrying_no_rows_says_nothing_about_dispatch() {
    // A plan from before the rows existed, or one that schedules nothing:
    // an empty dispatch table would read as "nothing was planned" rather than
    // "this document does not say".
    let mut plan = parsed(false);
    plan.rows.clear();
    let output = render(&plan, &Terminal::new());
    assert!(!output.contains("Dispatch rows"), "{output}");
}

#[test]
fn the_skip_snapshot_names_its_source_owner_and_expiry() {
    // The approvals a producer will apply, from the artifact it will read
    // them from: a reviewer can see the policy without opening the baseline.
    // Asserted on the detail lines rather than the rendered text, because the
    // renderer hyphenates a date across a line break at narrow widths.
    let plan = parsed(false);
    let policy = plan.skip_policy.as_ref().expect("the plan carries a snapshot");
    assert_eq!(
        vec![
            "`alpha/ubuntu-latest/L1` on tmux — flaky under load \
             (owner @ken, expires 2027-06-30)"
                .to_owned()
        ],
        skip_details(policy)
    );
    let output = render(&plan, &Terminal::new());
    assert!(output.contains("Approved skips"), "{output}");
    assert!(output.contains(".github/ci/ci-baseline.toml"), "{output}");
}

#[test]
fn an_approval_without_an_expiry_says_so_rather_than_leaving_it_blank() {
    // An approval with no end date is a permanent one; the reviewer has to see
    // that stated, not infer it from an empty position in the sentence.
    let mut plan = parsed(false);
    let policy = plan.skip_policy.as_mut().expect("the plan carries a snapshot");
    policy.entries[0].expiry = None;
    policy.entries[0].backend = None;
    assert_eq!(
        vec![
            "`alpha/ubuntu-latest/L1` — flaky under load (owner @ken, no expiry)".to_owned()
        ],
        skip_details(policy)
    );
}

#[test]
fn a_plan_whose_baseline_approves_nothing_still_names_the_file_it_read() {
    // An empty budget is a fact about the policy, not an absence of one: the
    // shipped baseline is empty, and a renderer that said nothing would leave
    // a reviewer unable to tell "approves nothing" from "was never read".
    let mut plan = parsed(false);
    plan.skip_policy
        .as_mut()
        .expect("the plan carries a snapshot")
        .entries
        .clear();
    let output = render(&plan, &Terminal::new());
    assert!(output.contains("Approved skips"), "{output}");
    assert!(output.contains(".github/ci/ci-baseline.toml"), "{output}");
}

#[test]
fn render_document_matches_rendering_the_parsed_plan() {
    let bytes = std::fs::read(
        biscuit_test_harness::manifest_dir!()
            .join("ci/fixtures/pre-push/plans/plan-macos-executing.json"),
    )
    .expect("fixture plan is readable");
    let term = Terminal::new();
    let parsed =
        serde_json::from_str::<Plan>(std::str::from_utf8(&bytes).expect("fixture plan is UTF-8"))
            .expect("fixture plan parses");

    let rendered = render_document(&bytes, &term).expect("fixture plan renders");

    assert_eq!(render(&parsed, &term), rendered);
}

#[test]
fn render_document_rejects_malformed_json() {
    let result = render_document(b"{\"base\":", &Terminal::new());

    assert!(result.is_err(), "malformed JSON rendered: {result:?}");
}

#[test]
fn a_current_reporting_plan_renders_every_dispatch_cell_and_its_guard() {
    let text = include_str!("ci/fixtures/resolved-plan/plan-v11-reporting.json");
    let output = render_document(text.as_bytes(), &Terminal::new()).expect("the renderer reads version 11");
    for key in ["alpha/ubuntu-latest/L1", "schematic-gen/macos-latest/L1"] {
        assert!(output.contains(key), "the plan omits {key}:\n{output}");
    }
    let plan: Plan = serde_json::from_str(text).expect("the renderer reads version 11");
    assert_eq!(GUARD_PLANNED, guard_intent(&plan));
}

#[test]
fn a_historical_version_9_plan_with_its_guard_scope_still_renders() {
    let text = include_str!("ci/fixtures/resolved-plan/plan-v9-reporting.json");
    let output = render_document(text.as_bytes(), &Terminal::new()).expect("the renderer reads version 9");
    for key in ["alpha/ubuntu-latest/L1", "schematic-gen/macos-latest/L1"] {
        assert!(output.contains(key), "the plan omits {key}:\n{output}");
    }
    let plan: Plan = serde_json::from_str(text).expect("the renderer reads version 9");
    assert_eq!(GUARD_PLANNED, guard_intent(&plan));
}
