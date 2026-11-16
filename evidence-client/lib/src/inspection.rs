//! A read-only listing of the local evidence directory for `just
//! ci-evidence`: the runs the pre-push hook retained, joined with what Git
//! knows of each commit, and the pending-upload bundles not yet
//! acknowledged by the store.
//!
//! A port of `scripts/ci/evidence_index.py::{evidence_root, collect}`: the
//! same entries, the same tolerance (a commit this clone lacks and a torn
//! manifest line are still listed), and the same JSON members. See
//! `evidence-client/docs/inspection.md`.

use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::canonical::python::{Infinity, PyNumber, float_repr, is_python_space};
use crate::canonical::{Json, Number, Object, canonical, load_strict};
use crate::error::EvidenceError;
use crate::git_inputs::{GixObjects, ObjectId, parse_commit};
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope};
use crate::pending::PendingStore;

/// The pending-upload directory under the evidence root; never a run.
const PENDING_DIRECTORY: &str = "pending-upload";
/// The largest `manifest.jsonl` read; a bigger one lists as empty.
const MANIFEST_LIMIT: u64 = 64 * 1024 * 1024;

/// The commit facts a listing names a run by.
pub trait CommitHistory {
    /// A commit object's raw bytes; `Ok(None)` when absent or not a commit.
    fn commit(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError>;
    /// Every local branch and remote-tracking ref, peeled to its commit.
    fn branch_references(&self) -> Result<Vec<(String, ObjectId)>, EvidenceError>;
}

impl CommitHistory for GixObjects {
    fn commit(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        self.commit_object(id)
    }

    fn branch_references(&self) -> Result<Vec<(String, ObjectId)>, EvidenceError> {
        GixObjects::branch_references(self)
    }
}

/// `${BISCUIT_CI_EVIDENCE_DIR}` with surrounding whitespace removed, or
/// `<home>/.rusty-biscuit/ci-evidence` when that is empty; `None` without a
/// home. As in the Python, a relative override is used as given.
pub fn evidence_root(env: impl Fn(&str) -> Option<String>, home: Option<&Path>) -> Option<PathBuf> {
    let variable = env(crate::pending::EVIDENCE_DIR_VARIABLE).unwrap_or_default();
    let trimmed = variable.trim_matches(is_python_space);
    if trimmed.is_empty() {
        home.map(|home| home.join(".rusty-biscuit").join("ci-evidence"))
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// One environment directory of a run.
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentSummary {
    pub environment: String,
    /// Manifest records that parsed as objects.
    pub cells: u64,
    /// Records whose `exit_code` is present and not 0.
    pub failed: u64,
    /// Records whose `report_present` is exactly `false`.
    pub missing_reports: u64,
    pub duration_s: i64,
    /// The manifest's modification time, seconds since the epoch.
    pub recorded: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunResult {
    /// No environment directory holds a manifest.
    Empty,
    Fail,
    /// Nothing failed, but a report is missing.
    Partial,
    Pass,
}

impl RunResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Fail => "fail",
            Self::Partial => "partial",
            Self::Pass => "pass",
        }
    }
}

/// One `<root>/<commit>/` directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The directory name, which the hook makes the head commit's ID.
    pub sha: String,
    pub path: PathBuf,
    /// In name order.
    pub environments: Vec<EnvironmentSummary>,
    /// The newest environment's `recorded`, or the directory's own time.
    pub recorded: f64,
    /// The nearest branch, relative when the commit is behind its tip
    /// (`feat/x~2`); `None` when no branch reaches it or the commit is unknown.
    pub branch: Option<String>,
    pub subject: Option<String>,
    /// The committer date in strict ISO 8601 (`Z` for UTC).
    pub commit_date: Option<String>,
    pub cells: u64,
    pub failed: u64,
    pub duration_s: i64,
    pub result: RunResult,
}

