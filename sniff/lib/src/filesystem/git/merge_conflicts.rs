//! The merge in memory that predicts conflicts where Git cannot, and the
//! analysis of a merge's inputs that every prediction shares.
//!
//! `comparison` decides which of the two merges. It asks Git first.
//!
//! The pinned `gix` facade's `Repository::merge_commits()` cannot enforce this
//! module's boundary because its resource cache consults the live index for
//! attributes. This module therefore uses `gix::merge::plumbing::commit` with
//! an index and attribute stack built only from the captured `ours` tree. The
//! probe enables object-memory storage before merging, so merged blobs, trees,
//! and virtual merge bases never reach the on-disk object database. No direct
//! plumbing dependency is needed because `gix` re-exports the required merge,
//! filter, worktree, index, and object APIs.
//!
//! Applicable external drivers, filters, and `merge.renormalize` are rejected
//! before the merge runs, not after: the built-in text driver is only a valid
//! approximation once nothing external could have changed the outcome, and a
//! clean built-in result is not evidence that it could not. "Applicable" is
//! scoped to the paths participating in the merge, so a merge touching no path
//! at all is exempt and still returns `[]`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use gix::ObjectId;
use gix::bstr::{BStr, BString, ByteSlice};

use super::comparison::{MergeSettings, SelectedPrograms, reject_external_programs};
use crate::performance::{self, counters};
use crate::{Result, SniffError};

/// The paths that merging `theirs` into `ours` would leave in conflict, from
/// committed content alone, for tests that hold a repository handle.
#[cfg(test)]
pub(crate) fn merge_conflicts_between(
    repo: &gix::Repository,
    ours: ObjectId,
    theirs: ObjectId,
) -> Result<Vec<PathBuf>> {
    use super::comparison::{ComparisonContext, MergePolicy};
    ComparisonContext::capture_from(repo, MergePolicy::CommittedOnly)?.conflict_paths(ours, theirs)
}

/// What a merge found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MergeOutcome {
    Clean,
    /// The unresolved paths, from [`sorted_paths`]. Empty for a conflict that
    /// leaves no unmerged index entry.
    Conflicts(Vec<PathBuf>),
}

/// A merge of two commits, inspected but not run. Everything it writes stays
/// in memory.
pub(crate) struct PreparedMerge {
    probe: gix::Repository,
    ours: ObjectId,
    theirs: ObjectId,
    ours_index: gix::index::File,
    diff_cache: gix::diff::blob::Platform,
    participating: Participating,
}

impl PreparedMerge {
    /// `bases` are all best common ancestors of the two commits, at least one.
    pub(super) fn new(
        repo: &gix::Repository,
        ours: ObjectId,
        theirs: ObjectId,
        bases: &[ObjectId],
    ) -> Result<Self> {
        let probe = repo.clone().with_object_memory();
        let ours_tree = commit_tree(&probe, ours)?;
        let theirs_tree = commit_tree(&probe, theirs)?;
        let ours_index = probe
            .index_from_tree(&ours_tree)
            .map_err(|error| SniffError::git("merge_ours_index", error))?;
        let mut diff_cache = committed_diff_cache(&probe, &ours_index)?;
        // A base that is one of the sides means one tip already contains the
        // other: git takes a side wholesale and never merges any content. No
        // path participates, however far the tips have diverged, so no driver,
        // filter, or renormalization can apply.
        let participating = if bases.contains(&ours) || bases.contains(&theirs) {
            Participating::default()
        } else {
            participating_changes(&probe, ours_tree, theirs_tree, bases, &mut diff_cache)?
        };
        Ok(Self { probe, ours, theirs, ours_index, diff_cache, participating })
    }

    /// The destination's tree as an index.
    pub(super) fn ours_index(&self) -> &gix::index::State {
        &self.ours_index
    }

    /// Every path that differs between a merge base and either side.
    pub(super) fn participating_paths(&self) -> &BTreeSet<BString> {
        &self.participating.paths
    }

