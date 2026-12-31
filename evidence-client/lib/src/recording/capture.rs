//! Capture at the runner: one attempt bound before launch and recorded with
//! its attempt proofs after it.
//!
//! [`begin`] validates an immutable selection against the plan, checks the
//! checkout, reads the host's facts, and writes a session document into a
//! private staging directory it creates. Its [`Session::preflight`] lines say
//! which cells run, in which mode, and whether the attempt can earn reuse or
//! is smoke, and why. [`finish`] re-reads that exact session, checks the
//! checkout again, copies every report the run cites into staging once,
//! records the run canonically from those copies, and associates an
//! [`AttemptProof`] with each original observation ID.
//!
//! Proofs are truthful: every smoke reason is a recorded fact (a failed
//! check, a shared checkout, a cell's filter, features, or mode the run used)
//! that the verifier refuses, so a smoke attempt never admits a pass. An
//! attempt that did not complete records its after checks as `unchecked`,
//! because nothing ran through to a completion that could be checked.
//!
//! [`ProofWrites`] keeps writers on the previous generation by default:
//! `Legacy` stages exactly what [`super::record_with_commands`] stages
//! today; `AttemptProof` stages version-2 cell records carrying the proofs.
//! See `evidence-client/docs/recording.md#capturing-a-run`.

mod checkout;
mod session;

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use async_trait::async_trait;

pub use checkout::{CheckoutFacts, CheckoutInspector, GitCheckout, Snapshot, evaluate as evaluate_checkout, snapshot};
pub use session::{HostPlatform, SESSION_KIND, SESSION_VERSION, SessionDocument, SmokeCode, SmokeReason};

use crate::canonical::{Json, Object, canonical, identity, load_strict};
use crate::client::LocalBytes;
use crate::config::{create_private_directory, restrict_to_owner};
use crate::contracts::{
    ArchiveProof, Attachment, AttemptProof, Availability, BlobRef, BuildSettings, COLLECTION_SCHEMA_VERSION,
    COLLECTION_SIZE_LIMIT, COMMAND_GATES, CellRecord, CheckOutcome, CheckoutChecks, CheckoutProof,
    CommandObservation, CompanionActivity, CoverageProof, Document, ExecutionMode, ExecutionProof, FilterKind,
    Isolation, MEMBER_LIMIT, OriginalContext, Platform, ProofBinding, ReferenceKind, Selection, SupplementalRef, TestFilter, Tools,
    parse_collection,
};
use crate::contracts::spell;
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, RepositoryContext, Scope};
use crate::pending::{BundleTarget, MemberRef, PendingBundle, PendingManifest, PendingStore, SourceContext};
use crate::qualification::maintenance;
use crate::qualification::{CoverageMode, PLAN_SIZE_LIMIT, Plan, ProofFile, feature_list};

use super::{
    CommandEvidence, NativeFiles, PlannedCollection, RecordingRequest, RetryChain, TestOutcome, planned_collection,
    record_carrying, test_outcome,
};

/// The session document's file in staging.
pub const SESSION_FILE: &str = "session.json";
/// The private copy of the plan the session binds.
pub const PLAN_FILE: &str = "plan.json";
/// Validated copies of every member the run cites, at their relative paths.
const MEMBERS_DIR: &str = "members";
/// A pending store private to the capture, where version-1 records are
/// staged before they are upgraded; never replayed.
const SCRATCH_DIR: &str = "scratch";

/// The executing host's facts; production reads them with `sniff`, tests
/// inject them.
pub trait HostFacts {
    /// # Errors
    ///
    /// `Unavailable` when the host cannot be described.
    fn platform(&self) -> Result<HostPlatform, EvidenceError>;
}

/// Which generation a finished capture writes. Until the trusted pin and
/// authority enable the proof generation, writers stay on `Legacy`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProofWrites {
    /// Version-1 cell records with no proof, byte for byte as recording
    /// stages them without capture.
    #[default]
    Legacy,
    /// Version-2 cell records whose `attempt_proofs` hold the capture's
    /// proofs.
    AttemptProof,
}

/// What [`begin`] binds. Nothing is read from the current directory.
#[derive(Debug, Clone)]
pub struct BeginRequest {
    /// The resolved plan's bytes, exactly as the run reads them.
    pub plan: Vec<u8>,
    /// The cells the run executes; all of one environment, unless
    /// `native_environment` says where they run.
    pub cells: Vec<CellKey>,
    /// The environment the run executes on. A selected cell of another one
    /// is a `test-input` cell this run may satisfy there, admitted only when
    /// the plan has no cell of its own for the package and gate here.
    pub native_environment: Option<String>,
    pub mode: ExecutionMode,
    /// The absolute top level of the checkout the run reads.
    pub checkout: PathBuf,
    pub isolation: Isolation,
    /// Observation IDs this attempt retries, chosen before launch.
    pub predecessors: Vec<String>,
    /// The test filter the run applies to each cell, by cell; a cell absent
    /// from it runs its whole tier. Each cell's own entry is what its proof
    /// records, so a run of several differently narrowed cells binds each
    /// one's actual selection.
    pub filters: BTreeMap<CellKey, String>,
    /// Cargo feature arguments overriding the plan's, if any.
    pub features: Option<String>,
    /// Checkout-relative directories where ignored build output is
    /// expected, such as `target`.
    pub outputs: Vec<String>,
    /// An absolute directory that does not exist yet, outside the
    /// checkout; created owner-only.
    pub staging: PathBuf,
}

/// A bound capture: its session document, read back by its identity.
#[derive(Debug, Clone)]
pub struct Session {
    id: String,
    staging: PathBuf,
    document: SessionDocument,
    plan: Plan,
}

fn invalid(message: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(message.into())
}

fn disk(path: &Path, error: std::io::Error) -> EvidenceError {
    EvidenceError::Unavailable(format!("{}: {error}", path.display()))
}

/// `<parent>/<name>`, or the first unused `<name>-<n>` beside it.
fn fresh_directory(parent: &Path, name: &str) -> PathBuf {
    let numbered = (2..).map(|count: u32| parent.join(format!("{name}-{count}")));
    std::iter::once(parent.join(name)).chain(numbered).find(|path| path.symlink_metadata().is_err()).expect("an unused name")
}

/// Writes a new owner-only file.
fn write_private(path: &Path, bytes: &[u8]) -> Result<(), EvidenceError> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path).map_err(|error| disk(path, error))?;
    restrict_to_owner(path)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(|error| disk(path, error))
}

/// A relative path of plain components, with `/` separators.
fn plain_relative(text: &str) -> Option<String> {
    let path = Path::new(text);
    let parts: Option<Vec<&str>> = path
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect();
    parts.filter(|parts| !parts.is_empty()).map(|parts| parts.join("/"))
}

fn plan_head(plan: &Json) -> Option<String> {
    let head = plan.as_object()?.get("head")?.as_str()?;
    (head.len() == 40 && head.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))).then(|| head.to_owned())
}

fn unchecked() -> CheckoutChecks {
    let unchecked = CheckOutcome::Unchecked;
    CheckoutChecks { head: unchecked, tree: unchecked, index: unchecked, tracked: unchecked, untracked: unchecked, ignored: unchecked }
}

