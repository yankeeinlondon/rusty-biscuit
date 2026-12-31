//! What `sniff repo git-status` says about worktrees: which ones get a merge
//! prediction, and how each outcome reads in JSON and in text.
//!
//! These prove the command's wiring. Which worktrees each request examines is
//! tested in-process by `status_report_tests.rs` in the library.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::common;

/// Named to be damaged by any unescaped Prose or Markdown interpretation.
const MARKUP_BASE: &str = "trunk_x_`y`";

/// Two linked worktrees that each changed one file since they left `main`:
/// `feature` (in `feature-dir`) changed the same one as `main`, and `sibling`
/// (in `sibling-dir`) another. The repository has no remote.
struct Worktrees {
    dir: tempfile::TempDir,
}

impl Worktrees {
    fn new() -> Self {
        let worktrees = Self { dir: tempfile::tempdir().unwrap() };
        let mut options = git2::RepositoryInitOptions::new();
        let repo = git2::Repository::init_opts(worktrees.path("main"), options.initial_head("main")).unwrap();
        // git2 reads the system configuration, where Git for Windows sets this
        // to true; the `sniff` child does not.
        repo.config().unwrap().set_bool("core.autocrlf", false).unwrap();
        worktrees.commit("main", "shared.txt", "base\n");
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        for branch in ["feature", "sibling"] {
            let branch_ref = repo.branch(branch, &head, false).unwrap().into_reference();
            let mut options = git2::WorktreeAddOptions::new();
            let name = format!("{branch}-dir");
            repo.worktree(&name, &worktrees.path(&name), Some(options.reference(Some(&branch_ref)))).unwrap();
        }
        worktrees.commit("feature-dir", "shared.txt", "feature\n");
        worktrees.commit("sibling-dir", "sibling.txt", "sibling\n");
        worktrees.commit("main", "shared.txt", "main\n");
        worktrees
    }

    /// As [`Self::new`], with `main` renamed.
    fn with_base(base: &str) -> Self {
        let worktrees = Self::new();
        worktrees.repo().find_branch("main", git2::BranchType::Local).unwrap().rename(base, false).unwrap();
        worktrees
    }

    /// As [`Self::new`], with a setting under which no merge is predicted.
    fn unpredictable() -> Self {
        let worktrees = Self::new();
        worktrees.repo().config().unwrap().set_bool("merge.renormalize", true).unwrap();
        worktrees
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn repo(&self) -> git2::Repository {
        git2::Repository::open(self.path("main")).unwrap()
    }

    fn commit(&self, checkout: &str, file: &str, content: &str) {
        let repo = git2::Repository::open(self.path(checkout)).unwrap();
        let path = self.path(checkout).join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(file)).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().ok().map(|head| head.peel_to_commit().unwrap());
        let signature = git2::Signature::now("Test", "test@test.com").unwrap();
        let message = format!("{checkout}: {}", content.trim());
        repo.commit(Some("HEAD"), &signature, &signature, &message, &tree, &parent.iter().collect::<Vec<_>>()).unwrap();
    }

