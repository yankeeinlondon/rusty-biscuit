use std::{fs, path::Path, process::{Command, Output}};

use serde_json::Value;

const ROOT: &str = "[workspace]\nresolver = '2'\nmembers = ['crates/*']\n";
const CONFIG: &str = "[workspace]\nrelease = false\n[[package]]\nname = 'app'\nrelease = true\n";
const APP: &str = "[package]\nname = 'app'\nversion = '0.1.0'\n";
const CONSUMER: &str = "[package]\nname = 'consumer'\nversion = '1.0.0'\n[target.'cfg(unix)'.dev-dependencies]\nrenamed = { package = 'app', path = '../app', version = '=0.1.0' }\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = 'app'\nversion = '0.1.0'\n\n[[package]]\nname = 'consumer'\nversion = '1.0.0'\ndependencies = ['app 0.1.0', 'third-party']\n\n[[package]]\nname = 'third-party'\nversion = '1.0.1'\nsource = 'registry+https://example.invalid'\nchecksum = 'unchanged'\n";
const NEW_NOTES: &str = "# Changelog\n\n## [0.1.1] - 2026-11-20\n\nAuthor-edited notes.\n";

struct Spec<'a> {
    notes: Option<&'a str>,
    root: &'a str,
    config: &'a str,
    consumer: &'a str,
    consumer_head: Option<&'a str>,
}

impl Default for Spec<'_> {
    fn default() -> Self {
        Self { notes: None, root: ROOT, config: CONFIG, consumer: CONSUMER, consumer_head: None }
    }
}

/// A committed base and, in the worktree, the generated release edit that
/// `commit` turns into the head.
struct History {
    dir: tempfile::TempDir,
    base: String,
}

impl History {
    fn new(old_notes: Option<&str>) -> Self {
        Self::from_spec(Spec { notes: old_notes, ..Spec::default() })
    }

    fn with_policy(old_notes: Option<&str>, root: &str, config: &str) -> Self {
        Self::from_spec(Spec { notes: old_notes, root, config, ..Spec::default() })
    }

    fn from_spec(spec: Spec<'_>) -> Self {
        let mut history = Self { dir: tempfile::tempdir().unwrap(), base: String::new() };
        history.git(&["init", "-q"]);
        history.write("Cargo.toml", spec.root);
        history.write("release-plz.toml", spec.config);
        history.write("Cargo.lock", LOCK);
        history.write("crates/app/Cargo.toml", APP);
        history.write("crates/app/src/lib.rs", "pub fn stable() {}\n");
        history.write("crates/consumer/Cargo.toml", spec.consumer);
        if let Some(notes) = spec.notes {
            history.write("crates/app/CHANGELOG.md", notes);
        }
        history.base = history.commit();
        history.write("crates/app/Cargo.toml", &APP.replace("0.1.0", "0.1.1"));
        let consumer_head = spec.consumer_head.map_or_else(|| spec.consumer.replace("0.1.0", "0.1.1"), str::to_owned);
        history.write("crates/consumer/Cargo.toml", &consumer_head);
        history.write("Cargo.lock", &LOCK.replace("0.1.0", "0.1.1"));
        history.write("crates/app/CHANGELOG.md", NEW_NOTES);
        history
    }

    fn write(&self, name: &str, data: &str) {
        let path = self.dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git").current_dir(self.dir.path())
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false", "-c", "core.hooksPath=.git/no-hooks"])
            .args(args).env("GIT_TERMINAL_PROMPT", "0").output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self) -> String {
        self.git(&["add", "."]);
        self.commit_index()
    }

