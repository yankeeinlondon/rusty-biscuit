//! Release comparisons: the trusted guard's verdict over a forge comparison,
//! and the narrower diff a conforming release selects.
//!
//! Ported from the retired Python planner's `changelog_input`, `release_comparison`,
//! `release_diff`, and `git_is_ancestor`, and of the parts of
//! `release_path.py` they call (`_guard` and its field checks, the
//! `ReleasePathError` location format). Release readiness itself
//! (`release_eligible_packages`) lives in [`crate::policy`].

use std::collections::BTreeSet;
use std::path::Path;

use evidence_client::plan_contract::release_verdict_problems;

use crate::diff::{ChangedPaths, git_changes};
use crate::discovery::Packages;
use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::host::{Revision, Tools, Workspace};
use crate::inputs::{RecipeChanges, committed_reader, declared_source_inputs, normalized_paths, test_input_references};
use crate::policy::truthy;
use crate::selection::anchors::Group;
use crate::selection::readers::{read_release_comparison, repr, repr_str, type_name};

/// What [`release_comparison`] reads from the request.
#[derive(Debug, Clone, Copy)]
pub struct ComparisonRequest<'a> {
    /// `--release-comparison`'s bytes.
    pub comparison: &'a [u8],
    /// `--release-guard`: the trusted guard executable.
    pub guard: &'a str,
    pub base: &'a str,
    pub head: &'a str,
    pub event: Option<&'a str>,
}

/// `release_path.ReleasePathError`: a message located by `path`.
fn located(path: &str, message: impl std::fmt::Display) -> PlanError {
    PlanError::Runtime(format!("{path}: {message}"))
}

/// The first of `changelogs` that compiled code at `head` embeds or a test
/// reads (`changelog_input`): the ordinary test-input search, over the
/// committed tree rather than the checkout, Markdown transclusion included,
/// and then what the committed tree's targets compile.
///
/// # Errors
///
/// A runtime error when Git cannot list or read the committed tree.
pub fn changelog_input(
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    head: &str,
    changelogs: &[String],
    packages: &Packages,
    policy: &Object,
) -> Result<Option<String>> {
    let root = workspace.root();
    let listing = tools.git(root, &["ls-tree", "-rz", "--name-only", head], b"")?;
    if listing.status != 0 {
        return Err(PlanError::Runtime(format!(
            "Command '['git', 'ls-tree', '-rz', '--name-only', {}]' returned non-zero exit status {}.",
            repr_str(head),
            listing.status
        )));
    }
    let tracked: BTreeSet<String> = listing
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .collect();
    let tops: BTreeSet<&str> =
        changelogs.iter().filter_map(|path| path.split_once('/').map(|(top, _)| top)).collect();
    let documents: Vec<String> = tracked
        .iter()
        .filter(|path| path.ends_with(".md") && tops.contains(path.split('/').next().unwrap_or_default()))
        .cloned()
        .collect();
    let mut include_slow = BTreeSet::new();
    for (name, record) in policy.iter() {
        if record.as_object().and_then(|record| record.get("l1_include_slow")).is_some_and(truthy) {
            include_slow.insert(name.to_string_lossy());
        }
    }
    let reader = committed_reader(tools, root, head, tracked);
    let references = test_input_references(
        changelogs,
        workspace,
        &packages.pairs(),
        &reader,
        &include_slow,
        &declared_source_inputs(policy)?,
        Some(&documents),
        &RecipeChanges::default(),
    )?;
    if let Some(reference) = references.into_iter().next() {
        return Ok(Some(reference.path));
    }
    // The compiler also embeds in forms that search does not read. A host
    // without the head's files cannot ask, and shares no selection it makes
    // from them.
    let Ok(Some(tree)) = tools.source_tree(root, Revision::Commit(head)) else { return Ok(None) };
    Ok(normalized_paths(changelogs).into_iter().find(|path| !tree.routes().embedders(path).is_empty()))
}

