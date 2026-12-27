//! The capture session document (`capture_session` version 1): what
//! `capture begin` bound before launch, written once into private staging
//! and read back by `capture finish`.
//!
//! It is local, private state and never published, so it is not part of the
//! compatibility table. Its identity is the SHA-256 of its canonical bytes,
//! which `begin` returns and `finish` must be given: a session file that
//! changed after `begin` no longer has that identity and is refused. Field
//! rules are in `evidence-client/docs/recording.md#the-session-document`.

use std::collections::BTreeMap;

use crate::canonical::{Json, Object, Problem, canonical, child_pointer, load_strict};
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, CheckOutcome, CheckoutChecks, DocumentError, ENVIRONMENTS, ExecutionMode,
    FILTER_KINDS, Fields, FilterKind, GATES, Isolation, OPERATING_SYSTEMS, array, git_object, nested, one_of, sha256,
    sorted_strings, string, TestFilter,
};
use crate::keys::CellKey;

pub const SESSION_KIND: &str = "capture_session";
pub const SESSION_VERSION: u64 = 1;

/// The facts about the executing host a proof's platform records, apart
/// from the target, which is the runner's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPlatform {
    /// One of [`OPERATING_SYSTEMS`].
    pub os: String,
    pub wsl2: bool,
    /// Rust's spelling (`x86_64`, `aarch64`), which the plan's
    /// `build.runtime.arch` uses.
    pub architecture: String,
}

impl HostPlatform {
    /// A platform from discovered facts, with the architecture spelled the
    /// way the plan spells it.
    ///
    /// # Errors
    ///
    /// `Unavailable` for an operating system a proof cannot name, WSL2 on
    /// another OS than Linux, or an empty architecture.
    pub fn new(os: &str, wsl2: bool, architecture: &str) -> Result<Self, crate::EvidenceError> {
        let architecture = match architecture.trim() {
            "arm64" | "aarch64" => "aarch64",
            "amd64" | "x64" | "x86_64" => "x86_64",
            other => other,
        };
        if !OPERATING_SYSTEMS.contains(&os) || (wsl2 && os != "linux") || architecture.is_empty() {
            return Err(crate::EvidenceError::Unavailable(format!(
                "this host ({os}, wsl2 {wsl2}, architecture {architecture:?}) is not one a capture can describe"
            )));
        }
        Ok(Self { os: os.to_owned(), wsl2, architecture: architecture.to_owned() })
    }
}

/// Why a capture cannot earn reuse, known before launch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmokeCode {
    /// A before check did not pass.
    DirtyCheckout,
    /// [`Isolation::Shared`]: matching status checks are not isolation.
    SharedCheckout,
    /// A checkout claimed as a private snapshot is not a linked worktree.
    IsolationUnavailable,
    /// A cell's filter is not exactly its planner-narrowed filter.
    FilterMismatch,
    /// Cargo feature arguments other than the plan's.
    FeatureOverride,
    /// A native run of a test cell on an archive-only environment.
    NativeOnArchiveOnly,
    /// The plan establishes no execution contract for the environment.
    ContractUnknown,
    /// The host's OS, WSL2 status, or architecture is not the environment's.
    HostMismatch,
}

const SMOKE_CODES: &[&str] = &[
    "dirty-checkout",
    "shared-checkout",
    "isolation-unavailable",
    "filter-mismatch",
    "feature-override",
    "native-on-archive-only",
    "contract-unknown",
    "host-mismatch",
];

impl SmokeCode {
    const ALL: [Self; 8] = [
        Self::DirtyCheckout,
        Self::SharedCheckout,
        Self::IsolationUnavailable,
        Self::FilterMismatch,
        Self::FeatureOverride,
        Self::NativeOnArchiveOnly,
        Self::ContractUnknown,
        Self::HostMismatch,
    ];

    pub fn as_str(self) -> &'static str {
        SMOKE_CODES[self as usize]
    }

    fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|code| code.as_str() == text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmokeReason {
    pub code: SmokeCode,
    pub detail: String,
}

impl std::fmt::Display for SmokeReason {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code.as_str(), self.detail)
    }
}

