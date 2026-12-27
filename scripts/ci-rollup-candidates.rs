//! `summarize`'s comparison of a candidate selection with what the run
//! observed: would the tests a search proposes for a shipped change have
//! caught each failure of the full run?
//!
//! The document is `ci-planner select --candidate-out`'s, and the user contract
//! is "Candidate selections" in `ci-planner/docs/operations.md`. Nothing here
//! fails the command or states a merge decision: every problem with an input is
//! reported in the section itself.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{
    cell_text, code_span, listed_selectors, markdown_cell, present, strict_json, Args, Cell, CellState, PlanCell, PlanSelector, ResolvedPlan, Rollup,
    SelectorMatch, ADVISORY_ENVIRONMENTS,
};

const CANDIDATE_KIND: &str = "candidate-selection";
const CANDIDATE_SCHEMA_VERSION: u64 = 1;
const CANDIDATE_LIMIT: usize = 16 * 1024 * 1024;
/// Where a reader finds the whole document: what `ci.yml` uploads it as.
pub(super) const CANDIDATE_ARTIFACT: &str = "ci-candidate-selection";
pub(super) const CANDIDATE_FILE: &str = "candidate-selection.json";
pub(super) const CANDIDATE_RETENTION_DAYS: u32 = 3;

const LEDGER_SCHEMA_VERSION: u32 = 1;
const LEDGER_LIMIT: usize = 1024 * 1024;
pub(super) const DEFAULT_LEDGER: &str = ".github/ci/candidate-misses.toml";

const TEST_GATES: [&str; 3] = ["L1", "L2", "browser"];

/// Proposals, and failed tests with cells without a result, listed before the
/// rest are counted.
const LISTED: usize = 40;

// ---------------------------------------------------------------------------
// The document
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CandidateDocument {
    #[serde(rename = "kind")]
    _kind: String,
    #[serde(rename = "schema_version")]
    _schema_version: u64,
    plan_sha256: String,
    head: String,
    search_depth: u64,
    packages: Vec<CandidatePackage>,
}

/// Either `unavailable`, or the other three.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CandidatePackage {
    package: String,
    #[serde(default, deserialize_with = "present")]
    unavailable: Option<String>,
    #[serde(default, deserialize_with = "present")]
    binaries: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    search_limits: Option<Vec<String>>,
    #[serde(default, deserialize_with = "present")]
    tiers: Option<Vec<CandidateTier>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CandidateTier {
    gate: String,
    environments: Vec<String>,
    candidates: Vec<PlanSelector>,
    whole_tier: bool,
    selection: Vec<PlanSelector>,
    reasons: Vec<String>,
}

