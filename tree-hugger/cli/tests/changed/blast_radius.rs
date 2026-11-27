//! `hug blast-radius`: the listing, `--json`, `--jsonl` and `--count`
//! reports, argument and request failures with their exit codes, partial
//! reports with file errors, and byte-identical output across worker
//! counts and cache states.

use serde_json::Value;

use crate::{Repo, json_of, run_hug_env};

const CARGO: &str = "[package]\nname = \"demo\"\n";

const PARSE: &str = "\
pub fn parse(text: &str) -> usize {
    text.len()
}

pub fn run() {
    parse(\"x\");
}
";

const CLI: &str = "use crate::parse::parse;\n\npub fn main() {\n    parse(\"y\");\n}\n";

fn parse_package() -> Repo {
    Repo::committed(&[("Cargo.toml", CARGO), ("src/parse.rs", PARSE), ("src/cli.rs", CLI)])
}

fn edit_signature(repo: &Repo) {
    repo.write("src/parse.rs", &PARSE.replace("text: &str)", "text: &str, strict: bool)"));
}

fn head_id(repo: &Repo) -> String {
    let git = git2::Repository::open(repo.dir.path()).unwrap();
    git.head().unwrap().peel_to_commit().unwrap().id().to_string()
}

/// `(entry, change, name)` of every change of a `--json` report.
fn entries(report: &Value) -> Vec<(String, String, String)> {
    report["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .map(|change| {
            let text = |key: &str| change[key].as_str().unwrap_or_default().to_string();
            let name = if change["entry"] == "file_level" { text("current_path") } else { text("name") };
            (text("entry"), text("change"), name)
        })
        .collect()
}

#[test]
fn an_empty_comparison_is_reported_in_every_mode() {
    let repo = parse_package();
    let text = repo.stdout(&["blast-radius", "--plain"]);
    let short = &head_id(&repo)[..7];
    assert_eq!(
        text,
        format!(
            "Base: HEAD at {short}\n\
             Scope: package demo (.); references from other packages are not searched.\n\
             \n(no changes)\n\
             \n0 changes (0 declarations, 0 file-level).\n"
        )
    );
    let report = repo.json(&["blast-radius", "--json"]);
    assert_eq!(report["changes"], Value::Array(Vec::new()));
    assert_eq!(report["coverage"]["dependents_searched"], false);
    assert_eq!(repo.stdout(&["blast-radius", "--jsonl"]), "");
    assert_eq!(repo.stdout(&["blast-radius", "--count"]), "0\n");
}

#[test]
fn the_listing_shows_the_base_scope_tiers_evidence_and_a_summary() {
    let repo = parse_package();
    edit_signature(&repo);
    let text = repo.stdout(&["blast-radius", "--plain"]);
    let short = &head_id(&repo)[..7];
    assert_eq!(
        text,
        format!(
            "Base: HEAD at {short}\n\
             Scope: package demo (.); references from other packages are not searched.\n\
             \n\
             Modified (signature)\n\
             \x20 public function parse(text: &str, strict: bool) -> usize  src/parse.rs:1:1\n\
             \x20   established\n\
             \x20     - src/parse.rs#run 5:1 — Call parse 6:5\n\
             \x20   name_only\n\
             \x20     - src/cli.rs#main 3:1 — Call parse 4:5\n\
             \n\
             1 change (1 declaration, 0 file-level); 2 dependents listed, 2 files searched.\n"
        )
    );
}

