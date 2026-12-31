//! A finished run's staging directory, read the way `local_evidence.py`
//! reads it: the JUnit staging manifest (`manifest.jsonl`), the backend
//! files beside it, and each staged JUnit report, turned into the cells of a
//! version-2 receipt (`receipt_cell`, `record_cells`, `record_cross_check`).
//! A maintenance-bearing cell also reads its plan-bound case results
//! ([`maintenance_cell`]); a companion-only one has no manifest record.
//!
//! Two readers are stricter than the Python on purpose
//! (`evidence-client/docs/input-validation.md`): a malformed manifest or
//! backend JSONL line refuses the whole run with its line number instead of
//! being skipped, and a JUnit count attribute that is not an integer makes
//! the report unreadable (a partial cell) instead of raising.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::canonical::python::{Infinity, float_repr};
use crate::canonical::{Json, Number, Object, canonical, identity, load_strict};
use crate::contracts::{CARGO_REPORTS, FAILURE_DETAIL_LIMIT, MEMBER_LIMIT, RECEIPT_SCHEMA_VERSION, validate_receipt};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::keys::CellKey;
use crate::qualification::maintenance::{self, read_case_results, recorded_identity};
use crate::qualification::{Plan, PlannedCell};

pub use super::public_proof::{
    LOCAL_COMMAND_WORKFLOW, companion_record_name, project_public_command, project_public_companions, project_public_completion,
    project_public_junit, project_public_listing,
};

/// `local_evidence.RECORDABLE_GATES`: the tiers a receipt records.
pub const RECORDABLE_GATES: &[&str] = &["L1", "L2", "browser"];
/// `local_evidence.BACKEND_PROVEN_GATES`.
pub const BACKEND_PROVEN_GATES: &[&str] = &["L2"];
pub const STAGING_MANIFEST: &str = "manifest.jsonl";
pub const BACKEND_EXECUTIONS_FILE: &str = "backend-executions.jsonl";
pub const BACKEND_PROOFS_FILE: &str = "backend-proofs.json";
pub const GATE_BACKENDS_FILE: &str = "gate-backends.jsonl";
/// A rig environment, its host OS, and its default kernel label.
pub const RIG_HOSTS: &[(&str, &str, &str)] = &[
    ("wsl2-ubuntu", "Linux", "WSL2 (cross-check archive mode)"),
    ("windows-latest", "Windows", "native Windows (cross-check archive mode)"),
    ("ubuntu-latest", "Linux", "Linux (cross-check archive mode)"),
    ("macos-latest", "Darwin", "macOS (cross-check archive mode)"),
];

/// The rig environments a version-1 record may name.
pub const VERSION_1_RIG_ENVIRONMENTS: &[&str] = &["wsl2-ubuntu", "windows-latest"];

const COUNT_FIELDS: [&str; 5] = ["total", "passed", "failed", "skipped", "errored"];

fn invalid(message: String) -> EvidenceError {
    EvidenceError::InvalidInput(message)
}

/// One record of the staging manifest that names a recordable tier.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedRecord {
    pub tier: String,
    pub package: String,
    /// The report path relative to the staging directory.
    pub xml: String,
    pub exit_code: i64,
    /// `""` when the staging host had no CI environment.
    pub environment: String,
    /// A JSON number, carried into the receipt as written.
    pub duration_s: Json,
    /// `false` when nextest wrote no report; absent reads as `true`.
    pub report_present: bool,
}

/// A JSONL file's objects, each with its 1-based line. A blank line is
/// skipped; any other line that is not one strict JSON object refuses the
/// file. An absent file has no lines.
///
/// # Errors
///
/// `InvalidInput` naming the file and line; `Unavailable` when an existing
/// file cannot be read.
pub fn jsonl_objects(path: &Path) -> Result<Vec<(usize, Object)>, EvidenceError> {
    let Some(bytes) = read_optional(path)? else {
        return Ok(Vec::new());
    };
    let mut objects = Vec::new();
    for (index, line) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let number = index + 1;
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let value = load_strict(line, MEMBER_LIMIT)
            .map_err(|problem| invalid(format!("{}:{number}: {problem}", path.display())))?;
        match value {
            Json::Object(object) => objects.push((number, object)),
            _ => return Err(invalid(format!("{}:{number}: is not a JSON object", path.display()))),
        }
    }
    Ok(objects)
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, EvidenceError> {
    match std::fs::metadata(path) {
        Ok(metadata) if !metadata.is_file() => Ok(None),
        Ok(metadata) if metadata.len() > MEMBER_LIMIT as u64 => Err(invalid(format!(
            "{} is over the {MEMBER_LIMIT}-byte member limit",
            path.display()
        ))),
        Ok(_) => std::fs::read(path)
            .map(Some)
            .map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display()))),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(EvidenceError::Unavailable(format!("{}: {error}", path.display()))),
    }
}