    /// Whether the merge has to search for renames, which can cost hundreds of
    /// times as much as the rest of it. Always for a virtual merge base.
    pub(super) fn needs_rename_search(&self) -> bool {
        self.participating.renames_can_interact
    }

    /// Reject what the built-in merge cannot model: external programs,
    /// renormalization, and a merge of submodule histories.
    ///
    /// Must precede [`Self::merge`]: the built-in approximation is only a valid
    /// prediction once no external driver or filter could have changed its
    /// outcome. No participating path means the merge is trivial, and nothing
    /// is rejected.
    pub(super) fn reject_unsafe_configuration(
        &self,
        config: &gix::config::File,
        settings: &MergeSettings,
    ) -> Result<()> {
        if let Some(path) = &self.participating.divergent_submodule {
            return Err(submodule_error(path.as_bstr()));
        }
        let mut stack = committed_attribute_stack(&self.probe, &self.ours_index);
        reject_external_programs(config, settings, &self.participating.paths, |paths| {
            paths.iter().map(|path| selected_programs(&self.probe, &mut stack, path.as_bstr())).collect()
        })
    }

    /// Runs the merge, with the full rename search when it is needed.
    pub(super) fn merge(mut self) -> Result<MergeOutcome> {
        performance::increment_counter(counters::GIT_GIX_MERGES, 1);
        let probe = &self.probe;
        let attribute_stack = committed_attribute_stack(probe, &self.ours_index);
        let filter =
            gix::filter::plumbing::Pipeline::new(Default::default(), probe.object_hash(), Default::default());
        let pipeline = gix::merge::blob::Pipeline::new(Default::default(), filter, Default::default());
        let default_driver = probe.config_snapshot().string("merge.default");
        let mut blob_merge = gix::merge::blob::Platform::new(
            pipeline,
            gix::merge::blob::pipeline::Mode::ToGit,
            attribute_stack,
            Vec::new(),
            gix::merge::blob::platform::Options { default_driver },
        );
        let commit_graph = probe
            .commit_graph_if_enabled()
            .map_err(|error| SniffError::git("merge_commit_graph", error))?;
        let mut graph = probe.revision_graph(commit_graph.as_ref());
        let mut tree_options: gix::merge::plumbing::tree::Options = probe
            .tree_merge_options()
            .map_err(|error| SniffError::git("merge_options", error))?
            .into();
        tree_options.fail_on_conflict = None;
        if !self.participating.renames_can_interact {
            // Similarity scoring diffs every deleted file against every added one,
            // which on long-diverged branches costs hundreds of times the merge.
            tree_options.rewrites = None;
        }
        let options = gix::merge::plumbing::commit::Options {
            allow_missing_merge_base: false,
            tree_merge: tree_options,
            use_first_merge_base: false,
        };
        let labels = gix::merge::blob::builtin_driver::text::Labels {
            ancestor: None,
            current: Some(BStr::new(b"HEAD")),
            other: Some(BStr::new(b"MERGE_HEAD")),
        };
        let outcome = gix::merge::plumbing::commit(
            self.ours,
            self.theirs,
            labels,
            &mut graph,
            &mut self.diff_cache,
            &mut blob_merge,
            probe,
            &mut |id| id.to_string(),
            options,
        )
        .map_err(|error| SniffError::git("merge", error))?;

        let unresolved = gix::merge::tree::TreatAsUnresolved::git();
        let conflicted = outcome.tree_merge.has_unresolved_conflicts(unresolved);
        let mut merged_tree = outcome.tree_merge.tree;
        let merged_tree_id = merged_tree
            .write(|tree| probe.write_object(tree).map(|id| id.detach()))
            .map_err(|error| SniffError::git("merge_tree", error))?;
        let mut index = probe
            .index_from_tree(&merged_tree_id)
            .map_err(|error| SniffError::git("merge_index", error))?;
        gix::merge::tree::apply_index_entries(
            &outcome.tree_merge.conflicts,
            unresolved,
            &mut index,
            gix::merge::plumbing::tree::apply_index_entries::RemovalMode::Prune,
        );

        let state: &gix::index::State = &index;
        let unmerged = index
            .entries()
            .iter()
            .filter(|entry| entry.stage() != gix::index::entry::Stage::Unconflicted);
        let paths = sorted_paths(unmerged.map(|entry| entry.path(state)));
        Ok(if conflicted || !paths.is_empty() { MergeOutcome::Conflicts(paths) } else { MergeOutcome::Clean })
    }
}

