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
             \x20   Tests (depth 1)\n\
             \x20     (no tests found)\n\
             \x20     Limits: 1 name_only helper site not followed (follow with --include name-only-test-paths); \
             1 helper at the depth bound not expanded.\n\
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
    assert_eq!(report["report_schema_version"], 2);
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
    assert_eq!(lines[0]["coverage"], report["coverage"]);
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

    // A comment outside every declaration is a file-level entry with no
    // classes: listed by the include alone, omitted by `--class formatting`.
    repo.write("src/parse.rs", &format!("// a note\n{PARSE}"));
    let included = repo.json(&["blast-radius", "--json", "--include", "formatting-changes"]);
    assert_eq!(entries(&included).len(), 1, "{included}");
    assert_eq!(included["changes"][0]["entry"], "file_level", "{included}");
    let classed = repo.json(&["blast-radius", "--json", "--include", "formatting-changes", "--class", "formatting"]);
    assert_eq!(classed["changes"], Value::Array(Vec::new()), "{classed}");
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
        &["blast-radius", "--include", "name-only-test-paths", "--count"],
        &["blast-radius", "--include", "name-only-test-paths", "--no-dependents"],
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

    // A malformed target field decides test placement, so it fails the
    // request at its own location in every mode.
    for (manifest, pointer, line, mode) in [
        ("[[test]]\nname = \"it\"\nharness = \"no\"\n", "/test/0/harness", "line 6", "--json"),
        ("[[bin]]\nname = \"b\"\nrequired-features = [1]\n", "/bin/0/required-features/0", "line 6", "--plain"),
    ] {
        repo.write("Cargo.toml", &format!("{CARGO}\n{manifest}"));
        let output = repo.hug(&["blast-radius", mode]);
        assert_eq!(output.status.code(), Some(1), "{pointer}");
        assert!(output.stdout.is_empty(), "{pointer}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("Cargo.toml") && stderr.contains(pointer) && stderr.contains(line), "{stderr}");
    }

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

/// The reproduction of a cache whose name indexes lost their markers while
/// its analyses stayed sound: the next warm run reports the same bytes and
/// restores every marker, so the run after it can exclude candidates again.
#[test]
fn a_warm_run_restores_deleted_cache_index_markers() {
    use tree_hugger::cache::testing;
    let repo = parse_package();
    edit_signature(&repo);
    let db = crate::db_in(repo.temp.path());
    let run = || {
        let output = repo.hug(&["blast-radius", "--json"]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    };
    let cold = run();
    let markers = |db: &std::path::Path| testing::query_i64(db, "SELECT COUNT(*) FROM projection");
    let written = markers(&db);
    assert!(written > 0);
    testing::execute(&db, "DELETE FROM projection");
    assert_eq!(run(), cold, "the run that finds no marker");
    assert_eq!(markers(&db), written, "every marker is restored");
    assert_eq!(run(), cold);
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
    // No test reaches either change; each searched one says so, with the
    // helper left at the depth bound.
    let no_tests = |depth: u8| {
        format!(
            "\x20   Tests (depth {depth})\n\
             \x20     (no tests found)\n\
             \x20     Limits: 1 helper at the depth bound not expanded.\n"
        )
    };
    assert_eq!(
        repo.stdout(&["blast-radius", "--plain"]),
        format!(
            "{header}\
             {tests}\
             \n\
             Removed\n\
             \x20 public function gone() -> u8  src/parse.rs (base 5:1)\n\
             \x20   resolved\n\
             \x20     - src/cli.rs#main 3:1 dangling — Call gone 4:18\n\
             {tests}\
             \n\
             2 changes (2 declarations, 0 file-level); 2 dependents listed, 3 files searched.\n",
            tests = no_tests(1)
        )
    );
    assert_eq!(
        repo.stdout(&["blast-radius", "--plain", "--depth", "2"]),
        format!(
            "{header}\
             \x20     - src/cli.rs#outer 7:1 (2 steps) — Call main 8:5\n\
             {tests}\
             \n\
             Removed\n\
             \x20 public function gone() -> u8  src/parse.rs (base 5:1)\n\
             \x20   resolved\n\
             \x20     - src/cli.rs#main 3:1 dangling — Call gone 4:18\n\
             \x20     - src/cli.rs#outer 7:1 (2 steps) — Call main 8:5\n\
             {tests}\
             \n\
             2 changes (2 declarations, 0 file-level); 4 dependents listed, 3 files searched.\n",
            tests = no_tests(2)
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

/// A forwarding module that cannot be read: the file error and the
/// inaccessible source are reported, and the caller of the deleted function
/// is limited evidence, not a proven dangling use.
#[test]
fn an_unreadable_forwarder_is_a_file_error_and_no_dangling_proof() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"app\"}\n"),
        ("src/api.ts", "export function gone(): number {\n  return 1;\n}\n"),
        ("src/entry.ts", "export { gone } from './api';\n"),
        ("src/caller.ts", "import { gone } from './entry';\n\nexport function main(): number {\n  return gone();\n}\n"),
    ]);
    std::fs::remove_file(repo.dir.path().join("src/api.ts")).unwrap();
    std::fs::write(repo.dir.path().join("src/entry.ts"), [0xff, 0xfe, 0x0a]).unwrap();
    let output = repo.hug(&["blast-radius", "--no-cache", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    let report = json_of(&String::from_utf8(output.stdout).unwrap());
    let errors: Vec<&str> = report["errors"].as_array().unwrap().iter().filter_map(|error| error["file"].as_str()).collect();
    assert_eq!(errors, ["src/entry.ts"]);
    assert_eq!(report["coverage"]["inaccessible"][0]["file"], "src/entry.ts", "{}", report["coverage"]);
    let removed = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "gone").expect("the removal");
    let caller = &removed["dependents"][0];
    assert_eq!(
        (caller["tier"].as_str(), caller["dangling"].as_bool(), caller["evidence"][0]["limit"].as_str()),
        (Some("name_only"), Some(false), Some("incomplete_sources")),
        "{removed}"
    );
}

/// A caller whose base version parsed only with recovery outside any
/// import proves no dangling use of the function the working tree removed,
/// though the working tree fixed the caller: its evidence is limited.
#[test]
fn a_recovered_base_caller_is_no_dangling_proof() {
    const CALLER: &str = "import { gone } from './api';\n\nexport function main(): number {\n  return gone();\n}\n";
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"app\"}\n"),
        ("src/api.ts", "export function gone(): number {\n  return 1;\n}\n\nexport const kept = 1;\n"),
        ("src/caller.ts", &format!("{CALLER}function writing(\n")),
    ]);
    repo.write("src/api.ts", "export const kept = 1;\n");
    repo.write("src/caller.ts", CALLER);
    let report = json_of(&String::from_utf8(repo.hug(&["blast-radius", "--no-cache", "--json"]).stdout).unwrap());
    let removed = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "gone").expect("the removal");
    let caller = &removed["dependents"][0];
    assert_eq!(
        (caller["tier"].as_str(), caller["dangling"].as_bool(), caller["evidence"][0]["limit"].as_str()),
        (Some("name_only"), Some(false), Some("incomplete_sources")),
        "{removed}"
    );
}

/// A base class imported under a local alias is the `extends` relation of
/// the class whose clause it is, in every output, and the search reaches
/// that class's users at depth two.
#[test]
fn an_aliased_base_clause_is_a_relation_of_its_class_at_depth_two() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"app\"}\n"),
        ("src/api.ts", "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n"),
        ("src/kid.ts", "import { Shape as GeoShape } from './api';\n\nexport class Kid extends GeoShape {}\n"),
        ("src/build.ts", "import { Kid } from './kid';\n\nexport function build(): Kid {\n  return new Kid();\n}\n"),
    ]);
    repo.write("src/api.ts", "/** A shape. */\nexport class Shape {\n  area(): number {\n    return 1;\n  }\n}\n");
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "--depth", "2", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    let dependents: Vec<String> = shape["dependents"]
        .as_array()
        .expect("dependents")
        .iter()
        .map(|dependent| {
            let site = &dependent["evidence"][0];
            format!("{} @{} {} {}", dependent["owner"]["qualified_name"], dependent["distance"], site["kind"], site["written"])
        })
        .collect();
    assert_eq!(dependents, [r#""Kid" @1 "extends" "GeoShape""#, r#""build" @2 "usage" "Kid""#], "{shape}");

    let plain = repo.stdout(&["blast-radius", "--no-cache", "--plain", "--depth", "2", "Shape"]);
    assert!(plain.contains("src/kid.ts#Kid 3:8 — Extends GeoShape 3:26"), "{plain}");
    assert!(plain.contains("src/build.ts#build 3:8 (2 steps) — Usage Kid 3:26, Call Kid 4:14"), "{plain}");
    let lines = repo.stdout(&["blast-radius", "--no-cache", "--jsonl", "--depth", "2", "Shape"]);
    assert!(lines.contains("\"kind\":\"extends\",\"written\":\"GeoShape\""), "{lines}");
}

/// A base whose generic constraint also names it: the constraint is a
/// usage and the relation is at the declared base, the same sites in
/// `--json`, `--jsonl` and the listing, for the modified base and, once it
/// is removed, for the dangling one; depth two follows `Kid` alone.
#[test]
fn a_constrained_base_is_one_relation_at_its_clause_in_every_projection() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"app\"}\n"),
        ("src/api.ts", "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n"),
        ("src/kid.ts", "import { Shape } from './api';\n\nexport class Kid<T extends Shape> extends Shape {}\n"),
        ("src/build.ts", "import { Kid } from './kid';\n\nexport function build(): Kid {\n  return new Kid();\n}\n"),
    ]);
    repo.write("src/api.ts", "/** A shape. */\nexport class Shape {\n  area(): number {\n    return 1;\n  }\n}\n");
    let expected = [
        "@1 src/kid.ts Kid usage 3:28",
        "@1 src/kid.ts Kid extends 3:43",
        "@2 src/build.ts build usage 3:26",
        "@2 src/build.ts build call 4:14",
    ];
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "--depth", "2", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    assert_eq!(evidence_sites(&shape["dependents"]), expected, "{shape}");
    let lines = repo.stdout(&["blast-radius", "--no-cache", "--jsonl", "--depth", "2", "Shape"]);
    let line = lines.lines().map(json_of).find(|line| line["change"]["name"] == "Shape").expect("Shape line");
    assert_eq!(evidence_sites(&line["change"]["dependents"]), expected, "{lines}");
    let plain = repo.stdout(&["blast-radius", "--no-cache", "--plain", "--depth", "2", "Shape"]);
    assert!(plain.contains("src/kid.ts#Kid 3:8 — Usage Shape 3:28, Extends Shape 3:43"), "{plain}");

    repo.write("src/api.ts", "export const unrelated = 1;\n");
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    assert_eq!(evidence_sites(&shape["dependents"]), ["@1 src/kid.ts Kid usage 3:28", "@1 src/kid.ts Kid extends 3:43"], "{shape}");
    let lines = repo.stdout(&["blast-radius", "--no-cache", "--jsonl", "Shape"]);
    let line = lines.lines().map(json_of).find(|line| line["change"]["name"] == "Shape").expect("Shape line");
    assert_eq!(
        evidence_sites(&line["change"]["dependents"]),
        ["@1 src/kid.ts Kid usage 3:28", "@1 src/kid.ts Kid extends 3:43"],
        "{lines}"
    );
    let plain = repo.stdout(&["blast-radius", "--no-cache", "--plain", "Shape"]);
    assert!(plain.contains("Usage Shape 3:28, Extends Shape 3:43"), "{plain}");
}

/// Every evidence site of `dependents` as `distance file owner kind line:column`.
fn evidence_sites(dependents: &Value) -> Vec<String> {
    let mut sites: Vec<String> = Vec::new();
    for dependent in dependents.as_array().expect("dependents") {
        for site in dependent["evidence"].as_array().expect("evidence") {
            sites.push(format!(
                "@{} {} {} {} {}:{}",
                dependent["distance"],
                dependent["file"].as_str().unwrap_or_default(),
                dependent["owner"]["qualified_name"].as_str().unwrap_or("-"),
                site["kind"].as_str().unwrap_or_default(),
                site["span"]["start"]["line"],
                site["span"]["start"]["column"],
            ));
        }
    }
    sites
}

/// A Rust `impl Shape for Kid` apart from `pub struct Kid;` is one
/// `implements` at the trait the impl header writes, owned by `Kid`, never
/// at the names `Kid` or `area`, which do not write it. `--json`,
/// `--jsonl` and the listing show the same sites, and depth two follows
/// `Kid` from that site alone.
#[test]
fn a_detached_rust_impl_is_one_site_in_every_projection() {
    let child = "use crate::api::Shape;\n\npub struct Kid;\n\nimpl Shape for Kid {\n    fn area(&self) -> u32 {\n        1\n    }\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod api;\npub mod build;\npub mod child;\n"),
        ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u32;\n}\n"),
        ("src/child.rs", child),
        ("src/build.rs", "use crate::child::Kid;\n\npub fn build() -> Kid {\n    Kid\n}\n"),
    ]);
    repo.write("src/api.rs", "/// A shape.\npub trait Shape {\n    fn area(&self) -> u32;\n}\n");
    let expected = [
        "@1 src/child.rs Kid implements 5:6",
        "@2 src/build.rs build usage 3:19",
        "@2 src/build.rs build usage 4:5",
        "@2 src/child.rs - usage 5:16",
    ];
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "--depth", "2", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    assert_eq!(evidence_sites(&shape["dependents"]), expected, "{shape}");
    let lines = repo.stdout(&["blast-radius", "--no-cache", "--jsonl", "--depth", "2", "Shape"]);
    let line = lines.lines().map(json_of).find(|line| line["change"]["name"] == "Shape").expect("Shape line");
    assert_eq!(evidence_sites(&line["change"]["dependents"]), expected, "{lines}");
    let plain = repo.stdout(&["blast-radius", "--no-cache", "--plain", "--depth", "2", "Shape"]);
    let rows: Vec<&str> = plain.lines().filter(|row| row.starts_with("      - ")).collect();
    assert_eq!(rows, [
        "      - src/child.rs#Kid 3:1 — Implements Shape 5:6",
        "      - src/build.rs#build 3:1 (2 steps) — Usage Kid 3:19, Usage Kid 4:5",
        "      - src/child.rs code without a declaration owner [1:1–10:1] (2 steps) — Usage Kid 5:16",
    ], "{plain}");
}