fn spell_cell(cell: &CellKey) -> String {
    format!("{}/{}/{}", cell.package, cell.environment, cell.gate)
}

/// The cell a run of `cell` on `native` records, which is `cell` itself
/// unless it names another environment's.
///
/// # Errors
///
/// `InvalidInput` for a cell the plan does not hold, or one another
/// environment's run cannot satisfy.
fn ran_as(plan: &Plan, cell: &CellKey, native: Option<&str>) -> Result<CellKey, EvidenceError> {
    let label = spell_cell(cell);
    let planned = plan.cell(cell).ok_or_else(|| invalid(format!("{label} is not a cell of the plan")))?;
    let Some(native) = native.filter(|native| *native != cell.environment) else {
        return Ok(cell.clone());
    };
    let ran = CellKey { environment: native.to_owned(), ..cell.clone() };
    if plan.cell(&ran).is_some() {
        return Err(invalid(format!("the plan has {} itself, so a run on {native} is of that cell and not {label}", spell_cell(&ran))));
    }
    if !planned.admits_run_on(native) {
        return Err(invalid(format!("{label} is not a cell a run on {native} can satisfy, so that run is no evidence of it; only a test-input cell without maintenance checks and a lint the plan marks eligible there are")));
    }
    Ok(ran)
}

/// Validates `request`, checks the checkout and host, and writes the
/// session into a new private staging directory. Smoke is not an error: a
/// session that cannot earn reuse is returned with its reasons.
///
/// # Errors
///
/// `InvalidInput`, before anything is written, for an invalid plan or a
/// selection it does not hold, cells of several environments, an archive
/// run of `lint` or `check` or with a feature override, an empty filter or
/// one for a cell not selected, a malformed predecessor or output path, a
/// staging directory that exists or lies in the checkout, or a checkout
/// that is not a Git top level or does not hold the plan head. `Unavailable` when Git or the host cannot answer.
pub fn begin(
    request: &BeginRequest,
    inspector: &dyn CheckoutInspector,
    host: &dyn HostFacts,
) -> Result<Session, EvidenceError> {
    let plan_value = load_strict(&request.plan, PLAN_SIZE_LIMIT).map_err(|problem| invalid(format!("the plan: {problem}")))?;
    let plan = Plan::from_value(&plan_value, "the plan")?;
    let head = plan_head(&plan_value).ok_or_else(|| invalid("the plan names no head (a 40-digit commit at /head)"))?;

    let native = request.native_environment.as_deref();
    let mut cells = request.cells.iter().map(|cell| ran_as(&plan, cell, native)).collect::<Result<Vec<_>, _>>()?;
    cells.sort();
    cells.dedup();
    let Some(first) = cells.first() else {
        return Err(invalid("a capture selects at least one cell"));
    };
    let environment = first.environment.clone();
    for cell in &cells {
        if cell.environment != environment {
            return Err(invalid(format!(
                "a capture runs on one environment, and the selection names {environment} and {}",
                cell.environment
            )));
        }
    }
    if request.mode == ExecutionMode::Archive {
        if let Some(cell) = cells.iter().find(|cell| COMMAND_GATES.contains(&cell.gate.as_str())) {
            return Err(invalid(format!("{} compiles natively; an archive run cannot execute it", spell_cell(cell))));
        }
        if request.features.is_some() {
            return Err(invalid("an archive run executes the archive's features; a feature override needs native mode"));
        }
    }
    let mut predecessors = request.predecessors.clone();
    if let Some(bad) = predecessors.iter().find(|id| id.len() != 64 || !id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))) {
        return Err(invalid(format!("the retry predecessor {bad:?} is not an observation ID")));
    }
    predecessors.sort();
    predecessors.dedup();
    if request.filters.values().any(|filter| filter.trim().is_empty()) {
        return Err(invalid("an empty test filter selects nothing; omit it for the whole tier"));
    }
    let mut filters = BTreeMap::new();
    for (cell, expression) in &request.filters {
        let cell = ran_as(&plan, cell, native)?;
        // The run states only its expression. Its kind is the planned
        // cell's; a run of any other expression earns no reuse, whatever
        // its kind.
        let kind = plan
            .satisfied_by(&cell)
            .and_then(|planned| planned.test_filter.as_ref())
            .map_or(FilterKind::TestCode, |planned| planned.kind);
        filters.insert(cell, TestFilter::new(kind, expression));
    }
    if let Some(cell) = filters.keys().find(|cell| !cells.contains(cell)) {
        return Err(invalid(format!("the filter for {} names a cell the capture does not select", spell_cell(cell))));
    }
    let mut outputs = Vec::new();
    for output in &request.outputs {
        let Some(relative) = plain_relative(output) else {
            return Err(invalid(format!(
                "the declared output {output:?} must be a directory inside the checkout, named by plain relative components"
            )));
        };
        outputs.push(relative);
    }
    outputs.sort();
    outputs.dedup();
    let checkout = &request.checkout;
    if !checkout.is_absolute() || !checkout.is_dir() {
        return Err(invalid(format!("the checkout {} is not an absolute directory", checkout.display())));
    }
    let Some(checkout_text) = checkout.to_str() else {
        return Err(invalid(format!("the checkout {} is not a Unicode path", checkout.display())));
    };
    let staging = &request.staging;
    let parent = staging.parent().filter(|_| staging.is_absolute());
    let Some(parent) = parent else {
        return Err(invalid(format!("the staging directory {} is not absolute", staging.display())));
    };
    if staging.exists() || !parent.is_dir() {
        return Err(invalid(format!(
            "the staging directory {} must not exist yet, and its parent must",
            staging.display()
        )));
    }
    if let (Ok(parent), Ok(checkout)) = (std::fs::canonicalize(parent), std::fs::canonicalize(checkout))
        && parent.starts_with(&checkout)
    {
        return Err(invalid(format!(
            "the staging directory {} lies inside the checkout, where it would be an untracked input",
            staging.display()
        )));
    }

    let platform = host.platform()?;
    let facts = inspector.inspect(checkout, &ObjectId(head.clone()))?;
    let Some(tree) = facts.expected_tree.clone() else {
        return Err(invalid(format!("the checkout's repository does not hold the plan head {head}")));
    };
    let (before, failures) = checkout::evaluate(&facts, &ObjectId(head.clone()), &outputs);

    let mut smoke = Vec::new();
    let mut reason = |code, detail: String| smoke.push(SmokeReason { code, detail });
    if !before.all_pass() {
        reason(SmokeCode::DirtyCheckout, failures.join("; "));
    }
    match request.isolation {
        Isolation::Shared => reason(
            SmokeCode::SharedCheckout,
            "a shared checkout is not isolation, whatever its checks say".to_owned(),
        ),
        Isolation::PrivateSnapshot if !facts.linked => reason(
            SmokeCode::IsolationUnavailable,
            "the checkout named as a private snapshot is not a linked worktree".to_owned(),
        ),
        _ => {}
    }
    for cell in &cells {
        let Some(planned) = plan.satisfied_by(cell) else { continue };
        let selected = filters.get(cell);
        if selected != planned.test_filter.as_ref() {
            reason(
                SmokeCode::FilterMismatch,
                format!("{} selects {}, and the run selects {}", spell_cell(cell), spell(planned.test_filter.as_ref()), spell(selected)),
            );
        }
        if let Some(features) = &request.features {
            let planned_features = plan.planned_features(planned);
            if feature_list(features) != feature_list(planned_features) {
                reason(
                    SmokeCode::FeatureOverride,
                    format!("{} builds features {planned_features:?}, and the run builds {features:?}", spell_cell(cell)),
                );
            }
        }
    }
    match plan.execution_contract(&environment) {
        Err(why) => reason(SmokeCode::ContractUnknown, why),
        Ok(contract) => {
            let companions_only = |cell: &CellKey| plan.cell(cell).is_some_and(|planned| planned.companions_only);
            let test_cell = cells
                .iter()
                .find(|cell| CoverageMode::required(&cell.gate, contract.archive_only, companions_only(cell)) == CoverageMode::Archive);
            if let (ExecutionMode::Native, Some(cell)) = (request.mode, test_cell) {
                reason(
                    SmokeCode::NativeOnArchiveOnly,
                    format!("{} runs only a verified archive, and this run is native", spell_cell(cell)),
                );
            }
            if (platform.os.as_str(), platform.wsl2, platform.architecture.as_str())
                != (contract.os.as_str(), contract.wsl2, contract.architecture.as_str())
            {
                let wsl2 = |wsl2: bool| if wsl2 { " (WSL2)" } else { "" };
                reason(
                    SmokeCode::HostMismatch,
                    format!(
                        "this host is {}{} {}, and {environment} is {}{} {}",
                        platform.os,
                        wsl2(platform.wsl2),
                        platform.architecture,
                        contract.os,
                        wsl2(contract.wsl2),
                        contract.architecture
                    ),
                );
            }
        }
    }
    smoke.sort();
    smoke.dedup();

    let document = SessionDocument {
        plan_sha256: biscuit_hash::sha256_hash_bytes(&request.plan),
        head,
        tree: tree.0,
        cells,
        mode: request.mode,
        filters,
        features: request.features.clone(),
        predecessors,
        isolation: request.isolation,
        checkout: checkout_text.to_owned(),
        outputs,
        before,
        host: platform,
        smoke,
    };
    let text = document.to_canonical();
    create_private_directory(staging)?;
    write_private(&staging.join(PLAN_FILE), &request.plan)?;
    write_private(&staging.join(SESSION_FILE), text.as_bytes())?;
    Ok(Session { id: identity(&text), staging: staging.clone(), document, plan })
}

