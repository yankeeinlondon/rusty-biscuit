//! The Tree Hugger database across `hug` processes: concurrent runs over one
//! file leave one readable analysis, cache use and cache failures print nothing
//! unless `--verbose` asks, and the work each command does (parses,
//! definition captures, diagnostics runs) as `--verbose` reports it.

use std::sync::{Arc, Barrier};

use serde_json::Value;

use tree_hugger::cache::testing::{only_analysis_key, raw_section, read_entry, set_raw_section};

use crate::golden::MULTI_FIXTURES;
use crate::{PYTHON_FIXTURE, Scratch, db_in, json_of, stdout_of, stored_analyses};

const FILE: &str = "python.py";

/// Processes writing the same analysis at once (with different diagnostics
/// settings, so what they store differs): one analysis survives, its
/// coverage matches its contents, and the next run is served from it with
/// the uncached result.
#[test]
fn concurrent_processes_leave_one_readable_entry() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let runs: [&[&str]; 6] = [
        &["--json", "symbols", FILE],
        &["--json", "functions", FILE],
        &["--json", "lint", "--experimental-semantics", FILE],
        &["--json", "types", FILE],
        &["--json", "lint", FILE],
        &["--json", "classes", FILE],
    ];
    let barrier = Arc::new(Barrier::new(runs.len()));
    std::thread::scope(|scope| {
        for args in runs {
            let (scratch, barrier) = (&scratch, Arc::clone(&barrier));
            scope.spawn(move || {
                barrier.wait();
                // `lint` exits non-zero when it finds errors; only a crash or
                // unreadable output matters here.
                let output = scratch.hug(args);
                assert!(output.status.code().is_some(), "hug {args:?} was killed");
                let _: Value = serde_json::from_slice(&output.stdout)
                    .unwrap_or_else(|error| panic!("hug {args:?}: invalid JSON ({error})"));
            });
        }
    });

    let keys = stored_analyses(scratch.temp.path());
    assert_eq!(keys.len(), 1, "one analysis per file: {keys:#?}");
    // Each command writes the coverage it computed, so the survivor may be a
    // narrow analysis; whichever it is, its records are of the kinds it covers.
    let entry = read_entry(&scratch.db());
    let covered = &entry["covered_kinds"];
    for record in entry["records"].as_array().expect("records") {
        assert!(
            covered == "all" || covered.as_array().expect("kind list").contains(&record["kind"]),
            "record {} is of a kind the entry does not cover ({covered})",
            record["identity"]["name"]
        );
    }
    let has_diagnostics = entry["completed_capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .any(|capability| capability == "diagnostics");
    assert_eq!(has_diagnostics, entry["diagnostics_fingerprint"].is_string());

    let args = ["--json", "symbols", FILE];
    let uncached = json_of(&scratch.stdout(&["--json", "symbols", "--no-cache", FILE]));
    assert_eq!(json_of(&scratch.stdout(&args)), uncached);
}

/// A warm run and a run whose cache cannot be written print nothing to
/// stderr, and both match an uncached run.
#[test]
fn cache_hits_and_cache_failures_print_nothing() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let args = ["--json", "symbols", FILE];
    let uncached = json_of(&scratch.stdout(&["--json", "symbols", "--no-cache", FILE]));
    assert!(!scratch.db().exists(), "--no-cache created the database");

    for run in ["cold", "warm"] {
        let output = scratch.hug(&args);
        assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{run} run stderr");
        assert_eq!(json_of(&stdout_of(output, &args)), uncached, "{run} run");
    }
    assert_eq!(stored_analyses(scratch.temp.path()).len(), 1);

    // A directory where the database belongs: it cannot be opened.
    let blocked = tempfile::TempDir::new().expect("blocked temp");
    std::fs::create_dir(db_in(blocked.path())).expect("block the database");
    let output = scratch.hug_with_temp(blocked.path(), &args);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "unopenable-database run stderr");
    assert_eq!(json_of(&stdout_of(output, &args)), uncached, "unopenable-database run");

    // A database that refuses writes: the analysis is computed regardless.
    let output = scratch.hug_with_temp(refusing_writes(&scratch).path(), &args);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "failed-write run stderr");
    assert_eq!(json_of(&stdout_of(output, &args)), uncached, "failed-write run");
}