/// A type written in a tuple struct's field list is `Held`'s code, not
/// file-level code, so `--depth 2` goes on to the users of `Held`.
#[test]
fn a_field_type_is_owned_by_its_struct_and_reaches_its_users_at_depth_two() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod api;\npub mod build;\npub mod holder;\n"),
        ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u32;\n}\n"),
        ("src/holder.rs", "use crate::api::Shape;\n\npub struct Held(pub Box<dyn Shape>);\n"),
        ("src/build.rs", "use crate::holder::Held;\n\npub fn keep(held: Held) -> Held {\n    held\n}\n"),
    ]);
    repo.write("src/api.rs", "/// A shape.\npub trait Shape {\n    fn area(&self) -> u32;\n}\n");
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "--depth", "2", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    assert_eq!(
        evidence_sites(&shape["dependents"]),
        ["@1 src/holder.rs Held usage 3:29", "@2 src/build.rs keep usage 3:19", "@2 src/build.rs keep usage 3:28"],
        "{shape}"
    );
    let plain = repo.stdout(&["blast-radius", "--no-cache", "--plain", "--depth", "2", "Shape"]);
    let rows: Vec<&str> = plain.lines().filter(|row| row.starts_with("      - ")).collect();
    assert_eq!(rows, [
        "      - src/holder.rs#Held 3:1 — Usage Shape 3:29",
        "      - src/build.rs#keep 3:1 (2 steps) — Usage Held 3:19, Usage Held 3:28",
    ], "{plain}");
}

/// `impl Shape for crate::holder::Kid` with two members, in a file that
/// declares no `Kid`: the trait the header writes is one `implements` site,
/// code without a declaration owner, never a member's.
#[test]
fn a_member_only_rust_impl_is_one_ownerless_implements_site() {
    let shapes = "use crate::api::Shape;\n\nimpl Shape for crate::holder::Kid {\n    fn area(&self) -> u32 {\n        1\n    }\n    fn side(&self) -> u32 {\n        2\n    }\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod api;\npub mod holder;\npub mod shapes;\n"),
        ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u32;\n}\n"),
        ("src/holder.rs", "pub struct Kid;\n"),
        ("src/shapes.rs", shapes),
    ]);
    repo.write("src/api.rs", "/// A shape.\npub trait Shape {\n    fn area(&self) -> u32;\n}\n");
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "--depth", "2", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    assert_eq!(evidence_sites(&shape["dependents"]), ["@1 src/shapes.rs - implements 3:6"], "{shape}");
    let plain = repo.stdout(&["blast-radius", "--no-cache", "--plain", "Shape"]);
    let rows: Vec<&str> = plain.lines().filter(|row| row.starts_with("      - ")).collect();
    assert_eq!(rows, ["      - src/shapes.rs code without a declaration owner [1:1–11:1] — Implements Shape 3:6"], "{plain}");
}

/// Two types named `Kid` (`Kid` and `other::Kid`), each with an empty
/// `impl Shape`: each impl is its own self type's, so `--depth 2` reaches
/// the builder that uses `other::Kid` through that type alone.
#[test]
fn same_named_rust_types_reach_their_own_users_at_depth_two() {
    let holder = "use crate::api::Shape;\npub struct Kid;\npub mod other { pub struct Kid; }\nimpl Shape for other::Kid {}\nimpl Shape for Kid {}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod api;\npub mod build;\npub mod holder;\n"),
        ("src/api.rs", "pub trait Shape {}\n"),
        ("src/holder.rs", holder),
        ("src/build.rs", "use crate::holder::other::Kid;\n\npub fn build() -> Kid {\n    Kid\n}\n"),
    ]);
    repo.write("src/api.rs", "/// A shape.\npub trait Shape {}\n");
    let report = repo.json(&["blast-radius", "--no-cache", "--json", "--depth", "2", "Shape"]);
    let shape = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "Shape").expect("Shape");
    assert_eq!(evidence_sites(&shape["dependents"]), [
        "@1 src/holder.rs Kid implements 5:6",
        "@1 src/holder.rs other::Kid implements 4:6",
        "@2 src/build.rs build usage 3:19",
        "@2 src/build.rs build usage 4:5",
        "@2 src/holder.rs - usage 4:23",
        "@2 src/holder.rs - usage 5:16",
    ], "{shape}");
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

/// A `null` `paths` in `tsconfig.json` or `jsconfig.json` is a located
/// limit in the JSON report and on every `--jsonl` line, the alias use
/// stays name-only, and `--count` still counts the change without
/// searching; a valid `paths` resolves the use with no limit.
#[test]
fn an_unusable_alias_map_is_a_located_limit_in_every_json_mode_for_tsconfig() {
    assert_alias_map_limits("tsconfig.json", "ts");
}

#[test]
fn an_unusable_alias_map_is_a_located_limit_in_every_json_mode_for_jsconfig() {
    assert_alias_map_limits("jsconfig.json", "js");
}

fn assert_alias_map_limits(config: &str, ext: &str) {
    {
        let serve = format!("src/api/serve.{ext}");
        let caller = format!("src/caller.{ext}");
        let files = |paths: &str| {
            vec![
                ("package.json".to_string(), "{\"name\": \"demo\"}\n".to_string()),
                (config.to_string(), format!("{{\"compilerOptions\":{{\"baseUrl\":\".\",\"paths\":{paths}}}}}\n")),
                (serve.clone(), "export function serve() {\n  return 1;\n}\n".to_string()),
                (caller.clone(), "import { serve } from '@api';\nexport function caller() {\n  return serve();\n}\n".to_string()),
            ]
        };
        for (paths, tier, limits) in [
            ("{\"@api\":[\"src/api/serve\"]}", "resolved", serde_json::json!([])),
            ("null", "name_only", serde_json::json!([{"file": config, "pointer": "/compilerOptions/paths", "line": 1,
                "column": 43, "reason": "must be an object"}])),
        ] {
            let owned = files(paths);
            let borrowed: Vec<(&str, &str)> = owned.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
            let repo = Repo::committed(&borrowed);
            repo.write(&serve, "export function serve() {\n  return 2;\n}\n");
            let report = repo.json(&["blast-radius", "--json", "--include", "name-only"]);
            assert_eq!(report["coverage"]["config_limits"], limits, "{config} {paths}: {report}");
            let tiers: Vec<&str> = report["changes"][0]["dependents"]
                .as_array()
                .unwrap()
                .iter()
                .map(|dependent| dependent["tier"].as_str().unwrap())
                .collect();
            assert_eq!(tiers, [tier], "{config} {paths}: {report}");
            let lines = repo.stdout(&["blast-radius", "--jsonl", "--include", "name-only"]);
            let lines: Vec<Value> = lines.lines().map(json_of).collect();
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0]["coverage"], report["coverage"], "{config} {paths}");
            assert_eq!(repo.stdout(&["blast-radius", "--count"]), "1\n");
        }
    }
}

/// A `go.work` beside the module is captured: its `replace` of an imported
/// package is a located config limit, the import route it covers stays
/// name-only in `blast-radius`, and `hug refs` does not list it.
#[test]
fn a_go_workspace_replace_limits_both_reports() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("go.work", "go 1.22\n\nuse .\n\nreplace example.com/demo/geo => ./fork\n"),
        ("geo/point.go", "package geo\n\nfunc Add(a, b int) int { return a + b }\n"),
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
    ]);
    repo.write("geo/point.go", "package geo\n\nfunc Add(a, b int) int { return b + a }\n");
    let report = repo.json(&["blast-radius", "--json"]);
    assert_eq!(
        report["coverage"]["config_limits"],
        serde_json::json!([{"file": "go.work", "pointer": "replace", "line": 5, "column": 9,
            "reason": "replaces `example.com/demo/geo` for the workspace, a redirection that is not supported"}])
    );
    let dependent = &report["changes"][0]["dependents"][0];
    assert_eq!((dependent["tier"].as_str(), dependent["evidence"][0]["limit"].as_str()), (Some("name_only"), Some("unsupported_config")));

    let refs = repo.json(&["--json", "refs", "Add"]);
    let files: Vec<&str> = refs["files"].as_array().unwrap().iter().map(|file| file["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["geo/point.go"], "the redirected use is never listed: {refs}");
}

/// A `Package.swift` that parses only with recovery (its target list
/// unclosed) is a located config limit, and the cross-file call the
/// conventional layout would prove stays name-only; the closed manifest
/// is the control.
#[test]
fn a_recovered_swift_manifest_limits_layout_proof() {
    let closed = "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [.target(name: \"Geo\")]\n)\n";
    for (manifest, tier, limits) in [
        (closed.to_string(), "resolved", serde_json::json!([])),
        (
            closed.replace("]\n)\n", "\n"),
            "name_only",
            serde_json::json!([{"file": "Package.swift", "pointer": "", "line": 4, "column": 22,
                "reason": "has a syntax error, so its target layout is not read"}]),
        ),
    ] {
        let repo = Repo::committed(&[
            ("Package.swift", &manifest),
            ("Sources/Geo/Point.swift", "public func add(_ a: Int, _ b: Int) -> Int { return a + b }\n"),
            ("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n"),
        ]);
        repo.write("Sources/Geo/Point.swift", "public func add(_ a: Int, _ b: Int) -> Int { return b + a }\n");
        let report = repo.json(&["blast-radius", "--json"]);
        assert_eq!(report["coverage"]["config_limits"], limits, "{manifest}: {report}");
        let dependent = &report["changes"][0]["dependents"][0];
        assert_eq!(dependent["tier"].as_str(), Some(tier), "{manifest}: {report}");
    }
}

/// A second-pass language through the shipped binary: a Go import proves
/// one dependent, an import of an outside module keeps the same-named call
/// name-only with its limit, and `hug refs` lists only the proven use.
#[test]
fn go_resolved_and_limited_dependents_agree_with_refs() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("geo/point.go", "package geo\n\nfunc Add(a, b int) int { return a + b }\n"),
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
        ("app/outside.go", "package app\n\nimport og \"github.com/other/geo\"\n\nfunc Outside() int { return og.Add(1, 2) }\n"),
    ]);
    repo.write("geo/point.go", "package geo\n\nfunc Add(a, b int) int { return b + a }\n");
    let text = repo.stdout(&["blast-radius", "--plain"]);
    assert!(
        text.contains(
            "    resolved\n\
             \x20     - app/use.go#app.Run 5:1 — Call geo.Add 5:29\n\
             \x20   name_only\n\
             \x20     - app/outside.go#app.Outside 5:1 — Call og.Add 5:32\n"
        ),
        "{text}"
    );
    let report = repo.json(&["blast-radius", "--json"]);
    let dependents = report["changes"][0]["dependents"].as_array().expect("dependents");
    let sites: Vec<(&str, &str, Option<&str>, Option<&str>)> = dependents
        .iter()
        .map(|dependent| {
            let site = &dependent["evidence"][0];
            (
                dependent["tier"].as_str().unwrap(),
                dependent["file"].as_str().unwrap(),
                site["limit"].as_str(),
                site["route"][0]["kind"].as_str(),
            )
        })
        .collect();
    assert_eq!(sites, [
        ("resolved", "app/use.go", None, Some("import")),
        ("name_only", "app/outside.go", Some("outside_scope"), None),
    ]);

    let refs = repo.json(&["--json", "refs", "Add"]);
    let files: Vec<&str> = refs["files"].as_array().unwrap().iter().map(|file| file["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["geo/point.go", "app/use.go"], "the limited use is never listed: {refs}");
    assert_eq!(refs["files"][1]["resolved"][0]["written"], "geo.Add");
    assert_eq!(refs["files"][1]["resolved"][0]["route"][0]["kind"], "import");
}

/// A call through a renamed local destructured from a literal `require` is
/// resolved to the CommonJS export in `blast-radius`, and `hug refs` lists
/// the same proven site.
#[test]
fn a_required_member_alias_is_resolved_in_both_reports() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("api.js", "function read() {\n  return 1;\n}\n\nmodule.exports = { read };\n"),
        ("use.js", "const { read: parse } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
    ]);
    repo.write("api.js", "function read() {\n  return 2;\n}\n\nmodule.exports = { read };\n");
    let report = repo.json(&["blast-radius", "--json"]);
    let dependents = report["changes"][0]["dependents"].as_array().expect("dependents");
    let caller = dependents.iter().find(|dependent| dependent["file"] == "use.js").unwrap_or_else(|| panic!("{report}"));
    assert_eq!(caller["tier"], "resolved", "{report}");
    assert_eq!(caller["evidence"][0]["written"], "parse");
    assert_eq!(caller["evidence"][0]["route"][0]["kind"], "import");

    let refs = repo.json(&["--json", "refs", "read"]);
    let use_file = refs["files"].as_array().unwrap().iter().find(|file| file["file"] == "use.js").unwrap_or_else(|| panic!("{refs}"));
    assert_eq!(use_file["resolved"][0]["written"], "parse", "{refs}");
    assert_eq!(use_file["resolved"][0]["span"], caller["evidence"][0]["span"]);
}

