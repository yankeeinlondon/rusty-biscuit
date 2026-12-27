//! The hook's capture of a reusable gate run, through
//! `evidence_client::recording::capture`
//! (`evidence-client/docs/recording.md#capturing-a-run`).
//!
//! A run fed the reviewed plan is a reusable selection. It runs in a private
//! detached worktree of the outgoing HEAD ([`PushSession::materialize`]),
//! never in the developer checkout, and is bound before launch with
//! `capture::begin`, whose preflight is printed before the gates start. A
//! replanned run (dirty checkout, moved HEAD, an area override) is smoke: it
//! runs in the developer checkout and is never captured or published.
//!
//! [`PushSession::materialize`]: super::PushSession::materialize

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use evidence_client::canonical::load_strict;
use evidence_client::contracts::{ExecutionMode, Isolation, Tools};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{CellKey, Scope, branch_digest};
use evidence_client::plan_contract::REFINED_PLAN_SCHEMA_VERSIONS;
use evidence_client::qualification::{PLAN_SIZE_LIMIT, Plan};
use evidence_client::recording::RetryChain;
use evidence_client::recording::capture::{self, ActualBuild, BeginRequest, ProofWrites, Session, SmokeCode};
use evidence_client::recording::observe;

use super::review::PushReview;
use super::{Diagnostic, Flow, bucket, short};

/// The capture staging directory inside the push's staging directory.
const CAPTURE_DIRECTORY: &str = "capture";
/// Written by `just ci-local` into the reports directory: the toolchain and
/// build settings the gates actually ran with.
pub(super) const BUILD_FACTS_FILE: &str = "build-facts.json";
/// Where the gates' ignored build output may appear inside the worktree.
/// The hook points Cargo's own target outside it, but nextest still writes
/// its JUnit reports below the workspace's `target`. The `node_modules`
/// entries are what a pnpm install of the Node companion suites
/// (the suite registry's `"node": true` rows) writes into a fresh
/// private worktree: an install in any member installs the whole
/// workspace, so the root and every `pnpm-workspace.yaml` member, exactly as
/// the hosted test and lint captures declare them.
pub(super) const OUTPUTS: &[&str] = &[
    "target",
    "node_modules",
    "homelab/server/frontend/node_modules",
    "tools/evidence-store/node_modules",
    "tools/test-audit/node_modules",
];
/// The persistent, hook-only Cargo target for isolated runs, under the
/// developer checkout's `target`. A fresh worktree per push would otherwise
/// rebuild every dependency from nothing.
pub(super) const TARGET_DIRECTORY: &str = "ci-push";
pub(super) const TARGET_VARIABLE: &str = "BISCUIT_CI_TARGET_DIR";
/// The capture session's identity, handed to the gates as the run their
/// lint and check completion records name.
pub(super) const RUN_ID_VARIABLE: &str = "BISCUIT_CI_RUN_ID";
/// The Cargo profile a lint or check builds, as the plan's contract names it
/// for commands.
const COMMAND_PROFILE: &str = "dev";

/// How the gates' checkout relates to the evidence they may produce.
pub(super) enum Capture {
    /// Not a reusable selection: the gates run in the developer checkout,
    /// and nothing is captured.
    Smoke,
    /// A reusable selection bound before launch; the gates run in `root`, a
    /// private worktree of the outgoing HEAD.
    /// `retries` are the recorded failures the run's results replace.
    Bound { root: PathBuf, session: Box<Session>, retries: Vec<RetryChain> },
    /// A reusable selection that could not be isolated (`root` is `None`)
    /// or bound; publication is withheld, and `reason` says why.
    Unavailable { root: Option<PathBuf>, reason: String },
}

impl Capture {
    /// Where the gates ran when it was not the developer checkout.
    pub(super) fn private_root(&self) -> Option<&Path> {
        match self {
            Capture::Smoke => None,
            Capture::Bound { root, .. } => Some(root),
            Capture::Unavailable { root, .. } => root.as_deref(),
        }
    }
}