/// What `capture begin` bound. Lists are sorted and unique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionDocument {
    /// SHA-256 of the plan bytes, a private copy of which sits beside it.
    pub plan_sha256: String,
    /// The plan's head, and its tree.
    pub head: String,
    pub tree: String,
    /// Every selected cell; all of one environment, the one the run executes
    /// on. One the plan does not hold is bound to the cell of another
    /// environment it may satisfy ([`Plan::satisfied_by`]).
    ///
    /// [`Plan::satisfied_by`]: crate::qualification::Plan::satisfied_by
    pub cells: Vec<CellKey>,
    pub mode: ExecutionMode,
    /// The test filter each selected cell's run applied, by cell; a cell
    /// absent from it ran its whole tier. Every key is one of `cells`.
    pub filters: BTreeMap<CellKey, TestFilter>,
    /// Cargo feature arguments overriding the plan's (`""` is the default
    /// features); absent when the plan's are used.
    pub features: Option<String>,
    /// Observation IDs this attempt retries, chosen before launch.
    pub predecessors: Vec<String>,
    pub isolation: Isolation,
    /// The absolute checkout directory. Private: never part of a proof.
    pub checkout: String,
    /// Paths relative to the checkout where ignored build output is expected.
    pub outputs: Vec<String>,
    pub before: CheckoutChecks,
    pub host: HostPlatform,
    /// Empty for a capture that can earn reuse.
    pub smoke: Vec<SmokeReason>,
}

const CHECK_NAMES: [&str; 6] = ["head", "tree", "index", "tracked", "untracked", "ignored"];
const CHECK_OUTCOMES: &[&str] = &["pass", "fail", "unchecked"];
const ISOLATIONS: &[&str] = &["private-snapshot", "disposable-checkout", "shared"];
const MODES: &[&str] = &["native", "archive"];

fn check_outcomes(checks: &CheckoutChecks) -> [CheckOutcome; 6] {
    [checks.head, checks.tree, checks.index, checks.tracked, checks.untracked, checks.ignored]
}

fn strings(items: &[String]) -> Json {
    Json::Array(items.iter().map(|item| Json::string(item)).collect())
}

/// A string that may be empty (feature arguments).
fn text(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    value.as_str().map(str::to_owned).ok_or_else(|| {
        vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} must be a string"))]
    })
}

fn boolean(value: &Json, pointer: &str) -> Result<bool, Vec<Problem>> {
    value.as_bool().ok_or_else(|| {
        vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} must be true or false"))]
    })
}

impl SessionDocument {
    /// The test filter `cell`'s run applied; `None` for its whole tier.
    pub fn filter(&self, cell: &CellKey) -> Option<&TestFilter> {
        self.filters.get(cell)
    }

    /// The one filter every cell ran, when they share one. Such a session
    /// is written in the top-level form, byte for byte what every earlier
    /// writer wrote, so a single-cell producer's session (hosted, rig) and
    /// a pinned reader of it are unaffected by per-cell selections.
    fn shared_filter(&self) -> Option<&TestFilter> {
        let first = self.filter(self.cells.first()?)?;
        self.cells.iter().all(|cell| self.filter(cell) == Some(first)).then_some(first)
    }

    /// Canonical text; its SHA-256 is the session identity.
    pub fn to_canonical(&self) -> String {
        let shared = self.shared_filter();
        let mut cells = Vec::new();
        for cell in &self.cells {
            let mut object = Object::new();
            object
                .insert("package", Json::string(&cell.package))
                .insert("environment", Json::string(&cell.environment))
                .insert("gate", Json::string(&cell.gate));
            if shared.is_none()
                && let Some(filter) = self.filter(cell)
            {
                write_filter(&mut object, filter);
            }
            cells.push(Json::Object(object));
        }
        let mut before = Object::new();
        for (name, outcome) in CHECK_NAMES.iter().zip(check_outcomes(&self.before)) {
            before.insert(name, outcome.as_str());
        }
        let mut host = Object::new();
        host.insert("os", Json::string(&self.host.os))
            .insert("wsl2", Json::Bool(self.host.wsl2))
            .insert("architecture", Json::string(&self.host.architecture));
        let smoke = self
            .smoke
            .iter()
            .map(|reason| {
                let mut object = Object::new();
                object.insert("code", reason.code.as_str()).insert("detail", Json::string(&reason.detail));
                Json::Object(object)
            })
            .collect();
        let mut object = Object::new();
        object
            .insert("kind", SESSION_KIND)
            .insert("schema_version", Json::uint(SESSION_VERSION))
            .insert("plan_sha256", Json::string(&self.plan_sha256))
            .insert("head", Json::string(&self.head))
            .insert("tree", Json::string(&self.tree))
            .insert("cells", Json::Array(cells))
            .insert("mode", self.mode.as_str())
            .insert("predecessors", strings(&self.predecessors))
            .insert("isolation", self.isolation.as_str())
            .insert("checkout", Json::string(&self.checkout))
            .insert("outputs", strings(&self.outputs))
            .insert("before", before)
            .insert("host", host)
            .insert("smoke", Json::Array(smoke));
        if let Some(filter) = shared {
            write_filter(&mut object, filter);
        }
        if let Some(features) = &self.features {
            object.insert("features", Json::string(features));
        }
        canonical(&Json::Object(object))
    }