fn commit_tree(repo: &gix::Repository, commit: ObjectId) -> Result<ObjectId> {
    let commit = repo.find_commit(commit).map_err(|error| SniffError::git("merge_commit", error))?;
    Ok(commit.tree_id().map_err(|error| SniffError::git("merge_tree", error))?.detach())
}

/// A submodule that both sides moved to different commits: only the
/// submodule's own history, which no prediction reads, can tell whether one
/// contains the other.
pub(super) fn submodule_error(path: &BStr) -> SniffError {
    let reason = format!("both sides moved the submodule '{path}' to different commits");
    SniffError::git("merge", std::io::Error::other(reason))
}

fn committed_diff_cache(
    repo: &gix::Repository,
    index: &gix::index::State,
) -> Result<gix::diff::blob::Platform> {
    let filter = gix::filter::plumbing::Pipeline::new(
        repo.command_context()
            .map_err(|error| SniffError::git("merge_command_context", error))?,
        repo.object_hash(),
        Default::default(),
    );
    let pipeline =
        gix::diff::blob::Pipeline::new(Default::default(), filter, Vec::new(), Default::default());
    let options = gix::diff::blob::platform::Options {
        algorithm: Some(
            repo.diff_algorithm()
                .map_err(|error| SniffError::git("merge_diff_algorithm", error))?,
        ),
        skip_internal_diff_if_external_is_configured: false,
    };
    Ok(gix::diff::blob::Platform::new(
        options,
        pipeline,
        gix::diff::blob::pipeline::Mode::ToGit,
        committed_attribute_stack(repo, index),
    ))
}

fn committed_attribute_stack(
    repo: &gix::Repository,
    index: &gix::index::State,
) -> gix::worktree::Stack {
    let mut collection = Default::default();
    // The built-in `binary` macro turns the text merge off, so it has to be known.
    let globals = gix::attrs::Search::new_globals(None::<PathBuf>, &mut Vec::new(), &mut collection)
        .expect("no file is read");
    let attributes = gix::worktree::stack::state::Attributes::new(
        globals,
        None,
        gix::worktree::stack::state::attributes::Source::IdMapping,
        collection,
    );
    let state = gix::worktree::stack::State::AttributesStack(attributes);
    let ignore_case = repo
        .config_snapshot()
        .boolean("core.ignoreCase")
        .unwrap_or(false);
    gix::worktree::Stack::from_state_and_ignore_case(
        repo.workdir().unwrap_or(repo.git_dir()),
        ignore_case,
        state,
        index,
        index.path_backing(),
    )
}

/// What takes part in a merge, observed before the merge runs.
#[derive(Debug, Default)]
struct Participating {
    paths: BTreeSet<BString>,
    /// Whether detecting renames could change the outcome. `true` whenever
    /// that was not ruled out, as for a virtual merge base.
    renames_can_interact: bool,
    /// See [`divergent_submodule`].
    divergent_submodule: Option<BString>,
}

/// One side's changes since the merge base, by how they can meet the other's.
#[derive(Debug, Default)]
pub(super) struct SideChanges {
    /// Every changed path except modified directories, which only say that
    /// something below them changed.
    touched: BTreeSet<BString>,
    added: BTreeSet<BString>,
    deleted: BTreeSet<BString>,
    pub(super) submodules: BTreeMap<BString, SubmoduleChange>,
}

/// The commits a submodule entry pins before and after a change; `None`
/// where the path holds no submodule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SubmoduleChange {
    pub(super) base: Option<ObjectId>,
    pub(super) tip: Option<ObjectId>,
}

