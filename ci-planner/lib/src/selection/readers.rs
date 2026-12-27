//! Part of [`crate::selection`]: the request's own inputs.
//!
//! Ported from the retired Python planner's `parse_args` combination checks,
//! `read_release_packages`, `read_accepted_cells`, `read_known_failures`,
//! `read_blocking_evidence`, `read_prohibitions` (with the parts of
//! `constraints.py::load` it needs), `read_evidence_rejections`, and
//! `read_release_comparison`.
//!
//! Every reader takes the input's bytes; the caller opens the file. Messages
//! are the reference's, without the exception class: a reader's failure is a
//! [`PlanError::Runtime`] (the reference raises `RuntimeError`, `ValueError`,
//! or `ReleasePathError`, all exit 1), and only the combination checks are
//! [`PlanError::Usage`] (argparse's `parser.error`, exit 2).
//!
//! Text a Python `repr` or `UnicodeDecodeError` would render is rendered the
//! same way for ASCII; for non-ASCII code points [`repr`] approximates
//! `str.isprintable`. A strict-loader failure carries the shared loader's
//! message, which matches `json.loads` for a duplicate key and otherwise
//! names the same problem in different words.

use std::path::{Path, PathBuf};

use evidence_client::canonical::{Json, JsonString, Object, identity, load_strict};
use evidence_client::plan_contract::{
    PolicyDate, blocking_evidence_problems, known_failure_problems, validate_resolved_plan,
};

use crate::error::{PlanError, Result};
use crate::request::{ApplyRequest, SelectRequest};
use crate::tables::{
    COMPARISON_REASONS, FULL_RECOVERY_REASONS, RELEASE_PACKAGES_FIELDS, RELEASE_PACKAGES_KIND,
    RELEASE_PACKAGES_SCHEMA_VERSION,
};

/// The byte bound the strict loader applies to every request input. The
/// reference reads these files unbounded; the largest real one is a carried
/// plan, which [`evidence_client::plan_contract::PLAN_SIZE_LIMIT`] bounds
/// lower.
pub const INPUT_SIZE_LIMIT: usize = 64 * 1024 * 1024;

// ---------------------------------------------------------------------------
// The combination checks
// ---------------------------------------------------------------------------

/// The flags `parse_args`' combination checks read, as argparse's namespace
/// holds them: each `bool` is the flag's Python truthiness.
///
/// Built from a raw legacy argument vector (which may combine flags no single
/// request can carry), or from a [`SelectRequest`] or [`ApplyRequest`].
#[derive(Debug, Clone, Default)]
#[allow(missing_docs)]
pub struct RequestFlags<'a> {
    pub all: bool,
    pub apply_to: bool,
    pub failure_decision: bool,
    pub blocking_evidence: bool,
    pub accepted_cells: bool,
    pub accepted_environment: bool,
    pub resolved_plan: bool,
    pub constraints: bool,
    pub evidence_rejections: bool,
    pub anchors: bool,
    /// `--full-recovery-anchors`, whose value the checks read.
    pub full_recovery_anchors: Option<&'a str>,
    pub artifact_repo: bool,
    pub release_comparison: bool,
    pub release_guard: bool,
    pub event: bool,
    pub all_environments: bool,
    pub proven_event: bool,
    /// `--environment`, in argument order.
    pub environment: &'a [String],
    pub deleted: bool,
    pub renamed_from: bool,
    pub release_packages_file: bool,
    pub files: bool,
}

impl<'a> RequestFlags<'a> {
    /// The flags of a selection request: no `--apply-to` input is present.
    pub fn of_select(request: &'a SelectRequest) -> Self {
        Self {
            all: request.all,
            accepted_cells: request.accepted_cells.is_some(),
            accepted_environment: !request.accepted_environments.is_empty(),
            resolved_plan: request.resolved_plan,
            constraints: request.constraints.as_deref().is_some_and(|path| !path.is_empty())
                || !request.prohibitions.is_empty(),
            evidence_rejections: request.evidence_rejections.is_some(),
            anchors: request.anchors.is_some(),
            full_recovery_anchors: request.full_recovery_anchors.as_deref(),
            artifact_repo: request.artifact_repo.as_deref().is_some_and(|name| !name.is_empty()),
            release_comparison: request.release_comparison.is_some(),
            release_guard: request.release_guard.as_deref().is_some_and(|path| !path.is_empty()),
            event: request.event.as_deref().is_some_and(|event| !event.is_empty()),
            all_environments: request.all_environments,
            proven_event: request.proven_event.as_deref().is_some_and(|event| !event.is_empty()),
            environment: &request.environments,
            deleted: !request.deleted.is_empty(),
            renamed_from: !request.renamed_from.is_empty(),
            release_packages_file: request.release_packages.is_some(),
            files: !request.files.is_empty(),
            ..Self::default()
        }
    }

    /// The flags of an evidence application: `--apply-to` and nothing that
    /// selects.
    pub fn of_apply(request: &'a ApplyRequest) -> Self {
        Self {
            apply_to: true,
            failure_decision: request.failure_decision.is_some(),
            blocking_evidence: request.blocking_evidence.is_some(),
            accepted_cells: request.accepted_cells.is_some(),
            accepted_environment: !request.accepted_environments.is_empty(),
            resolved_plan: request.resolved_plan,
            evidence_rejections: request.evidence_rejections.is_some(),
            ..Self::default()
        }
    }
}

/// `parse_args`' combination checks over a selection request.
///
/// # Errors
///
/// [`PlanError::Usage`] with the reference's message.
pub fn validate_request(request: &SelectRequest) -> Result<()> {
    check_flags(&RequestFlags::of_select(request))
}