/// Materializes the outgoing HEAD and binds the run to it. The preflight is
/// printed here, before the caller launches anything.
pub(super) fn prepare(flow: &mut Flow<'_, '_>, review: &PushReview, plan: &Path, staging: &Path) -> Capture {
    let root = match flow.session.materialize(review.head) {
        Ok(root) => root,
        Err(error) => {
            if let Some(cleanup) = &error.cleanup {
                flow.say(Diagnostic::Advisory(cleanup.to_string()));
            }
            let reason = format!("the outgoing tree could not be materialized privately: {}", error.message);
            flow.info(format!("capture: smoke: {reason}; the gates run in the checkout and nothing is published"));
            return Capture::Unavailable { root: None, reason };
        }
    };
    flow.info(format!(
        "Running the gates in a private worktree of {} ({}), not in the checkout.",
        short(review.head),
        root.display()
    ));
    match begin(flow, review, plan, &root, staging) {
        Ok((session, retries)) => {
            flow.info(session.preflight().join("\n"));
            Capture::Bound { root, session: Box::new(session), retries }
        }
        Err(reason) => {
            flow.info(format!("capture: smoke: {reason}; nothing is published"));
            Capture::Unavailable { root: Some(root), reason }
        }
    }
}

fn begin(
    flow: &mut Flow<'_, '_>, review: &PushReview, plan: &Path, root: &Path, staging: &Path,
) -> Result<(Session, Vec<RetryChain>), String> {
    let bytes = std::fs::read(plan).map_err(|error| format!("cannot read the reviewed plan {}: {error}", plan.display()))?;
    let environment = flow.session.environment().ok_or("this host's operating system has no CI environment")?;
    let head = review.head.to_string();
    let Selected { head: plan_head, cells, filters } = selection(&bytes, &environment)?;
    // The exact outgoing-revision binding: the plan, and so the session, is
    // of the commit this push carries and the worktree holds.
    if plan_head != head {
        return Err(format!("the reviewed plan is of {plan_head}, not the outgoing HEAD {head}"));
    }
    if cells.is_empty() {
        return Err(format!("the reviewed plan leaves no {environment} cell for this host to run"));
    }
    let retries = failures_to_replace(flow, review, &bytes, &cells)?;
    let request = BeginRequest {
        plan: bytes,
        cells,
        native_environment: Some(environment.clone()),
        mode: ExecutionMode::Native,
        checkout: root.to_path_buf(),
        isolation: Isolation::DisposableCheckout,
        predecessors: retries.iter().map(|chain| chain.predecessor().to_owned()).collect(),
        filters,
        features: None,
        outputs: OUTPUTS.iter().map(|output| (*output).to_owned()).collect(),
        staging: staging.join(CAPTURE_DIRECTORY),
    };
    capture::begin(&request, flow.session.checkout_inspector(), flow.session.host_facts())
        .map(|session| (session, retries))
        .map_err(|error| format!("the run could not be bound: {error}"))
}

/// The recorded failure each of `cells` had at this same commit. Without the
/// link, a pass beside it would leave the entry open for good, so one that
/// cannot be read back is reported.
fn failures_to_replace(flow: &mut Flow<'_, '_>, review: &PushReview, plan: &[u8], cells: &[CellKey]) -> Result<Vec<RetryChain>, String> {
    let Some(first) = review.first.as_ref().filter(|first| !first.failed_before.is_empty()) else {
        return Ok(Vec::new());
    };
    let value = load_strict(plan, PLAN_SIZE_LIMIT).map_err(|problem| format!("the reviewed plan: {problem}"))?;
    let plan = Plan::from_value(&value, "the reviewed plan").map_err(|error| error.to_string())?;
    let tree = flow.session.tree_of(review.head).map_err(|error| error.to_string())?;
    let (head, tree) = (ObjectId(review.head.to_string()), ObjectId(tree.to_string()));
    let scope = Scope::Branch { digest: branch_digest(bucket::context().repository_id, &first.branch) };
    let mut retries = Vec::new();
    for (cell, results) in first.failed_before.iter().filter(|(cell, _)| cells.contains(cell)) {
        match flow.bucket.failure_chain(&mut *flow.session, &scope, &plan, cell, &head, &tree, results) {
            Ok(chain) => retries.extend(chain),
            Err(error) => flow.say(Diagnostic::Advisory(format!(
                "{}/{}/{} failed before and runs again, but its new result cannot replace the old one: {error}.",
                cell.package, cell.environment, cell.gate
            ))),
        }
    }
    Ok(retries)
}

/// What the reviewed plan asks this host to run.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Selected {
    pub(super) head: String,
    pub(super) cells: Vec<CellKey>,
    /// Each narrowed cell's planned `test_filter`, which `just ci-local`
    /// applies to that cell's run (`BISCUIT_TEST_NARROW`), so its proof
    /// states the selection that actually ran.
    pub(super) filters: BTreeMap<CellKey, String>,
}