    /// Commits exactly what is staged, so an index-only edit (a mode or a
    /// link) survives on hosts whose checkout cannot represent it.
    fn commit_index(&self) -> String {
        self.git(&["commit", "-qm", "fixture"]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn check(&self, head: &str) -> (i32, Value) {
        guard(self.dir.path(), &["check", "--base", &self.base, "--head", head])
    }

    fn verdict(&self, head: &str) -> release::Verdict {
        release::check(self.dir.path(), &self.base, head).expect("the comparison completes")
    }
}

fn guard(repo: &Path, args: &[&str]) -> (i32, Value) {
    let Output { status, stdout, stderr } = Command::new(biscuit_test_harness::bin_exe!("release-guard"))
        .args(args).arg("--repo").arg(repo).output().unwrap();
    assert!(stderr.is_empty(), "{}", String::from_utf8_lossy(&stderr));
    (status.code().unwrap(), serde_json::from_slice(&stdout).unwrap())
}

#[test]
fn generated_release_and_author_notes_bind_exact_trees() {
    let history = History::new(None);
    let head = history.commit();
    history.write("crates/app/Cargo.toml", "malformed and uncommitted\r\n");
    let (status, verdict) = history.check(&head);
    assert_eq!(status, 0, "{verdict}");
    assert_eq!(verdict["outcome"], "conforming");
    assert_eq!(verdict["base"], history.base);
    assert_eq!(verdict["head"], head);
    assert_eq!(verdict["base_tree"], history.git(&["rev-parse", &format!("{}^{{tree}}", history.base)]));
    assert_eq!(verdict["head_tree"], history.git(&["rev-parse", "HEAD^{tree}"]));
    assert_eq!(verdict["packages"][0]["from"], "0.1.0");
    assert_eq!(verdict["packages"][0]["to"], "0.1.1");
    assert_eq!(verdict["paths"], serde_json::json!(["Cargo.lock", "crates/app/CHANGELOG.md", "crates/app/Cargo.toml", "crates/consumer/Cargo.toml"]));
    let (status, section) = guard(history.dir.path(), &["changelog-section", "--commit", &head,
        "--path", "crates/app/CHANGELOG.md", "--version", "0.1.1"]);
    assert_eq!(status, 0, "{section}");
    let start = section["body_start"].as_u64().unwrap() as usize;
    let end = section["body_end"].as_u64().unwrap() as usize;
    assert_eq!(NEW_NOTES[start..end].trim(), "Author-edited notes.");
}

#[test]
fn existing_notes_survive_insertion_and_reject_historical_edits() {
    let old = "# Changelog\n\n## [Unreleased]\n\nPreserve pending notes.\n\n## [0.1.0]\n\nPreserve historical notes.\n";
    let history = History::new(Some(old));
    let notes = old.replace("## [0.1.0]", "## [0.1.1](https://example.invalid)\n\nEdited notes.\n\n## [0.1.0]");
    history.write("crates/app/CHANGELOG.md", &notes);
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 0, "{verdict}");
    history.write("crates/app/CHANGELOG.md", &notes.replace("Preserve historical", "Rewrite historical"));
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 1, "{verdict}");
    assert_eq!(verdict["violations"][0]["code"], "changelog-change");
}

/// One rejected release per row, each its own test so a slow host spreads
/// the fixtures across cores.
macro_rules! located_rejections {
    ($($name:ident: $path:expr, $text:expr => $code:literal),+ $(,)?) => {
        mod located_rejections {
            use super::*;

            $(
                #[test]
                fn $name() {
                    let history = History::new(None);
                    history.write($path, $text);
                    let (status, verdict) = history.check(&history.commit());
                    assert_eq!(status, 1, "{verdict}");
                    assert_eq!(verdict["violations"][0]["path"], $path);
                    assert_eq!(verdict["violations"][0]["code"], $code);
                }
            )+
        }
    };
}

located_rejections! {
    source_edit: "crates/app/src/lib.rs", "pub fn new_behavior() {}" => "unsupported-path",
    stale_requirement: "crates/consumer/Cargo.toml", CONSUMER => "dependency-requirement",
    build_metadata_only: "crates/app/Cargo.toml", "[package]\nname = 'app'\nversion = '0.1.0+rebuild'\n" => "invalid-version",
    duplicate_version_key: "crates/app/Cargo.toml", "[package]\nname = 'app'\nversion = '0.1.1'\nversion = '0.1.2'\n" => "manifest-change",
    misnamed_heading: "crates/app/CHANGELOG.md", "## [0.1.2]\n" => "changelog-change",
}

