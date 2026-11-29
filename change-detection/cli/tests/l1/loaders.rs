//! Loader wiring through the `change` binary: one valid fixture and one
//! representative invalid case per loader, with location and redaction.
//!
//! Each test commits a control fixture, edits one file in the worktree,
//! and runs `change --json` and `change repo --plain`. The diagnostic must
//! be located in both outputs, no fixture value (every one contains
//! `SENTINEL`) may reach stdout or stderr, and nothing in the repository,
//! its index or refs may change.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A `change` command in `dir` that reads nothing from the host's Git
/// setup (the helpers below mirror `cli.rs`).
fn change(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("change"));
    hermetic(&mut command, dir);
    command.args(args);
    command
}

fn hermetic(command: &mut Command, dir: &Path) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let home = dir.parent().unwrap_or(dir).join(".home");
    std::fs::create_dir_all(&home).expect("create the private home");
    command
        .current_dir(dir)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join("gitconfig"))
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap_or(dir))
        .env("NO_COLOR", "1")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("OUTPUT_COLUMNS");
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8 output")
}

/// A repository with `files` committed as the control.
struct Fixture {
    _root: tempfile::TempDir,
    work: PathBuf,
}

impl Fixture {
    fn new(files: &[(&str, &str)]) -> Self {
        let root = tempfile::tempdir().expect("temp dir");
        let work = root.path().join("work");
        std::fs::create_dir(&work).expect("work dir");
        let fixture = Self { _root: root, work };
        for (path, content) in files {
            fixture.write(path, content);
        }
        fixture.git(&["init", "--quiet"]);
        fixture.git(&["add", "-A"]);
        fixture.git(&["commit", "--quiet", "--no-verify", "-m", "control"]);
        fixture
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.work.join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        std::fs::write(path, content).expect("write fixture");
    }

    fn git(&self, args: &[&str]) {
        let mut command = Command::new("git");
        hermetic(&mut command, &self.work);
        let output = command
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main", "-c", "core.autocrlf=false"])
            .args(args)
            .output()
            .expect("spawn git");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    }

    /// Every file under the worktree, `.git` (index, refs, objects)
    /// included, by relative path.
    fn snapshot(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn walk(dir: &Path, root: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for entry in std::fs::read_dir(dir).expect("read dir") {
                let path = entry.expect("entry").path();
                if path.is_dir() {
                    walk(&path, root, out);
                } else {
                    out.insert(path.strip_prefix(root).expect("relative").to_path_buf(), std::fs::read(&path).expect("read"));
                }
            }
        }
        let mut out = BTreeMap::new();
        walk(&self.work, &self.work, &mut out);
        out
    }

    /// Run `--json` and `repo --plain`, asserting that neither changed the
    /// repository nor leaked a sentinel. Returns the parsed report and the
    /// plain output.
    fn run(&self) -> (serde_json::Value, Output) {
        let before = self.snapshot();
        let json = change(&self.work, &["--json"]).output().expect("spawn change");
        let plain = change(&self.work, &["repo", "--plain"]).output().expect("spawn change");
        assert_eq!(before, self.snapshot(), "`change` modified the repository, its index or refs");
        for (mode, output) in [("--json", &json), ("--plain", &plain)] {
            for (stream, bytes) in [("stdout", &output.stdout), ("stderr", &output.stderr)] {
                assert!(!text(bytes).contains("SENTINEL"), "{mode} {stream} leaked a value: {}", text(bytes));
            }
        }
        assert_eq!(text(&json.stderr), "", "JSON mode keeps stderr empty");
        let report: serde_json::Value = serde_json::from_slice(&json.stdout).expect("one JSON report");
        // A malformed input is a limit, never a failed comparison.
        assert_eq!((report["outcome"].as_str(), json.status.code()), (Some("completed"), Some(0)), "{report:#}");
        assert_eq!(plain.status.code(), Some(0), "{}", text(&plain.stderr));
        (report, plain)
    }
}

