//! A finished run's staging directory, read the way `local_evidence.py`
//! reads it: the JUnit staging manifest (`manifest.jsonl`), the backend
//! files beside it, and each staged JUnit report, turned into the cells of a
//! version-2 receipt (`receipt_cell`, `record_cells`, `record_cross_check`).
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
use crate::contracts::{FAILURE_DETAIL_LIMIT, MEMBER_LIMIT, RECEIPT_SCHEMA_VERSION, validate_receipt};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::qualification::Plan;

pub use super::public_proof::{project_public_command, project_public_completion, project_public_junit, project_public_listing};

/// `local_evidence.RECORDABLE_GATES`: the tiers a receipt records.
pub const RECORDABLE_GATES: &[&str] = &["L1", "L2", "browser"];
/// `local_evidence.BACKEND_PROVEN_GATES`.
pub const BACKEND_PROVEN_GATES: &[&str] = &["L2"];
pub const STAGING_MANIFEST: &str = "manifest.jsonl";
pub const BACKEND_EXECUTIONS_FILE: &str = "backend-executions.jsonl";
pub const BACKEND_PROOFS_FILE: &str = "backend-proofs.json";
pub const GATE_BACKENDS_FILE: &str = "gate-backends.jsonl";
/// `local_evidence.CROSS_CHECK_HOSTS`: a rig environment, its host OS, and
/// its default kernel label.
pub const CROSS_CHECK_HOSTS: &[(&str, &str, &str)] = &[
    ("wsl2-ubuntu", "Linux", "WSL2 (cross-check archive mode)"),
    ("windows-latest", "Windows", "native Windows (cross-check archive mode)"),
];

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

fn integer(value: i64) -> Json {
    Json::Number(Number::parse(&value.to_string()).expect("an integer is a JSON number"))
}

/// The gate-input identity a receipt cell records: the identity of the
/// plan's input closure at `head`, or `identity("{package}/{gate}")` when
/// the plan declares none.
///
/// # Errors
///
/// `InvalidInput` when the closure cannot be read at `head`.
pub async fn cell_identity(
    git: &dyn GitObjects,
    plan: &Plan,
    head: &ObjectId,
    package: &str,
    gate: &str,
) -> Result<String, EvidenceError> {
    let Some(paths) = plan.input_paths(package, gate) else {
        return Ok(identity(&format!("{package}/{gate}")));
    };
    match gate_input_identity(git, head, &paths, Some(gate)).await? {
        InputIdentity::Proved(identity) => Ok(identity),
        InputIdentity::Unproved(why) => Err(invalid(format!(
            "the gate inputs of {package}/{gate} cannot be read at {}: {why:?}",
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
pub async fn receipt_cell(
    git: &dyn GitObjects,
    record: &StagedRecord,
    stage: &Path,
    plan: &Plan,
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
        .insert("gate_input_identity", Json::string(&cell_identity(git, plan, head, package, gate).await?))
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

pub(crate) fn strings(items: &[String]) -> Json {
    Json::Array(items.iter().map(|item| Json::string(item)).collect())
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
/// carried forward.
///
/// # Errors
///
/// `InvalidInput` when the run staged no recordable gate, a manifest or
/// backend file is malformed, the prior receipt is invalid or from another
/// context, a complete cell's report is not retained, or the receipt would
/// not validate.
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
    for record in staged_records(stage)? {
        let mut cell = receipt_cell(git, &record, stage, context.plan, context.head, &proven, &required).await?;
        let narrowed = context
            .plan
            .cells()
            .iter()
            .find(|planned| planned.cell.package == record.package && planned.cell.gate == record.tier)
            .and_then(|planned| planned.test_filter.clone());
        if let Some(filter) = narrowed {
            cell.insert("test_filter", Json::string(&filter));
        }
        cells.push(cell);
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
            if !retained.join(report).is_file() {
                return Err(invalid(format!(
                    "{} does not retain {report}; a receipt must not name reports that are not there",
                    host.report_dir
                )));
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

/// `local_evidence.cross_check_rejection`: why a rig run is not evidence
/// for `head_tree`, or `None`.
pub fn cross_check_rejection(tested_tree: &str, head_tree: &str, remote_dirty: bool, run_filters: &str) -> Option<String> {
    let short = |text: &str| text.chars().take(9).collect::<String>();
    if tested_tree.is_empty() || tested_tree != head_tree {
        let tested = if tested_tree.is_empty() { "<unknown>".to_owned() } else { short(tested_tree) };
        return Some(format!(
            "the remote tested tree {tested} is not this head's tree {}; a patched or older tree is not evidence for this head",
            short(head_tree)
        ));
    }
    if remote_dirty {
        return Some("the remote worktree was dirty, so the run did not test a known tree".to_owned());
    }
    if !run_filters.trim().is_empty() {
        return Some(format!(
            "the run was narrowed by '{}'; a filtered run does not cover the cell it would be published as",
            run_filters.trim()
        ));
    }
    None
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
    let Some((_, os, kernel)) = CROSS_CHECK_HOSTS.iter().find(|(name, _, _)| *name == context.environment) else {
        return Err(invalid(format!(
            "{} is not a rig environment; a cross-check run can only be recorded for ['windows-latest', 'wsl2-ubuntu']",
            context.environment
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
    let mut cell = receipt_cell(git, &record, stage, context.plan, context.head, &BTreeSet::new(), &BTreeMap::new()).await?;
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
