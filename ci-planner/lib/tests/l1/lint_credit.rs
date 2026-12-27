//! L1: what a plan states so that a recorded local lint can stand for Linux
//! lint, and what the overlay makes of such a record. Whether a record
//! qualifies is `evidence-client`'s question.

use ci_planner::apply::{AppliedEvidence, apply_accepted_cells};
use ci_planner::doc::{Json, Object, ObjectExt};
use ci_planner::obj;
use ci_planner::{VerificationContext, apply_evidence, validate_selection, verify_selection};
use evidence_client::git_inputs::{ObjectId, policy_digest};
use evidence_client::plan_contract::{canonical_plan, validate_resolved_plan};
use evidence_client::qualification::COMMAND_PASS;
use evidence_client::{CellDecision, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};

use crate::context::{HEAD, today};
use crate::selection::scope::{cell, list, texts};
use crate::test_code::{Change, Committed, from_anchor, push, with_lint};

const LINUX: &str = "ubuntu-latest";
const MACOS: &str = "macos-latest";
const WINDOWS: &str = "windows-latest";

/// A change to `alpha`'s shipped code that adds a Windows-only item, so its
/// macOS lint stands for Linux's and its Windows lint does not.
fn windows_only_item() -> Change {
    Change::edit("alpha/lib/src/lib.rs", "    n * 2\n}\n", "    n * 2\n}\n\n#[cfg(windows)]\npub fn windows() {}\n")
}

fn lint<'a>(plan: &'a Object, package: &str) -> &'a Object {
    cell(plan, package, LINUX, "lint").expect("a Linux lint cell")
}

fn verdict<'a>(lint: &'a Object, supplier: &str) -> (&'a str, &'a str) {
    let verdict = lint.object_of("native_lint").and_then(|verdicts| verdicts.object_of(supplier)).expect("a verdict");
    (verdict.str_of("state").expect("a state"), verdict.str_of("reason").unwrap_or_default())
}

fn names(plan: &Object, member: &str) -> Vec<String> {
    list(plan, member).iter().filter_map(|entry| entry.str_of("name").map(str::to_owned)).collect()
}

#[test]
fn a_pull_request_states_which_local_lints_stand_for_linux_and_why_not() {
    let plan = windows_only_item().plan();
    let alpha = lint(&plan, "alpha");
    assert_eq!(alpha.bool_of("reusable"), Some(true));
    assert_eq!(verdict(alpha, MACOS), ("eligible", ""));
    assert_eq!(
        verdict(alpha, WINDOWS),
        ("refused", "alpha/lib/src/lib.rs:5: cfg(windows) is false on Linux and true on Windows")
    );
    assert_eq!(plan.str_of("rust_toolchain"), Some("1.98.1"), "a lint's compiler is compared with the committed one");
    assert_eq!(names(&plan, "environments"), [LINUX, MACOS]);
    assert_eq!(names(&plan, "lint_suppliers"), [WINDOWS], "the pull request schedules macOS itself");
}

#[test]
fn only_a_pull_request_admits_a_local_lint() {
    let change = windows_only_item();
    let mut request = change.request();
    request.event = Some("push".to_owned());
    let push = change.select(&request).plan;
    let push = push.as_object().expect("a plan");
    assert!(!lint(push, "alpha").contains("native_lint"));
    assert!(!push.contains("lint_suppliers"));

    let mut request = change.request();
    request.plan_generation = Some(12);
    let earlier = change.select(&request).plan;
    let earlier = earlier.as_object().expect("a plan");
    assert!(!lint(earlier, "alpha").contains("native_lint"));
    assert_eq!(lint(earlier, "alpha").bool_of("reusable"), Some(false));
    assert!(!earlier.contains("rust_toolchain"));
}

#[test]
fn files_that_cannot_be_read_refuse_every_local_lint_and_share_nothing() {
    let mut change = windows_only_item();
    change.tree = Some(|| Ok(None));
    let outcome = change.select(&change.request());
    let plan = outcome.plan.as_object().expect("a plan");
    for supplier in [MACOS, WINDOWS] {
        assert_eq!(verdict(lint(plan, "alpha"), supplier), ("refused", "the head's files were not available to compare"));
    }
    assert!(outcome.withheld.is_some(), "another host may have them");
}

