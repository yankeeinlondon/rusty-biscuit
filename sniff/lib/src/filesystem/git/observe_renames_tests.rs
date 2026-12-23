//! L1 unit tests for [`GitRepo::observe_changed_paths_with_renames`]: which
//! rename edges each comparison keeps, which chains join into moves, and
//! that the ordinary path set is the one [`GitRepo::observe_changed_paths`]
//! reports for the same checkout.

use std::path::Path;

use super::{MAIN_BRANCH, commit_files, commit_index, discover, repo_with_commit, stage, stage_deletion};
use crate::filesystem::git::{
    ChangedBase, ChangedPathMove, ChangedPathsWithRenames, GitPath, RenameEdge, RenameStage,
};

/// Ten distinct lines, so one edited line keeps a rename above 50%.
fn body(tag: &str) -> String {
    (0..10).map(|line| format!("{tag} line {line}\n")).collect()
}

fn path(text: &str) -> GitPath {
    GitPath::new(text.as_bytes().to_vec()).unwrap()
}

/// Observes with renames and checks that the ordinary observation of the
/// same checkout reports the same base and paths.
fn observe(dir: &Path, base: ChangedBase) -> ChangedPathsWithRenames {
    let with_renames = discover(dir).observe_changed_paths_with_renames(base.clone()).unwrap();
    let ordinary = discover(dir).observe_changed_paths(base).unwrap();
    assert_eq!(with_renames.changed, ordinary, "the rename mode must not change the path set");
    with_renames
}

fn edges(observed: &ChangedPathsWithRenames) -> Vec<(RenameStage, String, String, bool)> {
    observed
        .renames
        .iter()
        .map(|RenameEdge { stage, source, destination, exact, .. }| {
            (*stage, source.escaped(), destination.escaped(), *exact)
        })
        .collect()
}

fn moves(observed: &ChangedPathsWithRenames) -> Vec<(String, String)> {
    observed
        .moves
        .iter()
        .map(|ChangedPathMove { base, current, .. }| (base.escaped(), current.escaped()))
        .collect()
}

/// Moves `from` to `to` on disk and in the index (`git mv`).
fn staged_move(dir: &Path, from: &str, to: &str) {
    std::fs::rename(dir.join(from), dir.join(to)).unwrap();
    stage_deletion(dir, from);
    stage(dir, to);
}

fn head_id(dir: &Path) -> String {
    git2::Repository::open(dir).unwrap().head().unwrap().target().unwrap().to_string()
}

#[test]
fn a_committed_rename_joins_into_a_move() {
    let (dir, _repo) = repo_with_commit(&[("old.txt", &body("moved"))]);
    let base = head_id(dir.path());
    staged_move(dir.path(), "old.txt", "new.txt");
    commit_index(dir.path(), "rename", MAIN_BRANCH);

    let observed = observe(dir.path(), ChangedBase::Reference(base));

    assert_eq!(edges(&observed), [(RenameStage::Committed, "old.txt".into(), "new.txt".into(), true)]);
    assert_eq!(moves(&observed), [("old.txt".to_owned(), "new.txt".to_owned())]);
    assert_eq!(observed.changed.paths, [path("new.txt"), path("old.txt")]);
}

#[test]
fn a_staged_rename_joins_into_a_move() {
    let (dir, _repo) = repo_with_commit(&[("old.txt", &body("moved"))]);
    staged_move(dir.path(), "old.txt", "new.txt");

    let observed = observe(dir.path(), ChangedBase::Omitted);

    assert_eq!(edges(&observed), [(RenameStage::Staged, "old.txt".into(), "new.txt".into(), true)]);
    assert_eq!(moves(&observed), [("old.txt".to_owned(), "new.txt".to_owned())]);
}

#[test]
fn an_unstaged_rename_to_an_untracked_destination_joins_into_a_move() {
    let (dir, _repo) = repo_with_commit(&[("old.txt", &body("moved"))]);
    std::fs::rename(dir.path().join("old.txt"), dir.path().join("new.txt")).unwrap();

    let observed = observe(dir.path(), ChangedBase::Omitted);

    assert_eq!(edges(&observed), [(RenameStage::Unstaged, "old.txt".into(), "new.txt".into(), true)]);
    assert_eq!(moves(&observed), [("old.txt".to_owned(), "new.txt".to_owned())]);
}

#[test]
fn an_edited_rename_above_half_similarity_is_an_inexact_move() {
    let (dir, _repo) = repo_with_commit(&[("old.txt", &body("moved"))]);
    let edited = body("moved").replace("moved line 3", "edited line 3");
    std::fs::remove_file(dir.path().join("old.txt")).unwrap();
    std::fs::write(dir.path().join("new.txt"), edited).unwrap();
    stage_deletion(dir.path(), "old.txt");
    stage(dir.path(), "new.txt");

    let observed = observe(dir.path(), ChangedBase::Omitted);

    assert_eq!(edges(&observed), [(RenameStage::Staged, "old.txt".into(), "new.txt".into(), false)]);
    assert_eq!(moves(&observed), [("old.txt".to_owned(), "new.txt".to_owned())]);
}