/// Every run under `root`, most recently recorded first. A missing root, an
/// unreadable directory, or an unreadable manifest lists nothing for that
/// directory rather than failing; `history` is `None` when no repository
/// could be opened, and every commit is then unknown.
pub fn collect(root: &Path, history: Option<&dyn CommitHistory>) -> Vec<Run> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name != PENDING_DIRECTORY)
        .collect();
    names.sort();
    let mut runs: Vec<Run> = names
        .into_iter()
        .map(|name| {
            let directory = root.join(&name);
            let environments = environments(&directory);
            let recorded = environments
                .iter()
                .map(|environment| environment.recorded)
                .reduce(f64::max)
                .unwrap_or_else(|| modified(&directory));
            let cells = environments.iter().map(|environment| environment.cells).sum();
            let failed = environments.iter().map(|environment| environment.failed).sum();
            let duration_s = environments.iter().fold(0_i64, |total, environment| total.saturating_add(environment.duration_s));
            let result = if environments.is_empty() {
                RunResult::Empty
            } else if failed > 0 {
                RunResult::Fail
            } else if environments.iter().any(|environment| environment.missing_reports > 0) {
                RunResult::Partial
            } else {
                RunResult::Pass
            };
            Run {
                sha: name,
                path: directory,
                environments,
                recorded,
                branch: None,
                subject: None,
                commit_date: None,
                cells,
                failed,
                duration_s,
                result,
            }
        })
        .collect();
    if let Some(history) = history {
        let details = commit_details(history, runs.iter().map(|run| run.sha.as_str()));
        for run in &mut runs {
            if let Some(found) = details.get(&run.sha) {
                run.branch = found.branch.clone();
                run.subject = Some(found.subject.clone());
                run.commit_date = Some(found.date.clone());
            }
        }
    }
    runs.sort_by(|left, right| right.recorded.total_cmp(&left.recorded));
    runs
}

fn environments(directory: &Path) -> Vec<EnvironmentSummary> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut children: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path()))
        .collect();
    children.sort();
    children.into_iter().filter_map(|(name, path)| summarize(&name, &path)).collect()
}

/// `summarize_environment`: `None` without a `manifest.jsonl` file.
fn summarize(name: &str, directory: &Path) -> Option<EnvironmentSummary> {
    let manifest = directory.join("manifest.jsonl");
    let metadata = fs::metadata(&manifest).ok().filter(fs::Metadata::is_file)?;
    let records = if metadata.len() > MANIFEST_LIMIT {
        Vec::new()
    } else {
        fs::read(&manifest).map(|bytes| manifest_records(&bytes)).unwrap_or_default()
    };
    Some(EnvironmentSummary {
        environment: name.to_owned(),
        cells: records.len() as u64,
        failed: records.iter().filter(|record| failed(record.get("exit_code"))).count() as u64,
        missing_reports: records
            .iter()
            .filter(|record| matches!(record.get("report_present"), Some(Json::Bool(false))))
            .count() as u64,
        duration_s: records.iter().fold(0_i64, |total, record| total.saturating_add(duration(record.get("duration_s")))),
        recorded: modified_of(&metadata),
    })
}

/// `read_manifest`: the lines (Python `str.splitlines` boundaries, invalid
/// UTF-8 replaced) that load as JSON objects. A torn or otherwise invalid
/// line is skipped.
pub fn manifest_records(bytes: &[u8]) -> Vec<Object> {
    let text = String::from_utf8_lossy(bytes);
    text.split(['\n', '\r', '\u{0b}', '\u{0c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}', '\u{2029}'])
        .filter_map(|line| match load_strict(line.as_bytes(), usize::MAX) {
            Ok(Json::Object(record)) => Some(record),
            _ => None,
        })
        .collect()
}

/// `r.get("exit_code", 0) != 0`.
fn failed(value: Option<&Json>) -> bool {
    match value {
        None => false,
        Some(value) => !PyNumber::of(Some(value)).is_some_and(|number| number.equals(&PyNumber::Int("0".to_owned()))),
    }
}

/// `int(r.get("duration_s") or 0)`. A value `int()` would refuse (a list,
/// an object, a non-numeric string) counts as 0 instead of stopping the
/// listing.
fn duration(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::String(text)) => {
            let text = text.to_string_lossy();
            let digits: String = text.trim_matches(is_python_space).chars().filter(|character| *character != '_').collect();
            digits.parse().unwrap_or(0)
        }
        other => match PyNumber::of(other) {
            Some(PyNumber::Int(text)) => text.parse().unwrap_or(if text.starts_with('-') { i64::MIN } else { i64::MAX }),
            Some(PyNumber::Float(value)) if value.is_finite() => value.trunc() as i64,
            _ => 0,
        },
    }
}

fn modified(path: &Path) -> f64 {
    fs::metadata(path).map(|metadata| modified_of(&metadata)).unwrap_or(0.0)
}

fn modified_of(metadata: &fs::Metadata) -> f64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |elapsed| elapsed.as_secs_f64())
}

struct CommitDetail {
    date: String,
    subject: String,
    branch: Option<String>,
}