impl Session {
    /// Reads back the session `id` names from `staging`, and its plan.
    ///
    /// # Errors
    ///
    /// `InvalidInput` when the session or plan file is missing, is not the
    /// one bound (its digest differs), or does not validate.
    pub fn open(staging: &Path, id: &str) -> Result<Self, EvidenceError> {
        let read = |name: &str| {
            let path = staging.join(name);
            std::fs::read(&path).map_err(|error| invalid(format!("{}: {error}", path.display())))
        };
        let bytes = read(SESSION_FILE)?;
        if biscuit_hash::sha256_hash_bytes(&bytes) != id {
            return Err(invalid(format!(
                "the capture session in {} is not session {id}: it changed after capture begin",
                staging.display()
            )));
        }
        let document = SessionDocument::load(&bytes).map_err(|error| error.into_input_error("the capture session"))?;
        let plan_bytes = read(PLAN_FILE)?;
        if biscuit_hash::sha256_hash_bytes(&plan_bytes) != document.plan_sha256 {
            return Err(invalid("the capture's plan copy is not the plan its session binds"));
        }
        let plan = Plan::from_bytes(&plan_bytes, "the capture's plan")?;
        Ok(Self { id: id.to_owned(), staging: staging.to_path_buf(), document, plan })
    }

    /// The SHA-256 of the session document's bytes; `finish` needs it.
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn staging(&self) -> &Path {
        &self.staging
    }

    pub fn document(&self) -> &SessionDocument {
        &self.document
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Whether nothing known before launch keeps the attempt from earning
    /// reuse. `finish` can still find the checkout changed.
    pub fn reusable(&self) -> bool {
        self.document.smoke.is_empty()
    }

    /// What a runner prints before launch: the cells, the mode, and
    /// `reusable` or one `smoke:` line per reason.
    pub fn preflight(&self) -> Vec<String> {
        let cells: Vec<String> = self.document.cells.iter().map(spell_cell).collect();
        let mut lines = vec![format!("capture: cells {}", cells.join(", ")), format!("capture: mode {}", self.document.mode.as_str())];
        if self.reusable() {
            lines.push("capture: reusable".to_owned());
        }
        lines.extend(self.document.smoke.iter().map(|reason| format!("capture: smoke: {reason}")));
        lines
    }
}

/// How the run ended, as its runner saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptOutcome {
    Completed,
    Failed,
    Cancelled,
}

/// The build settings and target the run actually used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActualBuild {
    /// The target triple of the binaries that ran.
    pub target: String,
    pub profile: String,
    /// Effective compiler flags, in the order passed.
    pub flags: Vec<String>,
    /// [`cargo_config_identity`] of the effective Cargo configuration.
    pub config_sha256: String,
    pub linker: String,
}

/// The identity a proof records for a Cargo configuration list: the
/// SHA-256 of its canonical JSON, as the plan's environment contract
/// computes it from `build.cargo_config`.
///
/// # Errors
///
/// `InvalidInput` when `list` is not a JSON list.
pub fn cargo_config_identity(list: &Json) -> Result<String, EvidenceError> {
    if list.as_array().is_none() {
        return Err(invalid("the Cargo configuration must be a JSON list"));
    }
    Ok(identity(&canonical(list)))
}

fn build_settings(build: &ActualBuild) -> BuildSettings {
    BuildSettings {
        profile: build.profile.clone(),
        features: Vec::new(),
        flags: build.flags.clone(),
        config_sha256: build.config_sha256.clone(),
        linker: build.linker.clone(),
    }
}

/// One companion activity of one selected cell and the reports proving it,
/// relative to the run root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionOutcome {
    pub package: String,
    pub gate: String,
    pub name: String,
    /// `pass` or `fail`.
    pub outcome: String,
    pub reports: Vec<String>,
}

/// One `lint` or `check` command observation, whose status and completion
/// references resolve under the run root, and the exact argv it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCapture {
    pub observation: Vec<u8>,
    pub argv: Vec<String>,
    /// The build settings this command ran with, when they are not the
    /// request's: one capture that ran tests and a lint built each with its
    /// own profile and flags.
    pub build: Option<ActualBuild>,
}