/// A type annotation on the declarator does not hide the literal `require`:
/// the TypeScript call is resolved in both reports, as is a literal
/// computed key. A renamed local with a default, one destructured in a
/// dynamic import's callback, or one read through a computed member of the
/// required module stays a limited use of the written member, which `hug
/// refs` does not list. Files whose name indexes lack `read` are still
/// searched because they load modules by call, so a warm cache reports
/// byte for byte what `--no-cache` does.
#[test]
fn annotated_and_defaulted_required_member_aliases_in_both_reports() {
    use tree_hugger::SourceFile;
    use tree_hugger::cache::{SymbolCache, testing};

    let api = "function read() {\n  return 1;\n}\n\nmodule.exports = { read };\n";
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("api.js", api),
        ("typed.ts", "const { read: parse }: { read: () => number } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
        ("fallback.js", "const { read: parse = () => 0 } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
        ("keyed.js", "const { [\"read\"]: parse } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
        ("lazy.js", "function load() {\n  return import(\"./api\").then(({ read: parse }) => parse());\n}\n"),
        (
            "computed.js",
            "const key = process.argv[2];\nconst pick = require(\"./api\")[key]; // read\nfunction computed() { return pick(); }\n",
        ),
    ]);
    repo.write("api.js", &api.replace("return 1", "return 2"));
    let modes: [&[&str]; 4] = [
        &["blast-radius", "--depth", "2", "--json"],
        &["blast-radius", "--depth", "2", "--jsonl"],
        &["blast-radius", "--depth", "2", "--plain"],
        &["--json", "refs", "read"],
    ];
    let uncached: Vec<String> = modes.iter().map(|args| repo.stdout(&[*args, &["--no-cache"]].concat())).collect();
    let db = crate::db_in(repo.temp.path());
    assert!(!db.exists());
    // The cold run fills the cache; the warm run answers from its indexes.
    for state in ["cold", "warm"] {
        for (args, expected) in modes.iter().zip(&uncached) {
            assert_eq!(&repo.stdout(args), expected, "{state} cache, hug {args:?}");
        }
    }

    let cache = SymbolCache::open(db.clone());
    let indexed = |file: &str, table: &str| {
        let key = cache.key(&SourceFile::read(repo.dir.path().join(file)).unwrap()).unwrap();
        let projection = if table == "used_name" { 5 } else { 2 };
        let trusted = testing::query_i64(
            &db,
            &format!("SELECT COUNT(*) FROM projection WHERE analysis_key = X'{key}' AND projection = {projection}"),
        );
        assert_eq!(trusted, 1, "{file} has a {table} projection");
        testing::query_i64(&db, &format!("SELECT COUNT(*) FROM {table} WHERE analysis_key = X'{key}' AND name = 'read'"))
    };
    // Neither name index holds `read` for any loading file: each is admitted
    // by the loader rule (it calls `require` or `import()` and spells a seed
    // name), not by the index.
    for file in ["typed.ts", "fallback.js", "keyed.js", "lazy.js", "computed.js"] {
        assert_eq!((indexed(file, "used_name"), indexed(file, "import_name")), (0, 0), "{file}");
    }

    let report = json_of(&uncached[0]);
    let dependents = report["changes"][0]["dependents"].as_array().expect("dependents");
    let caller = |file: &str| dependents.iter().find(|dependent| dependent["file"] == file).unwrap_or_else(|| panic!("{file}: {report}"));
    let typed = caller("typed.ts");
    assert_eq!(typed["tier"], "resolved", "{report}");
    assert_eq!(typed["evidence"][0]["written"], "parse");
    assert_eq!(typed["evidence"][0]["route"][0]["kind"], "import");
    let fallback = caller("fallback.js");
    assert_eq!(
        (fallback["tier"].as_str(), fallback["evidence"][0]["written"].as_str(), fallback["evidence"][0]["limit"].as_str()),
        (Some("name_only"), Some("parse"), Some("unsupported_form")),
        "{report}"
    );
    assert_eq!(caller("keyed.js")["tier"], "resolved", "{report}");
    let lazy = caller("lazy.js");
    assert_eq!(
        (lazy["tier"].as_str(), lazy["evidence"][0]["written"].as_str(), lazy["evidence"][0]["limit"].as_str()),
        (Some("name_only"), Some("parse"), Some("dynamic_import")),
        "{report}"
    );
    let computed = caller("computed.js");
    assert_eq!(
        (computed["tier"].as_str(), computed["evidence"][0]["written"].as_str(), computed["evidence"][0]["limit"].as_str()),
        (Some("name_only"), Some("pick"), Some("unsupported_form")),
        "{report}"
    );

    let refs = json_of(&uncached[3]);
    let files: Vec<&str> = refs["files"].as_array().unwrap().iter().map(|file| file["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["api.js", "keyed.js", "typed.ts"], "only the proven uses are listed: {refs}");
    assert_eq!(refs["files"][2]["resolved"][0]["written"], "parse", "{refs}");
    assert_eq!(refs["files"][2]["resolved"][0]["span"], typed["evidence"][0]["span"]);
}

/// A PHP class renamed by `class_alias` keeps its limited use under the
/// alias's own spelling in `blast-radius`, and `hug refs` does not list it.
#[test]
fn a_php_class_alias_use_stays_limited_in_both_reports() {
    let helper = "<?php\nnamespace App\\Util;\n\nfinal class Helper\n{\n    public static function twice($x)\n    {\n        return $x * 2;\n    }\n}\n";
    let repo = Repo::committed(&[
        ("composer.json", "{\"name\": \"demo/app\"}\n"),
        ("src/Util/Helper.php", helper),
        (
            "src/Aliased/Run.php",
            "<?php\nnamespace App\\Aliased;\n\nclass_alias('App\\Util\\Helper', 'App\\Aliased\\Alias');\n\nfunction aliased()\n{\n    return Alias::twice(1);\n}\n",
        ),
    ]);
    repo.write("src/Util/Helper.php", &helper.replace("$x * 2", "2 * $x"));
    let report = repo.json(&["blast-radius", "--no-cache", "--json"]);
    let change = report["changes"].as_array().unwrap().iter().find(|change| change["name"] == "twice").expect("twice changed");
    let dependent = &change["dependents"][0];
    assert_eq!(
        (dependent["tier"].as_str(), dependent["file"].as_str(), dependent["evidence"][0]["written"].as_str(), dependent["evidence"][0]["limit"].as_str()),
        (Some("name_only"), Some("src/Aliased/Run.php"), Some("Alias::twice"), Some("unsupported_form")),
        "{report}"
    );

    let refs = repo.json(&["--json", "refs", "twice"]);
    let files: Vec<&str> = refs["files"].as_array().unwrap().iter().map(|file| file["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["src/Util/Helper.php"], "the limited use is never listed: {refs}");
}

/// An exact move is one moved file-level entry in every projection,
/// whichever of its paths the file filter names.
#[test]
fn an_exact_move_survives_a_file_filter_in_every_projection() {
    let repo = parse_package();
    std::fs::remove_file(repo.dir.path().join("src/parse.rs")).unwrap();
    repo.write("src/parsing.rs", PARSE);
    for side in ["src/parsing.rs", "src/parse.rs"] {
        assert_eq!(repo.stdout(&["blast-radius", "--count", "--file", side]), "1\n", "filter {side}");
        assert_eq!(repo.stdout(&["blast-radius", "--count", "--no-dependents", side]), "1\n", "filter {side}");
        let lines = repo.stdout(&["blast-radius", "--jsonl", side]);
        let lines: Vec<Value> = lines.lines().map(json_of).collect();
        assert_eq!(lines.len(), 1, "filter {side}: {lines:?}");
        let change = &lines[0]["change"];
        assert_eq!((change["entry"].as_str(), change["moved"].as_bool()), (Some("file_level"), Some(true)));
        assert_eq!((change["base_path"].as_str(), change["current_path"].as_str()), (Some("src/parse.rs"), Some("src/parsing.rs")));
        let text = repo.stdout(&["blast-radius", "--plain", side]);
        assert!(text.contains("Moved\n  src/parse.rs → src/parsing.rs\n"), "filter {side}:\n{text}");
        assert!(text.ends_with("1 change (0 declarations, 1 file-level).\n"), "filter {side}:\n{text}");
    }
}

/// Turns on Git's line-ending conversion for `.rs` files, by attribute or
/// by `core.autocrlf`.
fn convert_line_endings(repo: &Repo, by: &str) {
    match by {
        "attribute" => repo.write(".gitattributes", "*.rs text eol=crlf\n"),
        _ => {
            let config = repo.dir.path().join(".git/config");
            let mut text = std::fs::read_to_string(&config).unwrap();
            text.push_str("[core]\n\tautocrlf = true\n");
            std::fs::write(config, text).unwrap();
        }
    }
}

const MULTILINE: &str = "pub fn text() -> &'static str {\n    \"a\n b\"\n}\n";

/// An unedited move in a checkout whose line endings Git converts is one
/// moved file-level entry in the listing, JSON, JSONL and count, under
/// either path's filter.
fn assert_converted_move(by: &str, filter: Option<&str>) {
    {
        let repo = Repo::committed(&[("Cargo.toml", CARGO), ("src/old.rs", MULTILINE)]);
        convert_line_endings(&repo, by);
        std::fs::remove_file(repo.dir.path().join("src/old.rs")).unwrap();
        repo.write("src/new.rs", &MULTILINE.replace('\n', "\r\n"));
        {
            let with = |args: &[&str]| -> Vec<String> {
                args.iter().map(|arg| arg.to_string()).chain(filter.map(str::to_string)).collect()
            };
            let run = |args: &[&str]| {
                let args = with(args);
                repo.stdout(&args.iter().map(String::as_str).collect::<Vec<_>>())
            };
            let context = format!("{by}, filter {filter:?}");
            assert_eq!(run(&["blast-radius", "--count"]), "1\n", "{context}");
            assert_eq!(run(&["blast-radius", "--count", "--no-dependents"]), "1\n", "{context}");
            let lines: Vec<Value> = run(&["blast-radius", "--jsonl"]).lines().map(json_of).collect();
            assert_eq!(lines.len(), 1, "{context}: {lines:?}");
            assert_eq!((lines[0]["change"]["entry"].as_str(), lines[0]["change"]["moved"].as_bool()), (Some("file_level"), Some(true)), "{context}");
            let report = json_of(&run(&["blast-radius", "--json"]));
            assert_eq!(report["changes"].as_array().map(Vec::len), Some(1), "{context}: {report}");
            assert_eq!((report["changes"][0]["base_path"].as_str(), report["changes"][0]["current_path"].as_str()), (Some("src/old.rs"), Some("src/new.rs")), "{context}");
            let text = run(&["blast-radius", "--plain"]);
            assert!(text.contains("Moved\n  src/old.rs → src/new.rs\n"), "{context}:\n{text}");
            assert!(text.ends_with("1 change (0 declarations, 1 file-level).\n"), "{context}:\n{text}");
        }
    }
}

/// One test per conversion and filter (`converted_moves!`), so the CLI
/// spawns spread across nextest workers.
macro_rules! converted_moves {
    ($($name:ident = ($by:expr, $filter:expr)),+ $(,)?) => {
        mod a_move_exact_after_line_ending_conversion_is_one_entry_in_every_projection {
            $(
                #[test]
                fn $name() {
                    super::assert_converted_move($by, $filter);
                }
            )+
        }
    };
}

converted_moves! {
    attribute_unfiltered = ("attribute", None),
    attribute_new_path = ("attribute", Some("src/new.rs")),
    attribute_old_path = ("attribute", Some("src/old.rs")),
    autocrlf_unfiltered = ("autocrlf", None),
    autocrlf_new_path = ("autocrlf", Some("src/new.rs")),
    autocrlf_old_path = ("autocrlf", Some("src/old.rs")),
}

/// A file with a recovered syntax error moved byte for byte is no move:
/// both sides are errors and every mode exits 1, whichever path is
/// filtered and with or without the dependent search.
#[test]
fn a_moved_file_with_a_syntax_error_is_a_file_error_in_every_mode() {
    let repo = Repo::committed(&[("Cargo.toml", CARGO), ("src/old.rs", "pub fn f(\n")]);
    std::fs::remove_file(repo.dir.path().join("src/old.rs")).unwrap();
    repo.write("src/new.rs", "pub fn f(\n");
    for args in [
        vec!["blast-radius", "--json"],
        vec!["blast-radius", "--json", "src/new.rs"],
        vec!["blast-radius", "--json", "--no-dependents"],
    ] {
        let output = repo.hug(&args);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
        let report = json_of(&String::from_utf8(output.stdout).unwrap());
        assert_eq!(report["changes"], Value::Array(Vec::new()), "{args:?}: {report}");
        let errors: Vec<(&str, &str)> = report["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|error| (error["file"].as_str().unwrap(), error["kind"].as_str().unwrap()))
            .collect();
        assert_eq!(errors, [("src/new.rs", "current_unanalyzable"), ("src/old.rs", "base_unanalyzable")], "{args:?}");
    }
    let output = repo.hug(&["blast-radius", "--count", "--no-dependents", "src/old.rs"]);
    assert_eq!((output.status.code(), String::from_utf8_lossy(&output.stdout).as_ref()), (Some(1), "0\n"));
}

/// A syntax error in a nested package's file is outside this package's
/// report: nothing is listed and the run succeeds.
#[test]
fn a_syntax_error_in_a_nested_package_neither_reports_nor_fails() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub fn root() {}\n"),
        ("nested/Cargo.toml", "[package]\nname = \"nested\"\n"),
        ("nested/src/lib.rs", "pub fn nested_only() {}\n"),
    ]);
    repo.write("nested/src/lib.rs", "pub fn nested_only( {}\n");
    let output = repo.hug(&["blast-radius", "--json"]);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let report = json_of(&String::from_utf8(output.stdout).unwrap());
    assert_eq!(report["changes"], Value::Array(Vec::new()));
    assert_eq!(report["errors"], Value::Array(Vec::new()));
}

/// Deletes the loose object `spec` (a `rev:path` expression) names. Git
/// writes objects read-only, which blocks deletion on Windows.
#[allow(clippy::permissions_set_readonly_false)]
fn delete_object(repo: &Repo, spec: &str) {
    let git = git2::Repository::open(repo.dir.path()).unwrap();
    let hex = git.revparse_single(spec).unwrap().id().to_string();
    let path = git.path().join("objects").join(&hex[..2]).join(&hex[2..]);
    let mut permissions = std::fs::metadata(&path).expect("a loose object").permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).unwrap();
    std::fs::remove_file(path).unwrap();
}

/// A nested package removed from disk stays outside the report in every
/// output mode when only its manifest blob is unreadable (its tree entry
/// marks the boundary), and an unreadable base tree on the way stops every
/// mode with exit 1 and nothing on stdout.
#[test]
fn a_removed_nested_package_never_widens_the_scope_in_any_mode() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub fn root() {}\n"),
        ("nested/Cargo.toml", "[package]\nname = \"nested\"\n"),
        ("nested/src/lib.rs", "pub fn nested_only() {}\n"),
    ]);
    for path in ["nested/Cargo.toml", "nested/src/lib.rs"] {
        std::fs::remove_file(repo.dir.path().join(path)).unwrap();
    }
    delete_object(&repo, "HEAD:nested/Cargo.toml");
    let modes: [&[&str]; 5] = [&["--json"], &["--jsonl"], &["--count"], &["--plain"], &["--no-dependents", "--json"]];
    let run = |mode: &[&str]| {
        let mut args = vec!["blast-radius", "--no-cache"];
        args.extend_from_slice(mode);
        repo.hug(&args)
    };
    for mode in modes {
        let output = run(mode);
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(0), "{mode:?}: {}", String::from_utf8_lossy(&output.stderr));
        assert!(!stdout.contains("nested_only"), "{mode:?}: {stdout}");
    }
    assert_eq!(repo.json(&["blast-radius", "--no-cache", "--json"])["changes"], Value::Array(Vec::new()));

    delete_object(&repo, "HEAD:nested");
    for mode in modes {
        let output = run(mode);
        assert_eq!(output.status.code(), Some(1), "{mode:?}");
        assert!(output.stdout.is_empty(), "{mode:?}: {}", String::from_utf8_lossy(&output.stdout));
        assert!(!output.stderr.is_empty(), "{mode:?}");
    }
}