/// `parse_args`' combination checks over an evidence application.
///
/// # Errors
///
/// [`PlanError::Usage`] with the reference's message.
pub fn validate_apply(request: &ApplyRequest) -> Result<()> {
    check_flags(&RequestFlags::of_apply(request))
}

/// Every combination check of `parse_args`, in its order, so the first
/// refusal is the reference's.
///
/// # Errors
///
/// [`PlanError::Usage`] with the reference's message.
pub fn check_flags(args: &RequestFlags<'_>) -> Result<()> {
    let refuse = |message: String| Err(PlanError::Usage(message));
    let full_recovery = args.full_recovery_anchors.is_some_and(|reason| !reason.is_empty());
    if !args.environment.is_empty() {
        let mut repeated: Vec<&str> = args
            .environment
            .iter()
            .filter(|name| args.environment.iter().filter(|other| other == name).count() > 1)
            .map(String::as_str)
            .collect();
        repeated.sort_unstable();
        repeated.dedup();
        if !repeated.is_empty() {
            return refuse(format!("--environment repeats {}", repeated.join(", ")));
        }
        let excluded: Vec<&str> = [
            ("--event", args.event),
            ("--all-environments", args.all_environments),
            ("--proven-event", args.proven_event),
            ("--anchors", args.anchors),
            ("--full-recovery-anchors", full_recovery),
            ("--artifact-repo", args.artifact_repo),
            ("--release-packages-file", args.release_packages_file),
            ("--release-comparison", args.release_comparison),
            ("--apply-to", args.apply_to),
            ("--accepted-cells", args.accepted_cells),
            ("--accepted-environment", args.accepted_environment),
            ("--evidence-rejections", args.evidence_rejections),
            ("--deleted", args.deleted),
            ("--renamed-from", args.renamed_from),
            ("a file list", args.files),
        ]
        .into_iter()
        .filter_map(|(flag, present)| present.then_some(flag))
        .collect();
        if !excluded.is_empty() {
            return refuse(format!("--environment cannot be combined with {}", excluded.join(", ")));
        }
        if !(args.all && args.resolved_plan) {
            return refuse(
                "--environment selects the full workspace: it requires --all and --resolved-plan".to_owned(),
            );
        }
    }
    if args.release_comparison != args.release_guard {
        return refuse("--release-comparison and --release-guard require one another".to_owned());
    }
    if args.release_comparison && (args.apply_to || args.release_packages_file) {
        return refuse("--release-comparison applies only to a fresh event plan".to_owned());
    }
    if args.failure_decision && !args.apply_to {
        return refuse("--failure-decision requires --apply-to".to_owned());
    }
    if args.blocking_evidence && !args.apply_to {
        return refuse("--blocking-evidence requires --apply-to".to_owned());
    }
    if args.blocking_evidence && args.failure_decision {
        return refuse("--blocking-evidence and --failure-decision are alternative failure inputs".to_owned());
    }
    if args.release_packages_file
        && (args.apply_to
            || args.all
            || args.files
            || args.deleted
            || args.renamed_from
            || args.event
            || args.all_environments
            || args.proven_event
            || args.anchors
            || full_recovery
            || args.artifact_repo
            || args.constraints
            || args.accepted_cells
            || args.accepted_environment
            || args.evidence_rejections)
    {
        return refuse(
            "--release-packages-file selects its packages by name on every environment: it combines \
             only with --base, --head, --plan-out, and --resolved-plan"
                .to_owned(),
        );
    }
    let derives_diffs = args.apply_to
        || args.all
        || args.files
        || args.deleted
        || args.renamed_from
        || args.all_environments;
    if args.anchors && (derives_diffs || args.proven_event) {
        return refuse(
            "--anchors derives every diff itself: it cannot be combined with --apply-to, --all, \
             --all-environments, --proven-event, --deleted, --renamed-from, or a file list"
                .to_owned(),
        );
    }
    if let Some(reason) = args.full_recovery_anchors {
        if args.anchors {
            return refuse("--full-recovery-anchors replaces the anchor document: it excludes --anchors".to_owned());
        }
        if !FULL_RECOVERY_REASONS.contains(&reason) {
            return refuse(format!(
                "--full-recovery-anchors {} is not a full-scope fallback reason; expected one of {}",
                repr_str(reason),
                FULL_RECOVERY_REASONS.join(", ")
            ));
        }
        if !args.event {
            return refuse(
                "--full-recovery-anchors plans the environments an event schedules: it requires --event".to_owned(),
            );
        }
        if derives_diffs {
            return refuse(
                "--full-recovery-anchors derives every diff itself: it cannot be combined with --apply-to, \
                 --all, --all-environments, --deleted, --renamed-from, or a file list"
                    .to_owned(),
            );
        }
    }
    if args.artifact_repo && !(args.anchors || args.full_recovery_anchors.is_some()) {
        return refuse(
            "--artifact-repo probes inherited coverage and needs --anchors or --full-recovery-anchors".to_owned(),
        );
    }
    if args.apply_to
        && (args.all
            || args.files
            || args.constraints
            || args.deleted
            || args.renamed_from
            || args.event
            || args.all_environments
            || args.proven_event)
    {
        return refuse(
            "--apply-to applies evidence to a carried plan and performs no selection: it cannot be \
             combined with --all, --constraints, --event, --all-environments, --proven-event, \
             --deleted, --renamed-from, or a file list"
                .to_owned(),
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Readers
// ---------------------------------------------------------------------------

/// What the messages of [`read_package_list`] call each list.
pub const REDUCED_PACKAGES: &str = "reduced packages";
pub const LINT_PACKAGES: &str = "lint packages";

/// One of a verified run receipt's package lists: a JSON array of package
/// names, sorted and unique. An empty one names none. `what` names the list in
/// every message.
///
/// # Errors
///
/// A runtime error naming the element that is not a package name or is out of
/// order, and for undecodable bytes, invalid JSON, or anything but an array.
pub fn read_package_list(what: &str, bytes: &[u8]) -> Result<Vec<String>> {
    let fail = |message: String| Err(PlanError::Runtime(format!("{what}: {message}")));
    let items = match load_strict(bytes, INPUT_SIZE_LIMIT) {
        Ok(Json::Array(items)) => items,
        Ok(other) => return fail(format!("must be an array, found {}", type_name(&other))),
        Err(problem) => return fail(format!("invalid JSON: {}", problem.message)),
    };
    let mut names: Vec<String> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(name) = item.as_str().filter(|name| !name.trim().is_empty()) else {
            return fail(format!("[{index}] must be a package name, found {}", repr(Some(item))));
        };
        if names.last().is_some_and(|earlier| earlier.as_str() >= name) {
            return fail(format!("[{index}] {} is out of order or repeated", repr_str(name)));
        }
        names.push(name.to_owned());
    }
    Ok(names)
}

/// `read_release_packages`: the release candidates of a
/// `{"kind": "release_packages", "schema_version": 1, "packages": [...]}`
/// document, in document order. `source` is the path the caller read, which
/// every message names.
///
/// A caller that cannot read the file reports [`release_packages_unreadable`].
///
/// # Errors
///
/// A runtime error for undecodable bytes, a byte-order mark, invalid JSON,
/// and any other shape.
pub fn read_release_packages(source: &str, bytes: &[u8]) -> Result<Vec<String>> {
    let place = format!("release packages file {source}");
    let fail = |message: String| Err(PlanError::Runtime(format!("{place}: {message}")));
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(_) => return fail(format!("unreadable: {}", unicode_decode_error(bytes))),
    };
    if text.starts_with('\u{feff}') {
        return fail("starts with a byte-order mark".to_owned());
    }
    let document = match load_strict(text.as_bytes(), INPUT_SIZE_LIMIT) {
        Ok(document) => document,
        Err(problem) => return fail(format!("invalid JSON: {}", problem.message)),
    };
    let Json::Object(document) = document else {
        return fail(format!("must be an object, found {}", type_name(&document)));
    };
    let missing: Vec<&str> = RELEASE_PACKAGES_FIELDS
        .iter()
        .copied()
        .filter(|name| !document.contains(name))
        .collect();
    let mut unknown: Vec<&JsonString> = document
        .keys()
        .filter(|key| !RELEASE_PACKAGES_FIELDS.iter().any(|name| *key == name))
        .collect();
    unknown.sort_unstable();
    if !missing.is_empty() || !unknown.is_empty() {
        let missing: Vec<String> = missing.into_iter().map(repr_str).collect();
        let unknown: Vec<String> = unknown.into_iter().map(repr_string).collect();
        return fail(format!(
            "missing fields [{}], unknown fields [{}]",
            missing.join(", "),
            unknown.join(", ")
        ));
    }
    let kind = document.get("kind");
    if kind.and_then(Json::as_str) != Some(RELEASE_PACKAGES_KIND) {
        return fail(format!(
            "kind is {}, expected {}",
            repr(kind),
            repr_str(RELEASE_PACKAGES_KIND)
        ));
    }
    let version = document.get("schema_version");
    if !is_version(version, RELEASE_PACKAGES_SCHEMA_VERSION) {
        return fail(format!(
            "schema_version is {}, expected {RELEASE_PACKAGES_SCHEMA_VERSION}",
            repr(version)
        ));
    }
    let names = document.get("packages");
    let Some(Json::Array(names)) = names else {
        return fail(format!("packages must be a list, found {}", type_name_of(names)));
    };
    let mut seen: Vec<&str> = Vec::with_capacity(names.len());
    for (index, name) in names.iter().enumerate() {
        let text = match name.as_str() {
            Some(text) if !text.is_empty() => text,
            _ => {
                return fail(format!(
                    "packages[{index}] must be a non-empty string, found {}",
                    repr(Some(name))
                ));
            }
        };
        if seen.contains(&text) {
            return fail(format!("packages[{index}] repeats {}", repr(Some(name))));
        }
        seen.push(text);
    }
    Ok(seen.into_iter().map(str::to_owned).collect())
}

/// The message `read_release_packages` gives a file it could not open.
pub fn release_packages_unreadable(source: &str, error: &std::io::Error) -> PlanError {
    PlanError::Runtime(format!(
        "release packages file {source}: unreadable: {}",
        os_error(error, source)
    ))
}

/// `read_accepted_cells`: the verified per-cell result set, returned as the
/// document's entries.
///
/// The reference checks each entry with `{"package", "environment", "gate"} -
/// set(entry or {})`, so an entry passes when it is an object holding those
/// keys, and also when it is a list holding those strings; that is preserved.
///
/// # Errors
///
/// A runtime error when the document is not a list, or an entry lacks a
/// field (or cannot be iterated, as the reference's `TypeError` reports).
pub fn read_accepted_cells(bytes: &[u8]) -> Result<Vec<Json>> {
    let document = load_text_document(bytes)?;
    let Json::Array(entries) = document else {
        return Err(PlanError::Runtime(format!(
            "accepted cells must be a JSON list, got {}",
            type_name(&document)
        )));
    };
    const REQUIRED: [&str; 3] = ["environment", "gate", "package"];
    for entry in &entries {
        let present = |name: &str| -> Result<bool> {
            Ok(match entry {
                Json::Object(object) => object.contains(name),
                Json::Array(items) => {
                    if let Some(unhashable) = items.iter().find(|item| matches!(item, Json::Array(_) | Json::Object(_))) {
                        return Err(PlanError::Runtime(format!(
                            "unhashable type: '{}'",
                            type_name(unhashable)
                        )));
                    }
                    items.iter().any(|item| item.as_str() == Some(name))
                }
                // A one-character string's set is its characters; no field
                // name is one character.
                Json::String(_) | Json::Null => false,
                Json::Bool(false) => false,
                Json::Number(number) if number.as_f64() == 0.0 => false,
                other => {
                    return Err(PlanError::Runtime(format!(
                        "'{}' object is not iterable",
                        type_name(other)
                    )));
                }
            })
        };
        let mut missing = Vec::new();
        for name in REQUIRED {
            if !present(name)? {
                missing.push(repr_str(name));
            }
        }
        if !missing.is_empty() {
            return Err(PlanError::Runtime(format!(
                "accepted cell {} is missing [{}]",
                repr(Some(entry)),
                missing.join(", ")
            )));
        }
    }
    Ok(entries)
}

/// `read_known_failures`: the verified post-merge failures of a decision for
/// exactly this carried plan. `plan_text` is the carried plan's text as read,
/// whose identity the decision must cite.
///
/// # Errors
///
/// A runtime error naming `source` for a decision of another plan or scope,
/// a malformed failure, or a repeated cell.
pub fn read_known_failures(source: &str, bytes: &[u8], plan_text: &str, plan: &Json) -> Result<Vec<Json>> {
    let document = load_text_document(bytes)?;
    let refuse = || {
        Err(PlanError::Runtime(format!(
            "{source}: known failures require a decision for this exact main plan"
        )))
    };
    let (Json::Object(decision), Json::Object(carried)) = (&document, plan) else {
        return refuse();
    };
    let plan_digest = identity(plan_text);
    let event = carried.get("event").and_then(Json::as_str);
    if decision.get("kind").and_then(Json::as_str) != Some("decision")
        || !is_version(decision.get("schema_version"), 1)
        || decision.get("scope").and_then(Json::as_str) != Some("main")
        || !python_eq(decision.get("head"), carried.get("head"))
        || decision.get("plan_sha256").and_then(Json::as_str) != Some(plan_digest.as_str())
        || !matches!(event, Some("push" | "workflow_dispatch"))
    {
        return refuse();
    }
    let Some(Json::Array(failures)) = decision.get("known_failures") else {
        return Err(PlanError::Runtime(format!("{source}: /known_failures must be a list")));
    };
    let mut seen: Vec<[&str; 3]> = Vec::new();
    for (index, failure) in failures.iter().enumerate() {
        let problems = known_failure_problems(&format!("{source} /known_failures/{index}"), failure);
        if let Some(problem) = problems.into_iter().next() {
            return Err(PlanError::Runtime(problem));
        }
        let object = failure.as_object().expect("known_failure_problems requires an object");
        let field = |name: &str| object.get(name).and_then(Json::as_str).unwrap_or_default();
        let key = [field("package"), field("environment"), field("gate")];
        if seen.contains(&key) {
            return Err(PlanError::Runtime(format!(
                "{source}: /known_failures/{index} repeats ({}, {}, {})",
                repr_str(key[0]),
                repr_str(key[1]),
                repr_str(key[2])
            )));
        }
        seen.push(key);
    }
    Ok(failures.clone())
}

/// `read_blocking_evidence`: the verifier's sorted blocking dispositions for
/// `plan`. Each entry must name a cell of `plan` that no accepted pass in
/// `accepted_cells` also satisfies.
///
/// # Errors
///
/// A runtime error naming `source` and the entry's location for the first
/// problem, or the carried plan's first validation problem.
pub fn read_blocking_evidence(
    source: &str,
    bytes: &[u8],
    plan: &Json,
    accepted_cells: &[Json],
    today: PolicyDate,
) -> Result<Vec<Json>> {
    if let Some(problem) = validate_resolved_plan(plan, today, false).into_iter().next() {
        return Err(PlanError::Runtime(format!("the plan to apply evidence to is invalid: {problem}")));
    }
    let document = load_text_document(bytes)?;
    let Json::Array(entries) = document else {
        return Err(PlanError::Runtime(format!(
            "{source}: blocking evidence must be a JSON list, got {}",
            type_name(&document)
        )));
    };
    const KEYS: [&str; 3] = ["package", "environment", "gate"];
    let cell_key = |object: &Object| -> [String; 3] {
        KEYS.map(|name| object.get(name).and_then(Json::as_str).unwrap_or_default().to_owned())
    };
    let planned: Vec<[String; 3]> = plan
        .as_object()
        .and_then(|plan| plan.get("cells"))
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_object)
        .map(cell_key)
        .collect();
    let mut accepted: Vec<[Option<&Json>; 3]> = Vec::new();
    for entry in accepted_cells {
        let Json::Object(entry) = entry else {
            return Err(PlanError::Runtime(format!(
                "'{}' object has no attribute 'get'",
                type_name(entry)
            )));
        };
        if entry.get("outcome").and_then(Json::as_str) == Some("pass") {
            accepted.push(KEYS.map(|name| entry.get(name)));
        }
    }
    let mut previous: Option<[String; 3]> = None;
    for (index, entry) in entries.iter().enumerate() {
        let place = format!("{source} /{index}");
        if let Some(problem) = blocking_evidence_problems(&place, entry, &KEYS).into_iter().next() {
            return Err(PlanError::Runtime(problem));
        }
        let key = cell_key(entry.as_object().expect("blocking_evidence_problems requires an object"));
        if let Some(previous) = &previous
            && key <= *previous
        {
            let relation = if key == *previous { "repeats" } else { "is out of order after" };
            return Err(PlanError::Runtime(format!(
                "{place} {relation} {}; entries are sorted and unique by package, environment, gate",
                previous.join("/")
            )));
        }
        if !planned.contains(&key) {
            return Err(PlanError::Runtime(format!(
                "{place} names {}, which is not a cell of the plan",
                key.join("/")
            )));
        }
        if accepted
            .iter()
            .any(|cell| cell.iter().zip(&key).all(|(value, part)| value.and_then(|value| value.as_str()) == Some(part)))
        {
            return Err(PlanError::Runtime(format!(
                "{place} blocks {}, which the accepted cells also pass",
                key.join("/")
            )));
        }
        previous = Some(key);
    }
    Ok(entries)
}

