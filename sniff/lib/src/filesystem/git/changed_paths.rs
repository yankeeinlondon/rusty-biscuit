//! The changed-path observation: one pinned `HEAD`, one resolved base, one
//! status walk. See [`GitRepo::observe_changed_paths`] and, for a repository
//! report that keeps Git's rename edges,
//! [`GitRepo::observe_changed_paths_with_renames`].

use std::path::{Path, PathBuf};

use gix::bstr::ByteSlice;

use super::git_path::GitPath;
use super::types::{ChangedBase, GitRepo};
use crate::{Result, SniffError};

/// The base commit one changed-path observation compared against, and how
/// it was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResolvedChangedBase {
    /// The base as requested. [`ChangedBase::label`] is how reports name it
    /// (`head` when omitted).
    pub requested: ChangedBase,
    /// The ref the base was read from: `HEAD` for the head forms, the full
    /// tracking or local ref for `upstream` and `default`, and the full name
    /// Git resolved an explicit token through (`refs/tags/v1`). `None` for a
    /// raw object id or a revision expression such as `main~2`.
    pub selected_ref: Option<String>,
    /// Full hex id of the base commit. `None` only for the head forms on an
    /// unborn `HEAD`, whose base is the empty tree.
    pub commit_id: Option<String>,
    /// Whether [`Self::commit_id`] is the merge base of `HEAD` and the
    /// selected ref (`upstream` and `default`) rather than the ref's own tip.
    pub merge_base: bool,
}

/// One changed-path observation: the pinned base and every path Git
/// reports as changed against it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChangedPaths {
    /// The base the paths were observed against. Open its tree with
    /// [`GitRepo::committed_tree_at`] on [`ResolvedChangedBase::commit_id`];
    /// a `None` id is the empty tree, which has nothing to read.
    pub base: ResolvedChangedBase,
    /// Deduplicated repository-relative paths, sorted by bytes.
    pub paths: Vec<GitPath>,
}

/// Whether the status walk may run the repository's configured content
/// filters (`filter.<driver>.clean`/`process`) while comparing the working
/// tree with the index.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StatusFilters {
    /// The existing status pipeline: drivers run as Git would run them.
    Configured,
    /// Every `filter` section is dropped from an in-memory copy of the
    /// configuration, so no driver can run. End-of-line conversion from
    /// `core.autocrlf`/`core.eol` and attributes is unaffected.
    Disabled,
}

impl GitRepo {
    /// Native repository-relative paths Git reports as changed, for the union
    /// of the committed comparison and the working-tree status.
    ///
    /// The file-only projection of [`Self::observe_changed_paths`]: the same
    /// base resolution and path set, except that the status walk keeps the
    /// repository's configured content filters, as `git status` does.
    ///
    /// The set unions: paths differing between the resolved base commit and
    /// the `HEAD` commit (only when the two differ) plus staged, unstaged, and
    /// nonignored untracked paths. A path in several categories appears once.
    /// Renames surface as delete/add pairs, and absence is reported as Git
    /// sees it: whether a path still exists on disk is the caller's concern,
    /// not this method's.
    ///
    /// One status observation answers the working-tree half and conflict
    /// detection. No line statistics, unified patches, rename similarity,
    /// package inventory, or blob read is requested, and no network access
    /// runs. Submodule entries are not descended into.
    ///
    /// ## Returns
    ///
    /// Deduplicated native repository-relative paths, sorted by Git path
    /// bytes.
    ///
    /// ## Errors
    ///
    /// Every error of [`Self::observe_changed_paths`], plus
    /// [`SniffError::InvalidRepositoryPath`] for a changed path this host
    /// cannot spell natively ([`GitPath::to_native_path`]).
    pub fn changed_paths(&self, base: ChangedBase) -> Result<Vec<PathBuf>> {
        self.observe(base, StatusFilters::Configured)?
            .paths
            .iter()
            .map(GitPath::to_native_path)
            .collect()
    }

