//! L1: what a hosted event starts of the lists already stored
//! ([`ci_planner::start`]). A list here is what [`ci_planner::select`] resolves
//! for a pull request over every environment, as the pushing machine stores it.

use std::collections::BTreeMap;

use ci_planner::Outcome;
use ci_planner::doc::{Json, Object, ObjectExt, canonical, key_text, strings};
use ci_planner::error::Result;
use ci_planner::request::SelectRequest;
use ci_planner::start::{start_list, start_open_work};
use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::open_work::{LandedList, OpenEntry, OpenWork};
use evidence_client::{CellKey, qualification::Plan};

use crate::context::{BASE, HEAD, TABLE, today};
use crate::selection::scope::{cell, cell_keys, list, record, texts};
use crate::test_code::{Change, LINUX, MACOS, edited, plan_of, selected};

const WINDOWS: &str = "windows-latest";
const WSL: &str = "wsl2-ubuntu";
const PUSH: [&str; 3] = [LINUX, WINDOWS, WSL];

fn stored(change: &Change) -> Object {
    plan_of(&change.select(&SelectRequest { all_environments: true, plan_generation: Some(15), ..change.request() }))
}

fn bytes(plan: &Object) -> Vec<u8> {
    canonical(&Json::Object(plan.clone())).into_bytes()
}

/// The fixture workspace with one edit, under the shipped schedule: macOS runs
/// for pull requests alone.
fn edit(path: &str, from: &str, to: &str) -> Change {
    let (before, macos) = TABLE.split_once("\"name\": \"macos-latest\"").expect("a macOS row");
    let macos = macos.replacen(r#"["pull_request", "push", "workflow_dispatch"]"#, r#"["pull_request"]"#, 1);
    let table = format!("{before}\"name\": \"macos-latest\"{macos}");
    let text = edited(path, from, to);
    Change::over(&[(".github/ci/environments.json", &table)], &[(path, Some(&text))])
}

fn three() -> Change {
    edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)")
}

fn two() -> Change {
    edit("alpha/lib/tests/l1/cases.rs", "alpha::double(2)", "alpha::double(1 + 1)")
}

fn shipped() -> Change {
    edit("alpha/lib/src/lib.rs", "n * 2", "n + n")
}

/// `(pull request, list, the environments whose every cell is open)`.
type Landing<'a> = (Option<u64>, &'a Object, &'a [&'a str]);

