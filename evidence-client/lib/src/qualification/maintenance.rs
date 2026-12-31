//! Maintenance-bearing cells: the one gate identity their producers record
//! and their readers verify, and the plan-bound case results a run stages.
//!
//! A cell is maintenance-bearing when a companion record carries a
//! `maintenance` attachment ([`PlannedCell::maintenance_bearing`]). Its
//! `gate_input_identity` is [`maintenance_gate_identity`], never the
//! ordinary closure identity, so producer recording, qualification, and
//! lookups agree on one value per `{cell, head}`. The case results live in
//! the cell's stage at [`results_path`]; the receipt `report` names that
//! file ([`is_maintenance_report`]), which is how a reader tells a
//! maintenance result from ordinary Cargo evidence.
//!
//! See `evidence-client/docs/qualification.md`.

use std::collections::{BTreeSet};

use crate::canonical::{Json, Number, Object, canonical, identity, load_strict};
use crate::contracts::MEMBER_LIMIT;
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, Unproved, gate_input_identity, path_identity};

use crate::keys::CellKey;

use super::plan::{MaintenanceAttachment, Plan, PlannedCell, PlannedCompanion};

/// The domain tag of [`maintenance_gate_identity`]'s document, so no other
/// identity computation can produce the same digest.
pub const MAINTENANCE_IDENTITY_DOMAIN: &str = "maintenance-gate-input/v1";
/// The reserved name of a cell's staged case results.
pub const RESULTS_FILE: &str = "companions.json";
/// The reserved name of a cell's staged case listing.
pub const LISTING_FILE: &str = "companions-expected.json";

/// `companions/<gate>/<package>`: the cell's companion directory, relative
/// to its stage.
pub fn stage_directory(package: &str, gate: &str) -> String {
    format!("companions/{gate}/{package}")
}

/// The fields an L1 maintenance result entry may hold.
pub const L1_RESULT_FIELDS: &[&str] = &["outcome", "duration_s", "cell", "identity", "counts", "cases"];
/// The fields a lint (syntax) maintenance result entry may hold.
pub const LINT_RESULT_FIELDS: &[&str] = &["outcome", "duration_s", "cell", "identity", "reason"];
const CASE_FIELDS: &[&str] = &["outcome", "duration_s"];

/// The staged results' path relative to the stage, as a receipt's `report`
/// and an observation's report reference spell it.
pub fn results_path(package: &str, gate: &str) -> String {
    format!("{}/{RESULTS_FILE}", stage_directory(package, gate))
}

/// The staged case listing's path relative to the stage.
pub fn listing_path(package: &str, gate: &str) -> String {
    format!("{}/{LISTING_FILE}", stage_directory(package, gate))
}

/// Whether a receipt or observation `report` names a staged maintenance
/// result. Ordinary writers name nextest reports, never this file.
pub fn is_maintenance_report(report: &str) -> bool {
    report.rsplit('/').next() == Some(RESULTS_FILE)
}

