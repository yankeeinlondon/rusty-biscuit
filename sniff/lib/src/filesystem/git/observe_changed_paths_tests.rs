//! L1 unit tests for [`GitRepo::observe_changed_paths`]: base resolution for
//! every [`ChangedBase`] form, merge-base outcomes, the pinned observation's
//! work, and the status walk's filter policy.
//!
//! Fixture commits that `HEAD` does not check out are written straight into
//! the object database ([`commit_beside`]), so the working tree and index
//! always match the checked-out branch.

use std::path::Path;

use super::{MAIN_BRANCH, commit_files, commit_on_branch, discover, init_repo, repo_with_commit, signature, stage};
use crate::SniffError;
use crate::filesystem::git::{ChangedBase, ChangedPaths, GitPath};

/// Commit `files` on top of `parents` (none for a root commit) into
/// `reference` without touching the index or working tree.
fn commit_beside(repo_path: &Path, reference: &str, parents: &[git2::Oid], files: &[(&str, &str)]) -> git2::Oid {
    let repo = git2::Repository::open(repo_path).unwrap();
    let parents: Vec<git2::Commit<'_>> = parents.iter().map(|id| repo.find_commit(*id).unwrap()).collect();
    let mut index = git2::Index::new().unwrap();
    if let Some(first) = parents.first() {
        index.read_tree(&first.tree().unwrap()).unwrap();
    }
    for (path, content) in files {
        let id = repo.blob(content.as_bytes()).unwrap();
        index
            .add(&git2::IndexEntry {
                ctime: git2::IndexTime::new(0, 0),
                mtime: git2::IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: 0o100644,
                uid: 0,
                gid: 0,
                file_size: content.len() as u32,
                id,
                flags: 0,
                flags_extended: 0,
                path: path.as_bytes().to_vec(),
            })
            .unwrap();
    }
    let tree = repo.find_tree(index.write_tree_to(&repo).unwrap()).unwrap();
    let parent_refs: Vec<&git2::Commit<'_>> = parents.iter().collect();
    repo.commit(Some(reference), &signature(), &signature(), "beside", &tree, &parent_refs)
        .unwrap()
}

fn set_config(repo_path: &Path, entries: &[(&str, &str)]) {
    let mut config = git2::Repository::open(repo_path).unwrap().config().unwrap();
    for (key, value) in entries {
        config.set_str(key, value).unwrap();
    }
}

fn head_of(repo_path: &Path) -> git2::Oid {
    git2::Repository::open(repo_path).unwrap().head().unwrap().target().unwrap()
}

fn observe(dir: &Path, base: ChangedBase) -> crate::Result<ChangedPaths> {
    discover(dir).observe_changed_paths(base)
}

fn spelled(observed: &ChangedPaths) -> Vec<String> {
    observed.paths.iter().map(GitPath::escaped).collect()
}

/// `main` at commit A (`shared.txt`), then `feature` checked out with commit
/// F (`feature.txt`) on A, and `trunk` advanced beside it to T
/// (`trunk_only.txt`) on A. Returns `(dir, a, f, t)`.
fn forked() -> (tempfile::TempDir, git2::Oid, git2::Oid, git2::Oid) {
    let (dir, _repo) = repo_with_commit(&[("shared.txt", "shared\n")]);
    let a = head_of(dir.path());
    let f = commit_on_branch(dir.path(), "feature", "feature", &[("feature.txt", "feature\n")]);
    let t = commit_beside(dir.path(), "refs/heads/trunk", &[a], &[("trunk_only.txt", "trunk\n")]);
    (dir, a, f, t)
}