/// The plan's `release_comparison`, or `None` for an ordinary change
/// (`release_comparison`).
///
/// A verified forge comparison runs the trusted guard once over its base and
/// the planned head. Anything that cannot be verified (a malformed
/// comparison, a guard error, a verdict that binds other objects) is
/// `unavailable` with no verdict, so the selection stays ordinary, and the
/// reason is pushed to `diagnostics` as the reference prints it. A
/// conforming verdict whose package set differs from the comparison's, or
/// whose changelog compiled code reads, is `rejected` and keeps its verdict.
/// `applied_environments` is left empty for the caller to fill.
///
/// # Errors
///
/// None of its own: every failure the reference catches becomes
/// `unavailable`. The `Result` carries only errors it does not catch.
pub fn release_comparison(
    request: &ComparisonRequest<'_>,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    packages: &Packages,
    policy: &Object,
    diagnostics: &mut Vec<String>,
) -> Result<Option<Object>> {
    let mut result = crate::obj! {
        "head" => request.head,
        "outcome" => "unavailable",
        "reason" => "comparison-unavailable",
        "applied_environments" => Json::Array(Vec::new()),
    };
    let document = match read_release_comparison(request.comparison, request.head) {
        Ok(document) => document,
        Err(error) => {
            diagnostics.push(format!("release comparison: {error}"));
            return Ok(Some(result));
        }
    };
    let outcome = document.str_of("outcome").unwrap_or_default();
    if outcome == "ordinary" {
        return Ok(None);
    }
    if let Some(pr) = document.get("pr") {
        result.insert("pr", pr.clone());
    }
    if outcome == "unavailable" {
        result.insert("reason", document.get("reason").cloned().unwrap_or(Json::Null));
        return Ok(Some(result));
    }
    match verified_outcome(request, &document, &mut result, workspace, tools, packages, policy) {
        Ok(()) => Ok(Some(result)),
        Err(error) => {
            diagnostics.push(format!("release comparison: {error}"));
            result.remove("verdict");
            Ok(Some(result))
        }
    }
}

/// The verified half of [`release_comparison`]: settles `result` in place,
/// or fails with what the reference catches and reports.
fn verified_outcome(
    request: &ComparisonRequest<'_>,
    document: &Object,
    result: &mut Object,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    packages: &Packages,
    policy: &Object,
) -> Result<()> {
    let event = request.event;
    if !matches!(event, Some("pull_request" | "push" | "workflow_dispatch")) {
        let shown = event.map_or_else(|| "None".to_owned(), repr_str);
        return Err(PlanError::Runtime(format!("a release comparison does not apply to event {shown}")));
    }
    let base = document.require_str("base")?;
    if event == Some("pull_request") && base != request.base {
        return Err(PlanError::runtime("the comparison's base is not the pull request's base"));
    }
    result.insert("base", base);
    // `guard` binds the verdict's commits and trees to Git and its exit
    // status to its outcome; the forge comparison must name the same trees.
    let verdict = guard(tools, workspace.root(), request.guard, base, request.head)?;
    let problems = release_verdict_problems("release-guard", &Json::Object(verdict.clone()));
    if !problems.is_empty() {
        return Err(PlanError::Runtime(problems.join("; ")));
    }
    let trees = |object: &Object| (object.get("base_tree").cloned(), object.get("head_tree").cloned());
    if trees(&verdict) != trees(document) {
        return Err(PlanError::runtime("the guard and the forge comparison cite different trees"));
    }
    result.insert("verdict", verdict.clone());
    if verdict.str_of("outcome") == Some("rejected") {
        result.insert("outcome", "rejected");
        result.insert("reason", "guard-rejected");
        return Ok(());
    }
    let entries: Vec<&Object> = verdict.array_of("packages").unwrap_or_default().iter().filter_map(Json::as_object).collect();
    let names: Vec<Json> = entries.iter().map(|entry| entry.get("name").cloned().unwrap_or(Json::Null)).collect();
    if Some(names.as_slice()) != document.array_of("packages") {
        result.insert("outcome", "rejected");
        result.insert("reason", "package-selection");
        return Ok(());
    }
    let changelogs: Vec<String> = entries.iter().filter_map(|entry| entry.str_of("changelog").map(str::to_owned)).collect();
    match changelog_input(workspace, tools, request.head, &changelogs, packages, policy)? {
        Some(path) => {
            result.insert("outcome", "rejected");
            result.insert("reason", "changelog-input");
            result.insert("path", path);
        }
        None => {
            result.insert("outcome", "conforming");
            result.insert("reason", "verified");
        }
    }
    Ok(())
}

