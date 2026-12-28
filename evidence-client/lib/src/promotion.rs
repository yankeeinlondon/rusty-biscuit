//! Promotion of merged pull-request evidence onto `main/`, and the forge seam
//! it reads merge facts through.
//!
//! [`promote`] runs for one admitted `main` head *H*: it finds the latest
//! completed boundary that is an ancestor of *H*, enumerates every pull
//! request merged since (all forge pages), reads each one's `prs/<n>/` and
//! source-branch records at the input keys of the requested cells computed
//! at *H*, merges the groups whose committed inputs match *H* into `main/`
//! through the append protocol, advances each promoted cell's `latest.json`,
//! and only then writes `promotions/<H>.json` create-only. Any error leaves
//! no boundary, so a rerun starts from the same previous boundary and every
//! write it repeats is idempotent. See `evidence-client/docs/promotion.md`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use async_trait::async_trait;
use bytes::Bytes;

use crate::client::Services;
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, CellIndex, CellOutcome, CellRecord, CellRecordHeader, ContextOrigin,
    ContextOutcome, Document, ENVIRONMENTS, MEMBER_LIMIT, MainPointer, MergedPullRequest,
    PromotedCell, PromotionSource, RECORD_SIZE_LIMIT, SourceContext,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope, branch_digest};
use crate::qualification::{Plan, input_descriptors, maintenance_gate_identity};
use crate::retention::scan::list_all;
use crate::storage::append::{AppendReceipt, BlobSource, append_record};
use crate::retention::reverify_plan;
use crate::storage::plans::put_plan;
use crate::storage::pointer::advance_pointer;
use crate::storage::{ObjectKey, ObjectStore, PutOutcome};

pub use crate::contracts::PromotionBoundary;

/// Forge pages read before an endless listing is reported as unavailable.
pub const PULL_REQUEST_PAGE_BOUND: usize = 10_000;

/// Facts about a pull request as the forge reports them, never as a payload
/// claims them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestFacts {
    pub number: u64,
    /// The numeric ID of the repository the head branch lives in.
    pub head_repository_id: u64,
    pub head_ref: String,
    pub head_sha: ObjectId,
    /// The commit that landed on the base branch; `Some` only once merged.
    pub merge_commit: Option<ObjectId>,
}

/// One page of the forge's merged pull requests into `main`, newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestPage {
    pub pulls: Vec<PullRequestFacts>,
    /// Present when another page follows; passed back verbatim.
    pub next: Option<String>,
}

/// A GitHub Release as the forge reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseFacts {
    pub tag: String,
    pub id: u64,
    pub draft: bool,
}

#[async_trait]
pub trait Forge: Send + Sync {
    /// `Ok(None)` when the forge has no such pull request.
    async fn pull_request(&self, number: u64) -> Result<Option<PullRequestFacts>, EvidenceError>;
    /// One page of pull requests merged into `main`; `cursor` is the previous
    /// page's `next`. A caller exhausts every page; a page that cannot be read
    /// is an error, never a short listing.
    async fn merged_pull_requests(&self, cursor: Option<&str>) -> Result<PullRequestPage, EvidenceError>;
    /// The commit `refs/heads/<branch>` names, or `Ok(None)` when it does not exist.
    async fn branch_head(&self, branch: &str) -> Result<Option<ObjectId>, EvidenceError>;
    /// The commit `refs/tags/<tag>` peels to, or `Ok(None)` when it does not exist.
    async fn tag_target(&self, tag: &str) -> Result<Option<ObjectId>, EvidenceError>;
    /// The GitHub Release for `tag`, or `Ok(None)` when none exists.
    async fn release(&self, tag: &str) -> Result<Option<ReleaseFacts>, EvidenceError>;
}

/// What to promote: the admitted head, the canonical plan of that head, and
/// the cells of it whose evidence may be carried onto `main/`. Nothing is
/// inferred from the current directory.
#[derive(Debug, Clone)]
pub struct PromotionRequest {
    context: RepositoryContext,
    head: ObjectId,
    plan: Plan,
    plan_bytes: Vec<u8>,
    cells: Vec<CellKey>,
}