#[test]
fn only_the_three_lowercase_keywords_are_keywords() {
    assert_eq!(ChangedBase::from_token("head"), ChangedBase::Head);
    assert_eq!(ChangedBase::from_token("upstream"), ChangedBase::Upstream);
    assert_eq!(ChangedBase::from_token("default"), ChangedBase::DefaultBranch);
    for token in ["HEAD", "Head", "UPSTREAM", "Default", "refs/heads/head", "main", "head~1"] {
        assert_eq!(ChangedBase::from_token(token), ChangedBase::Reference(token.to_owned()));
    }
    assert_eq!(ChangedBase::Omitted.label(), "head");
    assert_eq!(ChangedBase::Head.label(), "head");
    assert_eq!(ChangedBase::Upstream.label(), "upstream");
    assert_eq!(ChangedBase::DefaultBranch.label(), "default");
    assert_eq!(ChangedBase::Reference("HEAD".into()).label(), "HEAD");
}

#[test]
fn head_forms_pin_head_and_report_it() {
    let (dir, _repo) = repo_with_commit(&[("tracked.txt", "one\n")]);
    let head = head_of(dir.path());
    std::fs::write(dir.path().join("tracked.txt"), "edited\n").unwrap();
    std::fs::write(dir.path().join("untracked.txt"), "new\n").unwrap();
    for base in [ChangedBase::Omitted, ChangedBase::Head] {
        let observed = observe(dir.path(), base.clone()).unwrap();
        assert_eq!(observed.base.requested, base);
        assert_eq!(observed.base.selected_ref.as_deref(), Some("HEAD"));
        assert_eq!(observed.base.commit_id, Some(head.to_string()));
        assert!(!observed.base.merge_base);
        assert_eq!(spelled(&observed), ["tracked.txt", "untracked.txt"]);
        // The file-only projection is the same path set.
        let native = discover(dir.path()).changed_paths(base).unwrap();
        let expected: Vec<_> = observed.paths.iter().map(|p| p.to_native_path().unwrap()).collect();
        assert_eq!(native, expected);
    }
}

#[test]
fn head_forms_on_an_unborn_head_are_the_empty_tree() {
    let dir = tempfile::TempDir::new().unwrap();
    init_repo(dir.path());
    std::fs::write(dir.path().join("first.rs"), "fn first() {}\n").unwrap();
    for base in [ChangedBase::Omitted, ChangedBase::Head] {
        let observed = observe(dir.path(), base).unwrap();
        assert_eq!(observed.base.commit_id, None);
        assert_eq!(observed.base.selected_ref.as_deref(), Some("HEAD"));
        assert_eq!(spelled(&observed), ["first.rs"]);
    }
    // Uppercase HEAD stays a Git ref, which an unborn branch cannot resolve.
    assert!(matches!(
        observe(dir.path(), ChangedBase::from_token("HEAD")),
        Err(SniffError::UnresolvedReference { .. })
    ));
}

#[test]
fn explicit_refs_report_the_ref_they_resolve_through() {
    let (dir, a, f, t) = forked();
    let repo = git2::Repository::open(dir.path()).unwrap();
    repo.tag_lightweight("v1", &repo.find_object(a, None).unwrap(), false).unwrap();
    repo.tag("v1-annotated", &repo.find_object(a, None).unwrap(), &signature(), "release", false)
        .unwrap();
    // A branch literally named `head` is reachable by its full name.
    repo.reference("refs/heads/head", a, false, "keyword-named branch").unwrap();
    let a_hex = a.to_string();

    let cases: [(&str, Option<&str>, git2::Oid); 9] = [
        ("HEAD", Some("HEAD"), f),
        ("trunk", Some("refs/heads/trunk"), t),
        ("refs/heads/trunk", Some("refs/heads/trunk"), t),
        ("v1", Some("refs/tags/v1"), a),
        ("v1-annotated", Some("refs/tags/v1-annotated"), a),
        ("refs/heads/head", Some("refs/heads/head"), a),
        (&a_hex, None, a),
        (&a_hex[..10], None, a),
        ("feature~1", None, a),
    ];
    for (token, selected, commit) in cases {
        let observed = observe(dir.path(), ChangedBase::from_token(token)).unwrap();
        assert_eq!(observed.base.requested, ChangedBase::Reference(token.to_owned()), "{token}");
        assert_eq!(observed.base.selected_ref.as_deref(), selected, "{token}");
        assert_eq!(observed.base.commit_id, Some(commit.to_string()), "{token}");
        assert!(!observed.base.merge_base, "{token}: explicit refs compare tips directly");
    }
    // Explicit tips are compared directly: trunk's own commit is a change.
    let observed = observe(dir.path(), ChangedBase::from_token("trunk")).unwrap();
    assert_eq!(spelled(&observed), ["feature.txt", "trunk_only.txt"]);
    // The keyword is not the branch named `head`.
    assert_eq!(observe(dir.path(), ChangedBase::from_token("head")).unwrap().base.commit_id, Some(f.to_string()));
}