/// Reads the document against the plan it must describe. `plan_sha256` is the
/// plan file's own digest, taken by the caller because this tool links no hash.
///
/// ## Errors
///
/// The first located problem.
pub(super) fn read_document(bytes: &[u8], plan: &ResolvedPlan, plan_sha256: &str) -> Result<CandidateDocument, String> {
    if bytes.len() > CANDIDATE_LIMIT {
        return Err(format!("is larger than {CANDIDATE_LIMIT} bytes"));
    }
    let value = strict_json::load(bytes).map_err(|problem| problem.problem)?;
    if value.get("kind").and_then(serde_json::Value::as_str) != Some(CANDIDATE_KIND) {
        return Err(format!("/kind: must be {CANDIDATE_KIND:?}"));
    }
    if value.get("schema_version").and_then(serde_json::Value::as_u64) != Some(CANDIDATE_SCHEMA_VERSION) {
        return Err(format!("/schema_version: must be {CANDIDATE_SCHEMA_VERSION}, the version this tool reads"));
    }
    let document: CandidateDocument = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if document.plan_sha256 != plan_sha256 {
        return Err("/plan_sha256: names another plan than this run's".to_owned());
    }
    if document.head != plan.head {
        return Err("/head: names another revision than the plan's".to_owned());
    }
    let mut packages = BTreeSet::new();
    for (index, entry) in document.packages.iter().enumerate() {
        let at = format!("/packages/{index}");
        if !plan.source_packages.contains(&entry.package) {
            return Err(format!("{at}/package: is not a package whose shipped code this plan changed"));
        }
        if !packages.insert(&entry.package) {
            return Err(format!("{at}/package: repeats an earlier entry"));
        }
        let described = [entry.binaries.is_some(), entry.search_limits.is_some(), entry.tiers.is_some()];
        if described.contains(&entry.unavailable.is_some()) {
            return Err(format!("{at}: must hold either unavailable, or binaries, search_limits, and tiers"));
        }
        let mut cells = BTreeSet::new();
        for (row, tier) in entry.tiers.iter().flatten().enumerate() {
            let at = format!("{at}/tiers/{row}");
            if !TEST_GATES.contains(&tier.gate.as_str()) {
                return Err(format!("{at}/gate: must be one of {}", TEST_GATES.join(", ")));
            }
            for (place, environment) in tier.environments.iter().enumerate() {
                if plan_cell(plan, &entry.package, environment, &tier.gate).is_none() {
                    return Err(format!("{at}/environments/{place}: names a cell the plan does not have"));
                }
                if !cells.insert((&tier.gate, environment)) {
                    return Err(format!("{at}/environments/{place}: repeats an earlier cell"));
                }
            }
            if tier.whole_tier && !tier.selection.is_empty() {
                return Err(format!("{at}/selection: must be empty when whole_tier is true"));
            }
            for (member, selectors) in [("candidates", &tier.candidates), ("selection", &tier.selection)] {
                let bad = |one: &PlanSelector| (one.matcher == SelectorMatch::Binary) == one.test.is_some();
                if let Some(place) = selectors.iter().position(bad) {
                    return Err(format!("{at}/{member}/{place}: names a test exactly when it does not match a whole binary"));
                }
            }
        }
    }
    Ok(document)
}

fn plan_cell<'a>(plan: &'a ResolvedPlan, package: &str, environment: &str, gate: &str) -> Option<&'a PlanCell> {
    plan.cells.iter().find(|cell| cell.package == package && cell.environment == environment && cell.gate == gate)
}

fn selects(selector: &PlanSelector, binary: &str, test: &str) -> bool {
    let named = selector.test.as_deref().unwrap_or_default();
    selector.binary_id == binary
        && match selector.matcher {
            SelectorMatch::Binary => true,
            SelectorMatch::Exact => test == named,
            SelectorMatch::Family => {
                test == named || test.strip_prefix(named).is_some_and(|case| case.starts_with("::"))
            }
        }
}