/// `read_evidence_rejections`: the coded reasons published evidence was
/// refused.
///
/// # Errors
///
/// A runtime error when the document is not a list of strings.
pub fn read_evidence_rejections(bytes: &[u8]) -> Result<Vec<String>> {
    let document = load_text_document(bytes)?;
    let strings = document
        .as_array()
        .and_then(|items| items.iter().map(|item| item.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>());
    strings.ok_or_else(|| PlanError::runtime("evidence rejections must be a JSON list of strings"))
}

/// `read_release_comparison`: the forge comparison document for the planned
/// `head`, returned as loaded.
///
/// A `verified` comparison carries every optional field and a non-empty
/// sorted package set; an `ordinary` one carries none; an `unavailable` one
/// may name its pull request.
///
/// # Errors
///
/// A runtime error, located as `release_path.ReleasePathError` locates it
/// (`release comparison.pr: must be positive, found 0`), for any shape the
/// comparison client never writes.
pub fn read_release_comparison(bytes: &[u8], head: &str) -> Result<Object> {
    const PLACE: &str = "release comparison";
    const REQUIRED: [&str; 4] = ["schema_version", "head", "outcome", "reason"];
    const OPTIONAL: [&str; 5] = ["pr", "base", "base_tree", "head_tree", "packages"];
    let located = |path: &str, message: String| PlanError::Runtime(format!("{path}: {message}"));
    let document = load_text_document(bytes)?;
    let Json::Object(document) = document else {
        return Err(located(PLACE, format!("must be an object, found {}", type_name(&document))));
    };
    for (key, item) in document.iter() {
        let name = key.to_string_lossy();
        if !REQUIRED.contains(&name.as_str()) && !OPTIONAL.contains(&name.as_str()) {
            return Err(located(&format!("{PLACE}.{name}"), "is not a field of this document".to_owned()));
        }
        if item.is_null() {
            return Err(located(
                &format!("{PLACE}.{name}"),
                "is null; an optional field is omitted, never null".to_owned(),
            ));
        }
    }
    if let Some(absent) = REQUIRED.iter().find(|name| !document.contains(name)) {
        return Err(located(&format!("{PLACE}.{absent}"), "is absent".to_owned()));
    }
    if required_int(&document, "schema_version")? != Some(1) {
        return Err(PlanError::Runtime(format!("{PLACE}.schema_version must be 1")));
    }
    if required_sha(&document, "head")? != head {
        return Err(PlanError::Runtime(format!("{PLACE}.head is not the planned head")));
    }
    let outcomes: Vec<&str> = COMPARISON_REASONS.iter().map(|(outcome, _)| *outcome).collect();
    let outcome = one_of(document.get("outcome"), &format!("{PLACE}.outcome"), &outcomes)?;
    let reasons = COMPARISON_REASONS
        .iter()
        .find(|(name, _)| *name == outcome)
        .map(|(_, reasons)| *reasons)
        .unwrap_or_default();
    one_of(document.get("reason"), &format!("{PLACE}.reason"), reasons)?;
    let carried: Vec<&str> = OPTIONAL.iter().copied().filter(|key| document.contains(key)).collect();
    if outcome == "ordinary" && !carried.is_empty() {
        return Err(PlanError::Runtime(format!("{PLACE} is ordinary and carries {}", carried.join(", "))));
    }
    if outcome == "unavailable" && !(carried.is_empty() || carried == ["pr"]) {
        return Err(PlanError::Runtime(format!("{PLACE} is unavailable and carries more than its pull request")));
    }
    if outcome == "verified" && carried != OPTIONAL {
        let mut lacking: Vec<&str> = OPTIONAL.iter().copied().filter(|key| !carried.contains(key)).collect();
        lacking.sort_unstable();
        return Err(PlanError::Runtime(format!("{PLACE} is verified and lacks {}", lacking.join(", "))));
    }
    if document.contains("pr") {
        let pr = required_int(&document, "pr").map_err(|error| match error {
            PlanError::Runtime(message) => PlanError::Runtime(format!("{PLACE}.{message}")),
            usage => usage,
        })?;
        if let Some(value) = pr.filter(|value| *value <= 0) {
            return Err(located(&format!("{PLACE}.pr"), format!("must be positive, found {value}")));
        }
    }
    if outcome == "verified" {
        for key in ["base", "base_tree", "head_tree"] {
            required_sha(&document, key)?;
        }
        let where_packages = format!("{PLACE}.packages");
        let Some(Json::Array(items)) = document.get("packages") else {
            return Err(located(
                &where_packages,
                format!("must be a list, found {}", type_name_of(document.get("packages"))),
            ));
        };
        let mut names = Vec::with_capacity(items.len());
        for (index, item) in items.iter().enumerate() {
            match item.as_str() {
                Some(name) if !name.is_empty() => names.push(name),
                _ => {
                    return Err(located(
                        &format!("{where_packages}[{index}]"),
                        format!("must be a non-empty string, found {}", repr(Some(item))),
                    ));
                }
            }
        }
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        if names.is_empty() || names != sorted {
            return Err(PlanError::Runtime(format!("{PLACE}.packages must be a non-empty, sorted set of names")));
        }
    }
    Ok(document)
}

/// `release_path.req_int`: the member as an integer. `None` for an integer
/// beyond `i64`, which no comparison carries; it compares unequal to every
/// expected value, as the reference's arbitrary-precision `int` would.
fn required_int(document: &Object, key: &str) -> Result<Option<i64>> {
    let value = present(document, key)?;
    match value {
        Json::Number(number) if number.is_integer() => {
            Ok(number.integer_text().and_then(|text| text.parse().ok()))
        }
        other => Err(PlanError::Runtime(format!("{key}: must be an integer, found {}", type_name(other)))),
    }
}

/// `release_path.req_sha`: the member as a full lowercase 40-digit SHA.
fn required_sha<'a>(document: &'a Object, key: &str) -> Result<&'a str> {
    let value = present(document, key)?;
    let Some(text) = value.as_str() else {
        return Err(PlanError::Runtime(format!("{key}: must be a string, found {}", type_name(value))));
    };
    if text.is_empty() {
        return Err(PlanError::Runtime(format!("{key}: must not be empty")));
    }
    if text.len() != 40 || !text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(PlanError::Runtime(format!(
            "{key}: must be a full 40-digit commit SHA, found {}",
            repr_str(text)
        )));
    }
    Ok(text)
}

