//! What a comparison leaves untouched: the source repository, the network,
//! and, unless drivers are allowed, every program but Git.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gix::ObjectId;

use super::test_support::{Change, Repo, capture_at, fixture_git, git_command};
use super::*;
use MergeDirection::IntoBranch;
use MergePolicy::{CommittedOnly, LiveDrivers};

/// Every file below `root` with its bytes: refs, index, checkout and objects.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let files = walkdir::WalkDir::new(root).into_iter().map(|entry| entry.unwrap());
    let files = files.filter(|entry| entry.file_type().is_file());
    files.map(|entry| (entry.path().to_path_buf(), fs::read(entry.path()).unwrap())).collect()
}

struct Source {
    repo: Repo,
    ids: BTreeMap<String, ObjectId>,
}

impl Source {
    /// `ours` merges cleanly with `clean`, with a result that is a new object,
    /// and conflicts with `clash`. `broken` lacks a file.
    fn new() -> Self {
        let repo = Repo::new();
        let text = |first: &str, last: &str| format!("{first}\n2\n3\n4\n5\n6\n7\n{last}\n");
        let (base, ours) = (text("1", "8"), text("ours", "8"));
        let (clean, clash, broken) = (text("1", "clean"), text("clash", "8"), text("1", "broken"));
        let ids = repo.import(&[
            ("base", &[], &[Change::Write("file", &base)]),
            ("ours", &["base"], &[Change::Write("file", &ours)]),
            ("clean", &["base"], &[Change::Write("file", &clean)]),
            ("clash", &["base"], &[Change::Write("file", &clash)]),
            ("broken", &["base"], &[Change::Write("file", &broken)]),
        ]);
        let blob = repo.object_id("broken:file").to_string();
        fs::remove_file(repo.git_dir().join("objects").join(&blob[..2]).join(&blob[2..])).unwrap();
        repo.git(&["checkout", "--quiet", "ours"]);
        Self { repo, ids }
    }

    fn compare(&self, context: &ComparisonContext, target: &str) -> Option<bool> {
        let (ours, target) = (self.ids["ours"].to_string(), self.ids[target].to_string());
        context.compare(&ours, &target, IntoBranch, Prediction::Requested).unwrap().is_clean
    }

    /// Compares from the checkout at `root` and expects no file to change.
    #[track_caller]
    fn assert_untouched(&self, root: &Path) {
        let top = self.repo.root.parent().unwrap();
        let before = files(top);
        for policy in [CommittedOnly, LiveDrivers] {
            let context = capture_at(root, policy).unwrap();
            for (target, expected) in [("clean", Some(true)), ("clash", Some(false)), ("broken", None)] {
                assert_eq!(self.compare(&context, target), expected, "{target}, {policy:?}");
            }
        }
        let after = files(top);
        let changed: Vec<_> = before
            .keys()
            .chain(after.keys())
            .filter(|path| before.get(*path) != after.get(*path))
            .collect();
        assert!(changed.is_empty(), "{changed:?}");
    }
}

#[test]
fn a_main_checkout_is_left_as_it_was() {
    let source = Source::new();
    source.assert_untouched(&source.repo.root);
}

#[test]
fn a_linked_checkout_and_its_repository_are_left_as_they_were() {
    let source = Source::new();
    let linked = source.repo.root.with_file_name("linked");
    source.repo.git(&["worktree", "add", "--quiet", "--detach", linked.to_str().unwrap(), "base"]);
    source.assert_untouched(&linked);
}

/// Git refreshes the time of an object it would have written again, but
/// neither adds nor rewrites one.
#[test]
fn existing_merge_results_are_neither_added_to_nor_rewritten() {
    let source = Source::new();
    let count = || files(&source.repo.git_dir().join("objects")).len();
    let before = count();
    for target in ["clean", "clash"] {
        source.repo.try_git(&["merge-tree", "--write-tree", "ours", target]);
    }
    assert!(count() > before, "the results are in the source now");
    source.assert_untouched(&source.repo.root);

    // Keeps the unreachable results; the damaged branch could not be packed.
    source.repo.git(&["update-ref", "-d", "refs/heads/broken"]);
    source.repo.git(&["repack", "--quiet", "-a", "-d", "-k"]);
    source.repo.git(&["prune-packed", "--quiet"]);
    let broken = source.ids["broken"].to_string();
    let packed = files(&source.repo.git_dir().join("objects"));
    assert!(packed.keys().any(|path| path.extension().is_some_and(|extension| extension == "pack")), "{broken}");
    source.assert_untouched(&source.repo.root);
}