// ---------------------------------------------------------------------------
// The ledger of reviewed misses
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MissLedger {
    #[serde(rename = "schema_version")]
    _schema_version: u32,
    /// A ledger nobody has added to has no `[[miss]]` at all.
    #[serde(default)]
    miss: Vec<ReviewedMiss>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewedMiss {
    run: String,
    package: String,
    environment: String,
    gate: String,
    binary: String,
    pub(super) test: String,
    cause: String,
    /// Whether the review found that the change caused the failure.
    pub(super) attributed: bool,
}

#[derive(Deserialize)]
struct LedgerVersion {
    schema_version: u32,
}

/// ## Errors
///
/// The located problem, with the file's own spelling of its path.
fn read_ledger(path: &Path) -> Result<Vec<ReviewedMiss>, String> {
    let at = path.display();
    let bytes = fs::read(path).map_err(|error| format!("{at}: {error}"))?;
    parse_ledger(&bytes).map_err(|problem| format!("{at}: {problem}"))
}

pub(super) fn parse_ledger(bytes: &[u8]) -> Result<Vec<ReviewedMiss>, String> {
    if bytes.len() > LEDGER_LIMIT {
        return Err(format!("is larger than {LEDGER_LIMIT} bytes"));
    }
    let text = std::str::from_utf8(bytes).map_err(|error| format!("is not UTF-8: {error}"))?;
    let version: LedgerVersion = toml::from_str(text).map_err(|error| error.to_string())?;
    if version.schema_version != LEDGER_SCHEMA_VERSION {
        return Err(format!("schema_version: is {}; this tool reads {LEDGER_SCHEMA_VERSION}", version.schema_version));
    }
    let ledger: MissLedger = toml::from_str(text).map_err(|error| error.to_string())?;
    let mut seen = BTreeSet::new();
    for (index, entry) in ledger.miss.iter().enumerate() {
        let fields = [
            ("run", &entry.run),
            ("package", &entry.package),
            ("binary", &entry.binary),
            ("test", &entry.test),
            ("cause", &entry.cause),
        ];
        if let Some((field, _)) = fields.iter().find(|(_, text)| text.trim().is_empty()) {
            return Err(format!("miss[{index}].{field}: must not be empty"));
        }
        for (field, value, known) in
            [("environment", &entry.environment, &ADVISORY_ENVIRONMENTS[..]), ("gate", &entry.gate, &TEST_GATES[..])]
        {
            if !known.contains(&value.as_str()) {
                return Err(format!("miss[{index}].{field}: must be one of {}", known.join(", ")));
            }
        }
        if !seen.insert((&entry.run, &entry.package, &entry.environment, &entry.gate, &entry.binary, &entry.test)) {
            return Err(format!("miss[{index}]: repeats an earlier entry for the same test"));
        }
    }
    Ok(ledger.miss)
}

// ---------------------------------------------------------------------------
// The comparison
// ---------------------------------------------------------------------------

/// In the order the report counts and lists them.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Placement {
    ConfirmedMiss,
    PossibleMiss,
    CaughtByWidening,
    InsideCandidates,
    NotComparable,
}

impl Placement {
    const ALL: [Self; 5] =
        [Self::ConfirmedMiss, Self::PossibleMiss, Self::CaughtByWidening, Self::InsideCandidates, Self::NotComparable];

    fn label(self) -> &'static str {
        match self {
            Self::ConfirmedMiss => "confirmed miss",
            Self::PossibleMiss => "possible miss",
            Self::CaughtByWidening => "caught by widening",
            Self::InsideCandidates => "inside candidates",
            Self::NotComparable => "not comparable",
        }
    }

    fn meaning(self) -> &'static str {
        match self {
            Self::ConfirmedMiss => "a possible miss that a review attributed to the change",
            Self::PossibleMiss => "the proposed run would not have run it; nobody has said yet whether the change caused it",
            Self::CaughtByWidening => "the search did not name it, and the proposed run includes it anyway",
            Self::InsideCandidates => "the search named it",
            Self::NotComparable => "there is no result, or no proposal, to compare",
        }
    }
}

/// One failed test, or one cell with nothing to compare.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct Compared {
    placement: Placement,
    cell: String,
    /// The failed test's identity; `None` for a cell as a whole.
    test: Option<String>,
    note: String,
}

/// What `summarize` reports about candidate selections.
pub(super) struct CandidateReport(pub(super) Result<Comparison, String>);

pub(super) struct Comparison {
    head: String,
    plan_sha256: String,
    search_depth: u64,
    /// Whether the plan names a package whose shipped code changed.
    shipped: bool,
    /// What the document proposes, by package: read from it alone, so it is
    /// the same whatever the run did.
    proposals: Vec<(String, CandidateTier)>,
    ledger_problem: Option<String>,
    /// Package names by why the search has no answer for them.
    unavailable: BTreeMap<String, Vec<String>>,
    limited: Vec<(String, Vec<String>)>,
    /// Cells whose tests all left results.
    cells: usize,
    results: Vec<Compared>,
}

/// The section `summarize` renders, or `None` when no document was asked
/// about.
pub(super) fn candidate_report(args: &Args, plan: Option<&ResolvedPlan>, slices: &[Rollup]) -> Option<CandidateReport> {
    let path = args.one("candidate-selection")?;
    let compared = compared(args, Path::new(path), plan, slices);
    if let Err(why) = &compared {
        eprintln!("ci-rollup: candidate selections are not compared: {why}");
    }
    Some(CandidateReport(compared))
}