impl PromotionRequest {
    /// `source` names the plan bytes in an error.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] when `head` is not 40 lowercase hex
    /// digits, the plan does not validate, a cell is not a plan cell, or a
    /// cell is requested twice. Empty `cells` is valid: the boundary then
    /// only records which pull requests it covers.
    pub fn new(
        context: RepositoryContext,
        head: ObjectId,
        plan: &[u8],
        source: &str,
        cells: Vec<CellKey>,
    ) -> Result<Self, EvidenceError> {
        if head.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!(
                "the head {:?} is not a 40-digit lowercase commit ID",
                head.0
            )));
        }
        let parsed = Plan::from_bytes(plan, source)?;
        let mut seen = BTreeSet::new();
        for cell in &cells {
            let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
            if parsed.cell(cell).is_none() {
                return Err(EvidenceError::InvalidInput(format!(
                    "{source}: the requested cell {label} is not a cell of the plan"
                )));
            }
            if !seen.insert(cell) {
                return Err(EvidenceError::InvalidInput(format!("the cell {label} is requested twice")));
            }
        }
        Ok(Self {
            context,
            head,
            plan: parsed,
            plan_bytes: plan.to_vec(),
            cells,
        })
    }

    /// A request for every cell of the plan.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn every_cell(
        context: RepositoryContext,
        head: ObjectId,
        plan: &[u8],
        source: &str,
    ) -> Result<Self, EvidenceError> {
        let parsed = Plan::from_bytes(plan, source)?;
        let cells = parsed.cells().iter().map(|planned| planned.cell.clone()).collect();
        Self::new(context, head, plan, source, cells)
    }

    pub fn context(&self) -> &RepositoryContext {
        &self.context
    }

    pub fn head(&self) -> &ObjectId {
        &self.head
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn cells(&self) -> &[CellKey] {
        &self.cells
    }
}

pub(crate) async fn promote(
    context: &RepositoryContext,
    services: &Services,
    request: &PromotionRequest,
) -> Result<PromotionBoundary, EvidenceError> {
    if request.context() != context {
        return Err(EvidenceError::InvalidInput(format!(
            "the request is for repository {} ({}), and this client promotes {} ({})",
            request.context().full_name,
            request.context().repository_id,
            context.full_name,
            context.repository_id
        )));
    }
    let store = services.store.as_ref();
    let git = services.git.as_ref();
    let keys = Keys::new(context);
    let head = request.head();
    let Some(head_tree) = git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} is not a commit in this repository",
            head.0
        )));
    };
    let boundary_key = keys.promotion(head)?;
    if let Some(existing) = load_boundary(store, &boundary_key, context, head).await? {
        return Ok(existing);
    }

    let previous = previous_boundary(store, &keys, git, head, context).await?;
    let covered = covered_since(services, git, head, previous.as_ref()).await?;
    let promoter = Promoter {
        store,
        git,
        keys: &keys,
        context,
        request,
        identities: HashMap::new(),
    };
    let found = promoter.promote(&covered, &head_tree).await?;

    let plan_sha256 = put_plan(store, &keys, &request.plan_bytes).await?;
    let boundary = PromotionBoundary {
        repository_id: context.repository_id,
        head: head.0.clone(),
        previous: previous.map(|previous| previous.0),
        plan_sha256,
        pull_requests: covered.iter().map(merged).collect(),
        cells: found.cells,
        sources: found.sources,
    };
    let text = boundary.to_canonical().map_err(|error| error.into_stored_error(&boundary_key.0))?;
    let stored = match store.put_create(&boundary_key, Bytes::from(text)).await {
        Ok(PutOutcome::Written(_)) => boundary,
        // Another promoter of this head completed first, or our write
        // committed and its response was lost: the stored boundary is the
        // completed one.
        Ok(PutOutcome::ConditionFailed) => load_boundary(store, &boundary_key, context, head)
            .await?
            .ok_or_else(|| EvidenceError::Unavailable(format!("{}: the create was refused and nothing is there", boundary_key.0)))?,
        Err(lost @ EvidenceError::Unavailable(_)) => load_boundary(store, &boundary_key, context, head).await?.ok_or(lost)?,
        Err(error) => return Err(error),
    };
    // A sweep may have deleted the plan as unreferenced between `put_plan`
    // and the boundary that now cites it; restore it before acknowledging.
    // Another promoter's plan is that promoter's to restore.
    let ours = biscuit_hash::sha256_hash_bytes(&request.plan_bytes);
    if stored.plan_sha256 == ours {
        reverify_plan(store, &keys, &ours, &request.plan_bytes).await?;
    }
    Ok(stored)
}

