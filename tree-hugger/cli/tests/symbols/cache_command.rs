//! `hug cache path|clear|dump` over a scratch database, how `clear`
//! interleaves with scans, the uncached fallback a scan takes when the
//! database cannot be used, and the files the retired per-entry JSON cache
//! left under the temp directory, which nothing reads or removes.

use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;
use tree_hugger::cache::testing::{analysis_keys, only_analysis_key, set_section_bytes};

use crate::{PYTHON_FIXTURE, Scratch, json_of};

const FILE: &str = "python.py";
const SCAN: [&str; 4] = ["--verbose", "--json", "symbols", FILE];
const COLD: &str = "cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files";
const WARM: &str = "cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// The stats line of a successful `--verbose` scan.
fn scan_stats(output: Output) -> String {
    assert!(output.status.success(), "scan failed: {}", text(&output.stderr));
    text(&output.stderr)
}

fn assert_fails_with(output: &Output, prefix: &str) {
    assert_eq!(output.status.code(), Some(1), "stderr: {}", text(&output.stderr));
    assert!(text(&output.stderr).starts_with(prefix), "expected `{prefix}…`, got: {}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "", "a failure prints nothing on stdout");
}

fn db_str(db: &Path) -> &str {
    db.to_str().expect("a UTF-8 scratch path")
}

#[test]
fn path_prints_an_absolute_tree_hugger_db_without_creating_it() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let db = scratch.temp.path().join("elsewhere.db");
    let output = scratch.hug_with_env(&["cache", "path"], &[("TREE_HUGGER_DB", db_str(&db))]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout).trim_end(), db.display().to_string());
    assert!(!db.exists(), "`cache path` must not open or create the database");
}

#[test]
fn path_resolves_a_relative_tree_hugger_db_against_the_current_directory() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let output = scratch.hug_with_env(&["cache", "path"], &[("TREE_HUGGER_DB", "relative.db")]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let printed = PathBuf::from(text(&output.stdout).trim_end());
    assert!(printed.is_absolute(), "{}", printed.display());
    assert_eq!(printed.file_name().and_then(|name| name.to_str()), Some("relative.db"));
    let parent = printed.parent().expect("a parent").canonicalize().expect("the current directory");
    assert_eq!(parent, scratch.repo.path().canonicalize().expect("repo"));
    assert!(!printed.exists(), "`cache path` must not create the database");
}

#[test]
fn an_empty_tree_hugger_db_fails_cache_commands_and_leaves_scans_uncached() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let empty = [("TREE_HUGGER_DB", "")];
    for args in [&["cache", "path"][..], &["cache", "clear"], &["cache", "dump", FILE]] {
        let output = scratch.hug_with_env(args, &empty);
        assert_fails_with(&output, "error: cache: ");
        assert!(text(&output.stderr).contains("TREE_HUGGER_DB is set but empty"), "{args:?}: {}", text(&output.stderr));
    }

    let scan = scratch.hug_with_env(&SCAN, &empty);
    let stderr = scan_stats(scan);
    let fallback: Vec<&str> = stderr.lines().filter(|line| line.starts_with("cache: uncached fallback: ")).collect();
    assert_eq!(fallback.len(), 1, "the fallback is reported once:\n{stderr}");
    assert!(fallback[0].contains("TREE_HUGGER_DB is set but empty"), "{stderr}");
}

