//! The tests `main` still owes, derived from the lists of what landed.
//!
//! Every pull request (and every direct push) brings one stored list
//! ([`crate::plan_publication::publish_commit_plan`]). Its entries are required
//! on each system the list names. An entry is *closed* on a system by a
//! qualifying pass for its inputs as they landed, or as they are at any later
//! commit of `main`; otherwise it is *open*.
//!
//! Nothing records that an entry is open. [`derive`] reads, for each system,
//! the commit of `main` it has nothing open before
//! ([`CompleteThrough`], `rb/complete/<environment>.json`), walks `main` from
//! there to the head, and evaluates every list that landed on the way. A
//! failed, cancelled, or never started run therefore leaves its entries open
//! with nothing written. [`advance`] moves the commit forward once no earlier
//! entry is open. See `evidence-client/docs/open-work.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::UNIX_EPOCH;

use bytes::Bytes;

use crate::canonical::{Json, Object, Problem};
use crate::client::Services;
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, ENVIRONMENTS, Fields, GATES, array, count, git_object, nested,
    positive, problem, sha256, string,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, Keys, RepositoryContext, Scope};
use crate::plan_contract::load_document;
use crate::promotion::{Merged, PromotionRequest, every_merged, promote};
use crate::qualification::{CellState, Plan, PlannedCell, VerificationRequest, evaluate};
use crate::storage::append::APPEND_ROUNDS;
use crate::storage::plans::get_commit_plan;
use crate::storage::{ETag, ObjectStore, PutOutcome};

pub const OPEN_WORK_KIND: &str = "open_work";
pub const OPEN_WORK_SCHEMA_VERSION: u32 = 1;

/// Commits of `main` one derivation walks before it stops with an error.
pub const LANDED_COMMIT_BOUND: usize = 1_000;

/// The largest open-work document read. It embeds the lists it names.
const OPEN_WORK_SIZE_LIMIT: usize = 256 * 1024 * 1024;

/// A commit of `main` with nothing open at or before it on one system
/// (`complete_through` version 1), at `complete/<environment>.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompleteThrough {
    pub environment: String,
    pub commit: ObjectId,
    /// Unix seconds when it was stored.
    pub recorded_at: u64,
}

impl Document for CompleteThrough {
    const KIND: &'static str = "complete_through";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let environment = fields.required("environment", environment);
        let commit = fields.required("commit", git_object);
        let recorded_at = fields.required("recorded_at", positive);
        Some(Self { environment: environment?, commit: ObjectId(commit?), recorded_at: recorded_at? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("environment", self.environment.as_str())
            .insert("commit", self.commit.0.as_str())
            .insert("recorded_at", Json::uint(self.recorded_at));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.commit.to_raw().is_none() {
            problems.push(problem("invalid-field", "/commit", "must be a 40-digit lowercase commit ID"));
        }
        if self.recorded_at == 0 {
            problems.push(problem("invalid-field", "/recorded_at", "must be positive"));
        }
        problems
    }
}

fn environment(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    known(value, pointer, ENVIRONMENTS)
}

fn gate(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    known(value, pointer, GATES)
}

fn known(value: &Json, pointer: &str, allowed: &[&str]) -> Result<String, Vec<Problem>> {
    let text = string(value, pointer)?;
    if allowed.contains(&text.as_str()) {
        return Ok(text);
    }
    Err(vec![problem("invalid-field", pointer, format_args!("is {text:?}, not one of {}", allowed.join(", ")))])
}

/// A list that landed on `main`.
#[derive(Debug, Clone, PartialEq)]
pub struct LandedList {
    /// The commit of `main` the list's change landed at.
    pub commit: ObjectId,
    /// `None` for a direct push.
    pub pull_request: Option<u64>,
    /// The commit the list was computed for: the pull request's head, or
    /// `commit` itself for a direct push.
    pub list_head: ObjectId,
    pub plan_sha256: String,
    pub plan: Json,
}

/// One open entry: a cell of `lists[list]`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct OpenEntry {
    pub cell: CellKey,
    pub list: usize,
}