    /// Observe the paths Git reports as changed against `base`, and the
    /// commit that base pinned.
    ///
    /// `HEAD` is resolved once and pins both halves: the staged comparison
    /// reads that commit's tree (the empty tree when unborn), and the
    /// committed comparison diffs the base commit against the same commit.
    /// The base is resolved locally per [`ChangedBase`]; no fetch runs. One
    /// status walk, with content filters disabled so no repository-defined
    /// command runs, answers staged, unstaged, untracked and conflict
    /// detection; no blob is read.
    ///
    /// ## Errors
    ///
    /// - [`SniffError::BareRepository`]: no working tree to select from.
    /// - [`SniffError::MergeConflicts`]: any index entry is unmerged; the
    ///   error names every conflicted path in the repository.
    /// - [`SniffError::UnresolvedReference`] or
    ///   [`SniffError::NonCommitReference`]: an explicit token names no
    ///   object, or a non-commit object.
    /// - [`SniffError::NoUpstream`], [`SniffError::BaseNeedsBranch`],
    ///   [`SniffError::MissingBaseRef`], [`SniffError::BaseRefNotSymbolic`],
    ///   [`SniffError::NoMergeBase`], [`SniffError::IncompleteHistory`] or
    ///   [`SniffError::MultipleMergeBases`]: `upstream` or `default` could
    ///   not select one merge base.
    /// - [`SniffError::InvalidRepositoryPath`]: Git reported a path that is
    ///   not repository-relative.
    /// - [`SniffError::Git`]: unreadable or malformed index, status, ref,
    ///   rev-parse, peel, merge-base, or tree-diff failure. Decoder panics
    ///   are contained; absent and valid empty indexes remain valid.
    pub fn observe_changed_paths(&self, base: ChangedBase) -> Result<ChangedPaths> {
        self.observe(base, StatusFilters::Disabled)
    }

    /// [`Self::observe_changed_paths`] for a repository report: the same
    /// pinned `HEAD`, base, index observation and path set, with Git's
    /// rename edges retained and joined into moves.
    ///
    /// Each comparison tracks renames with Git's defaults (50% similarity,
    /// at most 1,000 candidates, no copies, empty files never paired): the
    /// base commit to `HEAD`, the `HEAD` tree to the index, and the index to
    /// the working tree, where a destination is a nonignored untracked file.
    /// Content filters stay disabled. Reading blobs for similarity is the
    /// only work this adds to [`Self::observe_changed_paths`].
    ///
    /// Edges of consecutive comparisons that share a path are joined into
    /// one [`ChangedPathMove`] when the chain is unique, its first source
    /// exists only in the base tree and its last destination only on the
    /// current side. Every other edge stays in
    /// [`ChangedPathsWithRenames::renames`] unpaired: an intermediate path
    /// that is neither base nor current, a source that is back on the
    /// current side, or a destination the base already held.
    ///
    /// ## Errors
    ///
    /// As [`Self::observe_changed_paths`]; a blob read failure during
    /// similarity scoring is [`SniffError::Git`].
    pub fn observe_changed_paths_with_renames(&self, base: ChangedBase) -> Result<ChangedPathsWithRenames> {
        self.observe_inner(base, StatusFilters::Disabled, true)
    }

    fn observe(&self, base: ChangedBase, filters: StatusFilters) -> Result<ChangedPaths> {
        self.observe_inner(base, filters, false).map(|observed| observed.changed)
    }