/// A removed Rust file under `tests/` is a test exactly when the base tree
/// held a `Cargo.toml` above it, whatever today's checkout holds, cold, warm
/// and uncached.
#[test]
fn test_selectors_classify_a_removal_by_the_base_tree() {
    let removed_integration_test = Repo::committed(&[("Cargo.toml", CARGO), ("tests/old.rs", "pub fn scenario() {}\n")]);
    std::fs::remove_file(removed_integration_test.dir.path().join("tests/old.rs")).unwrap();
    std::fs::remove_file(removed_integration_test.dir.path().join("Cargo.toml")).unwrap();

    let manifest_added_since = Repo::committed(&[("tests/old.rs", "pub fn scenario() {}\n")]);
    std::fs::remove_file(manifest_added_since.dir.path().join("tests/old.rs")).unwrap();
    manifest_added_since.write("Cargo.toml", CARGO);

    for (label, repo, tests_only, exclude_tests) in
        [("removed integration test", &removed_integration_test, "1\n", "0\n"), ("manifest added since", &manifest_added_since, "0\n", "1\n")]
    {
        for cache in [&[][..], &[], &["--no-cache"]] {
            let count = |selector: &str| {
                let mut args = vec!["blast-radius", "--count", selector];
                args.extend_from_slice(cache);
                repo.stdout(&args)
            };
            assert_eq!(count("--tests-only"), tests_only, "{label} {cache:?}: --tests-only");
            assert_eq!(count("--exclude-tests"), exclude_tests, "{label} {cache:?}: --exclude-tests");
        }
    }
}

/// A changed Rust field's dependents carry each field use's role in
/// `--json` (`field_access`), in the declaring file and in another; a use
/// that is not a field use has none.
#[test]
fn field_dependents_carry_their_read_write_role_in_json() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        (
            "src/lib.rs",
            "pub mod other;\n\npub struct Point {\n    pub x: u8,\n}\n\npub fn make() -> Point {\n    Point { x: 1 }\n}\n\n\
             pub fn read(p: &Point) -> u8 {\n    p.x\n}\n\npub fn write(p: &mut Point) {\n    p.x = 2;\n}\n\n\
             pub fn split(p: Point) -> u8 {\n    let Point { x } = p;\n    x\n}\n",
        ),
        ("src/other.rs", "use crate::Point;\n\npub fn far(p: &Point) -> u8 {\n    p.x\n}\n"),
    ]);
    let lib = std::fs::read_to_string(repo.dir.path().join("src/lib.rs")).expect("read lib");
    repo.write("src/lib.rs", &lib.replace("pub x: u8", "pub x: u16"));
    let report = repo.json(&["--json", "blast-radius"]);
    let change = report["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .find(|change| change["name"] == "x")
        .unwrap_or_else(|| panic!("no change of `x`: {report}"));
    let sites: Vec<(String, String, String, String)> = change["dependents"]
        .as_array()
        .expect("dependents")
        .iter()
        .flat_map(|dependent| {
            dependent["evidence"].as_array().expect("evidence").iter().map(move |site| {
                (
                    dependent["tier"].as_str().expect("tier").to_string(),
                    dependent["file"].as_str().expect("file").to_string(),
                    site["written"].as_str().expect("written").to_string(),
                    site["field_access"].as_str().unwrap_or("-").to_string(),
                )
            })
        })
        .collect();
    let site = |tier: &str, file: &str, written: &str, access: &str| {
        (tier.to_string(), file.to_string(), written.to_string(), access.to_string())
    };
    assert_eq!(
        sites,
        [
            site("established", "src/lib.rs", "Point { x", "initializer"),
            site("established", "src/lib.rs", "p.x", "read"),
            site("established", "src/lib.rs", "p.x", "write"),
            site("established", "src/lib.rs", "Point { x", "pattern"),
            site("resolved", "src/other.rs", "p.x", "read"),
        ],
        "{report}"
    );
}

/// The `cache:` lines of a run's stderr that report an unusable database.
fn fallback_lines(output: &std::process::Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .filter(|line| line.starts_with("cache: uncached fallback: "))
        .map(str::to_owned)
        .collect()
}