fn compared(args: &Args, path: &Path, plan: Option<&ResolvedPlan>, slices: &[Rollup]) -> Result<Comparison, String> {
    let plan = plan.ok_or("no resolved plan reached the report")?;
    let plan_sha256 = args.one("plan-sha256").ok_or("the plan's digest was not given (--plan-sha256)")?;
    let bytes = fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => "the scope job published no candidate selection".to_owned(),
        _ => format!("the candidate selection could not be read: {error}"),
    })?;
    let document = read_document(&bytes, plan, plan_sha256)
        .map_err(|problem| format!("the candidate selection is invalid: {problem}"))?;
    let ledger = read_ledger(Path::new(args.one("candidate-misses").unwrap_or(DEFAULT_LEDGER)));
    Ok(compare(plan, &document, slices, ledger))
}

pub(super) fn compare(
    plan: &ResolvedPlan,
    document: &CandidateDocument,
    slices: &[Rollup],
    ledger: Result<Vec<ReviewedMiss>, String>,
) -> Comparison {
    let (ledger, ledger_problem) = match ledger {
        Ok(ledger) => (ledger, None),
        Err(problem) => (Vec::new(), Some(problem)),
    };
    let mut comparison = Comparison {
        head: document.head.clone(),
        plan_sha256: document.plan_sha256.clone(),
        search_depth: document.search_depth,
        shipped: !plan.source_packages.is_empty(),
        proposals: Vec::new(),
        ledger_problem,
        unavailable: BTreeMap::new(),
        limited: Vec::new(),
        cells: 0,
        results: Vec::new(),
    };
    for package in &plan.source_packages {
        let entry = document.packages.iter().find(|entry| entry.package == *package);
        let unavailable = match entry {
            None => Some("the candidate selection does not describe it"),
            Some(entry) => entry.unavailable.as_deref(),
        };
        if let Some(why) = unavailable {
            comparison.unavailable.entry(why.to_owned()).or_default().push(package.clone());
        }
        if let Some(limits) = entry.and_then(|entry| entry.search_limits.clone()).filter(|limits| !limits.is_empty()) {
            comparison.limited.push((package.clone(), limits));
        }
        let tiers = entry.and_then(|entry| entry.tiers.as_deref()).unwrap_or_default();
        comparison.proposals.extend(tiers.iter().map(|tier| (package.clone(), tier.clone())));
        let planned = plan.cells.iter().filter(|cell| cell.package == *package && TEST_GATES.contains(&cell.gate.as_str()));
        for cell in planned {
            let tier = entry.and_then(|entry| {
                entry.tiers.iter().flatten().find(|tier| tier.gate == cell.gate && tier.environments.contains(&cell.environment))
            });
            let proposal = match (unavailable, entry.and_then(|entry| entry.binaries.as_deref()), tier) {
                (None, Some(binaries), Some(tier)) => Ok((binaries, tier)),
                (Some(_), ..) => Err("its package could not be searched"),
                _ => Err("the candidate selection does not describe the cell"),
            };
            compare_cell(&mut comparison, cell, proposal, slices, &ledger);
        }
    }
    comparison.results.sort();
    comparison
}