/// `local_evidence.staged_records`: the recordable records of
/// `<stage>/manifest.jsonl`, in file order. A record of another tier is
/// left out; a recordable one must carry every field this reads.
///
/// # Errors
///
/// `InvalidInput` naming the line and field of the first malformed record.
pub fn staged_records(stage: &Path) -> Result<Vec<StagedRecord>, EvidenceError> {
    let path = stage.join(STAGING_MANIFEST);
    let mut records = Vec::new();
    for (line, object) in jsonl_objects(&path)? {
        let at = |field: &str, detail: &str| invalid(format!("{}:{line}: {field} {detail}", path.display()));
        let text = |field: &str| -> Result<String, EvidenceError> {
            match object.get(field) {
                Some(Json::String(text)) => text.as_str().map(str::to_owned).ok_or_else(|| at(field, "is not Unicode")),
                None => Err(at(field, "is absent")),
                Some(_) => Err(at(field, "must be a string")),
            }
        };
        let tier = text("tier")?;
        if !RECORDABLE_GATES.contains(&tier.as_str()) {
            continue;
        }
        let exit_code = match object.get("exit_code") {
            Some(Json::Number(number)) => number
                .integer_text()
                .and_then(|text| text.parse::<i64>().ok())
                .ok_or_else(|| at("exit_code", "must be an integer"))?,
            None => return Err(at("exit_code", "is absent")),
            Some(_) => return Err(at("exit_code", "must be an integer")),
        };
        let duration_s = match object.get("duration_s") {
            Some(value @ Json::Number(_)) => value.clone(),
            None => return Err(at("duration_s", "is absent")),
            Some(_) => return Err(at("duration_s", "must be a number")),
        };
        let environment = match object.get("environment") {
            None => String::new(),
            Some(_) => text("environment")?,
        };
        let report_present = match object.get("report_present") {
            None => true,
            Some(Json::Bool(present)) => *present,
            Some(_) => return Err(at("report_present", "must be a boolean")),
        };
        records.push(StagedRecord {
            tier,
            package: text("package")?,
            xml: text("xml")?,
            exit_code,
            environment,
            duration_s,
            report_present,
        });
    }
    Ok(records)
}

/// `local_evidence.executed_backends`: backends that ran at least one test.
///
/// # Errors
///
/// As [`jsonl_objects`], and a `backend` that is not a string.
pub fn executed_backends(stage: &Path) -> Result<BTreeSet<String>, EvidenceError> {
    let path = stage.join(BACKEND_EXECUTIONS_FILE);
    let mut backends = BTreeSet::new();
    for (line, object) in jsonl_objects(&path)? {
        if object.get("decision").and_then(Json::as_str) != Some("run") {
            continue;
        }
        match object.get("backend") {
            Some(Json::String(name)) if !name.is_empty() => {
                backends.insert(name.to_string_lossy());
            }
            _ => return Err(invalid(format!("{}:{line}: backend must be a non-empty string", path.display()))),
        }
    }
    Ok(backends)
}

/// `local_evidence.required_backends`: what each `{package, gate}`
/// invocation required.
///
/// # Errors
///
/// As [`jsonl_objects`], and fields of the wrong type.
pub fn required_backends(stage: &Path) -> Result<BTreeMap<(String, String), Vec<String>>, EvidenceError> {
    let path = stage.join(GATE_BACKENDS_FILE);
    let mut required = BTreeMap::new();
    for (line, object) in jsonl_objects(&path)? {
        let bad = |field: &str| invalid(format!("{}:{line}: {field} has the wrong type", path.display()));
        let (Some(Json::String(package)), Some(Json::String(gate))) = (object.get("package"), object.get("gate")) else {
            return Err(bad("package or gate"));
        };
        let backends = match object.get("backends") {
            None => Vec::new(),
            Some(Json::Array(items)) => items
                .iter()
                .map(|item| item.as_str().map(str::to_owned).ok_or_else(|| bad("backends")))
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(bad("backends")),
        };
        required.insert((package.to_string_lossy(), gate.to_string_lossy()), backends);
    }
    Ok(required)
}

/// `hosted_observations._proven_backends`: the backends
/// `backend-proofs.json` marks `"proven": true`. Absent is none.
///
/// # Errors
///
/// `InvalidInput` for a file that is not a strict JSON object.
pub fn proven_backends(stage: &Path) -> Result<BTreeSet<String>, EvidenceError> {
    let path = stage.join(BACKEND_PROOFS_FILE);
    let Some(bytes) = read_optional(&path)? else {
        return Ok(BTreeSet::new());
    };
    let document = load_strict(&bytes, MEMBER_LIMIT).map_err(|problem| invalid(format!("{}: {problem}", path.display())))?;
    let object = document.as_object().ok_or_else(|| invalid(format!("{}: is not a JSON object", path.display())))?;
    Ok(object
        .iter()
        .filter(|(_, entry)| entry.as_object().and_then(|entry| entry.get("proven")) == Some(&Json::Bool(true)))
        .map(|(name, _)| name.to_string_lossy())
        .collect())
}