    fn observe_inner(
        &self,
        base: ChangedBase,
        filters: StatusFilters,
        track_renames: bool,
    ) -> Result<ChangedPathsWithRenames> {
        if self.is_bare() {
            return Err(SniffError::BareRepository {
                path: self.repo_root().to_path_buf(),
            });
        }
        self.with_cached_gix(|repo| {
            let head = super::discovery::head_id_opt(repo)?;
            let (resolved, base_commit) = resolve_base(repo, base, head, self.repo_root())?;
            let head_tree = match head {
                Some(id) => repo
                    .find_commit(id)
                    .map_err(|e| SniffError::git("head", e))?
                    .tree_id()
                    .map_err(|e| SniffError::git("head", e))?
                    .detach(),
                None => gix::ObjectId::empty_tree(repo.object_hash()),
            };
            let unfiltered;
            let walked = match filters {
                StatusFilters::Configured => repo,
                StatusFilters::Disabled => {
                    unfiltered = without_filter_drivers(repo)?;
                    &unfiltered
                }
            };
            let (observed, walk_renames) = if track_renames {
                let (observed, renames) =
                    super::status::collect_path_status_with_renames_at(walked, Some(head_tree), report_rewrites())?;
                (observed, Some(renames))
            } else {
                (super::status::collect_path_status_at(walked, Some(head_tree))?, None)
            };
            if !observed.conflicted.is_empty() {
                let mut conflicted: Vec<PathBuf> = observed
                    .conflicted
                    .iter()
                    .map(|path| super::status::bstr_to_path(path.as_bstr()))
                    .collect();
                conflicted.sort();
                return Err(SniffError::MergeConflicts {
                    path: self.repo_root().to_path_buf(),
                    paths: conflicted,
                });
            }

            let mut union = observed.staged;
            union.extend(observed.unstaged);
            union.extend(observed.untracked.iter().cloned());
            let mut committed_renames = Vec::new();
            if let Some(base_commit) = base_commit
                && Some(base_commit) != head
            {
                if track_renames {
                    let (paths, renames) =
                        super::discovery::tip_diff_paths_with_renames(repo, base_commit, head)?;
                    union.extend(paths);
                    committed_renames = renames;
                } else {
                    union.extend(super::discovery::tip_diff_paths(repo, base_commit, head)?);
                }
            }

            let mut paths = union
                .into_iter()
                .map(|path| GitPath::new(Vec::from(path)))
                .collect::<Result<Vec<_>>>()?;
            paths.sort();
            let changed = ChangedPaths {
                base: resolved,
                paths,
            };
            let Some(walk_renames) = walk_renames else {
                return Ok(ChangedPathsWithRenames {
                    changed,
                    renames: Vec::new(),
                    moves: Vec::new(),
                });
            };
            let sides = Sides {
                base_tree: match base_commit {
                    Some(id) => Some(
                        repo.find_commit(id)
                            .map_err(|e| SniffError::git("base", e))?
                            .tree()
                            .map_err(|e| SniffError::git("base", e))?,
                    ),
                    None => None,
                },
                head_tree: repo.find_tree(head_tree).map_err(|e| SniffError::git("head", e))?,
                renames: &walk_renames,
                untracked: &observed.untracked,
            };
            let mut renames = Vec::new();
            for (stage, edges) in [
                (RenameStage::Committed, committed_renames),
                (RenameStage::Staged, walk_renames.staged.clone()),
                (RenameStage::Unstaged, walk_renames.unstaged.clone()),
            ] {
                for (source, destination, exact) in edges {
                    renames.push(RenameEdge {
                        stage,
                        source: GitPath::new(Vec::from(source))?,
                        destination: GitPath::new(Vec::from(destination))?,
                        exact,
                    });
                }
            }
            renames.sort_by(|a, b| (a.stage, &a.source, &a.destination).cmp(&(b.stage, &b.source, &b.destination)));
            let moves = join_moves(&renames, |path| sides.in_base(path), |path| sides.in_current(path))?;
            Ok(ChangedPathsWithRenames {
                changed,
                renames,
                moves,
            })
        })
    }
}

/// Git's default rename detection (`diff.renames`, `-M`): the committed
/// comparison's settings without copies.
fn report_rewrites() -> gix::diff::Rewrites {
    gix::diff::Rewrites {
        copies: None,
        percentage: Some(0.5),
        limit: 1000,
        track_empty: false,
    }
}

/// Which comparison of a repository-report observation reported a rename.
/// Ordered as the comparisons chain: base, `HEAD`, index, working tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum RenameStage {
    /// The base commit to the `HEAD` commit.
    Committed,
    /// The `HEAD` tree to the index.
    Staged,
    /// The index to the working tree.
    Unstaged,
}

/// One rename edge Git's similarity detection reported.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RenameEdge {
    pub stage: RenameStage,
    pub source: GitPath,
    pub destination: GitPath,
    /// Both sides hold the same object (content and, for the walk, the
    /// same Git form after end-of-line conversion).
    pub exact: bool,
}

