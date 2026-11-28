//! Stage public receipt inputs while retaining the private originals.

use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use crate::canonical::{Json, Object, load_strict};
use crate::contracts::{CARGO_REPORTS, MEMBER_LIMIT, ProofCell, ReportReadFailure, ReportReader};
use crate::error::EvidenceError;
use crate::keys::{CellKey, encode_segment};

use super::staged::{PublicCounts, project_public_junit, project_public_listing};
use crate::qualification::maintenance;

pub fn public_host(environment: &str) -> Object {
    let mut host = Object::new();
    let os = match environment {
        "macos-latest" => "macOS",
        "windows-latest" => "Windows",
        _ => "Linux",
    };
    host.insert("os", os).insert("kernel", "public-inbox")
        .insert("report_dir", "reports");
    host
}

pub struct PublicReports(pub PathBuf);

impl ReportReader for PublicReports {
    fn read(&self, directory: &str, report: &str) -> Result<Vec<u8>, ReportReadFailure> {
        let path = relative(&self.0, report).and_then(|path| read_member(&path));
        path.map_err(|error| ReportReadFailure { directory: directory.to_owned(), message: error.to_string() })
    }
}

fn relative(root: &Path, path: &str) -> Result<PathBuf, EvidenceError> {
    if path.split('/').any(|part| part.is_empty() || part == "." || part == ".."
        || !part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.')))
    {
        return Err(EvidenceError::InvalidInput(format!("the report path {path:?} is not a public relative path")));
    }
    match super::locate(root, path) {
        super::Located::Path(resolved) => Ok(resolved),
        super::Located::Unreadable(why) => Err(EvidenceError::InvalidInput(format!("public report {path:?} {why}"))),
    }
}

pub fn read_member(path: &Path) -> Result<Vec<u8>, EvidenceError> {
    let error = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
    let file = std::fs::File::open(path).map_err(error)?;
    let mut bytes = Vec::new();
    file.take((MEMBER_LIMIT + 1) as u64).read_to_end(&mut bytes).map_err(error)?;
    if bytes.len() > MEMBER_LIMIT {
        return Err(EvidenceError::InvalidInput(format!("{} exceeds the public member size bound", path.display())));
    }
    Ok(bytes)
}

/// The listings a hook submission binds in its manifest, by cell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PublicListings {
    /// Each complete Cargo cell's projected selected test listing.
    pub selected: BTreeMap<CellKey, Vec<u8>>,
    /// Each complete maintenance-bearing cell's staged case listing,
    /// unchanged. A version-1 submission names it in its manifest cell; a
    /// version-2 submission's attempt proof cites it instead.
    pub cases: BTreeMap<CellKey, Vec<u8>>,
}

pub fn listing_path(root: &Path, cell: &CellKey) -> Result<PathBuf, EvidenceError> {
    Ok(root.join("public-listings").join(encode_segment(&cell.gate)?)
        .join(format!("{}.json", encode_segment(&cell.package)?)))
}

/// Where a bundle keeps a cell's case listing for its inbox submission.
pub fn case_listing_path(root: &Path, cell: &CellKey) -> Result<PathBuf, EvidenceError> {
    Ok(root.join("public-case-listings").join(encode_segment(&cell.gate)?)
        .join(format!("{}.json", encode_segment(&cell.package)?)))
}

pub fn save_listings(root: &Path, listings: &PublicListings) -> Result<(), EvidenceError> {
    let selected = listings.selected.iter().map(|(cell, bytes)| (listing_path(root, cell), bytes));
    let cases = listings.cases.iter().map(|(cell, bytes)| (case_listing_path(root, cell), bytes));
    for (path, bytes) in selected.chain(cases) {
        let path = path?;
        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        let parent = path.parent().expect("bound listing parent");
        std::fs::create_dir_all(parent).map_err(unavailable)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(unavailable)?;
        staged.write_all(bytes).and_then(|()| staged.as_file().sync_all()).map_err(unavailable)?;
        match staged.persist_noclobber(&path) {
            Ok(_) => {}
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
                if read_member(&path)? != *bytes {
                    return Err(EvidenceError::Integrity(format!("{} holds different bound listing bytes", path.display())));
                }
            }
            Err(error) => return Err(unavailable(error.error)),
        }
    }
    Ok(())
}