/// JUnit counts and the sorted names of failing test cases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JunitCounts {
    pub total: i64,
    pub passed: i64,
    pub failed: i64,
    pub skipped: i64,
    pub errored: i64,
    /// `classname::name` per failing or erroring case, in document order.
    pub failing: Vec<String>,
}

/// `local_evidence.junit_counts`: `None` for a report that is not
/// well-formed XML (a DTD, an entity declaration, a duplicate attribute,
/// trailing content) or whose count attributes are not integers.
///
/// Every `testsuite` counts, a nextest `@setup-script:` suite included, so
/// a receipt cell measured from an original report describes that report.
/// The public JUnit projection drops setup suites, and
/// [`super::public_staging::project_hook`] recounts a public cell from its
/// projected reports with [`PublicCounts`].
pub fn junit_counts(bytes: &[u8]) -> Option<JunitCounts> {
    let text = std::str::from_utf8(bytes).ok()?;
    let document = roxmltree::Document::parse(text).ok()?;
    let root = document.root_element();
    let suites: Vec<roxmltree::Node<'_, '_>> = if root.has_tag_name("testsuite") {
        vec![root]
    } else {
        root.descendants().filter(|node| node.has_tag_name("testsuite")).collect()
    };
    let mut counts = JunitCounts { total: 0, passed: 0, failed: 0, skipped: 0, errored: 0, failing: Vec::new() };
    let attribute = |node: &roxmltree::Node<'_, '_>, name: &str| -> Option<i64> {
        match node.attribute(name) {
            None => Some(0),
            Some(value) => value.trim().parse().ok(),
        }
    };
    for suite in &suites {
        let total = attribute(suite, "tests")?;
        let failed = attribute(suite, "failures")?;
        let errored = attribute(suite, "errors")?;
        let skipped = attribute(suite, "skipped")?;
        counts.total += total;
        counts.failed += failed;
        counts.errored += errored;
        counts.skipped += skipped;
        counts.passed += total - failed - errored - skipped;
    }
    for case in root.descendants().filter(|node| node.has_tag_name("testcase")) {
        let failing = case
            .children()
            .any(|child| child.has_tag_name("failure") || child.has_tag_name("error"));
        if failing {
            let parts: Vec<&str> = [case.attribute("classname"), case.attribute("name")]
                .into_iter()
                .flatten()
                .filter(|part| !part.is_empty())
                .collect();
            counts.failing.push(if parts.is_empty() { "<unnamed>".to_owned() } else { parts.join("::") });
        }
    }
    Some(counts)
}

/// The counts and failing names an observation must record for the public
/// reports it cites: the one tally the inbox checks a submission against
/// and the hook projection writes into a public receipt cell. A mixed
/// cell's case results and its projected JUnit reports each count once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PublicCounts {
    /// `total`, `passed`, `failed`, `skipped`, `errored`, in that order.
    pub counts: [i64; 5],
    failing: Vec<String>,
}

impl PublicCounts {
    /// Adds a public JUnit report ([`junit_counts`]); `None` when it is
    /// malformed.
    pub fn add_junit(&mut self, bytes: &[u8]) -> Option<()> {
        let measured = junit_counts(bytes)?;
        let amounts = [measured.total, measured.passed, measured.failed, measured.skipped, measured.errored];
        for (total, amount) in self.counts.iter_mut().zip(amounts) {
            *total += amount;
        }
        self.failing.extend(measured.failing);
        Some(())
    }

    /// Adds a maintenance cell's case results, which skip and error nothing.
    pub fn add_cases(&mut self, results: &maintenance::CaseResults) {
        for (total, amount) in self.counts.iter_mut().zip([results.total, results.passed, results.failed, 0, 0]) {
            *total += amount as i64;
        }
        self.failing.extend(results.failing.iter().cloned());
    }

    /// The sorted failing names, at most [`FAILURE_DETAIL_LIMIT`] of them,
    /// and whether more were cut.
    pub fn failing(&self) -> (Vec<String>, bool) {
        let mut failing = self.failing.clone();
        failing.sort();
        let truncated = failing.len() > FAILURE_DETAIL_LIMIT;
        failing.truncate(FAILURE_DETAIL_LIMIT);
        (failing, truncated)
    }
}

fn integer(value: i64) -> Json {
    Json::Number(Number::parse(&value.to_string()).expect("an integer is a JSON number"))
}