/// A base path joined to the current path it moved to through a unique
/// chain of [`RenameEdge`]s.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub struct ChangedPathMove {
    /// Present in the base tree, absent on the current side.
    pub base: GitPath,
    /// Present on the current side, absent from the base tree.
    pub current: GitPath,
}

/// [`ChangedPaths`] with the rename evidence of
/// [`GitRepo::observe_changed_paths_with_renames`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ChangedPathsWithRenames {
    /// Exactly what [`GitRepo::observe_changed_paths`] reports.
    pub changed: ChangedPaths,
    /// Every edge, joined or not, by stage then source and destination.
    pub renames: Vec<RenameEdge>,
    /// Joined moves, by base path.
    pub moves: Vec<ChangedPathMove>,
}

/// Where a path exists, for deciding the ends of a rename chain.
struct Sides<'a, 'repo> {
    base_tree: Option<gix::Tree<'repo>>,
    head_tree: gix::Tree<'repo>,
    renames: &'a super::status::StatusRenames,
    untracked: &'a std::collections::HashSet<gix::bstr::BString>,
}

impl Sides<'_, '_> {
    fn in_base(&self, path: &GitPath) -> Result<bool> {
        match &self.base_tree {
            Some(tree) => tree_holds(tree, path),
            None => Ok(false),
        }
    }

    /// Present in the working tree as Git sees it: untracked, or tracked by
    /// the index and not deleted from disk.
    fn in_current(&self, path: &GitPath) -> Result<bool> {
        let key = gix::bstr::BStr::new(path.as_bytes());
        if self.untracked.contains(key) {
            return Ok(true);
        }
        if self.renames.unstaged_deleted.contains(key) {
            return Ok(false);
        }
        if self.renames.staged_added.contains(key) {
            return Ok(true);
        }
        if self.renames.staged_deleted.contains(key) {
            return Ok(false);
        }
        tree_holds(&self.head_tree, path)
    }
}

fn tree_holds(tree: &gix::Tree<'_>, path: &GitPath) -> Result<bool> {
    let entry = tree
        .lookup_entry(path.as_bytes().split(|byte| *byte == b'/'))
        .map_err(|e| SniffError::git("tree", e))?;
    Ok(entry.is_some_and(|entry| !entry.mode().is_tree()))
}

/// Joins `edges` (sorted by stage) into moves. An edge is joinable only
/// when no other edge of its stage shares its source or destination; a
/// chain starts at an edge whose source no earlier edge produced and takes
/// the one later edge leaving each destination.
pub(crate) fn join_moves(
    edges: &[RenameEdge],
    in_base: impl Fn(&GitPath) -> Result<bool>,
    in_current: impl Fn(&GitPath) -> Result<bool>,
) -> Result<Vec<ChangedPathMove>> {
    use std::collections::HashMap;

    let mut sources: HashMap<(RenameStage, &GitPath), usize> = HashMap::new();
    let mut destinations: HashMap<(RenameStage, &GitPath), usize> = HashMap::new();
    for edge in edges {
        *sources.entry((edge.stage, &edge.source)).or_default() += 1;
        *destinations.entry((edge.stage, &edge.destination)).or_default() += 1;
    }
    let unique = |edge: &RenameEdge| {
        sources[&(edge.stage, &edge.source)] == 1 && destinations[&(edge.stage, &edge.destination)] == 1
    };
    let joinable: Vec<&RenameEdge> = edges.iter().filter(|edge| unique(edge)).collect();
    let next = |from: &RenameEdge| -> Vec<&RenameEdge> {
        joinable
            .iter()
            .copied()
            .filter(|edge| edge.stage > from.stage && edge.source == from.destination)
            .collect()
    };
    let mut moves = Vec::new();
    for start in &joinable {
        let produced_earlier = joinable
            .iter()
            .any(|edge| edge.stage < start.stage && edge.destination == start.source);
        if produced_earlier {
            continue;
        }
        let mut end = *start;
        let mut ambiguous = false;
        loop {
            let following = next(end);
            match following.as_slice() {
                [] => break,
                [only] => end = only,
                _ => {
                    ambiguous = true;
                    break;
                }
            }
        }
        if ambiguous || start.source == end.destination {
            continue;
        }
        if in_base(&start.source)?
            && !in_current(&start.source)?
            && in_current(&end.destination)?
            && !in_base(&end.destination)?
        {
            moves.push(ChangedPathMove {
                base: start.source.clone(),
                current: end.destination.clone(),
            });
        }
    }
    moves.sort();
    Ok(moves)
}