/// Reconcile an import against the last completed promotion without
/// rewriting that boundary. A later append is a distinct source version.
pub async fn reconcile_late(
    context: &RepositoryContext, services: &Services, scope: &Scope,
    source_head: &ObjectId, branch: &str,
) -> Result<(), EvidenceError> {
    if *scope == Scope::Main {
        return Ok(());
    }
    let git = services.git.as_ref();
    let store = services.store.as_ref();
    let keys = Keys::new(context);
    if let Scope::PullRequest(number) = scope
        && !services.forge.pull_request(*number).await?.is_some_and(|facts| facts.merge_commit.is_some())
    {
        return Ok(());
    }
    let Some(tip) = services.forge.branch_head("main").await? else {
        return Err(EvidenceError::Unavailable("canonical main is absent".to_owned()));
    };
    let boundary = match load_boundary(store, &keys.promotion(&tip)?, context, &tip).await? {
        Some(boundary) => boundary,
        None => {
            let Some(previous) = previous_boundary(store, &keys, git, &tip, context).await? else { return Ok(()) };
            let key = keys.promotion(&previous)?;
            load_boundary(store, &key, context, &previous).await?.ok_or(EvidenceError::Missing(key.0))?
        }
    };
    let head = ObjectId(boundary.head.clone());
    let mut covered = Vec::new();
    let mut current = Some(boundary);
    // Earlier boundaries can cover a PR that the newest one never needed
    // to consult. This walks their committed lineage with verified forge
    // facts before copying the newly available version at the latest head.
    let boundary_plan = current.as_ref().expect("known boundary").plan_sha256.clone();
    let mut visited = BTreeSet::new();
    while let Some(boundary) = current {
        if !visited.insert(boundary.head.clone()) || visited.len() > PULL_REQUEST_PAGE_BOUND {
            return Err(EvidenceError::Unavailable("promotion history did not terminate".to_owned()));
        }
        for merged in boundary.pull_requests {
            if merged.head_repository_id != context.repository_id
                || match scope {
                    Scope::PullRequest(number) => merged.number != *number,
                    Scope::Branch { .. } => merged.head_ref != branch,
                    Scope::Main => true,
                }
            {
                continue;
            }
            let Some(facts) = services.forge.pull_request(merged.number).await? else {
                return Err(EvidenceError::Unavailable(format!("merged PR #{} is unavailable", merged.number)));
            };
            let verified = validated(facts)?;
            if self::merged(&verified) != merged {
                return Err(forge_error(format!("merged PR #{} changed after promotion", merged.number)));
            }
            match git.is_ancestor(source_head, &verified.facts.head_sha).await? {
                Some(true) => covered.push(verified),
                Some(false) => {}
                None => return Err(EvidenceError::Unavailable(format!("cannot place the late proof in PR #{}", merged.number))),
            }
        }
        if !covered.is_empty() {
            break;
        }
        current = match boundary.previous {
            Some(previous) => {
                let previous = ObjectId(previous);
                let key = keys.promotion(&previous)?;
                Some(load_boundary(store, &key, context, &previous).await?.ok_or(EvidenceError::Missing(key.0))?)
            }
            None => None,
        };
    }
    if covered.is_empty() {
        return Ok(());
    }
    let bytes = crate::storage::plans::get_plan(store, &keys, &boundary_plan).await?
        .ok_or_else(|| EvidenceError::Missing(boundary_plan.clone()))?;
    let request = PromotionRequest::every_cell(context.clone(), head.clone(), &bytes, &boundary_plan)?;
    let tree = git.commit_tree(&head).await?.ok_or_else(|| EvidenceError::Missing(head.0.clone()))?;
    let promoter = Promoter { store, git, keys: &keys, context, request: &request, identities: HashMap::new() };
    promoter.promote(&covered, &tree).await?;
    Ok(())
}