/// The gate-input identity a receipt cell records: the identity of the
/// plan's input closure at `head`, or `identity("{package}/{gate}")` when
/// the plan declares none. When `planned`, the cell the run satisfies, runs
/// selected tests, it covers what they read too ([`Plan::inputs_of`]).
///
/// # Errors
///
/// `InvalidInput` when the closure cannot be read at `head`.
pub async fn cell_identity(
    git: &dyn GitObjects,
    plan: &Plan,
    planned: Option<&PlannedCell>,
    head: &ObjectId,
    package: &str,
    gate: &str,
) -> Result<String, EvidenceError> {
    let stated = planned.and_then(|planned| plan.inputs_of(planned));
    let Some(inputs) = stated.or_else(|| plan.cell_inputs(package, gate)) else {
        return Ok(identity(&format!("{package}/{gate}")));
    };
    match gate_input_identity(git, head, &inputs).await? {
        InputIdentity::Proved(identity) => Ok(identity),
        InputIdentity::Unproved(why) => Err(invalid(format!(
            "the gate inputs of {package}/{gate} cannot be read at {}: {why}",
            head.0
        ))),
    }
}

/// `local_evidence.receipt_cell`: one measured cell. A missing or
/// unreadable report, a failure that names no failing test, and a
/// backend-proven gate no required backend drove are `partial`.
///
/// # Errors
///
/// As [`cell_identity`], or a report over the member limit.
#[allow(clippy::too_many_arguments)]
pub async fn receipt_cell(
    git: &dyn GitObjects,
    record: &StagedRecord,
    stage: &Path,
    plan: &Plan,
    planned: Option<&PlannedCell>,
    head: &ObjectId,
    proven: &BTreeSet<String>,
    required: &BTreeMap<(String, String), Vec<String>>,
) -> Result<Object, EvidenceError> {
    let (gate, package) = (record.tier.as_str(), record.package.as_str());
    let measured = if record.xml.is_empty() {
        None
    } else {
        read_optional(&stage.join(&record.xml))?.and_then(|bytes| junit_counts(&bytes))
    };
    let (mut completion, counts, failing) = match measured {
        Some(counts) => ("complete", Some(counts.clone()), counts.failing),
        None => ("partial", None, Vec::new()),
    };
    let outcome = if record.exit_code == 0 { "pass" } else { "fail" };
    if outcome == "fail" && failing.is_empty() {
        completion = "partial";
    }
    let wanted = required.get(&(package.to_owned(), gate.to_owned())).cloned().unwrap_or_default();
    let backends: BTreeSet<&String> = wanted.iter().filter(|name| proven.contains(*name)).collect();
    if BACKEND_PROVEN_GATES.contains(&gate) && backends.is_empty() {
        completion = "partial";
    }
    let mut counted = Object::new();
    for (name, value) in COUNT_FIELDS.iter().zip(match &counts {
        Some(counts) => [counts.total, counts.passed, counts.failed, counts.skipped, counts.errored],
        None => [0; 5],
    }) {
        counted.insert(name, integer(value));
    }
    let mut cell = Object::new();
    cell.insert("package", package)
        .insert("gate", gate)
        .insert("outcome", outcome)
        .insert("exit_code", integer(record.exit_code))
        .insert("completion", completion)
        .insert("counts", counted)
        .insert("duration_s", record.duration_s.clone())
        .insert("gate_input_identity", Json::string(&cell_identity(git, plan, planned, head, package, gate).await?))
        .insert("backends", Json::Array(backends.into_iter().map(|name| Json::string(name)).collect()))
        .insert("report", Json::string(&record.xml));
    let mut failing = failing;
    failing.sort();
    if failing.len() > FAILURE_DETAIL_LIMIT {
        failing.truncate(FAILURE_DETAIL_LIMIT);
        cell.insert("failed_tests", strings(&failing)).insert("failure_detail_truncated", Json::Bool(true));
    } else if !failing.is_empty() {
        cell.insert("failed_tests", strings(&failing));
    }
    Ok(cell)
}

