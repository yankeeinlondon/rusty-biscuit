//! `summarize`'s evidence coverage section and its `ci-evidence-advisory`
//! reader. Every case renders through [`cmd_summarize`], so each refusal is
//! also proven to leave the rest of the report intact.

use super::*;

const ADVISORY_FIXTURE: &str = include_str!("ci/fixtures/ci-evidence-advisory/advisory-v11-reporting.json");
const LIVE: &str = "dddddddddddddddddddddddddddddddddddddddd";
const MOVED: &str = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";

fn fixture_plan() -> ResolvedPlan {
    serde_json::from_str(REPORTING_FIXTURE).unwrap()
}

fn advisory_value() -> serde_json::Value {
    serde_json::from_str(ADVISORY_FIXTURE).unwrap()
}

fn edited_advisory(edit: impl FnOnce(&mut serde_json::Value)) -> String {
    let mut value = advisory_value();
    edit(&mut value);
    value.to_string()
}

/// `summarize --plan <plan>` with `advisory` written beside it (passed as
/// `--evidence-advisory` when present) and `extra` flags; the report it wrote.
fn summarize_with(tag: &str, plan: &str, advisory: Option<&str>, extra: &[&str]) -> String {
    let temp = TempDir::new(tag);
    let plan_path = temp.path().join("resolved-plan.json");
    fs::write(&plan_path, plan).unwrap();
    let summary = temp.path().join("summary.md");
    let mut raw = vec![
        "--plan".to_owned(),
        plan_path.display().to_string(),
        "--summary".to_owned(),
        summary.display().to_string(),
    ];
    if let Some(advisory) = advisory {
        let path = temp.path().join("ci-evidence-advisory.json");
        fs::write(&path, advisory).unwrap();
        raw.extend(["--evidence-advisory".to_owned(), path.display().to_string()]);
    }
    raw.extend(extra.iter().map(|flag| (*flag).to_owned()));
    let args = Args::parse(raw.into_iter()).unwrap();
    assert_eq!(cmd_summarize(&args).unwrap(), 0, "summarize never fails on evidence");
    fs::read_to_string(&summary).unwrap()
}

fn summarize(tag: &str, advisory: Option<&str>, extra: &[&str]) -> String {
    summarize_with(tag, REPORTING_FIXTURE, advisory, extra)
}

/// The report still carries everything outside the coverage section.
fn assert_rest_renders(report: &str) {
    assert!(report.contains("## What changed"), "{report}");
    assert!(report.contains("| direct (own source changed) |"), "{report}");
    assert!(report.contains("The plan scheduled 9 cell(s)"), "{report}");
    assert!(report.contains("## Evidence coverage (advisory)"), "{report}");
    assert!(report.ends_with("this report makes none.\n"), "{report}");
}