/// What [`finish`] records.
#[derive(Debug, Clone)]
pub struct FinishRequest {
    pub staging: PathBuf,
    /// The identity [`begin`] returned.
    pub session: String,
    pub context: RepositoryContext,
    pub scope: Scope,
    /// The full source ref (`refs/heads/…`) the scope was derived from.
    pub reference: String,
    /// The version-3 collection the run wrote; `None` for a commands-only
    /// run.
    pub collection: Option<Vec<u8>>,
    pub commands: Vec<CommandCapture>,
    /// The absolute directory the run's relative references resolve in.
    pub run_root: PathBuf,
    pub outcome: AttemptOutcome,
    /// `nextest` is required when a collection is recorded.
    pub tools: Tools,
    pub build: ActualBuild,
    /// Required in archive mode, refused in native mode.
    pub archive: Option<ArchiveProof>,
    pub companions: Vec<CompanionOutcome>,
    pub writes: ProofWrites,
    /// The recorded chain of each bound predecessor the collection carries
    /// beside this run's observations ([`super::recorded_retry_chain`]). A
    /// carried observation is recorded as it was stored: it gets no new
    /// proof and none of its bytes are read from the run root.
    pub retried: Vec<RetryChain>,
}

/// A finished capture.
#[derive(Debug)]
pub struct Finished {
    pub bundle: PendingBundle,
    /// The recorded test outcome, never `Passed` for an attempt that did not
    /// complete. It describes the whole run, results outside the plan
    /// included.
    pub test: TestOutcome,
    /// The cells the run has results for and the plan does not, sorted. The
    /// bundle holds nothing of them, and they do not affect `reusable`.
    pub outside_plan: Vec<CellKey>,
    /// Whether the session was reusable, the attempt completed, every after
    /// check passed, and every observation got a proof of every planned
    /// activity.
    pub reusable: bool,
    pub smoke: Vec<SmokeReason>,
    /// The after checks as the proofs record them.
    pub after: CheckoutChecks,
    /// What the after inspection found wrong, whatever was recorded.
    pub after_failures: Vec<String>,
    /// Each observation's proof, by original ID; staged only under
    /// [`ProofWrites::AttemptProof`].
    pub proofs: BTreeMap<String, AttemptProof>,
    /// Observations that got no proof, or whose proof lacks a planned
    /// companion activity, and why.
    pub unproved: Vec<String>,
    pub writes: ProofWrites,
}

/// A public run-root member a local activity cites: `(name, bytes)`.
pub type RunMember = (String, Vec<u8>);

/// A lint or check a host ran inside a capture session, as [`finish`]
/// records it: the public command observation and the bytes it cites,
/// which the caller writes into the run root under their names first.
#[derive(Debug, Clone)]
pub struct LocalCommand {
    pub capture: CommandCapture,
    /// `(run-root name, bytes)` of the public status and, for a pass, the
    /// public completion record.
    pub members: Vec<RunMember>,
}

/// The command observation of `cell`, which `session` bound and this host
/// ran: its run is the capture session itself
/// ([`super::staged::LOCAL_COMMAND_WORKFLOW`], the session ID, attempt 1),
/// its invocation the plan cell's, its outcome the status's `result`, and
/// its artifacts the public projections of `status` and `completion`
/// (`completion.py`'s record, written with that run ID and attempt). It is
/// the form the public inbox admits, so its ID is final.
///
/// The invocation names the companion suites `completion` lists, so a run
/// that skipped one does not claim it. A lint standing for another
/// environment's cell keeps the environment it ran on and names none.
///
/// # Errors
///
/// `InvalidInput` for a cell the session did not bind or that is not a
/// lint or check, a status whose `result` is neither `success` nor
/// `failure` (unfinished work proves nothing), or artifacts the projection
/// refuses; as the gate-input identity for an unreadable head.
#[allow(clippy::too_many_arguments)]
pub async fn local_command(
    session: &Session,
    context: &RepositoryContext,
    git: &dyn GitObjects,
    cell: &CellKey,
    status: &[u8],
    completion: Option<&[u8]>,
    argv: Vec<String>,
    build: Option<ActualBuild>,
) -> Result<LocalCommand, EvidenceError> {
    use crate::contracts::{ArtifactRef, CommandObservationBody, CommandRun};
    use crate::hosted::{COMPLETION_FILE, STATUS_FILE, command_body, completion_artifact, status_artifact};

    let document = session.document();
    if !COMMAND_GATES.contains(&cell.gate.as_str()) || !document.cells.contains(cell) {
        return Err(invalid(format!("{} is not a lint or check cell this capture bound", spell_cell(cell))));
    }
    let satisfied =
        session.plan.satisfied_by(cell).ok_or_else(|| invalid(format!("{} is not a cell of the plan", spell_cell(cell))))?;
    let mut planned = satisfied.clone();
    if satisfied.cell != *cell {
        planned.companions.clear();
        planned.cell = cell.clone();
    }
    if let Some(completion) = completion {
        let ran = completed_companions(completion).map_err(|problem| invalid(format!("the completion of {}: {problem}", spell_cell(cell))))?;
        planned.companions.retain(|companion| ran.contains(&companion.name));
    }
    let result = load_strict(status, MEMBER_LIMIT)
        .map_err(|problem| invalid(format!("the status of {}: {problem}", spell_cell(cell))))?
        .as_object()
        .and_then(|status| status.get("result"))
        .and_then(Json::as_str)
        .map(str::to_owned);
    let outcome = match result.as_deref() {
        Some("success") => "pass",
        Some("failure") => "fail",
        _ => return Err(invalid(format!("the status of {} records neither a success nor a failure", spell_cell(cell)))),
    };
    let artifact = |reference: String, bytes: &[u8]| ArtifactRef {
        reference,
        sha256: biscuit_hash::sha256_hash_bytes(bytes),
        bytes: bytes.len() as u64,
    };
    let run = CommandRun { workflow: super::staged::LOCAL_COMMAND_WORKFLOW.to_owned(), run_id: session.id.clone(), attempt: 1 };
    let body: CommandObservationBody = command_body(
        git,
        context,
        &session.plan,
        &planned,
        &document.head,
        &document.tree,
        run,
        outcome,
        artifact(format!("{}/{STATUS_FILE}", status_artifact(&cell.package, &cell.gate, &cell.environment)), status),
        completion.map(|bytes| artifact(format!("{}/{COMPLETION_FILE}", completion_artifact(&cell.package, &cell.gate, &cell.environment)), bytes)),
    )
    .await?;
    let original = CommandObservation::new(body).map_err(|error| error.into_input_error("the command observation"))?;
    let public = super::staged::project_public_command(&original, status, completion)?;
    let body = public.observation.body();
    let mut members = vec![(body.status.reference.clone(), public.status.clone())];
    if let Some((reference, bytes)) = body.completion.as_ref().zip(public.completion.as_ref()) {
        members.push((reference.reference.clone(), bytes.clone()));
    }
    Ok(LocalCommand {
        capture: CommandCapture { observation: public.observation.canonical().into_bytes(), argv, build },
        members,
    })
}

/// The companion suites a completion record lists; absent is none.
fn completed_companions(completion: &[u8]) -> Result<BTreeSet<String>, String> {
    let record = load_strict(completion, MEMBER_LIMIT).map_err(|problem| problem.to_string())?;
    let Some(listed) = record.as_object().ok_or("must be an object")?.get("companions") else {
        return Ok(BTreeSet::new());
    };
    let names = listed.as_array().and_then(|names| names.iter().map(|name| name.as_str().map(str::to_owned)).collect());
    names.ok_or_else(|| "/companions: must be a list of strings".to_owned())
}

