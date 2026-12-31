//! The gate-input identity itself, and what a cell's identity covers.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use super::just::{Closure, JustGraph, resolve};
use super::ls_tree::{Listing, ls_tree, quote_path};
use super::policy::{gate_global_inputs, planner_gate_of, policy};
use super::routes::{GitTreeView, Refinement, RouteIndex};
use super::{GitObjects, ObjectId};
use crate::error::EvidenceError;

#[cfg(feature = "test-fixtures")]
pub mod v1;

/// The first line of every hashed text, so no digest of another algorithm
/// can equal one of this.
const DOMAIN: &str = "gate-input/v2";

/// The Just file every gate's CI recipes are defined in.
const JUST_ROOT: &str = "justfile";

/// Why an identity could not be computed. Never a mismatch: the cell's
/// equivalence is simply unproved and the work stays scheduled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unproved {
    /// A commit, tree, or blob the identity reads is not available.
    MissingObject(ObjectId),
    /// A Just file is not UTF-8. Only identity algorithm 1 reports it.
    UndecodableJustSource(String),
    /// The plan states other refined inputs for this package than its own
    /// head commit has, so the plan does not describe the commit.
    PlanDisagrees(String),
}

impl fmt::Display for Unproved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingObject(id) => {
                write!(f, "Git object {} is not available here", id.0.get(..9).unwrap_or(&id.0))
            }
            Self::UndecodableJustSource(path) => write!(f, "{path} is not UTF-8"),
            Self::PlanDisagrees(package) => {
                write!(f, "the plan's refined inputs for {package} are not the ones its head commit has")
            }
        }
    }
}

/// A computed identity, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputIdentity {
    /// 64 lowercase hex digits.
    Proved(String),
    Unproved(Unproved),
}

/// One package of a resolved plan, reduced to what its identities need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageClosure {
    pub package: String,
    /// The plan's declared build closure; `None` when the plan declares none.
    pub input_paths: Option<Vec<String>>,
    /// The plan's `input_exclusions` and `input_additions`; `None` when it
    /// states neither.
    pub refinement: Option<Refinement>,
    /// The build closures of the unchanged dependents its check compiles;
    /// empty when it compiles none, or the plan does not state them.
    pub dependent_paths: Vec<String>,
    /// The repository paths its selected L1 tests name; `None` when the plan
    /// does not state them.
    pub selected_test_reads: Option<Vec<String>>,
}

/// What one cell's identity covers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CellInputs {
    pub package: String,
    pub gate: String,
    /// The manifest directories of the package's build closure.
    pub paths: Vec<String>,
    /// The refinement a plan states for its own head commit.
    pub planned: Option<(ObjectId, Refinement)>,
    /// Files and directories covered in full, whatever the refinement leaves
    /// out: the closures of the dependents a check compiles, or the paths
    /// selected tests name.
    pub whole_paths: Vec<String>,
}

/// The inputs of a cell of `package` under `gate`. `head` is the commit the
/// plan was resolved for.
///
/// `None` when the plan does not list `package` or declares no (or an empty)
/// closure for it: no older observation can be proven equivalent, so only
/// exact-tree reuse remains. The first entry naming `package` decides.
pub fn cell_inputs(
    packages: &[PackageClosure],
    package: &str,
    gate: &str,
    head: Option<&ObjectId>,
) -> Option<CellInputs> {
    let entry = packages.iter().find(|entry| entry.package == package)?;
    let paths = entry.input_paths.clone().filter(|paths| !paths.is_empty())?;
    Some(CellInputs {
        package: package.to_owned(),
        gate: gate.to_owned(),
        paths,
        planned: head.cloned().zip(entry.refinement.clone()),
        whole_paths: if gate == "check" { entry.dependent_paths.clone() } else { Vec::new() },
    })
}