#[test]
fn modified_external_lock_entry_is_not_a_local_version_substitution() {
    let history = History::new(None);
    history.write("Cargo.lock", &LOCK.replace("0.1.0", "0.1.1").replace("1.0.1", "1.0.2"));
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 1, "{verdict}");
    assert_eq!(verdict["violations"][0]["path"], "Cargo.lock");
    assert_eq!(verdict["violations"][0]["code"], "lockfile-change");
}

#[test]
fn abbreviated_or_missing_commit_is_an_error() {
    let history = History::new(None);
    for (head, code) in [("HEAD", "invalid-input"), ("1111111111111111111111111111111111111111", "object-unavailable")] {
        let (status, verdict) = history.check(head);
        assert_eq!(status, 2, "{verdict}");
        assert_eq!(verdict["outcome"], "error");
        assert_eq!(verdict["violations"][0]["code"], code);
    }
}

#[test]
fn first_changelog_refuses_an_extra_release_and_ignores_fenced_headings() {
    let history = History::new(None);
    history.write("crates/app/CHANGELOG.md", &format!("{NEW_NOTES}\n```md\n## [9.0.0]\n```\n"));
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 0, "{verdict}");
    history.write("crates/app/CHANGELOG.md", &format!("{NEW_NOTES}\n## [0.1.0]\n\nOlder entry.\n"));
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 1, "{verdict}");
    assert_eq!(verdict["violations"][0]["code"], "changelog-change");
}

#[test]
fn reference_definitions_cannot_change_historical_links() {
    let old = "# Changelog\n\n## [0.1.0]\n\nRead [details].\n\n[details]: https://old.example.invalid\n";
    let history = History::new(Some(old));
    let notes = old.replace("## [0.1.0]", "## [0.1.1]\n\nReviewed changes.\n\n## [0.1.0]");
    history.write("crates/app/CHANGELOG.md", &format!("{notes}\n[0.1.1]: https://compare.example.invalid\n"));
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 0, "{verdict}");
    history.write("crates/app/CHANGELOG.md", &notes.replace("old.example", "rewritten.example"));
    let (status, verdict) = history.check(&history.commit());
    assert_eq!(status, 1, "{verdict}");
    assert_eq!(verdict["violations"][0]["code"], "changelog-change");
}

macro_rules! policy_cases {
    ($cases:ident, $root:expr, $config:expr, $path:literal; $($name:ident: $edited:expr => $code:expr),+ $(,)?) => {
        mod $cases {
            use super::*;

            $(
                #[test]
                fn $name() {
                    let edited = $edited;
                    let history = History::with_policy(None, ($root)(edited), ($config)(edited));
                    let verdict = release::check(history.dir.path(), &history.base, &history.commit()).unwrap();
                    let expected: Option<&str> = $code;
                    if let Some(code) = expected {
                        assert_eq!(verdict.outcome, release::Outcome::Rejected, "{edited}");
                        assert_eq!(verdict.violations[0].path, $path);
                        assert_eq!(verdict.violations[0].code, code);
                    } else {
                        assert_eq!(verdict.outcome, release::Outcome::Conforming, "{edited}");
                        assert!(verdict.violations.is_empty());
                    }
                }
            )+
        }
    };
}