fn compare_cell(
    comparison: &mut Comparison,
    planned: &PlanCell,
    proposal: Result<(&[String], &CandidateTier), &str>,
    slices: &[Rollup],
    ledger: &[ReviewedMiss],
) {
    let key = format!("{}/{}/{}", planned.package, planned.environment, planned.gate);
    let mut add = |placement, test: Option<&str>, note: &str| {
        let (test, note) = (test.map(str::to_owned), note.to_owned());
        comparison.results.push(Compared { placement, cell: key.clone(), test, note });
    };
    let found = slices.iter().find_map(|slice| {
        let held = |cell: &&Cell| {
            cell.key.package == planned.package
                && cell.key.environment == planned.environment
                && cell.key.tier.to_string() == planned.gate
        };
        slice.cells.iter().find(held).map(|cell| (slice.run_id.as_deref(), cell))
    });
    if planned.execution != "execute" {
        add(Placement::NotComparable, None, &format!("this run did not execute it ({})", planned.state));
        return;
    }
    let Some((run, cell)) = found else {
        add(Placement::NotComparable, None, "no result of it reached the report");
        return;
    };
    let incomplete = incomplete(cell);
    if let Some(why) = &incomplete {
        add(Placement::NotComparable, None, why);
    }
    let (binaries, tier) = match proposal {
        Ok(proposal) => proposal,
        Err(why) => {
            // Without a proposal the cell is one gap, whatever failed in it.
            if incomplete.is_none() {
                add(Placement::NotComparable, None, why);
            }
            cell.failed_tests.iter().for_each(|test| add(Placement::NotComparable, Some(test), why));
            return;
        }
    };
    for identity in &cell.failed_tests {
        // nextest reports `<binary ID>::<test>`, and one binary's ID can begin
        // another's: the longest is the test's.
        let binary = binaries
            .iter()
            .filter(|binary| identity.strip_prefix(binary.as_str()).is_some_and(|rest| rest.starts_with("::")))
            .max_by_key(|binary| binary.len());
        let Some(binary) = binary else {
            add(Placement::NotComparable, Some(identity), "it is in no test binary the search knows");
            continue;
        };
        let test = &identity[binary.len() + 2..];
        let holds = |selectors: &[PlanSelector]| selectors.iter().any(|selector| selects(selector, binary, test));
        if holds(&tier.candidates) {
            add(Placement::InsideCandidates, Some(identity), "");
        } else if tier.whole_tier || holds(&tier.selection) {
            add(Placement::CaughtByWidening, Some(identity), "");
        } else {
            let reviewed = ledger.iter().find(|entry| {
                Some(entry.run.as_str()) == run
                    && (&entry.package, &entry.environment, &entry.gate) == (&planned.package, &planned.environment, &planned.gate)
                    && entry.binary == *binary
                    && entry.test == test
            });
            match reviewed {
                Some(entry) if entry.attributed => add(Placement::ConfirmedMiss, Some(identity), &entry.cause),
                Some(entry) => {
                    add(Placement::PossibleMiss, Some(identity), &format!("reviewed, not caused by the change: {}", entry.cause));
                }
                None => add(Placement::PossibleMiss, Some(identity), "not reviewed"),
            }
        }
    }
    if incomplete.is_none() {
        comparison.cells += 1;
    }
}