fn present<'a>(document: &'a Object, key: &str) -> Result<&'a Json> {
    match document.get(key) {
        None => Err(PlanError::Runtime(format!("{key}: is absent"))),
        Some(Json::Null) => Err(PlanError::Runtime(format!("{key}: is null"))),
        Some(value) => Ok(value),
    }
}

/// `release_path._one_of`.
fn one_of<'a>(value: Option<&'a Json>, place: &str, allowed: &[&str]) -> Result<&'a str> {
    match value.and_then(Json::as_str) {
        Some(text) if allowed.contains(&text) => Ok(text),
        _ => {
            let listed: Vec<String> = allowed.iter().copied().map(repr_str).collect();
            Err(PlanError::Runtime(format!(
                "{place}: must be one of [{}], found {}",
                listed.join(", "),
                repr(value)
            )))
        }
    }
}

// ---------------------------------------------------------------------------
// The constraint store
// ---------------------------------------------------------------------------

/// `read_prohibitions` over `constraints.load(directory)`: each environment a
/// binding record forbids, as `{owner, reason, expiry, source}` with `source`
/// the record's file name.
///
/// Binding records are the active ones (in path order) and then the malformed
/// ones that still spell an environment; a later record for the same
/// environment replaces an earlier one's value but keeps its position, as the
/// reference's dict comprehension does. The planner passes no repository or
/// branch, so every well-formed record applies; an expired one (its expiry
/// before `today`) does not bind. A missing store, or a path that is not a
/// directory, holds none.
///
/// # Errors
///
/// A runtime error (`constraints.StoreError`) when the store exists but a
/// directory or record cannot be read.
pub fn read_prohibitions(directory: &Path, today: PolicyDate) -> Result<Object> {
    let store_error = |path: &Path, error: &std::io::Error| {
        PlanError::Runtime(format!(
            "cannot read the constraint store at {}: {}",
            path.display(),
            os_error(error, &path.display().to_string())
        ))
    };
    if directory.as_os_str().is_empty() {
        return Ok(Object::new());
    }
    match std::fs::metadata(directory) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Ok(Object::new()),
        Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => {
            return Ok(Object::new());
        }
        Err(error) => return Err(store_error(directory, &error)),
    }
    let mut records = Vec::new();
    walk_store(directory, &mut records).map_err(|(path, error)| store_error(&path, &error))?;
    let order = |path: &Path| -> Vec<String> {
        path.strip_prefix(directory)
            .unwrap_or(path)
            .components()
            .map(|part| {
                let text = part.as_os_str().to_string_lossy();
                if cfg!(windows) { text.to_lowercase() } else { text.into_owned() }
            })
            .collect()
    };
    records.sort_by_cached_key(|path| order(path));
    let mut active = Vec::new();
    let mut malformed = Vec::new();
    for path in records {
        let data = std::fs::read(&path).map_err(|error| store_error(&path, &error))?;
        let document = load_constraint(&data);
        match document.as_ref().map(|document| (document, validate_constraint(document))) {
            Some((_, Some(expiry))) if expiry < today => {}
            Some((document, Some(_))) => active.push((path, document.clone())),
            Some((document, None)) => malformed.push((path, Some(document.clone()))),
            None => malformed.push((path, None)),
        }
    }
    let active = active.into_iter().map(|(path, document)| (path, Some(document)));
    let mut prohibitions = Object::new();
    for (path, document) in active.chain(malformed) {
        let Some(Json::Object(record)) = document else { continue };
        let Some(environment) = record.get("environment").and_then(Json::as_str).filter(|name| !name.is_empty()) else {
            continue;
        };
        let member = |name: &str| record.get(name).cloned().unwrap_or_else(|| Json::string(""));
        let source = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let entry = crate::obj! {
            "owner" => member("owner"),
            "reason" => member("reason"),
            "expiry" => member("expiry"),
            "source" => source,
        };
        prohibitions.insert(environment, entry);
    }
    Ok(prohibitions)
}