/// The companion activities of `cell` that `results` (the document
/// `companion_suites.py --out` writes) records for the cell's planned
/// suites, each citing the cell's public companion record, and that record
/// as `(run-root name, bytes)` for the caller to place in the run root. A
/// planned suite the results do not record gets no activity, so it stays
/// unproved.
///
/// # Errors
///
/// `InvalidInput` when `results` is not a companion results document
/// ([`super::staged::project_public_companions`]) or the session does not
/// bind `cell`.
pub fn local_companions(
    session: &Session,
    cell: &CellKey,
    results: &[u8],
) -> Result<(Vec<CompanionOutcome>, RunMember), EvidenceError> {
    if !session.document.cells.contains(cell) {
        return Err(invalid(format!("{} is not a cell this capture bound", spell_cell(cell))));
    }
    let record = super::staged::project_public_companions(results)?;
    let name = super::staged::companion_record_name(&cell.package, &cell.gate, &cell.environment);
    let recorded = load_strict(&record, MEMBER_LIMIT).map_err(|problem| invalid(problem.to_string()))?;
    let planned = session.plan.satisfied_by(cell).map(|planned| planned.companions.as_slice()).unwrap_or_default();
    let outcomes = planned
        .iter()
        .filter_map(|companion| {
            let outcome = recorded.as_object()?.get(&companion.name)?.as_object()?.get("outcome")?.as_str()?;
            Some(CompanionOutcome {
                package: cell.package.clone(),
                gate: cell.gate.clone(),
                name: companion.name.clone(),
                outcome: if outcome == "success" { "pass" } else { "fail" }.to_owned(),
                reports: vec![name.clone()],
            })
        })
        .collect();
    Ok((outcomes, (name, record)))
}

/// [`local_companions`] for the results documents a local or rig producer
/// staged at `results`, with one public companion record of them all written
/// into `run_root`, where its activities cite it. A producer stages ordinary
/// suites and maintenance attachments apart; a cell may have both. No staged
/// document is no activity: the cell's planned suites then stay unproved.
///
/// # Errors
///
/// What [`local_companions`] refuses, `InvalidInput` when two documents
/// record one suite, and `Unavailable` when a document exists but cannot be
/// read or the record cannot be written.
pub fn staged_companions(
    session: &Session,
    cell: &CellKey,
    results: &[PathBuf],
    run_root: &Path,
) -> Result<Vec<CompanionOutcome>, EvidenceError> {
    let mut suites = Object::new();
    for path in results {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(disk(path, error)),
        };
        let document = load_strict(&bytes, MEMBER_LIMIT).map_err(|problem| invalid(format!("companion results: {problem}")))?;
        let recorded = document.as_object().ok_or_else(|| invalid("companion results: must be an object of suite results"))?;
        for (suite, result) in recorded.sorted() {
            let suite = suite.to_string_lossy();
            if suites.contains(&suite) {
                return Err(invalid(format!("companion results: suite {suite} of {} is recorded twice", spell_cell(cell))));
            }
            suites.insert(&suite, result.clone());
        }
    }
    if suites.is_empty() {
        return Ok(Vec::new());
    }
    let (outcomes, (name, record)) = local_companions(session, cell, canonical(&Json::Object(suites)).as_bytes())?;
    let path = run_root.join(&name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| disk(parent, error))?;
    }
    std::fs::write(&path, record).map_err(|error| disk(&path, error))?;
    Ok(outcomes)
}

/// [`LocalBytes`] that reads only under the capture's validated copies, so
/// recording never reads a report path the run could still change.
struct ValidatedCopies<'a>(&'a Path);

#[async_trait]
impl LocalBytes for ValidatedCopies<'_> {
    async fn read(&self, path: &Path, limit: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        if !path.starts_with(self.0) {
            return Ok(None);
        }
        NativeFiles.read(path, limit).await
    }
}

/// Copies each run-root reference once into `members`, validating the copy
/// against the bytes read. A reference that is not a plain relative path
/// or has no file is not copied, and so is unavailable to recording.
async fn copy_members(
    references: &BTreeSet<String>,
    run_root: &Path,
    members: &Path,
    local: &dyn LocalBytes,
) -> Result<BTreeMap<String, Vec<u8>>, EvidenceError> {
    create_private_directory(members)?;
    let mut copies = BTreeMap::new();
    for reference in references {
        let Some(relative) = plain_relative(reference).filter(|relative| relative == reference) else {
            continue;
        };
        let Some(bytes) = local.read(&run_root.join(&relative), MEMBER_LIMIT as u64).await? else {
            continue;
        };
        let copy = members.join(&relative);
        if let Some(parent) = copy.parent() {
            create_private_directory(parent)?;
        }
        write_private(&copy, &bytes)?;
        let copied = std::fs::read(&copy).map_err(|error| disk(&copy, error))?;
        if copied != bytes {
            return Err(EvidenceError::Integrity(format!("the staged copy {} differs from what was read", copy.display())));
        }
        copies.insert(relative, copied);
    }
    Ok(copies)
}

fn supplemental(name: &str, bytes: &[u8]) -> SupplementalRef {
    let blob = BlobRef::of(bytes);
    SupplementalRef { name: name.to_owned(), sha256: blob.sha256, bytes: blob.bytes }
}

/// The parts of a proof every observation of this capture shares.
struct ProofParts<'a> {
    session: &'a SessionDocument,
    checkout: CheckoutProof,
    execution: ExecutionProof,
    copies: &'a BTreeMap<String, Vec<u8>>,
    companions: &'a [CompanionOutcome],
}

impl ProofParts<'_> {
    fn execution_with(&self, features: Vec<String>, nextest: bool) -> ExecutionProof {
        let mut execution = self.execution.clone();
        if let Some(build) = execution.build.as_mut() {
            build.features = features;
        }
        if !nextest {
            execution.tools.nextest = None;
        }
        execution
    }

    /// The toolchain-free execution of a companion-only cell: it built and
    /// ran no Rust and consumed no archive, whatever the rest of the capture
    /// did, so it records the host and the runner tools alone.
    fn toolchain_free(&self) -> ExecutionProof {
        let platform = &self.execution.platform;
        ExecutionProof {
            mode: ExecutionMode::Native,
            platform: Platform { target: None, ..platform.clone() },
            tools: Tools { rust: None, nextest: None, others: self.execution.tools.others.clone() },
            build: None,
            archive: None,
        }
    }

    /// The cell's companion activities and the references they cite, or why
    /// one cannot be proved.
    fn companions(&self, cell: &CellKey, references: &mut Vec<SupplementalRef>, unproved: &mut Vec<String>) -> Vec<CompanionActivity> {
        let mut activities = Vec::new();
        for companion in self.companions.iter().filter(|companion| companion.package == cell.package && companion.gate == cell.gate) {
            let mut names = Vec::new();
            for report in &companion.reports {
                match self.copies.get(report) {
                    Some(bytes) => {
                        references.push(supplemental(report, bytes));
                        names.push(report.clone());
                    }
                    None => unproved.push(format!(
                        "companion {} of {} cites {report}, which the run root does not hold",
                        companion.name,
                        spell_cell(cell)
                    )),
                }
            }
            names.sort();
            names.dedup();
            if names.len() == companion.reports.len() {
                activities.push(CompanionActivity { name: companion.name.clone(), outcome: companion.outcome.clone(), references: names });
            }
        }
        activities.sort_by(|left, right| left.name.cmp(&right.name));
        activities
    }
}