/// The plan of [`windows_only_item`], as `generation`, with two suites on
/// `alpha`'s lint cell.
fn with_companions(generation: u32) -> Json {
    let change = windows_only_item();
    let mut request = change.request();
    request.plan_generation = Some(generation);
    let mut plan = change.select(&request).plan.as_object().expect("a plan").clone();
    let suite = |name: &str| {
        Json::Object(obj! {
            "name" => name, "environment" => LINUX, "recipe" => format!("just {name}"), "counts" => Json::Null,
            "counts_reason" => "a lint gate reports no test counts",
        })
    };
    // An active plan states each cell's suites a second time, as a requirement.
    for (member, value) in [
        ("cells", Json::Array(vec![suite("docs"), suite("frontend")])),
        ("reporting_requirements", ci_planner::doc::strings(["docs", "frontend"])),
    ] {
        let Some(mut entries) = plan.array_of(member).map(<[Json]>::to_vec) else { continue };
        for entry in entries.iter_mut().filter_map(Json::as_object_mut) {
            if (entry.str_of("package"), entry.str_of("environment"), entry.str_of("gate")) == (Some("alpha"), Some(LINUX), Some("lint")) {
                let holder = if member == "cells" { entry } else { entry.get_mut("coverage").and_then(Json::as_object_mut).expect("coverage") };
                holder.insert("companions", value.clone());
            }
        }
        plan.insert(member, Json::Array(entries));
    }
    Json::Object(plan)
}

fn evidence(outcome: &str, supplied_by: Option<&str>, remaining: &[&str]) -> Json {
    let mut entry = obj! {
        "package" => "alpha", "environment" => LINUX, "gate" => "lint", "origin" => "local", "outcome" => outcome,
        "covered_by" => "command", "measurements" => "lint command passed; no test counts",
    };
    if let Some(environment) = supplied_by {
        entry.insert("supplied_by", environment);
    }
    if !remaining.is_empty() {
        entry.insert("remaining_companions", ci_planner::doc::strings(remaining));
    }
    Json::Object(entry)
}

#[track_caller]
fn apply(plan: &Json, accepted: &[Json], blocking: &[Json]) -> Object {
    let evidence = AppliedEvidence { accepted_cells: accepted, blocking_evidence: blocking, ..AppliedEvidence::default() };
    let applied = apply_accepted_cells(plan, &evidence, None, today()).expect("the overlay applies");
    assert_eq!(validate_resolved_plan(&applied, today(), false), Vec::<String>::new());
    applied.as_object().expect("a plan").clone()
}