policy_cases!(workspace_policy, |edited| edited, |_| CONFIG, "Cargo.toml";
    dotted_toml_selects_members: "workspace.members = ['crates/*'] # valid dotted TOML" => None,
    workspace_is_a_table: "workspace = true" => Some("manifest-change"),
    omitted_members_select_no_bump: "[workspace]" => Some("no-version-bump"),
    member_list_is_an_array: "workspace.members = 'crates/*'" => Some("manifest-change"),
    mixed_members_are_rejected: "workspace.members = ['crates/*', true]" => Some("manifest-change"),
    boolean_members_are_rejected: "workspace.members = [true]" => Some("manifest-change"),
    unresolved_members_are_rejected: "workspace.members = ['crates/missing']" => Some("manifest-change"),
    empty_members_select_no_bump: "workspace.members = []" => Some("no-version-bump"),
);

policy_cases!(release_policy, |_| ROOT, |edited| edited, "release-plz.toml";
    absent_overrides_keep_the_default: "# Defaults" => None,
    empty_overrides_keep_the_default: "package = [] # No overrides" => None,
    native_boolean_sets_the_default: "workspace.release = true" => None,
    quoted_boolean_is_rejected: "workspace.release = 'true'" => Some("manifest-change"),
    override_list_is_an_array: "package = false" => Some("manifest-change"),
    mixed_overrides_are_rejected: "package = [{ name = 'app' }, 1]" => Some("manifest-change"),
    numeric_overrides_are_rejected: "package = [1]" => Some("manifest-change"),
    overrides_require_a_name: "package = [{}]" => Some("manifest-change"),
    empty_override_name_is_rejected: "package = [{ name = '' }]" => Some("manifest-change"),
    override_release_flag_is_a_boolean: "package = [{ name = 'app', release = 1 }]" => Some("manifest-change"),
);

fn rejected(verdict: &release::Verdict, path: &str, code: &str) {
    assert_eq!(verdict.outcome, release::Outcome::Rejected, "{verdict:?}");
    assert_eq!((verdict.violations[0].path.as_str(), verdict.violations[0].code), (path, code), "{verdict:?}");
    assert_eq!(verdict.violations.len(), 1, "{verdict:?}");
}

fn conforming(verdict: &release::Verdict) {
    assert_eq!(verdict.outcome, release::Outcome::Conforming, "{verdict:?}");
    assert!(verdict.violations.is_empty(), "{verdict:?}");
}

/// Runs the binary with exactly `args`, for invocations the fixture's
/// `check` helper cannot express.
fn raw(args: &[&str]) -> (i32, Value) {
    let Output { status, stdout, stderr } = Command::new(biscuit_test_harness::bin_exe!("release-guard"))
        .args(args).output().unwrap();
    assert!(stderr.is_empty(), "{}", String::from_utf8_lossy(&stderr));
    (status.code().unwrap(), serde_json::from_slice(&stdout).unwrap())
}

/// Each case stages the generated release, applies one index-level edit,
/// and commits exactly the index, so modes and links are real Git objects
/// on every host.
macro_rules! tree_edits {
    ($($name:ident: |$history:ident| $edit:block => $path:literal),+ $(,)?) => {
        mod tree_edits {
            use super::*;

            $(
                #[test]
                fn $name() {
                    let $history = History::new(None);
                    $history.git(&["add", "."]);
                    $edit
                    let head = $history.commit_index();
                    rejected(&$history.verdict(&head), $path, "unsupported-path");
                }
            )+
        }
    };
}

tree_edits! {
    deleted_file: |history| { history.git(&["rm", "-q", "crates/app/src/lib.rs"]); } => "crates/app/src/lib.rs",
    added_file: |history| {
        history.write("crates/app/src/extra.rs", "pub fn added() {}\n");
        history.git(&["add", "crates/app/src/extra.rs"]);
    } => "crates/app/src/extra.rs",
    renamed_file: |history| { history.git(&["mv", "crates/app/src/lib.rs", "crates/app/src/moved.rs"]); } => "crates/app/src/lib.rs",
    executable_source: |history| { history.git(&["update-index", "--chmod=+x", "crates/app/src/lib.rs"]); } => "crates/app/src/lib.rs",
    executable_changelog: |history| { history.git(&["update-index", "--chmod=+x", "crates/app/CHANGELOG.md"]); } => "crates/app/CHANGELOG.md",
    linked_source: |history| {
        let blob = history.git(&["rev-parse", "HEAD:crates/app/src/lib.rs"]);
        history.git(&["update-index", "--cacheinfo", &format!("120000,{blob},crates/app/src/lib.rs")]);
    } => "crates/app/src/lib.rs",
    linked_changelog: |history| {
        let blob = history.git(&["rev-parse", ":crates/app/CHANGELOG.md"]);
        history.git(&["update-index", "--cacheinfo", &format!("120000,{blob},crates/app/CHANGELOG.md")]);
    } => "crates/app/CHANGELOG.md",
}

