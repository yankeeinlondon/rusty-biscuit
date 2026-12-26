//! Stage public receipt inputs while retaining the private originals.

use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use crate::canonical::{Json, Object, load_strict};
use crate::contracts::{MEMBER_LIMIT, ProofCell, ReportReadFailure, ReportReader};
use crate::error::EvidenceError;
use crate::keys::{CellKey, encode_segment};

use super::staged::{project_public_junit, project_public_listing};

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

pub type PublicListings = BTreeMap<CellKey, Vec<u8>>;

pub fn listing_path(root: &Path, cell: &CellKey) -> Result<PathBuf, EvidenceError> {
    Ok(root.join("public-listings").join(encode_segment(&cell.gate)?)
        .join(format!("{}.json", encode_segment(&cell.package)?)))
}

pub fn save_listings(root: &Path, listings: &PublicListings) -> Result<(), EvidenceError> {
    for (cell, bytes) in listings {
        let path = listing_path(root, cell)?;
        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        let parent = path.parent().expect("selected listing parent");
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
    let mut listings = BTreeMap::new();
    for target in &bundle.manifest().targets {
        if listings.contains_key(&target.cell) {
            continue;
        }
        let path = listing_path(bundle.path(), &target.cell)?;
        if path.try_exists().map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display())))? {
            listings.insert(target.cell.clone(), read_member(&path)?);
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
/// to v3. Each complete cell must have the runner's selected test listing.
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
    let mut listings = BTreeMap::new();
    for cell in cells {
        let cell = cell.as_object().ok_or_else(|| invalid("cell"))?;
        if text(cell, "completion")? != "complete" {
            continue;
        }
        let package = text(cell, "package")?;
        let gate = text(cell, "gate")?;
        let report = text(cell, "report")?;
        let coord = CellKey { package: package.clone(), environment: environment.clone(), gate: gate.clone() };
        let listing = read_member(&listing_path(private, &coord)?)?;
        let metadata = load_strict(&listing, MEMBER_LIMIT).map_err(|error| EvidenceError::InvalidInput(error.to_string()))?;
        let target = text(metadata.as_object().ok_or_else(|| invalid("listing"))?, "target")?;
        let listing = project_public_listing(&listing, &ProofCell {
            package: package.clone(), gate, environment: environment.clone(), head: head.clone(), target,
            producer_kind: "hook".to_owned(), run_id: None, attempt: None,
        })?;
        let xml = read_member(&relative(private, &report)?)?;
        let projected = project_public_junit(&xml, &listing, &package)?;
        write_member(&relative(public, &report)?, &projected)?;
        listings.insert(coord, listing);
    }
    receipt.insert("host", public_host(&environment));
    Ok((Json::Object(receipt), listings))
}