/// The identity a maintenance-bearing cell records and is verified
/// against; `None` for a cell with no maintenance attachment.
///
/// SHA-256 of the canonical JSON object
///
/// ```text
/// {"domain": "maintenance-gate-input/v1", "environment", "gate",
///  "mode": "companions-only" | "mixed",
///  "test_filter"?,                    // a narrowed mixed cell only
///  "filter_kind"?,                    // beside a test-code filter only
///  "attachments": [{"name", "identity", "inputs"}],   // sorted
///  "ordinary"?}                       // a mixed cell only
/// ```
///
/// `identity` is the attachment record's identity as the plan carries it
/// ([`super::PlannedCompanion::identity`]), so its recipe, cases, input
/// list, and environment are bound; `inputs` is the committed content
/// identity of exactly its declared input paths at `head`. A mixed cell's
/// `ordinary` is its Cargo gate-input identity, or `tree-<tree>` when the
/// plan declares no closure, so such a cell stays exact-tree only.
///
/// # Errors
///
/// Only when `git` cannot answer; a missing object is
/// [`InputIdentity::Unproved`].
pub async fn maintenance_gate_identity(
    git: &dyn GitObjects,
    plan: &Plan,
    planned: &PlannedCell,
    head: &ObjectId,
) -> Result<Option<InputIdentity>, EvidenceError> {
    if !planned.maintenance_bearing() {
        return Ok(None);
    }
    let mut attachments: Vec<(String, String, String)> = Vec::new();
    for companion in &planned.companions {
        let Some(attachment) = &companion.maintenance else { continue };
        match path_identity(git, head, &attachment.inputs).await? {
            InputIdentity::Proved(inputs) => attachments.push((companion.name.clone(), companion.identity.clone(), inputs)),
            InputIdentity::Unproved(why) => return Ok(Some(InputIdentity::Unproved(why))),
        }
    }
    attachments.sort();
    let cell = &planned.cell;
    let mut document = Object::new();
    document
        .insert("domain", MAINTENANCE_IDENTITY_DOMAIN)
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", Json::string(&cell.gate))
        .insert("mode", if planned.companions_only { "companions-only" } else { "mixed" });
    if let Some(filter) = &planned.test_filter {
        filter.write(&mut document);
    }
    let listed = attachments
        .iter()
        .map(|(name, record, inputs)| {
            let mut entry = Object::new();
            entry.insert("name", Json::string(name)).insert("identity", Json::string(record)).insert("inputs", Json::string(inputs));
            Json::Object(entry)
        })
        .collect();
    document.insert("attachments", Json::Array(listed));
    if !planned.companions_only {
        let ordinary = match plan.cell_inputs(&cell.package, &cell.gate) {
            Some(inputs) => match gate_input_identity(git, head, &inputs).await? {
                InputIdentity::Proved(identity) => identity,
                InputIdentity::Unproved(why) => return Ok(Some(InputIdentity::Unproved(why))),
            },
            None => match git.commit_tree(head).await? {
                Some(tree) => format!("tree-{}", tree.0),
                None => return Ok(Some(InputIdentity::Unproved(Unproved::MissingObject(head.clone())))),
            },
        };
        document.insert("ordinary", Json::string(&ordinary));
    }
    Ok(Some(InputIdentity::Proved(identity(&canonical(&Json::Object(document))))))
}

/// The identity a producer records for `planned` at `head`: the
/// [`maintenance_gate_identity`] of a maintenance-bearing cell, otherwise
/// the plan's closure identity, or `identity("{package}/{gate}")` when the
/// plan declares none.
///
/// # Errors
///
/// `InvalidInput` when the identity cannot be read at `head`.
pub async fn recorded_identity(
    git: &dyn GitObjects,
    plan: &Plan,
    planned: &PlannedCell,
    head: &ObjectId,
) -> Result<String, EvidenceError> {
    let cell = &planned.cell;
    let computed = match maintenance_gate_identity(git, plan, planned, head).await? {
        Some(computed) => computed,
        None => match plan.inputs_of(planned).or_else(|| plan.cell_inputs(&cell.package, &cell.gate)) {
            None => return Ok(identity(&format!("{}/{}", cell.package, cell.gate))),
            Some(inputs) => gate_input_identity(git, head, &inputs).await?,
        },
    };
    match computed {
        InputIdentity::Proved(identity) => Ok(identity),
        InputIdentity::Unproved(why) => Err(EvidenceError::InvalidInput(format!(
            "the gate inputs of {}/{}/{} cannot be read at {}: {why}",
            cell.package, cell.environment, cell.gate, head.0
        ))),
    }
}

/// The case results of one maintenance-bearing cell, validated against its
/// plan cell.
#[derive(Debug, Clone, PartialEq)]
pub struct CaseResults {
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    /// `<suite>::<case>` of every failing case, sorted.
    pub failing: Vec<String>,
    /// Every case's `duration_s`, summed by the caller.
    pub durations: Vec<Json>,
}

impl CaseResults {
    pub fn passed_all(&self) -> bool {
        self.failed == 0
    }
}