#[test]
fn checkout_line_endings_do_not_change_the_verdict() {
    let history = History::new(None);
    let head = history.commit();
    let lf = history.check(&head);
    assert_eq!(lf.0, 0, "{}", lf.1);
    history.write(".git/info/attributes", "* text eol=crlf\n");
    for path in ["Cargo.lock", "crates/app/CHANGELOG.md", "crates/app/Cargo.toml"] {
        fs::remove_file(history.dir.path().join(path)).unwrap();
    }
    history.git(&["checkout", "--", "."]);
    let checked_out = fs::read_to_string(history.dir.path().join("crates/app/Cargo.toml")).unwrap();
    assert!(checked_out.contains("\r\n"), "the fixture must check out CRLF line endings");
    assert_eq!(history.check(&head), lf);
}

#[test]
fn unreadable_object_is_an_error_that_names_the_commits() {
    let history = History::new(None);
    let head = history.commit();
    let blob = history.git(&["rev-parse", &format!("{head}:crates/app/CHANGELOG.md")]);
    let object = history.dir.path().join(".git/objects").join(&blob[..2]).join(&blob[2..]);
    let mut permissions = fs::metadata(&object).unwrap().permissions();
    // Git writes loose objects read-only, and Windows refuses to delete a read-only file.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&object, permissions).unwrap();
    fs::remove_file(&object).unwrap();
    let (status, verdict) = history.check(&head);
    assert_eq!(status, 2, "{verdict}");
    assert_eq!(verdict["outcome"], "error");
    assert_eq!(verdict["base"], history.base);
    assert_eq!(verdict["head"], head);
    assert_eq!(verdict["violations"][0]["path"], "crates/app/CHANGELOG.md");
    assert_eq!(verdict["violations"][0]["code"], "object-unavailable");
}

#[test]
fn malformed_invocations_are_errors_without_a_verdict() {
    let history = History::new(None);
    let head = history.commit();
    let repo = history.dir.path().to_str().unwrap();
    let missing = history.dir.path().join("missing");
    let missing = missing.to_str().unwrap();
    let base = history.base.as_str();
    let cases: [(&[&str], &str); 6] = [
        (&[], "invalid-input"),
        (&["verify", "--repo", repo, "--base", base, "--head", &head], "invalid-input"),
        (&["check", "--repo", repo, "--base", base], "invalid-input"),
        (&["check", "--repo", repo, "--base", base, "--base", &head], "invalid-input"),
        (&["check", "--repo", repo, "--base", base, "--head", base], "invalid-input"),
        (&["check", "--repo", missing, "--base", base, "--head", &head], "object-unavailable"),
    ];
    for (args, code) in cases {
        let (status, verdict) = raw(args);
        assert_eq!(status, 2, "{args:?}: {verdict}");
        assert_eq!(verdict["outcome"], "error", "{args:?}");
        assert_eq!(verdict["violations"][0]["code"], code, "{args:?}: {verdict}");
        assert!(verdict.get("packages").is_none(), "{args:?}: an error carries no verdict");
    }
}

