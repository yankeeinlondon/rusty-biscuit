use std::{fs, path::Path, process::{Command, Output}};

use serde_json::Value;

const ROOT: &str = "[workspace]\nresolver = '2'\nmembers = ['crates/*']\n";
const CONFIG: &str = "[workspace]\nrelease = false\n[[package]]\nname = 'app'\nrelease = true\n";
const APP: &str = "[package]\nname = 'app'\nversion = '0.1.0'\n";
const CONSUMER: &str = "[package]\nname = 'consumer'\nversion = '1.0.0'\n[target.'cfg(unix)'.dev-dependencies]\nrenamed = { package = 'app', path = '../app', version = '=0.1.0' }\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = 'app'\nversion = '0.1.0'\n\n[[package]]\nname = 'consumer'\nversion = '1.0.0'\ndependencies = ['app 0.1.0', 'third-party']\n\n[[package]]\nname = 'third-party'\nversion = '1.0.1'\nsource = 'registry+https://example.invalid'\nchecksum = 'unchanged'\n";
const NEW_NOTES: &str = "# Changelog\n\n## [0.1.1] - 2026-11-20\n\nAuthor-edited notes.\n";

struct History {
    dir: tempfile::TempDir,
    base: String,
}

impl History {
    fn new(old_notes: Option<&str>) -> Self {
        Self::with_policy(old_notes, ROOT, CONFIG)
    }

    fn with_policy(old_notes: Option<&str>, root: &str, config: &str) -> Self {
        let mut history = Self { dir: tempfile::tempdir().unwrap(), base: String::new() };
        history.git(&["init", "-q"]);
        history.write("Cargo.toml", root);
        history.write("release-plz.toml", config);
        history.write("Cargo.lock", LOCK);
        history.write("crates/app/Cargo.toml", APP);
        history.write("crates/consumer/Cargo.toml", CONSUMER);
        if let Some(notes) = old_notes {
            history.write("crates/app/CHANGELOG.md", notes);
        }
        history.base = history.commit();
        history.write("crates/app/Cargo.toml", &APP.replace("0.1.0", "0.1.1"));
        history.write("crates/consumer/Cargo.toml", &CONSUMER.replace("0.1.0", "0.1.1"));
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
        self.git(&["commit", "-qm", "fixture"]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn check(&self, head: &str) -> (i32, Value) {
        guard(self.dir.path(), &["check", "--base", &self.base, "--head", head])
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

#[test]
fn rejected_release_has_a_located_reason() {
    let mutations = [
        ("crates/app/src/lib.rs", "pub fn new_behavior() {}", "unsupported-path"),
        ("crates/consumer/Cargo.toml", CONSUMER, "dependency-requirement"),
        ("crates/app/Cargo.toml", "[package]\nname = 'app'\nversion = '0.1.0+rebuild'\n", "invalid-version"),
        ("crates/app/Cargo.toml", "[package]\nname = 'app'\nversion = '0.1.1'\nversion = '0.1.2'\n", "manifest-change"),
        ("crates/app/CHANGELOG.md", "## [0.1.2]\n", "changelog-change"),
    ];
    for (path, text, code) in mutations {
        let history = History::new(None);
        history.write(path, text);
        let (status, verdict) = history.check(&history.commit());
        assert_eq!(status, 1, "{verdict}");
        assert_eq!(verdict["violations"][0]["path"], path);
        assert_eq!(verdict["violations"][0]["code"], code);
    }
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