fn open_work(landings: &[Landing<'_>]) -> OpenWork {
    let lists = landings
        .iter()
        .map(|(pull_request, plan, _)| LandedList {
            commit: ObjectId(HEAD.to_owned()),
            pull_request: *pull_request,
            list_head: ObjectId(HEAD.to_owned()),
            plan_sha256: "5e".repeat(32),
            plan: Json::Object((*plan).clone()),
        })
        .collect();
    let mut open: Vec<OpenEntry> = landings
        .iter()
        .enumerate()
        .flat_map(|(index, (_, plan, environments))| {
            list(plan, "cells")
                .into_iter()
                .filter(|cell| environments.contains(&cell.str_of("environment").unwrap()) && cell.str_of("execution") != Some("omit"))
                .map(move |cell| {
                    let part = |name: &str| cell.str_of(name).unwrap().to_owned();
                    let cell = CellKey { package: part("package"), environment: part("environment"), gate: part("gate") };
                    OpenEntry { cell, list: index }
                })
        })
        .collect();
    open.sort();
    OpenWork {
        head: ObjectId(HEAD.to_owned()),
        complete: PUSH.iter().map(|environment| ((*environment).to_owned(), ObjectId(BASE.to_owned()))).collect(),
        lists,
        open,
    }
}

fn started(checkout: &Change, open: &OpenWork) -> Result<Outcome> {
    let text = open.to_canonical().expect("a valid document");
    start_open_work("open.json", text.as_bytes(), None, &checkout.head, checkout, today(), true)
}

#[track_caller]
fn refused(result: Result<Outcome>, detail: &str) {
    let error = result.expect_err("refused").to_string();
    assert!(error.contains(detail), "{error}");
}

/// A cell's `selection_reason` may name an environment another event runs.
fn without_reasons(plan: &Object) -> Object {
    let mut plan = plan.clone();
    let cells = list(&plan, "cells")
        .into_iter()
        .map(|cell| {
            let mut cell = cell.clone();
            cell.remove("selection_reason");
            Json::Object(cell)
        })
        .collect();
    plan.insert("cells", Json::Array(cells));
    plan
}

/// A pull request starts of its stored list what planning it on the runner
/// used to select.
#[test]
fn a_pull_request_starts_the_plan_its_own_selection_would_resolve() {
    for (label, change) in [("narrowed", three()), ("shipped", shipped())] {
        let started = start_list(&bytes(&stored(&change)), "pull_request", false, today(), true).expect("started");
        let selected = change.select(&SelectRequest { plan_generation: Some(15), ..change.request() });
        let (started_plan, selected) = (without_reasons(&plan_of(&started)), without_reasons(&plan_of(&selected)));
        for (key, value) in selected.iter() {
            let kept = started_plan.get(&key_text(key)).map(canonical);
            assert_eq!(kept.as_deref(), Some(canonical(value).as_str()), "{label}: {key:?}");
        }
        assert_eq!(canonical(&Json::Object(started_plan)), canonical(&Json::Object(selected)), "{label}");
        let environments: Vec<String> = cell_keys(&plan_of(&started)).into_iter().map(|(_, environment, _)| environment).collect();
        assert!(environments.iter().all(|name| name == LINUX || name == MACOS), "{label}: {environments:?}");
    }
}

/// The `ci:all-os` label.
#[test]
fn a_pull_request_may_start_every_environment_of_its_list() {
    for change in [three(), shipped()] {
        let list = stored(&change);
        let started = start_list(&bytes(&list), "pull_request", true, today(), true).expect("started");
        assert_eq!(canonical(&started.plan), canonical(&Json::Object(list)));
    }
}

#[test]
fn a_list_of_another_event_or_scope_is_refused() {
    let change = three();
    let whole = stored(&change);
    refused(start_list(&bytes(&whole), "push", false, today(), true), "was computed for \"pull_request\", not push");
    let partial = plan_of(&change.select(&SelectRequest { plan_generation: Some(15), ..change.request() }));
    refused(start_list(&bytes(&partial), "pull_request", false, today(), true), "does not cover every environment");
    let mut broken = whole.clone();
    broken.remove("cells");
    refused(start_list(&bytes(&broken), "pull_request", false, today(), true), "the stored list is invalid");
    refused(start_list(b"{", "pull_request", false, today(), true), "the stored list is invalid");
}

/// The merge runs the list's open Windows and WSL2 entries, each with its one
/// test, and neither what Linux proved nor a macOS cell.
#[test]
fn a_merge_starts_only_the_open_entries_of_its_list() {
    let change = three();
    let plan = stored(&change);
    let started = plan_of(&started(&change, &open_work(&[(Some(170), &plan, &[WINDOWS, WSL])])).expect("started"));
    let expected: Vec<_> = {
        let mut keys: Vec<_> =
            cell_keys(&plan).into_iter().filter(|(_, environment, _)| environment == WINDOWS || environment == WSL).collect();
        keys.sort();
        keys
    };
    let mut found = cell_keys(&started);
    found.sort();
    assert_eq!(found, expected);
    for environment in [WINDOWS, WSL] {
        assert_eq!(selected(&started, "alpha", environment, "L1"), ["exact alpha::l1 cases::three"]);
    }
    assert_eq!((started.str_of("event"), started.str_of("base")), (Some("push"), Some(ci_planner::NULL_OID)));
    let consumed: Vec<&str> = list(&started, "cells").iter().filter_map(|cell| cell.str_of("build")).collect();
    assert!(!list(&started, "builds").is_empty());
    for build in list(&started, "builds") {
        assert!(consumed.contains(&build.str_of("key").unwrap()), "a build nothing started consumes");
    }
    let anchors = list(&started, "coverage_anchors");
    assert_eq!(anchors.iter().map(|row| row.str_of("reason").unwrap()).collect::<Vec<_>>(), ["open-work"; 3]);
    Plan::from_value(&Json::Object(started), "started").expect("the evidence client reads the plan");
}

#[test]
fn nothing_open_starts_nothing() {
    let change = three();
    let started = plan_of(&started(&change, &open_work(&[])).expect("started"));
    for key in ["cells", "packages", "builds", "areas"] {
        assert!(list(&started, key).is_empty(), "{key}");
    }
}

/// Two merges that each owe other tests of one suite run the suite once, whole.
#[test]
fn lists_that_narrow_a_cell_differently_start_it_whole() {
    let change = two();
    let (first, second) = (stored(&three()), stored(&two()));
    let both = plan_of(&started(&change, &open_work(&[(Some(1), &first, &[WINDOWS]), (Some(2), &second, &[WINDOWS])])).unwrap());
    assert_eq!(selected(&both, "alpha", WINDOWS, "L1"), ["whole"]);
    assert_eq!(cell_keys(&both).iter().filter(|(package, _, gate)| package == "alpha" && gate == "L1").count(), 1);
    assert!(!record(&both, "alpha").unwrap().contains("selected_test_reads"));
    let same = plan_of(&started(&change, &open_work(&[(Some(1), &second, &[WINDOWS]), (Some(2), &second, &[WINDOWS])])).unwrap());
    assert_eq!(selected(&same, "alpha", WINDOWS, "L1"), ["exact alpha::l1 cases::two"]);
}

#[test]
fn a_check_keeps_the_dependents_of_every_list_that_are_still_members() {
    let change = shipped();
    let plan = stored(&change);
    let open = open_work(&[(Some(1), &plan, &[WINDOWS])]);
    let kept = plan_of(&started(&change, &open).unwrap());
    assert_eq!(texts(cell(&kept, "alpha", WINDOWS, "check").expect("a check"), "dependents"), ["beta"]);

    let mut older = plan.clone();
    let cells = list(&plan, "cells")
        .into_iter()
        .map(|cell| {
            let mut cell = cell.clone();
            if cell.contains("dependents") {
                cell.insert("dependents", strings(["beta", "departed"]));
            }
            Json::Object(cell)
        })
        .collect();
    older.insert("cells", Json::Array(cells));
    let joined = plan_of(&started(&change, &open_work(&[(Some(1), &older, &[WINDOWS]), (Some(2), &plan, &[WINDOWS])])).unwrap());
    assert_eq!(texts(cell(&joined, "alpha", WINDOWS, "check").unwrap(), "dependents"), ["beta"]);
    let seam = record(&joined, "alpha").unwrap().object_of("dependent_seam").expect("a seam");
    assert_eq!(texts(seam, "dependents"), ["beta"]);
    assert!(seam.str_of("check_args").unwrap().starts_with("-p beta"), "{seam:?}");
}

/// One merge changed the library, the next its consumer: the library's check
/// still compiles the consumer, which also runs on its own.
#[test]
fn a_dependent_another_list_changed_is_compiled_and_tested() {
    let library = stored(&shipped());
    let change = edit("beta/lib/src/lib.rs", "double(2)", "double(1 + 1)");
    let consumer = stored(&change);
    let both = plan_of(&started(&change, &open_work(&[(Some(1), &library, &[WINDOWS]), (Some(2), &consumer, &[WINDOWS])])).expect("started"));
    assert_eq!(texts(cell(&both, "alpha", WINDOWS, "check").expect("a check"), "dependents"), ["beta"]);
    assert!(cell(&both, "beta", WINDOWS, "L1").is_some());
    assert!(texts(&both, "reverse_dependencies").is_empty());
}

/// A pull request's specialized jobs ran before it merged; a direct push's did
/// not.
#[test]
fn only_a_direct_pushs_flags_start_specialized_jobs() {
    let change = three();
    let mut plan = stored(&change);
    let mut flags = plan.object_of("flags").expect("flags").clone();
    flags.insert("area_drift", true);
    plan.insert("flags", flags);
    let drift = |pull_request| {
        let started = plan_of(&started(&change, &open_work(&[(pull_request, &plan, &[WINDOWS])])).unwrap());
        started.object_of("flags").and_then(|flags| flags.bool_of("area_drift"))
    };
    assert_eq!((drift(Some(9)), drift(None)), (Some(false), Some(true)));
}

#[test]
fn an_open_work_document_that_does_not_fit_the_checkout_is_refused() {
    let change = three();
    let plan = stored(&change);
    let good = open_work(&[(Some(1), &plan, &[WINDOWS])]);
    let mut fewer = open_work(&[]);
    fewer.complete.remove(WSL);
    refused(started(&change, &fewer), "open.json covers ubuntu-latest, windows-latest, but a push runs");
    let mut stranger = good.clone();
    stranger.open[0].cell.package = "nobody".to_owned();
    refused(started(&change, &stranger), "nobody/windows-latest/");
    let mut old = good.clone();
    let Json::Object(list) = &mut old.lists[0].plan else { unreachable!() };
    list.insert("schema_version", Json::uint(13));
    refused(started(&change, &old), "is version 13, which this planner does not start");
    let run = |bytes: &[u8]| start_open_work("open.json", bytes, None, &change.head, &change, today(), true);
    refused(run(b"[]"), "open.json");
    refused(run(b"{\"kind\":\"open_work\",\"schema_version\":2}"), "incompatible open_work version 2");
    let cut = good.to_canonical().unwrap();
    refused(run(&cut.as_bytes()[..cut.len() - 1]), "open.json");
    let missing: BTreeMap<&str, &str> = BTreeMap::from([("kind", "open_work")]);
    refused(run(serde_json::to_string(&missing).unwrap().as_bytes()), "open.json");
}