/// Subject, committer date, and nearest branch of each name that is a
/// commit `history` holds. Only full 40-hex names are looked up.
fn commit_details<'a>(history: &dyn CommitHistory, names: impl Iterator<Item = &'a str>) -> BTreeMap<String, CommitDetail> {
    let mut details = BTreeMap::new();
    for name in names {
        if name.len() != 40 || !name.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
            continue;
        }
        let Ok(Some(bytes)) = history.commit(&ObjectId(name.to_owned())) else { continue };
        if let Some((date, subject)) = date_and_subject(&bytes) {
            details.insert(name.to_owned(), CommitDetail { date, subject, branch: None });
        }
    }
    if details.is_empty() {
        return details;
    }
    let wanted: BTreeSet<String> = details.keys().cloned().collect();
    for (sha, branch) in nearest_branches(history, &wanted) {
        if let Some(detail) = details.get_mut(&sha) {
            detail.branch = Some(branch);
        }
    }
    details
}

/// `%cI` and `%s` of a raw commit: the committer date in strict ISO 8601,
/// and the message's first paragraph with its lines joined by spaces.
fn date_and_subject(bytes: &[u8]) -> Option<(String, String)> {
    let text = String::from_utf8_lossy(bytes);
    let (headers, message) = text.split_once("\n\n").unwrap_or((&text, ""));
    let committer = headers.lines().find_map(|line| line.strip_prefix("committer "))?;
    let mut fields = committer.rsplitn(3, ' ');
    let offset = fields.next()?;
    let seconds: i64 = fields.next()?.parse().ok()?;
    let subject = message
        .lines()
        .map(str::trim)
        .take_while(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Some((iso_strict(seconds, offset)?, subject))
}

/// Git's `iso-strict` rendering of `seconds` at the `+HHMM` `offset`.
fn iso_strict(seconds: i64, offset: &str) -> Option<String> {
    let (sign, digits) = match offset.as_bytes().first()? {
        b'+' => (1, &offset[1..]),
        b'-' => (-1, &offset[1..]),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = digits[..2].parse().ok()?;
    let minutes: i64 = digits[2..].parse().ok()?;
    let local = seconds + sign * (hours * 3600 + minutes * 60);
    let days = local.div_euclid(86_400);
    let clock = local.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let zone = if hours == 0 && minutes == 0 {
        "Z".to_owned()
    } else {
        format!("{}{:02}:{:02}", if sign < 0 { '-' } else { '+' }, hours, minutes)
    };
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{zone}",
        clock / 3600,
        clock % 3600 / 60,
        clock % 60
    ))
}

/// Howard Hinnant's days-to-civil for the proleptic Gregorian calendar.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}

/// The weight `git name-rev` gives a step through a merge's second or later
/// parent, so a first-parent path is always preferred.
const MERGE_TRAVERSAL_WEIGHT: u64 = 65_535;

/// Each wanted commit's name relative to the nearest branch, in the form
/// `git name-rev --refs=refs/heads/* --refs=refs/remotes/*` prints, with a
/// leading `remotes/` and then `origin/` removed (`feat/x`, `main~3^2~1`).
///
/// One shortest-path walk from every tip at once: a commit is named by the
/// tip with the fewest steps to it (a merge parent counting as
/// [`MERGE_TRAVERSAL_WEIGHT`]), local branches before remote ones and then
/// by name on a tie. The walk stops once every wanted commit is named.
fn nearest_branches(history: &dyn CommitHistory, wanted: &BTreeSet<String>) -> BTreeMap<String, String> {
    let Ok(tips) = history.branch_references() else {
        return BTreeMap::new();
    };
    // (distance, tip rank, sequence), then the commit and its name parts.
    let mut queue = BinaryHeap::new();
    let mut states: Vec<(ObjectId, String, u64)> = Vec::new();
    for (rank, (reference, commit)) in tips.iter().enumerate() {
        let short = reference
            .strip_prefix("refs/heads/")
            .map(str::to_owned)
            .or_else(|| reference.strip_prefix("refs/remotes/").map(|rest| format!("remotes/{rest}")))
            .unwrap_or_else(|| reference.clone());
        states.push((commit.clone(), short, 0));
        queue.push(Reverse((0_u64, rank, states.len() - 1)));
    }
    let mut named: BTreeMap<String, String> = BTreeMap::new();
    let mut visited: BTreeSet<ObjectId> = BTreeSet::new();
    while let Some(Reverse((distance, rank, index))) = queue.pop() {
        let (commit, base, generation) = states[index].clone();
        if !visited.insert(commit.clone()) {
            continue;
        }
        let name = if generation == 0 { base.clone() } else { format!("{base}~{generation}") };
        if wanted.contains(&commit.0) {
            let shown = name.strip_prefix("remotes/").unwrap_or(&name);
            let shown = shown.strip_prefix("origin/").unwrap_or(shown);
            named.insert(commit.0.clone(), shown.to_owned());
            if named.len() == wanted.len() {
                break;
            }
        }
        let Some(fields) = history.commit(&commit).ok().flatten().and_then(|bytes| parse_commit(&bytes)) else {
            continue;
        };
        for (position, parent) in fields.parents.into_iter().enumerate() {
            if visited.contains(&parent) {
                continue;
            }
            let state = if position == 0 {
                (parent, base.clone(), generation + 1)
            } else {
                (parent, format!("{name}^{}", position + 1), 0)
            };
            let step = if position == 0 { 1 } else { MERGE_TRAVERSAL_WEIGHT };
            states.push(state);
            queue.push(Reverse((distance + step, rank, states.len() - 1)));
        }
    }
    named
}