/// Reads `bytes`, the cell's staged `companions.json`, and checks every
/// maintenance attachment of `planned` against it: an object entry per
/// suite whose `cell` is `package/environment/gate` and whose `identity` is
/// the plan record's. On L1 its `cases` must be exactly the planned cases,
/// each `{outcome: "pass" | "fail", duration_s: number >= 0}`, and its
/// `counts` exactly `{total: n, passed, failed, skipped: 0, errored: 0}` for
/// those outcomes; a suite `outcome`, when present, is `success` only when
/// every case passed. On lint the entry carries a nonblank `reason` and no
/// `counts` or `cases`. An entry holds no field beyond
/// [`L1_RESULT_FIELDS`] (or [`LINT_RESULT_FIELDS`]) and a case none beyond
/// `outcome` and `duration_s`, as `scripts/ci/schema.py`'s
/// `maintenance_result_problems` also refuses. Entries of ordinary
/// companions are not judged here.
///
/// # Errors
///
/// `InvalidInput` naming `source` and the first malformed member: strict
/// JSON (duplicate keys, trailing content) and every rule above.
pub fn read_case_results(bytes: &[u8], planned: &PlannedCell, source: &str) -> Result<CaseResults, EvidenceError> {
    let fail = |pointer: &str, detail: &str| EvidenceError::InvalidInput(format!("{source}: {pointer} {detail}"));
    let document = load_strict(bytes, MEMBER_LIMIT).map_err(|problem| fail("", &format!("is not strict JSON ({problem})")))?;
    let Some(document) = document.as_object() else {
        return Err(fail("", "must be a JSON object keyed by suite"));
    };
    let cell = &planned.cell;
    let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    let mut results = CaseResults { total: 0, passed: 0, failed: 0, failing: Vec::new(), durations: Vec::new() };
    for companion in &planned.companions {
        let Some(attachment) = &companion.maintenance else { continue };
        let at = format!("/{}", companion.name);
        let Some(entry) = document.get(&companion.name) else {
            return Err(fail(&at, "is absent; the plan attaches this suite"));
        };
        let Some(entry) = entry.as_object() else {
            return Err(fail(&at, "must be an object"));
        };
        if entry.get("cell").and_then(Json::as_str) != Some(label.as_str()) {
            return Err(fail(&format!("{at}/cell"), &format!("must be {label:?}")));
        }
        if entry.get("identity").and_then(Json::as_str) != Some(companion.identity.as_str()) {
            return Err(fail(&format!("{at}/identity"), "is not the identity of the plan's record for this suite"));
        }
        let fields = if cell.gate == "lint" { LINT_RESULT_FIELDS } else { L1_RESULT_FIELDS };
        if let Some((name, _)) = entry.iter().find(|(name, _)| !fields.iter().any(|field| name.to_string_lossy() == *field)) {
            return Err(fail(&format!("{at}/{}", name.to_string_lossy()), "is not a field of a maintenance result"));
        }
        if cell.gate == "lint" {
            if entry.contains("counts") || entry.contains("cases") {
                return Err(fail(&at, "is a syntax check and carries counts or cases"));
            }
            if !entry.get("reason").and_then(Json::as_str).is_some_and(|reason| !reason.trim().is_empty()) {
                return Err(fail(&format!("{at}/reason"), "must be a nonblank string"));
            }
            continue;
        }
        let Some(cases) = entry.get("cases").and_then(Json::as_object) else {
            return Err(fail(&format!("{at}/cases"), "must be an object keyed by case"));
        };
        let recorded: BTreeSet<String> = cases.iter().map(|(name, _)| name.to_string_lossy()).collect();
        let planned_cases: BTreeSet<String> = attachment.cases.iter().cloned().collect();
        if let Some(missing) = planned_cases.difference(&recorded).next() {
            return Err(fail(&format!("{at}/cases/{missing}"), "is absent; the plan lists this case"));
        }
        if let Some(extra) = recorded.difference(&planned_cases).next() {
            return Err(fail(&format!("{at}/cases/{extra}"), "is not a case the plan lists"));
        }
        let (mut passed, mut failed) = (0u64, 0u64);
        for case in &attachment.cases {
            let case_at = format!("{at}/cases/{case}");
            let Some(result) = cases.get(case).and_then(Json::as_object) else {
                return Err(fail(&case_at, "must be an object"));
            };
            if let Some((name, _)) = result.iter().find(|(name, _)| !CASE_FIELDS.iter().any(|field| name.to_string_lossy() == *field)) {
                return Err(fail(&format!("{case_at}/{}", name.to_string_lossy()), "is not a field of a case result"));
            }
            match result.get("outcome").and_then(Json::as_str) {
                Some("pass") => passed += 1,
                Some("fail") => {
                    failed += 1;
                    results.failing.push(format!("{}::{case}", companion.name));
                }
                _ => return Err(fail(&format!("{case_at}/outcome"), "must be \"pass\" or \"fail\"")),
            }
            match result.get("duration_s") {
                Some(duration @ Json::Number(number)) if !number.lexeme().starts_with('-') => results.durations.push(duration.clone()),
                _ => return Err(fail(&format!("{case_at}/duration_s"), "must be a non-negative number")),
            }
        }
        let total = passed + failed;
        let expected = [("total", total), ("passed", passed), ("failed", failed), ("skipped", 0), ("errored", 0)];
        let Some(counts) = entry.get("counts").and_then(Json::as_object) else {
            return Err(fail(&format!("{at}/counts"), "must be an object"));
        };
        let names: BTreeSet<String> = counts.iter().map(|(name, _)| name.to_string_lossy()).collect();
        if names != expected.iter().map(|(name, _)| (*name).to_owned()).collect() {
            return Err(fail(&format!("{at}/counts"), "must hold exactly total, passed, failed, skipped, and errored"));
        }
        for (name, value) in expected {
            let wanted = Json::Number(Number::from(value));
            if counts.get(name).map(canonical) != Some(canonical(&wanted)) {
                return Err(fail(&format!("{at}/counts/{name}"), &format!("must be {value}, as the case outcomes say")));
            }
        }
        if let Some(outcome) = entry.get("outcome") {
            let consistent = match outcome.as_str() {
                Some("success") => failed == 0,
                Some(_) => failed > 0,
                None => false,
            };
            if !consistent {
                return Err(fail(&format!("{at}/outcome"), "contradicts the case outcomes"));
            }
        }
        results.total += total;
        results.passed += passed;
        results.failed += failed;
    }
    results.failing.sort();
    Ok(results)
}