#[test]
fn json_carries_versions_full_ids_both_sides_and_errors_last() {
    let repo = parse_package();
    edit_signature(&repo);
    let output = repo.hug(&["blast-radius", "--json"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.ends_with(",\"errors\":[]}\n"), "{stdout}");
    let report = json_of(&stdout);
    assert_eq!(report["report_schema_version"], 1);
    assert_eq!(report["base"]["commit_id"], head_id(&repo));
    assert_eq!(report["base"]["requested"], "head");
    assert_eq!(report["scope"], serde_json::json!({"kind": "package", "name": "demo", "path": "."}));
    let change = &report["changes"][0];
    assert_eq!((change["entry"].as_str(), change["change"].as_str()), (Some("symbol"), Some("modified")));
    assert_eq!(change["classes"], serde_json::json!(["signature"]));
    assert_eq!(change["base"]["path"], "src/parse.rs");
    assert_eq!(change["current"]["path"], "src/parse.rs");
    assert_eq!(change["record"]["identity"]["qualified_name"], "src/parse.rs#parse");
    assert_eq!(change["coverage"]["dependents_searched"], true);
    assert_eq!(change["coverage"]["name_only_counts"], serde_json::json!({"occurrences": 1, "files": 1}));
    // Rust has a package resolver; this package has no crate root, so the
    // `cli.rs` use stays name-only with its own limit.
    assert_eq!(change["coverage"]["limits"], serde_json::json!([]));
    let tiers: Vec<(&str, &str)> = change["dependents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dependent| (dependent["tier"].as_str().unwrap(), dependent["file"].as_str().unwrap()))
        .collect();
    assert_eq!(tiers, [("established", "src/parse.rs"), ("name_only", "src/cli.rs")]);

    let lines = repo.stdout(&["blast-radius", "--jsonl"]);
    let lines: Vec<Value> = lines.lines().map(json_of).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["base"], report["base"]);
    assert_eq!(lines[0]["scope"], report["scope"]);
    assert_eq!(lines[0]["change"], report["changes"][0]);
}

/// A formatting-only edit is reported only on request, never searched, and
/// `--class formatting` selects it.
#[test]
fn formatting_entries_are_listed_without_dependents() {
    let repo = parse_package();
    repo.write("src/parse.rs", &PARSE.replace("    text.len()", "        text.len()"));
    assert_eq!(repo.stdout(&["blast-radius", "--count"]), "0\n");
    let text = repo.stdout(&["blast-radius", "--plain", "--include", "formatting-changes"]);
    assert!(text.contains("Modified (formatting)\n"), "{text}");
    assert!(text.contains("(formatting only; dependents not searched)"), "{text}");
    let report = repo.json(&["blast-radius", "--json", "--include", "formatting-changes", "--class", "formatting"]);
    assert_eq!(entries(&report), [("symbol".into(), "modified".into(), "parse".into())]);
    assert_eq!(report["changes"][0]["coverage"]["dependents_searched"], false);
    assert!(report["changes"][0]["coverage"].get("name_only_counts").is_none());
}

/// A removed declaration is matched by its base path and record.
#[test]
fn base_side_file_and_kind_filters_select_a_removal() {
    let repo = parse_package();
    std::fs::remove_file(repo.dir.path().join("src/parse.rs")).unwrap();
    let report = repo.json(&["blast-radius", "--json", "--kind", "function", "src/parse.rs"]);
    assert_eq!(
        entries(&report),
        [("symbol".into(), "removed".into(), "parse".into()), ("symbol".into(), "removed".into(), "run".into())]
    );
    assert_eq!(report["changes"][0]["base"]["path"], "src/parse.rs");
    assert_eq!(report["changes"][0]["current"], Value::Null);
    let types = repo.json(&["blast-radius", "--json", "--kind", "type", "src/parse.rs"]);
    assert_eq!(types["changes"], Value::Array(Vec::new()));
}

/// One count covers symbol and file-level entries; a change filter drops
/// the file-level one.
#[test]
fn count_counts_symbol_and_file_level_entries() {
    let repo = parse_package();
    repo.write("src/parse.rs", &("use std::fmt;\n\n".to_string() + &PARSE.replace("text.len()", "text.len() + 1")));
    assert_eq!(repo.stdout(&["blast-radius", "--count"]), "2\n");
    assert_eq!(repo.stdout(&["blast-radius", "--count", "--no-dependents"]), "2\n");
    assert_eq!(repo.stdout(&["blast-radius", "--count", "--change", "modified"]), "1\n");
    let report = repo.json(&["blast-radius", "--json", "--no-dependents"]);
    assert_eq!(
        entries(&report),
        [("symbol".into(), "modified".into(), "parse".into()), ("file_level".into(), String::new(), "src/parse.rs".into())]
    );
}

#[test]
fn a_source_error_keeps_the_other_changes_and_exits_one() {
    let repo = parse_package();
    edit_signature(&repo);
    std::fs::write(repo.dir.path().join("src/cli.rs"), [0x66, 0x6e, 0x20, 0xe9]).unwrap();
    let output = repo.hug(&["blast-radius", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    // `errors` is the envelope's last key, after every change.
    let errors_at = stdout.rfind(",\"errors\":[{").expect("an errors array");
    assert!(errors_at > stdout.find("\"changes\":").unwrap() && stdout[errors_at..].ends_with("}]}\n"), "{stdout}");
    let report = json_of(&stdout);
    assert_eq!(entries(&report), [("symbol".into(), "modified".into(), "parse".into())]);
    let errors = report["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1);
    assert_eq!((errors[0]["file"].as_str(), errors[0]["kind"].as_str()), (Some("src/cli.rs"), Some("current_unanalyzable")));

    let lines = repo.hug(&["blast-radius", "--jsonl"]);
    assert_eq!(lines.status.code(), Some(1));
    assert_eq!(String::from_utf8(lines.stdout).unwrap().lines().count(), 1);
    assert!(String::from_utf8_lossy(&lines.stderr).contains("src/cli.rs (current_unanalyzable)"));
}

#[test]
fn a_git_failure_writes_nothing_to_stdout() {
    let repo = parse_package();
    edit_signature(&repo);
    let output = repo.hug(&["blast-radius", "--json", "--base", "nope"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--base=nope failed"), "{stderr}");

    let outside = tempfile::tempdir().unwrap();
    let output = repo.hug_in(outside.path(), &["blast-radius"]);
    if git2::Repository::discover(outside.path()).is_err() {
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("blast-radius needs a git repository"));
    }
}

/// Argument errors exit 2 before any repository is discovered: these run
/// outside a repository, where discovery would fail with 1.
#[test]
fn argument_errors_exit_two_before_discovery() {
    let repo = parse_package();
    let outside = tempfile::tempdir().unwrap();
    for args in [
        &["blast-radius", "--json-full"][..],
        &["blast-radius", "--json", "--jsonl"],
        &["blast-radius", "--jsonl", "--count"],
        &["blast-radius", "--class", "formatting"],
        &["blast-radius", "--include", "name-only", "--count"],
        &["blast-radius", "--include", "name-only", "--no-dependents"],
        &["blast-radius", "--depth", "2", "--count"],
        &["blast-radius", "--depth", "2", "--no-dependents"],
        &["blast-radius", "--depth", "0"],
        &["blast-radius", "--depth", "-1"],
        &["blast-radius", "--depth", "two"],
        &["blast-radius", "--base="],
    ] {
        let output = repo.hug_in(outside.path(), args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
        assert!(output.stdout.is_empty(), "{args:?}");
    }
}

/// The strict manifest loaders decide the scope: a valid manifest names
/// it, a malformed one is a located failure with nothing written.
#[test]
fn a_malformed_package_manifest_is_a_located_request_failure() {
    let repo = parse_package();
    edit_signature(&repo);
    assert_eq!(repo.json(&["blast-radius", "--json"])["scope"]["name"], "demo");

    repo.write("Cargo.toml", "[package]\nname = 3\n");
    let output = repo.hug(&["blast-radius", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Cargo.toml") && stderr.contains("line 2"), "{stderr}");

    std::fs::remove_file(repo.dir.path().join("Cargo.toml")).unwrap();
    repo.write("package.json", "{\"name\": \"demo\", \"name\": \"again\"}\n");
    let output = repo.hug(&["blast-radius", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("package.json") && stderr.contains("line 1"), "{stderr}");
}

/// One and four workers, cold, warm and uncached: the same bytes.
#[test]
fn reports_are_identical_across_workers_and_cache_states() {
    let repo = parse_package();
    repo.write("tests/parse.rs", "#[test]\nfn parses() {\n    demo::parse::parse(\"z\");\n}\n");
    edit_signature(&repo);
    let run = |workers: &str, args: &[&str]| {
        let output = run_hug_env(repo.temp.path(), repo.dir.path(), args, &[("RAYON_NUM_THREADS", workers)]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    };
    let cold = run("1", &["blast-radius", "--json"]);
    for (workers, args) in [
        ("4", &["blast-radius", "--json"][..]),
        ("1", &["blast-radius", "--json", "--no-cache"]),
        ("4", &["blast-radius", "--json", "--no-cache"]),
    ] {
        assert_eq!(run(workers, args), cold, "{workers} workers, {args:?}");
    }
    let text = run("4", &["blast-radius", "--plain", "--no-cache"]);
    assert_eq!(run("1", &["blast-radius", "--plain"]), text);
}

/// A crate with a root: `cli.rs`'s uses are resolved, a removed function it
/// still imports is a dangling dependent, and `--depth 2` adds the callers
/// of the dependent `main`, two steps away.
#[test]
fn resolved_dangling_and_deeper_dependents_are_listed_and_in_json() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod parse;\npub mod cli;\n"),
        ("src/parse.rs", "pub fn parse(text: &str) -> usize {\n    text.len()\n}\n\npub fn gone() -> u8 {\n    0\n}\n"),
        (
            "src/cli.rs",
            "use crate::parse::{gone, parse};\n\npub fn main() -> usize {\n    parse(\"y\") + gone() as usize\n}\n\n\
             pub fn outer() -> usize {\n    main()\n}\n",
        ),
    ]);
    repo.write("src/parse.rs", "pub fn parse(text: &str, strict: bool) -> usize {\n    text.len()\n}\n");
    let short = &head_id(&repo)[..7];
    let header = format!(
        "Base: HEAD at {short}\n\
         Scope: package demo (.); references from other packages are not searched.\n\
         \n\
         Modified (signature)\n\
         \x20 public function parse(text: &str, strict: bool) -> usize  src/parse.rs:1:1\n\
         \x20   resolved\n\
         \x20     - src/cli.rs#main 3:1 — Call parse 4:5\n"
    );
    assert_eq!(
        repo.stdout(&["blast-radius", "--plain"]),
        format!(
            "{header}\
             \n\
             Removed\n\
             \x20 public function gone() -> u8  src/parse.rs (base 5:1)\n\
             \x20   resolved\n\
             \x20     - src/cli.rs#main 3:1 dangling — Call gone 4:18\n\
             \n\
             2 changes (2 declarations, 0 file-level); 2 dependents listed, 3 files searched.\n"
        )
    );
    assert_eq!(
        repo.stdout(&["blast-radius", "--plain", "--depth", "2"]),
        format!(
            "{header}\
             \x20     - src/cli.rs#outer 7:1 (2 steps) — Call main 8:5\n\
             \n\
             Removed\n\
             \x20 public function gone() -> u8  src/parse.rs (base 5:1)\n\
             \x20   resolved\n\
             \x20     - src/cli.rs#main 3:1 dangling — Call gone 4:18\n\
             \x20     - src/cli.rs#outer 7:1 (2 steps) — Call main 8:5\n\
             \n\
             2 changes (2 declarations, 0 file-level); 4 dependents listed, 3 files searched.\n"
        )
    );

    let report = repo.json(&["blast-radius", "--json", "--depth", "2"]);
    let removed = &report["changes"][1];
    assert_eq!(removed["change"], "removed");
    let main = &removed["dependents"][0];
    assert_eq!((main["tier"].as_str(), main["dangling"].as_bool(), main["distance"].as_u64()), (Some("resolved"), Some(true), Some(1)));
    let route = &main["evidence"][0]["route"];
    assert_eq!(route[0]["kind"], "import", "{route}");
    assert_eq!(route[0]["file"], "src/cli.rs");
    assert_eq!(route[0]["span"]["start"]["line"], 1);
    let outer = &removed["dependents"][1];
    assert_eq!((outer["dangling"].as_bool(), outer["distance"].as_u64()), (Some(false), Some(2)));
    assert!(main["evidence"][0].get("limit").is_none(), "a proven site has no limit");
}

/// Package configuration the resolver cannot use is reported once, located,
/// and the uses that depend on it stay name-only with `unsupported_config`;
/// a relative import in the same file is still proven.
#[test]
fn an_unusable_tsconfig_is_a_located_config_limit() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"app\"}\n"),
        ("tsconfig.json", "{ \"compilerOptions\": { \"baseUrl\": 3 } }\n"),
        ("src/parse.ts", "export function parse(): number {\n  return 0;\n}\n"),
        (
            "src/main.ts",
            "import { parse } from \"./parse\";\nimport { parse as p2 } from \"app/parse\";\n\
             export function main() {\n  return parse() + p2();\n}\n",
        ),
    ]);
    repo.write("src/parse.ts", "export function parse(strict: boolean): number {\n  return 0;\n}\n");
    let text = repo.stdout(&["blast-radius", "--plain"]);
    assert!(
        text.contains(
            "Package configuration limited import resolution; uses depending on it are name_only:\n\
             \x20 - tsconfig.json:1:35 /compilerOptions/baseUrl — must be a nonempty string\n"
        ),
        "{text}"
    );
    let report = repo.json(&["blast-radius", "--json"]);
    assert_eq!(
        report["coverage"]["config_limits"],
        serde_json::json!([{"file": "tsconfig.json", "pointer": "/compilerOptions/baseUrl", "line": 1, "column": 35,
            "reason": "must be a nonempty string"}])
    );
    let sites: Vec<(&str, Option<&str>)> = report["changes"][0]["dependents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|dependent| (dependent["tier"].as_str().unwrap(), dependent["evidence"][0]["limit"].as_str()))
        .collect();
    assert_eq!(sites, [("resolved", None), ("name_only", Some("unsupported_config"))]);
}