/// Why a cell that ran cannot show that a proposal missed nothing in it.
fn incomplete(cell: &Cell) -> Option<String> {
    match cell.state {
        CellState::Missing => return Some("it produced no usable report, for example because its build failed".to_owned()),
        CellState::NothingToRun => return Some("it ran no test".to_owned()),
        CellState::NotScheduled | CellState::PolicyGap | CellState::AcceptedGap => {
            return Some(format!("its environment cannot run it ({})", cell.state.label()));
        }
        CellState::Pass | CellState::Fail | CellState::Skip => {}
    }
    if let Some(problem) = cell.completion.as_ref().and_then(|completion| completion.problems.first()) {
        return Some(format!("not every expected test left a result: {problem}"));
    }
    (cell.state == CellState::Fail && cell.failed_tests.is_empty())
        .then(|| "it failed without naming a failed test".to_owned())
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

impl CandidateReport {
    pub(super) fn render(&self) -> String {
        let mut out = String::from("## Candidate selections (advisory)\n\n");
        let comparison = match &self.0 {
            Ok(comparison) => comparison,
            Err(why) => {
                out.push_str(&format!("Not compared: {}.\n\n", markdown_cell(why)));
                return out;
            }
        };
        let ledger_problem = comparison.ledger_problem.as_ref().map(|problem| {
            format!("The reviewed misses could not be read, so none is marked confirmed: {}\n\n", markdown_cell(problem))
        });
        if !comparison.shipped {
            out.push_str("No package's shipped code changed, so no selection is proposed.\n\n");
            out.push_str(&ledger_problem.unwrap_or_default());
            return out;
        }
        out.push_str(&format!(
            "What would have happened had each package with changed shipped code run only the tests a search up to {} \
             reference(s) deep proposes. This run executed its ordinary cells; nothing was skipped.\n\n",
            comparison.search_depth
        ));
        out.push_str(&ledger_problem.unwrap_or_default());
        for (why, packages) in &comparison.unavailable {
            let packages: Vec<String> = packages.iter().map(|package| markdown_cell(package)).collect();
            out.push_str(&format!("- unavailable for {}: {}\n", packages.join(", "), markdown_cell(why)));
        }
        for (package, limits) in &comparison.limited {
            out.push_str(&format!("- the search of {} was limited: {}\n", markdown_cell(package), markdown_cell(&limits.join("; "))));
        }
        if !comparison.unavailable.is_empty() || !comparison.limited.is_empty() {
            out.push('\n');
        }
        out.push_str(&comparison.render_proposals());
        out.push_str("### Compared with this run's failures\n\n");
        out.push_str("| state | failed tests | cells | meaning |\n| --- | --- | --- | --- |\n");
        for placement in Placement::ALL {
            let of = |tests: bool| {
                comparison.results.iter().filter(|one| one.placement == placement && one.test.is_some() == tests).count()
            };
            let cells = if placement == Placement::NotComparable { of(false).to_string() } else { "—".to_owned() };
            out.push_str(&format!("| {} | {} | {cells} | {} |\n", placement.label(), of(true), placement.meaning()));
        }
        out.push_str(&format!("\n{} cell(s) were compared in full.\n\n", comparison.cells));
        if comparison.results.is_empty() {
            return out;
        }
        out.push_str("| state | cell | failed test | note |\n| --- | --- | --- | --- |\n");
        for one in comparison.results.iter().take(LISTED) {
            out.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                one.placement.label(),
                markdown_cell(&one.cell),
                one.test.as_deref().map_or_else(|| "—".to_owned(), markdown_cell),
                markdown_cell(&one.note),
            ));
        }
        if comparison.results.len() > LISTED {
            out.push_str(&format!("\nand {} more.\n", comparison.results.len() - LISTED));
        }
        out.push('\n');
        out
    }
}

impl Comparison {
    fn render_proposals(&self) -> String {
        let mut out = format!(
            "### Proposed selections\n\nFor revision {} and the plan with SHA-256 {}. The complete proposals are in `{CANDIDATE_FILE}`, in \
             this run's `{CANDIDATE_ARTIFACT}` artifact, which is kept for {CANDIDATE_RETENTION_DAYS} days.\n\n",
            code_span(&self.head),
            code_span(&self.plan_sha256),
        );
        if self.proposals.is_empty() {
            out.push_str("Nothing is proposed: no changed package could be searched.\n\n");
            return out;
        }
        out.push_str(
            "| package | tier | environments | tests the search named | what would run after widening | why |\n\
             | --- | --- | --- | --- | --- | --- |\n",
        );
        for (package, tier) in self.proposals.iter().take(LISTED) {
            let listed = |selectors: &[PlanSelector]| match selectors {
                [] => "no test".to_owned(),
                selectors => listed_selectors(selectors, CANDIDATE_FILE),
            };
            let selection = if tier.whole_tier {
                format!("every {} test (whole tier)", cell_text(&tier.gate))
            } else {
                listed(&tier.selection)
            };
            let why = if tier.reasons.is_empty() {
                "no change was found to reach this tier".to_owned()
            } else {
                tier.reasons.iter().map(|reason| markdown_cell(reason)).collect::<Vec<_>>().join("<br>")
            };
            out.push_str(&format!(
                "| {} | {} | {} | {} | {selection} | {why} |\n",
                markdown_cell(package),
                cell_text(&tier.gate),
                markdown_cell(&tier.environments.join(", ")),
                listed(&tier.candidates),
            ));
        }
        if self.proposals.len() > LISTED {
            out.push_str(&format!("\nand {} more in `{CANDIDATE_FILE}`.\n", self.proposals.len() - LISTED));
        }
        out.push('\n');
        out
    }
}
