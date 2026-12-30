//! Git, run plainly in the source repository, is the oracle throughout.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs;

use super::super::test_support::{Change, Repo, capture_at};
use super::super::{ComparisonContext, MergePolicy};
use super::*;

const POLICIES: [MergePolicy; 2] = [MergePolicy::CommittedOnly, MergePolicy::LiveDrivers];

thread_local! {
    static STARTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(args: &[&str]) {
    STARTED.with_borrow_mut(|started| started.push(args[0].to_string()));
}

/// Two branches from `base`: `ours` with a merge in it, and `theirs`.
fn forked() -> (Repo, BTreeMap<String, ObjectId>) {
    let repo = Repo::new();
    let ids = repo.import(&[
        ("root", &[], &[Change::Write("file", "0\n")]),
        ("base", &["root"], &[Change::Write("file", "1\n")]),
        ("side", &["base"], &[Change::Write("side", "s\n")]),
        ("ours1", &["base"], &[Change::Write("ours", "1\n")]),
        ("ours", &["ours1", "side"], &[]),
        ("theirs1", &["base"], &[Change::Write("theirs", "1\n")]),
        ("theirs2", &["theirs1"], &[Change::Write("theirs", "2\n")]),
        ("theirs", &["theirs2"], &[Change::Write("theirs", "3\n")]),
        ("alone", &[], &[]),
    ]);
    (repo, ids)
}

/// Every answer about `ours` and `theirs`, in both policies, equals Git's.
/// `altered` says whether Git had to be asked.
fn assert_matches_git(repo: &Repo, ours: ObjectId, theirs: ObjectId, altered: bool) {
    assert_context_matches_git(repo, |policy| repo.capture(policy), ours, theirs, altered);
}

fn assert_context_matches_git(
    repo: &Repo,
    capture: impl Fn(MergePolicy) -> Result<ComparisonContext>,
    ours: ObjectId,
    theirs: ObjectId,
    altered: bool,
) {
    let range = format!("{ours}...{theirs}");
    let counts = repo.git(&["rev-list", "--left-right", "--count", &range]);
    let bases = repo.try_git(&["merge-base", "--all", &ours.to_string(), &theirs.to_string()]);
    let bases: Vec<_> =
        bases.stdout.split(|byte| *byte == b'\n').filter_map(|id| ObjectId::from_hex(id).ok()).collect();
    let line = repo.git(&["rev-list", "--first-parent", "--parents", &format!("{ours}..{theirs}")]);
    let rows: Vec<_> = line.lines().map(|line| line.split(' ').count() - 1).collect();
    let before = repo.git(&["for-each-ref"]);

    for policy in POLICIES {
        let context = capture(policy).unwrap().with_spawn_observer(record);
        let history = context.history(ours, theirs).unwrap();
        let (left, right) = history.counts().unwrap();
        assert_eq!(format!("{left}\t{right}"), counts, "{policy:?}");
        match history.ancestry().unwrap() {
            Ancestry::Shared(mut found) => {
                found.sort();
                let mut bases = bases.clone();
                bases.sort();
                assert_eq!(found, bases, "{policy:?}");
            }
            Ancestry::Unproven => assert!(bases.is_empty() && context.snapshot.has_shallow_boundary()),
            Ancestry::Unrelated => assert!(bases.is_empty() && !context.snapshot.has_shallow_boundary()),
        }
        let expected: &[&str] = if altered { &["rev-list", "merge-base"] } else { &[] };
        assert_eq!(STARTED.take(), expected, "{policy:?}");

        assert_eq!(context.first_parent_rows(&ours.to_string(), &theirs.to_string()).unwrap(), rows, "{policy:?}");
        assert_eq!(STARTED.take(), ["rev-list"], "{policy:?}");
    }
    assert_eq!(repo.git(&["for-each-ref"]), before);
}

#[test]
fn ordinary_history_is_counted_without_git() {
    let (repo, ids) = forked();
    assert_matches_git(&repo, ids["ours"], ids["theirs"], false);
    assert_matches_git(&repo, ids["theirs"], ids["ours"], false);
    assert_matches_git(&repo, ids["base"], ids["ours"], false);
    assert_matches_git(&repo, ids["ours"], ids["ours"], false);
    assert_matches_git(&repo, ids["ours"], ids["alone"], false);

    let context = repo.capture(MergePolicy::CommittedOnly).unwrap();
    assert_eq!(context.history(ids["ours"], ids["theirs"]).unwrap().counts().unwrap(), (3, 3));
    assert_eq!(context.history(ids["ours"], ids["alone"]).unwrap().ancestry().unwrap(), Ancestry::Unrelated);
}

#[test]
fn every_best_common_ancestor_is_returned() {
    let repo = Repo::new();
    let ids = repo.import(&[
        ("root", &[], &[]),
        ("a", &["root"], &[]),
        ("b", &["root"], &[]),
        ("ours", &["a", "b"], &[]),
        ("theirs", &["b", "a"], &[]),
    ]);
    assert_matches_git(&repo, ids["ours"], ids["theirs"], false);
    // The same through Git, whose replacement here changes nothing.
    repo.import(&[("x", &[], &[]), ("y", &[], &[])]);
    repo.git(&["replace", "x", "y"]);
    assert_matches_git(&repo, ids["ours"], ids["theirs"], true);
    let context = repo.capture(MergePolicy::CommittedOnly).unwrap();
    let ancestry = context.history(ids["ours"], ids["theirs"]).unwrap().ancestry().unwrap();
    assert!(matches!(ancestry, Ancestry::Shared(bases) if bases.len() == 2));
}

/// The replacement leaves two commits out, so the counts change.
#[test]
fn packed_and_chained_commit_replacements_are_followed() {
    let (repo, ids) = forked();
    let replacements = repo.import(&[
        ("r-base", &[], &[Change::Write("file", "1\n")]),
        ("r1", &["r-base"], &[Change::Write("theirs", "3\n")]),
        ("r2", &["r1"], &[Change::Write("theirs", "3\n")]),
    ]);
    let plain = repo.git(&["rev-list", "--count", "theirs"]);
    repo.git(&["replace", &ids["theirs"].to_string(), &replacements["r1"].to_string()]);
    repo.git(&["pack-refs", "--all", "--prune"]);
    assert_matches_git(&repo, ids["ours"], ids["theirs"], true);

    repo.git(&["replace", &replacements["r1"].to_string(), &replacements["r2"].to_string()]);
    assert_matches_git(&repo, ids["ours"], ids["theirs"], true);
    assert_ne!(repo.git(&["rev-list", "--count", "theirs"]), plain);

    repo.configure("[core]\nuseReplaceRefs = false\n");
    assert_eq!(repo.git(&["rev-list", "--count", "theirs"]), plain);
    assert_matches_git(&repo, ids["ours"], ids["theirs"], false);
}

#[test]
fn replaced_trees_and_blobs_leave_the_history_alone() {
    let (repo, ids) = forked();
    repo.git(&["replace", "ours^{tree}", "theirs^{tree}"]);
    repo.git(&["replace", "base:file", "root:file"]);
    assert_matches_git(&repo, ids["ours"], ids["theirs"], true);
}

#[test]
fn a_linked_worktree_sees_the_shared_replacements() {
    let (repo, ids) = forked();
    let linked = repo.root.with_file_name("linked");
    repo.git(&["worktree", "add", "--quiet", &linked.to_string_lossy(), "ours"]);
    let capture = |policy| capture_at(&linked, policy);
    assert_context_matches_git(&repo, capture, ids["ours"], ids["theirs"], false);
    repo.git(&["replace", &ids["theirs"].to_string(), &ids["alone"].to_string()]);
    assert_context_matches_git(&repo, capture, ids["ours"], ids["theirs"], true);
}

#[test]
fn grafts_give_commits_other_parents() {
    let (repo, ids) = forked();
    // `theirs2` becomes a root, and `ours1` a merge.
    repo.write_git_file(
        "info/grafts",
        format!("# local\n{}\n{} {} {}\n", ids["theirs2"], ids["ours1"], ids["base"], ids["theirs1"]),
    );
    assert_matches_git(&repo, ids["ours"], ids["theirs"], true);
    assert_matches_git(&repo, ids["theirs1"], ids["ours"], true);
    let context = repo.capture(MergePolicy::CommittedOnly).unwrap();
    assert_eq!(context.history(ids["ours"], ids["theirs"]).unwrap().counts().unwrap(), (6, 2));
}

/// The boundary's parent is still reachable from the other side, which is
/// where in-process counting goes wrong.
#[test]
fn a_shallow_boundary_hides_what_is_behind_it() {
    let (repo, ids) = forked();
    repo.write_git_file("shallow", format!("{}\n", ids["theirs2"]));
    assert_matches_git(&repo, ids["ours"], ids["theirs"], true);
    assert_matches_git(&repo, ids["theirs1"], ids["theirs"], true);

    for policy in POLICIES {
        let context = repo.capture(policy).unwrap();
        let history = context.history(ids["theirs1"], ids["theirs"]).unwrap();
        assert_eq!(history.counts().unwrap(), (3, 2));
        // They do share history, so nothing here may claim otherwise.
        assert_eq!(history.ancestry().unwrap(), Ancestry::Unproven);
        assert!(matches!(
            context.history(ids["ours"], ids["theirs1"]).unwrap().ancestry().unwrap(),
            Ancestry::Shared(bases) if bases == [ids["base"]]
        ));
    }
}

/// The captured values answer, not what the files say by then.
#[test]
fn a_context_keeps_the_history_it_captured() {
    let (repo, ids) = forked();
    repo.write_git_file("shallow", format!("{}\n", ids["theirs2"]));
    repo.write_git_file("info/grafts", format!("{}\n", ids["ours1"]));
    repo.git(&["replace", &ids["side"].to_string(), &ids["alone"].to_string()]);
    let expected = repo.git(&["rev-list", "--left-right", "--count", "ours...theirs"]);
    let contexts = POLICIES.map(|policy| repo.capture(policy).unwrap());
    fs::remove_file(repo.git_dir().join("shallow")).unwrap();
    fs::remove_file(repo.git_dir().join("info/grafts")).unwrap();
    repo.git(&["replace", "--delete", &ids["side"].to_string()]);
    assert_ne!(repo.git(&["rev-list", "--left-right", "--count", "ours...theirs"]), expected);

    for context in contexts {
        let (left, right) = context.history(ids["ours"], ids["theirs"]).unwrap().counts().unwrap();
        assert_eq!(format!("{left}\t{right}"), expected);
    }
}

/// A walk that breaks off is an error in ordinary and altered history alike;
/// neither engine stands in for the other.
#[test]
fn a_missing_commit_is_an_error_and_not_an_answer() {
    let (repo, ids) = forked();
    let missing = ids["theirs1"].to_string();
    fs::remove_file(repo.git_dir().join("objects").join(&missing[..2]).join(&missing[2..])).unwrap();
    for altered in [false, true] {
        if altered {
            repo.write_git_file("info/grafts", format!("{}\n", ids["alone"]));
        }
        for policy in POLICIES {
            let context = repo.capture(policy).unwrap().with_spawn_observer(record);
            let history = context.history(ids["ours"], ids["theirs"]).unwrap();
            assert!(history.counts().is_err(), "{altered} {policy:?}");
            assert!(history.ancestry().is_err(), "{altered} {policy:?}");
            assert_eq!(STARTED.take().len(), if altered { 2 } else { 0 });
            assert!(context.first_parent_rows(&ids["ours"].to_string(), &ids["theirs"].to_string()).is_err());
            STARTED.take();
        }
    }
}

#[test]
fn first_parent_rows_need_two_commits() {
    let (repo, ids) = forked();
    let context = repo.capture(MergePolicy::LiveDrivers).unwrap().with_spawn_observer(record);
    let base = ids["base"].to_string();
    assert_eq!(context.first_parent_rows(&base, &ids["ours"].to_string()).unwrap(), [2, 1]);
    STARTED.take();
    for bad in ["ours", "--all", "0123456789012345678901234567890123456789"] {
        assert!(context.first_parent_rows(&base, bad).is_err() && context.first_parent_rows(bad, &base).is_err());
    }
    assert!(STARTED.take().is_empty());
}

/// Only live Git can fetch, so only it is asked for its version, once.
#[test]
fn ancestry_is_asked_in_the_captured_history() {
    let (repo, ids) = forked();
    let id = |name: &str| ids[name].to_string();
    let context = repo.capture(MergePolicy::LiveDrivers).unwrap();
    for (ancestor, descendant, expected) in [
        ("ours", "ours", true),
        ("base", "ours1", true),
        ("root", "theirs", true),
        // Reached only through the second parent of a merge.
        ("side", "ours", true),
        ("theirs", "root", false),
        ("ours", "theirs", false),
        ("alone", "ours", false),
    ] {
        let git = repo.try_git(&["merge-base", "--is-ancestor", &id(ancestor), &id(descendant)]);
        assert_eq!(git.status.success(), expected, "{ancestor} {descendant}");
        assert_eq!(context.is_ancestor(&id(ancestor), &id(descendant)).unwrap(), expected, "{ancestor} {descendant}");
    }
    let absent = "0123456789abcdef0123456789abcdef01234567";
    assert!(context.is_ancestor(&id("ours"), absent).is_err());
    assert!(context.is_ancestor("ours", &id("ours")).is_err(), "a name is no commit ID");
}

#[test]
fn live_git_in_a_partial_clone_is_checked_first() {
    let (repo, ids) = forked();
    repo.configure("[remote \"origin\"]\npromisor = true\n");
    let (ours, theirs) = (ids["ours"].to_string(), ids["theirs"].to_string());
    let supported = super::super::version::honors_no_lazy_fetch(&(repo.git(&["version"]) + "\n"));

    let live = repo.capture(MergePolicy::LiveDrivers).unwrap().with_spawn_observer(record);
    for context in [&live, &live.clone()] {
        assert_eq!(context.first_parent_rows(&ours, &theirs).is_ok(), supported);
    }
    let expected: &[&str] = if supported { &["version", "rev-list", "rev-list"] } else { &["version"] };
    assert_eq!(STARTED.take(), expected);

    let isolated = repo.capture(MergePolicy::CommittedOnly).unwrap().with_spawn_observer(record);
    isolated.first_parent_rows(&ours, &theirs).unwrap();
    assert_eq!(STARTED.take(), ["rev-list"]);
}

#[test]
fn only_exactly_two_counts_are_accepted() {
    assert_eq!(parse_counts(b"0\t12\n"), Some((0, 12)));
    for bad in ["", "1\n", "1\t2", "1 2\n", "1\t2\t3\n", "-1\t2\n", "+1\t2\n", "\t2\n", "1\t2\n\n", "1\tx\n"] {
        assert_eq!(parse_counts(bad.as_bytes()), None, "{bad:?}");
    }
    assert_eq!(parse_counts(b"1\t99999999999999999999999\n"), None);
}

#[test]
fn incomplete_ids_and_lines_are_refused() {
    let id = "0123456789012345678901234567890123456789";
    assert!(parse_id("test", id).is_ok());
    for bad in ["", &id[1..], &format!("{id}0"), &format!(" {id}"), &id.replace('0', "g")] {
        assert!(parse_id("test", bad).is_err(), "{bad:?}");
    }
    assert_eq!(lines("test", b"").unwrap().count(), 0);
    assert_eq!(lines("test", b"a\nb\n").unwrap().collect::<Vec<_>>(), ["a", "b"]);
    assert!(lines("test", b"a\nb").is_err() && lines("test", b"\xff\n").is_err());
}