/// The merged pull-request numbers every completed boundary covers, with the
/// head of the boundary that covers each. Retention reads this as the durable
/// promotion acknowledgment of a merged pull request.
///
/// # Errors
///
/// A listing that cannot be completed, an object under `promotions/` that is
/// not a valid boundary at its own key, or the store's errors.
pub async fn covered_pull_requests(
    store: &dyn ObjectStore,
    keys: &Keys,
    context: &RepositoryContext,
) -> Result<BTreeMap<u64, ObjectId>, EvidenceError> {
    let mut covered = BTreeMap::new();
    for head in boundary_heads(store, keys).await? {
        let key = keys.promotion(&head)?;
        let Some(boundary) = load_boundary(store, &key, context, &head).await? else {
            return Err(EvidenceError::Unavailable(format!("{}: listed and then absent", key.0)));
        };
        for number in boundary.covered() {
            covered.entry(number).or_insert_with(|| head.clone());
        }
    }
    Ok(covered)
}

/// Every head with a boundary under `promotions/`.
async fn boundary_heads(store: &dyn ObjectStore, keys: &Keys) -> Result<Vec<ObjectId>, EvidenceError> {
    let prefix = keys.area("promotions")?;
    let mut heads = Vec::new();
    for meta in list_all(store, &prefix).await? {
        let head = meta
            .key
            .0
            .strip_prefix(&prefix.0)
            .and_then(|rest| rest.strip_suffix(".json"))
            .map(|head| ObjectId(head.to_owned()))
            .filter(|head| keys.promotion(head).is_ok_and(|key| key == meta.key));
        match head {
            Some(head) => heads.push(head),
            None => {
                return Err(EvidenceError::Malformed {
                    key: meta.key.0,
                    reason: "is not a promotion boundary key (promotions/<head>.json)".to_owned(),
                });
            }
        }
    }
    Ok(heads)
}

/// The boundary at `key`, checked to be `head`'s and this repository's.
async fn load_boundary(
    store: &dyn ObjectStore,
    key: &ObjectKey,
    context: &RepositoryContext,
    head: &ObjectId,
) -> Result<Option<PromotionBoundary>, EvidenceError> {
    let Some(body) = store.get(key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
        return Ok(None);
    };
    let bytes = body.bytes().await?;
    let boundary = PromotionBoundary::load(&bytes).map_err(|error| error.into_stored_error(&key.0))?;
    if boundary.head != head.0 || boundary.repository_id != context.repository_id {
        return Err(EvidenceError::Malformed {
            key: key.0.clone(),
            reason: "describes another head or repository than its key".to_owned(),
        });
    }
    Ok(Some(boundary))
}

/// The latest completed boundary that is a proper ancestor of `head`.
///
/// A boundary whose head Git cannot place is not an ancestor: choosing an
/// older boundary only makes promotion reread pull requests it already
/// covered, which is idempotent, never skip one.
async fn previous_boundary(
    store: &dyn ObjectStore,
    keys: &Keys,
    git: &dyn GitObjects,
    head: &ObjectId,
    context: &RepositoryContext,
) -> Result<Option<ObjectId>, EvidenceError> {
    let mut latest: Option<ObjectId> = None;
    for candidate in boundary_heads(store, keys).await? {
        if &candidate == head || git.is_ancestor(&candidate, head).await? != Some(true) {
            continue;
        }
        latest = match latest {
            Some(current) if git.is_ancestor(&current, &candidate).await? != Some(true) => Some(current),
            _ => Some(candidate),
        };
    }
    if let Some(previous) = &latest {
        let key = keys.promotion(previous)?;
        if load_boundary(store, &key, context, previous).await?.is_none() {
            return Err(EvidenceError::Unavailable(format!("{}: listed and then absent", key.0)));
        }
    }
    Ok(latest)
}

fn forge_error(reason: String) -> EvidenceError {
    EvidenceError::Malformed {
        key: "forge: merged pull requests".to_owned(),
        reason,
    }
}

/// A merged pull request whose facts were validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Merged {
    pub(crate) facts: PullRequestFacts,
    pub(crate) merge_commit: ObjectId,
}

fn merged(pull: &Merged) -> MergedPullRequest {
    MergedPullRequest {
        number: pull.facts.number,
        head_repository_id: pull.facts.head_repository_id,
        head_ref: pull.facts.head_ref.clone(),
        head_sha: pull.facts.head_sha.0.clone(),
        merge_commit: pull.merge_commit.0.clone(),
    }
}

