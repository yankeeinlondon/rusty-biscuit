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

use std::path::{Path, PathBuf};

use evidence_client::canonical::Json;
use evidence_client::contracts::{ExecutionMode, Isolation, Tools};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::CellKey;
use evidence_client::recording::capture::{self, ActualBuild, BeginRequest, Session, SmokeCode};

use super::review::PushReview;
use super::{Diagnostic, Flow, short};

/// The capture staging directory inside the push's staging directory.
const CAPTURE_DIRECTORY: &str = "capture";
/// Written by `just ci-local` into the reports directory: the toolchain and
/// build settings the gates actually ran with.
pub(super) const BUILD_FACTS_FILE: &str = "build-facts.json";
/// Where the gates' ignored build output may appear inside the worktree.
/// The hook points Cargo's own target outside it, but nextest still writes
/// its JUnit reports below the workspace's `target`.
const OUTPUTS: &[&str] = &["target"];
/// The persistent, hook-only Cargo target for isolated runs, under the
/// developer checkout's `target`. A fresh worktree per push would otherwise
/// rebuild every dependency from nothing.
pub(super) const TARGET_DIRECTORY: &str = "ci-push";
pub(super) const TARGET_VARIABLE: &str = "BISCUIT_CI_TARGET_DIR";

/// How the gates' checkout relates to the evidence they may produce.
pub(super) enum Capture {
    /// Not a reusable selection: the gates run in the developer checkout,
    /// and nothing is captured.
    Smoke,
    /// A reusable selection bound before launch; the gates run in `root`, a
    /// private worktree of the outgoing HEAD.
    Bound { root: PathBuf, session: Box<Session> },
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
        Ok(session) => {
            flow.info(session.preflight().join("\n"));
            Capture::Bound { root, session: Box::new(session) }
        }
        Err(reason) => {
            flow.info(format!("capture: smoke: {reason}; nothing is published"));
            Capture::Unavailable { root: Some(root), reason }
        }
    }
}

fn begin(flow: &mut Flow<'_, '_>, review: &PushReview, plan: &Path, root: &Path, staging: &Path) -> Result<Session, String> {
    let bytes = std::fs::read(plan).map_err(|error| format!("cannot read the reviewed plan {}: {error}", plan.display()))?;
    let environment = flow.session.environment().ok_or("this host's operating system has no CI environment")?;
    let head = review.head.to_string();
    let (plan_head, cells) = selection(&bytes, &environment)?;
    // The exact outgoing-revision binding: the plan, and so the session, is
    // of the commit this push carries and the worktree holds.
    if plan_head != head {
        return Err(format!("the reviewed plan is of {plan_head}, not the outgoing HEAD {head}"));
    }
    if cells.is_empty() {
        return Err(format!("the reviewed plan leaves no {environment} cell for this host to run"));
    }
    let request = BeginRequest {
        plan: bytes,
        cells,
        mode: ExecutionMode::Native,
        checkout: root.to_path_buf(),
        isolation: Isolation::DisposableCheckout,
        predecessors: Vec::new(),
        filter: None,
        features: None,
        outputs: OUTPUTS.iter().map(|output| (*output).to_owned()).collect(),
        staging: staging.join(CAPTURE_DIRECTORY),
    };
    capture::begin(&request, flow.session.checkout_inspector(), flow.session.host_facts())
        .map_err(|error| format!("the run could not be bound: {error}"))
}

/// The plan's head and the cells of `environment` this host runs: every
/// cell left executing, and an L1/L2 cell reused from a failure, which
/// `just ci-local` reruns.
fn selection(plan: &[u8], environment: &str) -> Result<(String, Vec<CellKey>), String> {
    let plan: serde_json::Value = serde_json::from_slice(plan).map_err(|error| format!("the reviewed plan is not JSON: {error}"))?;
    let head = plan.get("head").and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    let text = |cell: &serde_json::Value, name: &str| cell.get(name).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    let cells = plan
        .get("cells")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|cell| text(cell, "environment") == environment)
        .filter(|cell| {
            let rerun = matches!(text(cell, "gate").as_str(), "L1" | "L2")
                && text(cell, "execution") == "reuse"
                && cell.pointer("/evidence/outcome").and_then(serde_json::Value::as_str) == Some("fail");
            text(cell, "execution") == "execute" || rerun
        })
        .map(|cell| CellKey { package: text(cell, "package"), environment: text(cell, "environment"), gate: text(cell, "gate") })
        .collect();
    Ok((head, cells))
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

/// The tools and build settings `just ci-local` recorded in
/// [`BUILD_FACTS_FILE`]. The gates add no Cargo configuration of their own,
/// so the recorded configuration identity is that of an empty list; a
/// developer's user-level Cargo configuration is not observed.
pub(super) fn build_facts(reports: &Path) -> Result<(Tools, ActualBuild), String> {
    let path = reports.join(BUILD_FACTS_FILE);
    let bytes = std::fs::read(&path).map_err(|error| format!("the gates recorded no build facts ({}: {error})", path.display()))?;
    let facts: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|error| format!("{} is not JSON: {error}", path.display()))?;
    let field = |name: &str| {
        facts
            .get(name)
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| format!("{} has no {name}", path.display()))
    };
    let tools = Tools { rust: field("rust")?, nextest: Some(field("nextest")?), others: Vec::new() };
    let flags = facts.get("rustflags").and_then(serde_json::Value::as_str).unwrap_or_default();
    let build = ActualBuild {
        target: field("target")?,
        profile: field("profile")?,
        flags: flags.split_whitespace().map(str::to_owned).collect(),
        config_sha256: capture::cargo_config_identity(&Json::Array(Vec::new())).map_err(|error| error.to_string())?,
        linker: field("linker")?,
    };
    Ok((tools, build))
}