/// `constraints._record_paths`' walk: every entry named `*.json` (a
/// directory too, which then fails to read, as the reference's does),
/// without descending symlinked directories.
fn walk_store(directory: &Path, found: &mut Vec<PathBuf>) -> std::result::Result<(), (PathBuf, std::io::Error)> {
    let failed = |error| (directory.to_path_buf(), error);
    for entry in std::fs::read_dir(directory).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let suffix: String = name.chars().rev().take(5).collect::<Vec<_>>().into_iter().rev().collect();
        let suffix = if cfg!(windows) { suffix.to_lowercase() } else { suffix };
        if suffix == ".json" {
            found.push(entry.path());
        }
        if entry.file_type().map_err(failed)?.is_dir() {
            walk_store(&entry.path(), found)?;
        }
    }
    Ok(())
}

/// `constraints.loads_strict`: the record's document, or `None` when it is
/// not one JSON value of UTF-8 text. Beyond the shared loader, a lone
/// surrogate and an integer too large for a double are refused, as the Rust
/// hook reader refuses them.
fn load_constraint(data: &[u8]) -> Option<Json> {
    fn representable(value: &Json) -> bool {
        match value {
            Json::String(text) => text.as_str().is_some(),
            Json::Number(number) => number.as_f64().is_finite(),
            Json::Array(items) => items.iter().all(representable),
            Json::Object(object) => object.iter().all(|(key, item)| key.as_str().is_some() && representable(item)),
            Json::Null | Json::Bool(_) => true,
        }
    }
    load_strict(data, INPUT_SIZE_LIMIT).ok().filter(representable)
}

