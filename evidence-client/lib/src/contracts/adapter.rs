//! The version-2 receipt to version-3 collection adapter:
//! `observation_notes.receipt_observations` followed by `collection_of`.
//!
//! Pure: report bytes come from an injected [`ReportReader`], so the adapter
//! never opens a path. Unlike the Python, which raises with the first
//! problem, a rejection lists every receipt problem (or every unreadable
//! report), and nothing is produced. [`adapt_receipt_retaining`], the note
//! import's path, instead keeps a cell whose report is gone (see
//! [`UNRETAINED_REPORT_SHA256`]).

use std::path::{Path, PathBuf};

use crate::canonical::{
    Json, Object, Problem, canonical, child_pointer, identity, index_pointer, observation_identity,
};

use super::original::{CARGO_REPORTS, COLLECTION_SCHEMA_VERSION, collection_problems, validate_receipt};
use super::proofs::MEMBER_LIMIT;

/// Why a report could not be read. `directory` is `report_dir` as the reader
/// expanded it, which the problem message names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportReadFailure {
    pub directory: String,
    pub message: String,
}

/// Reads a report the way Python's `Path(report_dir).expanduser() /
/// report_path` names it, on the host that retained it.
pub trait ReportReader {
    /// # Errors
    ///
    /// A [`ReportReadFailure`] when the report cannot be read.
    fn read(&self, report_dir: &str, report_path: &str) -> Result<Vec<u8>, ReportReadFailure>;
}

/// The local host's [`ReportReader`]. Report paths are joined, never
/// normalized or confined: an absolute report path replaces `report_dir` and
/// `..` walks out of it, exactly as the Python reads them, because a historic
/// receipt's paths name what its host retained.
#[derive(Debug, Clone)]
pub struct HostReportReader {
    home: PathBuf,
}

impl HostReportReader {
    /// A reader that expands `~` to `home`.
    pub fn new(home: impl Into<PathBuf>) -> Self {
        Self { home: home.into() }
    }

    /// `Path.expanduser`: only `~` alone or followed by a separator;
    /// `~user` is refused rather than guessed.
    fn expand(&self, directory: &str) -> Result<PathBuf, ReportReadFailure> {
        let Some(rest) = directory.strip_prefix('~') else {
            return Ok(PathBuf::from(directory));
        };
        let separated = rest.starts_with('/') || (cfg!(windows) && rest.starts_with('\\'));
        if !rest.is_empty() && !separated {
            return Err(ReportReadFailure {
                directory: directory.to_owned(),
                message: "cannot expand another user's home directory".to_owned(),
            });
        }
        let rest = rest.trim_start_matches(['/', '\\']);
        Ok(if rest.is_empty() {
            self.home.clone()
        } else {
            self.home.join(rest)
        })
    }
}

impl ReportReader for HostReportReader {
    fn read(&self, report_dir: &str, report_path: &str) -> Result<Vec<u8>, ReportReadFailure> {
        let directory = self.expand(report_dir)?;
        let failure = |message: String| ReportReadFailure {
            directory: directory.display().to_string(),
            message,
        };
        let path = directory.join(Path::new(report_path));
        let length = std::fs::metadata(&path)
            .map_err(|error| failure(error.to_string()))?
            .len();
        if length > MEMBER_LIMIT as u64 {
            return Err(failure(format!(
                "{length} bytes is over the {MEMBER_LIMIT}-byte member limit"
            )));
        }
        std::fs::read(&path).map_err(|error| failure(error.to_string()))
    }
}

/// The non-default arguments of `receipt_observations`. The default is the
/// hook path.
#[derive(Debug, Clone)]
pub struct AdapterOptions {
    /// `producer.kind`.
    pub kind: String,
    /// Carried onto every observation; a hook observation takes none.
    pub proof: Option<Object>,
    /// Feature arguments for every cell; overrides `package_features`.
    pub features: String,
    /// Feature arguments by package, as a hook receipt's differ per cell.
    pub package_features: Vec<(String, String)>,
    pub run_id: String,
}

impl Default for AdapterOptions {
    fn default() -> Self {
        Self {
            kind: "hook".to_owned(),
            proof: None,
            features: String::new(),
            package_features: Vec::new(),
            run_id: String::new(),
        }
    }
}

/// A receipt as the version-3 collection it adapts to.
#[derive(Debug, Clone, PartialEq)]
pub struct AdaptedReceipt {
    pub collection: Json,
    /// The collection's canonical text, its original bytes.
    pub canonical: String,
    pub collection_id: String,
    /// In collection order (sorted by ID).
    pub observation_ids: Vec<String>,
}