/// A maintenance-bearing cell measured from its staged case results
/// ([`maintenance::results_path`]), folded into `cargo`, the Rust half's
/// receipt cell of a mixed cell (`None` for a companion-only cell).
///
/// Counts and failing names are the union of both halves (a failing case
/// is `<suite>::<case>`), `report` names the staged results, and
/// `gate_input_identity` is the cell's
/// [`crate::qualification::maintenance_gate_identity`]. Absent results
/// leave the cell `partial` (and, alone, failing); the second value says
/// whether they were staged.
///
/// # Errors
///
/// `InvalidInput` for staged results that do not match the plan cell
/// ([`read_case_results`]), or an identity that cannot be read at `head`.
pub async fn maintenance_cell(
    git: &dyn GitObjects,
    plan: &Plan,
    planned: &PlannedCell,
    head: &ObjectId,
    stage: &Path,
    cargo: Option<Object>,
) -> Result<(Object, bool), EvidenceError> {
    let (package, gate) = (planned.cell.package.as_str(), planned.cell.gate.as_str());
    let report = maintenance::results_path(package, gate);
    let results = match read_optional(&stage.join(&report))? {
        Some(bytes) => Some(read_case_results(&bytes, planned, &report)?),
        None => None,
    };
    let field = |cell: &Option<Object>, name: &str| cell.as_ref().and_then(|cell| cell.get(name)).cloned();
    let text = |cell: &Option<Object>, name: &str| field(cell, name).and_then(|value| value.as_str().map(str::to_owned));
    let cargo_count = |name: &str| {
        cargo
            .as_ref()
            .and_then(|cell| cell.get("counts"))
            .and_then(Json::as_object)
            .and_then(|counts| counts.get(name))
            .cloned()
            .unwrap_or(Json::uint(0))
    };
    let case_counts = results.as_ref().map_or([0; 5], |results| [results.total, results.passed, results.failed, 0, 0]);
    let mut counts = Object::new();
    for (name, cases) in COUNT_FIELDS.iter().zip(case_counts) {
        counts.insert(name, sum([cargo_count(name), Json::uint(cases)].into_iter()));
    }
    let cargo_complete = cargo.is_none() || text(&cargo, "completion").as_deref() == Some("complete");
    let completion = if cargo_complete && results.is_some() { "complete" } else { "partial" };
    let cases_failed = results.as_ref().is_none_or(|results| !results.passed_all());
    let cargo_failed = text(&cargo, "outcome").as_deref() == Some("fail");
    let outcome = if cargo_failed || cases_failed { "fail" } else { "pass" };
    let cargo_exit = field(&cargo, "exit_code").filter(|code| code.as_number().is_some_and(|number| number.lexeme() != "0"));
    let exit_code = cargo_exit.unwrap_or_else(|| Json::uint(u64::from(cases_failed)));
    let mut durations: Vec<Json> = field(&cargo, "duration_s").into_iter().collect();
    durations.extend(results.iter().flat_map(|results| results.durations.iter().cloned()));
    let duration = if durations.is_empty() { Json::uint(0) } else { sum(durations.into_iter()) };
    let mut failing: BTreeSet<String> = cargo
        .as_ref()
        .and_then(|cell| cell.get("failed_tests"))
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect();
    failing.extend(results.iter().flat_map(|results| results.failing.iter().cloned()));
    let truncated = cargo.as_ref().and_then(|cell| cell.get("failure_detail_truncated")) == Some(&Json::Bool(true));
    let mut cell = cargo.clone().unwrap_or_default().without("failed_tests").without("failure_detail_truncated");
    cell.insert("package", package)
        .insert("gate", gate)
        .insert("outcome", outcome)
        .insert("exit_code", exit_code)
        .insert("completion", completion)
        .insert("counts", counts)
        .insert("duration_s", duration)
        .insert("gate_input_identity", Json::string(&recorded_identity(git, plan, planned, head).await?))
        .insert("backends", field(&cargo, "backends").unwrap_or(Json::Array(Vec::new())))
        .insert("report", Json::string(&report));
    let mut failing: Vec<String> = failing.into_iter().collect();
    if truncated || failing.len() > FAILURE_DETAIL_LIMIT {
        failing.truncate(FAILURE_DETAIL_LIMIT);
        cell.insert("failed_tests", strings(&failing)).insert("failure_detail_truncated", Json::Bool(true));
    } else if !failing.is_empty() {
        cell.insert("failed_tests", strings(&failing));
    }
    Ok((cell, results.is_some()))
}

/// The plan's maintenance-bearing cell for `{package, environment, gate}`.
fn maintenance_cell_of<'a>(plan: &'a Plan, package: &str, environment: &str, gate: &str) -> Option<&'a PlannedCell> {
    plan.cells().iter().find(|planned| {
        planned.cell.package == package
            && planned.cell.environment == environment
            && planned.cell.gate == gate
            && planned.maintenance_bearing()
    })
}

pub(crate) fn strings(items: &[String]) -> Json {
    Json::Array(items.iter().map(|item| Json::string(item)).collect())
}

/// `platform.system()` and `f"{system} {release}"`, as the Python hosts
/// described themselves. A Python-seeded note and a hook note of the same run
/// must agree byte for byte, and the kernel label feeds the observation ID.
pub fn host_description() -> (String, String) {
    let system = match std::env::consts::OS {
        "macos" => "Darwin",
        "linux" => "Linux",
        "windows" => "Windows",
        other => other,
    }
    .to_owned();
    let kernel = match release() {
        Some(release) if !release.is_empty() => format!("{system} {release}"),
        _ => system.clone(),
    };
    (system, kernel)
}

#[cfg(not(windows))]
fn release() -> Option<String> {
    std::process::Command::new("uname")
        .arg("-r")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Python's `platform.release()` on a Windows client: `11` from build 22000,
/// otherwise `10`. A server edition (Python names it by year, and the table
/// varies by Python version) or an unreadable build reports no release.
#[cfg(windows)]
fn release() -> Option<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows::core::{HSTRING, PCWSTR};

    let value = |name: &str| -> Option<String> {
        let key = HSTRING::from(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let name = HSTRING::from(name);
        let mut buffer = [0u16; 64];
        let mut bytes = u32::try_from(std::mem::size_of_val(&buffer)).ok()?;
        // SAFETY: `buffer` outlives the call and `bytes` holds its size in bytes.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None,
                Some(buffer.as_mut_ptr().cast()), Some(&mut bytes),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let units = (bytes as usize / 2).min(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..units]);
        Some(text.trim_end_matches('\0').to_owned())
    };
    if value("InstallationType")?.eq_ignore_ascii_case("server") {
        return None;
    }
    let build: u32 = value("CurrentBuildNumber")?.trim().parse().ok()?;
    Some(if build >= 22000 { "11" } else { "10" }.to_owned())
}