/// One suite of a staged case listing, as `scripts/ci/schema.py`'s
/// `companions_expected` writes it. `cases` is `None` for an ordinary
/// companion and the attachment's cases (empty on lint) for a maintenance
/// suite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSuite {
    pub name: String,
    pub identity: String,
    pub recipe: String,
    pub cases: Option<Vec<String>>,
}

/// A cell's staged `companions-expected.json`, read by [`read_case_listing`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseListing {
    cell: CellKey,
    pub suites: Vec<ListedSuite>,
}

/// Reads `bytes`, a staged case listing of `cell`: strict JSON holding
/// exactly `cell` (`package/environment/gate`) and `suites`, each suite
/// exactly `identity` (64 lowercase hex), a nonblank `recipe`, and, for a
/// maintenance suite, `cases`, an array of distinct case names, as
/// `scripts/ci/schema.py`'s `maintenance_listing_problems` reads it. At
/// least one suite must be a maintenance suite.
///
/// # Errors
///
/// `InvalidInput` naming `source` and the first malformed member.
pub fn read_case_listing(bytes: &[u8], cell: &CellKey, source: &str) -> Result<CaseListing, EvidenceError> {
    let fail = |pointer: &str, detail: &str| EvidenceError::InvalidInput(format!("{source}: {pointer} {detail}"));
    let document = load_strict(bytes, MEMBER_LIMIT).map_err(|problem| fail("", &format!("is not strict JSON ({problem})")))?;
    let only = |object: &Object, fields: &[&str]| {
        object.len() == fields.len() && fields.iter().all(|field| object.contains(field))
    };
    let Some(document) = document.as_object().filter(|document| only(document, &["cell", "suites"])) else {
        return Err(fail("", "must be an object with exactly cell and suites"));
    };
    let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    if document.get("cell").and_then(Json::as_str) != Some(label.as_str()) {
        return Err(fail("/cell", &format!("must be {label:?}")));
    }
    let Some(entries) = document.get("suites").and_then(Json::as_object) else {
        return Err(fail("/suites", "must be an object keyed by suite"));
    };
    let mut suites = Vec::new();
    for (name, entry) in entries.iter() {
        let name = name.to_string_lossy();
        let at = format!("/suites/{name}");
        let entry = entry.as_object().filter(|entry| only(entry, &["identity", "recipe"]) || only(entry, &["identity", "recipe", "cases"]));
        let Some(entry) = entry else {
            return Err(fail(&at, "must be an object with exactly identity, recipe, and (for a maintenance suite) cases"));
        };
        let identity = entry.get("identity").and_then(Json::as_str)
            .filter(|identity| identity.len() == 64 && identity.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
        let Some(identity) = identity else {
            return Err(fail(&format!("{at}/identity"), "must be a lowercase SHA-256 digest"));
        };
        let Some(recipe) = entry.get("recipe").and_then(Json::as_str).filter(|recipe| !recipe.trim().is_empty()) else {
            return Err(fail(&format!("{at}/recipe"), "must be a nonblank string"));
        };
        let cases = match entry.get("cases") {
            None => None,
            Some(cases) => {
                let names: Option<Vec<String>> = cases.as_array().and_then(|cases| cases.iter().map(|case| case.as_str().map(str::to_owned)).collect());
                let Some(names) = names.filter(|names| names.iter().collect::<BTreeSet<_>>().len() == names.len()) else {
                    return Err(fail(&format!("{at}/cases"), "must be an array of distinct case names"));
                };
                Some(names)
            }
        };
        suites.push(ListedSuite { name, identity: identity.to_owned(), recipe: recipe.to_owned(), cases });
    }
    if !suites.iter().any(|suite| suite.cases.is_some()) {
        return Err(fail("/suites", "lists no maintenance suite"));
    }
    Ok(CaseListing { cell: cell.clone(), suites })
}

impl CaseListing {
    /// Reads `bytes`, the cell's staged case results, against this listing
    /// with [`read_case_results`]: the listing's maintenance suites stand in
    /// for the plan's attachments, so the results name exactly its suites,
    /// identities, and cases, and no other suite.
    ///
    /// # Errors
    ///
    /// As [`read_case_results`], and `InvalidInput` for a result entry of a
    /// suite the listing does not attach.
    pub fn read_results(&self, bytes: &[u8], source: &str) -> Result<CaseResults, EvidenceError> {
        let companions: Vec<PlannedCompanion> = self.suites.iter().filter(|suite| suite.cases.is_some()).map(|suite| PlannedCompanion {
            name: suite.name.clone(),
            identity: suite.identity.clone(),
            maintenance: suite.cases.clone().map(|cases| MaintenanceAttachment { cases, inputs: Vec::new() }),
        }).collect();
        let planned = PlannedCell {
            cell: self.cell.clone(),
            test_filter: None,
            backends: Vec::new(),
            build: None,
            reusable: true,
            target_kinds: Vec::new(),
            dependents: Vec::new(),
            companions,
            companions_only: false,
            executes: true,
            requirement_features: None,
            input_tests_run_once: false,
            reporting_only: false,
        };
        let results = read_case_results(bytes, &planned, source)?;
        let document = load_strict(bytes, MEMBER_LIMIT).expect("read_case_results read it");
        let attached = |name: &str| planned.companions.iter().any(|companion| companion.name == name);
        if let Some((name, _)) = document.as_object().expect("an object").iter().find(|(name, _)| !attached(&name.to_string_lossy())) {
            return Err(EvidenceError::InvalidInput(format!(
                "{source}: /{} is not a maintenance suite the case listing attaches",
                name.to_string_lossy()
            )));
        }
        Ok(results)
    }
}