/// The digest an observation adapted by [`adapt_receipt_retaining`] cites
/// for a completed cell's report that its host no longer retains, with a
/// length of 0. A version-2 receipt never recorded report digests, so the
/// real one is unknowable; no bytes hash to this one, so the reference is
/// always unavailable and the observation can never prove a pass, while
/// its cell (outcome, counts, failed tests) is kept byte for byte.
pub const UNRETAINED_REPORT_SHA256: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// Adapts a version-2 receipt along the hook path.
///
/// # Errors
///
/// Every receipt problem; otherwise every unreadable report (code
/// `report-unavailable`, at `/cells/{i}/report` or
/// `/cells/{i}/cargo_reports`); otherwise every problem the
/// resulting collection would have, located on the receipt.
pub fn adapt_receipt(
    receipt: &Json,
    reader: &dyn ReportReader,
) -> Result<AdaptedReceipt, Vec<Problem>> {
    adapt_receipt_with(receipt, reader, &AdapterOptions::default())
}

/// [`adapt_receipt`] for a historic receipt: a completed cell whose report
/// cannot be read is still adapted, citing its report path with
/// [`UNRETAINED_REPORT_SHA256`], so its failure stays history and its pass
/// stays unproved. A receipt whose every report is readable adapts to
/// exactly what [`adapt_receipt`] returns.
///
/// # Errors
///
/// Every receipt problem; otherwise every problem the resulting collection
/// would have, located on the receipt.
pub fn adapt_receipt_retaining(
    receipt: &Json,
    reader: &dyn ReportReader,
) -> Result<AdaptedReceipt, Vec<Problem>> {
    adapt(receipt, reader, &AdapterOptions::default(), true)
}

/// [`adapt_receipt`] with `receipt_observations`'s other arguments.
///
/// # Errors
///
/// As [`adapt_receipt`].
pub fn adapt_receipt_with(
    receipt: &Json,
    reader: &dyn ReportReader,
    options: &AdapterOptions,
) -> Result<AdaptedReceipt, Vec<Problem>> {
    adapt(receipt, reader, options, false)
}