/// A database that opens and then fails every lookup: each output mode
/// reports the fallback once under `--verbose` and not otherwise, with the
/// uncached stdout and exit status.
fn assert_unusable_database_is_reported_once_under_verbose(mode: &[&'static str]) {
    let repo = parse_package();
    edit_signature(&repo);
    std::fs::write(crate::db_in(repo.temp.path()), "not a database").unwrap();
    {
        let args = |extra: &[&'static str]| [&["blast-radius"][..], mode, extra].concat();
        let uncached = repo.hug(&args(&["--no-cache", "--verbose"]));
        assert!(uncached.status.success(), "{mode:?}");
        assert_eq!(fallback_lines(&uncached), Vec::<String>::new(), "{mode:?} --no-cache");
        for (verbose, expected) in [(true, 1), (false, 0)] {
            let output = repo.hug(&args(if verbose { &["--verbose"] } else { &[] }));
            assert_eq!(output.status.code(), uncached.status.code(), "{mode:?} verbose={verbose}");
            assert_eq!(output.stdout, uncached.stdout, "{mode:?} verbose={verbose}");
            let lines = fallback_lines(&output);
            assert_eq!(lines.len(), expected, "{mode:?} verbose={verbose}: {lines:?}");
            if verbose {
                assert!(lines[0].contains("corrupt database"), "{mode:?}: {lines:?}");
            } else {
                assert!(output.stderr.is_empty(), "{mode:?}: {}", String::from_utf8_lossy(&output.stderr));
            }
        }
    }
}

// One test per output mode so nextest spreads the spawns across cores.
#[test]
fn an_unusable_database_is_reported_once_under_verbose_in_json() { assert_unusable_database_is_reported_once_under_verbose(&["--json"]); }
#[test]
fn an_unusable_database_is_reported_once_under_verbose_in_jsonl() { assert_unusable_database_is_reported_once_under_verbose(&["--jsonl"]); }
#[test]
fn an_unusable_database_is_reported_once_under_verbose_in_count() { assert_unusable_database_is_reported_once_under_verbose(&["--count"]); }
#[test]
fn an_unusable_database_is_reported_once_under_verbose_without_dependents() {
    assert_unusable_database_is_reported_once_under_verbose(&["--no-dependents", "--plain"]);
}
#[test]
fn an_unusable_database_is_reported_once_under_verbose_in_plain() { assert_unusable_database_is_reported_once_under_verbose(&["--plain"]); }

/// Every cause the store refuses keeps its own reason in the fallback line.
#[test]
fn the_fallback_line_keeps_each_unavailable_cause() {
    use tree_hugger::cache::testing;
    let repo = parse_package();
    edit_signature(&repo);
    let db = crate::db_in(repo.temp.path());
    assert!(repo.hug(&["blast-radius", "--count"]).status.success());
    let expected = repo.stdout(&["blast-radius", "--json", "--no-cache"]);
    for (pragma, reason) in [
        ("PRAGMA user_version = 99", "unknown Tree Hugger database layout 99"),
        ("PRAGMA application_id = 7", "not a Tree Hugger database (foreign application id)"),
    ] {
        testing::execute(&db, pragma);
        let output = repo.hug(&["blast-radius", "--json", "--verbose"]);
        assert!(output.status.success(), "{pragma}");
        assert_eq!(String::from_utf8_lossy(&output.stdout), expected, "{pragma}");
        assert_eq!(fallback_lines(&output), [format!("cache: uncached fallback: {reason}")], "{pragma}");
    }
}

/// A method called through a typed receiver in its own file, in one
/// language.
struct TypedCall {
    language: &'static str,
    files: &'static [(&'static str, &'static str)],
    /// The method's file.
    file: &'static str,
    /// Its body text before and after the edit.
    edit: (&'static str, &'static str),
    method: &'static str,
    /// The call as written.
    written: &'static str,
}

const TYPED_CALLS: &[TypedCall] = &[
    TypedCall {
        language: "rust",
        files: &[
            ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            ("src/lib.rs", "pub struct P;\nimpl P {\n    pub fn norm(&self) -> u32 {\n        1\n    }\n}\npub fn run(p: P) -> u32 {\n    p.norm()\n}\n"),
        ],
        file: "src/lib.rs",
        edit: ("        1\n", "        2\n"),
        method: "norm",
        written: "p.norm",
    },
    TypedCall {
        language: "go",
        files: &[
            ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
            ("geo/p.go", "package geo\n\ntype P struct{}\n\nfunc (p P) Norm() int {\n\treturn 1\n}\n\nfunc Run(p P) int {\n\treturn p.Norm()\n}\n"),
        ],
        file: "geo/p.go",
        edit: ("return 1", "return 2"),
        method: "Norm",
        written: "p.Norm",
    },
    TypedCall {
        language: "python",
        files: &[
            ("pyproject.toml", "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n"),
            ("demo/p.py", "class P:\n    def norm(self) -> int:\n        return 1\n\n\ndef run(p: P) -> int:\n    return p.norm()\n"),
        ],
        file: "demo/p.py",
        edit: ("return 1", "return 2"),
        method: "norm",
        written: "p.norm",
    },
    TypedCall {
        language: "typescript",
        files: &[
            ("package.json", "{\"name\":\"demo\"}\n"),
            ("src/p.ts", "export class P {\n  norm(): number {\n    return 1;\n  }\n}\n\nexport function run(p: P): number {\n  return p.norm();\n}\n"),
        ],
        file: "src/p.ts",
        edit: ("return 1", "return 2"),
        method: "norm",
        written: "p.norm",
    },
    TypedCall {
        language: "cpp",
        files: &[("p.cpp", "struct P {\n    int norm() {\n        return 1;\n    }\n};\n\nint run(P p) {\n    return p.norm();\n}\n")],
        file: "p.cpp",
        edit: ("return 1", "return 2"),
        method: "norm",
        written: "p.norm",
    },
];

/// `(tier, file, [(evidence kind, written)])` of one dependent.
type DependentRow<'a> = (&'a str, &'a str, Vec<(&'a str, &'a str)>);

/// Editing a method's body makes its same-file typed caller an
/// `established` dependent with the call as evidence, in every language
/// whose resolver proves the receiver, and `hug refs --callers` lists the
/// same call as its one resolved row.
fn assert_same_file_typed_method_caller_is_established(language: &str) {
    let rows: Vec<&TypedCall> = TYPED_CALLS.iter().filter(|call| call.language == language).collect();
    assert_eq!(rows.len(), 1, "one `TYPED_CALLS` row for {language}");
    for TypedCall { language, files, file, edit: (before, after), method, written } in rows {
        let repo = Repo::committed(files);
        let source = files.iter().find(|(path, _)| path == file).expect("source").1;
        repo.write(file, &source.replacen(before, after, 1));
        let report = repo.json(&["blast-radius", "--json"]);
        let change = report["changes"]
            .as_array()
            .expect("changes")
            .iter()
            .find(|change| change["name"] == *method)
            .unwrap_or_else(|| panic!("{language}: no change of `{method}`: {report}"));
        let dependents: Vec<DependentRow> = change["dependents"]
            .as_array()
            .expect("dependents")
            .iter()
            .map(|dependent| {
                let evidence = dependent["evidence"]
                    .as_array()
                    .expect("evidence")
                    .iter()
                    .map(|site| (site["kind"].as_str().expect("kind"), site["written"].as_str().expect("written")))
                    .collect();
                (dependent["tier"].as_str().expect("tier"), dependent["file"].as_str().expect("file"), evidence)
            })
            .collect();
        assert_eq!(dependents, [("established", *file, vec![("call", *written)])], "{language}: {report}");
        let callers = repo.json(&["refs", "--json", "--callers", method, file]);
        let resolved = &callers["files"][0]["resolved"];
        assert_eq!(resolved.as_array().map(Vec::len), Some(1), "{language}: {callers}");
        assert_eq!(resolved[0]["written"], *written, "{language}: {callers}");
        assert_eq!(callers["files"][0]["name_only_suggestions"], serde_json::json!([]), "{language}: {callers}");
    }
}

// One test per `TYPED_CALLS` row so nextest spreads the repositories and
// spawns across cores; the guard keeps a new row from going untested.
#[test]
fn a_same_file_typed_method_caller_is_established_rust() { assert_same_file_typed_method_caller_is_established("rust"); }
#[test]
fn a_same_file_typed_method_caller_is_established_go() { assert_same_file_typed_method_caller_is_established("go"); }
#[test]
fn a_same_file_typed_method_caller_is_established_python() { assert_same_file_typed_method_caller_is_established("python"); }
#[test]
fn a_same_file_typed_method_caller_is_established_typescript() { assert_same_file_typed_method_caller_is_established("typescript"); }
#[test]
fn a_same_file_typed_method_caller_is_established_cpp() { assert_same_file_typed_method_caller_is_established("cpp"); }
#[test]
fn every_typed_call_row_has_its_own_test() {
    let languages: Vec<&str> = TYPED_CALLS.iter().map(|call| call.language).collect();
    assert_eq!(languages, ["rust", "go", "python", "typescript", "cpp"]);
}

const GEO_MANIFEST: &str =
    "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Geo\",\n    targets: [.target(name: \"Geo\")]\n)\n";

/// A Swift package (`Package.swift`, module `Geo`) under `prefix`, plus
/// `extra`, with `area()`'s body edited.
fn edited_swift_package(prefix: &str, extra: &[(&str, &str)]) -> Repo {
    let manifest = format!("{prefix}Package.swift");
    let api = format!("{prefix}Sources/Geo/Api.swift");
    let caller = format!("{prefix}Sources/Geo/Caller.swift");
    let mut files = vec![
        (manifest.as_str(), GEO_MANIFEST),
        (api.as_str(), "public func area() -> Int { return 1 }\n"),
        (caller.as_str(), "func run() -> Int { return area() }\n"),
    ];
    files.extend_from_slice(extra);
    let repo = Repo::committed(&files);
    repo.write(&api, "public func area() -> Int { return 2 }\n");
    repo
}

/// The scope and `area`'s proven caller of a `--json area` report run in
/// `dir` below the checkout.
fn swift_scope_and_dependents(repo: &Repo, dir: &str) -> (Value, Vec<(String, String)>) {
    let report = repo.json_in(&repo.dir.path().join(dir), &["blast-radius", "--json", "area"]);
    let dependents = report["changes"][0]["dependents"]
        .as_array()
        .unwrap_or_else(|| panic!("{dir}: {report}"))
        .iter()
        .map(|dependent| (dependent["tier"].as_str().unwrap().to_string(), dependent["file"].as_str().unwrap().to_string()))
        .collect();
    let mut scope = report["scope"].clone();
    scope.as_object_mut().unwrap().remove("name");
    (scope, dependents)
}

#[test]
fn a_swift_package_is_the_scope_from_its_root() {
    let repo = edited_swift_package("", &[]);
    assert_eq!(swift_scope_and_dependents(&repo, "."), (
        serde_json::json!({"kind": "package", "path": "."}),
        vec![("resolved".to_string(), "Sources/Geo/Caller.swift".to_string())],
    ));
}

#[test]
fn a_swift_package_is_the_scope_from_a_source_directory() {
    let repo = edited_swift_package("", &[]);
    assert_eq!(swift_scope_and_dependents(&repo, "Sources/Geo"), (
        serde_json::json!({"kind": "package", "path": "."}),
        vec![("resolved".to_string(), "Sources/Geo/Caller.swift".to_string())],
    ));
}

const NODE_PARENT: [(&str, &str); 2] =
    [("web/package.json", "{\"name\": \"web\"}\n"), ("web/src/index.js", "export function web() {}\n")];

#[test]
fn a_swift_package_nested_in_a_node_package_is_outside_its_changes() {
    let repo = edited_swift_package("web/geo/", &NODE_PARENT);
    let report = repo.json_in(&repo.dir.path().join("web"), &["blast-radius", "--json"]);
    assert_eq!(report["scope"]["name"], "web", "{report}");
    assert_eq!(report["changes"], Value::Array(Vec::new()), "{report}");
}

#[test]
fn a_deleted_swift_package_nested_in_a_node_package_stays_outside_by_its_base_marker() {
    let repo = edited_swift_package("web/geo/", &NODE_PARENT);
    std::fs::remove_dir_all(repo.dir.path().join("web/geo")).unwrap();
    let report = repo.json_in(&repo.dir.path().join("web"), &["blast-radius", "--json"]);
    assert_eq!(report["changes"], Value::Array(Vec::new()), "{report}");
    assert_eq!(report["errors"], Value::Array(Vec::new()), "{report}");
}

/// Control: file-only selection is not package-scoped, so the edited inner
/// source's current function is counted.
#[test]
fn changed_files_counts_an_edited_source_of_a_nested_swift_package() {
    let repo = edited_swift_package("web/geo/", &NODE_PARENT);
    assert_eq!(repo.stdout(&["functions", "--changed-files", "--count"]), "1\n");
}

/// The declaration commands scan the nearest package, so from `Sources/Geo`
/// a Swift package's `Tests/` functions are counted too.
#[test]
fn declaration_commands_scan_the_whole_swift_package_from_a_source_directory() {
    let repo = edited_swift_package("", &[("Tests/GeoTests/AreaTests.swift", "func testArea() -> Int { return area() }\n")]);
    let output = repo.hug_in(&repo.dir.path().join("Sources/Geo"), &["functions", "--count"]);
    assert_eq!(crate::stdout_of(output, &["functions", "--count"]), "3\n");
}

#[test]
fn rust_impl_trait_spellings_are_distinct_in_every_blast_radius_projection() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod api;\npub mod child;\n"),
        ("src/api.rs", "pub trait Shape<T> {}\n"),
        ("src/child.rs", "use crate::api::Shape;\npub struct Kid;\nuse self::Kid as Alias;\nimpl Shape<u8> for Kid {}\nimpl Shape<u16> for Alias {}\n"),
    ]);
    repo.write("src/api.rs", "/// A shape.\npub trait Shape<T> {}\n");
    let expected = [("Shape<u8>", 4, 6), ("Shape<u16>", 5, 6)];
    fn assert_sites(dependents: &Value, expected: [(&str, u64, u64); 2]) {
        let rows = dependents.as_array().expect("dependents");
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0]["owner"]["qualified_name"], "Kid");
        let sites = rows[0]["evidence"].as_array().unwrap();
        assert_eq!(sites.iter().map(|site| {
            assert_eq!(site["kind"], "implements");
            (site["written"].as_str().unwrap(), site["span"]["start"]["line"].as_u64().unwrap(), site["span"]["start"]["column"].as_u64().unwrap())
        }).collect::<Vec<_>>(), expected);
    }
    for args in [
        &["blast-radius", "--no-cache", "--json", "Shape"][..],
        &["blast-radius", "--json", "Shape"][..],
        &["blast-radius", "--json", "Shape"][..],
    ] {
        let report = repo.json(args);
        let shape = &report["changes"][0];
        assert_eq!(shape["name"], "Shape");
        assert_sites(&shape["dependents"], expected);
    }
    let lines = repo.stdout(&["blast-radius", "--jsonl", "Shape"]);
    let line = lines.lines().map(json_of).find(|line| line["change"]["name"] == "Shape").unwrap();
    assert_sites(&line["change"]["dependents"], expected);

    let plain = repo.stdout(&["blast-radius", "--plain", "Shape"]);
    assert_eq!(plain.lines().filter(|line| line.starts_with("      - ")).collect::<Vec<_>>(), [
        "      - src/child.rs#Kid 2:1 — Implements Shape<u8> 4:6, Implements Shape<u16> 5:6",
    ]);
    let refs = repo.json(&["refs", "--json", "Shape", "src/api.rs"]);
    let file = &refs["files"][1];
    assert_eq!(file["file"], "src/child.rs");
    assert_eq!(file["resolved"].as_array().unwrap().iter().map(|site| {
        assert_eq!(site["owner"]["qualified_name"], "src/child.rs#Kid");
        (site["written"].as_str().unwrap(), site["span"]["start"]["line"].as_u64().unwrap(), site["span"]["start"]["column"].as_u64().unwrap())
    }).collect::<Vec<_>>(), expected);
}

#[test]
fn review10_edition_malformed_value_is_located_before_reporting() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2018\"\n"),
        ("src/lib.rs", "pub fn pick() -> u8 { 8 }"),
    ]);
    repo.write("Cargo.toml", "[package]\nname = \"demo\"\nedition = 2018\n");
    repo.write("src/lib.rs", "pub fn pick() -> u8 { 9 }");
    let output = repo.hug(&["blast-radius", "--json"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Cargo.toml at /package/edition (line 3 column 11)"), "{stderr}");
}

#[test]
fn cargo_target_override_proves_only_selected_caller_and_relay_in_every_cache_mode() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n\n[[bin]]\nname = \"probe\"\npath = \"tools/app.rs\"\nedition = \"2018\"\n"),
        ("src/lib.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/bin/probe.rs", "pub fn flat() -> u8 { demo::pick() }\nfn main() { flat(); }"),
        ("tools/app.rs", "pub fn real() -> u8 { demo::pick() }\nfn main() { real(); }"),
    ]);
    repo.write("src/lib.rs", "pub fn pick() -> u8 { 9 }");
    let args = ["blast-radius", "--json", "--depth", "2", "--include", "name-only", "pick"];
    let mut uncached = args.to_vec();
    uncached.push("--no-cache");
    let expected = [
        ("name_only", "src/bin/probe.rs", "flat", 1, "demo::pick", Some("module_not_in_tree")),
        ("resolved", "tools/app.rs", "main", 2, "real", None),
        ("resolved", "tools/app.rs", "real", 1, "demo::pick", None),
    ];
    let mut initial = None;
    for args in [&uncached[..], &args, &args] {
        let report = repo.json(args);
        assert_eq!(report["changes"].as_array().unwrap().len(), 1, "{report}");
        assert_eq!(report["changes"][0]["name"], "pick");
        let mut rows: Vec<_> = report["changes"][0]["dependents"].as_array().unwrap().iter().map(|row| {
            assert_eq!(row["dangling"], false, "{row}");
            let [site] = row["evidence"].as_array().unwrap().as_slice() else { panic!("{row}") };
            assert_eq!(site["kind"], "call");
            (
                row["tier"].as_str().unwrap(), row["file"].as_str().unwrap(), row["owner"]["qualified_name"].as_str().unwrap(),
                row["distance"].as_u64().unwrap(), site["written"].as_str().unwrap(), site["limit"].as_str(),
            )
        }).collect();
        rows.sort_unstable();
        assert_eq!(rows, expected, "{report}");
        if let Some(initial) = &initial {
            assert_eq!(&report, initial);
        } else {
            initial = Some(report);
        }
    }
}