#[test]
fn a_release_branch_name_is_not_evidence() {
    let history = History::new(None);
    history.write("crates/app/src/lib.rs", "pub fn unreviewed() {}\n");
    let head = history.commit();
    history.git(&["branch", "release-plz-0123456789", &head]);
    let (status, verdict) = history.check("release-plz-0123456789");
    assert_eq!(status, 2, "{verdict}");
    assert_eq!(verdict["violations"][0]["code"], "invalid-input");
    let (status, verdict) = history.check(&head);
    assert_eq!(status, 1, "{verdict}");
    assert_eq!(verdict["violations"][0]["path"], "crates/app/src/lib.rs");
    assert_eq!(verdict["violations"][0]["code"], "unsupported-path");
}

#[test]
fn author_version_override_moves_requirements_lockfile_and_heading_together() {
    let history = History::new(None);
    history.write("crates/app/Cargo.toml", &APP.replace("0.1.0", "0.2.0"));
    history.write("crates/consumer/Cargo.toml", &CONSUMER.replace("=0.1.0", "=0.2.0"));
    history.write("Cargo.lock", &LOCK.replace("0.1.0", "0.2.0"));
    history.write("crates/app/CHANGELOG.md", &NEW_NOTES.replace("0.1.1", "0.2.0"));
    let verdict = history.verdict(&history.commit());
    conforming(&verdict);
    assert_eq!(verdict.packages[0].to.to_string(), "0.2.0");
    history.write("crates/app/CHANGELOG.md", NEW_NOTES);
    rejected(&history.verdict(&history.commit()), "crates/app/CHANGELOG.md", "changelog-change");
}

#[test]
fn formatting_inside_a_bumped_manifest_is_part_of_the_release() {
    let history = History::new(None);
    history.write("crates/app/Cargo.toml", "# Reviewed release\n[package]\nname = \"app\"\nversion = \"0.1.1\" # bumped\n");
    conforming(&history.verdict(&history.commit()));
}

#[test]
fn format_only_edit_to_another_manifest_is_an_ordinary_change() {
    let plain = "[package]\nname = 'consumer'\nversion = '1.0.0'\n";
    let reformatted = format!("# Formatting only\n{plain}");
    let history = History::from_spec(Spec { consumer: plain, consumer_head: Some(&reformatted), ..Spec::default() });
    rejected(&history.verdict(&history.commit()), "crates/consumer/Cargo.toml", "manifest-change");
}

#[test]
fn bump_of_a_package_release_config_disables_is_ineligible() {
    let history = History::new(None);
    history.write("crates/consumer/Cargo.toml", &CONSUMER.replace("1.0.0", "1.0.1").replace("=0.1.0", "=0.1.1"));
    history.write("Cargo.lock", &LOCK.replace("0.1.0", "0.1.1").replace("1.0.0", "1.0.1"));
    rejected(&history.verdict(&history.commit()), "crates/consumer/Cargo.toml", "ineligible-package");
}

fn reject_root_edit(path: &str, text: &str) {
    let history = History::new(None);
    history.write(path, text);
    rejected(&history.verdict(&history.commit()), path, "manifest-change");
}

#[test]
fn root_manifest_stays_byte_identical() {
    reject_root_edit("Cargo.toml", &format!("{ROOT}# reviewed\n"));
}

#[test]
fn release_config_stays_byte_identical() {
    reject_root_edit("release-plz.toml", &format!("{CONFIG}# reviewed\n"));
}

#[test]
fn release_without_a_lockfile_is_rejected() {
    let history = History::new(None);
    history.git(&["add", "."]);
    history.git(&["rm", "-q", "--cached", "Cargo.lock"]);
    rejected(&history.verdict(&history.commit_index()), "Cargo.lock", "lockfile-change");
}

#[test]
fn edited_unreleased_notes_are_not_release_content() {
    let old = "# Changelog\n\n## [Unreleased]\n\nPending.\n\n## [0.1.0]\n\nHistory.\n";
    let history = History::new(Some(old));
    let notes = old.replace("## [0.1.0]", "## [0.1.1]\n\nReleased.\n\n## [0.1.0]");
    history.write("crates/app/CHANGELOG.md", &notes.replace("Pending.", "Rewritten."));
    rejected(&history.verdict(&history.commit()), "crates/app/CHANGELOG.md", "changelog-change");
}