/// The first submodule whose merge would need its own history, given both
/// sides' changes since each merge base.
///
/// With one base that takes three different pinned commits. Several bases are
/// first merged with each other, so there any two that both sides had a part
/// in are enough.
pub(super) fn divergent_submodule(sides: &[(SideChanges, SideChanges)]) -> Option<BString> {
    let all = || sides.iter().flat_map(|(ours, theirs)| [(true, ours), (false, theirs)]);
    let paths: BTreeSet<&BString> = all().flat_map(|(_, side)| side.submodules.keys()).collect();
    let diverges = |path: &BString| {
        if let [(ours, theirs)] = sides {
            let (Some(ours), Some(theirs)) = (ours.submodules.get(path), theirs.submodules.get(path)) else {
                return false;
            };
            return ours.base.is_some() && ours.tip.is_some() && theirs.tip.is_some() && ours.tip != theirs.tip;
        }
        let mut changed = [false; 2];
        let mut tips = [None; 2];
        let mut pinned = BTreeSet::new();
        for (is_ours, side) in all() {
            if let Some(change) = side.submodules.get(path) {
                changed[usize::from(is_ours)] = true;
                tips[usize::from(is_ours)] = change.tip;
                pinned.extend(change.base.into_iter().chain(change.tip));
            }
        }
        changed == [true; 2] && tips[0] != tips[1] && pinned.len() > 1
    };
    paths.into_iter().find(|path| diverges(path)).cloned()
}

impl SideChanges {
    /// Whether one of this side's renames could meet a change in `other`.
    ///
    /// A rename pairs a deletion with an addition, and the merge treats it
    /// differently from that separate pair only where the other side changed
    /// the same path, one above it, or one below it (which includes a file
    /// added to a renamed directory).
    fn renames_can_meet(&self, other: &Self) -> bool {
        !self.added.is_empty()
            && !self.deleted.is_empty()
            && self
                .added
                .iter()
                .chain(&self.deleted)
                .any(|path| overlaps(path.as_bstr(), &other.touched))
    }
}

/// Whether `paths` holds `path`, a directory above it, or anything below it.
fn overlaps(path: &BStr, paths: &BTreeSet<BString>) -> bool {
    let contains = |candidate: &[u8]| paths.contains(candidate.as_bstr());
    if contains(path) || path.find_iter("/").any(|end| contains(&path[..end])) {
        return true;
    }
    let mut below = path.to_owned();
    below.push(b'/');
    paths
        .range::<BString, _>(&below..)
        .next()
        .is_some_and(|next| next.starts_with(&below))
}

/// The changes taking part in the merge. `paths` holds every path that differs between a
/// merge base and either side.
///
/// This is deliberately wider than the set of paths the built-in merge reports
/// as conflicted. A path is only safe to predict once nothing external could
/// apply to it, and whether an external driver conflicts is exactly what the
/// built-in approximation cannot answer.
///
/// `diff_cache` must be the committed-tree cache: the diff platform otherwise
/// builds its own from the live index, which this module must never read.
fn participating_changes(
    repo: &gix::Repository,
    ours_tree: ObjectId,
    theirs_tree: ObjectId,
    bases: &[ObjectId],
    diff_cache: &mut gix::diff::blob::Platform,
) -> Result<Participating> {
    let mut paths = BTreeSet::new();
    let mut sides = Vec::new();
    for base in bases {
        let base_tree = commit_tree(repo, *base)?;
        let ours = collect_tree_changes(repo, base_tree, ours_tree, diff_cache, &mut paths)?;
        let theirs = collect_tree_changes(repo, base_tree, theirs_tree, diff_cache, &mut paths)?;
        sides.push((ours, theirs));
    }
    let renames_can_interact = match sides.as_slice() {
        [(ours, theirs)] => ours.renames_can_meet(theirs) || theirs.renames_can_meet(ours),
        _ => true,
    };
    Ok(Participating { paths, renames_can_interact, divergent_submodule: divergent_submodule(&sides) })
}