/// One target of a pending bundle and whether the store acknowledged it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTarget {
    pub cell: CellKey,
    /// The input key as a record header spells it.
    pub inputs: String,
    pub acknowledged: bool,
}

/// One bundle recorded locally and not yet fully acknowledged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingRun {
    pub bundle: String,
    pub path: PathBuf,
    pub scope: String,
    /// The source ref the observations were recorded for.
    pub reference: String,
    pub head: ObjectId,
    pub tree: ObjectId,
    pub targets: Vec<PendingTarget>,
}

/// Every pending bundle of `context` under `root/pending-upload/`, by ID.
/// Nothing is created when that directory is absent.
///
/// # Errors
///
/// As [`PendingStore::bundles`]: `Unavailable` when the directory cannot be
/// read, `Integrity` or `Malformed` for a damaged bundle.
pub fn pending(root: &Path, context: &RepositoryContext) -> Result<Vec<PendingRun>, EvidenceError> {
    let segment = crate::keys::encode_segment(&context.segment)?;
    if !root.join(PENDING_DIRECTORY).join(segment).is_dir() {
        return Ok(Vec::new());
    }
    let absolute = std::path::absolute(root)
        .map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", root.display())))?;
    let store = PendingStore::open(&absolute, context)?;
    let mut runs = Vec::new();
    for bundle in store.bundles()? {
        let manifest = bundle.manifest();
        let acknowledgments = bundle.acknowledgments()?;
        let keys = Keys::new(&RepositoryContext {
            segment: manifest.segment.clone(),
            repository_id: manifest.repository_id,
            full_name: String::new(),
        });
        let scope = parse_scope(&manifest.scope);
        let targets = manifest
            .targets
            .iter()
            .map(|target| {
                let segments: Vec<&str> = target.inputs.split('/').collect();
                let index = scope.as_ref().zip(InputDescriptor::from_segments(&segments)).and_then(
                    |(scope, inputs)| keys.cell_index(scope, &target.cell, &inputs).ok(),
                );
                PendingTarget {
                    cell: target.cell.clone(),
                    inputs: target.inputs.clone(),
                    acknowledged: index.is_some_and(|index| acknowledgments.contains(&index.0)),
                }
            })
            .collect();
        runs.push(PendingRun {
            bundle: bundle.id().to_owned(),
            path: bundle.path().to_path_buf(),
            scope: manifest.scope.clone(),
            reference: manifest.source.reference.clone(),
            head: manifest.source.head.clone(),
            tree: manifest.source.tree.clone(),
            targets,
        });
    }
    Ok(runs)
}

fn parse_scope(text: &str) -> Option<Scope> {
    if text == "main" {
        return Some(Scope::Main);
    }
    if let Some(number) = text.strip_prefix("prs/") {
        return number.parse().ok().map(Scope::PullRequest);
    }
    text.strip_prefix("branches/").map(|digest| Scope::Branch { digest: digest.to_owned() })
}

/// `--json`'s document: `{"root", "runs"}` with the Python's members in its
/// order, then `"pending"`, and `"pending_error"` only when the pending
/// bundles could not be read.
pub fn listing_json(root: &Path, runs: &[Run], pending: &Result<Vec<PendingRun>, EvidenceError>) -> Json {
    let mut document = Object::new();
    document
        .insert("root", Json::string(&root.display().to_string()))
        .insert("runs", Json::Array(runs.iter().map(run_json).collect()));
    match pending {
        Ok(pending) => {
            document.insert("pending", Json::Array(pending.iter().map(pending_json).collect()));
        }
        Err(error) => {
            document
                .insert("pending", Json::Array(Vec::new()))
                .insert("pending_error", Json::string(&error.to_string()));
        }
    }
    Json::Object(document)
}