const BOTH_ELIGIBLE: &str = "[workspace]\nrelease = true\n";

fn bump_consumer(history: &History, changelog: &str) {
    history.write("crates/consumer/Cargo.toml", &CONSUMER.replace("1.0.0", "1.0.1").replace("=0.1.0", "=0.1.1"));
    history.write("Cargo.lock", &LOCK.replace("0.1.0", "0.1.1").replace("1.0.0", "1.0.1"));
    history.write(changelog, "# Changelog\n\n## [1.0.1]\n\nConsumer notes.\n");
}

#[test]
fn selected_packages_are_reported_in_name_order() {
    let history = History::with_policy(None, ROOT, BOTH_ELIGIBLE);
    bump_consumer(&history, "crates/consumer/CHANGELOG.md");
    let verdict = history.verdict(&history.commit());
    conforming(&verdict);
    let packages: Vec<_> = verdict.packages.iter()
        .map(|package| (package.name.as_str(), package.changelog.as_str(), package.to.to_string())).collect();
    assert_eq!(packages, [
        ("app", "crates/app/CHANGELOG.md", "0.1.1".to_owned()),
        ("consumer", "crates/consumer/CHANGELOG.md", "1.0.1".to_owned()),
    ]);
}

#[test]
fn selected_packages_cannot_share_a_changelog() {
    let config = "[workspace]\nrelease = true\n[[package]]\nname = 'app'\nchangelog_path = 'NOTES.md'\n[[package]]\nname = 'consumer'\nchangelog_path = 'NOTES.md'\n";
    let history = History::with_policy(None, ROOT, config);
    bump_consumer(&history, "NOTES.md");
    rejected(&history.verdict(&history.commit()), "NOTES.md", "changelog-change");
}

const CONSUMER_PATH: &str = "crates/consumer/Cargo.toml";
const INHERITED_ROOT: &str = "[workspace]\nresolver = '2'\nmembers = ['crates/*']\n[workspace.dependencies]\napp = { path = 'crates/app', version = '=0.1.0' }\n";
const INHERITS: &str = "[package]\nname = 'consumer'\nversion = '1.0.0'\n[dependencies]\napp = { workspace = true }\n";

/// One shape of the consumer's manifest per case, with the app bump held
/// fixed. `None` for the head keeps the consumer's bytes unchanged.
macro_rules! consumer_cases {
    ($($name:ident: $root:expr, $base:expr, $head:expr => $path:expr, $code:expr);+ $(;)?) => {
        mod consumer_shapes {
            use super::*;

            $(
                #[test]
                fn $name() {
                    let base: String = $base.into();
                    let head: Option<String> = $head;
                    let history = History::from_spec(Spec {
                        root: $root, consumer: &base,
                        consumer_head: Some(head.as_deref().unwrap_or(&base)),
                        ..Spec::default()
                    });
                    let verdict = history.verdict(&history.commit());
                    let expected: Option<&str> = $code;
                    match expected {
                        Some(code) => rejected(&verdict, $path, code),
                        None => conforming(&verdict),
                    }
                }
            )+
        }
    };
}

fn consumer(tail: &str) -> String {
    format!("[package]\nname = 'consumer'\nversion = '1.0.0'\n{tail}")
}