/// The plan's head and the cells a host of `environment` runs, as
/// `just ci-local` selects them: every executing cell of its own, an L1/L2
/// cell reused from a failure, which is rerun, and, in a plan before version
/// 14, which gives a `test-input` cell to one environment, another
/// environment's executing one where the plan has no L1 cell of its own here.
/// A cell whose maintenance checks prove only their own environment is not
/// bound: its reader runs here as feedback.
pub(super) fn selection(plan: &[u8], environment: &str) -> Result<Selected, String> {
    let plan: serde_json::Value = serde_json::from_slice(plan).map_err(|error| format!("the reviewed plan is not JSON: {error}"))?;
    let head = plan.get("head").and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    let text = |cell: &serde_json::Value, name: &str| cell.get(name).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    let (mut cells, mut filters) = (Vec::new(), BTreeMap::new());
    let planned: Vec<&serde_json::Value> = plan.get("cells").and_then(serde_json::Value::as_array).into_iter().flatten().collect();
    let own = |cell: &serde_json::Value| text(cell, "environment") == environment;
    let version = plan.get("schema_version").and_then(serde_json::Value::as_u64);
    let planned_everywhere = REFINED_PLAN_SCHEMA_VERSIONS.iter().any(|refined| version == Some(u64::from(*refined)));
    for cell in &planned {
        let filter = text(cell, "test_filter");
        let gate = text(cell, "gate");
        let executes = text(cell, "execution") == "execute";
        let runs = if own(cell) {
            let rerun = matches!(gate.as_str(), "L1" | "L2")
                && text(cell, "execution") == "reuse"
                && cell.pointer("/evidence/outcome").and_then(serde_json::Value::as_str) == Some("fail");
            executes || rerun
        } else {
            let maintenance = cell.get("companions").and_then(serde_json::Value::as_array).into_iter().flatten()
                .any(|companion| companion.get("maintenance").is_some_and(|value| !value.is_null()));
            // A plan written before filters had kinds holds only `test-input` ones.
            executes
                && !planned_everywhere
                && gate == "L1"
                && !filter.is_empty()
                && matches!(text(cell, "filter_kind").as_str(), "" | "test-input")
                && !maintenance
                && !planned.iter().any(|other| own(other) && text(other, "gate") == "L1" && text(other, "package") == text(cell, "package"))
        };
        if !runs {
            continue;
        }
        let key = CellKey { package: text(cell, "package"), environment: text(cell, "environment"), gate: text(cell, "gate") };
        if !filter.is_empty() {
            filters.insert(key.clone(), filter);
        }
        cells.push(key);
    }
    Ok(Selected { head, cells, filters })
}

/// Why the private worktree was not exactly the outgoing tree before the
/// gates (the session's checkout smoke reasons) or after them; `None` when
/// it was. Checked under every authority before anything is recorded,
/// because a proof-free (legacy) record cannot carry that fact itself.
pub(super) fn checkout_problem(flow: &mut Flow<'_, '_>, root: &Path, session: &Session) -> Option<String> {
    let document = session.document();
    let before: Vec<String> = document
        .smoke
        .iter()
        .filter(|reason| matches!(reason.code, SmokeCode::DirtyCheckout | SmokeCode::SharedCheckout | SmokeCode::IsolationUnavailable))
        .map(ToString::to_string)
        .collect();
    if !before.is_empty() {
        return Some(format!("before the gates: {}", before.join("; ")));
    }
    let head = ObjectId(document.head.clone());
    match flow.session.checkout_inspector().inspect(root, &head) {
        Ok(facts) => {
            let (_, failures) = capture::evaluate_checkout(&facts, &head, &document.outputs);
            (!failures.is_empty()).then(|| format!("after the gates: {}", failures.join("; ")))
        }
        Err(error) => Some(format!("after the gates it could not be inspected: {error}")),
    }
}

/// The capabilities `just ci-local` provides itself: it runs a package's L2
/// serially when the package declares `l2-serial`.
const PROVIDES: &[&str] = &["l2-serial"];

/// What the gates ran with, as `just ci-local` recorded it in
/// [`BUILD_FACTS_FILE`]: its environment stands in for the host's, so the
/// effective flags, linker, and Cargo configuration are those the gates saw.
struct GateEnvironment {
    vars: Vec<(String, String)>,
}

impl observe::Probe for GateEnvironment {
    fn vars(&self) -> Vec<(String, String)> {
        self.vars.clone()
    }
    fn output(&self, program: &str, args: &[&str], cwd: &Path) -> Option<String> {
        observe::HostProbe.output(program, args, cwd)
    }
    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        observe::HostProbe.read(path)
    }
    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        observe::HostProbe.list(dir)
    }
}