/// `release_path._guard`: `release-guard check` over `base..head`, its
/// verdict bound to Git's trees for both commits and its exit status to its
/// outcome.
///
/// # Errors
///
/// A runtime error located as `ReleasePathError` locates it.
pub fn guard(tools: &dyn Tools, root: &Path, executable: &str, base: &str, head: &str) -> Result<Object> {
    const WHERE: &str = "release-guard";
    let repo = root.to_string_lossy().into_owned();
    let args: Vec<String> = ["check", "--repo", &repo, "--base", base, "--head", head].map(str::to_owned).to_vec();
    let output = tools.run(root, executable, &args)?;
    let verdict = load_json(&output.stdout, WHERE)?;
    let fields = ["schema_version", "base", "base_tree", "head", "head_tree", "outcome", "packages", "paths", "violations"];
    let verdict = exact(&verdict, WHERE, &fields)?;
    let trees_argv = [format!("{base}^{{tree}}"), format!("{head}^{{tree}}")];
    let rev_parse = tools.git(root, &["rev-parse", &trees_argv[0], &trees_argv[1]], b"")?;
    if rev_parse.status != 0 {
        let stderr = String::from_utf8_lossy(&rev_parse.stderr).trim().to_owned();
        let message = if stderr.is_empty() { format!("exit {}", rev_parse.status) } else { stderr };
        return Err(located(&format!("git rev-parse {} {}", trees_argv[0], trees_argv[1]), message));
    }
    let trees: Vec<String> = String::from_utf8_lossy(&rev_parse.stdout)
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    if trees.len() != 2 {
        return Err(located(WHERE, "cannot resolve the compared trees"));
    }
    let tree = |text: &str| sha(&Json::string(text), "tree").map(str::to_owned);
    let expected = [base.to_owned(), head.to_owned(), tree(&trees[0])?, tree(&trees[1])?];
    let mut reported = Vec::with_capacity(4);
    for key in ["base", "head", "base_tree", "head_tree"] {
        reported.push(sha(present(verdict, key)?, key)?.to_owned());
    }
    if integer(present(verdict, "schema_version")?, "schema_version")? != Some(1) || reported != expected {
        return Err(located(WHERE, "guard verdict does not bind the exact committed comparison"));
    }
    let outcome = match verdict.get("outcome").and_then(Json::as_str) {
        Some(outcome @ ("conforming" | "rejected")) => outcome,
        other => {
            return Err(located(
                WHERE,
                format!("must be one of ['conforming', 'rejected'], found {}", repr(other.map(Json::string).as_ref())),
            ));
        }
    };
    let expected_status = if outcome == "conforming" { 0 } else { 1 };
    if output.status != expected_status {
        return Err(located(WHERE, format!("exit {} disagrees with {outcome}", output.status)));
    }
    let paths = verdict.get("paths").unwrap_or(&Json::Null);
    let Some(paths) = paths.as_array() else {
        return Err(located("release-guard.paths", format!("must be a list, found {}", type_name(paths))));
    };
    for (index, item) in paths.iter().enumerate() {
        if !item.as_str().is_some_and(|text| !text.is_empty()) {
            return Err(located(
                &format!("release-guard.paths[{index}]"),
                format!("must be a non-empty string, found {}", repr(Some(item))),
            ));
        }
    }
    let (Some(packages), Some(violations)) = (verdict.array_of("packages"), verdict.array_of("violations")) else {
        return Err(located(WHERE, "packages and violations must be lists"));
    };
    let mut names = Vec::new();
    for package in packages {
        let package = exact(package, WHERE, &["name", "manifest", "changelog", "from", "to"])?;
        for (key, value) in package.iter() {
            non_empty_str(value, &key.to_string_lossy())?;
        }
        for key in ["manifest", "changelog"] {
            literal_path(package.str_of(key).unwrap_or_default(), &format!("release-guard.{key}"))?;
        }
        names.push(package.str_of("name").unwrap_or_default().to_owned());
    }
    for violation in violations {
        let violation = exact(violation, WHERE, &["path", "code", "detail"])?;
        for key in ["code", "detail"] {
            non_empty_str(present(violation, key)?, key)?;
        }
        if violation.str_of("path").is_none() {
            return Err(located(WHERE, "violation path must be a string"));
        }
    }
    let mut unique = names.clone();
    unique.sort();
    unique.dedup();
    if names != unique || (outcome == "conforming" && (names.is_empty() || !violations.is_empty())) {
        return Err(located(WHERE, "guard reported inconsistent package selection or violations"));
    }
    Ok(verdict.clone())
}