/// Every pull request merged into `main`, by number, after reading every
/// forge page.
pub(crate) async fn every_merged(forge: &dyn Forge) -> Result<BTreeMap<u64, Merged>, EvidenceError> {
    let mut all: BTreeMap<u64, Merged> = BTreeMap::new();
    let mut cursor: Option<String> = None;
    let mut pages = 0;
    loop {
        pages += 1;
        if pages > PULL_REQUEST_PAGE_BOUND {
            return Err(EvidenceError::Unavailable(format!(
                "the forge's merged pull requests did not end within {PULL_REQUEST_PAGE_BOUND} pages"
            )));
        }
        let page = forge.merged_pull_requests(cursor.as_deref()).await?;
        for facts in page.pulls {
            let pull = validated(facts)?;
            match all.get(&pull.facts.number) {
                // A merge landing while pages are read can shift an entry
                // onto the next page; the same facts twice are one entry.
                Some(seen) if *seen == pull => {}
                Some(_) => {
                    return Err(forge_error(format!(
                        "pull request #{} is listed twice with different facts",
                        pull.facts.number
                    )));
                }
                None => {
                    all.insert(pull.facts.number, pull);
                }
            }
        }
        match page.next {
            None => break,
            Some(next) if next.is_empty() || cursor.as_deref() == Some(next.as_str()) => {
                return Err(EvidenceError::Unavailable(
                    "the forge's merged pull requests repeated a page cursor, so the listing cannot be completed"
                        .to_owned(),
                ));
            }
            Some(next) => cursor = Some(next),
        }
    }
    Ok(all)
}

/// Every merged pull request whose merge commit is in `head`'s history and
/// not in `previous`'s, sorted by number, after reading every forge page.
async fn covered_since(
    services: &Services,
    git: &dyn GitObjects,
    head: &ObjectId,
    previous: Option<&ObjectId>,
) -> Result<Vec<Merged>, EvidenceError> {
    let all = every_merged(services.forge.as_ref()).await?;
    let mut covered = Vec::new();
    for pull in all.into_values() {
        if let Some(previous) = previous
            && git.is_ancestor(&pull.merge_commit, previous).await? == Some(true)
        {
            continue;
        }
        match git.is_ancestor(&pull.merge_commit, head).await? {
            Some(true) => covered.push(pull),
            // Merged after `head`: the next promotion covers it.
            Some(false) => {}
            None => {
                return Err(EvidenceError::Unavailable(format!(
                    "pull request #{}'s merge commit {} cannot be placed relative to {} (is history fetched?)",
                    pull.facts.number, pull.merge_commit.0, head.0
                )));
            }
        }
    }
    Ok(covered)
}

fn validated(facts: PullRequestFacts) -> Result<Merged, EvidenceError> {
    let number = facts.number;
    let invalid = |what: &str| forge_error(format!("pull request #{number} {what}"));
    if number == 0 {
        return Err(invalid("has no number"));
    }
    if facts.head_repository_id == 0 {
        return Err(invalid("has no head repository ID"));
    }
    if facts.head_ref.is_empty() || facts.head_ref == "refs/heads/" {
        return Err(invalid("has no head branch"));
    }
    if facts.head_sha.to_raw().is_none() {
        return Err(invalid("has a head that is not a full commit ID"));
    }
    let Some(merge_commit) = facts.merge_commit.clone() else {
        return Err(invalid("is listed as merged without a merge commit"));
    };
    if merge_commit.to_raw().is_none() {
        return Err(invalid("has a merge commit that is not a full commit ID"));
    }
    Ok(Merged { facts, merge_commit })
}

/// One index key to read in every covered pull request's scopes.
struct Lookup {
    cell: CellKey,
    inputs: InputDescriptor,
    /// Its position among the cell's descriptors, identity first.
    order: usize,
    /// The requested cells it serves.
    found_for: Vec<CellKey>,
}

/// What reading and merging found.
struct Found {
    cells: Vec<PromotedCell>,
    sources: Vec<PromotionSource>,
}

struct Promoter<'a> {
    store: &'a dyn ObjectStore,
    git: &'a dyn GitObjects,
    keys: &'a Keys,
    context: &'a RepositoryContext,
    request: &'a PromotionRequest,
    /// Gate-input identities computed this promotion, by head and cell.
    identities: HashMap<(String, CellKey), InputIdentity>,
}