#[test]
fn an_unopenable_database_is_reported_once_and_the_scan_is_uncached() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE), ("second.py", "def second():\n    pass\n")]);
    std::fs::create_dir(scratch.db()).expect("a directory where the database belongs");
    let uncached = json_of(&text(&scratch.hug(&["--json", "symbols", "--no-cache"]).stdout));
    let output = scratch.hug(&["--verbose", "--json", "symbols"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    let fallback = stderr.lines().filter(|line| line.starts_with("cache: uncached fallback: ")).count();
    assert_eq!(fallback, 1, "one report for two files:\n{stderr}");
    assert_eq!(json_of(&text(&output.stdout)), uncached);
    let quiet = scratch.hug(&["--json", "symbols"]);
    assert_eq!(text(&quiet.stderr), "", "without --verbose the fallback is silent");
}

#[test]
fn clear_of_an_absent_database_succeeds_and_creates_nothing() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let output = scratch.hug(&["cache", "clear"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "");
    assert!(!scratch.db().exists(), "clearing nothing must not create a database");
}

#[test]
fn clear_between_scans_keeps_the_file_and_makes_the_next_scan_cold() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let db = scratch.db();
    assert!(scan_stats(scratch.hug(&SCAN)).starts_with(COLD));
    assert!(scan_stats(scratch.hug(&SCAN)).starts_with(WARM));
    assert_eq!(analysis_keys(&db).len(), 1);

    let cleared = scratch.hug(&["cache", "clear"]);
    assert!(cleared.status.success(), "{}", text(&cleared.stderr));
    assert!(db.is_file(), "clear keeps the database file");
    assert!(analysis_keys(&db).is_empty(), "clear deletes every analysis");
    let again = scratch.hug(&["cache", "clear"]);
    assert!(again.status.success(), "clearing an empty database succeeds: {}", text(&again.stderr));

    assert!(scan_stats(scratch.hug(&SCAN)).starts_with(COLD), "the scan after a clear is cold");
    assert_eq!(analysis_keys(&db).len(), 1, "and repopulates the database");
    assert!(scan_stats(scratch.hug(&SCAN)).starts_with(WARM));
}

#[test]
fn clear_of_a_garbage_file_fails_and_leaves_it_byte_identical() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let db = scratch.db();
    let garbage = b"not a database, only text\n".repeat(64);
    std::fs::write(&db, &garbage).expect("write garbage");
    let output = scratch.hug(&["cache", "clear"]);
    assert_fails_with(&output, &format!("error: cache clear: {}: ", db.display()));
    assert_eq!(std::fs::read(&db).expect("read back"), garbage);

    // A scan does not repair or replace it either.
    let stderr = scan_stats(scratch.hug(&SCAN));
    assert!(stderr.contains("cache: uncached fallback: "), "{stderr}");
    assert_eq!(std::fs::read(&db).expect("read back"), garbage);
}

#[test]
fn clear_of_a_foreign_sqlite_database_fails_and_leaves_it_byte_identical() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let db = scratch.db();
    tree_hugger::cache::testing::execute(&db, "CREATE TABLE notes (body TEXT); INSERT INTO notes VALUES ('keep me');");
    let before = std::fs::read(&db).expect("read");
    let output = scratch.hug(&["cache", "clear"]);
    assert_fails_with(&output, &format!("error: cache clear: {}: ", db.display()));
    assert_eq!(std::fs::read(&db).expect("read back"), before);
}

#[test]
fn dump_after_a_scan_prints_the_stored_sections() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    scan_stats(scratch.hug(&["--verbose", "--json-full", "symbols", FILE]));
    let output = scratch.hug(&["cache", "dump", FILE]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let dump = json_of(&text(&output.stdout));
    assert_eq!(dump["analysis_key"], only_analysis_key(&scratch.db()).as_str());
    assert_eq!(dump["language"], "Python");
    let kinds: Vec<&str> = dump["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .map(|section| section["kind"].as_str().expect("section kind"))
        .collect();
    for kind in ["items", "locals", "imports", "docs", "metrics"] {
        assert!(kinds.contains(&kind), "no `{kind}` section in {kinds:?}");
    }
    let section = |kind: &str| &dump["sections"][kinds.iter().position(|found| *found == kind).expect(kind)];
    for kind in ["docs", "metrics"] {
        let ids: Vec<&Value> = section(kind)["contents"][kind]["records"]
            .as_array()
            .unwrap_or_else(|| panic!("{kind} records"))
            .iter()
            .map(|record| &record["id"])
            .collect();
        let items: Vec<&Value> = section("items")["contents"]["items"]["records"]
            .as_array()
            .expect("item records")
            .iter()
            .map(|record| &record["id"])
            .collect();
        assert!(items.iter().all(|id| ids.contains(id)), "{kind} section misses an item: {ids:?}");
    }
    let items = &dump["sections"][kinds.iter().position(|kind| *kind == "items").expect("items")];
    let names: Vec<&Value> = items["contents"]["items"]["records"]
        .as_array()
        .expect("item records")
        .iter()
        .map(|record| &record["identity"]["name"])
        .collect();
    assert!(names.contains(&&Value::from("module_function")), "{names:?}");
}

#[test]
fn a_count_is_served_without_the_docs_metrics_and_imports_sections() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let uncached = scratch.hug(&["--json", "functions", FILE, "--no-cache"]);
    scan_stats(scratch.hug(&["--verbose", "--json-full", "symbols", FILE]));
    let key = only_analysis_key(&scratch.db());
    for kind in ["docs", "metrics", "imports"] {
        set_section_bytes(&scratch.db(), &key, kind, &[0xff]);
    }

    let count = scan_stats(scratch.hug(&["--verbose", "functions", "--count", FILE]));
    assert!(count.starts_with(WARM), "{count}");
    let json = scratch.hug(&["--verbose", "--json", "functions", FILE]);
    assert!(json.status.success(), "{}", text(&json.stderr));
    assert!(text(&json.stderr).contains("parsed 1 files"), "a damaged docs section is served: {}", text(&json.stderr));
    assert_eq!(json_of(&text(&json.stdout)), json_of(&text(&uncached.stdout)));
}