/// `constraints.validate_record`: the expiry of a valid record, or `None`
/// for a malformed one.
fn validate_constraint(document: &Json) -> Option<PolicyDate> {
    const REQUIRED: [&str; 4] = ["environment", "reason", "owner", "expiry"];
    const OPTIONAL: [&str; 3] = ["gate", "repository", "branch"];
    let record = document.as_object()?;
    if record.keys().any(|key| !REQUIRED.iter().chain(OPTIONAL.iter()).any(|name| key == name)) {
        return None;
    }
    let text = |name: &str| record.get(name).and_then(Json::as_str).filter(|value| !value.is_empty());
    for field in ["environment", "reason", "owner"] {
        text(field)?;
    }
    let expiry = PolicyDate::parse(text("expiry")?)?;
    for field in OPTIONAL {
        if record.get(field).is_some_and(|value| value.as_str().is_none()) {
            return None;
        }
    }
    Some(expiry)
}

// ---------------------------------------------------------------------------
// Python renderings
// ---------------------------------------------------------------------------

/// Decodes `Path.read_text` style, then loads with the strict loader, as
/// the reference reads every request input but the release packages file.
///
/// # Errors
///
/// A runtime error with the text of the reference's uncaught
/// `UnicodeDecodeError`, or the strict loader's message.
pub fn load_input(bytes: &[u8]) -> Result<Json> {
    load_text_document(bytes)
}