/// The edit is diagnosed as `code` at `path:line` in both formats, and the
/// file's row is kept.
fn invalid_case(files: &[(&str, &str)], path: &str, edit: &str, code: &str, line: u64) {
    let fixture = Fixture::new(files);
    fixture.write(path, edit);
    let (report, plain) = fixture.run();

    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == code && diagnostic["path"]["utf8"] == path)
        .unwrap_or_else(|| panic!("no {code} on {path}: {report:#}"));
    assert_eq!(diagnostic["location"]["start"]["line"], line, "{report:#}");
    let column = diagnostic["location"]["start"]["column"].as_u64().expect("column");
    let rows = report["files"].as_array().expect("files");
    assert!(rows.iter().any(|row| row["new_path"]["utf8"] == path), "the row is kept: {report:#}");

    let stderr = text(&plain.stderr);
    assert!(stderr.contains(&format!("[{code}]")), "{stderr}");
    assert!(stderr.contains(&format!("{path}:{line}:{column}")), "{stderr}");
    assert!(text(&plain.stdout).contains(&format!("modified {path}")), "{}", text(&plain.stdout));
}

const MANIFEST: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[package.metadata]\nnote = \"SENTINEL-MANIFEST\"\n";

fn control() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "pub fn app() {}\n"),
        ("conf.toml", "name = \"SENTINEL-TOML\"\n"),
        ("conf.json", "{\"name\": \"SENTINEL-JSON\"}\n"),
        ("conf.yaml", "name: SENTINEL-YAML\n"),
        ("docs/guide.md", "---\ntitle: SENTINEL-DOC\nblast_radius:\n  - conf.toml\n---\n\n# Guide\n"),
    ]
}

#[test]
fn loaders_positive_fixture_reports_structure_without_values() {
    let fixture = Fixture::new(&control());
    fixture.write("conf.toml", "name = \"SENTINEL-TOML-2\"\n");
    fixture.write("conf.json", "{\"name\": \"SENTINEL-JSON-2\", \"n\": 1}\n");
    fixture.write("conf.yaml", "name: SENTINEL-YAML-2\n");
    fixture.write("docs/guide.md", "---\ntitle: SENTINEL-DOC-2\nblast_radius:\n  - conf.toml\n---\n\n# Guide\n");
    fixture.write("Cargo.toml", &MANIFEST.replace("SENTINEL-MANIFEST", "SENTINEL-MANIFEST-2"));
    let (report, plain) = fixture.run();
    assert_eq!(report["diagnostics"], serde_json::json!([]), "{report:#}");
    let analyses: Vec<(&str, &str)> = report["files"]
        .as_array()
        .expect("files")
        .iter()
        .map(|row| (row["new_path"]["utf8"].as_str().unwrap(), row["analysis"].as_str().unwrap()))
        .collect();
    assert_eq!(
        analyses,
        vec![
            ("Cargo.toml", "toml"),
            ("conf.json", "json"),
            ("conf.toml", "toml"),
            ("conf.yaml", "yaml"),
            ("docs/guide.md", "markdown_frontmatter"),
        ]
    );
    let documented = report["relationships"].as_array().expect("relationships").iter().any(|rel| {
        rel["origin"] == "documentation_declared" && rel["side"] == "new" && rel["from"]["path"]["utf8"] == "conf.toml"
    });
    assert!(documented, "{report:#}");
    assert_eq!(text(&plain.stderr), "", "a report without diagnostics writes nothing to stderr");
}

#[test]
fn loaders_toml_duplicate_key_is_located() {
    invalid_case(&control(), "conf.toml", "name = \"SENTINEL-A\"\nname = \"SENTINEL-B\"\n", "duplicate_key", 2);
}

#[test]
fn loaders_json_trailing_tokens_are_located() {
    invalid_case(&control(), "conf.json", "{\"name\": \"SENTINEL-A\"}\n{\"name\": \"SENTINEL-B\"}\n", "trailing_content", 2);
}

#[test]
fn loaders_yaml_tag_is_located() {
    invalid_case(&control(), "conf.yaml", "name: ok\nsecret: !vault SENTINEL-TAGGED\n", "unsupported_tag", 2);
}