/// The host a receipt names: OS, kernel, and where its reports are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceiptHost {
    pub os: String,
    pub kernel: String,
    pub report_dir: String,
}

/// What `local_evidence.assemble_receipt` binds a receipt to.
#[derive(Debug, Clone)]
pub struct ReceiptContext<'a> {
    /// The plan exactly as loaded; its canonical identity is the receipt's
    /// `scope_identity`.
    pub plan_value: &'a Json,
    pub plan: &'a Plan,
    pub environment: &'a str,
    pub base: &'a ObjectId,
    pub head: &'a ObjectId,
    pub tree: &'a ObjectId,
    pub completion: &'a str,
}

/// `local_evidence.assemble_receipt`, validated.
///
/// # Errors
///
/// `InvalidInput` with the first receipt problem.
pub fn assemble_receipt(context: &ReceiptContext<'_>, host: &ReceiptHost, cells: Vec<Object>) -> Result<Json, EvidenceError> {
    if host.report_dir.trim().is_empty() {
        return Err(invalid("a receipt must name the directory that retains its reports".to_owned()));
    }
    let mut host_object = Object::new();
    host_object
        .insert("os", Json::string(&host.os))
        .insert("kernel", Json::string(&host.kernel))
        .insert("report_dir", Json::string(&host.report_dir));
    let mut document = Object::new();
    document
        .insert("schema_version", Json::uint(RECEIPT_SCHEMA_VERSION))
        .insert("environment", Json::string(context.environment))
        .insert("base", Json::string(&context.base.0))
        .insert("head", Json::string(&context.head.0))
        .insert("tree", Json::string(&context.tree.0))
        .insert("scope_identity", Json::string(&identity(&canonical(context.plan_value))))
        .insert("completion", Json::string(context.completion))
        .insert("host", host_object)
        .insert("cells", Json::Array(cells.into_iter().map(Json::Object).collect()));
    let document = Json::Object(document);
    if let Some(problem) = validate_receipt(&document).first() {
        return Err(invalid(format!("the assembled receipt is invalid: {problem}")));
    }
    Ok(document)
}

/// `local_evidence.record_cells`: the version-2 receipt of a finished hook
/// run whose reports `host.report_dir` already retains. `prior` is a
/// compatible same-head receipt whose cells this run did not execute are
/// carried forward. A mixed cell's [`CARGO_REPORTS`] names its nextest
/// report beside its case results.
///
/// # Errors
///
/// `InvalidInput` when the run staged no recordable gate, a manifest or
/// backend file is malformed, the prior receipt is invalid or from another
/// context, a complete cell's report (or nextest report) is not retained,
/// or the receipt would not validate.
pub async fn record_cells(
    git: &dyn GitObjects,
    context: &ReceiptContext<'_>,
    host: &ReceiptHost,
    stage: &Path,
    prior: Option<&[u8]>,
) -> Result<Json, EvidenceError> {
    let proven = executed_backends(stage)?;
    let required = required_backends(stage)?;
    let mut cells = Vec::new();
    let mut recorded = BTreeSet::new();
    for record in staged_records(stage)? {
        let key = CellKey {
            package: record.package.clone(),
            environment: context.environment.to_owned(),
            gate: record.tier.clone(),
        };
        let satisfied = context.plan.satisfied_by(&key);
        let mut cell = receipt_cell(git, &record, stage, context.plan, satisfied, context.head, &proven, &required).await?;
        if let Some(filter) = context.plan.test_filter_here(&key) {
            filter.write(&mut cell);
        }
        if let Some(planned) = maintenance_cell_of(context.plan, &record.package, context.environment, &record.tier) {
            cell = maintenance_cell(git, context.plan, planned, context.head, stage, Some(cell)).await?.0;
            // A mixed cell's `report` is its case results; the receipt
            // still names the nextest report, which its observation cites
            // beside them, as a hosted mixed observation does.
            if !record.xml.is_empty() {
                cell.insert(CARGO_REPORTS, strings(std::slice::from_ref(&record.xml)));
            }
        }
        recorded.insert((record.package.clone(), record.tier.clone()));
        cells.push(cell);
    }
    // A companion-only cell stages no manifest record: the plan names it,
    // and the runner's listing (written before any case runs) or results
    // say this run performed it.
    for planned in context.plan.cells() {
        let (package, gate) = (&planned.cell.package, &planned.cell.gate);
        let performed = planned.companions_only
            && planned.executes
            && planned.maintenance_bearing()
            && planned.cell.environment == context.environment
            && RECORDABLE_GATES.contains(&gate.as_str())
            && !recorded.contains(&(package.clone(), gate.clone()))
            && (stage.join(maintenance::listing_path(package, gate)).is_file()
                || stage.join(maintenance::results_path(package, gate)).is_file());
        if performed {
            cells.push(maintenance_cell(git, context.plan, planned, context.head, stage, None).await?.0);
        }
    }
    if cells.is_empty() {
        return Err(invalid(format!(
            "the run staged no L1/L2/browser report under {}; there is nothing to publish",
            stage.display()
        )));
    }
    let current = assemble_receipt(context, host, cells)?;
    let document = match prior.filter(|bytes| !bytes.iter().all(u8::is_ascii_whitespace)) {
        Some(bytes) => merge_prior_receipt(current, bytes)?,
        None => current,
    };
    let retained = Path::new(&host.report_dir);
    for cell in document.as_object().and_then(|object| object.get("cells")).and_then(Json::as_array).unwrap_or_default() {
        let cell = cell.as_object().expect("a valid receipt's cells are objects");
        if cell.get("completion").and_then(Json::as_str) == Some("complete") {
            let report = cell.get("report").and_then(Json::as_str).unwrap_or_default();
            let cargo = cell.get(CARGO_REPORTS).and_then(Json::as_array).unwrap_or_default();
            for report in cargo.iter().filter_map(Json::as_str).chain([report]) {
                if !retained.join(report).is_file() {
                    return Err(invalid(format!(
                        "{} does not retain {report}; a receipt must not name reports that are not there",
                        host.report_dir
                    )));
                }
            }
        }
    }
    if let Some(problem) = validate_receipt(&document).first() {
        return Err(invalid(format!("the merged receipt is invalid: {problem}")));
    }
    Ok(document)
}