/// What `main` owes at `head` (`open_work` version 1), as `open-work read`
/// writes it and the planner reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenWork {
    pub head: ObjectId,
    /// The commit each asked-for system is complete through.
    pub complete: BTreeMap<String, ObjectId>,
    /// Every list with an open entry, in landing order.
    pub lists: Vec<LandedList>,
    /// Sorted by cell, then by list.
    pub open: Vec<OpenEntry>,
}

impl OpenWork {
    /// Reads a document written by [`Document::to_canonical`].
    ///
    /// # Errors
    ///
    /// `IncompatibleVersion` for another generation, else `InvalidInput`
    /// locating every problem; `source` names the document.
    pub fn from_bytes(bytes: &[u8], source: &str) -> Result<Self, EvidenceError> {
        let value = load_document(bytes)
            .map_err(|found| DocumentError::Invalid(vec![found]).into_input_error(source))?;
        Self::from_value(&value).map_err(|error| error.into_input_error(source))
    }
}

impl Document for OpenWork {
    const KIND: &'static str = OPEN_WORK_KIND;
    const MAX_BYTES: usize = OPEN_WORK_SIZE_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let head = fields.required("head", git_object);
        let complete = fields.required("complete", |value, at| {
            array(value, at, |value, at| {
                nested(value, at, "complete", |fields| {
                    let environment = fields.required("environment", environment);
                    let commit = fields.required("commit", git_object);
                    Some((environment?, ObjectId(commit?)))
                })
            })
        });
        let lists = fields.required("lists", |value, at| {
            array(value, at, |value, at| {
                nested(value, at, "list", |fields| {
                    let commit = fields.required("commit", git_object);
                    let pull_request = fields.nullable("pull_request", positive);
                    let list_head = fields.required("list_head", git_object);
                    let plan_sha256 = fields.required("plan_sha256", sha256);
                    let plan = fields.required("plan", |value, _| Ok(value.clone()));
                    Some(LandedList {
                        commit: ObjectId(commit?),
                        pull_request: pull_request?,
                        list_head: ObjectId(list_head?),
                        plan_sha256: plan_sha256?,
                        plan: plan?,
                    })
                })
            })
        });
        let open = fields.required("open", |value, at| {
            array(value, at, |value, at| {
                nested(value, at, "open entry", |fields| {
                    let package = fields.required("package", string);
                    let environment = fields.required("environment", environment);
                    let gate = fields.required("gate", gate);
                    let list = fields.required("list", count);
                    Some(OpenEntry {
                        cell: CellKey { package: package?, environment: environment?, gate: gate? },
                        list: usize::try_from(list?).ok()?,
                    })
                })
            })
        });
        let (head, complete, lists, open) = (head?, complete?, lists?, open?);
        let mut systems = BTreeMap::new();
        for (environment, commit) in complete {
            if systems.insert(environment.clone(), commit).is_some() {
                fields.problem("complete", "duplicate-entry", format_args!("names {environment} twice"));
            }
        }
        Some(Self { head: ObjectId(head), complete: systems, lists, open })
    }

    fn body(&self) -> Object {
        let complete = self.complete.iter().map(|(environment, commit)| {
            let mut entry = Object::new();
            entry.insert("environment", environment.as_str()).insert("commit", commit.0.as_str());
            Json::Object(entry)
        });
        let lists = self.lists.iter().map(|list| {
            let mut entry = Object::new();
            entry
                .insert("commit", list.commit.0.as_str())
                .insert("pull_request", list.pull_request.map_or(Json::Null, Json::uint))
                .insert("list_head", list.list_head.0.as_str())
                .insert("plan_sha256", list.plan_sha256.as_str())
                .insert("plan", list.plan.clone());
            Json::Object(entry)
        });
        let open = self.open.iter().map(|entry| {
            let mut row = Object::new();
            row.insert("package", entry.cell.package.as_str())
                .insert("environment", entry.cell.environment.as_str())
                .insert("gate", entry.cell.gate.as_str())
                .insert("list", Json::uint(entry.list as u64));
            Json::Object(row)
        });
        let mut object = Object::new();
        object
            .insert("head", self.head.0.as_str())
            .insert("complete", Json::Array(complete.collect()))
            .insert("lists", Json::Array(lists.collect()))
            .insert("open", Json::Array(open.collect()));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, entry) in self.open.iter().enumerate() {
            let at = format!("/open/{index}");
            if entry.list >= self.lists.len() {
                problems.push(problem("invalid-field", &format!("{at}/list"), "names no list of this document"));
            }
            if !self.complete.contains_key(&entry.cell.environment) {
                problems.push(problem("invalid-field", &format!("{at}/environment"), "has no complete commit in this document"));
            }
            if !seen.insert(entry) {
                problems.push(problem("duplicate-entry", &at, "is listed twice"));
            }
        }
        problems
    }
}