#[test]
fn local_upstream_uses_the_merge_base_not_the_tip() {
    let (dir, a, _f, _t) = forked();
    set_config(dir.path(), &[("branch.feature.remote", "."), ("branch.feature.merge", "refs/heads/trunk")]);
    std::fs::write(dir.path().join("untracked.txt"), "new\n").unwrap();

    let observed = observe(dir.path(), ChangedBase::Upstream).unwrap();
    assert_eq!(observed.base.requested, ChangedBase::Upstream);
    assert_eq!(observed.base.selected_ref.as_deref(), Some("refs/heads/trunk"));
    assert_eq!(observed.base.commit_id, Some(a.to_string()));
    assert!(observed.base.merge_base);
    assert_eq!(
        spelled(&observed),
        ["feature.txt", "untracked.txt"],
        "trunk's commit after the fork is not this branch's change"
    );
    // The file-only projection resolves the same base.
    let native = discover(dir.path()).changed_paths(ChangedBase::Upstream).unwrap();
    assert_eq!(native.len(), 2);
}

#[test]
fn remote_upstream_maps_merge_through_the_fetch_refspec() {
    let (dir, a, _f, t) = forked();
    set_config(
        dir.path(),
        &[
            ("remote.origin.url", "https://example.invalid/repo.git"),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/mirror/*"),
            ("branch.feature.remote", "origin"),
            ("branch.feature.merge", "refs/heads/trunk"),
        ],
    );
    let repo = git2::Repository::open(dir.path()).unwrap();
    repo.reference("refs/remotes/mirror/trunk", t, false, "tracking").unwrap();
    // A same-named ref under the conventional prefix must not be chosen.
    repo.reference("refs/remotes/origin/trunk", head_of(dir.path()), false, "decoy").unwrap();

    let observed = observe(dir.path(), ChangedBase::Upstream).unwrap();
    assert_eq!(observed.base.selected_ref.as_deref(), Some("refs/remotes/mirror/trunk"));
    assert_eq!(observed.base.commit_id, Some(a.to_string()));
    assert!(observed.base.merge_base);
    assert_eq!(spelled(&observed), ["feature.txt"]);
}

#[test]
fn upstream_failures_are_typed_and_distinct() {
    let (dir, _a, f, _t) = forked();
    assert!(
        matches!(observe(dir.path(), ChangedBase::Upstream), Err(SniffError::NoUpstream { branch, .. }) if branch == "feature"),
        "no branch.feature.* configuration"
    );
    set_config(
        dir.path(),
        &[
            ("remote.origin.url", "https://example.invalid/repo.git"),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("branch.feature.remote", "origin"),
            ("branch.feature.merge", "refs/heads/never-fetched"),
        ],
    );
    let error = observe(dir.path(), ChangedBase::Upstream).unwrap_err();
    assert!(
        matches!(&error, SniffError::MissingBaseRef { base: "upstream", reference, .. } if reference == "refs/remotes/origin/never-fetched"),
        "{error:?}"
    );
    assert!(error.to_string().contains("refs/remotes/origin/never-fetched"), "{error}");

    git2::Repository::open(dir.path()).unwrap().set_head_detached(f).unwrap();
    assert!(matches!(
        observe(dir.path(), ChangedBase::Upstream),
        Err(SniffError::BaseNeedsBranch { base: "upstream", state: "detached", .. })
    ));
}

/// One edit per case to a valid local-upstream configuration: an absent
/// merge key and a remote with no fetch refspec configure no upstream, while
/// an empty merge value is malformed configuration, never "no upstream".
#[test]
fn upstream_configuration_shapes_have_distinct_outcomes() {
    let (dir, a, _f, _t) = forked();
    let control = [("branch.feature.remote", "."), ("branch.feature.merge", "refs/heads/trunk")];
    set_config(dir.path(), &control);
    assert_eq!(observe(dir.path(), ChangedBase::Upstream).unwrap().base.commit_id, Some(a.to_string()));

    let mut config = git2::Repository::open(dir.path()).unwrap().config().unwrap();
    config.remove("branch.feature.merge").unwrap();
    assert!(matches!(observe(dir.path(), ChangedBase::Upstream), Err(SniffError::NoUpstream { .. })));

    set_config(dir.path(), &[("branch.feature.merge", "")]);
    assert!(
        matches!(observe(dir.path(), ChangedBase::Upstream), Err(SniffError::Git { operation: "upstream", .. })),
        "an empty merge value is a located configuration error"
    );

    set_config(
        dir.path(),
        &[
            ("remote.bare-url.url", "https://example.invalid/repo.git"),
            ("branch.feature.remote", "bare-url"),
            ("branch.feature.merge", "refs/heads/trunk"),
        ],
    );
    assert!(
        matches!(observe(dir.path(), ChangedBase::Upstream), Err(SniffError::NoUpstream { .. })),
        "a remote without fetch refspecs maps to no tracking ref"
    );
}

#[test]
fn merge_base_forms_need_a_head_commit() {
    let dir = tempfile::TempDir::new().unwrap();
    init_repo(dir.path());
    set_config(dir.path(), &[("branch.main.remote", "."), ("branch.main.merge", "refs/heads/main")]);
    for (base, keyword) in [(ChangedBase::Upstream, "upstream"), (ChangedBase::DefaultBranch, "default")] {
        let error = observe(dir.path(), base).unwrap_err();
        assert!(
            matches!(&error, SniffError::BaseNeedsBranch { base, state: "unborn", needs: "a HEAD commit", .. } if *base == keyword),
            "{error:?}"
        );
    }
}

#[test]
fn default_uses_origin_head_target_and_its_merge_base() {
    let (dir, a, f, t) = forked();
    let repo = git2::Repository::open(dir.path()).unwrap();
    let missing = observe(dir.path(), ChangedBase::DefaultBranch).unwrap_err();
    assert!(
        matches!(&missing, SniffError::MissingBaseRef { base: "default", reference, .. } if reference == "refs/remotes/origin/HEAD"),
        "{missing:?}"
    );

    repo.reference_symbolic("refs/remotes/origin/HEAD", "refs/remotes/origin/gone", false, "dangling")
        .unwrap();
    let dangling = observe(dir.path(), ChangedBase::DefaultBranch).unwrap_err();
    assert!(
        matches!(&dangling, SniffError::MissingBaseRef { reference, .. } if reference == "refs/remotes/origin/gone"),
        "{dangling:?}"
    );

    // A direct origin/HEAD resolves to a commit but names no default branch.
    repo.reference("refs/remotes/origin/HEAD", t, true, "direct").unwrap();
    let direct = observe(dir.path(), ChangedBase::DefaultBranch).unwrap_err();
    assert!(
        matches!(&direct, SniffError::BaseRefNotSymbolic { base: "default", reference, .. } if reference == "refs/remotes/origin/HEAD"),
        "{direct:?}"
    );
    assert!(direct.to_string().contains("is not a symbolic ref"), "{direct}");

    repo.reference("refs/remotes/origin/trunk", t, false, "tracking").unwrap();
    repo.reference_symbolic("refs/remotes/origin/HEAD", "refs/remotes/origin/trunk", true, "default")
        .unwrap();
    let observed = observe(dir.path(), ChangedBase::DefaultBranch).unwrap();
    assert_eq!(observed.base.requested, ChangedBase::DefaultBranch);
    assert_eq!(observed.base.selected_ref.as_deref(), Some("refs/remotes/origin/trunk"));
    assert_eq!(observed.base.commit_id, Some(a.to_string()));
    assert!(observed.base.merge_base);
    assert_eq!(spelled(&observed), ["feature.txt"]);

    // Unlike upstream, default needs only a commit, not a branch.
    repo.set_head_detached(f).unwrap();
    assert_eq!(observe(dir.path(), ChangedBase::DefaultBranch).unwrap().base.commit_id, Some(a.to_string()));
}

#[test]
fn unrelated_histories_have_no_merge_base() {
    let (dir, _repo) = repo_with_commit(&[("main.txt", "main\n")]);
    commit_beside(dir.path(), "refs/heads/orphan", &[], &[("orphan.txt", "orphan\n")]);
    set_config(dir.path(), &[("branch.main.remote", "."), ("branch.main.merge", "refs/heads/orphan")]);
    let error = observe(dir.path(), ChangedBase::Upstream).unwrap_err();
    assert!(
        matches!(&error, SniffError::NoMergeBase { base: "upstream", tip, .. } if tip == "refs/heads/orphan"),
        "{error:?}"
    );
}

#[test]
fn criss_cross_history_reports_every_best_merge_base() {
    let (dir, _repo) = repo_with_commit(&[("root.txt", "root\n")]);
    let root = head_of(dir.path());
    let b = commit_beside(dir.path(), "refs/heads/left", &[root], &[("left.txt", "l\n")]);
    let c = commit_beside(dir.path(), "refs/heads/right", &[root], &[("right.txt", "r\n")]);
    let ours = commit_beside(dir.path(), "refs/heads/ours", &[b, c], &[("ours.txt", "o\n")]);
    commit_beside(dir.path(), "refs/heads/theirs", &[c, b], &[("theirs.txt", "t\n")]);
    let repo = git2::Repository::open(dir.path()).unwrap();
    repo.set_head("refs/heads/ours").unwrap();
    repo.checkout_head(Some(git2::build::CheckoutBuilder::new().force())).unwrap();
    assert_eq!(head_of(dir.path()), ours);
    set_config(dir.path(), &[("branch.ours.remote", "."), ("branch.ours.merge", "refs/heads/theirs")]);

    let error = observe(dir.path(), ChangedBase::Upstream).unwrap_err();
    let mut expected = vec![b.to_string(), c.to_string()];
    expected.sort();
    assert!(
        matches!(&error, SniffError::MultipleMergeBases { bases, .. } if *bases == expected),
        "{error:?}"
    );
    // An explicit base is the documented way forward.
    assert_eq!(observe(dir.path(), ChangedBase::Reference(b.to_string())).unwrap().base.commit_id, Some(b.to_string()));
}

/// Write `.git/shallow` with `boundary` and delete each commit in `cut`'s
/// loose object, as a shallow fetch leaves the history.
#[allow(clippy::permissions_set_readonly_false)]
fn make_shallow(repo_path: &Path, boundary: &[git2::Oid], cut: &[git2::Oid]) {
    let shallow: String = boundary.iter().map(|id| format!("{id}\n")).collect();
    std::fs::write(repo_path.join(".git/shallow"), shallow).unwrap();
    for id in cut {
        let hex = id.to_string();
        let object = repo_path.join(".git/objects").join(&hex[..2]).join(&hex[2..]);
        let mut permissions = std::fs::metadata(&object).unwrap().permissions();
        permissions.set_readonly(false);
        std::fs::set_permissions(&object, permissions).unwrap();
        std::fs::remove_file(object).unwrap();
    }
}

#[test]
fn shallow_history_without_a_reachable_base_is_incomplete() {
    let (dir, a, f, t) = forked();
    set_config(dir.path(), &[("branch.feature.remote", "."), ("branch.feature.merge", "refs/heads/trunk")]);
    make_shallow(dir.path(), &[f, t], &[a]);
    let error = observe(dir.path(), ChangedBase::Upstream).unwrap_err();
    assert!(
        matches!(&error, SniffError::IncompleteHistory { base: "upstream", tip, .. } if tip == "refs/heads/trunk"),
        "{error:?}"
    );
}

#[test]
fn shallow_history_with_a_reachable_unique_base_resolves() {
    let (dir, a, _f, _t) = forked();
    set_config(dir.path(), &[("branch.feature.remote", "."), ("branch.feature.merge", "refs/heads/trunk")]);
    make_shallow(dir.path(), &[a], &[]);
    let observed = observe(dir.path(), ChangedBase::Upstream).unwrap();
    assert_eq!(observed.base.commit_id, Some(a.to_string()));
}

#[test]
fn every_base_form_is_one_status_walk_and_no_blob_reads() {
    let (dir, a, _f, t) = forked();
    set_config(dir.path(), &[("branch.feature.remote", "."), ("branch.feature.merge", "refs/heads/trunk")]);
    let repo = git2::Repository::open(dir.path()).unwrap();
    repo.reference("refs/remotes/origin/trunk", t, false, "tracking").unwrap();
    repo.reference_symbolic("refs/remotes/origin/HEAD", "refs/remotes/origin/trunk", false, "default")
        .unwrap();
    std::fs::write(dir.path().join("feature.txt"), "edited\n").unwrap();
    stage(dir.path(), "feature.txt");
    std::fs::write(dir.path().join("feature.txt"), "edited again\n").unwrap();
    std::fs::write(dir.path().join("untracked.txt"), "new\n").unwrap();

    for base in [
        ChangedBase::Omitted,
        ChangedBase::Head,
        ChangedBase::Upstream,
        ChangedBase::DefaultBranch,
        ChangedBase::Reference(a.to_string()),
        ChangedBase::Reference("trunk".into()),
    ] {
        let collector = crate::performance::PerformanceCollector::new_shared();
        let before = super::super::status::status_walk_count(dir.path());
        let observed = crate::performance::with_current_collector(Some(collector.clone()), || {
            observe(dir.path(), base.clone())
        })
        .unwrap();
        assert!(!observed.paths.is_empty(), "{base:?}");
        assert_eq!(super::super::status::status_walk_count(dir.path()) - before, 1, "{base:?}");
        let counters = collector.snapshot(std::time::Duration::ZERO).counters;
        let count = |name: &str| counters.get(name).copied().unwrap_or(0);
        assert_eq!(count(crate::performance::counters::GIT_STATUS_WALKS), 1, "{base:?}: {counters:?}");
        assert_eq!(count(crate::performance::counters::GIT_BLOB_LOADS), 0, "{base:?}: {counters:?}");
        assert_eq!(count(crate::performance::counters::GIT_FILE_DIFFS), 0, "{base:?}: {counters:?}");
    }
}

#[test]
fn observed_paths_read_back_from_the_pinned_base_tree() {
    let (dir, a, _f, _t) = forked();
    set_config(dir.path(), &[("branch.feature.remote", "."), ("branch.feature.merge", "refs/heads/trunk")]);
    std::fs::write(dir.path().join("shared.txt"), "edited shared\n").unwrap();
    let git_repo = discover(dir.path());
    let observed = git_repo.observe_changed_paths(ChangedBase::Upstream).unwrap();
    let base = git_repo.committed_tree_at(observed.base.commit_id.as_deref().unwrap()).unwrap();
    assert_eq!(base.commit_id(), Some(a.to_string()));
    let read: Vec<(String, bool)> = observed
        .paths
        .iter()
        .map(|path| {
            let present = matches!(base.read_git_path(path).unwrap(), super::super::CommittedEntry::Blob { .. });
            (path.escaped(), present)
        })
        .collect();
    assert_eq!(read, [("feature.txt".to_owned(), false), ("shared.txt".to_owned(), true)]);
}

#[test]
fn conflicts_anywhere_fail_every_base_form() {
    let (dir, repo) = repo_with_commit(&[("clean.txt", "c\n")]);
    set_config(dir.path(), &[("branch.main.remote", "."), ("branch.main.merge", "refs/heads/main")]);
    super::conflict_at(&repo, "deep/nested/conflicted.txt", "ours\n");
    for base in [ChangedBase::Omitted, ChangedBase::Head, ChangedBase::Upstream] {
        assert!(
            matches!(observe(dir.path(), base.clone()), Err(SniffError::MergeConflicts { paths, .. }) if paths.len() == 1),
            "{base:?}"
        );
    }
}

#[test]
fn a_linked_worktree_observes_its_own_head_branch_and_index() {
    let (dir, _repo) = repo_with_commit(&[("leaf.rs", "fn original() {}\n")]);
    let main_tip = commit_files(dir.path(), "main advances", MAIN_BRANCH, &[("main_only.rs", "fn main_only() {}\n")]);
    let linked_parent = tempfile::TempDir::new().unwrap();
    let linked = linked_parent.path().join("linked");
    let repo = git2::Repository::open(dir.path()).unwrap();
    repo.worktree("linked", &linked, None).unwrap();
    let linked_tip = commit_files(&linked, "linked work", "refs/heads/linked", &[("linked_only.rs", "fn linked() {}\n")]);
    std::fs::write(linked.join("leaf.rs"), "fn edited() {}\n").unwrap();
    set_config(dir.path(), &[("branch.linked.remote", "."), ("branch.linked.merge", "refs/heads/main")]);

    let head = observe(&linked, ChangedBase::Head).unwrap();
    assert_eq!(head.base.commit_id, Some(linked_tip.to_string()));
    assert_eq!(spelled(&head), ["leaf.rs"]);
    let upstream = observe(&linked, ChangedBase::Upstream).unwrap();
    assert_eq!(upstream.base.selected_ref.as_deref(), Some("refs/heads/main"));
    assert_eq!(upstream.base.commit_id, Some(main_tip.to_string()));
    assert_eq!(spelled(&upstream), ["leaf.rs", "linked_only.rs"]);
    // The main checkout's own index and HEAD are untouched by the linked edit.
    assert!(observe(dir.path(), ChangedBase::Head).unwrap().paths.is_empty());
}

#[cfg(unix)]
#[test]
fn non_utf8_paths_stay_byte_exact_in_the_observation() {
    let (dir, _repo) = repo_with_commit(&[("plain.txt", "p\n")]);
    super::stage_bytes(dir.path(), b"caf\xe9.rs");
    let observed = observe(dir.path(), ChangedBase::Head).unwrap();
    let bytes: Vec<&[u8]> = observed.paths.iter().map(GitPath::as_bytes).collect();
    assert!(bytes.contains(&&b"caf\xe9.rs"[..]), "{observed:?}");
}

/// The symbol observation's status walk runs no configured clean filter,
/// while the file-only projection keeps the existing pipeline (the control
/// that proves the sentinel would appear).
#[cfg(unix)]
#[test]
fn the_observation_status_walk_runs_no_filter_driver() {
    let (dir, _repo) = repo_with_commit(&[(".gitattributes", "*.dat filter=probe\n")]);
    let sentinel_dir = tempfile::TempDir::new().unwrap();
    let sentinel = sentinel_dir.path().join("driver-ran");
    commit_files(dir.path(), "data", MAIN_BRANCH, &[("data.dat", "one\n")]);
    set_config(
        dir.path(),
        &[("filter.probe.clean", &format!("touch '{}'; cat", sentinel.display()))],
    );
    // Same length, new content: the walk must compare content, not size.
    std::fs::write(dir.path().join("data.dat"), "two\n").unwrap();

    let observed = observe(dir.path(), ChangedBase::Head).unwrap();
    assert_eq!(spelled(&observed), ["data.dat"]);
    assert!(!sentinel.exists(), "the observation ran the clean driver");
    let on_disk = std::fs::read_to_string(dir.path().join(".git/config")).unwrap();
    assert!(on_disk.contains("[filter \"probe\"]"), "the configuration on disk is untouched");

    let legacy = discover(dir.path()).changed_paths(ChangedBase::Head).unwrap();
    assert_eq!(legacy, [Path::new("data.dat")]);
    assert!(sentinel.exists(), "control: the file-only status pipeline runs the driver");
}