/// A temp directory whose database is valid and empty but aborts every
/// analysis insert, so a run reads nothing and its write fails.
fn refusing_writes(scratch: &Scratch) -> tempfile::TempDir {
    let temp = tempfile::TempDir::new().expect("refusing temp");
    let output = scratch.hug_with_temp(temp.path(), &["--json", "symbols", FILE]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let db = db_in(temp.path());
    tree_hugger::cache::database::clear(&db).expect("clear");
    tree_hugger::cache::testing::execute(
        &db,
        "CREATE TRIGGER refuse BEFORE INSERT ON analysis BEGIN SELECT RAISE(ABORT, 'refused by the test'); END;",
    );
    temp
}

/// Runs `hug` and returns its stderr, failing when it exits non-zero.
fn stderr_of_success(scratch: &Scratch, temp: &std::path::Path, args: &[&str]) -> String {
    let output = scratch.hug_with_temp(temp, args);
    assert!(output.status.success(), "hug {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// With `--verbose`, the same runs print the stats line (hits, partial hits,
/// misses and the work done) and each recoverable cache failure.
#[test]
fn verbose_reports_cache_use_and_cache_failures() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let temp = scratch.temp.path();
    let args = ["--verbose", "--json", "symbols", FILE];

    let cold = stderr_of_success(&scratch, temp, &args);
    assert_eq!(cold.lines().count(), 1, "cold: only the stats line:\n{cold}");
    assert!(cold.starts_with("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{cold}");
    let warm = stderr_of_success(&scratch, temp, &args);
    assert!(warm.starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{warm}");

    // A section whose bytes no longer match their checksum is a miss, named
    // with its reason.
    let (db, key) = (scratch.db(), only_analysis_key(&scratch.db()));
    let mut items = raw_section(&db, &key, "items").expect("an items section");
    let last = items.payload.len() - 1;
    items.payload[last] ^= 0xff;
    set_raw_section(&db, &key, "items", &items);
    let corrupt = stderr_of_success(&scratch, temp, &args);
    assert!(corrupt.contains(&format!("cache: {FILE}: malformed stored analysis")), "{corrupt}");
    assert!(corrupt.contains("1 misses"), "{corrupt}");

    // A database that cannot be opened is reported once, as the fallback.
    let blocked = tempfile::TempDir::new().expect("blocked temp");
    std::fs::create_dir(db_in(blocked.path())).expect("block the database");
    let unopenable = stderr_of_success(&scratch, blocked.path(), &args);
    assert!(unopenable.starts_with("cache: uncached fallback: "), "{unopenable}");

    // A database that refuses writes reports the failed write.
    let failed = stderr_of_success(&scratch, refusing_writes(&scratch).path(), &args);
    assert!(failed.contains(&format!("cache: {FILE}: write failed")), "{failed}");

    // `--no-cache` reports the cache as disabled.
    let disabled = stderr_of_success(&scratch, temp, &["--verbose", "--json", "symbols", "--no-cache", FILE]);
    assert!(disabled.starts_with("cache: disabled; parsed 1 files"), "{disabled}");
}

/// The `--verbose` stats line of a `hug` run in `scratch`.
fn multi_stats(scratch: &Scratch, args: &[&str]) -> String {
    let mut verbose = vec!["--verbose"];
    verbose.extend_from_slice(args);
    let output = scratch.hug(&verbose);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    stderr
        .lines()
        .find(|line| line.starts_with("cache: "))
        .unwrap_or_else(|| panic!("hug {args:?}: no stats line in {stderr}"))
        .to_string()
}

/// Each declaration command captures definitions without running diagnostics.
mod symbol_commands_run_no_diagnostics {
    use super::*;

    fn check(command: &str) {
        let scratch = Scratch::new(MULTI_FIXTURES);
        let uncached = multi_stats(&scratch, &["--json", command, "--no-cache"]);
        assert!(
            uncached.ends_with("parsed 16 files, 16 definition captures, 0 diagnostics runs"),
            "{command}: {uncached}"
        );
    }

    #[test]
    fn functions() {
        check("functions");
    }
    #[test]
    fn types() {
        check("types");
    }
    #[test]
    fn symbols() {
        check("symbols");
    }
    #[test]
    fn classes() {
        check("classes");
    }
}

/// Commands that show diagnostics must still run them.
mod lint_and_json_full_run_diagnostics {
    use super::*;

    #[test]
    fn lint() {
        let scratch = Scratch::new(MULTI_FIXTURES);
        let lint = multi_stats(&scratch, &["--json", "lint", "--no-cache"]);
        assert!(!lint.ends_with(" 0 diagnostics runs"), "lint runs diagnostics: {lint}");
    }

    #[test]
    fn json_full() {
        let scratch = Scratch::new(MULTI_FIXTURES);
        let full = multi_stats(&scratch, &["--json-full", "functions", "--no-cache"]);
        assert!(full.ends_with("16 diagnostics runs"), "--json-full runs diagnostics: {full}");
    }
}

/// A complete warm hit parses nothing, captures nothing and runs no
/// diagnostics, for the command that wrote the entries and for narrower
/// ones it covers.
#[test]
fn complete_warm_hits_parse_nothing() {
    let scratch = Scratch::new(MULTI_FIXTURES);
    let cold = multi_stats(&scratch, &["--plain", "symbols"]);
    assert!(cold.contains("16 misses") && cold.ends_with("0 diagnostics runs"), "{cold}");
    for command in ["symbols", "functions", "types"] {
        let warm = multi_stats(&scratch, &["--plain", command]);
        assert!(
            warm.starts_with(
                "cache: 16 hits, 0 partial hits, 0 misses; parsed 0 files, 0 definition captures, 0 diagnostics runs"
            ),
            "{command}: {warm}"
        );
    }
}

/// The entry and the IDs do not depend on the directory `hug` runs from: a
/// run from a subdirectory hits the entry a run from the repository root
/// wrote, with the same IDs and in-file qualified names; only the
/// scan-root-relative `file_path` and the qualified-name prefix built from it
/// differ.
#[test]
fn a_run_from_another_scan_root_hits_the_same_entry_with_the_same_ids() {
    let scratch = Scratch::new(&[("sub/python.py", PYTHON_FIXTURE)]);
    let run = |dir: &std::path::Path, file: &str| {
        let args = ["--verbose", "--json", "symbols", file];
        let output = scratch.process(&args).current_dir(dir).output().expect("run hug");
        assert!(output.status.success(), "hug {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (stderr, json_of(&String::from_utf8(output.stdout).expect("utf-8 stdout")))
    };
    let facts = |json: &Value| -> Vec<(Value, Value, Value)> {
        json["files"]
            .as_array()
            .expect("files")
            .iter()
            .flat_map(|file| file["symbols"].as_array().expect("symbols").clone())
            .map(|record| (record["id"].clone(), record["identity"]["qualified_name"].clone(), record["source"]["file_path"].clone()))
            .collect()
    };

    let (cold_stats, from_root) = run(scratch.repo.path(), "sub/python.py");
    assert!(cold_stats.starts_with("cache: 0 hits, 0 partial hits, 1 misses"), "{cold_stats}");
    let (warm_stats, from_sub) = run(&scratch.repo.path().join("sub"), "python.py");
    assert!(warm_stats.starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{warm_stats}");
    assert_eq!(stored_analyses(scratch.temp.path()).len(), 1, "one analysis for one file");

    let (root_facts, sub_facts) = (facts(&from_root), facts(&from_sub));
    assert!(!root_facts.is_empty());
    assert_eq!(root_facts.len(), sub_facts.len());
    for ((root_id, root_name, root_path), (sub_id, sub_name, sub_path)) in root_facts.iter().zip(&sub_facts) {
        assert_eq!(root_id, sub_id, "ID of {root_name}");
        let in_file = root_name.as_str().and_then(|name| name.strip_prefix("sub/python.py#")).expect("root prefix");
        assert_eq!(sub_name.as_str().and_then(|name| name.strip_prefix("python.py#")), Some(in_file));
        assert_eq!(root_path, "sub/python.py");
        assert_eq!(sub_path, "python.py");
    }
}

/// `--json` asks for the flags a terminal listing did not compute: the entry
/// is widened in place (a partial hit that parses the file once, never a
/// miss), and both commands are then complete hits.
#[test]
fn a_json_run_after_a_listing_widens_the_entry_by_the_flags() {
    let scratch = Scratch::new(&[(FILE, PYTHON_FIXTURE)]);
    let temp = scratch.temp.path();
    let listing = ["--verbose", "--plain", "symbols", FILE];
    let json = ["--verbose", "--json", "symbols", FILE];

    let cold = stderr_of_success(&scratch, temp, &listing);
    assert!(cold.starts_with("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{cold}");
    let widened = stderr_of_success(&scratch, temp, &json);
    assert!(widened.starts_with("cache: 0 hits, 1 partial hits, 0 misses; parsed 1 files"), "{widened}");
    let entry = read_entry(&scratch.db());
    // Every analysis holds the documentation and imports.
    assert_eq!(entry["completed_capabilities"], serde_json::json!(["declarations", "flags", "documentation", "imports"]));
    for args in [&listing, &json] {
        let warm = stderr_of_success(&scratch, temp, args);
        assert!(warm.starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{args:?}: {warm}");
    }
}

/// A forwarding file reports the same re-exports and import markers fresh,
/// from a cache hit, and from another scan root; the hit parses nothing.
#[test]
fn json_full_reexports_agree_fresh_hit_and_from_another_scan_root() {
    let source = "import { a } from './a';\nexport { a };\nexport * from './b';\nexport { c as d } from './c';\n";
    let scratch = Scratch::new(&[("sub/index.ts", source)]);
    let run = |dir: &std::path::Path, file: &str, extra: &[&str]| {
        let mut args = vec!["--verbose", "--json-full", "symbols", file];
        args.extend_from_slice(extra);
        let output = scratch.process(&args).current_dir(dir).output().expect("run hug");
        assert!(output.status.success(), "hug {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let json = json_of(&String::from_utf8(output.stdout).expect("utf-8 stdout"));
        let index = json["indexes"][0].clone();
        let markers: Vec<Value> = index["imports"].as_array().expect("imports").iter().map(|import| import["reexported"].clone()).collect();
        (stderr, index["reexports"].clone(), markers)
    };

    let (_, uncached, uncached_markers) = run(scratch.repo.path(), "sub/index.ts", &["--no-cache"]);
    assert_eq!(uncached["coverage"]["state"], "complete");
    assert_eq!(uncached["entries"].as_array().expect("entries").len(), 3, "{uncached}");
    assert_eq!(uncached_markers, [Value::Bool(true)]);

    let (cold_stats, cold, cold_markers) = run(scratch.repo.path(), "sub/index.ts", &[]);
    assert!(cold_stats.starts_with("cache: 0 hits, 0 partial hits, 1 misses"), "{cold_stats}");
    let (warm_stats, warm, warm_markers) = run(scratch.repo.path(), "sub/index.ts", &[]);
    assert!(warm_stats.starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{warm_stats}");
    let (sub_stats, from_sub, sub_markers) = run(&scratch.repo.path().join("sub"), "index.ts", &[]);
    assert!(sub_stats.starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{sub_stats}");

    for (label, report, markers) in [("cold", &cold, &cold_markers), ("warm", &warm, &warm_markers), ("other root", &from_sub, &sub_markers)] {
        assert_eq!(report, &uncached, "{label}");
        assert_eq!(markers, &uncached_markers, "{label}");
    }
}

/// Rust field uses: a read, a write, a literal field, a pattern field and a
/// shorthand initializer.
const FIELDS_RS: &str = "pub struct Point {\n    pub x: u8,\n}\n\n\
pub fn make(x: u8) -> Point {\n    Point { x }\n}\n\n\
pub fn edit(p: &mut Point) -> u8 {\n    p.x = 2;\n    let Point { x: got } = Point { x: p.x };\n    got\n}\n";

/// `(line:column, access, receiver)` of each field-use occurrence of the
/// complete index.
fn field_uses(json: &Value) -> Vec<(String, String, String)> {
    json["indexes"][0]["occurrences"]
        .as_array()
        .expect("occurrences")
        .iter()
        .filter_map(|occurrence| {
            let field = occurrence.get("field_use")?;
            Some((
                format!("{}:{}", occurrence["span"]["start"]["line"], occurrence["span"]["start"]["column"]),
                field["access"].as_str().expect("access").to_string(),
                field["receiver"].as_str().expect("receiver").to_string(),
            ))
        })
        .collect()
}

/// `hug --json-full` lists every field use of the complete index, and a
/// warm hit (which parses nothing) serves exactly what a cold and an
/// uncached run compute.
#[test]
fn field_uses_are_in_the_complete_index_cold_warm_and_uncached() {
    let scratch = Scratch::new(&[("fields.rs", FIELDS_RS)]);
    let temp = scratch.temp.path();
    let args = ["--verbose", "--json-full", "symbols", "fields.rs"];
    let run = |args: &[&str]| {
        let output = scratch.hug_with_temp(temp, args);
        assert!(output.status.success(), "hug {args:?}: {}", String::from_utf8_lossy(&output.stderr));
        (json_of(&String::from_utf8_lossy(&output.stdout)), String::from_utf8_lossy(&output.stderr).into_owned())
    };
    let (cold, cold_stats) = run(&args);
    assert!(cold_stats.starts_with("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{cold_stats}");
    let row = |at: &str, access: &str, receiver: &str| (at.to_string(), access.to_string(), receiver.to_string());
    assert_eq!(
        field_uses(&cold),
        [
            row("6:13", "Initializer", "Point"),
            row("10:7", "Write", "p"),
            row("11:17", "Pattern", "Point"),
            row("11:36", "Initializer", "Point"),
            row("11:41", "Read", "p"),
        ]
    );
    let (warm, warm_stats) = run(&args);
    assert!(warm_stats.starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{warm_stats}");
    let (uncached, _) = run(&["--json-full", "symbols", "--no-cache", "fields.rs"]);
    assert_eq!(warm, cold, "warm equals cold");
    assert_eq!(uncached, cold, "--no-cache equals cold");
}