fn load_text_document(bytes: &[u8]) -> Result<Json> {
    if std::str::from_utf8(bytes).is_err() {
        return Err(PlanError::Runtime(unicode_decode_error(bytes)));
    }
    load_strict(bytes, INPUT_SIZE_LIMIT).map_err(|problem| PlanError::Runtime(problem.message))
}

/// Python's `UnicodeDecodeError` text for the first invalid sequence in
/// `bytes` (which must not be valid UTF-8).
pub fn unicode_decode_error(bytes: &[u8]) -> String {
    let Err(error) = std::str::from_utf8(bytes) else {
        return String::new();
    };
    let at = error.valid_up_to();
    let byte = bytes[at];
    match error.error_len() {
        None if bytes.len() - at > 1 => format!(
            "'utf-8' codec can't decode bytes in position {at}-{}: unexpected end of data",
            bytes.len() - 1
        ),
        None => format!("'utf-8' codec can't decode byte 0x{byte:02x} in position {at}: unexpected end of data"),
        Some(_) => {
            let reason = if matches!(byte, 0x80..=0xc1 | 0xf5..=0xff) {
                "invalid start byte"
            } else {
                "invalid continuation byte"
            };
            format!("'utf-8' codec can't decode byte 0x{byte:02x} in position {at}: {reason}")
        }
    }
}

/// Python's `str(OSError)` for a failure on `path`:
/// `[Errno 2] No such file or directory: 'path'`.
pub fn os_error(error: &std::io::Error, path: &str) -> String {
    let text = error.to_string();
    match error.raw_os_error() {
        Some(code) => {
            let reason = text
                .strip_suffix(&format!(" (os error {code})"))
                .unwrap_or(&text);
            format!("[Errno {code}] {reason}: {}", repr_str(path))
        }
        None => text,
    }
}

