//! The base forms both changed-file flags accept: the `head`, `upstream` and
//! `default` keywords end to end, and their failures exiting 1 with the way
//! forward in the spelling of the flag given and nothing on stdout.

use crate::{Repo, checkout_branch, commit_files, commit_on_branch, files_and_names};

/// `feature` forked from `main`, then `main` advanced: feature's own work is
/// `feature.rs`, and `mainside.rs` changed only on main after the fork.
fn diverged() -> Repo {
    let repo = Repo::committed(&[
        ("feature.rs", "fn feature_base() {}\n"),
        ("mainside.rs", "fn main_base() {}\n"),
    ]);
    commit_on_branch(repo.dir.path(), "feature", "feature side", &[("feature.rs", "fn feature_side() {}\n")]);
    checkout_branch(repo.dir.path(), "main");
    let main_tip = commit_files(repo.dir.path(), "main side", crate::MAIN_BRANCH, &[("mainside.rs", "fn main_side() {}\n")]);
    checkout_branch(repo.dir.path(), "feature");
    repo.write("mainside.rs", "fn main_base() {}\n");
    let handle = git2::Repository::open(repo.dir.path()).unwrap();
    let mut config = handle.config().unwrap();
    config.set_str("branch.feature.remote", ".").unwrap();
    config.set_str("branch.feature.merge", "refs/heads/main").unwrap();
    handle.reference("refs/remotes/origin/main", main_tip, false, "tracking").unwrap();
    handle
        .reference_symbolic("refs/remotes/origin/HEAD", "refs/remotes/origin/main", false, "default")
        .unwrap();
    repo
}

#[test]
fn merge_base_keywords_select_only_this_branchs_work() {
    let repo = diverged();
    let expected = vec![("feature.rs".to_string(), vec!["feature_side".to_string()])];
    for flag in ["--changed-files", "--changed"] {
        for keyword in ["upstream", "default"] {
            let arg = format!("{flag}={keyword}");
            let report = repo.json(&["--json", "symbols", &arg]);
            assert_eq!(files_and_names(&report), expected, "{arg}: main's later edit is not this branch's change");
        }
    }
    // The same branch tip given explicitly is compared directly.
    let direct = repo.json(&["--json", "symbols", "--changed-files=main"]);
    assert_eq!(files_and_names(&direct).len(), 2, "{direct}");
}

#[test]
fn the_head_keyword_is_the_empty_base_on_an_unborn_branch() {
    let repo = Repo::unborn();
    repo.write("first.rs", "fn first() {}\n");
    for arg in ["--changed-files=head", "--changed=head"] {
        let report = repo.json(&["--json", "symbols", arg]);
        assert_eq!(files_and_names(&report), vec![("first.rs".to_string(), vec!["first".to_string()])], "{arg}");
    }
    // Uppercase HEAD stays a Git ref, which an unborn branch cannot resolve.
    let output = repo.hug(&["--json", "symbols", "--changed-files=HEAD"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("'HEAD' does not resolve"));
    assert!(output.stdout.is_empty());
}

/// Asserts an exit-1 failure with every `needle` on stderr and an empty
/// stdout.
fn assert_failure(repo: &Repo, args: &[&str], needles: &[&str]) {
    let output = repo.hug(args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "hug {args:?}: {stderr}");
    for needle in needles {
        assert!(stderr.contains(needle), "hug {args:?}: `{needle}` in\n{stderr}");
    }
    assert!(output.stdout.is_empty(), "hug {args:?} printed a report");
}

#[test]
fn keyword_failures_name_the_way_forward_in_the_given_flag() {
    let repo = Repo::committed(&[("lib.rs", "fn one() {}\n")]);
    for flag in ["--changed-files", "--changed"] {
        let upstream = format!("{flag}=upstream");
        assert_failure(
            &repo,
            &["--json", "symbols", &upstream],
            &["branch 'main' has no configured upstream", &format!("use {flag}=default")],
        );
        let default = format!("{flag}=default");
        assert_failure(
            &repo,
            &["--json", "symbols", &default],
            &["refs/remotes/origin/HEAD", &format!("{flag}=<ref>")],
        );
    }
}

/// A direct `origin/HEAD` (as `git update-ref` writes it) names no default
/// branch, so every selector that accepts `default` refuses it and points at
/// an explicit ref, while an explicit ref still compares.
#[test]
fn a_direct_origin_head_is_refused_by_every_default_selector() {
    let repo = Repo::committed(&[("lib.rs", "fn one() {}\n")]);
    let handle = git2::Repository::open(repo.dir.path()).unwrap();
    let head = handle.head().unwrap().target().unwrap();
    handle.reference("refs/remotes/origin/HEAD", head, false, "direct").unwrap();
    let cases: [(&[&str], &str); 3] = [
        (&["blast-radius", "--json", "--base", "default"], "--base"),
        (&["--json", "functions", "--changed=default"], "--changed"),
        (&["--json", "functions", "--changed-files=default"], "--changed-files"),
    ];
    for (args, flag) in cases {
        assert_failure(
            &repo,
            args,
            &[&format!("{flag}=default failed"), "is not a symbolic ref", &format!("{flag}=<ref>")],
        );
    }
    let explicit = repo.hug(&["--json", "functions", "--changed-files=main"]);
    assert_eq!(explicit.status.code(), Some(0), "{}", String::from_utf8_lossy(&explicit.stderr));
}
