//! Hermetic committed-tip merge conflict prediction.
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

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gix::bstr::{BStr, BString, ByteSlice};

use crate::{Result, SniffError};

/// Merge `theirs` into `ours` without consulting or mutating live repository state.
pub(crate) fn merge_conflicts_between(
    repo: &gix::Repository,
    ours: gix::ObjectId,
    theirs: gix::ObjectId,
) -> Result<Vec<PathBuf>> {
    let probe = repo.clone().with_object_memory();
    let ours_commit = probe
        .find_commit(ours)
        .map_err(|error| SniffError::git("merge_ours_commit", error))?;
    let ours_tree = ours_commit
        .tree_id()
        .map_err(|error| SniffError::git("merge_ours_tree", error))?
        .detach();
    let theirs_commit = probe
        .find_commit(theirs)
        .map_err(|error| SniffError::git("merge_theirs_commit", error))?;
    let theirs_tree = theirs_commit
        .tree_id()
        .map_err(|error| SniffError::git("merge_theirs_tree", error))?
        .detach();

    let ours_index = probe
        .index_from_tree(&ours_tree)
        .map_err(|error| SniffError::git("merge_ours_index", error))?;

    let mut diff_cache = committed_diff_cache(&probe, &ours_index)?;

    // Rejection precedes the merge: the built-in approximation is only a valid
    // prediction once no external driver or filter could have changed its
    // outcome, and running it first would already have executed them.
    let participating = participating_changes(
        &probe,
        ours,
        theirs,
        ours_tree,
        theirs_tree,
        &mut diff_cache,
    )?;
    reject_unsafe_configuration(&probe, &ours_index, &participating.paths)?;

    let attribute_stack = committed_attribute_stack(&probe, &ours_index);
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
    if !participating.renames_can_interact {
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
        ours,
        theirs,
        labels,
        &mut graph,
        &mut diff_cache,
        &mut blob_merge,
        &probe,
        &mut |id| id.to_string(),
        options,
    )
    .map_err(|error| SniffError::git("merge", error))?;

    let mut merged_tree = outcome.tree_merge.tree;
    let merged_tree_id = merged_tree
        .write(|tree| probe.write_object(tree).map(|id| id.detach()))
        .map_err(|error| SniffError::git("merge_tree", error))?;
    let mut index = probe
        .index_from_tree(&merged_tree_id)
        .map_err(|error| SniffError::git("merge_index", error))?;
    gix::merge::tree::apply_index_entries(
        &outcome.tree_merge.conflicts,
        gix::merge::tree::TreatAsUnresolved::git(),
        &mut index,
        gix::merge::plumbing::tree::apply_index_entries::RemovalMode::Prune,
    );

    let state: &gix::index::State = &index;
    let mut paths = index
        .entries()
        .iter()
        .filter(|entry| entry.stage() != gix::index::entry::Stage::Unconflicted)
        .map(|entry| lossy_path(entry.path(state)))
        .collect::<Vec<_>>();
    paths.sort_by_key(|path| portable_path(path));
    paths.dedup_by(|left, right| portable_path(left) == portable_path(right));
    Ok(paths)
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
    let attributes = gix::worktree::stack::state::Attributes::new(
        Default::default(),
        None,
        gix::worktree::stack::state::attributes::Source::IdMapping,
        Default::default(),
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
}

/// One side's changes since the merge base, by how they can meet the other's.
#[derive(Debug, Default)]
struct SideChanges {
    /// Every changed path except modified directories, which only say that
    /// something below them changed.
    touched: BTreeSet<BString>,
    added: BTreeSet<BString>,
    deleted: BTreeSet<BString>,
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
/// When no merge base is reachable — unrelated histories, or a base lookup that
/// fails outright — the sides are compared directly so the caller still receives
/// the real merge error rather than one raised from here.
///
/// `diff_cache` must be the committed-tree cache: the diff platform otherwise
/// builds its own from the live index, which this module must never read.
fn participating_changes(
    repo: &gix::Repository,
    ours: gix::ObjectId,
    theirs: gix::ObjectId,
    ours_tree: gix::ObjectId,
    theirs_tree: gix::ObjectId,
    diff_cache: &mut gix::diff::blob::Platform,
) -> Result<Participating> {
    let bases = repo
        .merge_bases_many(ours, &[theirs])
        .map(|bases| {
            bases
                .into_iter()
                .map(|base| base.detach())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    // A single merge base that is one of the sides means one tip already
    // contains the other, so the merge is a fast-forward or a no-op: git
    // resolves it by taking a side wholesale and never runs a three-way content
    // merge. No path participates, however far the tips have diverged in
    // content, so no driver, filter, or renormalization can apply.
    if bases.len() == 1 && (bases[0] == ours || bases[0] == theirs) {
        return Ok(Participating::default());
    }

    let mut paths = BTreeSet::new();
    if bases.is_empty() {
        collect_tree_changes(repo, ours_tree, theirs_tree, diff_cache, &mut paths)?;
        return Ok(Participating {
            paths,
            renames_can_interact: true,
        });
    }
    let single_base = bases.len() == 1;
    let mut renames_can_interact = !single_base;
    for base in bases {
        let base_tree = repo
            .find_commit(base)
            .map_err(|error| SniffError::git("merge_base_commit", error))?
            .tree_id()
            .map_err(|error| SniffError::git("merge_base_tree", error))?
            .detach();
        let ours = collect_tree_changes(repo, base_tree, ours_tree, diff_cache, &mut paths)?;
        let theirs = collect_tree_changes(repo, base_tree, theirs_tree, diff_cache, &mut paths)?;
        if single_base {
            renames_can_interact = ours.renames_can_meet(&theirs) || theirs.renames_can_meet(&ours);
        }
    }
    Ok(Participating {
        paths,
        renames_can_interact,
    })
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

/// Reject configuration whose external behavior the built-in merge cannot model.
///
/// No participating path means the merge is trivial — same-branch, ancestor,
/// already-contained, or fast-forward — and nothing is accepted on faith, so
/// even `merge.renormalize` is rejection-exempt: git takes a side wholesale and
/// leaves no content for a driver, filter, or renormalization to act on.
/// Rejecting here instead would fail the no-op merges that must return `[]`.
fn reject_unsafe_configuration(
    repo: &gix::Repository,
    ours_index: &gix::index::State,
    paths: &BTreeSet<BString>,
) -> Result<()> {
    let Some(representative) = paths.first() else {
        return Ok(());
    };

    if repo
        .config_snapshot()
        .boolean("merge.renormalize")
        .unwrap_or(false)
    {
        // Renormalization is repository-global rather than path-scoped, so it is
        // reported against a representative participating path.
        return Err(SniffError::UnsupportedMergeConfiguration {
            setting: "merge.renormalize".to_string(),
            path: lossy_path(representative.as_bstr()),
        });
    }

    let default_merge_driver = repo
        .config_snapshot()
        .string("merge.default")
        .map(|value| value.to_string());
    let mut stack = committed_attribute_stack(repo, ours_index);
    for path in paths {
        let mut selected = gix::filter::plumbing::attributes::search::Outcome::default();
        selected.initialize_with_selection(&Default::default(), ["merge", "filter"]);
        stack
            .at_entry(path.as_bstr(), None, repo)
            .map_err(|error| SniffError::git("merge_attributes", error))?
            .matching_attributes(&mut selected);
        let mut assignments = selected.iter_selected();
        let merge = assignments.next().expect("selected merge attribute");
        let filter = assignments.next().expect("selected filter attribute");
        let merge_name = match merge.assignment.state {
            gix::filter::plumbing::attributes::StateRef::Value(name) => {
                Some(name.as_bstr().to_str_lossy().into_owned())
            }
            gix::filter::plumbing::attributes::StateRef::Unspecified => {
                default_merge_driver.clone()
            }
            _ => None,
        };
        if let Some(name) = merge_name.filter(|name| !is_builtin_merge_driver(name)) {
            let setting = format!("merge.{name}.driver");
            if repo.config_snapshot().string(setting.as_str()).is_some() {
                return Err(SniffError::UnsupportedMergeConfiguration {
                    setting,
                    path: lossy_path(path.as_bstr()),
                });
            }
        }

        if let gix::filter::plumbing::attributes::StateRef::Value(name) = filter.assignment.state {
            let name = name.as_bstr().to_str_lossy();
            for suffix in ["process", "clean", "smudge"] {
                let setting = format!("filter.{name}.{suffix}");
                if repo.config_snapshot().string(setting.as_str()).is_some() {
                    return Err(SniffError::UnsupportedMergeConfiguration {
                        setting,
                        path: lossy_path(path.as_bstr()),
                    });
                }
            }
        }
    }
    Ok(())
}

fn is_builtin_merge_driver(name: &str) -> bool {
    matches!(name, "text" | "binary" | "union")
}

fn lossy_path(bytes: &BStr) -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(bytes.as_ref()).as_ref())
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
}