/// A copy of `repo` whose in-memory configuration has no `filter` section,
/// so a status walk over it can run no clean or process driver. The
/// configuration on disk is never touched.
fn without_filter_drivers(repo: &gix::Repository) -> Result<gix::Repository> {
    let mut unfiltered = repo.clone();
    let mut config = unfiltered.config_snapshot_mut();
    let ids: Vec<_> = config
        .sections_and_ids_by_name("filter")
        .into_iter()
        .flatten()
        .map(|(_, id)| id)
        .collect();
    for id in ids {
        config.remove_section_by_id(id);
    }
    config
        .commit()
        .map_err(|e| SniffError::git("status config", e))?;
    Ok(unfiltered)
}

/// Resolve `base` against `head` to its report metadata and the commit the
/// committed comparison diffs (`None` for the empty tree).
fn resolve_base(
    repo: &gix::Repository,
    base: ChangedBase,
    head: Option<gix::ObjectId>,
    root: &Path,
) -> Result<(ResolvedChangedBase, Option<gix::ObjectId>)> {
    let (selected_ref, commit, merge_base) = match &base {
        ChangedBase::Omitted | ChangedBase::Head => (Some("HEAD".to_owned()), head, false),
        ChangedBase::Reference(token) => {
            let commit = super::discovery::resolve_commit_base(repo, token, root)?;
            (named_ref(repo, token)?, Some(commit), false)
        }
        ChangedBase::Upstream => {
            let keyword = "upstream";
            let branch = repo
                .head_name()
                .map_err(|e| SniffError::git("head", e))?
                .ok_or_else(|| needs_branch(keyword, "a checked-out branch", "detached", root))?;
            let head = head.ok_or_else(|| needs_branch(keyword, "a HEAD commit", "unborn", root))?;
            let tip_ref = upstream_ref(repo, &branch, root)?;
            let tip = ref_commit(repo, keyword, &tip_ref, root)?;
            let base = merge_base(repo, keyword, head, tip, &tip_ref, root)?;
            (Some(tip_ref), Some(base), true)
        }
        ChangedBase::DefaultBranch => {
            let keyword = "default";
            let head = head.ok_or_else(|| needs_branch(keyword, "a HEAD commit", "unborn", root))?;
            let tip_ref = default_branch_ref(repo, root)?;
            let tip = ref_commit(repo, keyword, &tip_ref, root)?;
            let base = merge_base(repo, keyword, head, tip, &tip_ref, root)?;
            (Some(tip_ref), Some(base), true)
        }
    };
    Ok((
        ResolvedChangedBase {
            requested: base,
            selected_ref,
            commit_id: commit.map(|id| id.to_string()),
            merge_base,
        },
        commit,
    ))
}

fn needs_branch(base: &'static str, needs: &'static str, state: &'static str, root: &Path) -> SniffError {
    SniffError::BaseNeedsBranch {
        base,
        needs,
        state,
        path: root.to_path_buf(),
    }
}

/// The full name of the ref an explicit token resolves through, or `None`
/// when the token is not a ref name (a raw object id or a revision
/// expression such as `main~2`).
fn named_ref(repo: &gix::Repository, token: &str) -> Result<Option<String>> {
    if <&gix::refs::PartialNameRef>::try_from(token).is_err() {
        return Ok(None);
    }
    let reference = repo
        .try_find_reference(token)
        .map_err(|e| SniffError::git("find_reference", e))?;
    Ok(reference.map(|reference| reference.name().as_bstr().to_str_lossy().into_owned()))
}