consumer_cases! {
    renamed_target_dev_requirement_follows_the_bump: ROOT, CONSUMER, Some(CONSUMER.replace("=0.1.0", "=0.1.1")) => CONSUMER_PATH, None;
    admitting_requirement_may_stay: ROOT, consumer("[dependencies]\napp = { path = '../app', version = '0.1' }\n"), None => CONSUMER_PATH, None;
    registry_dependency_is_untouched: ROOT, consumer("[dependencies]\nserde = '1'\n"), None => CONSUMER_PATH, None;
    build_requirement_excluding_the_bump: ROOT, consumer("[build-dependencies]\napp = { path = '../app', version = '=0.1.0' }\n"), None => CONSUMER_PATH, Some("dependency-requirement");
    dev_requirement_excluding_the_bump: ROOT, consumer("[dev-dependencies]\napp = { path = '../app', version = '<0.1.1' }\n"), None => CONSUMER_PATH, Some("dependency-requirement");
    removed_requirement: ROOT, consumer("[dependencies]\napp = { path = '../app', version = '=0.1.0' }\n"),
        Some(consumer("[dependencies]\napp = { path = '../app' }\n")) => CONSUMER_PATH, Some("dependency-requirement");
    path_only_stays_path_only: ROOT, consumer("[dependencies]\napp = { path = '../app' }\n"),
        Some(consumer("[dependencies]\napp = { path = '../app', version = '0.1.1' }\n")) => CONSUMER_PATH, Some("manifest-change");
    other_dependency_attribute_changed: ROOT, consumer("[dependencies]\napp = { path = '../app', version = '=0.1.0' }\n"),
        Some(consumer("[dependencies]\napp = { path = '../app', version = '=0.1.1', features = ['extra'] }\n")) => CONSUMER_PATH, Some("manifest-change");
    unrelated_package_field_changed: ROOT, consumer(""), Some(consumer("edition = '2024'\n")) => CONSUMER_PATH, Some("manifest-change");
    dependency_table_is_not_a_table: ROOT, format!("dependencies = 1\n{}", consumer("")), None => CONSUMER_PATH, Some("manifest-change");
    dependency_is_not_a_string_or_table: ROOT, consumer("[dependencies]\napp = 1\n"), None => CONSUMER_PATH, Some("manifest-change");
    dependency_path_is_not_a_string: ROOT, consumer("[dependencies]\napp = { path = 1 }\n"), None => CONSUMER_PATH, Some("manifest-change");
    requirement_is_not_a_string: ROOT, consumer("[dependencies]\napp = { path = '../app', version = 1 }\n"), None => CONSUMER_PATH, Some("manifest-change");
    requirement_is_empty: ROOT, consumer("[dependencies]\napp = { path = '../app', version = '' }\n"), None => CONSUMER_PATH, Some("manifest-change");
    requirement_is_unparseable: ROOT, consumer("[dependencies]\napp = { path = '../app', version = 'newest' }\n"), None => CONSUMER_PATH, Some("dependency-requirement");
    rename_names_another_package: ROOT, consumer("[dependencies]\napp = { package = 'other', path = '../app' }\n"), None => CONSUMER_PATH, Some("manifest-change");
    package_name_is_missing: ROOT, "[package]\nversion = '1.0.0'\n", None => CONSUMER_PATH, Some("manifest-change");
    package_name_is_not_a_string: ROOT, "[package]\nname = 1\nversion = '1.0.0'\n", None => CONSUMER_PATH, Some("manifest-change");
    package_version_is_missing: ROOT, "[package]\nname = 'consumer'\n", None => CONSUMER_PATH, Some("invalid-version");
    package_version_is_not_a_string: ROOT, "[package]\nname = 'consumer'\nversion = 1\n", None => CONSUMER_PATH, Some("invalid-version");
    duplicate_key: ROOT, consumer("[dependencies]\nserde = '1'\nserde = '1'\n"), None => CONSUMER_PATH, Some("manifest-change");
    trailing_garbage: ROOT, consumer("[[[\n"), None => CONSUMER_PATH, Some("manifest-change");
    inherited_requirement_admits_the_bump: &INHERITED_ROOT.replace("=0.1.0", "0.1"), INHERITS, None => "Cargo.toml", None;
    inherited_requirement_needs_an_ordinary_root_change: INHERITED_ROOT, INHERITS, None => "Cargo.toml", Some("dependency-requirement");
}