fn adapt(
    receipt: &Json,
    reader: &dyn ReportReader,
    options: &AdapterOptions,
    retain_unreadable: bool,
) -> Result<AdaptedReceipt, Vec<Problem>> {
    let invalid = validate_receipt(receipt);
    if !invalid.is_empty() {
        return Err(invalid);
    }
    let document = receipt.as_object().expect("a valid receipt is an object");
    let host = document
        .get("host")
        .and_then(Json::as_object)
        .expect("a valid receipt has a host");
    let Some(report_dir) = host.get("report_dir").and_then(Json::as_str) else {
        // `validate_receipt` never types host values; Python's `Path()` then raises.
        return Err(vec![Problem::coded(
            "/host/report_dir",
            "malformed-receipt: receipt host report_dir must be a string to locate its reports"
                .to_owned(),
        )]);
    };
    let cells = document
        .get("cells")
        .and_then(Json::as_array)
        .expect("a valid receipt has cells");
    let member = |name: &str| document.get(name).cloned().unwrap_or(Json::Null);

    let mut unreadable = Vec::new();
    let mut built: Vec<(Object, usize)> = Vec::new();
    for (index, cell) in cells.iter().enumerate() {
        let cell_object = cell.as_object().expect("a valid receipt cell is an object");
        let mut reports = Vec::new();
        let mut unreadable_cell = false;
        if cell_object.get("completion").and_then(Json::as_str) == Some("complete") {
            let report = cell_object
                .get("report")
                .and_then(Json::as_str)
                .unwrap_or_default();
            // A mixed cell cites its nextest reports before its case
            // results, in the order a hosted mixed observation does.
            let cargo = cell_object
                .get(CARGO_REPORTS)
                .and_then(Json::as_array)
                .unwrap_or_default();
            for (path, field) in cargo
                .iter()
                .filter_map(Json::as_str)
                .map(|path| (path, CARGO_REPORTS))
                .chain([(report, "report")])
            {
                match reader.read(report_dir, path) {
                    Err(_) if retain_unreadable => {
                        let mut reference = Object::new();
                        reference
                            .insert("path", path)
                            .insert("sha256", UNRETAINED_REPORT_SHA256)
                            .insert("bytes", Json::uint(0))
                            .insert("store", "host-dir");
                        reports.push(Json::Object(reference));
                    }
                    Err(failure) => {
                        unreadable.push(Problem::new(
                            "report-unavailable",
                            &child_pointer(&index_pointer("/cells", index), field),
                            format!(
                                "{} does not retain {path}: {}",
                                failure.directory, failure.message
                            ),
                        ));
                        unreadable_cell = true;
                    }
                    Ok(content) => {
                        let mut reference = Object::new();
                        reference
                            .insert("path", path)
                            .insert(
                                "sha256",
                                Json::string(&biscuit_hash::sha256_hash_bytes(&content)),
                            )
                            .insert("bytes", Json::uint(content.len() as u64))
                            .insert("store", "host-dir");
                        reports.push(Json::Object(reference));
                    }
                }
            }
        }
        if unreadable_cell {
            continue;
        }
        let mut producer = Object::new();
        producer
            .insert("kind", Json::string(&options.kind))
            .insert("host", host.clone());
        if !options.run_id.is_empty() {
            producer.insert("run_id", Json::string(&options.run_id));
        }
        let mut body = Object::new();
        body.insert("producer", producer)
            .insert("base", member("base"))
            .insert("scope_identity", member("scope_identity"))
            .insert("completion", member("completion"))
            .insert("cell", Json::Object(cell_object.without(CARGO_REPORTS)))
            .insert("reports", Json::Array(reports));
        if let Some(proof) = &options.proof {
            body.insert("proof", proof.clone());
        }
        let package = cell_object
            .get("package")
            .and_then(Json::as_str)
            .unwrap_or_default();
        let features = if options.features.is_empty() {
            options
                .package_features
                .iter()
                .find(|(name, _)| name == package)
                .map_or("", |(_, features)| features)
        } else {
            &options.features
        };
        if !features.is_empty() {
            body.insert("features", features);
        }
        let mut observation = Object::new();
        observation.insert("observation_id", Json::string(&observation_identity(&body)));
        for (key, value) in body.iter() {
            observation.insert(key.as_str().unwrap_or_default(), value.clone());
        }
        built.push((observation, index));
    }
    if !unreadable.is_empty() {
        return Err(unreadable);
    }

    let id_of = |observation: &Object| {
        observation
            .get("observation_id")
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    built.sort_by_key(|(observation, _)| id_of(observation));
    let observation_ids: Vec<String> = built
        .iter()
        .map(|(observation, _)| id_of(observation))
        .collect();
    let origins: Vec<usize> = built.iter().map(|(_, origin)| *origin).collect();
    let mut collection = Object::new();
    collection
        .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
        .insert("environment", member("environment"))
        .insert("head", member("head"))
        .insert("tree", member("tree"))
        .insert(
            "observations",
            Json::Array(
                built
                    .into_iter()
                    .map(|(observation, _)| Json::Object(observation))
                    .collect(),
            ),
        );
    let collection = Json::Object(collection);
    let (problems, _) = collection_problems(&collection);
    if !problems.is_empty() {
        return Err(problems
            .into_iter()
            .map(|found| Problem {
                pointer: receipt_pointer(&found.pointer, &origins),
                ..found
            })
            .collect());
    }
    let text = canonical(&collection);
    Ok(AdaptedReceipt {
        collection_id: identity(&text),
        canonical: text,
        collection,
        observation_ids,
    })
}

/// A collection pointer re-expressed against the receipt value the
/// observation copied (its cell otherwise).
fn receipt_pointer(pointer: &str, origins: &[usize]) -> String {
    if pointer == "/observations" {
        return "/cells".to_owned();
    }
    let Some(rest) = pointer.strip_prefix("/observations/") else {
        return String::new();
    };
    let (index, rest) = rest
        .split_once('/')
        .map_or((rest, ""), |(index, rest)| (index, rest));
    let Some(&origin) = index
        .parse::<usize>()
        .ok()
        .and_then(|index| origins.get(index))
    else {
        return String::new();
    };
    let rest = if rest.is_empty() {
        String::new()
    } else {
        format!("/{rest}")
    };
    let cell = index_pointer("/cells", origin);
    let within = |prefix: &str| rest == prefix || rest.starts_with(&format!("{prefix}/"));
    if within("/cell") {
        return format!("{cell}{}", &rest["/cell".len()..]);
    }
    if within("/producer/host") {
        return format!("/host{}", &rest["/producer/host".len()..]);
    }
    for copied in ["/base", "/scope_identity", "/completion"] {
        if within(copied) {
            return copied.to_owned();
        }
    }
    cell
}