/// The commit `environment` is complete through, or `Ok(None)` when it was
/// never set.
///
/// # Errors
///
/// `Malformed`, `IncompatibleVersion`, or `Integrity` for a stored record that
/// does not validate or names another environment; the store's own errors.
pub async fn complete_through(
    store: &dyn ObjectStore, keys: &Keys, environment: &str,
) -> Result<Option<CompleteThrough>, EvidenceError> {
    Ok(read_complete(store, keys, environment).await?.map(|(_, record)| record))
}

async fn read_complete(
    store: &dyn ObjectStore, keys: &Keys, environment: &str,
) -> Result<Option<(ETag, CompleteThrough)>, EvidenceError> {
    let key = keys.complete_through(environment)?;
    let Some(body) = store.get(&key, CompleteThrough::MAX_BYTES as u64).await? else {
        return Ok(None);
    };
    let etag = body.meta.etag.clone();
    let record = CompleteThrough::load(&body.bytes().await?).map_err(|error| error.into_stored_error(&key.0))?;
    if record.environment != environment {
        return Err(EvidenceError::Integrity(format!("{}: the record names another environment", key.0)));
    }
    Ok(Some((etag, record)))
}

/// Moves `environment`'s complete commit to `commit`, never backward, and
/// returns the record then stored.
async fn move_complete(
    context: &RepositoryContext, services: &Services, environment: &str, commit: &ObjectId,
) -> Result<CompleteThrough, EvidenceError> {
    let store = services.store.as_ref();
    let keys = Keys::new(context);
    let key = keys.complete_through(environment)?;
    let recorded_at = services.clock.now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs());
    let wanted = CompleteThrough { environment: environment.to_owned(), commit: commit.clone(), recorded_at };
    let bytes = Bytes::from(wanted.to_canonical().map_err(|error| error.into_input_error(&key.0))?);
    for _ in 0..APPEND_ROUNDS {
        let written = match read_complete(store, &keys, environment).await? {
            None => store.put_create(&key, bytes.clone()).await,
            Some((etag, current)) => {
                if current.commit == *commit
                    || services.git.is_ancestor(&current.commit, commit).await? != Some(true)
                {
                    return Ok(current);
                }
                store.put_match(&key, &etag, bytes.clone()).await
            }
        };
        match written {
            Ok(PutOutcome::Written(_)) => return Ok(wanted),
            // Another run moved it, or this write's answer was lost: decide
            // again from what is stored.
            Ok(PutOutcome::ConditionFailed) | Err(EvidenceError::Unavailable(_)) => {}
            Err(error) => return Err(error),
        }
    }
    Err(EvidenceError::Unavailable(format!("{}: the record changed under each of {APPEND_ROUNDS} rounds", key.0)))
}

/// A list that landed, with what evaluating it needs.
struct Landing {
    list: LandedList,
    /// The commit of `main` before the change.
    before: ObjectId,
    scope: Scope,
    /// The list, without the companions no stored result ever proves.
    plan: Plan,
    /// [`Self::plan`] with every entry un-narrowed.
    whole: Plan,
}

impl Landing {
    fn planned(&self, cell: &CellKey) -> Option<&PlannedCell> {
        self.plan.cell(cell)
    }
}

/// What a derivation established.
struct Derived {
    complete: BTreeMap<String, ObjectId>,
    /// Oldest first.
    landings: Vec<Landing>,
    /// Open entries by position in `landings`.
    open: BTreeSet<(usize, CellKey)>,
}