pub fn load_listings(bundle: &crate::pending::PendingBundle) -> Result<PublicListings, EvidenceError> {
    let mut listings = PublicListings::default();
    for target in &bundle.manifest().targets {
        for (path, found) in [
            (listing_path(bundle.path(), &target.cell)?, &mut listings.selected),
            (case_listing_path(bundle.path(), &target.cell)?, &mut listings.cases),
        ] {
            if !found.contains_key(&target.cell)
                && path.try_exists().map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display())))?
            {
                found.insert(target.cell.clone(), read_member(&path)?);
            }
        }
    }
    Ok(listings)
}

pub fn write_member(path: &Path, bytes: &[u8]) -> Result<(), EvidenceError> {
    std::fs::create_dir_all(path.parent().expect("proof member parent"))
        .and_then(|()| std::fs::write(path, bytes))
        .map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display())))
}

/// Project a newly produced hook receipt and its reports before adapting it
/// to v3. Each complete Cargo cell must have the runner's selected test
/// listing. A maintenance-bearing cell's report is its staged case results,
/// which are copied unchanged with the case listing beside them (the bytes
/// a hosted producer uploads publicly); only a mixed cell, whose Cargo half
/// ran nextest, also has a test listing to project, and its nextest reports
/// ([`CARGO_REPORTS`]) are projected like any Cargo cell's. The returned
/// listings hold each projected selected listing and each copied case
/// listing, for the bundle to keep ([`save_listings`]).
///
/// The projection drops report entries that are not selected tests (a
/// nextest `@setup-script:` suite), so each projected cell's `counts`,
/// `failed_tests`, and `failure_detail_truncated` are recounted from its
/// public reports with [`PublicCounts`], the inbox's own tally; a mixed
/// cell's cases count once, read through its case listing. A
/// companion-only cell's reports are copied unchanged and keep their
/// counts. The private receipt is not changed.
///
/// # Errors
///
/// `InvalidInput` for a malformed receipt or report, a [`CARGO_REPORTS`]
/// that is not a non-empty list of strings, a mixed cell without its case
/// listing, and a failing cell whose public reports name no failing test
/// (only a dropped setup suite failed), which cannot be published.
pub fn project_hook(
    receipt: &Json, private: &Path, public: &Path,
) -> Result<(Json, PublicListings), EvidenceError> {
    let invalid = |what: &str| EvidenceError::InvalidInput(format!("hook public proof: missing or invalid {what}"));
    let mut receipt = receipt.as_object().ok_or_else(|| invalid("receipt"))?.clone();
    let text = |object: &Object, name: &str| -> Result<String, EvidenceError> {
        object.get(name).and_then(Json::as_str).map(str::to_owned).ok_or_else(|| invalid(name))
    };
    let environment = text(&receipt, "environment")?;
    let head = text(&receipt, "head")?;
    let cells = receipt.get("cells").and_then(Json::as_array).ok_or_else(|| invalid("cells"))?;
    let mut listings = PublicListings::default();
    let mut projected_cells = Vec::with_capacity(cells.len());
    for (index, cell) in cells.iter().enumerate() {
        let cell = cell.as_object().ok_or_else(|| invalid("cell"))?;
        if text(cell, "completion")? != "complete" {
            projected_cells.push(Json::Object(cell.clone()));
            continue;
        }
        let package = text(cell, "package")?;
        let gate = text(cell, "gate")?;
        let report = text(cell, "report")?;
        let coord = CellKey { package: package.clone(), environment: environment.clone(), gate: gate.clone() };
        let maintenance = maintenance::is_maintenance_report(&report);
        let mut tally = PublicCounts::default();
        if maintenance {
            let cases = maintenance::listing_path(&package, &gate);
            let results = read_member(&relative(private, &report)?)?;
            write_member(&relative(public, &report)?, &results)?;
            let case_source = relative(private, &cases)?;
            let case_listing = if case_source.is_file() {
                let bytes = read_member(&case_source)?;
                write_member(&relative(public, &cases)?, &bytes)?;
                listings.cases.insert(coord.clone(), bytes.clone());
                Some(bytes)
            } else {
                None
            };
            // A companion-only cell has no nextest listing; a mixed cell,
            // which names its nextest reports, needs one like any Cargo cell.
            if !cell.contains(CARGO_REPORTS) && !listing_path(private, &coord)?.is_file() {
                projected_cells.push(Json::Object(cell.clone()));
                continue;
            }
            let case_listing = case_listing.ok_or_else(|| EvidenceError::InvalidInput(format!(
                "hook public proof: the mixed cell {package}/{gate} has no case listing {cases} to count its case results"
            )))?;
            tally.add_cases(&maintenance::read_case_listing(&case_listing, &coord, &cases)?.read_results(&results, &report)?);
        }
        let listing = read_member(&listing_path(private, &coord)?)?;
        let metadata = load_strict(&listing, MEMBER_LIMIT).map_err(|error| EvidenceError::InvalidInput(error.to_string()))?;
        let target = text(metadata.as_object().ok_or_else(|| invalid("listing"))?, "target")?;
        let listing = project_public_listing(&listing, &ProofCell {
            package: package.clone(), gate: gate.clone(), environment: environment.clone(), head: head.clone(), target,
            producer_kind: "hook".to_owned(), run_id: None, attempt: None,
        })?;
        let junit = if maintenance { cargo_reports(cell, index)? } else { vec![report] };
        for report in junit {
            let xml = read_member(&relative(private, &report)?)?;
            let projected = project_public_junit(&xml, &listing, &package)?;
            tally.add_junit(&projected).ok_or_else(|| invalid("projected JUnit report"))?;
            write_member(&relative(public, &report)?, &projected)?;
        }
        projected_cells.push(Json::Object(recounted(cell, &tally, &package, &gate)?));
        listings.selected.insert(coord, listing);
    }
    receipt.insert("cells", Json::Array(projected_cells));
    receipt.insert("host", public_host(&environment));
    Ok((Json::Object(receipt), listings))
}