/// The identity of a cell's inputs at `commit`.
///
/// SHA-256 over newline-joined UTF-8: `gate-input/v2`, then the sorted
/// `git ls-tree` lines of the package's closure as [`RouteIndex::refine`]
/// refines it at `commit`, of the gate's global inputs, and of the inputs'
/// `whole_paths`, then what the
/// gate's CI recipes execute there. Two commits agree only when nothing the
/// cell compiles, reads as a global input, or runs differs between them.
///
/// The refinement is recomputed here. A plan's own copy is only compared: at
/// the plan's head, a difference is [`Unproved::PlanDisagrees`].
///
/// # Errors
///
/// Only when `git` itself cannot answer. Missing objects are
/// [`InputIdentity::Unproved`].
pub async fn gate_input_identity(
    git: &dyn GitObjects,
    commit: &ObjectId,
    inputs: &CellInputs,
) -> Result<InputIdentity, EvidenceError> {
    #[cfg(feature = "test-fixtures")]
    if policy().identity_algorithm == 1 {
        let paths: Vec<String> = inputs.paths.iter().cloned().chain(gate_global_inputs(&inputs.gate)).collect();
        return v1::gate_input_identity(git, commit, &paths, Some(&inputs.gate)).await;
    }
    let revision = match revision(git, commit).await? {
        Ok(revision) => revision,
        Err(id) => return Ok(InputIdentity::Unproved(Unproved::MissingObject(id))),
    };
    let refinement = revision.refinement(&inputs.package, &inputs.paths);
    if let Some((head, planned)) = &inputs.planned
        && head == commit
        && refinement.as_ref() != Some(planned)
    {
        return Ok(InputIdentity::Unproved(Unproved::PlanDisagrees(inputs.package.clone())));
    }
    let refinement = refinement.unwrap_or_default();
    let excluded: HashSet<String> = refinement.exclusions.iter().map(|path| quote_path(path.as_bytes())).collect();
    let mut lines = match tree_lines(git, commit, &inputs.paths).await? {
        Ok(lines) => lines,
        Err(id) => return Ok(InputIdentity::Unproved(Unproved::MissingObject(id))),
    };
    lines.retain(|line| line.split_once('\t').is_none_or(|(_, path)| !excluded.contains(path)));
    let whole = inputs.whole_paths.iter().cloned();
    let required: Vec<String> = refinement.additions.into_iter().chain(gate_global_inputs(&inputs.gate)).chain(whole).collect();
    match tree_lines(git, commit, &required).await? {
        Ok(required) => lines.extend(required),
        Err(id) => return Ok(InputIdentity::Unproved(Unproved::MissingObject(id))),
    }
    Ok(InputIdentity::Proved(digest(lines, &revision.recipes(&inputs.gate))))
}

/// The identity of exactly `paths` at `commit`: a maintenance suite's
/// declared inputs, which no route or recipe refines.
///
/// # Errors
///
/// Only when `git` itself cannot answer.
pub async fn path_identity(
    git: &dyn GitObjects,
    commit: &ObjectId,
    paths: &[String],
) -> Result<InputIdentity, EvidenceError> {
    #[cfg(feature = "test-fixtures")]
    if policy().identity_algorithm == 1 {
        return v1::gate_input_identity(git, commit, paths, None).await;
    }
    Ok(match tree_lines(git, commit, paths).await? {
        Ok(lines) => InputIdentity::Proved(digest(lines, &[])),
        Err(id) => InputIdentity::Unproved(Unproved::MissingObject(id)),
    })
}

/// How the package's closure is refined at `commit`; the inner `None` when
/// the workspace there cannot be read well enough to leave anything out, and
/// the inner `Err` a missing object.
///
/// # Errors
///
/// Only when `git` itself cannot answer.
pub async fn refined_inputs(
    git: &dyn GitObjects,
    commit: &ObjectId,
    package: &str,
    paths: &[String],
) -> Result<Result<Option<Refinement>, ObjectId>, EvidenceError> {
    Ok(revision(git, commit).await?.map(|revision| revision.refinement(package, paths)))
}

/// Which targets compile which files at `commit`, shared with the identities
/// computed there. The inner `Err` is an object the repository does not have.
///
/// # Errors
///
/// Only when `git` itself cannot answer.
pub async fn committed_routes(
    git: &dyn GitObjects,
    commit: &ObjectId,
) -> Result<Result<Arc<RouteIndex>, ObjectId>, EvidenceError> {
    Ok(revision(git, commit).await?.map(|revision| Arc::clone(&revision.index)))
}

fn digest(lines: BTreeSet<String>, recipes: &[String]) -> String {
    let mut text = vec![DOMAIN.to_owned()];
    text.extend(lines);
    text.extend(recipes.iter().cloned());
    biscuit_hash::sha256_hash_bytes(text.join("\n").as_bytes())
}