fn assert_unavailable(report: &str, reason: &str) {
    assert_rest_renders(report);
    assert!(report.contains(&format!("Evidence coverage is **unavailable** (`{reason}`)")), "{report}");
    assert!(report.contains(&format!("| advisory artifact | unavailable | {} |", markdown_cell(reason))), "{report}");
    assert!(
        report.contains("| macos-latest | yes | 4 | unavailable | unavailable | unavailable | unavailable | unavailable | unavailable |"),
        "required counts come from the plan, outcomes are not zero: {report}"
    );
    assert!(!report.contains("No cells required"), "{report}");
    assert!(!report.contains("Consulted R2 index versions"), "{report}");
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// The fixture is an ordinary pull request (no `ci:all-os`): four reporting
/// environments, two dispatched, a durable store read while the inbox failed.
/// Its failures and conflicts are counted, not hidden by the outage.
#[test]
fn an_ordinary_pull_request_counts_every_reporting_environment_through_an_inbox_outage() {
    let report = summarize("advisory-ordinary", Some(ADVISORY_FIXTURE), &[]);
    assert_rest_renders(&report);
    assert!(report.contains("Evaluated checkout: `bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb` (the plan head"), "{report}");
    assert!(report.contains("Scope: prs/42; freshness rounds: 1."), "{report}");
    for row in [
        "| macos-latest | yes | 4 | 3 | 0 | 0 | 0 | 0 | 1 |",
        "| ubuntu-latest | yes | 5 | 1 | 1 | 1 | 2 | 0 | 0 |",
        "| windows-latest | no | 5 | 0 | 1 | 0 | 1 | 3 | 0 |",
        "| wsl2-ubuntu | no | 3 | 0 | 0 | 0 | 0 | 3 | 0 |",
        "| advisory artifact | available | — |",
        "| durable (R2) | available | — |",
        "| inbox | unavailable | read-failed |",
        "| rb/prs/42/alpha/index.json | \"v3\" |",
        "| rb/prs/42/delta/index.json | absent |",
        "| refs/ci-inbox/prs/42/head | `cccccccccccccccccccccccccccccccccccccccc` |",
    ] {
        assert!(report.contains(row), "missing {row:?}:\n{report}");
    }
    assert!(!report.contains("No cells required"), "{report}");
    assert!(!report.contains("PR source head at admission"), "no PR head flag, no PR head line: {report}");
}

#[test]
fn the_all_os_label_dispatches_every_reporting_environment() {
    let plan = edited_plan(REPORTING_FIXTURE, |root| {
        let names: Vec<serde_json::Value> = ["ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"]
            .into_iter()
            .map(|name| json!({ "name": name }))
            .collect();
        root.insert("environments".to_owned(), serde_json::Value::Array(names));
        root.insert("deferred_environments".to_owned(), json!([]));
    });
    let report = summarize_with("advisory-all-os", &plan, Some(ADVISORY_FIXTURE), &[]);
    for row in [
        "| macos-latest | yes | 4 |",
        "| ubuntu-latest | yes | 5 |",
        "| windows-latest | yes | 5 |",
        "| wsl2-ubuntu | yes | 3 |",
    ] {
        assert!(report.contains(row), "missing {row:?}:\n{report}");
    }
}

/// "No cells required" is a finding of an evaluation, so it appears only when
/// the advisory was read; unread, the zero is a plan count beside unavailable
/// outcomes.
#[test]
fn an_environment_with_no_requirement_says_so_only_when_evaluated() {
    let plan = edited_plan(REPORTING_FIXTURE, |root| {
        let rows = root["reporting_requirements"].as_array_mut().unwrap();
        rows.retain(|row| row["environment"] != "wsl2-ubuntu");
    });
    let advisory = edited_advisory(|value| {
        value["outcomes"].as_array_mut().unwrap().retain(|outcome| outcome["environment"] != "wsl2-ubuntu");
    });
    let read = summarize_with("advisory-empty-read", &plan, Some(&advisory), &[]);
    assert!(read.contains("| wsl2-ubuntu | no | 0 | No cells required | — | — | — | — | — |"), "{read}");
    assert!(read.contains("| windows-latest | no | 5 | 0 | 1 | 0 | 1 | 3 | 0 |"), "{read}");

    let unread = summarize_with("advisory-empty-unread", &plan, None, &[]);
    assert!(unread.contains("| wsl2-ubuntu | no | 0 | unavailable |"), "{unread}");
    assert!(!unread.contains("No cells required"), "{unread}");
}

#[test]
fn governed_gaps_are_counted_as_accepted_gaps() {
    let advisory = edited_advisory(|value| {
        for outcome in value["outcomes"].as_array_mut().unwrap() {
            if outcome["environment"] == "macos-latest" {
                outcome["outcome"] = json!("accepted-gap");
                outcome["reason"] = json!("accepted-gap");
            }
        }
    });
    let report = summarize("advisory-gaps", Some(&advisory), &[]);
    assert!(report.contains("| macos-latest | yes | 4 | 0 | 0 | 0 | 0 | 0 | 4 |"), "{report}");
}

#[test]
fn consulted_spellings_are_escaped_for_a_table_cell() {
    let advisory = edited_advisory(|value| {
        value["consulted"]["indexes"][0]["key"] = json!("rb/prs/42/alpha_beta/index.json");
        value["consulted"]["indexes"][1]["etag"] = json!("\"w_1\"");
        value["consulted"]["inbox"][0]["ref"] = json!("refs/ci-inbox/prs/42/my_branch");
    });
    let report = summarize("advisory-escape", Some(&advisory), &[]);
    assert!(report.contains(r"| rb/prs/42/alpha\_beta/index.json | "), "{report}");
    assert!(report.contains(r#"| "w\_1" |"#), "{report}");
    assert!(report.contains(r"| refs/ci-inbox/prs/42/my\_branch | "), "{report}");
}

#[test]
fn every_markdown_metacharacter_is_escaped() {
    assert_eq!(markdown_cell("a|b`c*d_e[f]g\\h"), r"a\|b\`c\*d\_e\[f\]g\\h");
    assert_eq!(markdown_cell("<x>&\ny\r"), "&lt;x&gt;&amp; y ");
    assert_eq!(markdown_cell("refs/ci-inbox/prs/42"), "refs/ci-inbox/prs/42");
}

/// A bucket that is not configured is a source state, independent of the
/// outcomes the verifier still typed.
#[test]
fn no_bucket_reports_the_durable_source_not_configured() {
    let advisory = edited_advisory(|value| {
        value["sources"] = json!({
            "durable": {"state": "unavailable", "reason": "not-configured"},
            "inbox": {"state": "available", "reason": null},
        });
        value["consulted"]["indexes"] = json!([]);
    });
    let report = summarize("advisory-no-bucket", Some(&advisory), &[]);
    assert!(report.contains("| durable (R2) | unavailable | not-configured |"), "{report}");
    assert!(report.contains("| inbox | available | — |"), "{report}");
    assert!(report.contains("Consulted R2 index versions: none."), "{report}");
    assert!(report.contains("| ubuntu-latest | yes | 5 | 1 | 1 | 1 | 2 | 0 | 0 |"), "{report}");
}

#[test]
fn the_notes_and_paused_authorities_mark_evidence_unavailable_whatever_the_artifact() {
    for (authority, reason, says) in [
        ("notes", "authority-notes", "scheduling reuses Git-note evidence as before"),
        ("paused", "authority-paused", "every attempt is retained"),
    ] {
        let report = summarize(
            &format!("advisory-{authority}"),
            Some(ADVISORY_FIXTURE),
            &["--evidence-authority", authority],
        );
        assert_unavailable(&report, reason);
        assert!(report.contains(says), "{report}");
    }
    let r2 = summarize("advisory-r2", Some(ADVISORY_FIXTURE), &["--evidence-authority", "r2"]);
    assert!(r2.contains("| advisory artifact | available | — |"), "{r2}");
}

#[test]
fn a_missing_artifact_keeps_the_rest_of_the_report() {
    let report = summarize("advisory-no-flag", None, &[]);
    assert_unavailable(&report, "artifact-missing");

    let absent = summarize("advisory-absent", None, &["--evidence-advisory", "/nonexistent/ci-evidence-advisory.json"]);
    assert_unavailable(&absent, "artifact-missing");
}

#[test]
fn the_scope_jobs_reason_replaces_artifact_missing() {
    let report = summarize("advisory-stated", None, &["--evidence-unavailable", "credit-disabled"]);
    assert_unavailable(&report, "credit-disabled");
    assert!(report.contains("the scope job published no evidence advisory"), "{report}");
}

#[test]
fn an_invalid_evidence_argument_degrades_to_unavailable() {
    for flags in [["--evidence-authority", "bucket"], ["--evidence-unavailable", "Not A Code"]] {
        let report = summarize("advisory-bad-flag", Some(ADVISORY_FIXTURE), &flags);
        assert_unavailable(&report, "invalid-argument");
    }
}

#[test]
fn the_pr_source_head_is_current_stale_or_unverified_and_labeled_apart_from_the_checkout() {
    for (live, status) in [(LIVE, "**current**"), (MOVED, "**stale**"), ("unreadable", "**unverified**")] {
        let report = summarize(
            "advisory-pr-head",
            Some(ADVISORY_FIXTURE),
            &["--pr-admitted-head", LIVE, "--pr-live-head", live],
        );
        assert!(report.contains(&format!("PR source head at admission: `{LIVE}`; live PR source head: ")), "{report}");
        assert!(report.contains(status), "{live}: {report}");
        assert!(report.contains("Evaluated checkout: `bbbb"), "{report}");
    }
    let malformed = summarize("advisory-pr-head-bad", None, &["--pr-admitted-head", "HEAD", "--pr-live-head", LIVE]);
    assert!(malformed.contains("**unverified**"), "{malformed}");
}

/// A default-generation (version 12) plan states no requirements: with no
/// evidence flag the report is the one it always was; with one, a single line
/// says why there is none.
#[test]
fn a_default_generation_plan_has_no_advisory() {
    let plan: ResolvedPlan = serde_json::from_str(PLAIN_FIXTURE).unwrap();
    let before = render_report(Some(&plan), &[]);
    let plain = summarize_with("advisory-v10-plain", PLAIN_FIXTURE, None, &[]);
    assert_eq!(plain, before, "no evidence flag leaves a version 12 report unchanged");

    let flagged = summarize_with("advisory-v10-flagged", PLAIN_FIXTURE, Some(ADVISORY_FIXTURE), &[]);
    assert!(
        flagged.contains("A version 12 plan states no reporting requirements, so this run has no evidence advisory."),
        "{flagged}"
    );
    assert!(!flagged.contains("| environment | dispatched |"), "{flagged}");
    assert!(flagged.ends_with("this report makes none.\n"), "{flagged}");
}

// ---------------------------------------------------------------------------
// The strict reader
// ---------------------------------------------------------------------------

/// `text` is refused with a problem at `pointer`, and the report built around
/// it still renders, saying the artifact is invalid.
fn assert_refused(text: &str, pointer: &str) {
    let problems = read_advisory(text.as_bytes(), &fixture_plan()).expect_err("refused");
    assert!(
        problems.iter().any(|problem| problem.pointer == pointer),
        "expected a problem at {pointer:?}, got {problems:?}"
    );
    let report = summarize("advisory-refused", Some(text), &[]);
    assert_unavailable(&report, "artifact-invalid");
    assert!(report.contains("Note: the advisory artifact is invalid: "), "{report}");
}

#[test]
fn the_control_fixture_reads() {
    let advisory = read_advisory(ADVISORY_FIXTURE.as_bytes(), &fixture_plan()).expect("the control reads");
    assert_eq!(advisory.outcomes.len(), 17);
    assert_eq!(advisory.indexes[1], ("rb/prs/42/delta/index.json".to_owned(), None), "a null ETag is an absent index");
    let order: Vec<_> = advisory.outcomes.iter().map(|(cell, _)| cell.key()).collect();
    let expected = advisory_requirements(&fixture_plan());
    assert_eq!(order, expected.iter().map(AdvisoryCell::key).collect::<Vec<_>>());
    assert!(expected[..9].iter().all(|cell| cell.dispatch) && expected[9..].iter().all(|cell| !cell.dispatch));
}

/// The reporting job reads the plan after the evidence overlay rewrote it, so
/// a digest of other bytes is not a mismatch; only its spelling is checked.
#[test]
fn the_plan_digest_is_format_checked_only() {
    let other = edited_advisory(|value| value["plan_sha256"] = json!("0".repeat(64)));
    read_advisory(other.as_bytes(), &fixture_plan()).expect("another well-formed digest reads");
}

#[test]
fn an_advisory_for_a_version_10_plan_is_invalid() {
    let plan: ResolvedPlan = serde_json::from_str(PLAIN_FIXTURE).unwrap();
    let problems = read_advisory(ADVISORY_FIXTURE.as_bytes(), &plan).expect_err("refused");
    assert!(problems.iter().any(|problem| problem.pointer == "/outcomes"), "{problems:?}");
}

/// No problem quotes the document: an unknown field and a duplicated key are
/// located, never named.
#[test]
fn a_problem_never_carries_a_value_from_the_document() {
    let text = edited_advisory(|value| value["secret_token"] = json!("ghp_value"));
    let problems = read_advisory(text.as_bytes(), &fixture_plan()).expect_err("refused");
    let duplicate = ADVISORY_FIXTURE.replacen('{', r#"{"secret_token": 1, "secret_token": 2,"#, 1);
    let more = read_advisory(duplicate.as_bytes(), &fixture_plan()).expect_err("refused");
    for problem in problems.iter().chain(&more) {
        assert!(!problem.to_string().contains("secret") && !problem.to_string().contains("ghp"), "{problem}");
    }
    let report = summarize("advisory-no-leak", Some(&text), &[]);
    assert!(!report.contains("secret") && !report.contains("ghp"), "{report}");
}

macro_rules! refused_edits {
    ($($name:ident: $pointer:expr => $edit:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_refused(&edited_advisory($edit), $pointer);
        }
    )*};
}

macro_rules! refused_texts {
    ($($name:ident: $pointer:expr => $text:expr;)*) => {$(
        #[test]
        fn $name() {
            let text: String = $text;
            assert_ne!(text, ADVISORY_FIXTURE);
            assert_refused(&text, $pointer);
        }
    )*};
}

fn remove(value: &mut serde_json::Value, name: &str) {
    value.as_object_mut().unwrap().remove(name).expect("the field exists");
}

refused_edits! {
    root_not_an_object: "" => |value| *value = json!([]);
    root_unknown_field: "" => |value| value["extra"] = json!(1);
    kind_absent: "/kind" => |value| remove(value, "kind");
    kind_null: "/kind" => |value| value["kind"] = json!(null);
    kind_wrong: "/kind" => |value| value["kind"] = json!("ci-evidence-report");
    schema_version_absent: "/schema_version" => |value| remove(value, "schema_version");
    schema_version_null: "/schema_version" => |value| value["schema_version"] = json!(null);
    schema_version_string: "/schema_version" => |value| value["schema_version"] = json!("1");
    schema_version_future: "/schema_version" => |value| value["schema_version"] = json!(2);
    plan_sha256_absent: "/plan_sha256" => |value| remove(value, "plan_sha256");
    plan_sha256_null: "/plan_sha256" => |value| value["plan_sha256"] = json!(null);
    plan_sha256_empty: "/plan_sha256" => |value| value["plan_sha256"] = json!("");
    plan_sha256_uppercase: "/plan_sha256" => |value| value["plan_sha256"] = json!("A".repeat(64));
    head_absent: "/head" => |value| remove(value, "head");
    head_null: "/head" => |value| value["head"] = json!(null);
    head_number: "/head" => |value| value["head"] = json!(7);
    head_of_another_plan: "/head" => |value| value["head"] = json!(MOVED);
    scope_absent: "/scope" => |value| remove(value, "scope");
    scope_null: "/scope" => |value| value["scope"] = json!(null);
    scope_empty: "/scope" => |value| value["scope"] = json!("");
    scope_unknown: "/scope" => |value| value["scope"] = json!("prs/042");
    rounds_absent: "/rounds" => |value| remove(value, "rounds");
    rounds_null: "/rounds" => |value| value["rounds"] = json!(null);
    rounds_string: "/rounds" => |value| value["rounds"] = json!("1");
    rounds_over_the_limit: "/rounds" => |value| value["rounds"] = json!(4);
    rounds_negative: "/rounds" => |value| value["rounds"] = json!(-1);
    sources_absent: "/sources" => |value| remove(value, "sources");
    sources_null: "/sources" => |value| value["sources"] = json!(null);
    sources_list: "/sources" => |value| value["sources"] = json!([]);
    sources_empty: "/sources/durable" => |value| value["sources"] = json!({});
    sources_unknown_source: "/sources" => |value| value["sources"]["cache"] = json!({"state": "available", "reason": null});
    durable_null: "/sources/durable" => |value| value["sources"]["durable"] = json!(null);
    durable_unknown_field: "/sources/durable" => |value| value["sources"]["durable"]["detail"] = json!("x");
    durable_state_absent: "/sources/durable/state" => |value| remove(&mut value["sources"]["durable"], "state");
    durable_state_null: "/sources/durable/state" => |value| value["sources"]["durable"]["state"] = json!(null);
    durable_reason_absent: "/sources/durable/reason" => |value| remove(&mut value["sources"]["durable"], "reason");
    available_with_a_reason: "/sources/durable/reason" => |value| value["sources"]["durable"]["reason"] = json!("read-failed");
    unavailable_without_a_reason: "/sources/inbox/reason" => |value| value["sources"]["inbox"]["reason"] = json!(null);
    unavailable_with_an_unknown_reason: "/sources/inbox/reason" => |value| value["sources"]["inbox"]["reason"] = json!("timeout");
    consulted_absent: "/consulted" => |value| remove(value, "consulted");
    consulted_null: "/consulted" => |value| value["consulted"] = json!(null);
    consulted_unknown_field: "/consulted" => |value| value["consulted"]["blobs"] = json!([]);
    indexes_absent: "/consulted/indexes" => |value| remove(&mut value["consulted"], "indexes");
    indexes_null: "/consulted/indexes" => |value| value["consulted"]["indexes"] = json!(null);
    indexes_object: "/consulted/indexes" => |value| value["consulted"]["indexes"] = json!({});
    indexes_one_wrong_member: "/consulted/indexes/1" => |value| value["consulted"]["indexes"][1] = json!("key");
    indexes_every_member_wrong: "/consulted/indexes/1" => |value| value["consulted"]["indexes"] = json!([1, 2]);
    indexes_unsorted: "/consulted/indexes" => |value| value["consulted"]["indexes"].as_array_mut().unwrap().reverse();
    indexes_repeated: "/consulted/indexes" => |value| {
        let first = value["consulted"]["indexes"][0].clone();
        value["consulted"]["indexes"][1] = first;
    };
    index_key_unsafe: "/consulted/indexes/0/key" => |value| value["consulted"]["indexes"][0]["key"] = json!("rb/../index.json");
    index_key_empty: "/consulted/indexes/0/key" => |value| value["consulted"]["indexes"][0]["key"] = json!("");
    index_etag_omitted: "/consulted/indexes/1/etag" => |value| remove(&mut value["consulted"]["indexes"][1], "etag");
    index_etag_number: "/consulted/indexes/0/etag" => |value| value["consulted"]["indexes"][0]["etag"] = json!(3);
    index_etag_unsafe: "/consulted/indexes/0/etag" => |value| value["consulted"]["indexes"][0]["etag"] = json!("v|1");
    index_unknown_field: "/consulted/indexes/0" => |value| value["consulted"]["indexes"][0]["size"] = json!(1);
    inbox_absent: "/consulted/inbox" => |value| remove(&mut value["consulted"], "inbox");
    inbox_null: "/consulted/inbox" => |value| value["consulted"]["inbox"] = json!(null);
    inbox_one_wrong_member: "/consulted/inbox/1" => |value| {
        value["consulted"]["inbox"].as_array_mut().unwrap().push(json!(null));
    };
    inbox_every_member_wrong: "/consulted/inbox/0" => |value| value["consulted"]["inbox"] = json!([true]);
    inbox_repeated: "/consulted/inbox" => |value| {
        let first = value["consulted"]["inbox"][0].clone();
        value["consulted"]["inbox"].as_array_mut().unwrap().push(first);
    };
    inbox_ref_unsafe: "/consulted/inbox/0/ref" => |value| value["consulted"]["inbox"][0]["ref"] = json!("refs/ci-inbox/../x");
    inbox_ref_outside_refs: "/consulted/inbox/0/ref" => |value| value["consulted"]["inbox"][0]["ref"] = json!("heads/main");
    inbox_commit_short: "/consulted/inbox/0/commit" => |value| value["consulted"]["inbox"][0]["commit"] = json!("cccc");
    inbox_commit_absent: "/consulted/inbox/0/commit" => |value| remove(&mut value["consulted"]["inbox"][0], "commit");
    outcomes_absent: "/outcomes" => |value| remove(value, "outcomes");
    outcomes_null: "/outcomes" => |value| value["outcomes"] = json!(null);
    outcomes_object: "/outcomes" => |value| value["outcomes"] = json!({});
    outcomes_empty: "/outcomes" => |value| value["outcomes"] = json!([]);
    outcomes_one_wrong_member: "/outcomes/3" => |value| value["outcomes"][3] = json!("passed");
    outcomes_every_member_wrong: "/outcomes/16" => |value| {
        let count = value["outcomes"].as_array().unwrap().len();
        value["outcomes"] = serde_json::Value::Array(vec![json!(0); count]);
    };
    outcome_missing: "/outcomes" => |value| drop(value["outcomes"].as_array_mut().unwrap().pop());
    outcome_unexpected: "/outcomes/16" => |value| value["outcomes"][16]["package"] = json!("zeta");
    outcome_duplicated: "/outcomes/17" => |value| {
        let first = value["outcomes"][0].clone();
        value["outcomes"].as_array_mut().unwrap().push(first);
    };
    outcome_out_of_order: "/outcomes" => |value| value["outcomes"].as_array_mut().unwrap().swap(0, 1);
    outcome_dispatch_flipped: "/outcomes/0/dispatch" => |value| value["outcomes"][0]["dispatch"] = json!(false);
    outcome_unknown_field: "/outcomes/0" => |value| value["outcomes"][0]["detail"] = json!("x");
    outcome_package_absent: "/outcomes/0/package" => |value| remove(&mut value["outcomes"][0], "package");
    outcome_package_null: "/outcomes/0/package" => |value| value["outcomes"][0]["package"] = json!(null);
    outcome_package_empty: "/outcomes/0/package" => |value| value["outcomes"][0]["package"] = json!("");
    outcome_environment_absent: "/outcomes/0/environment" => |value| remove(&mut value["outcomes"][0], "environment");
    outcome_environment_unknown: "/outcomes/0/environment" => |value| value["outcomes"][0]["environment"] = json!("freebsd");
    outcome_gate_absent: "/outcomes/0/gate" => |value| remove(&mut value["outcomes"][0], "gate");
    outcome_gate_unknown: "/outcomes/0/gate" => |value| value["outcomes"][0]["gate"] = json!("l1");
    outcome_dispatch_absent: "/outcomes/0/dispatch" => |value| remove(&mut value["outcomes"][0], "dispatch");
    outcome_dispatch_null: "/outcomes/0/dispatch" => |value| value["outcomes"][0]["dispatch"] = json!(null);
    outcome_dispatch_string: "/outcomes/0/dispatch" => |value| value["outcomes"][0]["dispatch"] = json!("true");
    outcome_outcome_absent: "/outcomes/0/outcome" => |value| remove(&mut value["outcomes"][0], "outcome");
    outcome_outcome_null: "/outcomes/0/outcome" => |value| value["outcomes"][0]["outcome"] = json!(null);
    outcome_outcome_unknown: "/outcomes/0/outcome" => |value| value["outcomes"][0]["outcome"] = json!("pass");
    outcome_reason_absent: "/outcomes/0/reason" => |value| remove(&mut value["outcomes"][0], "reason");
    passed_with_a_reason: "/outcomes/0/reason" => |value| value["outcomes"][0]["reason"] = json!("no-evidence");
    failed_without_a_reason: "/outcomes/2/reason" => |value| value["outcomes"][2]["reason"] = json!(null);
    failed_with_an_empty_reason: "/outcomes/2/reason" => |value| value["outcomes"][2]["reason"] = json!("");
    failed_with_prose: "/outcomes/2/reason" => |value| value["outcomes"][2]["reason"] = json!("Read failed at /tmp/x");
}

refused_texts! {
    duplicate_root_key: "" => ADVISORY_FIXTURE.replacen('{', r#"{"rounds": 1,"#, 1);
    duplicate_nested_key: "" => ADVISORY_FIXTURE.replacen(r#""durable": {"#, r#""durable": {"state": "available","#, 1);
    trailing_content: "" => format!("{ADVISORY_FIXTURE}{{}}");
    not_json: "" => ADVISORY_FIXTURE.replacen('{', "// advisory\n{", 1);
    rounds_float: "/rounds" => ADVISORY_FIXTURE.replacen(r#""rounds": 1"#, r#""rounds": 1.0"#, 1);
}