/// A maintenance-bearing cell's [`CARGO_REPORTS`]: none when absent (its
/// cell ran no nextest report), otherwise a non-empty list of report paths,
/// as `validate_receipt` requires of it.
fn cargo_reports(cell: &Object, index: usize) -> Result<Vec<String>, EvidenceError> {
    let at = format!("hook public proof: /cells/{index}/{CARGO_REPORTS}");
    let Some(items) = cell.get(CARGO_REPORTS) else {
        return Ok(Vec::new());
    };
    let items = items.as_array()
        .ok_or_else(|| EvidenceError::InvalidInput(format!("{at} must be a list of report paths")))?;
    if items.is_empty() {
        return Err(EvidenceError::InvalidInput(format!("{at} must name at least one report")));
    }
    items.iter().enumerate().map(|(position, item)| {
        item.as_str().filter(|path| !path.is_empty()).map(str::to_owned)
            .ok_or_else(|| EvidenceError::InvalidInput(format!("{at}/{position} must be a nonblank report path")))
    }).collect()
}

/// `cell` with the counts and failing names of `tally`, its public reports.
fn recounted(cell: &Object, tally: &PublicCounts, package: &str, gate: &str) -> Result<Object, EvidenceError> {
    let mut counts = Object::new();
    for (name, count) in ["total", "passed", "failed", "skipped", "errored"].into_iter().zip(tally.counts) {
        let count = u64::try_from(count).map_err(|_| {
            EvidenceError::InvalidInput(format!("hook public proof: the public reports of {package}/{gate} count {count} {name}"))
        })?;
        counts.insert(name, Json::uint(count));
    }
    let (failing, truncated) = tally.failing();
    if cell.get("outcome").and_then(Json::as_str) == Some("fail") && failing.is_empty() {
        return Err(EvidenceError::InvalidInput(format!(
            "hook public proof: {package}/{gate} failed, but its public reports name no failing test; only a private \
             report entry (a setup script) failed"
        )));
    }
    let mut cell = cell.without("failed_tests").without("failure_detail_truncated");
    cell.insert("counts", counts);
    if !failing.is_empty() {
        cell.insert("failed_tests", Json::Array(failing.iter().map(|name| Json::string(name)).collect()));
    }
    if truncated {
        cell.insert("failure_detail_truncated", Json::Bool(true));
    }
    Ok(cell)
}