/// `local_evidence.merge_prior_receipt`: the current run wins every
/// `{package, gate}` it executed; the prior receipt must share every
/// execution binding.
///
/// # Errors
///
/// `InvalidInput` for a prior receipt that is not strict JSON, invalid, or
/// from another context.
pub fn merge_prior_receipt(current: Json, prior: &[u8]) -> Result<Json, EvidenceError> {
    let prior = load_strict(prior, MEMBER_LIMIT)
        .map_err(|problem| invalid(format!("the prior receipt is not valid JSON ({problem})")))?;
    let Some(prior_object) = prior.as_object() else {
        return Err(invalid("the prior receipt is not an object".to_owned()));
    };
    if let Some(problem) = validate_receipt(&prior).first() {
        return Err(invalid(format!("the prior receipt is invalid: {problem}")));
    }
    let Json::Object(mut current) = current else {
        return Err(invalid("the current receipt is not an object".to_owned()));
    };
    let bindings = ["schema_version", "environment", "base", "head", "tree", "scope_identity", "completion", "host"];
    let mismatched: Vec<&str> = bindings
        .into_iter()
        .filter(|name| prior_object.get(name).map(canonical) != current.get(name).map(canonical))
        .collect();
    if !mismatched.is_empty() {
        return Err(invalid(format!("the prior receipt does not match the current {}", mismatched.join(", "))));
    }
    let key = |cell: &Json| {
        let cell = cell.as_object();
        let field = |name: &str| cell.and_then(|cell| cell.get(name)).and_then(Json::as_str).unwrap_or_default().to_owned();
        (field("package"), field("gate"))
    };
    let mut merged: BTreeMap<(String, String), Json> = BTreeMap::new();
    for cell in prior_object.get("cells").and_then(Json::as_array).unwrap_or_default() {
        merged.insert(key(cell), cell.clone());
    }
    for cell in current.get("cells").and_then(Json::as_array).unwrap_or_default() {
        merged.insert(key(cell), cell.clone());
    }
    current.insert("cells", Json::Array(merged.into_values().collect()));
    Ok(Json::Object(current))
}

/// A finished rig leg's measurement.
#[derive(Debug, Clone)]
pub struct RigRun<'a> {
    pub package: &'a str,
    /// The retained report, inside the directory the receipt names.
    pub report: &'a Path,
    pub exit_code: i64,
    pub duration_s: u64,
    pub host_label: &'a str,
    pub build_key: &'a str,
    pub build_digest: &'a str,
}