#[test]
fn a_dissimilar_replacement_is_no_rename() {
    let (dir, _repo) = repo_with_commit(&[("old.txt", &body("moved"))]);
    std::fs::remove_file(dir.path().join("old.txt")).unwrap();
    std::fs::write(dir.path().join("new.txt"), body("unrelated")).unwrap();
    stage_deletion(dir.path(), "old.txt");
    stage(dir.path(), "new.txt");

    let observed = observe(dir.path(), ChangedBase::Omitted);

    assert!(observed.renames.is_empty(), "{:?}", observed.renames);
    assert!(observed.moves.is_empty());
}

#[test]
fn a_chain_across_all_three_comparisons_joins_into_one_move() {
    let (dir, _repo) = repo_with_commit(&[("a.txt", &body("chained"))]);
    let base = head_id(dir.path());
    staged_move(dir.path(), "a.txt", "b.txt");
    commit_index(dir.path(), "a to b", MAIN_BRANCH);
    staged_move(dir.path(), "b.txt", "c.txt");
    std::fs::rename(dir.path().join("c.txt"), dir.path().join("d.txt")).unwrap();

    let observed = observe(dir.path(), ChangedBase::Reference(base));

    assert_eq!(
        edges(&observed),
        [
            (RenameStage::Committed, "a.txt".into(), "b.txt".into(), true),
            (RenameStage::Staged, "b.txt".into(), "c.txt".into(), true),
            (RenameStage::Unstaged, "c.txt".into(), "d.txt".into(), true),
        ]
    );
    assert_eq!(moves(&observed), [("a.txt".to_owned(), "d.txt".to_owned())]);
}

#[test]
fn a_rename_whose_source_is_back_on_the_current_side_stays_unpaired() {
    let (dir, _repo) = repo_with_commit(&[("old.txt", &body("moved"))]);
    let base = head_id(dir.path());
    staged_move(dir.path(), "old.txt", "new.txt");
    commit_index(dir.path(), "rename", MAIN_BRANCH);
    // An untracked file reappears at the source.
    std::fs::write(dir.path().join("old.txt"), body("returned")).unwrap();

    let observed = observe(dir.path(), ChangedBase::Reference(base));

    assert_eq!(edges(&observed), [(RenameStage::Committed, "old.txt".into(), "new.txt".into(), true)]);
    assert!(observed.moves.is_empty(), "{:?}", observed.moves);
}

#[test]
fn a_rename_from_a_path_the_base_lacked_stays_unpaired() {
    let (dir, _repo) = repo_with_commit(&[("kept.txt", "kept\n")]);
    let base = head_id(dir.path());
    commit_files(dir.path(), "intermediate", MAIN_BRANCH, &[("between.txt", &body("intermediate"))]);
    staged_move(dir.path(), "between.txt", "final.txt");

    let observed = observe(dir.path(), ChangedBase::Reference(base));

    assert_eq!(edges(&observed), [(RenameStage::Staged, "between.txt".into(), "final.txt".into(), true)]);
    assert!(observed.moves.is_empty(), "{:?}", observed.moves);
}

fn edge(stage: RenameStage, source: &str, destination: &str) -> RenameEdge {
    RenameEdge { stage, source: path(source), destination: path(destination), exact: true }
}

/// Git never reports two edges sharing a path in one comparison, so the
/// join's own guard is exercised on constructed edges: everything is in
/// the base except `b*`, and on the current side except `a`.
fn joined(edges: &[RenameEdge]) -> Vec<(String, String)> {
    let in_base = |p: &GitPath| Ok(!p.escaped().starts_with('b'));
    let in_current = |p: &GitPath| Ok(p.escaped() != "a");
    super::super::changed_paths::join_moves(edges, in_base, in_current)
        .unwrap()
        .iter()
        .map(|joined| (joined.base.escaped(), joined.current.escaped()))
        .collect()
}

#[test]
fn conflicting_edges_stay_unpaired() {
    assert_eq!(joined(&[edge(RenameStage::Staged, "a", "b1")]), [("a".to_owned(), "b1".to_owned())]);
    // One source, two destinations in one comparison.
    assert!(joined(&[edge(RenameStage::Staged, "a", "b1"), edge(RenameStage::Staged, "a", "b2")]).is_empty());
    // A chain that forks at a later comparison.
    let forked = [
        edge(RenameStage::Committed, "a", "b1"),
        edge(RenameStage::Staged, "b1", "b2"),
        edge(RenameStage::Unstaged, "b1", "b3"),
    ];
    assert!(joined(&forked).is_empty());
}