fn sorted_unique(mut references: Vec<SupplementalRef>) -> Vec<SupplementalRef> {
    references.sort_by(|left, right| left.name.cmp(&right.name));
    references.dedup_by(|left, right| left.name == right.name);
    references
}

/// Re-reads the bound session, checks the checkout again, and records the
/// run from validated copies, with an attempt proof per original
/// observation ID. Failed, cancelled, and incomplete attempts are recorded
/// too; none of them can prove a pass. A test result of a cell the plan does
/// not hold is not recorded, and is named in [`Finished::outside_plan`]; one
/// of a planned cell the session did not bind is refused.
///
/// A session may be finished again, for example with its commands alone
/// after its tests were refused: each call copies the bytes it reads into a
/// directory of its own.
///
/// # Errors
///
/// `InvalidInput` for a session that changed or does not exist; an
/// archive proof in native mode or none in archive mode; no collection and
/// no command; a collection without a nextest version; an observation of a
/// cell, head, tree, or environment the session did not bind, or retrying
/// an observation it did not name; a carried chain of a predecessor the
/// session did not bind, or of another head or tree; a test observation that
/// retries a carried observation other than a bound predecessor; a command
/// observation that retries one outside its own run; a companion of an
/// unselected cell; or anything [`super::record_with_commands`] refuses. `Unavailable` for a disk
/// failure. Staging is left in place on every path.
pub async fn finish(
    request: &FinishRequest,
    inspector: &dyn CheckoutInspector,
    git: &dyn GitObjects,
    local: &dyn LocalBytes,
    pending: &PendingStore,
) -> Result<Finished, EvidenceError> {
    let session = Session::open(&request.staging, &request.session)?;
    let document = &session.document;
    let environment = document.cells[0].environment.clone();
    let selected = |package: &str, gate: &str| {
        document.cells.iter().any(|cell| cell.package == package && cell.gate == gate)
    };

    if !request.run_root.is_absolute() {
        return Err(invalid(format!("the run root {} is not absolute", request.run_root.display())));
    }
    match (document.mode, &request.archive) {
        (ExecutionMode::Archive, None) => return Err(invalid("an archive capture needs the archive's build key, digest, and verdict")),
        (ExecutionMode::Native, Some(_)) => return Err(invalid("a native capture consumed no archive; omit the archive verdict")),
        _ => {}
    }
    if request.collection.is_none() && request.commands.is_empty() {
        return Err(invalid("capture finish needs the run's collection, a command observation, or both"));
    }
    let mut companion_names = BTreeSet::new();
    for companion in &request.companions {
        if !selected(&companion.package, &companion.gate) {
            return Err(invalid(format!(
                "companion {} belongs to {}/{}, which the capture did not select",
                companion.name, companion.package, companion.gate
            )));
        }
        if companion.name.is_empty() || !matches!(companion.outcome.as_str(), "pass" | "fail") || companion.reports.is_empty() {
            return Err(invalid(format!("companion {:?} needs a name, an outcome of pass or fail, and its reports", companion.name)));
        }
        if !companion_names.insert((&companion.package, &companion.gate, &companion.name)) {
            return Err(invalid(format!("companion {} is given twice for {}/{}", companion.name, companion.package, companion.gate)));
        }
        if let Some(report) = companion.reports.iter().find(|report| plain_relative(report).as_deref() != Some(report.as_str())) {
            return Err(invalid(format!("the companion report {report:?} is not a plain path relative to the run root")));
        }
    }

    let head = ObjectId(document.head.clone());
    let (inspected, after_failures) = match inspector.inspect(Path::new(&document.checkout), &head) {
        Ok(facts) => checkout::evaluate(&facts, &head, &document.outputs),
        Err(error) => (unchecked(), vec![format!("the checkout could not be inspected after the run: {error}")]),
    };
    let completed = request.outcome == AttemptOutcome::Completed;
    let after = if completed { inspected } else { unchecked() };

    let collection = match &request.collection {
        Some(bytes) => bytes.clone(),
        None => {
            let mut object = Object::new();
            object
                .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
                .insert("environment", Json::string(&environment))
                .insert("head", Json::string(&document.head))
                .insert("tree", Json::string(&document.tree))
                .insert("observations", Json::Array(Vec::new()));
            canonical(&Json::Object(object)).into_bytes()
        }
    };
    let parsed = parse_collection(&collection, COLLECTION_SIZE_LIMIT).map_err(|problems| {
        let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
        invalid(format!("the collection: {}", joined.join("; ")))
    })?;
    if parsed.environment() != environment || parsed.head() != document.head || parsed.tree() != document.tree {
        return Err(invalid(format!(
            "the collection is of {} at head {} and tree {}, and the capture bound {environment} at head {} and tree {}",
            parsed.environment(),
            parsed.head(),
            parsed.tree(),
            document.head,
            document.tree
        )));
    }
    let ran = test_outcome(&parsed);
    let PlannedCollection { bytes: collection, parsed, outside: outside_plan } =
        planned_collection(&session.plan, collection, parsed)?;
    let mut carried = BTreeSet::new();
    for chain in &request.retried {
        if document.predecessors.binary_search(&chain.predecessor().to_owned()).is_err() {
            return Err(invalid(format!(
                "the capture carries the recorded chain of {}, which it did not bind before launch",
                chain.predecessor()
            )));
        }
        if (chain.cell().environment.as_str(), chain.head(), chain.tree()) != (environment.as_str(), document.head.as_str(), document.tree.as_str()) {
            return Err(invalid(format!(
                "the carried chain of {} is of {} at head {}, and the capture bound {environment} at head {}",
                chain.predecessor(),
                chain.cell().environment,
                chain.head(),
                document.head
            )));
        }
        carried.extend(chain.observations().iter().map(|observation| observation.id()));
    }
    // This run's own observations; a carried one was recorded by its own run.
    let tested: BTreeSet<&str> = parsed.observation_ids().filter(|id| !carried.contains(id)).collect();
    // A companion-only cell's Bash suites are its whole work: its proof is
    // toolchain-free and cites the case listing the runner staged.
    let companion_only = |package: &str, gate: &str| {
        let cell = CellKey { package: package.to_owned(), environment: environment.clone(), gate: gate.to_owned() };
        session.plan.satisfied_by(&cell).is_some_and(|planned| planned.companions_only && planned.maintenance_bearing())
    };
    // Every maintenance-bearing cell's proof cites its case listing, which
    // names the suites and cases its case results may hold.
    let maintenance_bearing = |package: &str, gate: &str| {
        let cell = CellKey { package: package.to_owned(), environment: environment.clone(), gate: gate.to_owned() };
        session.plan.satisfied_by(&cell).is_some_and(|planned| planned.maintenance_bearing())
    };
    if request.tools.nextest.is_none()
        && parsed
            .observations()
            .iter()
            .any(|observation| !carried.contains(observation.id()) && !companion_only(observation.package(), observation.gate()))
    {
        return Err(invalid("a test run's proof records the nextest version it ran"));
    }
    let retried = |id: &str, retry_of: Option<&str>, own: &BTreeSet<&str>| match retry_of {
        Some(previous) if !own.contains(previous) && document.predecessors.binary_search(&previous.to_owned()).is_err() => {
            Err(invalid(format!("observation {id} retries {previous}, which the capture did not bind before launch")))
        }
        _ => Ok(()),
    };
    let mut references = BTreeSet::new();
    for observation in parsed.observations() {
        if !selected(observation.package(), observation.gate()) {
            return Err(invalid(format!(
                "observation {} is of {environment}/{}/{}, which the capture did not select",
                observation.id(),
                observation.package(),
                observation.gate()
            )));
        }
        if carried.contains(observation.id()) {
            continue;
        }
        retried(observation.id(), observation.retry_of(), &tested)?;
        references.extend(observation.reports().into_iter().map(|report| report.path));
        for file in [ProofFile::ExpectedListing, ProofFile::CompletionRecord] {
            references.insert(file.name(observation.package(), observation.gate()));
        }
        if maintenance_bearing(observation.package(), observation.gate()) {
            references.insert(maintenance::listing_path(observation.package(), observation.gate()));
        }
    }

    let mut commands = Vec::new();
    for capture in &request.commands {
        let value = load_strict(&capture.observation, MEMBER_LIMIT).map_err(|problem| invalid(format!("a command observation: {problem}")))?;
        let observation = CommandObservation::read(&value, "").map_err(|problems| {
            let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
            invalid(format!("a command observation: {}", joined.join("; ")))
        })?;
        let body = observation.body();
        if body.environment != environment || body.head != document.head || body.tree != document.tree || !selected(&body.package, &body.gate) {
            return Err(invalid(format!(
                "command observation {} is of {}/{}/{} at head {}, which the capture did not bind",
                observation.id(),
                body.environment,
                body.package,
                body.gate,
                body.head
            )));
        }
        if capture.argv.is_empty() || capture.argv.iter().any(String::is_empty) {
            return Err(invalid(format!("command observation {} needs the exact, non-empty argv it ran", observation.id())));
        }
        references.insert(body.status.reference.clone());
        if let Some(completion) = &body.completion {
            references.insert(completion.reference.clone());
        }
        commands.push((observation, capture.argv.clone(), capture.build.clone()));
    }
    let own_commands: BTreeMap<&str, &CommandObservation> =
        commands.iter().map(|(observation, _, _)| (observation.id(), observation)).collect();
    for (observation, _, _) in &commands {
        let body = observation.body();
        if let Some(previous) = body.retry_of.as_deref()
            && own_commands.get(previous).is_none_or(|earlier| earlier.body().run != body.run)
            && !request.retried.iter().any(|chain| {
                chain.predecessor() == previous && (&chain.cell().package, &chain.cell().gate) == (&body.package, &body.gate) && !chain.commands().is_empty()
            })
        {
            return Err(invalid(format!(
                "command observation {} retries {previous}, which is neither a command of its own run in this capture nor the predecessor of a carried chain of its cell",
                observation.id()
            )));
        }
    }
    for companion in &request.companions {
        references.extend(companion.reports.iter().cloned());
    }

    let members = fresh_directory(&request.staging, MEMBERS_DIR);
    let copies = copy_members(&references, &request.run_root, &members, local).await?;
    let evidence: Vec<CommandEvidence> = commands
        .iter()
        .map(|(observation, _, _)| {
            let body = observation.body();
            let status = copies.get(&body.status.reference).cloned().ok_or_else(|| {
                invalid(format!("command observation {} cites status {}, which the run root does not hold", observation.id(), body.status.reference))
            })?;
            let completion = body.completion.as_ref().and_then(|completion| copies.get(&completion.reference).cloned());
            Ok(CommandEvidence { observation: observation.clone(), status, completion })
        })
        .collect::<Result<_, EvidenceError>>()?;

    let platform = Platform {
        os: document.host.os.clone(),
        wsl2: document.host.wsl2,
        architecture: document.host.architecture.clone(),
        target: Some(request.build.target.clone()),
    };
    let parts = ProofParts {
        session: document,
        checkout: CheckoutProof { isolation: document.isolation, before: document.before, after },
        execution: ExecutionProof {
            mode: document.mode,
            platform,
            tools: request.tools.clone(),
            build: Some(build_settings(&request.build)),
            archive: request.archive.clone(),
        },
        copies: &copies,
        companions: &request.companions,
    };
    let features_of = |package: &str, gate: &str| {
        let cell = CellKey { package: package.to_owned(), environment: environment.clone(), gate: gate.to_owned() };
        let planned = session.plan.satisfied_by(&cell).map_or("", |planned| session.plan.planned_features(planned));
        feature_list(parts.session.features.as_deref().unwrap_or(planned))
    };

    let mut proofs = BTreeMap::new();
    let mut unproved = Vec::new();
    for observation in parsed.observations().iter().filter(|observation| !carried.contains(observation.id())) {
        let cell = CellKey { package: observation.package().to_owned(), environment: environment.clone(), gate: observation.gate().to_owned() };
        let bash_only = companion_only(&cell.package, &cell.gate);
        let listing = if bash_only {
            maintenance::listing_path(&cell.package, &cell.gate)
        } else {
            ProofFile::ExpectedListing.name(&cell.package, &cell.gate)
        };
        let Some(listing_bytes) = copies.get(&listing) else {
            unproved.push(format!("observation {} has no expected listing {listing}, so it records no proof", observation.id()));
            continue;
        };
        let mut cited = vec![supplemental(&listing, listing_bytes)];
        let cases = maintenance::listing_path(&cell.package, &cell.gate);
        if !bash_only && maintenance_bearing(&cell.package, &cell.gate)
            && let Some(bytes) = copies.get(&cases)
        {
            cited.push(supplemental(&cases, bytes));
        }
        let companions = parts.companions(&cell, &mut cited, &mut unproved);
        let mut backends: Vec<String> = observation
            .cell()
            .get("backends")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect();
        backends.sort();
        backends.dedup();
        let proof = AttemptProof {
            binding: ProofBinding {
                cell: cell.clone(),
                head: document.head.clone(),
                tree: document.tree.clone(),
                original: OriginalContext::Collection(parsed.collection_id().to_owned()),
            },
            checkout: parts.checkout,
            execution: if bash_only {
                parts.toolchain_free()
            } else {
                parts.execution_with(features_of(&cell.package, &cell.gate), true)
            },
            coverage: CoverageProof {
                selection: Selection::Tests { filter: document.filter(&cell).cloned(), listing },
                backends,
                companions,
                references: sorted_unique(cited),
            },
        };
        proofs.insert(observation.id().to_owned(), proof);
    }
    for (observation, argv, build) in &commands {
        let body = observation.body();
        let cell = CellKey { package: body.package.clone(), environment: environment.clone(), gate: body.gate.clone() };
        let mut cited = Vec::new();
        let companions = parts.companions(&cell, &mut cited, &mut unproved);
        let mut execution = parts.execution_with(features_of(&cell.package, &cell.gate), false);
        if let Some(build) = build {
            let features = execution.build.take().map(|build| build.features).unwrap_or_default();
            execution.build = Some(BuildSettings { features, ..build_settings(build) });
        }
        let proof = AttemptProof {
            binding: ProofBinding {
                cell: cell.clone(),
                head: body.head.clone(),
                tree: body.tree.clone(),
                original: OriginalContext::Run(body.run.clone()),
            },
            checkout: parts.checkout,
            execution,
            coverage: CoverageProof {
                selection: Selection::Command { argv: argv.clone(), target_kinds: body.invocation.target_kinds.clone() },
                backends: Vec::new(),
                companions,
                references: sorted_unique(cited),
            },
        };
        proofs.insert(observation.id().to_owned(), proof);
    }
    // An adapter that ran the cell without one of its planned companion
    // suites, or whose suite failed, proves less than the cell requires;
    // say so, so the attempt is never reported reusable. The verifier
    // refuses such a pass either way.
    //
    // A lint run for another environment's cell owes none of its companions:
    // they execute there whatever this host did.
    for proof in proofs.values() {
        let planned = session
            .plan
            .satisfied_by(&proof.binding.cell)
            .filter(|planned| !(planned.cell.gate == "lint" && planned.cell != proof.binding.cell))
            .map(|planned| planned.companions.as_slice())
            .unwrap_or_default();
        for companion in planned {
            let recorded = proof.coverage.companions.iter().find(|activity| activity.name == companion.name);
            let why = match recorded {
                None => "and this run recorded no activity of it",
                Some(activity) if activity.outcome != "pass" => "and it did not pass in this run",
                Some(_) => continue,
            };
            unproved.push(format!("{} requires companion suite {}, {why}", spell_cell(&proof.binding.cell), companion.name));
        }
    }
    unproved.sort();
    unproved.dedup();
    for (id, proof) in &proofs {
        let problems = proof.problems("");
        if !problems.is_empty() {
            let joined: Vec<String> = problems.iter().map(ToString::to_string).collect();
            return Err(invalid(format!("the proof of observation {id}: {}", joined.join("; "))));
        }
    }

    let recording = RecordingRequest {
        context: request.context.clone(),
        scope: request.scope.clone(),
        source: SourceContext {
            repository_id: request.context.repository_id,
            reference: request.reference.clone(),
            head: head.clone(),
            tree: ObjectId(document.tree.clone()),
        },
        plan: session.plan.clone(),
        collection,
        run_root: members.clone(),
    };
    let reader = ValidatedCopies(&members);
    let recorded = match request.writes {
        ProofWrites::Legacy => record_carrying(&recording, &evidence, &request.retried, git, &reader, pending).await?,
        ProofWrites::AttemptProof => {
            let scratch = PendingStore::open(&request.staging.join(SCRATCH_DIR), &request.context)?;
            let staged = record_carrying(&recording, &evidence, &request.retried, git, &reader, &scratch).await?;
            let (manifest, members) = upgraded(&staged.bundle, &proofs, &copies, true)?;
            super::Recorded { bundle: pending.stage(manifest, &members)?, ..staged }
        }
    };

    let test = match (ran, completed) {
        (TestOutcome::Passed, false) => TestOutcome::Incomplete,
        (test, _) => test,
    };
    Ok(Finished {
        bundle: recorded.bundle,
        test,
        outside_plan: outside_plan.into_iter().collect(),
        reusable: session.reusable() && completed && after.all_pass() && unproved.is_empty(),
        smoke: document.smoke.clone(),
        after,
        after_failures,
        proofs,
        unproved,
        writes: request.writes,
    })
}