/// `release_path.load_json`: one strict JSON document. The message after
/// `invalid JSON:` is the strict loader's; for an empty answer it is
/// Python's `json` text.
fn load_json(bytes: &[u8], source: &str) -> Result<Json> {
    let text = String::from_utf8_lossy(bytes);
    if text.trim().is_empty() {
        let column = text.chars().count() + 1;
        return Err(located(
            source,
            format!("invalid JSON: Expecting value: line 1 column {column} (char {})", column - 1),
        ));
    }
    evidence_client::canonical::load_strict(text.as_bytes(), evidence_client::plan_contract::PLAN_SIZE_LIMIT)
        .map_err(|problem| located(source, format!("invalid JSON: {}", problem.message)))
}

/// `release_path._exact`: `value` as an object holding every `required`
/// field, nothing else, and no null.
fn exact<'a>(value: &'a Json, place: &str, required: &[&str]) -> Result<&'a Object> {
    let Some(object) = value.as_object() else {
        return Err(located(place, format!("must be an object, found {}", type_name(value))));
    };
    for (key, item) in object.iter() {
        let key = key.to_string_lossy();
        if !required.contains(&key.as_str()) {
            return Err(located(&format!("{place}.{key}"), "is not a field of this document"));
        }
        if item.is_null() {
            return Err(located(&format!("{place}.{key}"), "is null; an optional field is omitted, never null"));
        }
    }
    if let Some(absent) = required.iter().find(|key| !object.contains(key)) {
        return Err(located(&format!("{place}.{absent}"), "is absent"));
    }
    Ok(object)
}

fn present<'a>(object: &'a Object, key: &str) -> Result<&'a Json> {
    match object.get(key) {
        None => Err(located(key, "is absent")),
        Some(Json::Null) => Err(located(key, "is null")),
        Some(value) => Ok(value),
    }
}

/// `release_path.req_str` of an already-present value.
fn non_empty_str<'a>(value: &'a Json, place: &str) -> Result<&'a str> {
    let Some(text) = value.as_str() else {
        return Err(located(place, format!("must be a string, found {}", type_name(value))));
    };
    if text.is_empty() {
        return Err(located(place, "must not be empty"));
    }
    Ok(text)
}

/// `release_path.req_sha` of an already-present value.
fn sha<'a>(value: &'a Json, place: &str) -> Result<&'a str> {
    let text = non_empty_str(value, place)?;
    if text.len() != 40 || !text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(located(place, format!("must be a full 40-digit commit SHA, found {}", repr_str(text))));
    }
    Ok(text)
}