    /// Loads a session strictly: duplicate keys, trailing content, unknown
    /// fields, `null`, and a missing load-bearing field are all refused.
    ///
    /// # Errors
    ///
    /// `Incompatible` for another `schema_version`; otherwise every located
    /// problem.
    pub fn load(bytes: &[u8]) -> Result<Self, DocumentError> {
        let value = load_strict(bytes, CONTROL_DOCUMENT_LIMIT).map_err(|found| DocumentError::Invalid(vec![found]))?;
        let mut fields = Fields::new(&value, "", SESSION_KIND).map_err(DocumentError::Invalid)?;
        fields.required("kind", one_of(&[SESSION_KIND]));
        let version = fields.required("schema_version", |value, pointer| {
            value.as_u64().ok_or_else(|| {
                vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} must be an integer"))]
            })
        });
        if let Some(found) = version
            && found != SESSION_VERSION
        {
            return Err(DocumentError::Incompatible {
                kind: SESSION_KIND.to_owned(),
                found: found.to_string(),
                supported: SESSION_VERSION as u32,
            });
        }
        let document = read_body(&mut fields);
        fields.finish()?;
        let document = document.ok_or_else(|| DocumentError::Invalid(Vec::new()))?;
        let problems = document.invariants();
        if problems.is_empty() { Ok(document) } else { Err(DocumentError::Invalid(problems)) }
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut push = |name: &str, detail: &str| {
            let at = child_pointer("", name);
            problems.push(Problem::new("invalid-field", &at, format!("invalid-field: {at} {detail}")));
        };
        if self.cells.is_empty() || self.cells.windows(2).any(|pair| pair[0] >= pair[1]) {
            push("cells", "must be a non-empty list sorted by package, environment, and gate, without duplicates");
        }
        if self.cells.iter().any(|cell| cell.environment != self.cells[0].environment) {
            push("cells", "must all be of one environment");
        }
        if self.filters.keys().any(|cell| !self.cells.contains(cell)) {
            push("cells", "must hold every cell a filter names");
        }
        if self.host.wsl2 && self.host.os != "linux" {
            push("host", "is WSL2 only on linux");
        }
        if self.smoke.windows(2).any(|pair| pair[0] >= pair[1]) {
            push("smoke", "must be sorted by code and detail, without duplicates");
        }
        problems
    }
}

/// A filter as a session spells it: `filter`, and `filter_kind` where the
/// kind is not `test-input`.
fn write_filter(object: &mut Object, filter: &TestFilter) {
    object.insert("filter", Json::string(&filter.expression));
    if let Some(kind) = filter.written_kind() {
        object.insert("filter_kind", kind);
    }
}

/// The outer `None` means a problem was recorded.
fn read_filter(fields: &mut Fields<'_>) -> Option<Option<TestFilter>> {
    let filter = fields.optional("filter", string)?;
    let kind = fields.optional("filter_kind", one_of(FILTER_KINDS))?;
    if filter.is_none() && kind.is_some() {
        fields.problem("filter_kind", "invalid-field", "is present only beside a filter");
        return None;
    }
    let kind = kind.and_then(|kind| FilterKind::parse(&kind)).unwrap_or(FilterKind::TestInput);
    Some(filter.map(|filter| TestFilter::new(kind, filter)))
}

/// A selected cell and its own filter, present only when the cells' filters
/// differ.
fn read_cell(value: &Json, pointer: &str) -> Result<(CellKey, Option<TestFilter>), Vec<Problem>> {
    nested(value, pointer, "cell", |fields| {
        let package = fields.required("package", string);
        let environment = fields.required("environment", one_of(ENVIRONMENTS));
        let gate = fields.required("gate", one_of(GATES));
        let filter = read_filter(fields);
        Some((CellKey { package: package?, environment: environment?, gate: gate? }, filter?))
    })
}