/// What `main` owes at `head` on `environments`.
///
/// # Errors
///
/// `Missing` when a system has no complete commit, or a landed commit has no
/// list; the message names the command that supplies it. `Unavailable` when
/// history or a merged pull request cannot be read. An error never widens the
/// work: the caller starts nothing.
pub async fn derive(
    context: &RepositoryContext, services: &Services, head: &ObjectId, environments: &[&str],
) -> Result<OpenWork, EvidenceError> {
    let derived = derived(context, services, head, environments).await?;
    let mut lists = Vec::new();
    let mut positions = BTreeMap::new();
    for (index, landing) in derived.landings.iter().enumerate() {
        if derived.open.iter().any(|(landed, _)| *landed == index) {
            positions.insert(index, lists.len());
            lists.push(landing.list.clone());
        }
    }
    let mut open: Vec<OpenEntry> = derived
        .open
        .into_iter()
        .map(|(landed, cell)| OpenEntry { cell, list: positions[&landed] })
        .collect();
    open.sort();
    Ok(OpenWork { head: head.clone(), complete: derived.complete, lists, open })
}

/// Copies each landed list's pull-request results onto `main/`
/// ([`crate::promotion`]), then moves every system in `environments` to the
/// newest landed commit with nothing open at or before it. Returns the records
/// then stored.
///
/// # Errors
///
/// As [`derive`] and [`crate::EvidenceClient::promote`]. A rerun repeats what
/// was not finished.
pub async fn advance(
    context: &RepositoryContext, services: &Services, head: &ObjectId, environments: &[&str],
) -> Result<Vec<CompleteThrough>, EvidenceError> {
    let derived = derived(context, services, head, environments).await?;
    for landing in &derived.landings {
        let commit = &landing.list.commit;
        let bytes = crate::canonical::canonical(&landing.list.plan).into_bytes();
        let source = format!("the list of {}", landing.list.list_head.0);
        let request = PromotionRequest::every_cell(context.clone(), commit.clone(), &bytes, &source)?;
        promote(context, services, &request).await?;
    }
    let mut stored = Vec::new();
    for environment in environments {
        let first_open = derived
            .open
            .iter()
            .filter(|(_, cell)| cell.environment == *environment)
            .map(|(landed, _)| *landed)
            .min();
        let through = match first_open {
            Some(landed) => derived.landings[landed].before.clone(),
            None => head.clone(),
        };
        stored.push(move_complete(context, services, environment, &through).await?);
    }
    Ok(stored)
}

/// Declares that `environment` has nothing open at or before `commit` of
/// `main`: the starting point no earlier derivation could establish.
///
/// # Errors
///
/// `InvalidInput` when `commit` is not on `main`, or the stored commit is
/// already past it; the store's own errors.
pub async fn start_at(
    context: &RepositoryContext, services: &Services, environment: &str, commit: &ObjectId,
) -> Result<CompleteThrough, EvidenceError> {
    if !ENVIRONMENTS.contains(&environment) {
        return Err(EvidenceError::InvalidInput(format!(
            "{environment:?} is not one of {}",
            ENVIRONMENTS.join(", ")
        )));
    }
    let Some(tip) = services.forge.branch_head("main").await? else {
        return Err(EvidenceError::Unavailable("canonical main is absent".to_owned()));
    };
    match services.git.is_ancestor(commit, &tip).await? {
        Some(true) => {}
        Some(false) => {
            return Err(EvidenceError::InvalidInput(format!("{} is not a commit of main", commit.0)));
        }
        None => return Err(history(commit, &tip)),
    }
    let stored = move_complete(context, services, environment, commit).await?;
    if stored.commit != *commit {
        return Err(EvidenceError::InvalidInput(format!(
            "{environment} is already complete through {}, which {} does not follow; it stays",
            stored.commit.0, commit.0
        )));
    }
    Ok(stored)
}

fn history(from: &ObjectId, to: &ObjectId) -> EvidenceError {
    EvidenceError::Unavailable(format!(
        "commit {} cannot be placed relative to {} (is history fetched?)",
        from.0, to.0
    ))
}