/// `local_evidence.record_cross_check` past its refusals: the one-cell L1
/// receipt of a rig leg, whose `host.report_dir` is the report's directory.
///
/// # Errors
///
/// `InvalidInput` for a non-rig environment, a plan without the leg's L1
/// cell, a report that is not usable, or a receipt that would not validate.
pub async fn rig_receipt(git: &dyn GitObjects, context: &ReceiptContext<'_>, run: &RigRun<'_>) -> Result<Json, EvidenceError> {
    let Some((_, os, kernel)) = RIG_HOSTS.iter().find(|(name, _, _)| *name == context.environment) else {
        return Err(invalid(format!(
            "{} is not a rig environment; a cross-check run can only be recorded for {}",
            context.environment,
            RIG_HOSTS.iter().map(|(name, _, _)| *name).collect::<Vec<_>>().join(", ")
        )));
    };
    let planned = context.plan.cells().iter().any(|planned| {
        planned.cell.package == run.package && planned.cell.environment == context.environment && planned.cell.gate == "L1"
    });
    if !planned {
        return Err(invalid(format!(
            "the resolved plan has no {}/{}/L1 cell for this head, so the run proves nothing the plan asked for",
            run.package, context.environment
        )));
    }
    let stage = run.report.parent().unwrap_or(Path::new(""));
    let record = StagedRecord {
        tier: "L1".to_owned(),
        package: run.package.to_owned(),
        xml: run.report.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        exit_code: run.exit_code,
        environment: String::new(),
        duration_s: Json::uint(run.duration_s),
        report_present: true,
    };
    let key = CellKey { package: record.package.clone(), environment: context.environment.to_owned(), gate: record.tier.clone() };
    let own = context.plan.cell(&key);
    let mut cell = receipt_cell(git, &record, stage, context.plan, own, context.head, &BTreeSet::new(), &BTreeMap::new()).await?;
    if cell.get("completion").and_then(Json::as_str) != Some("complete") {
        return Err(invalid(format!(
            "the remote run produced no usable report for {}; nothing is published",
            run.package
        )));
    }
    if !run.build_key.is_empty() && !run.build_digest.is_empty() {
        let mut build = Object::new();
        build.insert("key", Json::string(run.build_key)).insert("digest", Json::string(run.build_digest));
        cell.insert("build", build);
    }
    let host = ReceiptHost {
        os: (*os).to_owned(),
        kernel: if run.host_label.is_empty() { (*kernel).to_owned() } else { run.host_label.to_owned() },
        report_dir: stage.display().to_string(),
    };
    assemble_receipt(context, &host, vec![cell])
}

/// `hosted_observations._combine`: one cell from several invocations of
/// the same gate and package.
pub fn combine(cells: Vec<Object>) -> Object {
    if cells.len() == 1 {
        return cells.into_iter().next().expect("one cell");
    }
    let number = |cell: &Object, path: &[&str]| -> Json {
        let mut value = Some(&Json::Object(cell.clone())).cloned();
        for name in path {
            value = value.and_then(|value| value.as_object().and_then(|object| object.get(name)).cloned());
        }
        value.unwrap_or(Json::uint(0))
    };
    let mut combined = cells[0].clone();
    let mut counts = Object::new();
    for name in COUNT_FIELDS {
        counts.insert(name, sum(cells.iter().map(|cell| number(cell, &["counts", name]))));
    }
    combined.insert("counts", counts);
    combined.insert("duration_s", sum(cells.iter().map(|cell| number(cell, &["duration_s"]))));
    let failed = cells.iter().any(|cell| cell.get("outcome").and_then(Json::as_str) == Some("fail"));
    combined.insert("outcome", if failed { "fail" } else { "pass" });
    let exit = cells
        .iter()
        .map(|cell| number(cell, &["exit_code"]))
        .find(|code| code.as_number().is_some_and(|number| number.lexeme() != "0"))
        .unwrap_or(Json::uint(0));
    combined.insert("exit_code", exit);
    let names: BTreeSet<String> = cells
        .iter()
        .flat_map(|cell| cell.get("failed_tests").and_then(Json::as_array).unwrap_or_default().to_vec())
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect();
    let mut combined = combined.without("failed_tests").without("failure_detail_truncated");
    let mut names: Vec<String> = names.into_iter().collect();
    if names.len() > FAILURE_DETAIL_LIMIT {
        names.truncate(FAILURE_DETAIL_LIMIT);
        combined.insert("failed_tests", strings(&names)).insert("failure_detail_truncated", Json::Bool(true));
    } else if !names.is_empty() {
        combined.insert("failed_tests", strings(&names));
    }
    combined
}

/// Python's `sum` of JSON numbers: an integer while every term is one,
/// otherwise the float sum as Python's `repr` writes it.
fn sum(values: impl Iterator<Item = Json>) -> Json {
    let numbers: Vec<Number> = values.filter_map(|value| value.as_number().cloned()).collect();
    if numbers.iter().all(Number::is_integer) {
        let total: i128 = numbers.iter().filter_map(|number| number.integer_text()?.parse::<i128>().ok()).sum();
        return Json::Number(Number::parse(&total.to_string()).expect("an integer is a JSON number"));
    }
    let total: f64 = numbers.iter().map(Number::as_f64).sum();
    Json::Number(Number::parse(&float_repr(total, Infinity::Json)).unwrap_or_else(|| Number::from(0u64)))
}