#[test]
fn a_whole_lint_is_reused_and_names_the_environment_that_supplied_it() {
    let plan = Json::Object(windows_only_item().plan());
    let applied = apply(&plan, &[evidence("pass", Some(MACOS), &[])], &[]);
    let lint = lint(&applied, "alpha");
    assert_eq!((lint.str_of("execution"), lint.str_of("state")), (Some("reuse"), Some("reused")));
    assert_eq!(lint.object_of("evidence").and_then(|evidence| evidence.str_of("supplied_by")), Some(MACOS));
    let rows = ci_planner::doc::canonical(applied.get("rows").expect("rows"));
    assert!(!rows.contains(r#""gate":"lint","package":"alpha""#) && rows.contains(r#""package":"alpha""#), "{rows}");
}

#[test]
fn a_partial_lint_leaves_the_cell_only_the_suites_it_does_not_prove() {
    let applied = apply(&with_companions(14), &[evidence(COMMAND_PASS, Some(MACOS), &["frontend"])], &[]);
    let lint = lint(&applied, "alpha");
    assert_eq!((lint.str_of("execution"), lint.str_of("state")), (Some("execute"), Some("pending")));
    assert_eq!(lint.bool_of("companions_only"), Some(true));
    assert_eq!(lint.strings_of("target_kinds"), Some(Vec::new()), "Clippy does not run");
    let companions: Vec<Option<&str>> =
        lint.array_of("companions").expect("companions").iter().map(|entry| entry.as_object().and_then(|entry| entry.str_of("name"))).collect();
    assert_eq!(companions, [Some("frontend")]);
    let credit = lint.object_of("clippy_evidence").expect("the credit");
    assert_eq!((credit.str_of("outcome"), credit.str_of("supplied_by")), (Some("pass"), Some(MACOS)));
    assert!(!credit.contains("remaining_companions"));
    let reason = lint.str_of("selection_reason").expect("a reason");
    assert!(reason.ends_with("; Clippy is satisfied by macos-latest (local), so this cell runs only frontend"), "{reason}");
}

#[test]
fn a_partial_lint_that_does_not_fit_the_cell_changes_nothing() {
    let plan = with_companions(14);
    let before = lint(plan.as_object().expect("a plan"), "alpha").clone();
    // A suite the cell does not carry was computed for another plan.
    let applied = apply(&plan, &[evidence(COMMAND_PASS, None, &["frontend", "sweep"])], &[]);
    assert_eq!(lint(&applied, "alpha"), &before);

    let conflict = Json::Object(obj! {
        "package" => "alpha", "environment" => LINUX, "gate" => "lint", "kind" => "conflict", "reason" => "nothing orders them",
        "references" => vec![Json::Object(obj! { "identifier" => "a", "source" => "r2:a#a" })],
    });
    let applied = apply(&plan, &[evidence(COMMAND_PASS, None, &["frontend"])], &[conflict]);
    assert!(!lint(&applied, "alpha").contains("companions_only"), "a conflict outranks the credit");
}

#[test]
fn an_earlier_generation_ignores_a_lint_record() {
    let change = windows_only_item();
    let mut request = change.request();
    request.plan_generation = Some(12);
    let plan = change.select(&request).plan;
    let applied = apply(&plan, &[evidence("pass", None, &[]), evidence(COMMAND_PASS, None, &["frontend"])], &[]);
    assert_eq!(lint(&applied, "alpha").str_of("execution"), Some("execute"));
}

/// The bucket's verifier answers with decisions, not accepted cells: a lint
/// whose suites are not all proved is `Missing` and still carries its credit.
#[test]
fn a_bucket_decision_credits_clippy_as_a_note_does() {
    let selection = validate_selection(canonical_plan(&with_companions(15)).as_bytes(), today()).expect("a selection");
    let context = VerificationContext {
        repository: RepositoryContext::rusty_biscuit(),
        scope: Scope::PullRequest(7),
        head: ObjectId(HEAD.to_owned()),
        context_digest: "1".repeat(64),
    };
    let applied = |credited: Option<&Json>| {
        let verify = |request: &VerificationRequest| {
            let decisions = request.cells().iter().map(|cell| CellDecision {
                cell: cell.clone(),
                state: CellState::Missing,
                reasons: Vec::new(),
                evidence: credited.filter(|_| cell.package == "alpha" && cell.gate == "lint").and_then(Json::as_object).cloned(),
                blocker: None,
                candidates: Vec::new(),
            });
            Ok(VerificationResult {
                decisions: decisions.collect(),
                policy_digest: policy_digest().to_owned(),
                head: Some(request.head().clone()),
                scope: Some(request.scope().clone()),
                ..VerificationResult::default()
            })
        };
        let decisions = verify_selection(&selection, &context, &verify).expect("verified");
        apply_evidence(&selection, &context, &decisions, today()).expect("applies").plan.as_object().expect("a plan").clone()
    };

    let credited = applied(Some(&evidence(COMMAND_PASS, Some(MACOS), &["frontend"])));
    let from_note = apply(&with_companions(14), &[evidence(COMMAND_PASS, Some(MACOS), &["frontend"])], &[]);
    let text = |plan: &Object| ci_planner::doc::canonical(&Json::Object(lint(plan, "alpha").clone()));
    assert_eq!(text(&credited), text(&from_note));
    assert_eq!(lint(&credited, "alpha").bool_of("companions_only"), Some(true));
    assert!(!lint(&applied(None), "alpha").contains("clippy_evidence"));
}

fn portable_alpha_and_linux_only_beta() -> Change {
    Change::new(&[
        ("alpha/lib/src/lib.rs", Some("pub fn double(n: u32) -> u32 {\n    n + n\n}\n\n#[cfg(test)]\nmod tests;\n")),
        ("beta/lib/src/lib.rs", Some("#[cfg(target_os = \"linux\")]\npub fn four() -> u32 {\n    alpha::double(2)\n}\n")),
    ])
}

/// `alpha`'s macOS lint stood for Linux's, so the pull request never ran it
/// there and its receipt lists `alpha` whole; `beta`'s was refused, so its
/// receipt lists `beta`'s lint. The merge lints both on Linux.
#[test]
fn the_push_that_merges_a_credited_or_refused_lint_runs_it_on_linux() {
    let change = portable_alpha_and_linux_only_beta();
    let pull_request = change.plan();
    assert_eq!(texts(&pull_request, "reduced_packages"), Vec::<String>::new(), "a verdict takes nothing from the plan");
    assert_eq!(verdict(lint(&pull_request, "alpha"), MACOS), ("eligible", ""));
    assert_eq!(
        verdict(lint(&pull_request, "beta"), MACOS),
        ("refused", "beta/lib/src/lib.rs:1: cfg(target_os = \"linux\") is true on Linux and false on macOS")
    );
    let executed = |plan: &Object, package: &str| -> Option<String> {
        cell(plan, package, LINUX, "lint").and_then(|lint| lint.str_of("execution")).map(str::to_owned)
    };
    let ran = Some("execute".to_owned());
    let merged = apply(&Json::Object(pull_request), &[evidence("pass", Some(MACOS), &[])], &[]);
    assert_eq!((executed(&merged, "alpha").as_deref(), executed(&merged, "beta")), (Some("reuse"), ran.clone()));

    let plan = |request: &ci_planner::SelectRequest| change.select(request).plan.as_object().expect("a plan").clone();
    // Neither carries a way for a macOS lint to stand for it again.
    let restored = plan(&with_lint(push(Some(r#"["alpha"]"#)), r#"["beta"]"#));
    assert_eq!(texts(&restored, "restored"), ["alpha", "beta"]);
    assert_eq!((executed(&restored, "alpha"), executed(&restored, "beta")), (ran.clone(), ran.clone()));
    assert!(!lint(&restored, "alpha").contains("native_lint") && !lint(&restored, "beta").contains("native_lint"));
    let on_linux = |package: &str| -> Vec<&str> {
        let cells = list(&restored, "cells").into_iter();
        cells.filter(|cell| (cell.str_of("package"), cell.str_of("environment")) == (Some(package), Some(LINUX))).filter_map(|cell| cell.str_of("gate")).collect()
    };
    assert_eq!(on_linux("beta"), ["lint"], "the pull request ran the rest of it on Linux");
    assert!(on_linux("alpha").contains(&"L1"));
    // Without that pull request's passing run, Linux lints both.
    let unproven = plan(&ci_planner::SelectRequest { proven_event: None, ..push(None) });
    assert_eq!((executed(&unproven, "alpha"), executed(&unproven, "beta")), (ran.clone(), ran));
    assert!(!lint(&unproven, "alpha").contains("native_lint") && !lint(&unproven, "beta").contains("native_lint"));
}

/// Under the bucket authority the push reads no receipt: each environment's
/// own comparison plans the lint of both, and admits no other system's.
#[test]
fn a_push_from_an_anchor_lints_both_on_linux() {
    let change = Committed::new(&portable_alpha_and_linux_only_beta());
    let plan = change.select(&from_anchor(&change));
    for package in ["alpha", "beta"] {
        let lint = lint(&plan, package);
        assert_eq!((lint.str_of("execution"), lint.contains("native_lint")), (Some("execute"), false), "{package}");
    }
    assert!(!plan.contains("lint_suppliers") && !plan.contains("restored"));
}