fn collect_tree_changes(
    repo: &gix::Repository,
    from: gix::ObjectId,
    to: gix::ObjectId,
    diff_cache: &mut gix::diff::blob::Platform,
    out: &mut BTreeSet<BString>,
) -> Result<SideChanges> {
    use gix::object::tree::diff::Change;

    let mut side = SideChanges::default();
    let from = repo
        .find_tree(from)
        .map_err(|error| SniffError::git("merge_participating_from_tree", error))?;
    let to = repo
        .find_tree(to)
        .map_err(|error| SniffError::git("merge_participating_to_tree", error))?;
    from.changes()
        .map_err(|error| SniffError::git("merge_participating_diff", error))?
        // Rename tracking would read blobs to score similarity while adding
        // nothing: an untracked rename already yields both endpoints.
        .options(|options| {
            options.track_rewrites(None);
        })
        .for_each_to_obtain_tree_with_cache(&to, diff_cache, |change| {
            let path = change.location().to_owned();
            let pin = |mode: gix::object::tree::EntryMode, id: gix::Id<'_>| mode.is_commit().then(|| id.detach());
            let submodule = match &change {
                Change::Addition { entry_mode, id, .. } => {
                    SubmoduleChange { base: None, tip: pin(*entry_mode, *id) }
                }
                Change::Deletion { entry_mode, id, .. } => {
                    SubmoduleChange { base: pin(*entry_mode, *id), tip: None }
                }
                Change::Modification { previous_entry_mode, previous_id, entry_mode, id, .. } => {
                    SubmoduleChange { base: pin(*previous_entry_mode, *previous_id), tip: pin(*entry_mode, *id) }
                }
                Change::Rewrite { .. } => SubmoduleChange { base: None, tip: None },
            };
            if submodule.base.is_some() || submodule.tip.is_some() {
                side.submodules.insert(path.clone(), submodule);
            }
            match &change {
                Change::Addition { .. } => {
                    side.added.insert(path.clone());
                }
                Change::Deletion { .. } => {
                    side.deleted.insert(path.clone());
                }
                Change::Modification { .. } | Change::Rewrite { .. } => {}
            }
            let modified_directory = matches!(
                &change,
                Change::Modification { previous_entry_mode, entry_mode, .. }
                    if previous_entry_mode.is_tree() && entry_mode.is_tree()
            );
            if !modified_directory {
                side.touched.insert(path.clone());
            }
            out.insert(path);
            Ok::<_, gix::Error>(gix::object::tree::diff::Action::Continue(()))
        })
        .map_err(|error| SniffError::git("merge_participating_changes", error))?;
    Ok(side)
}

/// The programs that the committed attributes select for `path`.
fn selected_programs(
    repo: &gix::Repository,
    stack: &mut gix::worktree::Stack,
    path: &BStr,
) -> Result<SelectedPrograms> {
    use gix::filter::plumbing::attributes::StateRef;

    let mut selected = gix::filter::plumbing::attributes::search::Outcome::default();
    selected.initialize_with_selection(&Default::default(), ["merge", "filter"]);
    stack
        .at_entry(path, None, repo)
        .map_err(|error| SniffError::git("merge_attributes", error))?
        .matching_attributes(&mut selected);
    let mut assignments = selected.iter_selected();
    let merge = assignments.next().expect("selected merge attribute").assignment.state;
    let filter = assignments.next().expect("selected filter attribute").assignment.state;
    let name = |state| match state {
        StateRef::Value(name) => Some(name.as_bstr().to_owned()),
        _ => None,
    };
    Ok(SelectedPrograms {
        uses_default_driver: matches!(merge, StateRef::Unspecified),
        driver: name(merge),
        filter: name(filter),
    })
}

pub(super) fn lossy_path(bytes: &BStr) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes.as_ref()).as_ref())
}