#[test]
fn dump_with_language_reads_the_file_as_that_language() {
    let scratch = Scratch::new(&[("tool", "def tool_main():\n    pass\n")]);
    scan_stats(scratch.hug(&["--verbose", "--plain", "symbols", "--language", "python", "tool"]));
    assert_fails_with(&scratch.hug(&["cache", "dump", "tool"]), "error: cache dump: tool: ");
    let output = scratch.hug(&["cache", "dump", "tool", "--language", "python"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    let dump = json_of(&text(&output.stdout));
    assert_eq!(dump["language"], "Python");
    assert_eq!(dump["analysis_key"], only_analysis_key(&scratch.db()).as_str());
}

#[test]
fn dump_of_an_unscanned_or_edited_file_fails() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE), ("other.py", "def other():\n    pass\n")]);
    scan_stats(scratch.hug(&SCAN));
    assert_fails_with(&scratch.hug(&["cache", "dump", "other.py"]), "error: cache dump: other.py: ");

    std::fs::write(scratch.repo.path().join(FILE), format!("{PYTHON_FIXTURE}\ndef edited():\n    pass\n")).expect("edit");
    assert_fails_with(&scratch.hug(&["cache", "dump", FILE]), &format!("error: cache dump: {FILE}: "));
    assert_eq!(analysis_keys(&scratch.db()).len(), 1, "dump writes nothing");
}

#[test]
fn dump_without_a_database_fails_and_creates_none() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    assert_fails_with(&scratch.hug(&["cache", "dump", FILE]), &format!("error: cache dump: {FILE}: "));
    assert!(!scratch.db().exists(), "dump must not create a database");
}

#[test]
fn dump_of_a_missing_source_file_fails() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    scan_stats(scratch.hug(&SCAN));
    assert_fails_with(&scratch.hug(&["cache", "dump", "missing.py"]), "error: cache dump: missing.py: ");
}

/// Where the per-entry JSON cache lived: `<temp>/tree-hugger/cache/<project
/// id>/<shard>/<key>.json`. Its files belong to the user now; neither a scan
/// nor `cache clear` may read, rewrite or delete them.
#[test]
fn files_of_the_retired_json_cache_are_left_byte_identical() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let project = scratch.temp.path().join("tree-hugger").join("cache").join("0123abcd");
    let key = "ab".repeat(32);
    let files = [
        (project.join(&key[..2]).join(format!("{key}.json")), b"{\"schema_version\":{\"major\":5,\"minor\":2}}".to_vec()),
        (project.join(&key[..2]).join(format!("{key}.json.tmp")), b"partial".to_vec()),
        (project.join("ff").join("not-json.json"), vec![0, 159, 146, 150]),
    ];
    for (path, bytes) in &files {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create shard");
        std::fs::write(path, bytes).expect("seed an old cache file");
    }
    let unchanged = |when: &str| {
        for (path, bytes) in &files {
            assert_eq!(&std::fs::read(path).unwrap_or_else(|_| panic!("{when}: {} removed", path.display())), bytes, "{when}: {}", path.display());
        }
    };

    assert!(scan_stats(scratch.hug(&SCAN)).starts_with(COLD), "the old entries are never read");
    assert!(scan_stats(scratch.hug(&SCAN)).starts_with(WARM));
    unchanged("after scans");
    let cleared = scratch.hug(&["cache", "clear"]);
    assert!(cleared.status.success(), "{}", text(&cleared.stderr));
    unchanged("after cache clear");
}
