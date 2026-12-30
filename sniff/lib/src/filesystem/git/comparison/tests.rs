//! What a comparison reports for everything Git can answer, asked through
//! `compare` and `conflict_paths`. A script supplies answers that a working
//! Git does not give; everything else is the real one.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::result::Result;
use std::sync::Arc;
use std::time::Duration;

use gix::ObjectId;

use super::command::{GitRunError, GitRunner, tests::stand_in};
use super::test_support::{Change, Commit, Repo};
use super::*;
use crate::performance::{counters, testing::measure};
use crate::process::CapturedOutput;
use crate::programs::git_program::ResolveError;
use Change::{Delete, Write};
use MergeDirection::{IntoBranch, IntoTarget};
use MergePolicy::{CommittedOnly, LiveDrivers};

const TREE: &str = "0123456789abcdef0123456789abcdef01234567";

thread_local! {
    static STARTED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(args: &[&str]) {
    STARTED.with_borrow_mut(|started| started.push(args[0].to_string()));
}

fn output(code: i32, stdout: &[u8], stderr: &str) -> CapturedOutput {
    #[cfg(unix)]
    let status = <ExitStatus as std::os::unix::process::ExitStatusExt>::from_raw(code << 8);
    #[cfg(windows)]
    let status = <ExitStatus as std::os::windows::process::ExitStatusExt>::from_raw(code as u32);
    CapturedOutput { status, stdout: stdout.to_vec(), stderr: stderr.as_bytes().to_vec() }
}

fn missing() -> GitRunError {
    ResolveError::Missing.into()
}

type Scripted = fn() -> Result<CapturedOutput, GitRunError>;

/// The two ways in which Git cannot predict a merge, and how often it is asked.
fn unavailable() -> [(&'static str, Scripted, u64); 2] {
    [("missing", || Err(missing()), 0), ("too old", || Ok(output(129, b"", "usage: git merge-tree")), 1)]
}

/// One merge, which `branch` and `target` name in the direction `IntoBranch`.
struct Pair {
    repo: Repo,
    branch: ObjectId,
    target: ObjectId,
}

/// What a comparison answered, and the work it took.
#[derive(Debug, PartialEq)]
struct Answer {
    is_clean: Option<bool>,
    paths: Result<Vec<PathBuf>, String>,
    /// Attempts by Git and merges by gix, for each of the two requests.
    work: [(u64, u64); 2],
}

impl Pair {
    /// `commits` include the branches `branch` and `target`.
    fn new(commits: &[Commit<'_>]) -> Self {
        let repo = Repo::new();
        let ids = repo.import(commits);
        Self { branch: ids["branch"], target: ids["target"], repo }
    }

    fn diverged(base: &[Change<'_>], branch: &[Change<'_>], target: &[Change<'_>]) -> Self {
        Self::new(&[("base", &[], base), ("branch", &["base"], branch), ("target", &["base"], target)])
    }

    /// Both sides change `file`.
    fn conflicting() -> Self {
        Self::diverged(&[Write("file", "0\n")], &[Write("file", "1\n")], &[Write("file", "2\n")])
    }

    fn context(&self, policy: MergePolicy) -> ComparisonContext {
        STARTED.take();
        self.repo.capture(policy).unwrap().with_spawn_observer(record)
    }

    /// A context whose `git merge-tree` is answered by `answer`.
    fn scripted(
        &self,
        policy: MergePolicy,
        answer: impl Fn() -> Result<CapturedOutput, GitRunError> + Send + Sync + 'static,
    ) -> ComparisonContext {
        let mut context = self.context(policy);
        let script = move |args: &[&str]| (args[0] == "merge-tree").then(&answer);
        context.runner = context.runner.with_script(Arc::new(script));
        context
    }

    fn compare(&self, context: &ComparisonContext, prediction: Prediction) -> crate::Result<Comparison> {
        context.compare(&self.branch.to_string(), &self.target.to_string(), IntoBranch, prediction)
    }

    fn ask(&self, context: &ComparisonContext) -> Answer {
        let (listed, listing) = measure(|| self.compare(context, Prediction::Requested).unwrap());
        assert_eq!((listed.ahead, listed.behind), (1, 1), "the counts stay valid");
        let (paths, explicit) = measure(|| context.conflict_paths(self.branch, self.target));
        Answer {
            is_clean: listed.is_clean,
            paths: paths.map_err(|error| error.to_string()),
            work: [listing, explicit]
                .map(|work| (work.get(counters::GIT_MERGE_TREE_ATTEMPTS), work.get(counters::GIT_GIX_MERGES))),
        }
    }
}

fn found(paths: &[&str]) -> Result<Vec<PathBuf>, String> {
    Ok(paths.iter().map(PathBuf::from).collect())
}

const ASKED_ONCE: [(u64, u64); 2] = [(1, 0); 2];

#[test]
fn every_complete_answer_is_read_as_bytes() {
    let pair = Pair::conflicting();
    for (code, names, is_clean, paths) in [
        (0, "", true, found(&[])),
        (1, "b c\0a\0", false, found(&["a", "b c"])),
        (1, "same\0same\0", false, found(&["same"])),
        // Neither quoting nor a line break has a meaning here.
        (1, "\"q\"\0line\nbreak\0", false, found(&["\"q\"", "line\nbreak"])),
    ] {
        let stdout = format!("{TREE}\0{names}");
        // A diagnostic decides nothing.
        let context = pair.scripted(CommittedOnly, move || Ok(output(code, stdout.as_bytes(), "CONFLICT (content)")));
        assert_eq!(pair.ask(&context), Answer { is_clean: Some(is_clean), paths, work: ASKED_ONCE }, "{names:?}");
    }
    let context = pair.scripted(CommittedOnly, || Ok(output(1, format!("{TREE}\0").as_bytes(), "")));
    let answer = pair.ask(&context);
    assert_eq!((answer.is_clean, answer.work), (Some(false), ASKED_ONCE));
    assert!(answer.paths.unwrap_err().contains("without naming a path"));
}

/// Neither a second merge nor a guess follows.
#[test]
fn every_other_answer_is_unknown_and_an_error_for_paths() {
    let pair = Pair::conflicting();
    let wide = "0".repeat(64);
    for (name, code, stdout, reason) in [
        ("no output", 0, String::new(), "no merged tree"),
        ("a commit Git rejects", 1, String::new(), "the reason"),
        ("unterminated tree", 0, TREE.into(), "unexpected output"),
        ("unterminated path", 1, format!("{TREE}\0a\0b"), "unexpected output"),
        ("line output", 0, format!("{TREE}\n"), "unexpected output"),
        ("no hex", 0, format!("{}\0", TREE.replace('0', "g")), "unexpected output"),
        ("short ID", 0, format!("{}\0", &TREE[1..]), "unexpected output"),
        ("long ID", 0, format!("{TREE}0\0"), "unexpected output"),
        ("an ID of another format", 0, format!("{wide}\0"), "unexpected output"),
        ("no ID", 1, "\0a\0".into(), "unexpected output"),
        ("an empty path", 1, format!("{TREE}\0\0"), "empty path"),
        ("an empty path among others", 1, format!("{TREE}\0a\0\0b\0"), "empty path"),
        ("a clean merge with paths", 0, format!("{TREE}\0a\0"), "clean merge"),
        ("a fatal error", 128, format!("{TREE}\0"), "the reason"),
        ("an unknown status", 2, format!("{TREE}\0"), "the reason"),
    ] {
        let context = pair.scripted(CommittedOnly, move || Ok(output(code, stdout.as_bytes(), "the reason")));
        let answer = pair.ask(&context);
        assert_eq!((answer.is_clean, answer.work), (None, ASKED_ONCE), "{name}");
        let error = answer.paths.unwrap_err();
        assert!(error.contains(reason), "{name}: {error}");
    }
}

#[test]
fn a_git_that_cannot_be_started_is_not_a_missing_git() {
    let pair = Pair::conflicting();
    type Failure = fn() -> GitRunError;
    let failures: [(&str, Failure); 4] = [
        ("cannot be run", || ResolveError::Denied { path: "git".into(), reason: "denied".into() }.into()),
        ("inside the repository", || ResolveError::Untrusted { path: "git".into(), root: "r".into() }.into()),
        ("could not be started", || GitRunError::Spawn(std::io::ErrorKind::PermissionDenied.into())),
        ("did not finish", || GitRunError::Timeout(Duration::from_secs(1))),
    ];
    for policy in [CommittedOnly, LiveDrivers] {
        for (reason, failure) in failures {
            let answer = pair.ask(&pair.scripted(policy, move || Err(failure())));
            assert_eq!((answer.is_clean, answer.work), (None, ASKED_ONCE), "{reason}");
            let error = answer.paths.unwrap_err();
            assert!(error.contains(reason), "{error}");
        }
    }
}

/// A stopped Git leaves nothing behind.
#[test]
fn a_git_past_its_deadline_is_stopped_and_its_storage_deleted() {
    let pair = Pair::conflicting();
    let report = pair.repo.root.with_file_name("report");
    let argument = format!("report={}", report.display());
    let mut context = pair.context(CommittedOnly);
    let factory = move || {
        let mut command = stand_in("child_reports_its_directory_and_hangs");
        command.arg(&argument);
        Ok(command)
    };
    context.runner = GitRunner::injected(factory, Duration::from_secs(3));
    let error = context.conflict_paths(pair.branch, pair.target).unwrap_err().to_string();
    assert!(error.contains("did not finish"), "{error}");
    let directory = PathBuf::from(fs::read_to_string(report).expect("the child had started"));
    assert!(directory.is_absolute() && !directory.parent().unwrap().exists(), "{}", directory.display());
}

#[cfg(unix)]
#[test]
fn a_killed_git_gives_no_answer() {
    let pair = Pair::conflicting();
    let mut context = pair.context(CommittedOnly);
    context.runner = GitRunner::injected(|| Ok(stand_in("child_is_signaled")), Duration::from_secs(30));
    let answer = pair.ask(&context);
    assert_eq!((answer.is_clean, answer.work), (None, ASKED_ONCE));
    assert!(answer.paths.unwrap_err().contains("signal"));
}

/// An error on one of `commits` would be a panic of the script.
fn assert_needs_no_merge(commits: &[Commit<'_>], (ahead, behind): (usize, usize)) {
    let pair = Pair::new(commits);
    // Would rule out every merge.
    pair.repo.configure("[merge]\nrenormalize\nrenames = unclear\n");
    for policy in [CommittedOnly, LiveDrivers] {
        let context = pair.scripted(policy, || panic!("no merge is needed"));
        for direction in [IntoBranch, IntoTarget] {
            for (prediction, is_clean) in [(Prediction::Requested, Some(true)), (Prediction::Disabled, None)] {
                let (branch, target) = (pair.branch.to_string(), pair.target.to_string());
                let comparison = context.compare(&branch, &target, direction, prediction).unwrap();
                assert_eq!(comparison, Comparison { ahead, behind, is_clean }, "{direction:?}");
            }
        }
        let (paths, work) = measure(|| context.conflict_paths(pair.branch, pair.target).unwrap());
        assert!(paths.is_empty());
        assert_eq!((work.get(counters::GIT_GIX_MERGES), work.get(counters::GIT_COMMIT_VISITS)), (0, 0));
    }
    assert!(STARTED.take().is_empty());
}

#[test]
fn a_contained_branch_needs_no_merge() {
    assert_needs_no_merge(&[("branch", &[], &[]), ("target", &["branch"], &[Write("file", "1\n")])], (0, 1));
}

#[test]
fn a_fast_forward_needs_no_merge() {
    let file = [Write("file", "1\n")];
    assert_needs_no_merge(&[("target", &[], &[]), ("middle", &["target"], &file), ("branch", &["middle"], &[])], (2, 0));
}

#[test]
fn equal_commits_need_no_merge() {
    let mut pair = Pair::conflicting();
    pair.target = pair.branch;
    let context = pair.scripted(CommittedOnly, || panic!("no merge is needed"));
    let requested = pair.compare(&context, Prediction::Requested).unwrap();
    assert_eq!(requested, Comparison { ahead: 0, behind: 0, is_clean: Some(true) });
    assert_eq!(pair.compare(&context, Prediction::Disabled).unwrap().is_clean, None);
    assert!(context.conflict_paths(pair.branch, pair.target).unwrap().is_empty());
}

#[test]
fn a_disabled_prediction_of_a_diverged_pair_only_counts() {
    let pair = Pair::conflicting();
    let context = pair.scripted(CommittedOnly, || panic!("none was requested"));
    let (comparison, work) = measure(|| pair.compare(&context, Prediction::Disabled).unwrap());
    assert_eq!(comparison, Comparison { ahead: 1, behind: 1, is_clean: None });
    assert_eq!(work.get(counters::GIT_COMMIT_VISITS), 2);
}

/// The directions swap the labels, never the counts.
#[test]
fn the_direction_decides_the_merge_but_not_the_counts() {
    let pair = Pair::new(&[
        ("base", &[], &[]),
        ("branch", &["base"], &[Write("node/child", "1\n")]),
        ("target1", &["base"], &[Write("node", "2\n")]),
        ("target", &["target1"], &[]),
    ]);
    let context = pair.context(CommittedOnly);
    let (branch, target) = (pair.branch.to_string(), pair.target.to_string());
    for direction in [IntoBranch, IntoTarget] {
        let comparison = context.compare(&branch, &target, direction, Prediction::Requested).unwrap();
        assert_eq!(comparison, Comparison { ahead: 1, behind: 2, is_clean: Some(false) }, "{direction:?}");
    }
    assert_eq!(STARTED.take(), ["merge-tree", "merge-tree"]);
    let (paths, work) = measure(|| context.conflict_paths(pair.branch, pair.target).unwrap());
    assert_eq!(paths, [PathBuf::from("node~MERGE_HEAD")]);
    assert_eq!(work.get(counters::GIT_COMMIT_VISITS), 0, "a request for paths counts nothing");
    let paths = context.conflict_paths(pair.target, pair.branch).unwrap();
    assert_eq!(paths, [PathBuf::from("node~HEAD")]);
}

/// Attributes decide by destination, which shows in the outcome.
#[test]
fn the_destinations_attributes_apply() {
    let pair = Pair::diverged(
        &[Write("file", "0\n")],
        &[Write("file", "1\n"), Write(".gitattributes", "file merge=union\n")],
        &[Write("file", "2\n")],
    );
    let context = pair.context(CommittedOnly);
    let (branch, target) = (pair.branch.to_string(), pair.target.to_string());
    let is_clean =
        |direction| context.compare(&branch, &target, direction, Prediction::Requested).unwrap().is_clean;
    assert_eq!((is_clean(IntoBranch), is_clean(IntoTarget)), (Some(true), Some(false)));
}

#[test]
fn names_survive_as_they_are_and_moved_branches_do_not_matter() {
    let suffixed = format!("node~{TREE}");
    // Git for Windows refuses a name that ends in a space.
    let spaced = if cfg!(windows) { " with space" } else { " with space " };
    let names = [spaced, &suffixed, "node~HEAD"];
    let edit = |text| names.map(|name| Write(name, text));
    let pair = Pair::diverged(&edit("0\n"), &edit("1\n"), &edit("2\n"));
    let context = pair.context(CommittedOnly);
    pair.repo.git(&["update-ref", "refs/heads/target", "base"]);
    pair.repo.git(&["update-ref", "refs/heads/branch", "base"]);
    let expected = Answer { is_clean: Some(false), paths: found(&names), work: ASKED_ONCE };
    assert_eq!(pair.ask(&context), expected);
}

/// One edit of a deleted file among many additions made gix compare every
/// pair of contents.
fn many_additions() -> Pair {
    let names: Vec<_> = (0..200).map(|index| format!("added/{index}")).collect();
    let added = names.iter().map(|name| Write(name, "text\n"));
    let target: Vec<_> = added.chain([Delete("file")]).collect();
    Pair::diverged(&[Write("file", "0\n")], &[Write("file", "1\n")], &target)
}

#[test]
fn git_alone_answers_where_gix_would_search_for_renames() {
    let pair = many_additions();
    let expected = Answer { is_clean: Some(false), paths: found(&["file"]), work: ASKED_ONCE };
    assert_eq!(pair.ask(&pair.context(CommittedOnly)), expected);
}

#[test]
fn without_git_only_an_explicit_request_searches_for_renames() {
    let pair = many_additions();
    for (name, answer, attempts) in unavailable() {
        for policy in [CommittedOnly, LiveDrivers] {
            // Live attributes are compared with the checkout's.
            pair.repo.git(&["checkout", "--quiet", "--force", "branch"]);
            let expected =
                Answer { is_clean: None, paths: found(&["file"]), work: [(attempts, 0), (attempts, 1)] };
            assert_eq!(pair.ask(&pair.scripted(policy, answer)), expected, "{name}, {policy:?}");
        }
    }
}

#[test]
fn without_git_a_merge_of_several_bases_is_left_out_of_listings() {
    let pair = Pair::new(&[
        ("base", &[], &[Write("a", "0\n"), Write("b", "0\n")]),
        ("a1", &["base"], &[Write("a", "1\n")]),
        ("b1", &["base"], &[Write("b", "1\n")]),
        ("branch", &["a1", "b1"], &[Write("b", "1\n")]),
        ("target", &["b1", "a1"], &[Write("a", "1\n")]),
    ]);
    let context = pair.scripted(CommittedOnly, || Err(missing()));
    let expected = Answer { is_clean: None, paths: found(&[]), work: [(0, 0), (0, 1)] };
    assert_eq!(pair.ask(&context), expected);
    let expected = Answer { is_clean: Some(true), paths: found(&[]), work: ASKED_ONCE };
    assert_eq!(pair.ask(&pair.context(CommittedOnly)), expected);
}

#[test]
fn without_git_a_plain_merge_is_answered_in_memory() {
    let clean = Pair::diverged(&[], &[Write("a", "1\n")], &[Write("b", "2\n")]);
    for (name, answer, attempts) in unavailable() {
        for (pair, is_clean, paths) in [(&Pair::conflicting(), false, &["file"][..]), (&clean, true, &[])] {
            let expected =
                Answer { is_clean: Some(is_clean), paths: found(paths), work: [(attempts, 1); 2] };
            assert_eq!(pair.ask(&pair.scripted(CommittedOnly, answer)), expected, "{name}");
        }
    }
}

/// `git replace` is only one of the ways; the snapshot tests cover the others.
#[test]
fn altered_history_has_no_answer_without_git() {
    let pair = Pair::conflicting();
    pair.repo.git(&["replace", "base^{tree}", "branch^{tree}"]);
    let too_old = pair.scripted(CommittedOnly, unavailable()[1].1);
    let answer = pair.ask(&too_old);
    assert_eq!((answer.is_clean, answer.work), (None, ASKED_ONCE));
    assert!(answer.paths.unwrap_err().contains("replaced"));

    let mut context = pair.context(CommittedOnly);
    context.runner = GitRunner::injected(|| Err(ResolveError::Missing), Duration::from_secs(30));
    let error = pair.compare(&context, Prediction::Disabled).unwrap_err().to_string();
    assert!(error.contains("no Git executable"), "{error}");
    // The replaced base now holds the branch's own text.
    let expected = Answer { is_clean: Some(true), paths: found(&[]), work: ASKED_ONCE };
    assert_eq!(pair.ask(&pair.context(CommittedOnly)), expected);
}

#[test]
fn unrelated_histories_conflict_and_have_no_paths() {
    let pair = Pair::new(&[("branch", &[], &[Write("a", "1\n")]), ("target", &[], &[Write("b", "1\n")])]);
    let context = pair.scripted(CommittedOnly, || panic!("Git would refuse"));
    let answer = pair.ask(&context);
    assert_eq!((answer.is_clean, answer.work), (Some(false), [(0, 0); 2]));
    assert!(answer.paths.unwrap_err().contains("no common ancestor"));
}

#[test]
fn a_shallow_boundary_proves_nothing() {
    let pair = Pair::conflicting();
    pair.repo.write_git_file("shallow", format!("{}\n{}\n", pair.branch, pair.target));
    let answer = pair.ask(&pair.context(CommittedOnly));
    assert_eq!((answer.is_clean, answer.work), (None, [(0, 0); 2]));
    assert!(answer.paths.unwrap_err().contains("shallow"));
}

#[test]
fn a_damaged_repository_is_neither_clean_nor_conflicting() {
    let remove = |pair: &Pair, id: ObjectId| {
        let id = id.to_string();
        fs::remove_file(pair.repo.git_dir().join("objects").join(&id[..2]).join(&id[2..])).unwrap();
    };
    let pair = Pair::conflicting();
    remove(&pair, pair.repo.object_id("target:file"));
    let answer = pair.ask(&pair.context(CommittedOnly));
    assert_eq!((answer.is_clean, answer.work), (None, ASKED_ONCE), "a missing file");
    assert!(answer.paths.is_err());

    remove(&pair, pair.repo.object_id("base"));
    let context = pair.context(CommittedOnly);
    assert!(pair.compare(&context, Prediction::Requested).is_err(), "nothing can be counted");
    assert!(context.conflict_paths(pair.branch, pair.target).is_err());
}

#[test]
fn only_full_ids_of_commits_are_compared() {
    let pair = Pair::conflicting();
    let context = pair.context(CommittedOnly);
    let (branch, tree) = (pair.branch.to_string(), pair.repo.object_id("branch^{tree}"));
    for other in ["target", &branch[..12], &tree.to_string(), TREE, ""] {
        for (branch, target) in [(&*branch, other), (other, &*branch), (other, other)] {
            assert!(context.compare(branch, target, IntoBranch, Prediction::Disabled).is_err(), "{other}");
        }
    }
    assert!(context.conflict_paths(pair.branch, tree).is_err());
}

/// The checkout is on the merge's destination and Git is missing. Each case
/// makes one edit that live Git would notice.
mod live_without_git {
    use super::*;

    fn pair() -> Pair {
        let base = [Write(".gitattributes", "* -ident\n"), Write("d/file", "0\n"), Write("other/file", "0\n")];
        let pair = Pair::diverged(&base, &[Write("d/file", "1\n")], &[Write("d/file", "2\n")]);
        // The committed bytes, whatever the host's own Git converts.
        pair.repo.configure("[core]\nautocrlf = false\n");
        pair.repo.git(&["checkout", "--quiet", "branch"]);
        pair
    }

    fn is_clean(pair: &Pair) -> Option<bool> {
        let context = pair.scripted(LiveDrivers, || Err(missing()));
        pair.compare(&context, Prediction::Requested).unwrap().is_clean
    }

    #[test]
    fn a_checkout_of_the_destination_is_answered() {
        let pair = pair();
        assert_eq!(is_clean(&pair), Some(false));
        // Nothing on the way to a merged file, and nothing in a file.
        fs::write(pair.repo.root.join("other").join(".gitattributes"), "* merge=union\n").unwrap();
        pair.repo.write_git_file("info/attributes", "");
        pair.repo.configure("[merge \"unused\"]\ndriver = false\n");
        assert_eq!(is_clean(&pair), Some(false));
    }

    #[test]
    fn another_checked_out_commit_with_the_same_attributes_is_answered() {
        let pair = pair();
        pair.repo.git(&["checkout", "--quiet", "target"]);
        assert_eq!(is_clean(&pair), Some(false));
    }

    macro_rules! refused {
        ($($name:ident: $edit:expr;)*) => { $(
            #[test]
            fn $name() {
                let pair = pair();
                let edit: fn(&Repo) = $edit;
                edit(&pair.repo);
                assert_eq!(is_clean(&pair), None);
                let context = pair.scripted(LiveDrivers, || Err(missing()));
                let (result, work) = measure(|| context.conflict_paths(pair.branch, pair.target));
                assert!(result.is_err());
                assert_eq!(work.get(counters::GIT_GIX_MERGES), 0);
            }
        )* };
    }

    refused! {
        info_attributes: |repo| repo.write_git_file("info/attributes", "d/file merge=union\n");
        personal_attributes: |repo| {
            repo.write_git_file("personal", "d/file merge=union\n");
            let path = repo.git_dir().join("personal").to_string_lossy().replace('\\', "/");
            repo.configure(&format!("[core]\nattributesFile = \"{path}\"\n"));
        };
        an_unstaged_rule: |repo| fs::write(repo.root.join(".gitattributes"), "* merge=union\n").unwrap();
        a_deleted_attribute_file: |repo| fs::remove_file(repo.root.join(".gitattributes")).unwrap();
        a_staged_rule: |repo| {
            let committed = fs::read(repo.root.join(".gitattributes")).unwrap();
            fs::write(repo.root.join(".gitattributes"), "* merge=union\n").unwrap();
            repo.git(&["add", ".gitattributes"]);
            fs::write(repo.root.join(".gitattributes"), committed).unwrap();
        };
        an_untracked_rule_beside_a_merged_file: |repo| {
            fs::write(repo.root.join("d").join(".gitattributes"), "* merge=union\n").unwrap();
        };
        an_unreadable_index: |repo| repo.write_git_file("index", "no index");
        a_default_driver: |repo| {
            repo.configure("[merge]\ndefault = custom\n[merge \"custom\"]\ndriver = false\n");
        };
        renormalization: |repo| repo.configure("[merge]\nrenormalize\n");
        an_invalid_setting: |repo| repo.configure("[merge]\nrenames = unclear\n");
    }
}