#[test]
fn cargo_build_invalid_and_unsupported_configurations_are_located() {
    let manifest = "[package]\nname = \"demo\"\nedition = \"2021\"\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", manifest), ("src/lib.rs", "pub fn library() {}"),
        ("build.rs", "mod helper;\nfn main() { helper::pick(); }"),
        ("helper.rs", "pub fn pick() { let _ = 8; }"),
    ]);
    repo.write("helper.rs", "pub fn pick() { let _ = 9; }");
    let args = ["blast-radius", "--json", "--include", "name-only", "pick"];
    let report = repo.json(&args);
    let [row] = report["changes"][0]["dependents"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_eq!(row["tier"], "resolved");
    assert_eq!((row["file"].as_str(), row["owner"]["qualified_name"].as_str()), (Some("build.rs"), Some("main")));
    assert_eq!(row["evidence"][0]["written"], "helper::pick");
    repo.write("Cargo.toml", &format!("{manifest}build = 1\n"));
    let output = repo.hug(&args);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Cargo.toml at /package/build (line 4 column 9)"), "{stderr}");
    repo.write("Cargo.toml", &format!("{manifest}build = []\n"));
    let report = repo.json(&args);
    let [row] = report["changes"][0]["dependents"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_eq!(row["tier"], "name_only");
    assert_eq!((row["file"].as_str(), row["owner"]["qualified_name"].as_str()), (Some("build.rs"), Some("main")));
    assert_eq!(row["evidence"][0]["limit"], "unsupported_config");
    assert_eq!(report["coverage"]["config_limits"], serde_json::json!([
        {"file": "Cargo.toml", "pointer": "/package/build", "line": 4, "column": 9,
            "reason": "multiple build scripts require an unstable Cargo feature"}
    ]));

    let symbols = repo.json(&["symbols", "--json-full", "build.rs"]);
    let [file] = symbols["indexes"].as_array().unwrap().as_slice() else { panic!("{symbols}") };
    let uses: Vec<_> = file["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["qualified_name"] == "helper::pick")
        .collect();
    assert_eq!(uses.len(), 1, "{symbols}");
    assert_eq!(uses[0]["owner"]["name"], "main");
    assert!(uses[0]["target"]["id"].is_null());
}

#[test]
fn shared_module_blast_radius_is_limited_with_disabled_cold_and_warm_caches() {
    for root in ["pub mod right;\npub mod left;\n", "pub mod left;\npub mod right;\n"] {
        let repo = Repo::committed(&[
            ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
            ("src/lib.rs", root),
            ("src/left.rs", "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 8 }\n"),
            ("src/right.rs", "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 9 }\n"),
            ("src/shared.rs", "pub fn run() -> u8 { super::pick() }\npub fn relay() -> u8 { run() }\n"),
        ]);
        repo.write("src/left.rs", "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 10 }\n");
        let args = ["blast-radius", "--json", "--depth", "2", "--file", "src/left.rs", "pick"];
        let mut uncached = args.to_vec();
        uncached.push("--no-cache");
        let offline = repo.json(&uncached);
        let [seed] = offline["changes"].as_array().unwrap().as_slice() else { panic!("{offline}") };
        assert_eq!(seed["name"], "pick");
        let [row] = seed["dependents"].as_array().unwrap().as_slice() else { panic!("{offline}") };
        assert_eq!(row["file"], "src/shared.rs");
        assert_eq!(row["owner"]["qualified_name"], "run");
        assert_eq!(row["tier"], "name_only");
        assert_eq!(row["distance"], 1);
        assert_eq!(row["dangling"], false);
        let [site] = row["evidence"].as_array().unwrap().as_slice() else { panic!("{row}") };
        assert_eq!(site["kind"], "call");
        assert_eq!(site["written"], "super::pick");
        assert_eq!(site["limit"], "ambiguous_module_route");
        assert_eq!(site["span"]["start"], serde_json::json!({"line": 1, "column": 29}));
        assert_eq!(repo.json(&args), offline);
        assert_eq!(repo.json(&args), offline);
    }
}

#[test]
fn inline_path_blast_radius_selects_the_same_child_with_disabled_cold_and_warm_cache() {
    use tree_hugger::cache::{CacheLookup, SymbolCache};
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let selected = "src/wiring/inner.rs";
    let stale = "src/scope/inner.rs";
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "#[path = \"wiring\"] pub mod scope { pub mod inner; }\npub mod entry;"),
        (selected, "pub fn pick() -> u8 { 8 }"),
        (stale, "pub fn pick() -> u8 { 7 }"),
        ("src/entry.rs", "use crate::scope::inner::pick as chosen;\n\
            pub fn direct() -> u8 { crate::scope::inner::pick() }\n\
            pub fn alias() -> u8 { chosen() }\n\
            pub fn relay() -> u8 { direct() + alias() }"),
    ]);
    repo.write(selected, "pub fn pick() -> u8 { 9 }");
    repo.write(stale, "pub fn pick() -> u8 { 10 }");

    let args = ["blast-radius", "--json", "--depth", "2", "--file", selected, "--file", stale, "pick"];
    let mut no_cache = args.to_vec();
    no_cache.push("--no-cache");
    let uncached = repo.json(&no_cache);
    let changes = uncached["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2, "{uncached}");
    let seed = |file| changes.iter().find(|entry| entry["current"]["path"] == file).unwrap_or_else(|| panic!("{uncached}"));
    let [direct, alias, relay] = seed(selected)["dependents"].as_array().unwrap().as_slice() else { panic!("{uncached}") };
    for (row, owner, tier, distance, count) in [
        (direct, "direct", "resolved", 1, 1),
        (alias, "alias", "resolved", 1, 1),
        (relay, "relay", "resolved", 2, 2),
    ] {
        assert_eq!(row["file"], "src/entry.rs");
        assert_eq!(row["owner"]["qualified_name"], owner);
        assert_eq!(row["tier"], tier);
        assert_eq!(row["distance"], distance);
        assert_eq!(row["dangling"], false);
        assert_eq!(row["evidence"].as_array().unwrap().len(), count);
    }
    for (site, written, line, column) in [
        (&direct["evidence"][0], "crate::scope::inner::pick", 2, 46),
        (&alias["evidence"][0], "chosen", 3, 24),
        (&relay["evidence"][0], "direct", 4, 24),
        (&relay["evidence"][1], "alias", 4, 35),
    ] {
        assert_eq!(site["kind"], "call");
        assert_eq!(site["written"], written);
        assert_eq!(site["span"]["start"], serde_json::json!({"line": line, "column": column}));
        assert!(site["limit"].is_null(), "{site}");
    }
    assert_eq!(seed(stale)["dependents"], serde_json::json!([]));

    let db = crate::db_in(repo.temp.path());
    assert!(!db.exists());
    assert_eq!(repo.json(&args), uncached);
    {
        let cache = SymbolCache::open(db);
        let source = SourceFile::read(repo.dir.path().join("src/entry.rs")).unwrap();
        let query = SymbolQuery::new().capabilities([
            Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Occurrences,
        ]);
        assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
    }
    assert_eq!(repo.json(&args), uncached);

    repo.write(selected, "pub fn pick() -> u8 { 8 }");
    repo.write(stale, "");
    let stale_removal = repo.json(&no_cache);
    let [removal] = stale_removal["changes"].as_array().unwrap().as_slice() else {
        panic!("only the stale removal should remain: {stale_removal}");
    };
    assert_eq!(removal["base"]["path"], stale);
    assert_eq!(removal["change"], "removed");
    assert_eq!(removal["dependents"], serde_json::json!([]));
}

#[test]
fn impl_availability_blast_radius_json_withholds_dangling_and_depth() {
    let root = "pub mod entry;
#[cfg(feature = \"alt\")] mod gated;
pub struct Value;
pub trait Fallback { fn pick(&self) -> u8; }
";
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", &format!("{root}impl Fallback for Value {{ fn pick(&self) -> u8 {{ 1 }} }}")),
        ("src/gated.rs", "impl crate::Value { pub fn pick(&self) -> u8 { 2 } }"),
        ("src/entry.rs", "use crate::{Fallback, Value};
pub fn dot(v: &Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn relay(v: &Value) -> u8 { dot(v) + qualified(v) }
"),
    ]);
    let report = || repo.json(&["blast-radius", "--json", "--no-cache", "--depth", "2", "--file", "src/gated.rs", "pick"]);
    let limited = |report: &serde_json::Value, change| {
        let [seed] = report["changes"].as_array().unwrap().as_slice() else { panic!("{report}") };
        assert_eq!(seed["change"], change);
        let [dot, qualified] = seed["dependents"].as_array().unwrap().as_slice() else { panic!("{report}") };
        for (row, owner, written, line, column) in [
            (dot, "dot", "v.pick", 2, 33),
            (qualified, "qualified", "Value::pick", 3, 44),
        ] {
            assert_eq!(row["file"], "src/entry.rs");
            assert_eq!(row["owner"]["qualified_name"], owner);
            assert_eq!(row["tier"], "name_only");
            assert_eq!(row["distance"], 1);
            assert_eq!(row["dangling"], false);
            let [evidence] = row["evidence"].as_array().unwrap().as_slice() else { panic!("{row}") };
            assert_eq!(evidence["kind"], "call");
            assert_eq!(evidence["written"], written);
            assert_eq!(evidence["limit"], "multiple_member_candidates");
            assert_eq!(evidence["span"]["start"], serde_json::json!({"line": line, "column": column}));
        }
    };

    repo.write("src/gated.rs", "impl crate::Value { pub fn pick(&self) -> u8 { 3 } }");
    limited(&report(), "modified");
    repo.write("src/gated.rs", "");
    let surviving = report();
    assert_eq!(surviving["changes"][0]["change"], "removed");
    assert_eq!(surviving["changes"][0]["dependents"], serde_json::json!([]));
    repo.write("src/lib.rs", root);
    limited(&report(), "removed");
}

const IMPL_SELF_ALIAS_ARGS: [&str; 6] = ["blast-radius", "--depth", "2", "--file", "src/gated.rs", "pick"];

fn impl_self_alias_report_fixture() -> Repo {
    let method = "impl crate::Wrapper { pub fn pick(&self) -> u8 { 2 } }";
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", r#"pub mod entry;
#[cfg(feature = "alt")] mod gated;
pub struct Target;
impl Target { pub fn pick(&self) -> u8 { 1 } }
pub struct Wrapper;
type Access = Wrapper;
impl core::ops::Deref for Access {
    type Target = Target;
    fn deref(&self) -> &Self::Target { &Target }
}
"#),
        ("src/gated.rs", method),
        ("src/entry.rs", "use crate::Wrapper;
pub fn dot(v: &Wrapper) -> u8 { v.pick() }
impl Wrapper { pub fn own(&self) -> u8 { self.pick() } }
pub fn relay(v: &Wrapper) -> u8 { dot(v) + v.own() }
"),
    ]);
    repo.write("src/gated.rs", &method.replace("{ 2 }", "{ 3 }"));
    repo
}

fn assert_impl_self_alias_report(seed: &Value) {
    assert_eq!(seed["name"], "pick");
    assert_eq!(seed["coverage"]["name_only_counts"], serde_json::json!({"occurrences": 2, "files": 1}));
    assert_eq!(seed["coverage"]["name_only_listed"], true);
    let [dot, own] = seed["dependents"].as_array().unwrap().as_slice() else { panic!("{seed}") };
    for (row, owner, written, line, column) in [
        (dot, "dot", "v.pick", 2, 35),
        (own, "Wrapper::own", "self.pick", 3, 47),
    ] {
        assert_eq!(row["file"], "src/entry.rs");
        assert_eq!(row["owner"]["qualified_name"], owner);
        assert_eq!(row["tier"], "name_only");
        assert_eq!(row["distance"], 1);
        assert_eq!(row["dangling"], false);
        let [site] = row["evidence"].as_array().unwrap().as_slice() else { panic!("{row}") };
        assert_eq!(site["kind"], "call");
        assert_eq!(site["written"], written);
        assert_eq!(site["span"]["start"], serde_json::json!({"line": line, "column": column}));
        assert_eq!(site["limit"], "conditional_declaration");
    }
}