fn float(value: f64) -> Json {
    Json::Number(Number::parse(&float_repr(value, Infinity::Json)).unwrap_or_else(|| Number::from(0_u64)))
}

fn int(value: i64) -> Json {
    Json::Number(Number::parse(&value.to_string()).expect("an integer is a JSON number"))
}

fn optional(value: Option<&str>) -> Json {
    value.map_or(Json::Null, Json::string)
}

fn run_json(run: &Run) -> Json {
    let environments = run
        .environments
        .iter()
        .map(|environment| {
            let mut entry = Object::new();
            entry
                .insert("environment", Json::string(&environment.environment))
                .insert("cells", Json::uint(environment.cells))
                .insert("failed", Json::uint(environment.failed))
                .insert("missing_reports", Json::uint(environment.missing_reports))
                .insert("duration_s", int(environment.duration_s))
                .insert("recorded", float(environment.recorded));
            Json::Object(entry)
        })
        .collect();
    let mut entry = Object::new();
    entry
        .insert("sha", Json::string(&run.sha))
        .insert("path", Json::string(&run.path.display().to_string()))
        .insert("environments", Json::Array(environments))
        .insert("recorded", float(run.recorded))
        .insert("branch", optional(run.branch.as_deref()))
        .insert("subject", optional(run.subject.as_deref()))
        .insert("commit_date", optional(run.commit_date.as_deref()))
        .insert("cells", Json::uint(run.cells))
        .insert("failed", Json::uint(run.failed))
        .insert("duration_s", int(run.duration_s))
        .insert("result", run.result.as_str());
    Json::Object(entry)
}

fn pending_json(run: &PendingRun) -> Json {
    let targets = run
        .targets
        .iter()
        .map(|target| {
            let mut entry = Object::new();
            entry
                .insert("package", Json::string(&target.cell.package))
                .insert("environment", Json::string(&target.cell.environment))
                .insert("gate", Json::string(&target.cell.gate))
                .insert("inputs", Json::string(&target.inputs))
                .insert("acknowledged", Json::Bool(target.acknowledged));
            Json::Object(entry)
        })
        .collect();
    let mut entry = Object::new();
    entry
        .insert("bundle", Json::string(&run.bundle))
        .insert("path", Json::string(&run.path.display().to_string()))
        .insert("scope", Json::string(&run.scope))
        .insert("ref", Json::string(&run.reference))
        .insert("head", Json::string(&run.head.0))
        .insert("tree", Json::string(&run.tree.0))
        .insert("targets", Json::Array(targets));
    Json::Object(entry)
}

/// Python's `json.dumps(value, indent=2)`: members in stored order,
/// ASCII-escaped, `", "`-free item separators, `": "` after each key.
pub fn indented_text(value: &Json) -> String {
    let mut text = String::new();
    indented(&mut text, value, 0);
    text
}

fn indented(text: &mut String, value: &Json, depth: usize) {
    let pad = |text: &mut String, depth: usize| {
        text.push('\n');
        text.push_str(&"  ".repeat(depth));
    };
    match value {
        Json::Array(items) if !items.is_empty() => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                pad(text, depth + 1);
                indented(text, item, depth + 1);
            }
            pad(text, depth);
            text.push(']');
        }
        Json::Object(object) if !object.is_empty() => {
            text.push('{');
            for (index, (key, member)) in object.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                pad(text, depth + 1);
                text.push_str(&canonical(&Json::String(key.clone())));
                text.push_str(": ");
                indented(text, member, depth + 1);
            }
            pad(text, depth);
            text.push('}');
        }
        leaf => text.push_str(&canonical(leaf)),
    }
}

/// A `recorded` time as `YYYY-MM-DD HH:MM`, in UTC (the Python used the
/// host's local zone).
pub fn format_recorded(recorded: f64) -> String {
    let seconds = if recorded.is_finite() { recorded.floor() as i64 } else { 0 };
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let clock = seconds.rem_euclid(86_400);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}", clock / 3600, clock % 3600 / 60)
}

/// `format_duration`: `42s`, `10m`, `1h02m`.
pub fn format_duration(seconds: i64) -> String {
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else {
        format!("{}h{:02}m", seconds / 3600, seconds % 3600 / 60)
    }
}