/// The `git ls-tree` lines of `paths`. A path Git would refuse (absolute, or
/// leaving the repository) names nothing in the tree. The inner `Err` is a
/// missing object.
async fn tree_lines(
    git: &dyn GitObjects,
    commit: &ObjectId,
    paths: &[String],
) -> Result<Result<BTreeSet<String>, ObjectId>, EvidenceError> {
    let wanted: Vec<&str> = paths.iter().map(String::as_str).filter(|path| !path.is_empty()).collect();
    let listings = match ls_tree(git, commit, &wanted).await? {
        Some(listing) => vec![listing],
        None => {
            let mut listings = Vec::new();
            for path in wanted {
                listings.extend(ls_tree(git, commit, &[path]).await?);
            }
            listings
        }
    };
    let mut lines = BTreeSet::new();
    for listing in listings {
        match listing {
            Listing::Lines(listed) => lines.extend(listed),
            Listing::MissingObject(id) => return Ok(Err(id)),
        }
    }
    Ok(Ok(lines))
}

/// A package and the paths its closure declares.
type Closed = (String, Vec<String>);

/// What identities read from one root tree, whatever cell they are for.
struct Revision {
    index: Arc<RouteIndex>,
    just: JustGraph,
    refinements: Mutex<HashMap<Closed, Option<Refinement>>>,
    recipes: Mutex<BTreeMap<String, Vec<String>>>,
}

impl Revision {
    fn refinement(&self, package: &str, paths: &[String]) -> Option<Refinement> {
        let key = (package.to_owned(), paths.to_vec());
        let mut known = self.refinements.lock().expect("the refinement cache is never poisoned");
        known.entry(key).or_insert_with(|| self.index.refine(package, paths)).clone()
    }

    /// The hashed form of what `gate`'s CI recipes execute. Its first line
    /// says which form it is, so a refined closure cannot equal a whole one.
    fn recipes(&self, gate: &str) -> Vec<String> {
        let gate = planner_gate_of(gate);
        let mut known = self.recipes.lock().expect("the recipe cache is never poisoned");
        let resolved = || {
            let policy = policy();
            let entries: Vec<&str> = policy
                .ci_recipes_all_gates
                .iter()
                .chain(policy.ci_recipes_by_gate.get(gate).into_iter().flatten())
                .map(String::as_str)
                .collect();
            match resolve(&self.just, &entries) {
                Closure::Refined(lines) => std::iter::once("just refined".to_owned()).chain(lines).collect(),
                Closure::Whole { files, .. } => std::iter::once("just whole".to_owned())
                    .chain(files.into_iter().map(|(path, sha256)| format!("{sha256} {path}")))
                    .collect(),
            }
        };
        known.entry(gate.to_owned()).or_insert_with(resolved).clone()
    }
}

/// Root trees the cache holds before it starts over; one evaluation compares
/// its head with a few dozen commits at most.
const REVISION_CACHE_LIMIT: usize = 32;

type RevisionCache = Mutex<HashMap<ObjectId, Arc<Revision>>>;

fn revision_cache() -> &'static RevisionCache {
    static CACHE: OnceLock<RevisionCache> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Index `commit`, once per root tree and process. The inner `Err` is an
/// object the repository does not have; it is never cached, because another
/// reader may have it.
async fn revision(git: &dyn GitObjects, commit: &ObjectId) -> Result<Result<Arc<Revision>, ObjectId>, EvidenceError> {
    let Some(tree) = git.commit_tree(commit).await? else {
        return Ok(Err(commit.clone()));
    };
    if let Some(known) = revision_cache().lock().expect("the revision cache is never poisoned").get(&tree) {
        return Ok(Ok(Arc::clone(known)));
    }
    let view = match GitTreeView::open(git, commit).await? {
        Ok(view) => view,
        Err(id) => return Ok(Err(id)),
    };
    let index = match RouteIndex::build(&view).await? {
        Ok(index) => index,
        Err(id) => return Ok(Err(id)),
    };
    if let Some(id) = index.missing_objects().first() {
        return Ok(Err(id.clone()));
    }
    let just = match JustGraph::load(&view, JUST_ROOT).await? {
        Ok(just) => just,
        Err(id) => return Ok(Err(id)),
    };
    let revision = Arc::new(Revision { index: Arc::new(index), just, refinements: Mutex::default(), recipes: Mutex::default() });
    let mut cache = revision_cache().lock().expect("the revision cache is never poisoned");
    if cache.len() >= REVISION_CACHE_LIMIT {
        cache.clear();
    }
    cache.insert(tree, Arc::clone(&revision));
    Ok(Ok(revision))
}