#[test]
fn impl_self_alias_limits_the_same_sites_in_json_jsonl_and_plain() {
    let repo = impl_self_alias_report_fixture();
    let run = |format| repo.stdout(&[IMPL_SELF_ALIAS_ARGS.as_slice(), &[format, "--no-cache"]].concat());
    let report = json_of(&run("--json"));
    let [seed] = report["changes"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_impl_self_alias_report(seed);

    let lines = run("--jsonl");
    let [line] = lines.lines().collect::<Vec<_>>()[..] else { panic!("{lines}") };
    let line = json_of(line);
    assert_impl_self_alias_report(&line["change"]);
    assert_eq!(&line["change"], seed);

    let plain = run("--plain");
    assert!(plain.lines().any(|line| line.trim() == "name_only"), "{plain}");
    let rows: Vec<_> = plain.lines().filter(|line| line.starts_with("      - ")).collect();
    assert_eq!(rows, [
        "      - src/entry.rs#dot 2:1 — Call v.pick 2:35",
        "      - src/entry.rs#Wrapper::own 3:16 — Call self.pick 3:47",
    ], "{plain}");
}

#[test]
fn impl_self_alias_limits_sites_with_disabled_cold_and_warm_cache() {
    use tree_hugger::cache::{CacheLookup, SymbolCache};
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let repo = impl_self_alias_report_fixture();
    let args = [IMPL_SELF_ALIAS_ARGS.as_slice(), &["--json"]].concat();
    let uncached = repo.json(&[args.as_slice(), &["--no-cache"]].concat());
    let [seed] = uncached["changes"].as_array().unwrap().as_slice() else { panic!("{uncached}") };
    assert_impl_self_alias_report(seed);

    let db = crate::db_in(repo.temp.path());
    assert!(!db.exists());
    assert_eq!(repo.json(&args), uncached);
    {
        let cache = SymbolCache::open(db);
        let source = SourceFile::read(repo.dir.path().join("src/entry.rs")).unwrap();
        let query = SymbolQuery::new().capabilities([
            Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Occurrences,
        ]);
        assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
    }
    assert_eq!(repo.json(&args), uncached);
}

const EARLIER_SAME_TRAIT_ARGS: [&str; 6] = ["blast-radius", "--depth", "2", "--file", "src/lib.rs", "pick"];

fn earlier_same_trait_report_fixture() -> Repo {
    let root = "mod other;
pub mod entry;
pub struct Value;
pub trait Picks { fn pick(&self) -> u8 { 2 } }
impl Picks for Value { fn pick(&self) -> u8 { 1 } }
";
    let repo = Repo::committed(&[
        ("Cargo.toml", r#"[package]
name = "demo"
edition = "2021"
"#),
        ("src/lib.rs", root),
        ("src/other.rs", "use crate::{Picks, Value};
type Alias<'a> = &'a Value;
impl Picks for Alias<'_> { fn pick(&self) -> u8 { 3 } }
"),
        ("src/entry.rs", "use crate::{Picks, Value};
pub fn dot(v: &&Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn relay(v: &&Value) -> u8 { dot(v) }
"),
    ]);
    repo.write("src/lib.rs", &root.replace("{ 1 }", "{ 4 }"));
    repo
}

fn assert_limited_dot_report(seed: &Value, method: &str, dot_column: u32, qualified_column: u32) {
    assert_eq!(seed["name"], method);
    assert_eq!(seed["coverage"]["name_only_counts"], serde_json::json!({"occurrences": 1, "files": 1}));
    assert_eq!(seed["coverage"]["name_only_listed"], true);
    let [qualified, dot] = seed["dependents"].as_array().unwrap().as_slice() else { panic!("{seed}") };
    for (row, owner, tier, written, line, column, limit) in [
        (qualified, "qualified", "resolved", format!("Value::{method}"), 3, qualified_column, Value::Null),
        (dot, "dot", "name_only", format!("v.{method}"), 2, dot_column, Value::from("multiple_member_candidates")),
    ] {
        assert_eq!(row["file"], "src/entry.rs");
        assert_eq!(row["owner"]["qualified_name"], owner);
        assert_eq!(row["tier"], tier);
        assert_eq!(row["distance"], 1);
        assert_eq!(row["dangling"], false);
        let [site] = row["evidence"].as_array().unwrap().as_slice() else { panic!("{row}") };
        assert_eq!(site["kind"], "call");
        assert_eq!(site["written"], written);
        assert_eq!(site["span"]["start"], serde_json::json!({"line": line, "column": column}));
        assert_eq!(site["limit"], limit);
    }
}

#[test]
fn earlier_same_trait_alias_limits_the_dot_in_json_jsonl_and_plain() {
    let repo = earlier_same_trait_report_fixture();
    let run = |format| repo.stdout(&[EARLIER_SAME_TRAIT_ARGS.as_slice(), &[format, "--no-cache"]].concat());
    let report = json_of(&run("--json"));
    let [seed] = report["changes"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_limited_dot_report(seed, "pick", 34, 44);

    let jsonl = run("--jsonl");
    let [line] = jsonl.lines().collect::<Vec<_>>()[..] else { panic!("{jsonl}") };
    assert_eq!(&json_of(line)["change"], seed);

    let plain = run("--plain");
    let rows: Vec<_> = plain.lines().filter(|line| {
        matches!(line.trim(), "resolved" | "name_only") || line.starts_with("      - ")
    }).collect();
    assert_eq!(rows, [
        "    resolved",
        "      - src/entry.rs#qualified 3:1 — Call Value::pick 3:44",
        "    name_only",
        "      - src/entry.rs#dot 2:1 — Call v.pick 2:34",
    ], "{plain}");
}

#[test]
fn earlier_same_trait_alias_keeps_the_limited_dot_across_cache_states() {
    use tree_hugger::cache::{CacheLookup, SymbolCache};
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let repo = earlier_same_trait_report_fixture();
    let args = [EARLIER_SAME_TRAIT_ARGS.as_slice(), &["--json"]].concat();
    let uncached = repo.json(&[args.as_slice(), &["--no-cache"]].concat());
    let [seed] = uncached["changes"].as_array().unwrap().as_slice() else { panic!("{uncached}") };
    assert_limited_dot_report(seed, "pick", 34, 44);

    let db = crate::db_in(repo.temp.path());
    assert!(!db.exists());
    assert_eq!(repo.json(&args), uncached);
    let dump = repo.json(&["cache", "dump", "src/entry.rs"]);
    assert!(dump["sections"].as_array().unwrap().iter().any(|section| section["kind"] == "occurrences"), "{dump}");
    {
        let cache = SymbolCache::open(db);
        let source = SourceFile::read(repo.dir.path().join("src/entry.rs")).unwrap();
        let query = SymbolQuery::new().capabilities([
            Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Occurrences,
        ]);
        assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
    }
    assert_eq!(repo.json(&args), uncached);
}

const STANDARD_ITERATOR_ARGS: [&str; 6] = ["blast-radius", "--depth", "2", "--file", "src/lib.rs", "count"];

fn standard_iterator_report_fixture() -> Repo {
    let root = "pub mod entry;
pub struct Value;
impl Iterator for Value {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
    fn count(self) -> usize { 1 }
}
";
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", root),
        ("src/entry.rs", "use crate::Value;
pub fn dot(v: &mut Value) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
pub fn relay(v: &mut Value) -> usize { dot(v) }
"),
    ]);
    repo.write("src/lib.rs", &root.replace("{ 1 }", "{ 4 }"));
    repo
}

#[test]
fn standard_iterator_blast_radius_preserves_the_limited_dot_in_all_report_formats() {
    let repo = standard_iterator_report_fixture();
    let run = |format| repo.stdout(&[STANDARD_ITERATOR_ARGS.as_slice(), &[format, "--no-cache"]].concat());
    let report = json_of(&run("--json"));
    let [seed] = report["changes"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_limited_dot_report(seed, "count", 40, 46);

    let jsonl = run("--jsonl");
    let [line] = jsonl.lines().collect::<Vec<_>>()[..] else { panic!("{jsonl}") };
    assert_eq!(&json_of(line)["change"], seed);

    let plain = run("--plain");
    let rows: Vec<_> = plain.lines().filter(|line| {
        matches!(line.trim(), "resolved" | "name_only") || line.starts_with("      - ")
    }).collect();
    assert_eq!(rows, [
        "    resolved",
        "      - src/entry.rs#qualified 3:1 — Call Value::count 3:46",
        "    name_only",
        "      - src/entry.rs#dot 2:1 — Call v.count 2:40",
    ], "{plain}");
}

#[test]
fn standard_iterator_blast_radius_reuses_the_written_occurrence_across_cache_states() {
    use tree_hugger::cache::{CacheLookup, SymbolCache};
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let repo = standard_iterator_report_fixture();
    let args = [STANDARD_ITERATOR_ARGS.as_slice(), &["--json"]].concat();
    let uncached = repo.json(&[args.as_slice(), &["--no-cache"]].concat());
    let [seed] = uncached["changes"].as_array().unwrap().as_slice() else { panic!("{uncached}") };
    assert_limited_dot_report(seed, "count", 40, 46);

    let db = crate::db_in(repo.temp.path());
    assert!(!db.exists());
    assert_eq!(repo.json(&args), uncached);
    let dump = repo.json(&["cache", "dump", "src/entry.rs"]);
    assert!(dump["sections"].as_array().unwrap().iter().any(|section| section["kind"] == "occurrences"), "{dump}");
    {
        let cache = SymbolCache::open(db);
        let source = SourceFile::read(repo.dir.path().join("src/entry.rs")).unwrap();
        let query = SymbolQuery::new().capabilities([
            Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Occurrences,
        ]);
        assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
    }
    assert_eq!(repo.json(&args), uncached);
}

// ─── Runnable tests ──────────────────────────────────────────────────────

/// A Cargo package whose tests exercise every way a test is selected and
/// placed: a unit test, an integration test two steps away through `wrap`,
/// a `harness = false` target, an `rstest` family, and a file whose only use
/// of `Point` has no declaration owner.
const SUITE: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[package]\nname = \"demo\"\nedition = \"2021\"\n\n[dev-dependencies]\nrstest = \"0.25\"\n\n\
         [[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n",
    ),
    (
        "src/lib.rs",
        "pub fn helper(x: u32) -> u32 {\n    x + 1\n}\n\npub struct Point;\n\n#[cfg(test)]\nmod tests {\n    \
         #[test]\n    fn helper_adds() {\n        assert_eq!(super::helper(1), 2);\n    }\n}\n",
    ),
    ("tests/it.rs", "fn wrap() -> u32 {\n    demo::helper(2)\n}\n\n#[test]\nfn integration() {\n    assert_eq!(wrap(), 3);\n}\n"),
    ("tests/custom.rs", "#[test]\nfn custom_case() {\n    demo::helper(1);\n}\n\nfn main() {}\n"),
    (
        "tests/family.rs",
        "use rstest::rstest;\n\n#[rstest]\n#[case(1)]\n#[case(2)]\nfn cases(#[case] value: u32) {\n    \
         assert!(demo::helper(value) > 1);\n}\n",
    ),
    ("tests/fallback.rs", "pub trait Local {}\n\nimpl Local for demo::Point {}\n\n#[test]\nfn one() {}\n"),
];

/// [`SUITE`] with `helper`'s body, `Point`'s shape and the unit test's
/// assertion edited: three changes, one of them a test.
fn suite() -> Repo {
    let repo = Repo::committed(SUITE);
    let lib = SUITE[1].1.replace("x + 1", "x + 2").replace("pub struct Point;", "pub struct Point(u8);");
    repo.write("src/lib.rs", &lib.replace("helper(1), 2)", "helper(1), 3)"));
    repo
}

/// The change named `name` of a `--json` report.
fn change<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|change| change["name"] == name)
        .unwrap_or_else(|| panic!("no change {name}: {report}"))
}

/// `(file, qualified name, selection, distance, tier, filter or unplaced
/// reason)` of every test of a change.
fn test_rows(change: &Value) -> Vec<(String, String, String, u64, String, String)> {
    change["tests"]
        .as_array()
        .unwrap_or_else(|| panic!("tests were not searched: {change}"))
        .iter()
        .map(|test| {
            let text = |value: &Value| value.as_str().unwrap_or("-").to_string();
            let placement = &test["placement"];
            let placed = match placement["state"].as_str() {
                Some("placed") => text(&placement["nextest"]["filter"]),
                _ => format!("unplaced {}", text(&placement["reason"])),
            };
            (
                text(&test["file"]),
                text(&test["owner"]["qualified_name"]),
                text(&test["selection"]),
                test["distance"].as_u64().unwrap(),
                text(&test["tier"]),
                placed,
            )
        })
        .collect()
}

/// Every `file` and `root` string under `value`, which must be
/// checkout-relative with forward slashes on every host.
fn assert_relative_paths(value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if let (true, Some(path)) = (key == "file" || key == "root", inner.as_str()) {
                    let drive = path.as_bytes().get(1) == Some(&b':');
                    assert!(!path.starts_with('/') && !drive && !path.contains('\\'), "{key}: {path}");
                }
                assert_relative_paths(inner);
            }
        }
        Value::Array(items) => items.iter().for_each(assert_relative_paths),
        _ => {}
    }
}