/// Python's `type(value).__name__` for a loaded value.
pub fn type_name(value: &Json) -> &'static str {
    match value {
        Json::Null => "NoneType",
        Json::Bool(_) => "bool",
        Json::Number(number) if number.is_integer() => "int",
        Json::Number(_) => "float",
        Json::String(_) => "str",
        Json::Array(_) => "list",
        Json::Object(_) => "dict",
    }
}

/// [`type_name`] of a `dict.get` result, `None` being absent.
pub fn type_name_of(value: Option<&Json>) -> &'static str {
    value.map_or("NoneType", type_name)
}

/// `schema.is_version`: exactly the integer `expected`, never a float or a
/// boolean.
pub fn is_version(value: Option<&Json>, expected: u64) -> bool {
    matches!(value, Some(Json::Number(number)) if number.is_integer() && number.as_u64() == Some(expected))
}

/// Python `==` between two loaded values, where `1 == 1.0` and `True == 1`.
fn python_eq(left: Option<&Json>, right: Option<&Json>) -> bool {
    let numeric = |value: Option<&Json>| match value {
        Some(Json::Number(number)) => Some(number.as_f64()),
        Some(Json::Bool(flag)) => Some(f64::from(u8::from(*flag))),
        _ => None,
    };
    match (numeric(left), numeric(right)) {
        (Some(left), Some(right)) => left == right,
        _ => left.unwrap_or(&Json::Null) == right.unwrap_or(&Json::Null),
    }
}

/// Python `repr` of a loaded value; an absent member (`dict.get`) is `None`.
pub fn repr(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_owned(),
        Some(Json::Bool(true)) => "True".to_owned(),
        Some(Json::Bool(false)) => "False".to_owned(),
        Some(Json::String(text)) => repr_string(text),
        Some(Json::Number(number)) => match number.integer_text() {
            Some(digits) => digits.to_owned(),
            None => float_repr(number.as_f64()),
        },
        Some(Json::Array(items)) => {
            let items: Vec<String> = items.iter().map(|item| repr(Some(item))).collect();
            format!("[{}]", items.join(", "))
        }
        Some(Json::Object(object)) => {
            let members: Vec<String> = object
                .iter()
                .map(|(key, value)| format!("{}: {}", repr_string(key), repr(Some(value))))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
    }
}

/// Python `repr(str)`.
pub fn repr_str(text: &str) -> String {
    repr_string(&JsonString::from(text))
}

fn repr_string(text: &JsonString) -> String {
    let has = |wanted: char| text.code_points().any(|point| point == u32::from(wanted));
    let quote = if has('\'') && !has('"') { '"' } else { '\'' };
    let mut result = String::new();
    result.push(quote);
    for point in text.code_points() {
        match char::from_u32(point) {
            Some(character) if character == quote || character == '\\' => {
                result.push('\\');
                result.push(character);
            }
            Some('\t') => result.push_str("\\t"),
            Some('\n') => result.push_str("\\n"),
            Some('\r') => result.push_str("\\r"),
            _ if point < 0x20 || point == 0x7f => result.push_str(&format!("\\x{point:02x}")),
            Some(character) if point < 0x7f => result.push(character),
            Some(character) if point > 0xa0 && !character.is_control() && !character.is_whitespace() => {
                result.push(character);
            }
            _ if point <= 0xff => result.push_str(&format!("\\x{point:02x}")),
            _ if point <= 0xffff => result.push_str(&format!("\\u{point:04x}")),
            _ => result.push_str(&format!("\\U{point:08x}")),
        }
    }
    result.push(quote);
    result
}

/// Python `repr(float)`: the shortest round-trip digits, fixed notation for
/// decimal exponents in `(-4, 16]` and scientific (`1e+16`) otherwise.
fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if negative { "-" } else { "" };
    let point = exponent + 1;
    if -4 < point && point <= 16 {
        let fixed = if point <= 0 {
            format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
        } else if (point as usize) >= digits.len() {
            format!("{digits}{}.0", "0".repeat(point as usize - digits.len()))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
        format!("{sign}{fixed}")
    } else {
        let rest = &digits[1..];
        let mantissa = if rest.is_empty() { digits[..1].to_owned() } else { format!("{}.{rest}", &digits[..1]) };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        format!("{sign}{mantissa}e{exponent_sign}{:02}", exponent.unsigned_abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floats_render_as_python_repr() {
        for (value, expected) in [
            (1.0, "1.0"),
            (0.5, "0.5"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (1e-5, "1e-05"),
            (0.0001, "0.0001"),
            (-2.5e-7, "-2.5e-07"),
            (123.456, "123.456"),
        ] {
            assert_eq!(float_repr(value), expected, "{value}");
        }
    }

    #[test]
    fn strings_render_as_python_repr() {
        assert_eq!(repr_str("it's"), "\"it's\"");
        assert_eq!(repr_str("a\nb"), "'a\\nb'");
        assert_eq!(repr_str("x\u{7}"), "'x\\x07'");
    }

    #[test]
    fn decode_errors_render_as_python_text() {
        assert_eq!(
            unicode_decode_error(b"\xff"),
            "'utf-8' codec can't decode byte 0xff in position 0: invalid start byte"
        );
        assert_eq!(
            unicode_decode_error(b"a\xe2\x82"),
            "'utf-8' codec can't decode bytes in position 1-2: unexpected end of data"
        );
        assert_eq!(
            unicode_decode_error(b"\xe2(x"),
            "'utf-8' codec can't decode byte 0xe2 in position 0: invalid continuation byte"
        );
    }
}