/// `bundle`'s manifest and members with every record rewritten as a
/// version-2 record holding the proofs of the observations it retains, and
/// each cited member bound by an `attempt-proof-member` attachment whose
/// bytes become a bundle member. `members` holds each cited member's bytes
/// by reference name, already validated by the caller. A record retaining
/// no proved observation stays version 1 unless `upgrade_unproved`.
pub(crate) fn upgraded(
    bundle: &PendingBundle,
    proofs: &BTreeMap<String, AttemptProof>,
    members: &BTreeMap<String, Vec<u8>>,
    upgrade_unproved: bool,
) -> Result<(PendingManifest, Vec<Vec<u8>>), EvidenceError> {
    let manifest = bundle.manifest();
    let records: BTreeSet<&str> = manifest.targets.iter().map(|target| target.record.sha256.as_str()).collect();
    let mut staged: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for member in manifest.members.iter().filter(|member| !records.contains(member.sha256.as_str())) {
        staged.insert(member.sha256.clone(), bundle.member(member)?);
    }
    let mut targets = Vec::new();
    for target in &manifest.targets {
        let record = bundle.record(target)?;
        let retained = record.observation_ids();
        let chosen: Vec<(String, AttemptProof)> = proofs
            .iter()
            .filter(|(id, _)| retained.contains(id.as_str()))
            .map(|(id, proof)| (id.clone(), proof.clone()))
            .collect();
        let mut attachments = record.attachments().to_vec();
        for (id, proof) in &chosen {
            for reference in &proof.coverage.references {
                let Some(bytes) = members.get(&reference.name) else {
                    return Err(EvidenceError::Integrity(format!("proof member {} has no validated copy", reference.name)));
                };
                attachments.push(Attachment {
                    observation_id: id.clone(),
                    reference_kind: ReferenceKind::AttemptProofMember,
                    original_reference: reference.name.clone(),
                    original_digest: reference.sha256.clone(),
                    availability: Availability::Available(BlobRef::of(bytes)),
                });
                staged.insert(BlobRef::of(bytes).sha256, bytes.clone());
            }
        }
        let place = format!("the record of {} at {}", spell_cell(&target.cell), target.inputs);
        let upgraded = if chosen.is_empty() && !upgrade_unproved {
            record
        } else {
            CellRecord::with_attempt_proofs(
                record.header().clone(),
                record.groups().to_vec(),
                record.command_groups().to_vec(),
                attachments,
                chosen,
            )
            .map_err(|error| error.into_input_error(&place))?
        };
        let text = upgraded.to_canonical().map_err(|error| error.into_input_error(&place))?;
        targets.push(BundleTarget { cell: target.cell.clone(), inputs: target.inputs.clone(), record: MemberRef::of(text.as_bytes()) });
        staged.insert(biscuit_hash::sha256_hash_bytes(text.as_bytes()), text.into_bytes());
    }
    let upgraded = PendingManifest {
        targets,
        members: staged.values().map(|bytes| MemberRef::of(bytes)).collect(),
        ..manifest.clone()
    };
    Ok((upgraded, staged.into_values().collect()))
}