/// The three selections, a prefix-matched `rstest` family and an unplaced
/// `harness = false` test, in the listing and in JSON, with every JSON
/// Lines change equal to its envelope change.
#[test]
fn reached_tests_carry_their_selection_witness_and_placement_in_every_report() {
    let repo = suite();
    let text = repo.stdout(&["blast-radius", "--plain", "--depth", "2"]);
    for block in [
        "    Tests (depth 2)\n\
         \x20     - src/lib.rs#tests::helper_adds 10:5 reference path, 1 step, established\n\
         \x20       via src/lib.rs#tests::helper_adds Usage super::helper 11:27\n\
         \x20       nextest: package(=demo) & kind(lib) & binary(=demo) & test(=tests::helper_adds)\n\
         \x20     - tests/custom.rs#custom_case 2:1 reference path, 1 step, resolved\n\
         \x20       via tests/custom.rs#custom_case Call demo::helper 3:11\n\
         \x20       unplaced: unsupported_harness in test custom\n\
         \x20     - tests/family.rs#cases 6:1 reference path, 1 step, resolved\n\
         \x20       via tests/family.rs#cases Usage demo::helper 7:19\n\
         \x20       nextest: package(=demo) & kind(test) & binary(=family) & test(/^cases($|::)/)\n\
         \x20     - tests/it.rs#integration 6:1 reference path, 2 steps, resolved\n\
         \x20       via tests/it.rs#wrap Call demo::helper 2:11 → tests/it.rs#integration Usage wrap 7:16\n\
         \x20       nextest: package(=demo) & kind(test) & binary(=it) & test(=integration)\n\n",
        "    Tests (depth 2)\n\
         \x20     - tests/fallback.rs#one 6:1 file fallback, 1 step\n\
         \x20       via tests/fallback.rs (no declaration owner) Usage demo::Point 3:22\n\
         \x20       nextest: package(=demo) & kind(test) & binary(=fallback) & test(=one)\n\n",
        "    (no dependents found)\n\
         \x20   Tests (depth 2)\n\
         \x20     - src/lib.rs#tests::helper_adds 10:5 changed test\n\
         \x20       nextest: package(=demo) & kind(lib) & binary(=demo) & test(=tests::helper_adds)\n\n",
    ] {
        assert!(text.contains(block), "missing:\n{block}\nin:\n{text}");
    }
    assert!(!text.contains("Limits:"), "{text}");

    let report = repo.json(&["blast-radius", "--json", "--depth", "2"]);
    let row = |file: &str, name: &str, selection: &str, distance: u64, tier: &str, placed: &str| {
        (file.to_string(), name.to_string(), selection.to_string(), distance, tier.to_string(), placed.to_string())
    };
    assert_eq!(test_rows(change(&report, "helper")), [
        row("src/lib.rs", "tests::helper_adds", "reference_path", 1, "established",
            "package(=demo) & kind(lib) & binary(=demo) & test(=tests::helper_adds)"),
        row("tests/custom.rs", "custom_case", "reference_path", 1, "resolved", "unplaced unsupported_harness"),
        row("tests/family.rs", "cases", "reference_path", 1, "resolved",
            "package(=demo) & kind(test) & binary(=family) & test(/^cases($|::)/)"),
        row("tests/it.rs", "integration", "reference_path", 2, "resolved",
            "package(=demo) & kind(test) & binary(=it) & test(=integration)"),
    ]);
    assert_eq!(test_rows(change(&report, "Point")), [
        row("tests/fallback.rs", "one", "file_fallback", 1, "-", "package(=demo) & kind(test) & binary(=fallback) & test(=one)"),
    ]);
    assert_eq!(test_rows(change(&report, "helper_adds")), [
        row("src/lib.rs", "tests::helper_adds", "changed_test", 0, "-",
            "package(=demo) & kind(lib) & binary(=demo) & test(=tests::helper_adds)"),
    ]);
    for name in ["helper", "Point", "helper_adds"] {
        assert_eq!(change(&report, name)["test_discovery"], serde_json::json!({
            "status": "searched", "depth": 2, "include_name_only_test_paths": false,
            "name_only_helper_sites_unfollowed": 0, "unexpanded_helpers": 0,
            "ownerless_sites_without_tests": 0, "unresolved_placement_sites": 0,
        }), "{name}");
    }

    let tests = change(&report, "helper")["tests"].as_array().unwrap();
    // The unplaced row keeps its target facts but has no selector.
    assert_eq!(tests[1]["placement"], serde_json::json!({
        "state": "unplaced", "reason": "unsupported_harness",
        "nextest": {
            "package": "demo",
            "target": {"kind": "test", "name": "custom", "root": "tests/custom.rs", "test": true, "harness": false,
                "required_features": [], "proc_macro": false},
            "test_name": null, "name_match": null, "filter": null,
        },
    }));
    assert_eq!(tests[2]["placement"]["nextest"]["name_match"], "prefix");
    assert_eq!(tests[2]["placement"]["nextest"]["test_name"], "cases");
    assert_eq!(tests[0]["placement"]["nextest"]["name_match"], "exact");
    assert_eq!(tests[0]["placement"]["reason"], Value::Null);
    assert_eq!(tests[0]["owner"]["is_runnable_test"], true);
    // The witness runs from the change toward the test, one step per edge.
    let witness: Vec<(&str, &str, &str, &str)> = tests[3]["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| {
            (
                step["file"].as_str().unwrap(),
                step["owner"]["qualified_name"].as_str().unwrap(),
                step["site"]["kind"].as_str().unwrap(),
                step["site"]["written"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(witness, [("tests/it.rs", "wrap", "call", "demo::helper"), ("tests/it.rs", "integration", "usage", "wrap")]);
    assert_eq!(tests[3]["evidence"][0]["owner"]["is_runnable_test"], false, "the helper `wrap` is no test");
    let fallback = &change(&report, "Point")["tests"][0];
    assert_eq!((&fallback["tier"], &fallback["evidence"][0]["owner"]), (&Value::Null, &Value::Null));
    assert_eq!(change(&report, "helper_adds")["tests"][0]["evidence"], serde_json::json!([]));
    assert_eq!(report["coverage"]["test_search"], serde_json::json!({"limited_files": [], "inaccessible": [], "config_limits": []}));
    for change in report["changes"].as_array().unwrap() {
        assert_relative_paths(&change["tests"]);
    }

    let lines: Vec<Value> = repo.stdout(&["blast-radius", "--jsonl", "--depth", "2"]).lines().map(json_of).collect();
    let changes = report["changes"].as_array().unwrap();
    assert_eq!(lines.len(), changes.len());
    for (line, change) in lines.iter().zip(changes) {
        assert_eq!(&line["change"], change);
        assert_eq!(line["coverage"]["test_search"], report["coverage"]["test_search"]);
        assert_eq!(line["coverage"], report["coverage"]);
        assert_eq!(line["report_schema_version"], 2);
    }
}

/// Cold, warm and uncached runs, with one and four workers, report the same
/// tests.
#[test]
fn reached_tests_are_identical_across_workers_and_cache_states() {
    let repo = suite();
    let args = ["blast-radius", "--json", "--depth", "2"];
    let run = |workers: &str, extra: &[&str]| {
        let args = [args.as_slice(), extra].concat();
        let output = run_hug_env(repo.temp.path(), repo.dir.path(), &args, &[("RAYON_NUM_THREADS", workers)]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        output.stdout
    };
    let tests = |stdout: &[u8]| -> Vec<Value> {
        let report = json_of(std::str::from_utf8(stdout).unwrap());
        report["changes"].as_array().unwrap().iter().map(|change| change["tests"].clone()).collect()
    };
    let db = crate::db_in(repo.temp.path());
    let uncached = run("1", &["--no-cache"]);
    assert!(!db.exists(), "--no-cache writes no database");
    let found = tests(&uncached);
    assert_eq!(found.iter().map(|list| list.as_array().unwrap().len()).collect::<Vec<_>>(), [4, 1, 1]);
    let cold = run("4", &[]);
    assert!(db.is_file());
    let warm = run("1", &[]);
    assert_eq!(tests(&cold), found, "cold");
    assert_eq!(tests(&warm), found, "warm");
    assert_eq!(cold, uncached);
    assert_eq!(warm, uncached);
}

/// An unrelated inline module inserted before the one that mounts a shared
/// test file leaves the route of a removed declaration's use unchanged, so
/// uncached and warm runs select the same historical test.
#[test]
fn an_inserted_sibling_keeps_a_removed_declarations_test_uncached_and_warm() {
    let mount = "mod checks {\n    #[path = \"../common/mod.rs\"]\n    mod common;\n}\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub fn value() -> u32 {\n    1\n}\n"),
        ("tests/a.rs", mount),
        ("tests/common/mod.rs", "#[test]\nfn t() {\n    demo::value();\n}\n"),
    ]);
    std::fs::create_dir_all(repo.dir.path().join("tests/checks")).unwrap();
    repo.write("src/lib.rs", "");
    repo.write("tests/a.rs", &format!("mod unrelated {{}}\n\n{mount}"));
    let args = ["blast-radius", "--json", "--depth", "3"];
    let uncached = repo.json(&[args.as_slice(), &["--no-cache"]].concat());
    repo.json(&args);
    let warm = repo.json(&args);
    let expected = [(
        "tests/common/mod.rs".to_string(),
        "t".to_string(),
        "reference_path".to_string(),
        1,
        "resolved".to_string(),
        "package(=demo) & kind(test) & binary(=a) & test(=checks::common::t)".to_string(),
    )];
    assert_eq!(test_rows(change(&uncached, "value")), expected);
    assert_eq!(warm, uncached);
}

/// `tests/common/mod.rs` is mounted by targets `a` and `b`. Target `a`
/// proves its `crate::value()`; target `b` binds it only with a feature, so
/// with `--include name-only-test-paths` its tests are `name_only`
/// candidates beside `a`'s proven ones, uncached and warm alike.
#[test]
fn an_uncertain_target_beside_a_proven_one_keeps_its_name_only_tests_uncached_and_warm() {
    let call = "#[test]\nfn {name}_test() {\n    common::shared();\n}\n";
    let test = |name: &str| call.replace("{name}", name);
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n\n[features]\nuse-demo = []\n"),
        ("src/lib.rs", "pub fn value() -> u32 {\n    1\n}\n"),
        ("tests/a.rs", &format!("mod common;\n\npub use demo::value;\n\n{}", test("a"))),
        (
            "tests/b.rs",
            &format!(
                "mod common;\n\n#[cfg(feature = \"use-demo\")]\npub use demo::value;\n#[cfg(not(feature = \"use-demo\"))]\npub fn value() -> u32 {{\n    7\n}}\n\n{}",
                test("b")
            ),
        ),
        ("tests/common/mod.rs", "pub fn shared() -> u32 {\n    crate::value()\n}\n\n#[test]\nfn in_common() {\n    shared();\n}\n"),
    ]);
    repo.write("src/lib.rs", "pub fn value() -> u32 {\n    2\n}\n");
    let args = ["blast-radius", "--json", "--depth", "3", "--include", "name-only-test-paths"];
    let uncached = repo.json(&[args.as_slice(), &["--no-cache"]].concat());
    repo.json(&args);
    let warm = repo.json(&args);
    let row = |file: &str, name: &str, tier: &str, filter: &str| {
        (file.to_string(), name.to_string(), "reference_path".to_string(), 2, tier.to_string(), filter.to_string())
    };
    assert_eq!(test_rows(change(&uncached, "value")), [
        row("tests/a.rs", "a_test", "resolved", "package(=demo) & kind(test) & binary(=a) & test(=a_test)"),
        row("tests/common/mod.rs", "in_common", "resolved", "package(=demo) & kind(test) & binary(=a) & test(=common::in_common)"),
        row("tests/b.rs", "b_test", "name_only", "package(=demo) & kind(test) & binary(=b) & test(=b_test)"),
        row("tests/common/mod.rs", "in_common", "name_only", "package(=demo) & kind(test) & binary(=b) & test(=common::in_common)"),
    ]);
    assert_eq!(warm, uncached);
}

/// `parse` has two candidate module files, so every use of it is
/// `name_only`: `direct` uses it, `via` only through `helper`; two ownerless
/// sites in `table.rs` and a test in `orphan.rs`, outside the module tree,
/// fill the other limits.
fn name_only_tests() -> Repo {
    let parse = |value: u8| format!("pub const fn parse() -> u8 {{\n    {value}\n}}\n");
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod foo;\nmod caller;\nmod table;\n"),
        ("src/foo.rs", &parse(1)),
        ("src/foo/mod.rs", &parse(3)),
        (
            "src/caller.rs",
            "use crate::foo::parse;\n\npub fn helper() -> u8 {\n    parse()\n}\n\n#[test]\nfn direct() {\n    parse();\n}\n\n\
             #[test]\nfn via() {\n    helper();\n}\n",
        ),
        ("src/table.rs", "const _: u8 = crate::foo::parse();\nconst _: u8 = crate::foo::parse();\n"),
        ("src/orphan.rs", "use crate::foo::parse;\n\n#[test]\nfn orphan() {\n    parse();\n}\n"),
    ]);
    repo.write("src/foo.rs", &parse(2));
    repo
}

/// The opt-in follows the name-only helper to `via` (at depth 2; at depth 1
/// it is a helper at the bound), while the ordinary dependents stay the
/// same; every nonzero limit is listed.
#[test]
fn name_only_test_paths_are_followed_on_request_and_limits_are_listed() {
    let repo = name_only_tests();
    let direct = "      - src/caller.rs#direct 8:1 reference path, 1 step, name_only\n\
                  \x20       via src/caller.rs#direct Call parse 9:5\n\
                  \x20       nextest: package(=demo) & kind(lib) & binary(=demo) & test(=caller::direct)\n\
                  \x20     - src/orphan.rs#orphan 4:1 reference path, 1 step, name_only\n\
                  \x20       via src/orphan.rs#orphan Call parse 5:5\n\
                  \x20       unplaced: no_crate_root\n";
    let rest = "2 sites without a declaration owner with no test in its file; \
                1 reference site with an unproved module placement.\n";
    let text = repo.stdout(&["blast-radius", "--plain"]);
    let expected = format!(
        "    Tests (depth 1)\n{direct}\
         \x20     Limits: 1 name_only helper site not followed (follow with --include name-only-test-paths); {rest}"
    );
    assert!(text.contains(&expected), "missing:\n{expected}\nin:\n{text}");
    let text = repo.stdout(&["blast-radius", "--plain", "--include", "name-only-test-paths"]);
    let expected = format!(
        "    Tests (depth 1, name-only paths followed)\n{direct}\
         \x20     Limits: 1 helper at the depth bound not expanded; {rest}"
    );
    assert!(text.contains(&expected), "missing:\n{expected}\nin:\n{text}");
    assert!(!text.contains("caller.rs#via"), "{text}");

    let off = repo.json(&["blast-radius", "--json", "--depth", "2"]);
    let on = repo.json(&["blast-radius", "--json", "--depth", "2", "--include", "name-only-test-paths"]);
    let (off, on) = (change(&off, "parse"), change(&on, "parse"));
    assert_eq!(off["dependents"], on["dependents"]);
    assert_eq!(off["coverage"], on["coverage"]);
    let names = |change: &Value| -> Vec<(String, String)> {
        test_rows(change).into_iter().map(|(_, name, _, distance, tier, _)| (format!("{name}@{distance}"), tier)).collect()
    };
    let name_only = |name: &str| (name.to_string(), "name_only".to_string());
    assert_eq!(names(off), [name_only("direct@1"), name_only("orphan@1")]);
    assert_eq!(names(on), [name_only("direct@1"), name_only("orphan@1"), name_only("via@2")]);
    let limits = |change: &Value| {
        let discovery = &change["test_discovery"];
        let count = |key: &str| discovery[key].as_u64().unwrap();
        (
            discovery["include_name_only_test_paths"].as_bool().unwrap(),
            count("name_only_helper_sites_unfollowed"),
            count("unexpanded_helpers"),
            count("ownerless_sites_without_tests"),
            count("unresolved_placement_sites"),
        )
    };
    assert_eq!(limits(off), (false, 1, 0, 2, 1));
    assert_eq!(limits(on), (true, 0, 0, 2, 1));
    let orphan = &on["tests"][1]["placement"];
    assert_eq!(orphan, &serde_json::json!({"state": "unplaced", "reason": "no_crate_root", "nextest": null}));
    assert_relative_paths(&on["tests"]);
}

/// A searched change with no test lists `[]`; formatting-only and
/// file-level changes are never searched (`null`), and `--no-dependents`
/// skips the search with no depth and no test-search coverage. `--count`
/// is unchanged.
#[test]
fn unsearched_and_empty_test_lists_are_told_apart() {
    let repo = parse_package();
    repo.write(
        "src/parse.rs",
        &format!("// a note\n{}", PARSE.replace("text.len()", "text.len() + 1").replace("    parse(\"x\")", "        parse(\"x\")")),
    );
    let include = ["blast-radius", "--include", "formatting-changes"];
    let status = |report: &Value| -> Vec<(String, Value, Value)> {
        report["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|change| {
                let discovery = &change["test_discovery"];
                (discovery["status"].as_str().unwrap().to_string(), discovery["depth"].clone(), change["tests"].clone())
            })
            .collect()
    };
    let row = |status: &str, depth: Value, tests: Value| (status.to_string(), depth, tests);
    let searched = repo.json(&[include.as_slice(), &["--json"]].concat());
    assert_eq!(entries(&searched), [
        ("symbol".into(), "modified".into(), "parse".into()),
        ("symbol".into(), "modified".into(), "run".into()),
        ("file_level".into(), String::new(), "src/parse.rs".into()),
    ]);
    assert_eq!(status(&searched), [
        row("searched", 1.into(), serde_json::json!([])),
        row("formatting_only", 1.into(), Value::Null),
        row("file_level", 1.into(), Value::Null),
    ]);
    assert!(searched["coverage"]["test_search"].is_object(), "{searched}");

    let skipped = repo.json(&[include.as_slice(), &["--json", "--no-dependents"]].concat());
    assert_eq!(status(&skipped), [
        row("skipped", Value::Null, Value::Null),
        row("formatting_only", Value::Null, Value::Null),
        row("file_level", Value::Null, Value::Null),
    ]);
    assert_eq!(skipped["coverage"]["test_search"], Value::Null);

    let text = repo.stdout(&[include.as_slice(), &["--plain"]].concat());
    assert_eq!(text.matches("Tests (depth 1)\n      (no tests found)\n").count(), 1, "{text}");
    let text = repo.stdout(&[include.as_slice(), &["--plain", "--no-dependents"]].concat());
    assert!(!text.contains("Tests"), "{text}");
    assert_eq!(repo.stdout(&[include.as_slice(), &["--count"]].concat()), "3\n");
}

/// The opt-in is listed in help and rejected where no dependents are
/// followed.
#[test]
fn name_only_test_paths_is_documented_and_needs_a_dependent_search() {
    let repo = parse_package();
    let help = repo.stdout(&["blast-radius", "--help"]);
    assert!(help.contains("name-only-test-paths"), "{help}");
    for other in ["--count", "--no-dependents"] {
        let output = repo.hug(&["blast-radius", "--include", "name-only-test-paths", other]);
        assert_eq!(output.status.code(), Some(2), "{other}");
        assert!(output.stdout.is_empty(), "{other}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("`--include name-only-test-paths` follows dependents to tests, and `{other}` searches none")),
            "{stderr}"
        );
    }
}