async fn derived(
    context: &RepositoryContext, services: &Services, head: &ObjectId, environments: &[&str],
) -> Result<Derived, EvidenceError> {
    let git = services.git.as_ref();
    let store = services.store.as_ref();
    let keys = Keys::new(context);
    let mut complete = BTreeMap::new();
    for environment in environments {
        let Some(record) = complete_through(store, &keys, environment).await? else {
            return Err(EvidenceError::Missing(format!(
                "{}: no commit of main is recorded as complete on {environment}, so what is open there is unknown; \
                 set the first one with `evidence-client open-work start-at --environment {environment} --commit <commit of main>`",
                keys.complete_through(environment)?.0
            )));
        };
        complete.insert((*environment).to_owned(), record.commit);
    }

    // A system already past `head` (an old run started again) owes nothing here.
    let mut pending: BTreeMap<&str, &ObjectId> = BTreeMap::new();
    for (environment, commit) in &complete {
        match git.is_ancestor(head, commit).await? {
            Some(true) => {}
            Some(false) => {
                pending.insert(environment, commit);
            }
            None => return Err(history(head, commit)),
        }
    }
    let ends: BTreeSet<&ObjectId> = pending.values().copied().collect();
    let landings = landings(context, services, head, &ends).await?;

    let mut open = BTreeSet::new();
    let mut gone: BTreeMap<String, bool> = BTreeMap::new();
    for (environment, through) in &pending {
        let mut first = landings.len();
        for (index, landing) in landings.iter().enumerate() {
            if git.is_ancestor(&landing.list.commit, through).await? != Some(true) {
                first = index;
                break;
            }
        }
        open.extend(open_on(context, services, head, environment, &landings, first, &mut gone).await?);
    }
    Ok(Derived { complete, landings, open })
}

/// The open entries of `landings[first..]` on `environment`.
async fn open_on(
    context: &RepositoryContext,
    services: &Services,
    head: &ObjectId,
    environment: &str,
    landings: &[Landing],
    first: usize,
    gone: &mut BTreeMap<String, bool>,
) -> Result<BTreeSet<(usize, CellKey)>, EvidenceError> {
    let git = services.git.as_ref();
    let mut open: BTreeSet<(usize, CellKey)> = BTreeSet::new();
    // Newest first, so a later list that covers an entry is already decided.
    for index in (first..landings.len()).rev() {
        let landing = &landings[index];
        let mut undecided: Vec<CellKey> = Vec::new();
        for planned in landing.plan.cells() {
            if planned.cell.environment != environment || !planned.executes {
                continue;
            }
            if landings[index + 1..].iter().any(|later| {
                later.planned(&planned.cell).is_some_and(|later| covers(later, planned))
            }) {
                continue;
            }
            let package = &planned.cell.package;
            if !gone.contains_key(package) {
                gone.insert(package.clone(), removed(git, head, landing, package).await?);
            }
            if !gone[package] {
                undecided.push(planned.cell.clone());
            }
        }
        for landed in &landings[index..] {
            if undecided.is_empty() {
                break;
            }
            undecided = unproved(context, services, landing, &landed.list.commit, undecided).await?;
        }
        open.extend(undecided.into_iter().map(|cell| (index, cell)));
    }
    Ok(open)
}

/// Whether running `later`'s entry also runs everything `earlier`'s asks for,
/// on inputs at least as new. A cell the later list excuses covers it too: the
/// system no longer owes that cell.
fn covers(later: &PlannedCell, earlier: &PlannedCell) -> bool {
    if !later.executes {
        return true;
    }
    let companions: BTreeSet<&str> = later.companions.iter().map(|companion| companion.name.as_str()).collect();
    (later.test_filter.is_none() || later.test_filter == earlier.test_filter)
        && (!later.companions_only || earlier.companions_only)
        && earlier.companions.iter().all(|companion| companions.contains(companion.name.as_str()))
        && earlier.dependents.iter().all(|dependent| later.dependents.contains(dependent))
}