/// The ref `branch`'s upstream names: the local branch when
/// `branch.<name>.remote` is `.`, otherwise the remote-tracking ref its
/// remote's fetch refspecs map `branch.<name>.merge` to.
fn upstream_ref(repo: &gix::Repository, branch: &gix::refs::FullName, root: &Path) -> Result<String> {
    let short = branch.as_ref().shorten();
    let no_upstream = || SniffError::NoUpstream {
        branch: short.to_str_lossy().into_owned(),
        path: root.to_path_buf(),
    };
    let remote = repo
        .branch_remote_name(short, gix::remote::Direction::Fetch)
        .ok_or_else(no_upstream)?;
    let name = if remote.as_bstr() == "." {
        repo.branch_remote_ref_name(branch.as_ref(), gix::remote::Direction::Fetch)
    } else {
        repo.branch_remote_tracking_ref_name(branch.as_ref(), gix::remote::Direction::Fetch)
    };
    let name = name
        .ok_or_else(no_upstream)?
        .map_err(|e| SniffError::git("upstream", e))?;
    Ok(name.as_bstr().to_str_lossy().into_owned())
}

/// The target of the symbolic ref `refs/remotes/origin/HEAD`. A direct
/// `origin/HEAD` names no branch, so it is an error rather than a tip.
fn default_branch_ref(repo: &gix::Repository, root: &Path) -> Result<String> {
    const ORIGIN_HEAD: &str = "refs/remotes/origin/HEAD";
    let reference = repo
        .try_find_reference(ORIGIN_HEAD)
        .map_err(|e| SniffError::git("find_reference", e))?
        .ok_or_else(|| SniffError::MissingBaseRef {
            base: "default",
            reference: ORIGIN_HEAD.to_owned(),
            path: root.to_path_buf(),
        })?;
    match reference.target() {
        gix::refs::TargetRef::Symbolic(target) => Ok(target.as_bstr().to_str_lossy().into_owned()),
        gix::refs::TargetRef::Object(_) => Err(SniffError::BaseRefNotSymbolic {
            base: "default",
            reference: ORIGIN_HEAD.to_owned(),
            path: root.to_path_buf(),
        }),
    }
}

/// The commit the existing ref `name` peels to.
fn ref_commit(repo: &gix::Repository, base: &'static str, name: &str, root: &Path) -> Result<gix::ObjectId> {
    let reference = repo
        .try_find_reference(name)
        .map_err(|e| SniffError::git("find_reference", e))?
        .ok_or_else(|| SniffError::MissingBaseRef {
            base,
            reference: name.to_owned(),
            path: root.to_path_buf(),
        })?;
    let id = reference
        .into_fully_peeled_id()
        .map_err(|e| SniffError::git("peel", e))?
        .detach();
    super::discovery::resolve_commit_base(repo, &id.to_string(), root)
}

/// The one best common ancestor of `head` and `tip`.
///
/// gix's merge-base search reports every best common ancestor; exactly one
/// is required. In a shallow repository any other outcome — including a
/// walk that fails on a parent beyond the boundary — means the history is
/// too short to trust, not that the histories are unrelated.
fn merge_base(
    repo: &gix::Repository,
    base: &'static str,
    head: gix::ObjectId,
    tip: gix::ObjectId,
    tip_ref: &str,
    root: &Path,
) -> Result<gix::ObjectId> {
    let shallow = repo.is_shallow().map_err(|e| SniffError::git("shallow", e))?;
    let incomplete = || SniffError::IncompleteHistory {
        base,
        tip: tip_ref.to_owned(),
        path: root.to_path_buf(),
    };
    let bases = match repo.merge_bases_many(head, &[tip]) {
        Ok(bases) => bases,
        Err(_) if shallow => return Err(incomplete()),
        Err(e) => return Err(SniffError::git("merge base", e)),
    };
    let mut bases: Vec<gix::ObjectId> = bases.into_iter().map(gix::Id::detach).collect();
    match bases.len() {
        1 => Ok(bases[0]),
        _ if shallow => Err(incomplete()),
        0 => Err(SniffError::NoMergeBase {
            base,
            tip: tip_ref.to_owned(),
            path: root.to_path_buf(),
        }),
        _ => {
            bases.sort();
            Err(SniffError::MultipleMergeBases {
                base,
                tip: tip_ref.to_owned(),
                bases: bases.iter().map(ToString::to_string).collect(),
                path: root.to_path_buf(),
            })
        }
    }
}