    /// The stdout of `sniff <args>` launched in `checkout`, which succeeds.
    fn stdout(&self, checkout: &str, args: &[&str]) -> String {
        let output = common::owned_sniff_command()
            .ambient_context(&self.path(checkout))
            .args(args)
            .assert()
            .success()
            .get_output()
            .clone();
        assert!(output.stderr.is_empty(), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap()
    }

    /// The report's `worktrees`; parsing fails on anything but one JSON value.
    fn json(&self, checkout: &str, args: &[&str]) -> Value {
        let stdout = self.stdout(checkout, &[&["repo", "git-status", "--json"], args].concat());
        let report: Value = serde_json::from_str(&stdout).expect("stdout is one JSON value");
        report["worktrees"].clone()
    }

    /// `[feature, sibling]` predictions in [`Self::json`].
    fn predictions(&self, checkout: &str, args: &[&str]) -> [Value; 2] {
        let rows = self.json(checkout, args);
        ["feature", "sibling"].map(|branch| rows[branch].get("has_conflicts").expect("always present").clone())
    }

    /// The text report with runs of white space collapsed, so that wrapping
    /// does not matter.
    fn text(&self, checkout: &str, args: &[&str]) -> String {
        let stdout = self.stdout(checkout, &[&["--plain", "repo", "git-status"], args].concat());
        assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
        stdout.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

const COUNTS: &str = "this worktree is on the feature branch and is 1 ahead, 1 behind of main";
const CONFLICT: &str = "merging with main would conflict";
const UNKNOWN: &str = "could not tell whether merging with main would conflict";

#[test]
fn json_predicts_for_the_worktree_it_runs_in() {
    let worktrees = Worktrees::new();
    let rows = worktrees.json("feature-dir", &[]);

    let facts = |branch: &str| {
        ["ahead", "behind", "has_conflicts", "merged", "dirty", "changed_files"].map(|key| rows[branch].get(key).cloned())
    };
    assert_eq!(facts("feature"), [json!(1), json!(1), json!(true), json!(false), json!(false), json!(0)].map(Some));
    assert_eq!(facts("sibling"), [const { Some(Value::Null) }; 6], "present, and not examined");
}

#[test]
fn compact_json_predicts_like_json() {
    assert_eq!(Worktrees::new().predictions("feature-dir", &["--compact"]), [json!(true), Value::Null]);
}

#[test]
fn json_from_the_main_checkout_predicts_nothing() {
    assert_eq!(Worktrees::new().predictions("main", &[]), [Value::Null, Value::Null]);
}

#[test]
fn refreshed_json_predicts_for_every_worktree() {
    assert_eq!(Worktrees::new().predictions("main", &["--refresh-remotes"]), [json!(true), json!(false)]);
}

#[test]
fn json_selecting_a_sibling_still_predicts_for_the_launch_worktree() {
    assert_eq!(Worktrees::new().predictions("feature-dir", &["--worktree", "sibling"]), [json!(true), Value::Null]);
}

/// A repository whose settings prevent predictions still gets its report.
#[test]
fn json_reports_an_unavailable_prediction_as_null() {
    let rows = Worktrees::unpredictable().json("feature-dir", &[]);
    assert_eq!([&rows["feature"]["ahead"], &rows["feature"]["behind"]], [1, 1]);
    assert_eq!(rows["feature"]["has_conflicts"], Value::Null);
}

#[test]
fn text_warns_of_a_conflict() {
    let text = Worktrees::new().text("feature-dir", &[]);
    assert!(text.contains(COUNTS) && text.contains(CONFLICT), "{text}");
    assert!(!text.contains("could not tell"), "{text}");
}

#[test]
fn refreshed_text_warns_like_text() {
    let text = Worktrees::new().text("feature-dir", &["--refresh-remotes"]);
    assert!(text.contains(COUNTS) && text.contains(CONFLICT), "{text}");
}

#[test]
fn text_says_nothing_of_a_clean_merge() {
    let text = Worktrees::new().text("sibling-dir", &[]);
    assert!(text.contains("on the sibling branch and is 1 ahead, 1 behind of main"), "{text}");
    assert!(!text.contains("conflict"), "{text}");
}

#[test]
fn text_admits_an_unavailable_prediction() {
    let text = Worktrees::unpredictable().text("feature-dir", &[]);
    assert!(text.contains(COUNTS) && text.contains(UNKNOWN), "{text}");
}

#[test]
fn compact_text_has_no_worktree_lines() {
    let text = Worktrees::new().text("feature-dir", &["--compact"]);
    assert!(text.contains("Status") && !text.contains("this worktree is on"), "{text}");
    assert!(!text.contains("conflict"), "{text}");
}

#[test]
fn text_from_the_main_checkout_predicts_nothing() {
    let text = Worktrees::new().text("main", &[]);
    assert!(text.contains("you are in the main worktree") && !text.contains("conflict"), "{text}");
}

#[test]
fn selecting_the_launch_worktree_by_branch_keeps_its_warning() {
    let text = Worktrees::new().text("feature-dir", &["--worktree", "feature"]);
    assert!(text.contains(COUNTS) && text.contains(CONFLICT), "{text}");
}

#[test]
fn selecting_the_launch_worktree_by_directory_keeps_its_warning() {
    let text = Worktrees::new().text("feature-dir", &["--worktree", "feature-dir"]);
    assert!(text.contains(COUNTS) && text.contains(CONFLICT), "{text}");
}

/// The launch worktree's facts never appear under another one's heading.
#[test]
fn selecting_a_sibling_by_branch_shows_no_facts_of_the_launch_worktree() {
    let text = Worktrees::new().text("feature-dir", &["--worktree", "sibling"]);
    assert!(text.contains("this worktree is on the sibling branch"), "{text}");
    assert!(!text.contains("ahead") && !text.contains("conflict"), "{text}");
}

#[test]
fn selecting_a_sibling_by_directory_shows_no_facts_of_the_launch_worktree() {
    let text = Worktrees::new().text("feature-dir", &["--worktree", "sibling-dir"]);
    assert!(text.contains("this worktree is on the sibling branch"), "{text}");
    assert!(!text.contains("ahead") && !text.contains("conflict"), "{text}");
}

const SELECTED_FEATURE: &str = "Selected Worktree: - the feature-dir worktree is located at ";

/// From the main checkout, which stays the reader's own: the path is never
/// called the main worktree's, and `feature` is not one of the others.
fn assert_describes_feature(text: &str) {
    assert!(text.contains(SELECTED_FEATURE), "{text}");
    assert!(text.contains("this worktree is on the feature branch"), "{text}");
    assert!(text.contains("there are 1 other active worktrees"), "{text}");
    for wrong in ["you are in", "main worktree", "Current Worktree", "conflict"] {
        assert!(!text.contains(wrong), "{wrong}: {text}");
    }
}

#[test]
fn selecting_from_the_main_checkout_by_branch_describes_the_selection() {
    let text = Worktrees::new().text("main", &["--worktree", "feature"]);
    assert_describes_feature(&text);
    assert!(text.contains("Status (worktree: feature on feature branch)"), "{text}");
    assert!(!text.contains("ahead"), "its counts were not gathered: {text}");
}

#[test]
fn selecting_from_the_main_checkout_by_directory_describes_the_selection() {
    let text = Worktrees::new().text("main", &["--worktree", "feature-dir"]);
    assert_describes_feature(&text);
    assert!(!text.contains("ahead"), "its counts were not gathered: {text}");
}

#[test]
fn a_refreshed_selection_from_the_main_checkout_keeps_its_counts() {
    let text = Worktrees::new().text("main", &["--worktree", "feature", "--refresh-remotes"]);
    assert_describes_feature(&text);
    assert!(text.contains(COUNTS), "{text}");
}

#[test]
fn the_main_checkout_without_a_selection_describes_itself() {
    let text = Worktrees::new().text("main", &[]);
    assert!(text.contains("Current Worktree: - you are in the main worktree located at "), "{text}");
    assert!(text.contains("there are 2 other active worktrees") && !text.contains("feature-dir"), "{text}");
}

#[test]
fn a_selected_sibling_is_not_called_the_readers_worktree() {
    let text = Worktrees::new().text("sibling-dir", &["--worktree", "feature"]);
    assert!(text.contains(SELECTED_FEATURE) && !text.contains("you are in"), "{text}");
    assert!(text.contains("there are 1 other active worktrees"), "{text}");
}

#[test]
fn a_selected_detached_worktree_is_not_given_a_branch() {
    let worktrees = Worktrees::new();
    let feature = git2::Repository::open(worktrees.path("feature-dir")).unwrap();
    feature.set_head_detached(feature.head().unwrap().target().unwrap()).unwrap();
    let text = worktrees.text("main", &["--worktree", "feature-dir"]);
    assert!(text.contains("Status (worktree: feature-dir on detached HEAD)"), "{text}");
    assert!(text.contains("this worktree is on the detached HEAD branch"), "{text}");
}

/// Verbose text compares every branch with the one it calls current.
#[test]
fn verbose_branch_counts_are_relative_to_the_selection() {
    let worktrees = Worktrees::new();
    worktrees.commit("main", "more.txt", "more\n");
    let text = worktrees.text("main", &["--worktree", "feature", "-v"]);
    let main = text.split(" main [").nth(1).unwrap_or_else(|| panic!("{text}"));
    let counts = main.split_once(']').unwrap().1;
    assert!(counts.starts_with(" - 2 ahead, 1 behind"), "{text}");
}

#[test]
fn the_history_branch_does_not_change_the_warning() {
    let text = Worktrees::new().text("feature-dir", &["--branch", "sibling"]);
    assert!(text.contains(COUNTS) && text.contains(CONFLICT), "{text}");
    assert!(text.contains("Status (branch: sibling)"), "{text}");
}

#[test]
fn a_package_filter_does_not_change_the_warning() {
    let worktrees = Worktrees::new();
    worktrees.commit("feature-dir", "Cargo.toml", "[workspace]\nmembers = [\"solo\"]\n");
    worktrees.commit("feature-dir", "solo/Cargo.toml", "[package]\nname = \"solo\"\nversion = \"0.1.0\"\n");
    let text = worktrees.text("feature-dir", &["--package", "solo"]);
    assert!(text.contains("3 ahead, 1 behind of main") && text.contains(CONFLICT), "{text}");
}

#[test]
fn a_base_branch_with_markup_in_its_name_is_shown_as_written() {
    let text = Worktrees::with_base(MARKUP_BASE).text("feature-dir", &[]);
    assert!(text.contains(&format!("1 behind of {MARKUP_BASE}")), "{text}");
    assert!(text.contains(&format!("merging with {MARKUP_BASE} would conflict")), "{text}");
    assert!(text.contains(&format!("(sibling, {MARKUP_BASE})")), "the list of branches: {text}");
}

/// A main checkout on a branch without commits gives nothing to compare with.
#[test]
fn an_absent_base_tip_leaves_counts_and_prediction_unknown() {
    let worktrees = Worktrees::new();
    worktrees.repo().set_head("refs/heads/nothing-yet").unwrap();

    let feature = worktrees.json("feature-dir", &[])["feature"].clone();
    assert_eq!(["ahead", "behind", "merged", "has_conflicts"].map(|key| &feature[key]), [&Value::Null; 4]);
    assert_eq!((&feature["dirty"], &feature["changed_files"]), (&json!(false), &json!(0)));

    let text = worktrees.text("feature-dir", &[]);
    assert!(text.contains("this worktree is on the feature branch"), "{text}");
    assert!(!text.contains("ahead") && !text.contains("up to date") && !text.contains("conflict"), "{text}");
}

/// Each file that decides the history or the objects fails the report when it
/// is malformed: stdout stays empty, and stderr names the file and mostly the line.
/// The `valid` content is the control, which keeps the usual answer.
macro_rules! malformed_inputs {
    ($($test:ident: $file:expr, $valid:expr, $malformed:expr, $place:expr;)*) => {$(
        #[test]
        fn $test() {
            let worktrees = Worktrees::new();
            let tip = |branch: &str| worktrees.repo().revparse_single(branch).unwrap().id().to_string();
            let [base, feature, sibling] = ["main~1", "feature", "sibling"].map(tip);
            let fill =
                |text: &str| text.replace("BASE", &base).replace("FEATURE", &feature).replace("SIBLING", &sibling);
            let relative = fill($file);
            let path = relative.split('/').fold(worktrees.path("main").join(".git"), |path, part| path.join(part));
            let original = std::fs::read_to_string(&path).unwrap_or_default();
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();

            // Only Git answers for altered history, so it has to be on `PATH`,
            // which on Windows holds just the system directories otherwise.
            let report = |content: &str| {
                std::fs::write(&path, format!("{original}{}", fill(content))).unwrap();
                common::owned_sniff_command()
                    .ambient_context(&worktrees.path("feature-dir"))
                    .env("PATH", std::env::var_os("PATH").unwrap())
                    .args(["repo", "git-status", "--json"])
                    .output()
                    .unwrap()
            };

            let control = report($valid);
            assert!(control.status.success(), "{}", String::from_utf8_lossy(&control.stderr));
            let control: Value = serde_json::from_slice(&control.stdout).unwrap();
            assert_eq!(control["worktrees"]["feature"]["has_conflicts"], json!(true), "control");

            let output = report($malformed);
            assert!(!output.status.success());
            assert!(output.stdout.is_empty(), "{}", String::from_utf8_lossy(&output.stdout));
            // A long path can be wrapped anywhere.
            let unwrapped = |text: &str| text.split_whitespace().collect::<String>();
            let stderr = unwrapped(&String::from_utf8_lossy(&output.stderr));
            let line = original.lines().count() + 1;
            let place = fill($place).replace("LINE", &line.to_string());
            assert!(stderr.contains(&unwrapped(&place)), "{stderr}, not {place}");
        }
    )*};
}

malformed_inputs! {
    malformed_configuration_is_located: "config", "[merge]\nrenames = true\n", "]\n", "config:LINE:";
    // The list of recent commits reads this file first, and gix names no line.
    a_malformed_shallow_file_is_named: "shallow", "BASE\n", "BASE\nnull\n", "shallow file";
    a_malformed_graft_file_is_located: "info/grafts", "FEATURE BASE\n", "# one\nFEATURE null\n", "grafts:2:";
    a_malformed_replacement_is_located: "refs/replace/SIBLING", "FEATURE\n", "ref: refs/heads/main\n", "refs/replace/SIBLING:";
    a_malformed_alternates_file_is_located: "objects/info/alternates", "# none\n", "# none\n../nowhere\n", "alternates:2:";
}

/// A setting that only a merge reads costs the prediction and nothing else.
#[test]
fn an_invalid_merge_setting_leaves_the_prediction_null() {
    let worktrees = Worktrees::new();
    worktrees.repo().config().unwrap().set_str("merge.renameLimit", "many").unwrap();
    let feature = worktrees.json("feature-dir", &[])["feature"].clone();
    assert_eq!([&feature["ahead"], &feature["behind"]], [1, 1]);
    assert_eq!(feature["has_conflicts"], Value::Null);
}

/// The other worktree reports have shapes of their own.
#[test]
fn aggregate_and_worktrees_reports_do_not_carry_predictions() {
    let worktrees = Worktrees::new();
    for args in [&["repo", "--json"][..], &["repo", "worktrees", "--json"]] {
        let report: Value = serde_json::from_str(&worktrees.stdout("feature-dir", args)).unwrap();
        assert!(report.to_string().contains("feature-dir"), "{args:?}: {report}");
        assert!(!report.to_string().contains("has_conflicts"), "{args:?}: {report}");
    }
}