/// The cells of `cells` no stored result closes at `commit`.
async fn unproved(
    context: &RepositoryContext, services: &Services, landing: &Landing, commit: &ObjectId, cells: Vec<CellKey>,
) -> Result<Vec<CellKey>, EvidenceError> {
    let ask = |plan: &Plan, cells: Vec<CellKey>| {
        VerificationRequest::new(context.clone(), landing.scope.clone(), commit.clone(), plan.clone(), cells)
    };
    let result = evaluate(context, services, &ask(&landing.plan, cells)?).await?;
    let mut open: Vec<CellKey> = result
        .decisions
        .iter()
        .filter(|decision| decision.state != CellState::Accepted)
        .map(|decision| decision.cell.clone())
        .collect();
    let narrowed: Vec<CellKey> = open
        .iter()
        .filter(|cell| landing.planned(cell).is_some_and(|planned| planned.test_filter.is_some()))
        .cloned()
        .collect();
    if narrowed.is_empty() {
        return Ok(open);
    }
    // Selected tests may read files outside the package's own inputs, so a pass
    // of the whole suite stands in for them only on the same tree.
    let git = services.git.as_ref();
    let tree = git.commit_tree(commit).await?;
    let result = evaluate(context, services, &ask(&landing.whole, narrowed)?).await?;
    for decision in result.decisions {
        let tested = decision
            .evidence
            .as_ref()
            .and_then(|accepted| accepted.get("evidence"))
            .and_then(Json::as_object)
            .and_then(|evidence| evidence.get("commit"))
            .and_then(Json::as_str);
        if decision.state == CellState::Accepted
            && let Some(tested) = tested
            && tree.is_some()
            && git.commit_tree(&ObjectId(tested.to_owned())).await? == tree
        {
            open.retain(|cell| *cell != decision.cell);
        }
    }
    Ok(open)
}