fn read_checks(value: &Json, pointer: &str) -> Result<CheckoutChecks, Vec<Problem>> {
    nested(value, pointer, "checkout checks", |fields| {
        let mut outcomes = [CheckOutcome::Unchecked; 6];
        let mut complete = true;
        for (slot, name) in outcomes.iter_mut().zip(CHECK_NAMES) {
            match fields.required(name, one_of(CHECK_OUTCOMES)).as_deref() {
                Some("pass") => *slot = CheckOutcome::Pass,
                Some("fail") => *slot = CheckOutcome::Fail,
                Some(_) => *slot = CheckOutcome::Unchecked,
                None => complete = false,
            }
        }
        let [head, tree, index, tracked, untracked, ignored] = outcomes;
        complete.then_some(CheckoutChecks { head, tree, index, tracked, untracked, ignored })
    })
}

fn read_host(value: &Json, pointer: &str) -> Result<HostPlatform, Vec<Problem>> {
    nested(value, pointer, "host", |fields| {
        let os = fields.required("os", one_of(OPERATING_SYSTEMS));
        let wsl2 = fields.required("wsl2", boolean);
        let architecture = fields.required("architecture", string);
        Some(HostPlatform { os: os?, wsl2: wsl2?, architecture: architecture? })
    })
}

fn read_smoke(value: &Json, pointer: &str) -> Result<SmokeReason, Vec<Problem>> {
    nested(value, pointer, "smoke reason", |fields| {
        let code = fields.required("code", one_of(SMOKE_CODES));
        let detail = fields.required("detail", string);
        Some(SmokeReason { code: SmokeCode::parse(&code?)?, detail: detail? })
    })
}

fn read_body(fields: &mut Fields<'_>) -> Option<SessionDocument> {
    let plan_sha256 = fields.required("plan_sha256", sha256);
    let head = fields.required("head", git_object);
    let tree = fields.required("tree", git_object);
    let cells = fields.required("cells", |value, pointer| array(value, pointer, read_cell));
    let mode = fields.required("mode", one_of(MODES));
    let filter = read_filter(fields);
    let features = fields.optional("features", text);
    let predecessors = fields.required("predecessors", |value, pointer| {
        let ids = sorted_strings(value, pointer)?;
        array(value, pointer, sha256)?;
        Ok(ids)
    });
    let isolation = fields.required("isolation", one_of(ISOLATIONS));
    let checkout = fields.required("checkout", string);
    let outputs = fields.required("outputs", sorted_strings);
    let before = fields.required("before", read_checks);
    let host = fields.required("host", read_host);
    let smoke = fields.required("smoke", |value, pointer| array(value, pointer, read_smoke));
    let selected: Vec<(CellKey, Option<TestFilter>)> = cells?;
    let filter: Option<TestFilter> = filter?;
    let per_cell = selected.iter().any(|(_, own)| own.is_some());
    if per_cell && (filter.is_some() || selected.iter().all(|(_, own)| own == &selected[0].1)) {
        // One form per selection: a shared filter is only ever top level,
        // so a session has exactly one canonical spelling.
        fields.problem(
            "cells",
            "invalid-field",
            "must carry a per-cell filter only when the cells' filters differ, and never beside a top-level filter",
        );
        return None;
    }
    let filters = selected
        .iter()
        .filter_map(|(cell, own)| own.clone().or_else(|| filter.clone()).map(|filter| (cell.clone(), filter)))
        .collect();
    Some(SessionDocument {
        plan_sha256: plan_sha256?,
        head: head?,
        tree: tree?,
        cells: selected.into_iter().map(|(cell, _)| cell).collect(),
        mode: if mode? == "archive" { ExecutionMode::Archive } else { ExecutionMode::Native },
        filters,
        features: features?,
        predecessors: predecessors?,
        isolation: match isolation?.as_str() {
            "private-snapshot" => Isolation::PrivateSnapshot,
            "disposable-checkout" => Isolation::DisposableCheckout,
            _ => Isolation::Shared,
        },
        checkout: checkout?,
        outputs: outputs?,
        before: before?,
        host: host?,
        smoke: smoke?,
    })
}