/// `release_path.req_int` of an already-present value; `None` for an
/// integer beyond `i64`, which compares unequal to every expected value.
fn integer(value: &Json, place: &str) -> Result<Option<i64>> {
    match value {
        Json::Number(number) if number.is_integer() => Ok(number.integer_text().and_then(|text| text.parse().ok())),
        other => Err(located(place, format!("must be an integer, found {}", type_name(other)))),
    }
}

/// `release_path._literal_path`.
fn literal_path(path: &str, place: &str) -> Result<()> {
    if path == "." {
        return Ok(());
    }
    if path.split('/').any(|component| matches!(component, "" | "." | ".."))
        || path.chars().any(|c| matches!(c, '\\' | ':' | '\0' | '\n' | '\r'))
    {
        return Err(located(place, format!("invalid repository path {}", repr_str(path))));
    }
    Ok(())
}

/// Which environments [`release_diff`] narrowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Narrowed {
    /// The plan's one range was narrowed: every planned environment.
    All,
    /// These environments' groups were narrowed (possibly none), sorted.
    Environments(Vec<String>),
}

/// Narrows a conforming release's selection to the work before its tested
/// base (`release_diff`).
///
/// A pull request at exactly base..head owes nothing; a push's direct range,
/// or an incremental anchor group, whose start is the tested base or an
/// ancestor of it owes the diff from that start to the tested base.
/// Recomputing that diff keeps an earlier edit to a file the release also
/// touched, which subtracting the release's paths would lose. Full groups,
/// incomparable anchors, an explicit full run, and every other event keep
/// their ordinary selection. The diff replaces `changes` (one range) or each
/// narrowed group's, which keeps its untrimmed `inventory`.
///
/// # Errors
///
/// As [`git_changes`], or when Git cannot be run.
#[allow(clippy::too_many_arguments)]
pub fn release_diff(
    comparison: Option<&Object>,
    force_all: bool,
    event: Option<&str>,
    base: &str,
    changes: &mut ChangedPaths,
    groups: Option<&mut Vec<Group>>,
    root: &Path,
    tools: &dyn Tools,
) -> Result<Narrowed> {
    let nothing = Ok(Narrowed::Environments(Vec::new()));
    let Some(comparison) = comparison.filter(|comparison| comparison.str_of("outcome") == Some("conforming")) else {
        return nothing;
    };
    if force_all {
        return nothing;
    }
    let tested = comparison.require_str("base")?;
    let Some(groups) = groups else {
        let debt = if event == Some("pull_request") {
            ChangedPaths::default()
        } else if event == Some("push") && base != crate::NULL_OID && git_is_ancestor(base, tested, root, tools)? {
            git_changes(base, tested, root, tools)?
        } else {
            return nothing;
        };
        *changes = debt;
        return Ok(Narrowed::All);
    };
    if !matches!(event, Some("push" | "workflow_dispatch")) {
        return nothing;
    }
    let mut applied = Vec::new();
    for group in groups.iter_mut() {
        if group.full {
            continue;
        }
        let anchor = group
            .anchors
            .iter()
            .next()
            .and_then(|(_, entry)| entry.as_object())
            .and_then(|entry| entry.str_of("anchor"))
            .unwrap_or_default()
            .to_owned();
        if !git_is_ancestor(&anchor, tested, root, tools)? {
            continue;
        }
        group.inventory = Some((group.files.clone(), group.deleted.clone()));
        let narrowed = git_changes(&anchor, tested, root, tools)?;
        group.files = narrowed.changed;
        group.deleted = narrowed.deleted;
        group.renamed_from = narrowed.renamed_from;
        applied.extend(group.environments.iter().cloned());
    }
    applied.sort();
    Ok(Narrowed::Environments(applied))
}

/// `git merge-base --is-ancestor base head` (`git_is_ancestor`).
///
/// # Errors
///
/// When Git cannot be run.
pub fn git_is_ancestor(base: &str, head: &str, root: &Path, tools: &dyn Tools) -> Result<bool> {
    Ok(tools.git(root, &["merge-base", "--is-ancestor", base, head], b"")?.status == 0)
}