/// Whether `package`, as `landing`'s list knew it, no longer exists at `head`.
async fn removed(
    git: &dyn GitObjects, head: &ObjectId, landing: &Landing, package: &str,
) -> Result<bool, EvidenceError> {
    let paths = landing
        .plan
        .packages()
        .iter()
        .find(|closure| closure.package == package)
        .and_then(|closure| closure.input_paths.as_deref());
    let Some(paths) = paths.filter(|paths| !paths.is_empty()) else {
        return Ok(false);
    };
    for path in paths {
        let Some(manifest) = git.tree_entry(head, &format!("{path}/Cargo.toml")).await? else {
            continue;
        };
        let text = git.blob(&manifest.id).await?.and_then(|bytes| String::from_utf8(bytes).ok());
        let Some(text) = text else {
            return Ok(false);
        };
        let Ok(manifest) = text.parse::<toml::Table>() else {
            return Ok(false);
        };
        if manifest.get("package").and_then(|table| table.get("name")).and_then(toml::Value::as_str) == Some(package) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Every list that landed on `main` after the oldest of `ends`, up to `head`,
/// oldest first. Each of `ends` must be on `head`'s first-parent line.
async fn landings(
    context: &RepositoryContext, services: &Services, head: &ObjectId, ends: &BTreeSet<&ObjectId>,
) -> Result<Vec<Landing>, EvidenceError> {
    if ends.is_empty() {
        return Ok(Vec::new());
    }
    let git = services.git.as_ref();
    let mut line: Vec<ObjectId> = Vec::new();
    let mut waiting: BTreeSet<&ObjectId> = ends.clone();
    let mut commit = head.clone();
    loop {
        waiting.remove(&commit);
        line.push(commit.clone());
        if waiting.is_empty() {
            break;
        }
        if line.len() > LANDED_COMMIT_BOUND {
            return Err(EvidenceError::Unavailable(format!(
                "more than {LANDED_COMMIT_BOUND} commits of main landed since {}; \
                 set a later commit with `evidence-client open-work start-at`",
                waiting.iter().map(|end| end.0.as_str()).collect::<Vec<_>>().join(", ")
            )));
        }
        let Some(parents) = git.commit_parents(&commit).await? else {
            return Err(EvidenceError::Unavailable(format!(
                "commit {}'s parents are unknown (is history fetched?)",
                commit.0
            )));
        };
        let Some(parent) = parents.into_iter().next() else {
            return Err(EvidenceError::InvalidInput(format!(
                "{} is not on main's line of commits up to {}, so what landed since is unknown",
                waiting.iter().map(|end| end.0.as_str()).collect::<Vec<_>>().join(", "),
                head.0
            )));
        };
        commit = parent;
    }
    let pulls = every_merged(services.forge.as_ref()).await?;
    let by_commit: BTreeMap<&ObjectId, &Merged> = pulls.values().map(|pull| (&pull.merge_commit, pull)).collect();

    let mut found = Vec::new();
    let mut index = 0;
    // The last commit of `line` is complete everywhere.
    while index + 1 < line.len() {
        let commit = &line[index];
        let (landing, covered) = match by_commit.get(commit) {
            Some(pull) => {
                let rebased = rebased_commits(git, pull).await?;
                let covered = (1..rebased.min(line.len() - index - 1))
                    .take_while(|offset| !by_commit.contains_key(&line[index + offset]))
                    .count();
                (landed(context, services, commit, &line[index + 1 + covered], Some(pull)).await?, covered)
            }
            None => {
                let landing = landed(context, services, commit, &line[index + 1], None).await?;
                let base = landing.list.plan.as_object().and_then(|plan| plan.get("base")).and_then(Json::as_str);
                let covered = base
                    .and_then(|base| line[index + 1..].iter().position(|commit| commit.0 == base))
                    .map_or(0, |distance| {
                        line[index + 1..index + 1 + distance]
                            .iter()
                            .take_while(|commit| !by_commit.contains_key(commit))
                            .count()
                    });
                (landing, covered)
            }
        };
        let before = line[index + 1 + covered].clone();
        found.push(Landing { before, ..landing });
        index += 1 + covered;
    }
    found.reverse();
    Ok(found)
}

/// How many commits of `main` a pull request's merge created: one for a merge
/// commit, and one per commit of the pull request for a rebase.
async fn rebased_commits(git: &dyn GitObjects, pull: &Merged) -> Result<usize, EvidenceError> {
    let unknown = |commit: &ObjectId| {
        EvidenceError::Unavailable(format!(
            "commit {} of pull request #{} is not in this repository; fetch refs/pull/{}/head",
            commit.0, pull.facts.number, pull.facts.number
        ))
    };
    let landed = git.commit_parents(&pull.merge_commit).await?.ok_or_else(|| unknown(&pull.merge_commit))?;
    if landed.len() != 1 {
        return Ok(1);
    }
    let mut count = 0;
    let mut seen = BTreeSet::new();
    let mut waiting = vec![pull.facts.head_sha.clone()];
    while let Some(commit) = waiting.pop() {
        if !seen.insert(commit.clone()) {
            continue;
        }
        match git.is_ancestor(&commit, &pull.merge_commit).await? {
            Some(true) => continue,
            Some(false) => {}
            None => return Err(unknown(&commit)),
        }
        let parents = git.commit_parents(&commit).await?.ok_or_else(|| unknown(&commit))?;
        if parents.len() < 2 {
            count += 1;
        }
        waiting.extend(parents);
    }
    Ok(count.max(1))
}

async fn landed(
    context: &RepositoryContext, services: &Services, commit: &ObjectId, before: &ObjectId, pull: Option<&Merged>,
) -> Result<Landing, EvidenceError> {
    let keys = Keys::new(context);
    let list_head = pull.map_or(commit, |pull| &pull.facts.head_sha);
    let Some((record, bytes)) = get_commit_plan(services.store.as_ref(), &keys, list_head).await? else {
        return Err(EvidenceError::Missing(missing_list(commit, before, pull)));
    };
    let source = format!("the list of {}", list_head.0);
    let plan = Plan::from_bytes(&bytes, &source)?.without_unprovable_companions();
    let value = load_document(&bytes).map_err(|found| DocumentError::Invalid(vec![found]).into_input_error(&source))?;
    Ok(Landing {
        list: LandedList {
            commit: commit.clone(),
            pull_request: pull.map(|pull| pull.facts.number),
            list_head: list_head.clone(),
            plan_sha256: record.plan_sha256,
            plan: value,
        },
        before: before.clone(),
        scope: pull.map_or(Scope::Main, |pull| Scope::PullRequest(pull.facts.number)),
        whole: plan.un_narrowed(),
        plan,
    })
}

fn missing_list(commit: &ObjectId, before: &ObjectId, pull: Option<&Merged>) -> String {
    let (what, list_head) = match pull {
        Some(pull) => (
            format!("pull request #{} landed on main as {} without a list of its tests", pull.facts.number, commit.0),
            &pull.facts.head_sha,
        ),
        None => (format!("{} was pushed to main without a list of its tests", commit.0), commit),
    };
    format!(
        "{what}, so nothing can be started for it; check out {} and run `just store-list --base {}`, then run this workflow again",
        list_head.0, before.0
    )
}