/// The driver's own effect is the only one, and only a live merge has it.
#[test]
fn a_driver_acts_only_in_a_live_comparison() {
    let source = Source::new();
    let root = &source.repo.root;
    let marker = root.join("marker");
    let command = format!("echo ran > '{}'; exit 0", marker.to_string_lossy().replace('\\', "/"));
    source.repo.configure(&format!("[merge \"custom\"]\ndriver = \"{command}\"\n"));
    source.repo.write_git_file("info/attributes", "file merge=custom\n");
    let mut before = files(root);

    let restricted = capture_at(root, CommittedOnly).unwrap();
    assert_eq!(source.compare(&restricted, "clash"), Some(false), "info/attributes is not committed");
    assert!(files(root) == before);

    let live = capture_at(root, LiveDrivers).unwrap();
    assert_eq!(source.compare(&live, "clash"), Some(true), "the driver settles it");
    before.insert(marker.clone(), fs::read(&marker).expect("the driver ran"));
    assert!(files(root) == before);
}

/// A clone without file contents, whose remote notes every contact.
struct PartialClone {
    source: Repo,
    ids: BTreeMap<String, ObjectId>,
    root: PathBuf,
    contacts: PathBuf,
}

impl PartialClone {
    fn new() -> Self {
        let source = Repo::new();
        // The merge has to read the contents.
        let ids = source.import(&[
            ("base", &[], &[Change::Write("file", "0\n"), Change::Write("other", "other\n")]),
            ("ours", &["base"], &[Change::Write("file", "1\n")]),
            ("theirs", &["base"], &[Change::Write("file", "2\n")]),
        ]);
        source.configure("[uploadpack]\nallowFilter\nallowAnySHA1InWant\n");
        let (root, contacts) = (source.root.with_file_name("partial"), source.root.with_file_name("contacts"));
        let url = format!("file://{}{}", if cfg!(windows) { "/" } else { "" }, source.root.to_string_lossy().replace('\\', "/"));
        let clone = ["clone", "--quiet", "--no-checkout", "--filter=blob:none", "--template=", &url];
        fixture_git(source.root.parent().unwrap(), &[&clone[..], &[root.to_str().unwrap()]].concat(), "");
        let noted = contacts.to_string_lossy().replace('\\', "/");
        let wrapper = format!("echo contact >> '{noted}'; git-upload-pack");
        fixture_git(&root, &["config", "remote.origin.uploadpack", &wrapper], "");
        Self { source, ids, root, contacts }
    }

    fn assert_no_contact(&self, context: &ComparisonContext) {
        let (ours, theirs) = (self.ids["ours"], self.ids["theirs"]);
        let compared = context.compare(&ours.to_string(), &theirs.to_string(), IntoBranch, Prediction::Requested);
        assert_eq!(compared.unwrap(), Comparison { ahead: 1, behind: 1, is_clean: None });
        let error = context.conflict_paths(ours, theirs).unwrap_err().to_string();
        assert!(!self.contacts.exists(), "the remote was contacted: {error}");
    }

    /// The fixture itself works: plain Git does fetch.
    fn assert_plain_git_fetches(&self) {
        let blob = self.source.object_id("base:other").to_string();
        let output = git_command(&self.root, &["cat-file", "-p", &blob]).output().unwrap();
        assert_eq!(output.stdout, b"other\n");
        assert!(self.contacts.exists());
    }
}

#[test]
fn a_restricted_comparison_never_fetches() {
    let clone = PartialClone::new();
    clone.assert_no_contact(&capture_at(&clone.root, CommittedOnly).unwrap());
    clone.assert_plain_git_fetches();
}

#[test]
fn a_live_comparison_never_fetches() {
    let clone = PartialClone::new();
    clone.assert_no_contact(&capture_at(&clone.root, LiveDrivers).unwrap());
    clone.assert_plain_git_fetches();
}

/// A Git that would fetch is asked for its version once and nothing else.
#[test]
fn a_git_that_would_fetch_is_not_used_in_a_partial_clone() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    let clone = PartialClone::new();
    let mut context = capture_at(&clone.root, LiveDrivers).unwrap();
    let script = |args: &[&str]| {
        assert_eq!(args, ["version"], "nothing else may run");
        ASKED.fetch_add(1, Ordering::Relaxed);
        let stdout = b"git version 2.45.0\n".to_vec();
        Some(Ok(crate::process::CapturedOutput { status: Default::default(), stdout, stderr: Vec::new() }))
    };
    context.runner = context.runner.with_script(Arc::new(script));
    clone.assert_no_contact(&context);
    assert_eq!(ASKED.load(Ordering::Relaxed), 1);
}
