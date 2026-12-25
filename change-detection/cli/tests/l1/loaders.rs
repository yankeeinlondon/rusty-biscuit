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
            // `commit` starts maintenance in the background, whose lock file would
            // come and go between two snapshots.
            .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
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

#[test]
fn loaders_module_placement_reports_gated_helper_and_shared_build_test() {
    let manifest = "[package]\nname = 'app'\nedition = '2024'\n[[test]]\nname = 'build_probe'\npath = 'build.rs'\n";
    let old = "fn helper() { 1; }\n#[test]\nfn check() { 1; }\n";
    let new = old.replace("{ 1;", "{ 2;");
    let fixture = Fixture::new(&[
        ("Cargo.toml", manifest),
        ("src/lib.rs", "#[cfg(test)]\nmod support;\n"),
        ("src/support.rs", old),
        ("build.rs", old),
    ]);
    fixture.write("src/support.rs", &new);
    fixture.write("build.rs", &new);
    let (report, plain) = fixture.run();
    let declarations = report["declarations"].as_array().unwrap();
    let helper = declarations.iter().find(|declaration| {
        declaration["new_path"]["utf8"] == "src/support.rs" && declaration["name"] == "helper"
    }).expect("helper in external module");
    assert_eq!(helper["roles"], serde_json::json!(["test"]));
    let tests = report["test_changes"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{report:#}");
    let build_test = tests.iter().find(|test| test["new_path"]["utf8"] == "build.rs").expect("build probe");
    assert_eq!(build_test["targets"], serde_json::json!([{"kind":"test","name":"build_probe"}]));
    assert_eq!(build_test["module_path"], serde_json::json!([]));
    let stdout = text(&plain.stdout);
    assert!(stdout.contains("conditional_compilation in source, both sides: src/support.rs"), "{stdout}");
    assert!(stdout.contains("build_script in source, both sides: build.rs"), "{stdout}");
    assert!(!stdout.contains("target_unknown"), "{stdout}");
    assert!(!stdout.contains("module_path_unknown"), "{stdout}");
}

#[test]
fn loaders_cargo_source_input_reports_eligible_candidate_and_locates_rejected_element() {
    let app = "[package]\nname = 'app'\n[package.metadata.ci.tests]\nsource-inputs = [\n  'engine/src/lib.rs',\n]\n";
    let fixture = Fixture::new(&[
        ("Cargo.toml", "[workspace]\nmembers = ['app', 'engine']\n"),
        ("app/Cargo.toml", app),
        ("engine/Cargo.toml", "[package]\nname = 'engine'\n"),
        ("app/src/lib.rs", "pub fn app() {}\n"),
        ("engine/src/lib.rs", "pub fn engine() {}\n"),
    ]);
    fixture.write("app/Cargo.toml", &app.replace(
        "  'engine/src/lib.rs',\n",
        "  'engine/src/lib.rs',\n  'app/src/lib.rs',\n",
    ));
    fixture.write("app/src/lib.rs", "pub fn app() { 1; }\n");
    fixture.write("engine/src/lib.rs", "pub fn engine() { 1; }\n");
    let (report, plain) = fixture.run();
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(diagnostics.len(), 1, "{report:#}");
    let invalid = &diagnostics[0];
    assert_eq!(invalid["code"], "invalid_element");
    assert_eq!(invalid["path"]["utf8"], "app/Cargo.toml");
    assert_eq!(invalid["field"], serde_json::json!(["package", "metadata", "ci", "tests", "source-inputs"]));
    assert_eq!(invalid["index"], 1);
    assert_eq!(invalid["location"]["start"]["line"], 6);
    assert_eq!(invalid["location"]["start"]["column"], 3);
    let candidates: Vec<_> = report["relationships"].as_array().unwrap().iter()
        .filter(|rel| rel["origin"] == "candidate")
        .map(|rel| (rel["side"].as_str().unwrap(), rel["from"]["path"]["utf8"].as_str().unwrap(), rel["to"]["package"].as_str().unwrap()))
        .collect();
    assert_eq!(candidates, [("old", "engine/src/lib.rs", "app"), ("new", "engine/src/lib.rs", "app")]);
    let stderr = text(&plain.stderr);
    assert!(stderr.contains("[invalid_element], new side: app/Cargo.toml:6:3"), "{stderr}");
    let stdout = text(&plain.stdout);
    assert!(stdout.contains("path engine/src/lib.rs -> package app"), "{stdout}");
    assert!(!stdout.contains("path app/src/lib.rs -> package app"), "{stdout}");
}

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

/// A lone CR ends a line for JSON, YAML, and frontmatter, so plain stderr
/// names the written line (R14-F3.3).
#[test]
fn loaders_lone_cr_diagnostics_are_located_on_their_written_lines() {
    invalid_case(&control(), "conf.json", "{\r  \"name\": \"SENTINEL-A\",\r  \"name\": \"SENTINEL-B\"\r}\r", "duplicate_key", 3);
    invalid_case(&control(), "conf.yaml", "name: ok\rsecret: !vault SENTINEL-TAGGED\r", "unsupported_tag", 2);
    invalid_case(&control(), "docs/guide.md", "---\rtitle: SENTINEL-DOC\rkind: 42\r---\r", "kind_invalid", 3);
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

/// A multiline edition-2024 inherited `default_features = false` reports the
/// authored field and value span (line 7) in both JSON and `--plain` stderr,
/// never the `[dependencies.pkg]` header on line 5 (R5-F4.7).
#[test]
fn loaders_cargo_multiline_inherited_default_features_locates_value_in_json_and_plain() {
    let root = "\
[workspace]
members = [\"member\"]
[workspace.dependencies]
pkg = { git = \"https://example.com/repo.git\" }
";
    let base_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
[dependencies.pkg]
workspace = true
";
    let bad_member = format!("{base_member}default_features = false\n");
    let fixture = Fixture::new(&[
        ("Cargo.toml", root),
        ("member/Cargo.toml", base_member),
        ("member/src/lib.rs", "pub fn m() {}\n"),
    ]);
    fixture.write("member/Cargo.toml", &bad_member);

    let (report, plain) = fixture.run();
    let invalid: Vec<&serde_json::Value> = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|d| d["code"] == "invalid_field")
        .collect();
    assert_eq!(invalid.len(), 1, "{report:#}");
    assert_eq!(invalid[0]["side"], "new");
    assert_eq!(invalid[0]["path"]["utf8"], "member/Cargo.toml");
    assert_eq!(
        invalid[0]["field"],
        serde_json::json!(["dependencies", "pkg", "default_features"])
    );
    assert_eq!(invalid[0]["location"]["start"]["line"], 7);
    assert_eq!(invalid[0]["location"]["start"]["column"], 20);

    let stderr = text(&plain.stderr);
    assert!(stderr.contains("member/Cargo.toml:7:20"), "{stderr}");
    assert!(!stderr.contains("member/Cargo.toml:5:"), "must not point at table header: {stderr}");
}

#[test]
fn loaders_lock_diagnostic_locator_points_to_the_value_in_json_and_plain() {
    let lock = "version = 4\n\n[[package]]\nname = \"regex\"\nversion = \"1.0.0\"\nsource = \"registry+https://example.invalid/index\"\n";
    let fixture = Fixture::new(&[("Cargo.lock", lock)]);
    fixture.write("Cargo.lock", &lock.replace("https://example.invalid/index", "SENTINEL-INVALID-LOCATOR"));

    let (report, plain) = fixture.run();
    let diagnostics = report["diagnostics"].as_array().expect("diagnostics");
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one diagnostic: {report:#}");
    };
    assert_eq!(diagnostic["code"], "locator_omitted");
    assert_eq!(diagnostic["side"], "new");
    assert_eq!(diagnostic["path"]["utf8"], "Cargo.lock");
    assert_eq!(diagnostic["field"], serde_json::json!(["package", "source"]));
    assert_eq!(diagnostic["index"], 0);
    assert_eq!(diagnostic["location"]["start"]["line"], 6);
    assert_eq!(diagnostic["location"]["start"]["column"], 10);

    let stderr = text(&plain.stderr);
    assert!(stderr.contains("[locator_omitted]"), "{stderr}");
    assert!(stderr.contains("Cargo.lock:6:10"), "{stderr}");
    assert!(!stderr.contains("Cargo.lock:3:1"), "{stderr}");
}

#[test]
fn loaders_cargo_target_discovery_reports_rejected_candidate_in_json_and_plain() {
    let manifest = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\nautotests = true\n\n[[test]]\nname = \"explicit\"\npath = \"custom/check.rs\"\n";
    let fixture = Fixture::new(&[
        ("Cargo.toml", manifest),
        ("tests/probe.rs", "fn maybe() {}\n"),
        ("custom/check.rs", "fn checked() {}\n"),
    ]);
    fixture.write("Cargo.toml", &manifest.replace("autotests = true", "autotests = \"SENTINEL-TARGET-FLAG\""));
    fixture.write("tests/probe.rs", "#[test]\nfn maybe() {}\n");
    fixture.write("custom/check.rs", "#[test]\nfn checked() {}\n");

    let (report, plain) = fixture.run();
    let tests = report["test_changes"].as_array().expect("test changes");
    assert_eq!(tests.len(), 2, "{report:#}");
    let conventional = tests.iter().find(|test| test["name"] == "maybe").expect("conventional test candidate");
    assert_eq!(conventional["targets"], serde_json::json!([]), "{report:#}");
    assert!(conventional["module_path"].is_null(), "{report:#}");
    let explicit = tests.iter().find(|test| test["name"] == "checked").expect("explicit test candidate");
    assert_eq!(explicit["targets"], serde_json::json!([{ "kind": "test", "name": "explicit" }]), "{report:#}");
    assert_eq!(explicit["module_path"], serde_json::json!([]), "{report:#}");
    assert!(report["limits"].as_array().expect("limits").iter().any(|limit| {
        limit["code"] == "target_unknown" && limit["side"] == "new" && limit["path"]["utf8"] == "tests/probe.rs"
    }), "{report:#}");
    assert!(report["diagnostics"].as_array().expect("diagnostics").iter().any(|diagnostic| {
        diagnostic["code"] == "invalid_field"
            && diagnostic["side"] == "new"
            && diagnostic["field"] == serde_json::json!(["package", "autotests"])
            && diagnostic["location"]["start"]["line"] == 5
    }), "{report:#}");
    let stdout = text(&plain.stdout);
    let stderr = text(&plain.stderr);
    assert!(stdout.contains("target_unknown") && stdout.contains("tests/probe.rs"), "{stdout}");
    assert!(stderr.contains("Cargo.toml:5:13"), "{stderr}");
}

#[test]
fn test_identities_serialize_each_target_side_and_summarize_both_changes() {
    let path = "custom/check.rs";
    let manifest = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[[test]]\nname = \"before\"\npath = \"custom/check.rs\"\n";
    let fixture = Fixture::new(&[("Cargo.toml", manifest), (path, "#[test]\nfn checks() { 1; }\n")]);
    fixture.write("Cargo.toml", &manifest.replace("\"before\"", "\"after\""));
    fixture.write(path, "#[test]\nfn checks() { 2; }\n");

    let (report, plain) = fixture.run();
    assert_eq!(report["test_changes"], serde_json::json!([
        {
            "new_path": {"utf8": path}, "change": "added", "package": "app",
            "targets": [{"kind": "test", "name": "after"}], "module_path": [], "name": "checks"
        },
        {
            "old_path": {"utf8": path}, "change": "removed", "package": "app",
            "targets": [{"kind": "test", "name": "before"}], "module_path": [], "name": "checks"
        }
    ]), "{report:#}");
    let stdout = text(&plain.stdout);
    assert!(stdout.contains("1 declaration") && stdout.contains("2 test changes"), "{stdout}");
}

#[test]
fn test_identities_context_only_rename_counts_test_changes_without_declaration_edits() {
    let manifest = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    let from = "tests/probe.rs";
    let to = "tests/smoke.rs";
    let fixture = Fixture::new(&[("Cargo.toml", manifest), (from, "#[test]\nfn checks() {}\n")]);
    std::fs::rename(fixture.work.join(from), fixture.work.join(to)).expect("rename integration test");

    let (report, plain) = fixture.run();
    assert_eq!(report["declarations"].as_array().expect("declarations").len(), 1, "{report:#}");
    assert_eq!(report["declarations"][0]["change"], "unchanged", "{report:#}");
    assert_eq!(report["test_changes"].as_array().expect("test changes").len(), 2, "{report:#}");
    assert_eq!(report["test_changes"][0]["targets"], serde_json::json!([{"kind": "test", "name": "smoke"}]), "{report:#}");
    assert_eq!(report["test_changes"][1]["targets"], serde_json::json!([{"kind": "test", "name": "probe"}]), "{report:#}");
    assert!(report["relationships"].as_array().expect("effects").is_empty(), "{report:#}");
    let stdout = text(&plain.stdout);
    assert!(stdout.contains("2 test changes") && !stdout.contains("1 declaration"), "{stdout}");
}

#[test]
fn reexport_alias_edit_reaches_json_and_plain_effects() {
    let fixture = Fixture::new(&[("lib.rs", "pub use dependency::run as before;\n")]);
    fixture.write("lib.rs", "pub use dependency::run as after;\n");
    let (report, plain) = fixture.run();
    let effects: Vec<_> = report["relationships"].as_array().unwrap().iter()
        .filter(|effect| effect["evidence"]["reexport"] == true).collect();
    assert_eq!(effects.len(), 2, "{report:#}");
    for (effect, side, name) in [(effects[0], "old", "before"), (effects[1], "new", "after")] {
        assert_eq!(effect["side"], side);
        assert_eq!(effect["from"]["name"], "dependency::run");
        assert_eq!(effect["to"]["name"], name);
        assert_eq!(effect["evidence"]["confidence"], "unresolved");
        assert_eq!(effect["evidence"]["occurrence"]["start"]["line"], 1);
    }
    let plain = text(&plain.stdout);
    assert!(plain.contains("Effects") && plain.contains("pub use before") && plain.contains("pub use after"), "{plain}");
}

/// A document whose body is larger than the whole-file bound keeps its
/// candidate in both output modes, a body that is not UTF-8 after a closed
/// fence is still read, and frontmatter past the header bound stays a limit
/// located at the document's first line.
#[test]
fn loaders_markdown_body_size_never_hides_a_candidate_in_json_and_plain() {
    const HEADER: &str = "---\nblast_radius:\n  - conf.toml\n---\n";
    let large = format!("{HEADER}{}", "Generated guide text that no frontmatter reader needs.\n".repeat(9 * 1024 * 1024 / 55 + 1));
    let overflow = format!("---\ntitle: {}\nblast_radius: [conf.toml]\n---\n", "x".repeat(1024 * 1024 + 4 * 1024));
    let mut files = control();
    files.push(("docs/large.md", &large));
    files.push(("docs/overflow.md", &overflow));
    let fixture = Fixture::new(&files);
    let mut invalid_body = HEADER.as_bytes().to_vec();
    invalid_body.extend_from_slice(b"# Body \xff\xfe\n");
    std::fs::write(fixture.work.join("docs/binary.md"), invalid_body).expect("write binary body");
    fixture.git(&["add", "docs/binary.md"]);
    fixture.git(&["commit", "--quiet", "--no-verify", "-m", "binary"]);
    fixture.write("conf.toml", "name = \"SENTINEL-TOML-2\"\n");

    let (report, plain) = fixture.run();

    let mut documents: Vec<(&str, &str)> = report["relationships"]
        .as_array()
        .expect("relationships")
        .iter()
        .filter(|rel| rel["origin"] == "documentation_declared")
        .map(|rel| (rel["side"].as_str().unwrap(), rel["to"]["path"]["utf8"].as_str().unwrap()))
        .collect();
    documents.sort();
    assert_eq!(
        documents,
        [
            ("new", "docs/binary.md"),
            ("new", "docs/guide.md"),
            ("new", "docs/large.md"),
            ("old", "docs/binary.md"),
            ("old", "docs/guide.md"),
            ("old", "docs/large.md"),
        ],
        "{report:#}"
    );
    let limits: Vec<(&str, u64, u64)> = report["limits"]
        .as_array()
        .expect("limits")
        .iter()
        .filter(|limit| limit["analysis"] == "documentation")
        .map(|limit| {
            (limit["path"]["utf8"].as_str().unwrap(), limit["location"]["start"]["line"].as_u64().unwrap(), limit["location"]["start"]["column"].as_u64().unwrap())
        })
        .collect();
    assert_eq!(limits, [("docs/overflow.md", 1, 1)], "{report:#}");
    let stdout = text(&plain.stdout);
    for side in ["old", "new"] {
        for document in ["docs/large.md", "docs/binary.md", "docs/guide.md"] {
            let line = stdout.lines().find(|line| line.contains(document) && line.contains(&format!("(documentation_declared, {side}")));
            assert!(line.is_some_and(|line| line.contains("conf.toml")), "{side} {document}: {stdout}");
        }
    }
    assert!(!stdout.contains("docs/overflow.md (documentation_declared"), "{stdout}");
    assert!(stdout.contains("analysis_limit_reached in documentation") && stdout.contains("docs/overflow.md:1:1"), "{stdout}");
}

/// An exact rename from a large guide to a path no analyzer reads in full:
/// the JSON row keeps the Markdown label, and both outputs keep the guide's
/// effect and the size limit on the oversized new path.
#[test]
fn loaders_large_markdown_rename_across_domains_keeps_its_label_in_json_and_plain() {
    const HEADER: &str = "---\nblast_radius:\n  - conf.toml\n---\n";
    let large = format!("{HEADER}{}", "Generated guide text that no frontmatter reader needs.\n".repeat(9 * 1024 * 1024 / 55 + 1));
    let mut files = control();
    files.push(("docs/large.md", &large));
    let fixture = Fixture::new(&files);
    std::fs::rename(fixture.work.join("docs/large.md"), fixture.work.join("docs/large.md.disabled")).expect("move guide");
    fixture.write("conf.toml", "name = \"SENTINEL-TOML-2\"\n");

    let (report, plain) = fixture.run();

    let row = report["files"]
        .as_array()
        .expect("files")
        .iter()
        .find(|row| row["old_path"]["utf8"] == "docs/large.md" && row["new_path"]["utf8"] == "docs/large.md.disabled")
        .unwrap_or_else(|| panic!("rename row: {report:#}"));
    assert_eq!(row["analysis"], "markdown_frontmatter", "{report:#}");
    let limits: Vec<(&str, &str, &str)> = report["limits"]
        .as_array()
        .expect("limits")
        .iter()
        .filter(|limit| limit["code"] == "analysis_limit_reached")
        .map(|limit| (limit["analysis"].as_str().unwrap(), limit["side"].as_str().unwrap(), limit["path"]["utf8"].as_str().unwrap()))
        .collect();
    assert_eq!(limits, [("capture", "new", "docs/large.md.disabled")], "{report:#}");
    let stdout = text(&plain.stdout);
    let effect = stdout.lines().find(|line| line.contains("docs/large.md") && line.contains("(documentation_declared, old"));
    assert!(effect.is_some_and(|line| line.contains("conf.toml")), "{stdout}");
    assert!(stdout.contains("analysis_limit_reached in capture") && stdout.contains("docs/large.md.disabled"), "{stdout}");
}

/// A guide whose lone-CR `---` opener is closed past the header bound is the
/// documentation size limit at the guide in JSON and plain output, and the
/// completed report still exits 0.
#[test]
fn loaders_lone_cr_frontmatter_past_the_header_bound_is_a_limit_in_json_and_plain() {
    let oversized = format!("---\rtitle: {}\rblast_radius: [conf.toml]\r---\r", "x".repeat(1024 * 1024 + 4 * 1024));
    let mut files = control();
    files.push(("docs/cr.md", &oversized));
    let fixture = Fixture::new(&files);
    fixture.write("conf.toml", "name = \"SENTINEL-TOML-2\"\n");

    let (report, plain) = fixture.run();

    let limits: Vec<(&str, &str, u64)> = report["limits"]
        .as_array()
        .expect("limits")
        .iter()
        .filter(|limit| limit["analysis"] == "documentation")
        .map(|limit| (limit["code"].as_str().unwrap(), limit["path"]["utf8"].as_str().unwrap(), limit["location"]["start"]["byte"].as_u64().unwrap()))
        .collect();
    assert_eq!(limits, [("analysis_limit_reached", "docs/cr.md", 0)], "{report:#}");
    let stdout = text(&plain.stdout);
    assert!(stdout.contains("analysis_limit_reached in documentation") && stdout.contains("docs/cr.md"), "{stdout}");
    assert!(!stdout.contains("docs/cr.md (documentation_declared"), "{stdout}");
}

/// A guide whose worktree bytes end halfway through a UTF-8 character in an
/// unclosed fence is `malformed_document` at that character on the new side
/// in JSON and plain output, never the size limit, while the committed side
/// keeps its effect and the completed report exits 0.
#[test]
fn loaders_partial_character_at_end_of_frontmatter_is_malformed_in_json_and_plain() {
    let fixture = Fixture::new(&control());
    let mut guide = b"---\nblast_radius: [conf.toml]\nsummary: ".to_vec();
    let at = guide.len() as u64;
    guide.extend_from_slice(b"\xE2\x80");
    std::fs::write(fixture.work.join("docs/guide.md"), guide).expect("write guide");
    fixture.write("conf.toml", "name = \"SENTINEL-TOML-2\"\n");

    let (report, plain) = fixture.run();

    let malformed: Vec<(&str, u64, u64, u64)> = report["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .filter(|diagnostic| diagnostic["code"] == "malformed_document" && diagnostic["path"]["utf8"] == "docs/guide.md")
        .map(|diagnostic| {
            let start = &diagnostic["location"]["start"];
            (diagnostic["side"].as_str().unwrap(), start["byte"].as_u64().unwrap(), start["line"].as_u64().unwrap(), start["column"].as_u64().unwrap())
        })
        .collect();
    assert_eq!(malformed, [("new", at, 3, 10)], "{report:#}");
    let limited = report["limits"].as_array().expect("limits").iter().any(|limit| limit["path"]["utf8"] == "docs/guide.md");
    assert!(!limited, "{report:#}");
    let stderr = text(&plain.stderr);
    assert!(stderr.contains("[malformed_document]") && stderr.contains("docs/guide.md:3:10"), "{stderr}");
    let stdout = text(&plain.stdout);
    assert!(!stdout.contains("analysis_limit_reached"), "{stdout}");
    let effect = stdout.lines().find(|line| line.contains("docs/guide.md") && line.contains("(documentation_declared, old"));
    assert!(effect.is_some_and(|line| line.contains("conf.toml")), "{stdout}");
}