/// [`BUILD_FACTS_FILE`] as `just ci-local` wrote it.
struct BuildFacts {
    path: PathBuf,
    value: serde_json::Value,
}

impl BuildFacts {
    fn read(reports: &Path) -> Result<Self, String> {
        let path = reports.join(BUILD_FACTS_FILE);
        let bytes = std::fs::read(&path).map_err(|error| format!("the gates recorded no build facts ({}: {error})", path.display()))?;
        let value = serde_json::from_slice(&bytes).map_err(|error| format!("{} is not JSON: {error}", path.display()))?;
        Ok(Self { path, value })
    }

    fn field(&self, name: &str) -> Result<String, String> {
        self.value
            .get(name)
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("{} has no {name}", self.path.display()))
    }

    /// The gates' environment, as the facts recorded it.
    fn environment(&self) -> Result<GateEnvironment, String> {
        let vars = self
            .value
            .get("env")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| format!("{} has no env object", self.path.display()))?
            .iter()
            .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect();
        Ok(GateEnvironment { vars })
    }

    /// The build `profile` observed under `probe`. A withheld build matters
    /// only to a proof: under [`ProofWrites::Legacy`] no proof is staged, so
    /// the run is still recorded, with settings that match no contract.
    fn build(&self, checkout: &Path, profile: &str, probe: &GateEnvironment, writes: ProofWrites) -> Result<ActualBuild, String> {
        let target = self.field("target")?;
        match observe::observe_build(checkout, &target, profile, probe) {
            Ok(observed) => Ok(observed.build),
            Err(_) if writes == ProofWrites::Legacy => Ok(ActualBuild {
                target,
                profile: profile.to_owned(),
                flags: Vec::new(),
                config_sha256: capture::cargo_config_identity(&evidence_client::canonical::Json::Array(Vec::new()))
                    .map_err(|error| error.to_string())?,
                linker: "withheld".to_owned(),
            }),
            Err(reason) => Err(format!("the build settings are withheld: {reason}")),
        }
    }
}

/// The tools and build settings of the gates `session` bound, observed by
/// `evidence_client::recording::observe` from the compiler, nextest
/// version, and environment `just ci-local` recorded in [`BUILD_FACTS_FILE`],
/// the Cargo configuration files the worktree's builds read, and the
/// runner tools the bound cells need on this host. A host without nextest can
/// still prove a lint, so its absence is recorded; `capture::finish` refuses a
/// nextest result without the version.
///
/// # Errors
///
/// Why no facts can be recorded: the file is missing or lacks a compiler or
/// build fact, or (when proofs are written) a build setting cannot be established
/// (`observe::observe_build`).
pub(super) fn build_facts(reports: &Path, session: &Session, writes: ProofWrites) -> Result<(Tools, ActualBuild), String> {
    let facts = BuildFacts::read(reports)?;
    let probe = facts.environment()?;
    let checkout = Path::new(&session.document().checkout);
    let build = facts.build(checkout, &facts.field("profile")?, &probe, writes)?;
    let mut required: Vec<String> = session
        .document()
        .cells
        .iter()
        .flat_map(|cell| observe::required_tools(session.plan(), cell, &cell.environment))
        .collect();
    required.sort();
    required.dedup();
    let provides: Vec<String> = PROVIDES.iter().map(|name| (*name).to_owned()).collect();
    let others = observe::observe_tools(&required, &provides, &[], checkout, &probe);
    let tools = Tools { rust: Some(facts.field("rust")?), nextest: facts.field("nextest").ok(), others };
    Ok((tools, build))
}

/// The build a `gate` command of `session` ran with: the command profile,
/// and for a lint the `RUSTFLAGS` `just ci-local` gave it
/// (`lint_rustflags`, the gates' own flags with CI's lint flags added).
///
/// # Errors
///
/// As [`build_facts`].
pub(super) fn command_build(reports: &Path, session: &Session, writes: ProofWrites, gate: &str) -> Result<ActualBuild, String> {
    let facts = BuildFacts::read(reports)?;
    let mut probe = facts.environment()?;
    if gate == "lint" {
        let flags = facts.field("lint_rustflags")?;
        probe.vars.retain(|(name, _)| name != "RUSTFLAGS");
        probe.vars.push(("RUSTFLAGS".to_owned(), flags));
    }
    facts.build(Path::new(&session.document().checkout), COMMAND_PROFILE, &probe, writes)
}