/// Repository paths as every prediction reports them: sorted by their
/// portable spelling, without duplicates.
pub(super) fn sorted_paths<'a>(paths: impl IntoIterator<Item = &'a BStr>) -> Vec<PathBuf> {
    let mut paths: Vec<_> = paths.into_iter().map(lossy_path).collect();
    paths.sort_by_key(|path| portable_path(path));
    paths.dedup_by(|left, right| portable_path(left) == portable_path(right));
    paths
}

fn portable_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(paths: &[&str]) -> BTreeSet<BString> {
        paths.iter().map(|path| BString::from(*path)).collect()
    }

    fn side(added: &[&str], deleted: &[&str], modified: &[&str]) -> SideChanges {
        let (added, deleted) = (paths(added), paths(deleted));
        let mut touched = paths(modified);
        touched.extend(added.iter().chain(&deleted).cloned());
        SideChanges {
            touched,
            added,
            deleted,
            submodules: BTreeMap::new(),
        }
    }

    #[test]
    fn renames_meet_only_changes_at_above_or_below_their_ends() {
        let renamed = side(&["new/file"], &["old/file"], &[]);
        for (modified, expected) in [
            ("old/file", true),
            ("new/file", true),
            ("old", true),
            ("new/file/child", true),
            ("old/file.txt", false),
            ("old/file-2/child", false),
            ("old/other", false),
            ("ol", false),
        ] {
            let other = side(&[], &[], &[modified]);
            assert_eq!(renamed.renames_can_meet(&other), expected, "{modified}");
        }
    }

    #[test]
    fn a_side_without_both_ends_of_a_rename_has_none() {
        let other = side(&[], &[], &["file"]);
        assert!(!side(&["file"], &[], &[]).renames_can_meet(&other));
        assert!(!side(&[], &["file"], &[]).renames_can_meet(&other));
    }

    use crate::filesystem::git::comparison::merge_bases;
    use crate::filesystem::git::comparison::test_support::{Change, Repo};

    fn open(repo: &Repo) -> gix::Repository {
        gix::open_opts(&repo.root, gix::open::Options::isolated()).unwrap()
    }

    fn prepare(repo: &gix::Repository, ours: ObjectId, theirs: ObjectId) -> PreparedMerge {
        let bases = merge_bases(repo, ours, theirs).unwrap();
        PreparedMerge::new(repo, ours, theirs, &bases).unwrap()
    }

    /// `needs_rename_search` is what a listing asks to avoid the search; the
    /// merge itself always completes.
    #[test]
    fn a_rename_search_is_announced_exactly_when_the_merge_needs_it() {
        use Change::{Delete, Write};
        let text = "1\n2\n3\n4\n5\n6\n7\n8\n";
        let edited = "1\n2\n3\n4\n5\n6\n7\nx\n";
        let rename = [Delete("old"), Write("new", text)];
        let repo = Repo::new();
        let ids = repo.import(&[
            ("base", &[], &[Write("old", text), Write("other", "0\n")]),
            ("ours", &["base"], &rename),
            ("apart", &["base"], &[Write("other", "1\n")]),
            ("meets", &["base"], &[Write("old", edited)]),
            // Two bases: `ours` and `apart` each merged into the other.
            ("cross1", &["ours", "apart"], &[Write("other", "1\n")]),
            ("cross2", &["apart", "ours"], &rename),
        ]);
        let gix = open(&repo);
        for (ours, theirs, searches) in
            [("ours", "apart", false), ("ours", "meets", true), ("cross1", "cross2", true), ("base", "meets", false)]
        {
            let prepared = prepare(&gix, ids[ours], ids[theirs]);
            assert_eq!(prepared.needs_rename_search(), searches, "{ours} and {theirs}");
            assert_eq!(prepared.merge().unwrap(), MergeOutcome::Clean, "{ours} and {theirs}");
        }
        // With the setting off, the same edit meets a deleted file.
        repo.configure("[merge]\nrenames = false\n");
        let outcome = prepare(&open(&repo), ids["ours"], ids["meets"]).merge().unwrap();
        assert_eq!(outcome, MergeOutcome::Conflicts(vec!["old".into()]));
    }

    /// `binary` is a macro of Git's own for `-diff -merge -text`.
    #[test]
    fn built_in_drivers_follow_the_committed_attributes() {
        use Change::Write;
        let far_apart = |first: &str, last: &str| format!("{first}\n2\n3\n4\n5\n6\n7\n{last}\n");
        let (base, ours, theirs) = (far_apart("1", "8"), far_apart("x", "8"), far_apart("1", "y"));
        let rules = "*.bin binary\n*.union merge=union\n";
        let repo = Repo::new();
        let files = |text| ["a.txt", "b.bin"].map(|path| Write(path, text));
        let ids = repo.import(&[
            ("base", &[], &[&files(&base)[..], &[Write(".gitattributes", rules), Write("c.union", "0\n")]].concat()),
            ("ours", &["base"], &[&files(&ours)[..], &[Write("c.union", "1\n")]].concat()),
            ("theirs", &["base"], &[&files(&theirs)[..], &[Write("c.union", "2\n")]].concat()),
        ]);
        let expected = MergeOutcome::Conflicts(vec!["b.bin".into()]);
        assert_eq!(prepare(&open(&repo), ids["ours"], ids["theirs"]).merge().unwrap(), expected);
        // Git takes the attributes from a checkout.
        repo.git(&["checkout", "--quiet", "ours"]);
        let canonical = repo.try_git(&["merge-tree", "--write-tree", "--name-only", "--no-messages", "ours", "theirs"]);
        assert_eq!(String::from_utf8_lossy(&canonical.stdout).lines().skip(1).collect::<Vec<_>>(), ["b.bin"]);
    }

    #[test]
    fn settings_the_merge_cannot_represent_are_errors() {
        let repo = Repo::new();
        let ids = repo.import(&[
            ("base", &[], &[Change::Write("a", "0\n")]),
            ("ours", &["base"], &[Change::Write("a", "1\n")]),
            ("theirs", &["base"], &[Change::Write("a", "2\n")]),
        ]);
        let merge = || merge_conflicts_between(&open(&repo), ids["ours"], ids["theirs"]);
        assert_eq!(merge().unwrap(), [PathBuf::from("a")]);
        repo.configure("[merge]\nrenameLimit = -1\n");
        let error = merge().unwrap_err();
        assert!(matches!(error, SniffError::InvalidGitConfig { key: "merge.renameLimit", .. }), "{error}");
        repo.configure("[merge]\nrenameLimit = 5\ndefault = custom\n[merge \"custom\"]\ndriver = false\n");
        let error = merge().unwrap_err();
        assert!(
            matches!(&error, SniffError::UnsupportedMergeConfiguration { setting, .. } if setting == "merge.custom.driver"),
            "{error}"
        );
    }

    /// The commit both sides share exists only in the references to it.
    #[test]
    fn a_missing_shared_commit_does_not_make_histories_unrelated() {
        let repo = Repo::new();
        let ids = repo.import(&[("base", &[], &[]), ("ours", &["base"], &[]), ("theirs", &["base"], &[]), ("alone", &[], &[])]);
        let gix = open(&repo);
        assert_eq!(merge_bases(&gix, ids["ours"], ids["theirs"]).unwrap(), [ids["base"]]);
        assert!(merge_bases(&gix, ids["ours"], ids["alone"]).unwrap().is_empty());
        let error = merge_conflicts_between(&gix, ids["ours"], ids["alone"]).unwrap_err().to_string();
        assert!(error.contains("no common ancestor"), "{error}");

        let base = ids["base"].to_string();
        std::fs::remove_file(repo.git_dir().join("objects").join(&base[..2]).join(&base[2..])).unwrap();
        let error = merge_bases(&open(&repo), ids["ours"], ids["theirs"]).unwrap_err().to_string();
        assert!(error.contains("merge bases"), "{error}");
    }
}