#[test]
fn loaders_markdown_frontmatter_duplicate_key_is_located() {
    let doc = "---\ntitle: SENTINEL-A\ntitle: SENTINEL-B\n---\n\n# Guide\n";
    invalid_case(&control(), "docs/guide.md", doc, "duplicate_key", 3);
}

#[test]
fn loaders_cargo_manifest_wrong_type_is_located() {
    let manifest = MANIFEST.replace("name = \"app\"", "name = [\"SENTINEL-NAME\"]");
    invalid_case(&control(), "Cargo.toml", &manifest, "invalid_field", 2);
}

/// A requirement edit is one dependency change; a dependency table Cargo
/// would reject is a located diagnostic and a Cargo limit, and its
/// declarations are not counted as removed.
#[test]
fn loaders_cargo_unreadable_dependency_table_is_no_dependency_change() {
    const DEPS: &str = "dependencies = { serde = \"1\" }\n\n[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let files = [("Cargo.toml", DEPS), ("src/lib.rs", "pub fn app() {}\n")];
    let cases = [
        ("dependencies = { serde = \"2\" }", 1, None),
        ("dependencies = 123", 0, Some("structured_comparison_unavailable")),
    ];
    for (edit, count, limit) in cases {
        let fixture = Fixture::new(&files);
        fixture.write("Cargo.toml", &DEPS.replace("dependencies = { serde = \"1\" }", edit));
        let (report, plain) = fixture.run();
        let changes = report["dependency_changes"].as_array().expect("dependency changes");
        assert_eq!(changes.len(), count, "{edit}: {report:#}");
        let cargo_limits: Vec<&str> = report["limits"]
            .as_array()
            .expect("limits")
            .iter()
            .filter(|limit| limit["analysis"] == "cargo")
            .map(|limit| limit["code"].as_str().expect("code"))
            .collect();
        assert_eq!(cargo_limits, limit.into_iter().collect::<Vec<_>>(), "{edit}: {report:#}");
        let stdout = text(&plain.stdout);
        assert_eq!(stdout.contains("dependency change"), count == 1, "{edit}: {stdout}");
        assert_eq!(stdout.contains("1 dependency change"), count == 1, "{edit}: {stdout}");
    }
}

/// An inherited source conflict reports one diagnostic on the workspace
/// manifest's actual field and span in both JSON and plain stderr, never the
/// member's byte offset clamped to EOF.
#[test]
fn loaders_cargo_inherited_source_conflict_reports_workspace_location_once() {
    let base_root = "\
[workspace]
members = [\"member\"]

[workspace.dependencies]
pkg = { git = \"https://example.com/repo.git\" }
";
    let member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2021\"
# padding 1
# padding 2
# padding 3
# padding 4
# padding 5
# padding 6

[dependencies]
pkg = { workspace = true }
";
    let fixture = Fixture::new(&[
        ("Cargo.toml", base_root),
        ("member/Cargo.toml", member),
        ("member/src/lib.rs", "pub fn m() {}\n"),
    ]);
    let conflict_root = base_root.replace(
        "pkg = { git = \"https://example.com/repo.git\" }",
        "pkg = { path = \"member\", git = \"https://example.com/repo.git\" }",
    );
    fixture.write("Cargo.toml", &conflict_root);

    let (report, plain) = fixture.run();
    let invalid: Vec<&serde_json::Value> = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|d| d["code"] == "invalid_field")
        .collect();
    assert_eq!(invalid.len(), 1, "conflict should collapse to one diagnostic: {report:#}");
    assert_eq!(invalid[0]["side"], "new");
    assert_eq!(invalid[0]["path"]["utf8"], "Cargo.toml");
    assert_eq!(invalid[0]["field"], serde_json::json!(["workspace", "dependencies", "pkg", "path"]));
    assert_eq!(invalid[0]["location"]["start"]["line"], 5);
    let column = invalid[0]["location"]["start"]["column"].as_u64().expect("column");

    let stderr = text(&plain.stderr);
    let expected_loc = format!("Cargo.toml:5:{column}");
    assert_eq!(stderr.matches(&expected_loc).count(), 1, "{stderr}");
    assert!(!stderr.contains("Cargo.toml:6:"), "must not clamp member offset to root EOF: {stderr}");
}