impl Promoter<'_> {
    async fn promote(mut self, covered: &[Merged], head_tree: &ObjectId) -> Result<Found, EvidenceError> {
        // Each scope is read once; two pull requests of one branch share
        // its branch scope, credited to the lower number.
        let mut scopes: BTreeMap<String, (Scope, u64)> = BTreeMap::new();
        for pull in covered {
            let facts = &pull.facts;
            if facts.head_repository_id != self.context.repository_id {
                continue;
            }
            let branch = facts.head_ref.strip_prefix("refs/heads/").unwrap_or(&facts.head_ref);
            for scope in [
                Scope::PullRequest(facts.number),
                Scope::Branch {
                    digest: branch_digest(facts.head_repository_id, branch),
                },
            ] {
                scopes.entry(scope.label()).or_insert((scope, facts.number));
            }
        }

        // One listing per scope, instead of a read per scope and lookup: the
        // first promotion covers every merged pull request, and most of them
        // predate the bucket and hold nothing. A record written after its
        // scope was listed is late input, which `reconcile_late` carries.
        let mut held: Vec<(Scope, u64, HashSet<ObjectKey>)> = Vec::new();
        for (scope, number) in scopes.into_values() {
            let objects = list_all(self.store, &self.keys.scope_prefix(&scope)?).await?;
            if !objects.is_empty() {
                held.push((scope, number, objects.into_iter().map(|meta| meta.key).collect()));
            }
        }

        let lookups = self.lookups(head_tree).await?;
        let mut sources = Vec::new();
        let mut promoted: BTreeSet<CellKey> = BTreeSet::new();
        // Key cell to its promoted (descriptor order, inputs, receipt).
        let mut receipts: BTreeMap<CellKey, Vec<(usize, InputDescriptor, AppendReceipt)>> = BTreeMap::new();
        for lookup in &lookups {
            let mut admitted: Vec<CellRecord> = Vec::new();
            for (scope, number, indexes) in &held {
                if !indexes.contains(&self.keys.cell_index(scope, &lookup.cell, &lookup.inputs)?) {
                    continue;
                }
                let Some((source, record)) = self.read_source(scope, *number, lookup).await? else {
                    continue;
                };
                if let Some(record) = record {
                    admitted.push(record);
                }
                sources.push(source);
            }
            let Some(first) = admitted.first() else {
                continue;
            };
            let mut main = first.clone();
            for record in &admitted[1..] {
                main = main.merge(record).map_err(|error| {
                    EvidenceError::Integrity(format!(
                        "promoting {}: the pull requests' records conflict: {error}",
                        self.label(lookup)
                    ))
                })?;
            }
            let blobs = BucketBlobs { store: self.store, keys: self.keys };
            let receipt = append_record(self.store, self.keys, &Scope::Main, &lookup.inputs, &main, &blobs).await?;
            receipts
                .entry(lookup.cell.clone())
                .or_default()
                .push((lookup.order, lookup.inputs.clone(), receipt));
            promoted.extend(lookup.found_for.iter().cloned());
        }

        for (cell, mut written) in receipts {
            written.sort_by_key(|(order, _, _)| *order);
            let (_, inputs, receipt) = &written[0];
            self.point(&cell, inputs, receipt).await?;
        }

        let mut cells: Vec<PromotedCell> = self
            .request
            .cells()
            .iter()
            .map(|cell| PromotedCell {
                cell: cell.clone(),
                outcome: if promoted.contains(cell) {
                    CellOutcome::Promoted
                } else {
                    CellOutcome::Missing
                },
            })
            .collect();
        cells.sort_by(|left, right| left.cell.cmp(&right.cell));
        sources.sort_by(|left: &PromotionSource, right: &PromotionSource| {
            (&left.cell, &left.inputs, &left.scope).cmp(&(&right.cell, &right.inputs, &right.scope))
        });
        Ok(Found { cells, sources })
    }

    fn label(&self, lookup: &Lookup) -> String {
        format!("{}/{}/{}", lookup.cell.package, lookup.cell.environment, lookup.cell.gate)
    }

    /// The requested cells' input keys at the head, with a `test-input` key
    /// probed in every environment, as a reader probes it.
    async fn lookups(&self, head_tree: &ObjectId) -> Result<Vec<Lookup>, EvidenceError> {
        let plan = self.request.plan();
        let mut by_key: BTreeMap<(CellKey, String), Lookup> = BTreeMap::new();
        for wanted in self.request.cells() {
            let planned = plan.cell(wanted).expect("a request names only plan cells");
            let descriptors = input_descriptors(self.git, plan, planned, self.request.head(), head_tree).await?;
            for (order, inputs) in descriptors.into_iter().enumerate() {
                let cells: Vec<CellKey> = if planned.crosses_environments() {
                    ENVIRONMENTS
                        .iter()
                        .map(|environment| CellKey {
                            environment: (*environment).to_owned(),
                            ..wanted.clone()
                        })
                        .collect()
                } else {
                    vec![wanted.clone()]
                };
                for cell in cells {
                    let segments = inputs.segments()?.join("/");
                    let lookup = by_key.entry((cell.clone(), segments)).or_insert_with(|| Lookup {
                        cell,
                        inputs: inputs.clone(),
                        order,
                        found_for: Vec::new(),
                    });
                    if !lookup.found_for.contains(wanted) {
                        lookup.found_for.push(wanted.clone());
                    }
                }
            }
        }
        Ok(by_key.into_values().collect())
    }

    fn relative(&self, key: &ObjectKey) -> String {
        key.0
            .strip_prefix(&format!("{}/", self.context.segment))
            .unwrap_or(&key.0)
            .to_owned()
    }

    fn malformed(key: &ObjectKey, reason: impl Into<String>) -> EvidenceError {
        EvidenceError::Malformed {
            key: key.0.clone(),
            reason: reason.into(),
        }
    }

    /// The record at `lookup`'s key in `scope`, as a source, with the main
    /// record of its matching groups (`None` when none matched); `None`
    /// when no index exists there.
    async fn read_source(
        &mut self,
        scope: &Scope,
        number: u64,
        lookup: &Lookup,
    ) -> Result<Option<(PromotionSource, Option<CellRecord>)>, EvidenceError> {
        let index_key = self.keys.cell_index(scope, &lookup.cell, &lookup.inputs)?;
        let Some(body) = self.store.get(&index_key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Ok(None);
        };
        let etag = body.meta.etag.clone();
        let bytes = body.bytes().await?;
        let index = CellIndex::load(&bytes).map_err(|error| error.into_stored_error(&index_key.0))?;
        let revision = index.revision_key(self.keys, scope, &lookup.cell, &lookup.inputs, &index_key)?;
        let Some(body) = self.store.get(&revision, RECORD_SIZE_LIMIT as u64).await? else {
            return Err(Self::malformed(&index_key, format!("names revision {}, which is absent", revision.0)));
        };
        let content = body.bytes().await?;
        let record = index.verify_record(&content, self.context.repository_id, scope, &lookup.cell, &lookup.inputs)
            .map_err(|error| error.into_stored_error(&revision.0))?;
        let inputs = lookup.inputs.segments()?.join("/");

        let mut contexts = Vec::new();
        let mut retained: BTreeSet<&str> = BTreeSet::new();
        for group in record.groups() {
            let outcome = self.compare(&lookup.inputs, &lookup.cell, group.head(), group.tree()).await?;
            if outcome == ContextOutcome::Promoted {
                retained.extend(group.observations().iter().map(|observation| observation.id()));
            }
            contexts.push(SourceContext {
                origin: ContextOrigin::Collection(group.collection_id().to_owned()),
                environment: group.environment().to_owned(),
                head: group.head().to_owned(),
                tree: group.tree().to_owned(),
                outcome,
            });
        }
        for group in record.command_groups() {
            let (environment, head, tree, run) = group.context();
            let outcome = self.compare(&lookup.inputs, &lookup.cell, head, tree).await?;
            if outcome == ContextOutcome::Promoted {
                retained.extend(group.observations().iter().map(|observation| observation.id()));
            }
            contexts.push(SourceContext {
                origin: ContextOrigin::Command(run.clone()),
                environment: environment.to_owned(),
                head: head.to_owned(),
                tree: tree.to_owned(),
                outcome,
            });
        }
        contexts.sort_by(|left, right| {
            (&left.origin, &left.environment, &left.head, &left.tree)
                .cmp(&(&right.origin, &right.environment, &right.head, &right.tree))
        });

        let main = if retained.is_empty() {
            None
        } else {
            let kept = record.retain(&retained).map_err(|error| error.into_stored_error(&revision.0))?;
            let header = CellRecordHeader {
                repository_id: self.context.repository_id,
                scope: Scope::Main.label(),
                cell: lookup.cell.clone(),
                inputs: inputs.clone(),
            };
            let main = kept.with_header(header).map_err(|error| error.into_stored_error(&revision.0))?;
            Some(main)
        };
        let source = PromotionSource {
            pull_request: number,
            scope: scope.label(),
            cell: lookup.cell.clone(),
            inputs,
            index: self.relative(&index_key),
            etag: etag.0,
            revision: self.relative(&revision),
            sha256: index.sha256,
            contexts,
        };
        Ok(Some((source, main)))
    }

    /// Whether an original group observed at `head` (root tree `tree`) was
    /// tested against the inputs `inputs` names at the promoted head. An
    /// identity is recomputed at the original head with the promoted plan's
    /// cell: a maintenance-bearing cell's [`maintenance_gate_identity`],
    /// otherwise its closure's; the stored key is never taken as that
    /// comparison.
    async fn compare(
        &mut self,
        inputs: &InputDescriptor,
        cell: &CellKey,
        head: &str,
        tree: &str,
    ) -> Result<ContextOutcome, EvidenceError> {
        let matches = |same: bool| if same { ContextOutcome::Promoted } else { ContextOutcome::InputsDiffer };
        match inputs {
            InputDescriptor::Tree(expected) | InputDescriptor::Narrowed { tree: expected, .. } => {
                Ok(matches(expected.0 == tree))
            }
            InputDescriptor::Identity(expected) | InputDescriptor::NarrowedIdentity { identity: expected, .. } => {
                let plan = self.request.plan();
                let maintenance = plan.cell(cell).filter(|planned| planned.maintenance_bearing());
                let inputs = plan.cell(cell).and_then(|planned| plan.inputs_of(planned));
                if maintenance.is_none() && inputs.is_none() {
                    return Ok(ContextOutcome::InputsUnproved);
                }
                // A maintenance identity binds the environment, so the cache
                // is keyed by it too.
                let cache = (head.to_owned(), cell.clone());
                let identity = match self.identities.get(&cache) {
                    Some(identity) => identity.clone(),
                    None => {
                        let original = ObjectId(head.to_owned());
                        let identity = match (maintenance, inputs) {
                            (Some(planned), _) => maintenance_gate_identity(self.git, plan, planned, &original)
                                .await?
                                .expect("a maintenance-bearing cell has a maintenance identity"),
                            (None, Some(inputs)) => gate_input_identity(self.git, &original, &inputs).await?,
                            (None, None) => unreachable!("refused above"),
                        };
                        self.identities.insert(cache, identity.clone());
                        identity
                    }
                };
                Ok(match identity {
                    InputIdentity::Proved(found) => matches(&found == expected),
                    InputIdentity::Unproved(_) => ContextOutcome::InputsUnproved,
                })
            }
        }
    }

    /// Points `cell`'s `latest.json` at what its index names now, for the
    /// promoted head.
    async fn point(&self, cell: &CellKey, inputs: &InputDescriptor, receipt: &AppendReceipt) -> Result<(), EvidenceError> {
        let Some(body) = self.store.get(&receipt.index, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Err(Self::malformed(&receipt.index, "was written by this promotion and is now absent"));
        };
        let bytes = body.bytes().await?;
        let index = CellIndex::load(&bytes).map_err(|error| error.into_stored_error(&receipt.index.0))?;
        if index.schema_version() == 1 {
            return Ok(());
        }
        let pointer = MainPointer {
            head: self.request.head().0.clone(),
            inputs: inputs.segments()?.join("/"),
            revision: index.revision,
            sha256: index.sha256,
            bytes: index.bytes,
        };
        advance_pointer(self.store, self.keys, self.git, cell, &pointer).await?;
        Ok(())
    }
}

/// Promoted records cite blobs already in the bucket; the append protocol
/// re-reads them from there.
struct BucketBlobs<'a> {
    store: &'a dyn ObjectStore,
    keys: &'a Keys,
}

#[async_trait]
impl BlobSource for BucketBlobs<'_> {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        let key = self.keys.blob(sha256)?;
        match self.store.get(&key, MEMBER_LIMIT as u64).await? {
            Some(body) => Ok(Some(Bytes::from(body.bytes().await?))),
            None => Err(EvidenceError::Missing(format!(
                "{}: cited as available by a record being promoted, and absent",
                key.0
            ))),
        }
    }
}
