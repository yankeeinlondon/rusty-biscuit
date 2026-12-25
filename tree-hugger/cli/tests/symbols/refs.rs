//! `hug refs`: selecting one declaration (exact smart-case names, qualified
//! and file-prefixed names, `--id`, locals), the ambiguity error, empty
//! reports, the three directions, the versioned `--json` envelope, the text
//! report, rejected flags and formats, the package boundary, and Rust
//! pattern names (no invented self-calls or declarations), parameter
//! defaults and types (references, never parameters), and unreported
//! declaration tokens (never suggestions).

use std::process::Output;

use serde_json::Value;

use crate::{Scratch, json_of, stdout_of};

/// A TypeScript file with direct calls (two on one line), a usage, an
/// arrow-function owner, file-level code, two same-named methods called on
/// an untyped receiver, and loop/catch bindings without records.
const APP_TS: &str = "\
class A { run() { return 1; } }
class B { run() { return 2; } }
export function parse(): number { return 0; }
function go(x, y) { x.run(); parse(); parse(); }
const f = () => parse();
const handler = parse;
parse();
function quiet() { return 1; }
function apply(xs: Array<() => void>) {
  for (const g of xs) { g(); }
  try { xs[0](); } catch (e) { e(); }
  parse();
  missing();
}
";

/// Another file importing and calling `parse`: the import proves the call
/// is a resolved caller of `app.ts`'s `parse`.
const OTHER_TS: &str = "\
import { parse } from './app';
function main() { parse(); }
";

/// A Rust file with a bound import, an unresolved call and a parameter.
const TOOLS_RS: &str = "\
use std::io::read_to_string as slurp;
fn tool(n: u32) -> u32 {
    slurp(n);
    nothing();
    n + n
}
";

const BOUNDARY: &str = "References are resolved within the declaration's package";

fn scratch() -> Scratch {
    Scratch::new(&[("app.ts", APP_TS), ("other.ts", OTHER_TS), ("tools.rs", TOOLS_RS)])
}

fn stderr_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn refs_json(scratch: &Scratch, args: &[&str]) -> Value {
    let mut full = vec!["--json", "refs"];
    full.extend_from_slice(args);
    json_of(&scratch.stdout(&full))
}

/// Whether a text report lists the row `listed` (`Call f 3:8`): alone, with
/// a file-local explanation (`— NameOnly…`), or with the package target a
/// resolver proves (`→ a.cpp#f`).
fn lists_row(text: &str, listed: &str) -> bool {
    text.lines().any(|line| {
        line.trim_end().ends_with(listed) || line.contains(&format!("{listed} —")) || line.contains(&format!("{listed} →"))
    })
}

/// The listed rows of the declaration's file (always the first in `files`)
/// as `(kind, written target, line:column, confidence)`.
fn rows(json: &Value, key: &str) -> Vec<(String, String, String, String)> {
    let files = json["files"].as_array().expect("files");
    assert!(!files.is_empty(), "the declaration's file: {json}");
    assert_eq!(files[0]["file"], json["declaration"]["source"]["file_path"], "declaration's file first: {json}");
    files[0][key]
        .as_array()
        .unwrap_or_else(|| panic!("{key}"))
        .iter()
        .map(|row| {
            let target = &row["target"];
            let written = target["qualified_name"].as_str().or(target["name"].as_str()).expect("name");
            (
                row["kind"].as_str().expect("kind").to_string(),
                written.to_string(),
                format!("{}:{}", row["span"]["start"]["line"], row["span"]["start"]["column"]),
                row["confidence"].as_str().expect("confidence").to_string(),
            )
        })
        .collect()
}

/// The declaration's file's suggestions and its resolved rows (with
/// `Resolved` in place of a confidence) in source order, shaped as [`rows`].
fn suggested_or_resolved(json: &Value) -> Vec<(String, String, String, String)> {
    let mut listed = rows(json, "name_only_suggestions");
    listed.extend(json["files"][0]["resolved"].as_array().expect("resolved").iter().map(|resolved| {
        let at = &resolved["span"]["start"];
        let written = resolved["written"].as_str().expect("written");
        row(resolved["kind"].as_str().expect("kind"), written, &format!("{}:{}", at["line"], at["column"]), "Resolved")
    }));
    let position = |at: &str| -> (u64, u64) {
        let (line, column) = at.split_once(':').expect("line:column");
        (line.parse().expect("line"), column.parse().expect("column"))
    };
    listed.sort_by_key(|row| position(&row.2));
    listed
}

fn row(kind: &str, written: &str, at: &str, confidence: &str) -> (String, String, String, String) {
    (kind.into(), written.into(), at.into(), confidence.into())
}

fn declaration_id(json: &Value) -> String {
    json["declaration"]["id"].as_str().expect("declaration id").to_string()
}

/// The default lists established calls and usages from every owner of the
/// declaration's file, each call site kept (two calls on one line are two
/// rows), with owners prefixed for presentation and the anonymous owner
/// region distinguishable.
#[test]
fn references_list_every_established_call_and_usage_in_the_declarations_file() {
    let scratch = scratch();
    let json = refs_json(&scratch, &["parse", "app.ts"]);
    assert_eq!(json["declaration"]["identity"]["qualified_name"], "app.ts#parse");
    assert_eq!(json["direction"], "references");
    assert_eq!(json["selector"], serde_json::json!({ "name": "parse" }));
    assert_eq!(
        rows(&json, "occurrences"),
        vec![
            row("Call", "parse", "4:30", "Scoped"),
            row("Call", "parse", "4:39", "Scoped"),
            row("Call", "parse", "5:17", "Scoped"),
            row("Usage", "parse", "6:17", "Scoped"),
            row("Call", "parse", "7:1", "Scoped"),
            row("Call", "parse", "12:3", "Scoped"),
        ]
    );
    let id = declaration_id(&json);
    let file = &json["files"][0];
    for occurrence in file["occurrences"].as_array().expect("occurrences") {
        assert_eq!(occurrence["target"]["id"], id.as_str(), "every row is bound to the selected ID");
        assert!(occurrence.get("absent_id").is_none());
    }
    let owners: Vec<Option<&str>> = file["occurrences"]
        .as_array()
        .expect("occurrences")
        .iter()
        .map(|occurrence| occurrence["owner"]["qualified_name"].as_str())
        .collect();
    assert_eq!(
        owners,
        vec![Some("app.ts#go"), Some("app.ts#go"), Some("app.ts#f"), None, None, Some("app.ts#apply")],
        "owners carry the displayed prefix; file-level code has none"
    );
    assert_eq!(file["file"], "app.ts");
    assert!(file["name_only_suggestions"].as_array().expect("suggestions").is_empty());
    assert!(
        file["completed_capabilities"]
            .as_array()
            .expect("capabilities")
            .iter()
            .any(|capability| capability == "occurrences")
    );
    // Every listed row's owning region is reported.
    let regions: Vec<&Value> = file["coverage"].as_array().expect("coverage").iter().map(|region| &region["span"]).collect();
    for occurrence in file["occurrences"].as_array().expect("occurrences") {
        assert!(regions.contains(&&occurrence["owner_span"]), "coverage for {occurrence}");
    }
}

/// `--callers` keeps only incoming calls: the usage `const handler = parse`
/// is gone and the repeated calls stay.
#[test]
fn callers_exclude_usages_and_keep_repeated_calls() {
    let scratch = scratch();
    let json = refs_json(&scratch, &["parse", "--callers", "app.ts"]);
    assert_eq!(json["direction"], "callers");
    let listed = rows(&json, "occurrences");
    assert!(listed.iter().all(|(kind, ..)| kind == "Call"), "{listed:?}");
    assert_eq!(listed.len(), 5);
    assert_eq!(listed[0].2, "4:30");
    assert_eq!(listed[1].2, "4:39");
}

/// `--callees` lists the calls the declaration's own body makes, whatever
/// their confidence, and explains every absent target ID; usages and calls
/// owned by other code are excluded.
#[test]
fn callees_list_owned_calls_and_explain_absent_ids() {
    let scratch = scratch();
    let json = refs_json(&scratch, &["apply", "--callees", "app.ts"]);
    assert_eq!(json["direction"], "callees");
    let listed = rows(&json, "occurrences");
    assert_eq!(
        listed,
        vec![
            row("Call", "g", "10:25", "Scoped"),
            row("Call", "e", "11:32", "Scoped"),
            row("Call", "parse", "12:3", "Scoped"),
            row("Call", "missing", "13:3", "Unresolved"),
        ],
        "the dynamic `xs[0]()` has no call target"
    );
    let absent: Vec<Option<&str>> = json["files"][0]["occurrences"]
        .as_array()
        .expect("occurrences")
        .iter()
        .map(|row| row["absent_id"].as_str())
        .collect();
    assert_eq!(
        absent,
        vec![Some("binding_without_record"), Some("binding_without_record"), None, Some("unresolved")]
    );
    let coverage = json["files"][0]["coverage"].as_array().expect("coverage");
    assert!(
        coverage.iter().any(|region| region["owner"]["id"] == json["declaration"]["id"]),
        "the declaration's own region is reported: {coverage:?}"
    );

    let rust = refs_json(&scratch, &["tool", "--callees", "tools.rs"]);
    let absent: Vec<(String, Option<String>)> = rust["files"][0]["occurrences"]
        .as_array()
        .expect("occurrences")
        .iter()
        .map(|row| {
            (
                row["target"]["name"].as_str().expect("name").to_string(),
                row["absent_id"].as_str().map(String::from),
            )
        })
        .collect();
    assert_eq!(
        absent,
        vec![("slurp".to_string(), Some("import".to_string())), ("nothing".to_string(), Some("unresolved".to_string()))],
        "the parameter usages `n` are not calls"
    );
}

/// A `NameOnly` member call is a suggestion, in its own group, only for a
/// declaration among its candidates; it never becomes an established row,
/// and `--id` does not upgrade it.
#[test]
fn name_only_suggestions_stay_separate_and_an_id_cannot_upgrade_them() {
    let scratch = scratch();
    let json = refs_json(&scratch, &["app.ts#A.run", "app.ts"]);
    assert!(rows(&json, "occurrences").is_empty());
    assert_eq!(rows(&json, "name_only_suggestions"), vec![row("Call", "x.run", "4:23", "NameOnly")]);
    let suggestion = &json["files"][0]["name_only_suggestions"][0];
    assert_eq!(suggestion["absent_id"], "name_only");
    assert_eq!(suggestion["owner"]["name"], "go");
    assert_eq!((&suggestion["owner"]["is_test"], &suggestion["owner"]["is_runnable_test"]), (&Value::Bool(false), &Value::Bool(false)));
    assert!(suggestion["target"].get("id").is_none());
    let candidates: Vec<&str> = suggestion["candidates"]
        .as_array()
        .expect("candidates")
        .iter()
        .map(|candidate| candidate["qualified_name"].as_str().expect("candidate name"))
        .collect();
    assert_eq!(candidates, vec!["app.ts#A.run", "app.ts#B.run"]);

    let id = declaration_id(&json);
    let by_id = refs_json(&scratch, &["--id", &id, "app.ts"]);
    assert_eq!(by_id["selector"], serde_json::json!({ "id": id }));
    assert_eq!(by_id["files"], json["files"], "an ID selector reports the same evidence");

    // `parse` is no member, so the member call is no suggestion for it.
    let parse = refs_json(&scratch, &["parse", "app.ts"]);
    assert!(rows(&parse, "name_only_suggestions").is_empty());
}

/// The same name declared in two scanned files is ambiguous: a nonzero exit,
/// nothing on stdout, and every match's location, kind, name and ID on
/// stderr. A file prefix, `--id` or a narrower scan selects one.
#[test]
fn a_name_declared_in_two_files_is_an_error_listing_both() {
    let scratch = Scratch::new(&[
        ("one.ts", "export function shared() { shared(); }\n"),
        ("two.ts", "export function shared() { return 2; }\n"),
    ]);
    let output = scratch.hug(&["--json", "refs", "shared", "--no-cache"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty(), "no partial output: {}", String::from_utf8_lossy(&output.stdout));
    let stderr = stderr_of(&output);
    assert!(stderr.contains("`shared` names 2 declarations"), "{stderr}");
    assert!(stderr.contains("one.ts:1:8"), "{stderr}");
    assert!(stderr.contains("two.ts:1:8"), "{stderr}");
    let ids: Vec<&str> = stderr
        .lines()
        .filter_map(|line| line.split_whitespace().last())
        .filter(|word| word.len() == 64 && word.chars().all(|c| c.is_ascii_hexdigit()))
        .collect();
    assert_eq!(ids.len(), 2, "{stderr}");
    assert_ne!(ids[0], ids[1]);

    let text = scratch.hug(&["refs", "shared"]);
    assert_eq!(text.status.code(), Some(1));
    assert!(text.stdout.is_empty());

    let prefixed = refs_json(&scratch, &["one.ts#shared"]);
    assert_eq!(rows(&prefixed, "occurrences"), vec![row("Call", "shared", "1:28", "Scoped")]);
    let by_id = refs_json(&scratch, &["--id", ids[1]]);
    assert_eq!(by_id["files"][0]["file"], "two.ts");
    let narrowed = refs_json(&scratch, &["shared", "--exclude-files", "two.ts"]);
    assert_eq!(narrowed["files"][0]["file"], "one.ts");
}

/// `count` classes, each declaring a method `probe`.
fn probes(count: usize) -> String {
    (0..count)
        .map(|class| format!("class C{class}:\n    def probe(self):\n        return self.value\n\n"))
        .collect()
}

/// Forty same-named methods in one file are one ambiguity of exactly forty
/// declarations, in source order, in a scan of that file and in a scan of
/// several files, for every direction and format, warm or cold; an ID still
/// selects exactly one of them, and an absent name is an empty report.
#[test]
fn many_same_named_methods_in_one_file_stay_one_exact_ambiguity() {
    let scratch = Scratch::new(&[
        ("sample.py", &probes(40)),
        ("other.py", "def unrelated():\n    return 1\n"),
    ]);
    let one_file = ["sample.py"];
    let every_file: [&str; 0] = [];
    let mut ids: Vec<String> = Vec::new();
    for files in [&one_file[..], &every_file[..]] {
        for direction in [None, Some("--callers"), Some("--callees")] {
            for format in [None, Some("--json")] {
                for cache in [Some("--no-cache"), None, None] {
                    let mut args: Vec<&str> = format.into_iter().collect();
                    args.push("refs");
                    args.extend(direction);
                    args.extend(cache);
                    args.push("probe");
                    args.extend(files.iter().copied());
                    let output = scratch.hug(&args);
                    assert_eq!(output.status.code(), Some(1), "{args:?}");
                    assert!(output.stdout.is_empty(), "{args:?}: {}", String::from_utf8_lossy(&output.stdout));
                    let stderr = stderr_of(&output);
                    assert!(stderr.contains("`probe` names 40 declarations"), "{args:?}: {stderr}");
                    let listed: Vec<&str> = stderr.lines().skip(1).collect();
                    assert_eq!(listed.len(), 40, "{stderr}");
                    for (class, line) in listed.iter().enumerate() {
                        assert!(line.contains(&format!("sample.py:{}:5  method sample.py#C{class}.probe  ", class * 4 + 2)), "{line}");
                    }
                    let found: Vec<String> =
                        listed.iter().filter_map(|line| line.split_whitespace().last()).map(String::from).collect();
                    if ids.is_empty() {
                        ids = found;
                    } else {
                        assert_eq!(found, ids, "the same IDs in the same order: {args:?}");
                    }
                }
            }
        }
    }

    let chosen = &ids[17];
    for files in [&one_file[..], &every_file[..]] {
        let mut args = vec!["--id", chosen.as_str()];
        args.extend(files.iter().copied());
        let report = refs_json(&scratch, &args);
        assert_eq!(declaration_id(&report), *chosen);
        assert_eq!(report["declaration"]["identity"]["qualified_name"], "sample.py#C17.probe");
        assert_eq!(report["declaration"]["source"]["declaration_span"]["start"]["line"], 17 * 4 + 2);
        assert_eq!(report["files"][0]["file"], "sample.py");
        let mut callees = vec!["--callees"];
        callees.extend(args.iter().copied());
        assert_eq!(declaration_id(&refs_json(&scratch, &callees)), *chosen);

        let mut absent = vec!["absent"];
        absent.extend(files.iter().copied());
        let empty = refs_json(&scratch, &absent);
        assert!(empty["declaration"].is_null());
        assert_eq!(empty["files"], serde_json::json!([]));
        assert_eq!(empty["errors"], serde_json::json!([]));
    }
}

/// Names are exact under smart case: never a substring, an all-lowercase
/// name ignores case, any uppercase letter makes it case-sensitive. IDs are
/// case-sensitive. Locals are selectable.
#[test]
fn names_are_exact_smart_case_and_ids_case_sensitive() {
    let scratch = Scratch::new(&[(
        "names.ts",
        "function widget() {}\nclass Widget {}\nfunction widgetize() { widget(); }\n",
    )]);
    let ambiguous = scratch.hug(&["refs", "widget"]);
    assert_eq!(ambiguous.status.code(), Some(1), "`widget` matches `widget` and `Widget`, not `widgetize`");
    let stderr = stderr_of(&ambiguous);
    assert!(stderr.contains("names 2 declarations"), "{stderr}");
    assert!(!stderr.contains("widgetize"), "{stderr}");

    let class = refs_json(&scratch, &["Widget"]);
    assert_eq!(class["declaration"]["kind"], "Class");
    let none = refs_json(&scratch, &["WIDGET"]);
    assert!(none["declaration"].is_null());

    // An all-lowercase qualified name is case-insensitive too; the listing's
    // ID selects the function.
    let function_id = stderr
        .lines()
        .find(|line| line.contains(" function "))
        .and_then(|line| line.split_whitespace().last())
        .expect("function row");
    let function = refs_json(&scratch, &["--id", function_id]);
    let id = declaration_id(&function);
    assert_eq!(id, function_id);
    assert_eq!(rows(&function, "occurrences"), vec![row("Call", "widget", "3:24", "Scoped")]);
    let upper = refs_json(&scratch, &["--id", &id.to_uppercase()]);
    assert!(upper["declaration"].is_null(), "an ID is compared case-sensitively");

    let tools = Scratch::new(&[("tools.rs", TOOLS_RS)]);
    let local = refs_json(&tools, &["n"]);
    assert_eq!(local["declaration"]["scope"], "Local");
    assert_eq!(
        rows(&local, "occurrences"),
        vec![
            row("Usage", "n", "3:11", "Scoped"),
            row("Usage", "n", "5:5", "Scoped"),
            row("Usage", "n", "5:9", "Scoped"),
        ]
    );
}

/// An unknown name or ID is a successful empty report that still states the
/// boundary; so is a declaration nothing refers to.
#[test]
fn empty_reports_succeed_and_state_the_boundary() {
    let scratch = scratch();
    for args in [vec!["nowhere"], vec!["--id", "0000"]] {
        let mut full = vec!["--json", "refs"];
        full.extend(args.iter().copied());
        let json = json_of(&scratch.stdout(&full));
        assert!(json["declaration"].is_null());
        assert_eq!(json["files"], serde_json::json!([]));
        assert!(json["boundary"].as_str().is_some_and(|text| text.starts_with(BOUNDARY)));
        assert_eq!(json["errors"], serde_json::json!([]));

        let mut text_args = vec!["refs"];
        text_args.extend(args.iter().copied());
        let text = scratch.stdout(&text_args);
        assert!(text.starts_with("No declaration "), "{text}");
        assert!(text.contains(BOUNDARY), "{text}");
    }

    let quiet = refs_json(&scratch, &["quiet", "app.ts"]);
    assert_eq!(quiet["declaration"]["identity"]["name"], "quiet");
    assert!(rows(&quiet, "occurrences").is_empty());
    let text = scratch.stdout(&["refs", "quiet", "app.ts"]);
    assert!(text.contains("(no references)"), "{text}");
    assert!(text.contains(BOUNDARY), "{text}");
}

/// A call in another file is listed only when its import proves it:
/// `other.ts` imports `parse` from `./app` and its call is a resolved row,
/// while `stray.ts` calls a same-named `parse` it never imports and is not
/// listed at all.
#[test]
fn a_cross_file_call_is_listed_only_when_its_import_proves_it() {
    let scratch = Scratch::new(&[
        ("app.ts", APP_TS),
        ("other.ts", OTHER_TS),
        ("stray.ts", "function main() { parse(); }\n"),
        ("tools.rs", TOOLS_RS),
    ]);
    let json = refs_json(&scratch, &["parse"]);
    let files: Vec<&str> = json["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
    assert_eq!(files, vec!["app.ts", "other.ts"], "stray.ts proves nothing: {json}");
    let resolved = &json["files"][1]["resolved"];
    assert_eq!(resolved.as_array().expect("resolved").len(), 1, "{json}");
    assert_eq!(resolved[0]["kind"], "Call");
    assert_eq!(resolved[0]["written"], "parse");
    assert_eq!(resolved[0]["owner"]["qualified_name"], "other.ts#main");
    assert_eq!((resolved[0]["span"]["start"]["line"].as_u64(), resolved[0]["span"]["start"]["column"].as_u64()), (Some(2), Some(19)));
    assert_eq!(resolved[0]["route"][0]["kind"], "import");
    assert_eq!(resolved[0]["route"][0]["file"], "other.ts");
    assert_eq!(json["scope"]["kind"], "directory", "no manifest: the scan root bounds the package: {json}");
    assert_eq!(json["coverage"]["files_searched"], 4, "every source of the package: {json}");

    let callers = scratch.stdout(&["refs", "parse", "--callers"]);
    assert!(callers.contains("Resolved (proven by package resolution)"), "{callers}");
    assert!(callers.contains("other.ts#main"), "{callers}");
    assert!(!callers.contains("stray.ts"), "{callers}");
}

/// An inline module's named import of a declaration of the same file is
/// proven by the package resolver, so its call is a resolved row of the
/// declaration's file with the import as its route.
#[test]
fn a_same_file_named_import_in_an_inline_module_is_resolved() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("src/lib.rs", "pub fn helper() -> u8 {\n    1\n}\n\nmod tests {\n    use super::helper;\n\n    fn t() {\n        helper();\n    }\n}\n"),
    ]);
    let json = refs_json(&scratch, &["helper"]);
    let resolved = json["files"][0]["resolved"].as_array().expect("resolved");
    assert_eq!(resolved.len(), 1, "{json}");
    assert_eq!(resolved[0]["kind"], "Call");
    assert_eq!(resolved[0]["written"], "helper");
    assert_eq!(resolved[0]["owner"]["qualified_name"], "src/lib.rs#tests::t");
    assert_eq!((resolved[0]["span"]["start"]["line"].as_u64(), resolved[0]["span"]["start"]["column"].as_u64()), (Some(9), Some(9)));
    assert_eq!(resolved[0]["route"][0]["kind"], "import");
}

/// The package searched is the declaration's, whatever the scan covers or
/// where `hug` runs: from the package's `src/` (which scans only
/// `parse.ts`) and from the repository root alike, the caller in
/// `pkg/lib/` is listed and the importer outside the package is not.
#[test]
fn the_package_searched_is_the_declarations_not_the_scans() {
    let scratch = Scratch::new(&[
        ("pkg/package.json", "{\"name\": \"pkg\"}\n"),
        ("pkg/src/parse.ts", "export function parse(): number { return 0; }\n"),
        ("pkg/lib/use.ts", "import { parse } from '../src/parse';\nexport function one() { return parse(); }\n"),
        ("other/use.ts", "import { parse } from '../pkg/src/parse';\nexport function two() { return parse(); }\n"),
    ]);
    let from_src = scratch
        .process(&["--json", "refs", "parse"])
        .current_dir(scratch.repo.path().join("pkg/src"))
        .output()
        .expect("run hug");
    let from_root = scratch.hug(&["--json", "refs", "parse", "pkg/src/parse.ts"]);
    for (label, output) in [("pkg/src", from_src), ("root", from_root)] {
        assert_eq!(output.status.code(), Some(0), "{label}: {}", stderr_of(&output));
        let json = json_of(&String::from_utf8_lossy(&output.stdout));
        assert_eq!(json["scope"]["kind"], "package", "{label}: {json}");
        assert_eq!(json["scope"]["name"], "pkg", "{label}: {json}");
        let files: Vec<&str> =
            json["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
        assert_eq!(files.len(), 2, "{label}: {json}");
        assert!(files[1].ends_with("lib/use.ts"), "{label}: {files:?}");
        assert_eq!(json["files"][1]["resolved"][0]["owner"]["qualified_name"].as_str().map(|name| name.ends_with("lib/use.ts#one")), Some(true), "{label}: {json}");
        assert!(!json.to_string().contains("other/use.ts"), "{label}: outside the package: {json}");
    }
}

/// `--callees` names the declaration each imported call resolves to in the
/// package (`resolved_target`, with its route), and nothing for a call the
/// package does not declare.
#[test]
fn callees_carry_the_package_declaration_they_resolve_to() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("src/lib.rs", "pub mod a;\npub mod b;\n"),
        ("src/a.rs", "pub fn helper() -> u8 {\n    1\n}\n"),
        ("src/b.rs", "use crate::a::helper;\n\npub fn run() -> u8 {\n    helper() + std::cmp::max(1, 2)\n}\n"),
    ]);
    let json = refs_json(&scratch, &["run", "--callees"]);
    let rows = json["files"][0]["occurrences"].as_array().expect("occurrences");
    let target_of = |written: &str| {
        rows.iter()
            .find(|row| row["target"]["qualified_name"].as_str().or(row["target"]["name"].as_str()) == Some(written))
            .unwrap_or_else(|| panic!("no {written} row: {json}"))["resolved_target"]
            .clone()
    };
    let helper = target_of("helper");
    assert_eq!(helper["file"], "src/a.rs", "{json}");
    assert_eq!(helper["qualified_name"], "src/a.rs#helper");
    assert_eq!(helper["kind"], "Function");
    assert_eq!(helper["route"][0]["kind"], "import");
    assert_eq!(helper["route"][0]["file"], "src/b.rs");
    assert!(target_of("std::cmp::max").is_null(), "outside the package: {json}");
    assert_eq!(json["scope"]["name"], "demo");

    let text = scratch.stdout(&["refs", "run", "--callees"]);
    assert!(text.contains("Package searched: demo (.)."), "{text}");
    // The package target replaces the file-local "Scoped to an import" note.
    assert!(text.contains("Call helper 4:5 → src/a.rs#helper\n"), "{text}");
    assert!(text.contains("Call std::cmp::max 4:26 — Unresolved (no binding"), "no target, the explanation stays: {text}");
}

/// A call through a local destructured from a literal `require` carries
/// the CommonJS export it resolves to.
#[test]
fn callees_resolve_a_required_member_alias() {
    let scratch = Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("api.js", "function read() {\n  return 1;\n}\n\nmodule.exports = { read };\n"),
        ("use.js", "const { read: parse } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
    ]);
    let json = refs_json(&scratch, &["run", "use.js", "--callees"]);
    let rows = json["files"][0]["occurrences"].as_array().expect("occurrences");
    let parse = rows.iter().find(|row| row["target"]["name"] == "parse").unwrap_or_else(|| panic!("no parse row: {json}"));
    assert_eq!(parse["resolved_target"]["qualified_name"], "api.js#read", "{json}");
    assert_eq!(parse["resolved_target"]["route"][0]["kind"], "import");
}

/// A type annotation on the declarator leaves the outgoing call resolved;
/// a renamed local with a default carries no package target.
#[test]
fn callees_resolve_an_annotated_required_member_alias_only() {
    let scratch = Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("api.js", "function read() {\n  return 1;\n}\n\nmodule.exports = { read };\n"),
        ("typed.ts", "const { read: parse }: { read: () => number } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
        ("fallback.ts", "const { read: parse = () => 0 } = require(\"./api\");\n\nfunction run() {\n  return parse();\n}\n"),
    ]);
    for (file, expected) in [("typed.ts", Some("api.js#read")), ("fallback.ts", None)] {
        let json = refs_json(&scratch, &["run", file, "--callees"]);
        let rows = json["files"][0]["occurrences"].as_array().expect("occurrences");
        let parse = rows.iter().find(|row| row["target"]["name"] == "parse").unwrap_or_else(|| panic!("no parse row: {json}"));
        assert_eq!(parse["resolved_target"]["qualified_name"].as_str(), expected, "{file}: {json}");
    }
}

/// An unreadable source of the language might declare a competing
/// `helper`, so the imported call carries no package target beside it.
#[test]
fn callees_carry_no_cross_file_target_beside_an_unreadable_source() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\n"),
        ("src/lib.rs", "pub mod a;\npub mod b;\n"),
        ("src/a.rs", "pub fn helper() -> u8 {\n    1\n}\n"),
        ("src/b.rs", "use crate::a::helper;\n\npub fn run() -> u8 {\n    helper()\n}\n"),
    ]);
    std::fs::write(scratch.repo.path().join("src/c.rs"), b"\xff\xfe not utf-8").expect("write bad file");
    let output = scratch.hug(&["--json", "refs", "run", "--callees"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    let json = json_of(&String::from_utf8(output.stdout).expect("utf-8 stdout"));
    let rows = json["files"][0]["occurrences"].as_array().expect("occurrences");
    let helper = rows.iter().find(|row| row["target"]["name"] == "helper").unwrap_or_else(|| panic!("no helper row: {json}"));
    assert!(helper["resolved_target"].is_null(), "{json}");
    assert_eq!(json["errors"][0]["file"], "src/c.rs", "{json}");
}

/// A forwarder whose appended competing re-export parsed only with
/// recovery proves nothing it forwards: no incoming row (default or
/// `--callers`) and no outgoing `resolved_target` pass through it, and each
/// direction lists it as a limited file.
#[test]
fn a_recovered_forwarder_proves_no_route_in_either_direction() {
    let scratch = Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("src/api.ts", "export function gone() {\n  return 1;\n}\n"),
        ("src/entry.ts", "export { gone } from './api';\nexport { gone } from\n"),
        ("src/use.ts", "import { gone } from './entry';\n\nexport function run() {\n  return gone();\n}\n"),
    ]);
    let incoming = refs_json(&scratch, &["gone", "src/api.ts"]);
    let listed: Vec<&str> = incoming["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
    assert_eq!(listed, ["src/api.ts"], "no proven row in use.ts: {incoming}");
    assert_eq!(incoming["coverage"]["limited_files"][0]["file"], "src/entry.ts", "{incoming}");

    let callers = scratch.stdout(&["refs", "gone", "src/api.ts", "--callers"]);
    assert!(!callers.contains("src/use.ts#run"), "{callers}");

    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    let rows = outgoing["files"][0]["occurrences"].as_array().expect("occurrences");
    let gone = rows.iter().find(|row| row["target"]["name"] == "gone").unwrap_or_else(|| panic!("no gone row: {outgoing}"));
    assert!(gone["resolved_target"].is_null(), "{outgoing}");
    assert_eq!(outgoing["coverage"]["limited_files"][0]["file"], "src/entry.ts", "{outgoing}");
}

/// The other branch of a wildcard barrel parsed with recovery, so it may
/// export a competing `gone`: no incoming row (default or `--callers`) and
/// no outgoing `resolved_target` is proven through the barrel, and each
/// direction lists the branch as a limited file.
#[test]
fn a_recovered_wildcard_branch_proves_no_route_in_either_direction() {
    let scratch = wildcard_barrel("export function other() {\n  return 1;\n}\nfunction writing(\n");
    let incoming = refs_json(&scratch, &["gone", "src/api.ts"]);
    let listed: Vec<&str> = incoming["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
    assert_eq!(listed, ["src/api.ts"], "no proven row in use.ts: {incoming}");
    assert_eq!(incoming["coverage"]["limited_files"][0]["file"], "src/replacement.ts", "{incoming}");

    let callers = scratch.stdout(&["refs", "gone", "src/api.ts", "--callers"]);
    assert!(!callers.contains("src/use.ts#run"), "{callers}");

    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    let rows = outgoing["files"][0]["occurrences"].as_array().expect("occurrences");
    let gone = rows.iter().find(|row| row["target"]["name"] == "gone").unwrap_or_else(|| panic!("no gone row: {outgoing}"));
    assert!(gone["resolved_target"].is_null(), "{outgoing}");
    assert_eq!(outgoing["coverage"]["limited_files"][0]["file"], "src/replacement.ts", "{outgoing}");
}

/// The control: a clean, noncompeting branch proves the call through the
/// barrel in both directions.
#[test]
fn a_clean_wildcard_branch_proves_the_route() {
    let scratch = wildcard_barrel("export function other() {\n  return 1;\n}\n");
    let callers = scratch.stdout(&["refs", "gone", "src/api.ts", "--callers"]);
    assert!(callers.contains("src/use.ts"), "{callers}");
    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    let rows = outgoing["files"][0]["occurrences"].as_array().expect("occurrences");
    let gone = rows.iter().find(|row| row["target"]["name"] == "gone").unwrap_or_else(|| panic!("no gone row: {outgoing}"));
    assert_eq!(gone["resolved_target"]["file"], "src/api.ts", "{outgoing}");
}

/// `src/use.ts` calls `gone` through `export *` from `src/api.ts` and
/// `src/replacement.ts` (`replacement`).
fn wildcard_barrel(replacement: &str) -> Scratch {
    Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("src/api.ts", "export function gone() {\n  return Math.abs(1);\n}\n"),
        ("src/entry.ts", "export * from './api';\nexport * from './replacement';\n"),
        ("src/replacement.ts", replacement),
        ("src/use.ts", "import { gone } from './entry';\n\nexport function run() {\n  return gone();\n}\n"),
    ])
}

/// The outgoing targets of `run` judge `src/api.ts` (the target) by the
/// parse fact stored with its declarations: its stored analysis gains no
/// occurrences section.
#[test]
fn an_outgoing_target_check_stores_no_occurrences_for_the_target() {
    let scratch = wildcard_barrel("export function other() {\n  return 1;\n}\n");
    scratch.stdout(&["--json", "functions", "src/api.ts"]);
    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    let rows = outgoing["files"][0]["occurrences"].as_array().expect("occurrences");
    let gone = rows.iter().find(|row| row["target"]["name"] == "gone").unwrap_or_else(|| panic!("no gone row: {outgoing}"));
    assert_eq!(gone["resolved_target"]["file"], "src/api.ts", "{outgoing}");
    let dump = json_of(&scratch.stdout(&["cache", "dump", "src/api.ts"]));
    let kinds: Vec<&str> =
        dump["sections"].as_array().expect("sections").iter().map(|section| section["kind"].as_str().expect("kind")).collect();
    assert!(!kinds.contains(&"occurrences"), "{kinds:?}");
    let items = dump["sections"].as_array().expect("sections").iter().find(|section| section["kind"] == "items").expect("items");
    assert_eq!(items["contents"]["items"]["parsed_with_recovery"], false, "{items}");
}

/// A caller whose unfinished local may shadow the import, and a target file
/// holding an unfinished duplicate, prove no outgoing `resolved_target`,
/// and each is listed as a limited file; the clean pair proves the call.
#[test]
fn a_recovered_caller_or_target_proves_no_outgoing_target() {
    const API: &str = "export function gone() {\n  return 1;\n}\n";
    const CALLER: &str = "import { gone } from './api';\n\nexport function run() {\n  return gone();\n}\n";
    let scratch = Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("src/api.ts", API),
        ("src/use.ts", "import { gone } from './api';\n\nexport function run() {\n  return gone();\n  const gone =\n}\n"),
    ]);
    let gone_row = |outgoing: &Value| -> Value {
        let rows = outgoing["files"][0]["occurrences"].as_array().expect("occurrences");
        rows.iter().find(|row| row["target"]["name"] == "gone").cloned().unwrap_or_else(|| panic!("no gone row: {outgoing}"))
    };
    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    assert!(gone_row(&outgoing)["resolved_target"].is_null(), "recovered caller: {outgoing}");
    assert_eq!(outgoing["coverage"]["limited_files"][0]["file"], "src/use.ts", "{outgoing}");

    let write = |relative: &str, contents: &str| std::fs::write(scratch.repo.path().join(relative), contents).expect("write fixture");
    write("src/use.ts", CALLER);
    write("src/api.ts", &format!("{API}export function gone() {{\n"));
    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    assert!(gone_row(&outgoing)["resolved_target"].is_null(), "recovered target: {outgoing}");
    assert_eq!(outgoing["coverage"]["limited_files"][0]["file"], "src/api.ts", "{outgoing}");

    write("src/api.ts", API);
    let outgoing = refs_json(&scratch, &["run", "src/use.ts", "--callees"]);
    assert_eq!(gone_row(&outgoing)["resolved_target"]["file"], "src/api.ts", "clean: {outgoing}");
    assert_eq!(outgoing["coverage"]["limited_files"], serde_json::json!([]), "{outgoing}");
}

/// A base class imported under a local alias is listed under the class
/// whose clause names it, and `--callers` leaves the clause out.
#[test]
fn an_aliased_base_clause_is_owned_by_its_class_and_no_caller() {
    let scratch = Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("src/api.ts", "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n"),
        ("src/kid.ts", "import { Shape as GeoShape } from './api';\n\nexport class Kid extends GeoShape {}\n"),
    ]);
    let json = refs_json(&scratch, &["Shape", "src/api.ts"]);
    let kid = json["files"].as_array().expect("files").iter().find(|file| file["file"] == "src/kid.ts").expect("kid.ts");
    let rows: Vec<(Option<&str>, Option<&str>, Option<&str>)> = kid["resolved"]
        .as_array()
        .expect("resolved")
        .iter()
        .map(|row| (row["kind"].as_str(), row["written"].as_str(), row["owner"]["qualified_name"].as_str()))
        .collect();
    assert!(rows.contains(&(Some("Usage"), Some("GeoShape"), Some("src/kid.ts#Kid"))), "{json}");
    assert_eq!(rows.iter().filter(|row| row.1 == Some("GeoShape")).count(), 1, "one row for the written site: {json}");

    let callers = refs_json(&scratch, &["Shape", "src/api.ts", "--callers"]);
    assert!(callers["files"].as_array().expect("files").iter().all(|file| file["file"] != "src/kid.ts"), "{callers}");
}

/// A second-pass language searches the package's other files: without a
/// `go.mod` a Go call in the same directory is proven, and so is a C call
/// through a quoted include; a same-named call the language cannot prove is
/// not listed.
#[test]
fn second_pass_languages_prove_uses_in_other_files() {
    let scratch = Scratch::new(&[
        ("a.go", "package main\n\nfunc helper() int { return 1 }\n\nfunc main() { helper() }\n"),
        ("b.go", "package main\n\nfunc other() int { return helper() }\n"),
        ("sub/c.go", "package sub\n\nfunc far() int { return helper() }\n"),
        ("util.h", "static inline int twice(int x) { return x + x; }\n"),
        ("main.c", "#include \"util.h\"\n\nint run(void) { return twice(2); }\n"),
        ("stray.c", "int stray(void) { return twice(3); }\n"),
    ]);
    let json = refs_json(&scratch, &["helper"]);
    let files: Vec<&str> = json["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
    assert_eq!(files, vec!["a.go", "b.go"], "another directory proves nothing without go.mod: {json}");
    assert_eq!(json["files"][1]["resolved"][0]["owner"]["qualified_name"], "b.go#main.other", "{json}");
    assert_eq!(json["coverage"]["limits"], serde_json::json!([]), "{json}");
    assert_eq!(json["scope"]["kind"], "directory", "{json}");

    let json = refs_json(&scratch, &["twice"]);
    let files: Vec<&str> = json["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
    assert_eq!(files, vec!["util.h", "main.c"], "stray.c includes nothing: {json}");
    assert_eq!(json["files"][1]["resolved"][0]["route"][0]["kind"], "import", "{json}");
    let callers = scratch.stdout(&["refs", "twice", "--callers"]);
    assert!(callers.contains("Resolved (proven by package resolution)"), "{callers}");
    assert!(callers.contains("main.c#run"), "{callers}");
    assert!(!callers.contains("stray.c"), "{callers}");
}

/// The envelope carries its own report version (2) and ends with
/// `errors`; an unreadable file is reported there with exit status 1.
#[test]
fn the_json_envelope_is_versioned_and_ends_with_errors() {
    let scratch = scratch();
    let stdout = scratch.stdout(&["--json", "refs", "parse", "app.ts"]);
    assert!(
        stdout.starts_with(r#"{"report_schema_version":2,"schema_version":{"major":5,"minor":4},"root_dir":"#),
        "{}",
        &stdout[..120.min(stdout.len())]
    );
    assert!(stdout.ends_with(",\"errors\":[]}\n"), "`errors` closes the report");
    let json = json_of(&stdout);
    let keys: Vec<&str> = json.as_object().expect("object").keys().map(String::as_str).collect();
    let mut expected = vec![
        "boundary",
        "coverage",
        "declaration",
        "direction",
        "errors",
        "files",
        "scope",
        "report_schema_version",
        "root_dir",
        "schema_version",
        "selector",
    ];
    expected.sort_unstable();
    let mut sorted = keys.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, expected);
    // The selected record is trimmed and relative like `--json` records.
    assert_eq!(json["declaration"]["source"]["file_path"], "app.ts");
    assert!(json["declaration"]["source"].get("declaration_text").is_none());

    let broken = Scratch::new(&[("ok.ts", "function fine() { fine(); }\n"), ("bad.ts", "")]);
    std::fs::write(broken.repo.path().join("bad.ts"), [0x66u8, 0xff, 0xfe, 0x0a]).expect("write");
    let output = broken.hug(&["--json", "refs", "fine"]);
    assert_eq!(output.status.code(), Some(1));
    let json = json_of(&String::from_utf8(output.stdout).expect("utf-8"));
    assert_eq!(json["errors"][0]["file"], "bad.ts");
    assert_eq!(json["declaration"]["identity"]["name"], "fine");
}

/// The text report: heading, boundary, established rows grouped by owner
/// with file-level code labeled by its span, and suggestions in their own
/// group.
#[test]
fn the_text_report_groups_rows_by_owner_and_labels_ownerless_code() {
    let scratch = scratch();
    let text = scratch.stdout(&["refs", "parse", "app.ts"]);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("References to "), "{text}");
    assert!(lines[0].contains("parse"), "{text}");
    assert!(lines[0].ends_with("app.ts:3:8"), "{text}");
    assert!(lines[1].starts_with(BOUNDARY), "{text}");
    let go = lines.iter().position(|line| line.trim() == "app.ts#go 4:1").expect("go heading");
    assert_eq!(lines[go + 1].trim(), "- Call parse 4:30");
    assert_eq!(lines[go + 2].trim(), "- Call parse 4:39");
    assert!(lines.iter().any(|line| line.trim() == "file-level code [1:1–15:1]"), "{text}");
    assert!(!text.contains("Name-only suggestions"), "{text}");

    let member = scratch.stdout(&["refs", "app.ts#A.run", "app.ts"]);
    assert!(member.contains("Name-only suggestions"), "{member}");
    assert!(!member.contains("Established"), "{member}");
    assert!(member.contains("- Call x.run 4:23 — NameOnly, candidates: app.ts#A.run, app.ts#B.run"), "{member}");

    let callees = scratch.stdout(&["refs", "tool", "--callees", "tools.rs"]);
    assert!(callees.contains("Callees of "), "{callees}");
    assert!(callees.contains("Scoped to an import"), "{callees}");
    assert!(callees.contains("Unresolved"), "{callees}");
}

/// A warm run answers from the cache with the same report.
#[test]
fn a_warm_run_hits_the_cache_with_the_same_report() {
    let scratch = scratch();
    let cold = scratch.hug(&["--json", "--verbose", "refs", "parse", "app.ts"]);
    let warm = scratch.hug(&["--json", "--verbose", "refs", "parse", "app.ts"]);
    assert_eq!(stdout_of(warm.clone(), &[]), stdout_of(cold, &[]));
    let stderr = stderr_of(&warm);
    assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses"), "{stderr}");
    assert!(stderr.contains("parsed 0 files"), "{stderr}");
}

/// A selector is required, `--callers` and `--callees` conflict, and every
/// format but text and `--json`, and every declaration selector, is
/// rejected before any file is read.
#[test]
fn missing_selectors_conflicts_and_unsupported_formats_are_rejected() {
    let scratch = scratch();
    let cases: [(&[&str], &str); 8] = [
        (&["refs"], "needs a declaration"),
        (&["refs", "parse", "--callers", "--callees"], "cannot be used with"),
        (&["--json-full", "refs", "parse"], "`--json-full`"),
        (&["refs", "parse", "--jsonl"], "--jsonl"),
        (&["refs", "parse", "--format", "table"], "--format"),
        (&["refs", "parse", "--count"], "--count"),
        (&["refs", "parse", "--kind", "function"], "--kind"),
        (&["refs", "parse", "--exclude-symbols", "x"], "--exclude-symbols"),
    ];
    for (args, expected) in cases {
        let output = scratch.hug(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {}", stderr_of(&output));
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(stderr_of(&output).contains(expected), "{args:?}: {}", stderr_of(&output));
    }
}

/// Lexical lookup stops where no binding is established: a call inside a
/// `with` body is only a suggestion and its function's recursion stays
/// unknown; an inline module's call never reaches its parent's function;
/// an `if let` binding is not the `else` branch's.
#[test]
fn boundaries_that_establish_no_binding_list_no_established_rows() {
    let scratch = Scratch::new(&[
        ("rec.js", "function f(obj) { with (obj) { f(obj); } }\n"),
        ("module.rs", "fn f() {}\nmod m { pub fn g() { f(); } }\n"),
        ("cond.rs", "fn f() {}\nfn g(x: Option<fn()>) {\n    if let Some(f) = x { f(); } else { f(); }\n    f();\n}\n"),
    ]);

    let with = refs_json(&scratch, &["f", "--callers", "rec.js"]);
    assert!(rows(&with, "occurrences").is_empty(), "{with}");
    assert_eq!(rows(&with, "name_only_suggestions"), vec![row("Call", "f", "1:32", "NameOnly")]);
    let full = json_of(&scratch.stdout(&["--json-full", "symbols", "rec.js"]));
    let recursion: Vec<&Value> = full["indexes"][0]["symbols"]
        .as_array()
        .expect("symbols")
        .iter()
        .filter(|record| record["identity"]["name"] == "f")
        .map(|record| &record["semantics"]["is_recursive"])
        .collect();
    assert_eq!(recursion, vec![&Value::from("Unknown")], "a `with` body may intercept the self-call");

    let module = refs_json(&scratch, &["module.rs#f", "--callers", "module.rs"]);
    assert!(rows(&module, "occurrences").is_empty(), "{module}");
    assert_eq!(rows(&module, "name_only_suggestions"), vec![row("Call", "f", "2:22", "NameOnly")]);

    let conditional = refs_json(&scratch, &["cond.rs#f", "--callers", "cond.rs"]);
    assert_eq!(
        rows(&conditional, "occurrences"),
        vec![row("Call", "f", "3:40", "Scoped"), row("Call", "f", "4:5", "Scoped")],
        "the `else` call and the call after the `if`, never the consequence's"
    );
}

/// A Rust pattern name binds or reads a constant by lookup, never by its
/// spelling: a capitalized pattern named like the function binds a new
/// local, so the function has no caller and is not recursive, and a
/// lowercase constant's pattern and body names are both references to it.
#[test]
fn rust_pattern_names_never_invent_self_calls_or_hide_constant_reads() {
    let scratch = Scratch::new(&[
        (
            "upper.rs",
            "fn F(x: fn()) {\n    if let F = x { F(); }\n    while let F = x { F(); }\n    match x { F => F() }\n    \
             match x { mut F => F() }\n    match x { ref F => F() }\n}\n",
        ),
        (
            "lower.rs",
            "const f: u8 = 1;\npub fn g(x: u8) {\n    match x { f => { f; }, _ => {} }\n    if let f = x { f; }\n    \
             while let f = x { f; }\n    match x { f if f == 1 => {}, _ => {} }\n}\n",
        ),
    ]);

    let callers = refs_json(&scratch, &["F", "--callers", "upper.rs"]);
    assert!(rows(&callers, "occurrences").is_empty(), "{callers}");
    assert!(rows(&callers, "name_only_suggestions").is_empty(), "{callers}");
    let full = json_of(&scratch.stdout(&["--json-full", "symbols", "upper.rs"]));
    let recursion: Vec<&Value> = full["indexes"][0]["symbols"]
        .as_array()
        .expect("symbols")
        .iter()
        .filter(|record| record["identity"]["name"] == "F")
        .map(|record| &record["semantics"]["is_recursive"])
        .collect();
    assert_eq!(recursion, vec![&Value::from("Unknown")], "each call goes through a pattern local");

    let constant = refs_json(&scratch, &["f", "lower.rs"]);
    assert_eq!(
        rows(&constant, "occurrences"),
        vec![
            row("Usage", "f", "3:15", "Scoped"),
            row("Usage", "f", "3:22", "Scoped"),
            row("Usage", "f", "4:12", "Scoped"),
            row("Usage", "f", "4:20", "Scoped"),
            row("Usage", "f", "5:15", "Scoped"),
            row("Usage", "f", "5:23", "Scoped"),
            row("Usage", "f", "6:15", "Scoped"),
            row("Usage", "f", "6:20", "Scoped"),
        ],
        "every pattern and body `f` reads the constant: {constant}"
    );
}

/// `hug symbols` lists no declaration for a pattern name that binds
/// nothing (the rule `refs` follows): `Some(C)` reading a constant in
/// `if let`, `while let` and `match`, a struct shorthand reading one, a
/// refutable name an import may supply, and `Some` itself; `Some(x)` and
/// `Some(C)` with no constant in view are locals, `Some(mut C)` binds but
/// the locals query records no moded name.
#[test]
fn symbols_list_no_declaration_for_pattern_names_that_bind_nothing() {
    let scratch = Scratch::new(&[
        (
            "reads.rs",
            "const C: u8 = 1;\npub struct S {\n    pub C: u8,\n}\nmod m {\n    pub const D: u8 = 2;\n}\nuse m::D;\n\
             pub fn g(x: Option<u8>, s: S) {\n    if let Some(C) = x {}\n    while let Some(C) = x {\n        break;\n    }\n    \
             match x {\n        Some(C) => {}\n        Some(D) => {}\n        _ => {}\n    }\n    if let S { C } = s {}\n}\n",
        ),
        (
            "binds.rs",
            "pub fn h(x: Option<u8>) {\n    if let Some(y) = x {\n        y;\n    }\n    if let Some(C) = x {\n        C;\n    }\n    \
             if let Some(mut M) = x {\n        M += 1;\n        M;\n    }\n}\n",
        ),
    ]);

    let json = json_of(&scratch.stdout(&["--json", "symbols", "--all-scopes", "reads.rs", "binds.rs"]));
    let mut listed: Vec<(String, String, u64)> = json["files"]
        .as_array()
        .expect("files")
        .iter()
        .flat_map(|file| file["symbols"].as_array().expect("symbols").clone())
        .filter(|record| record["scope"] == "Local")
        .map(|record| {
            let file = record["source"]["file_path"].as_str().expect("file").to_string();
            let name = record["identity"]["name"].as_str().expect("name").to_string();
            (file, name, record["source"]["name_span"]["start"]["line"].as_u64().expect("line"))
        })
        .collect();
    listed.sort();
    let expected: Vec<(String, String, u64)> = [
        ("binds.rs", "C", 5),
        ("binds.rs", "x", 1),
        ("binds.rs", "y", 2),
        ("reads.rs", "s", 9),
        ("reads.rs", "x", 9),
    ]
    .into_iter()
    .map(|(file, name, line)| (file.to_string(), name.to_string(), line))
    .collect();
    assert_eq!(listed, expected, "{json}");
}

/// A named function or generator expression's own name is visible only
/// inside the expression: its inner call is never a caller of the outer
/// declaration of that name, and only the final outer call is established.
#[test]
fn named_function_expressions_never_call_the_outer_declaration() {
    let source = |star: &str| format!("function f() {{}}\nconst g = function{star} f() {{\n  f();\n}};\nf();\n");
    let (function, generator) = (source(""), source("*"));
    let scratch = Scratch::new(&[
        ("function.ts", function.as_str()),
        ("function.js", function.as_str()),
        ("generator.ts", generator.as_str()),
        ("generator.js", generator.as_str()),
    ]);

    for file in ["function.ts", "function.js", "generator.ts", "generator.js"] {
        let callers = refs_json(&scratch, &["f", "--callers", file]);
        assert_eq!(rows(&callers, "occurrences"), vec![row("Call", "f", "5:1", "Scoped")], "{file}: {callers}");
        assert!(rows(&callers, "name_only_suggestions").is_empty(), "{file}: {callers}");
    }
}

/// A parameter default is evaluated before the body and cannot see the
/// body's `var`: in every callable form, the default's call is a caller of
/// the outer `f` and a callee of the callable bound to that `f`, while the
/// body's call binds the body's own `f`.
#[test]
fn parameter_defaults_call_the_outer_declaration_not_a_body_var() {
    // (file stem, header, closing, the callable's selector); a function or
    // generator expression is an anonymous owner and a generator
    // declaration is not extracted, so neither has a callees report.
    let forms: &[(&str, &str, &str, Option<&str>)] = &[
        ("declaration", "function g(x = f()) {", "}", Some("g")),
        ("arrow", "const g = (x = f()) => {", "};", Some("g")),
        ("expression", "const g = function (x = f()) {", "};", None),
        ("generator", "function* g(x = f()) {", "}", None),
        ("generator_expression", "const g = function* (x = f()) {", "};", None),
        ("method", "class C { g(x = f()) {", "} }", Some("C.g")),
        ("constructor", "class C { constructor(x = f()) {", "} }", Some("C.constructor")),
    ];
    let sources: Vec<(String, String)> = forms
        .iter()
        .flat_map(|(stem, header, closing, _)| {
            let source = format!("function f() {{}}\n{header}\n  f();\n  var f = () => {{}};\n{closing}\nf();\n");
            ["ts", "js"].map(|extension| (format!("{stem}.{extension}"), source.clone()))
        })
        .collect();
    let files: Vec<(&str, &str)> = sources.iter().map(|(name, source)| (name.as_str(), source.as_str())).collect();
    let scratch = Scratch::new(&files);

    for (stem, header, _, callable) in forms {
        let column = header.find("f()").expect("default call") + 1;
        for extension in ["ts", "js"] {
            let file = format!("{stem}.{extension}");
            // `f` names the outer function and the body `var` (an anonymous
            // callable gives its locals no prefix): select the outer one by ID.
            let listing = scratch.hug(&["refs", "f", &file]);
            assert_eq!(listing.status.code(), Some(1), "{file}: two declarations named `f`");
            let listing = stderr_of(&listing);
            let outer = listing
                .lines()
                .find(|line| line.trim_start().starts_with(&format!("{file}:1:1 ")))
                .and_then(|line| line.split_whitespace().last())
                .unwrap_or_else(|| panic!("{file}: outer `f` in {listing}"))
                .to_string();
            let callers = refs_json(&scratch, &["--id", &outer, "--callers", &file]);
            assert_eq!(
                rows(&callers, "occurrences"),
                vec![row("Call", "f", &format!("2:{column}"), "Scoped"), row("Call", "f", "6:1", "Scoped")],
                "{file}: {callers}"
            );
            assert!(rows(&callers, "name_only_suggestions").is_empty(), "{file}: {callers}");

            let Some(callable) = callable else { continue };
            let callees = refs_json(&scratch, &[&format!("{file}#{callable}"), "--callees", &file]);
            let calls = callees["files"][0]["occurrences"].as_array().unwrap_or_else(|| panic!("{file}: {callees}"));
            let targets: Vec<(String, Option<&str>)> = calls
                .iter()
                .map(|call| {
                    let line = &call["span"]["start"]["line"];
                    (format!("{line}:{}", call["confidence"]), call["target"]["id"].as_str())
                })
                .collect();
            assert_eq!(targets.len(), 2, "{file}: {callees}");
            assert_eq!(targets[0], ("2:\"Scoped\"".to_string(), Some(outer.as_str())), "{file}: {callees}");
            assert_eq!(targets[1].0, "3:\"Scoped\"", "{file}: {callees}");
            assert!(targets[1].1.is_some_and(|id| id != outer), "the body call binds the body `var`: {callees}");
        }
    }
}

/// A call through transparent wrappers is a call in every report direction:
/// established where file-local lookup binds it, and else a resolved row
/// when the package resolver proves it (Python, shell). A wrapped name passed as an argument stays a usage.
#[test]
fn wrapped_and_command_calls_are_listed_as_calls() {
    let scratch = Scratch::new(&[
        (
            "wrapped.ts",
            "function f(n: number) {\n  if (n) ((f))(n - 1);\n  (f as () => void)();\n  f!();\n  g((f));\n}\nfunction h() { (f)(); }\n",
        ),
        ("wrapped.py", "def f(n):\n    (f)(n)\n    g((f))\n\ndef h(x):\n    ((f))(x)\n"),
        ("tool.sh", "f() {\n  X=1 f arg\n}\ng() {\n  echo f\n  f\n}\n"),
    ]);

    let callers = refs_json(&scratch, &["f", "--callers", "wrapped.ts"]);
    assert_eq!(
        rows(&callers, "occurrences"),
        vec![
            row("Call", "f", "2:12", "Scoped"),
            row("Call", "f", "3:4", "Scoped"),
            row("Call", "f", "4:3", "Scoped"),
            row("Call", "f", "7:17", "Scoped"),
        ],
        "the argument `g((f))` is a usage: {callers}"
    );
    let callees = refs_json(&scratch, &["h", "--callees", "wrapped.ts"]);
    assert_eq!(rows(&callees, "occurrences"), vec![row("Call", "f", "7:17", "Scoped")]);

    let python = refs_json(&scratch, &["f", "--callers", "wrapped.py"]);
    assert!(rows(&python, "occurrences").is_empty(), "{python}");
    assert_eq!(
        suggested_or_resolved(&python),
        vec![row("Call", "f", "2:6", "Resolved"), row("Call", "f", "6:7", "Resolved")],
        "{python}"
    );

    let shell = refs_json(&scratch, &["f", "--callers", "tool.sh"]);
    assert_eq!(
        suggested_or_resolved(&shell),
        vec![row("Call", "f", "2:7", "Resolved"), row("Call", "f", "6:3", "Resolved")],
        "`echo f` passes `f` as a word: {shell}"
    );
    let callees = refs_json(&scratch, &["g", "--callees", "tool.sh"]);
    assert_eq!(
        rows(&callees, "occurrences"),
        vec![row("Call", "echo", "5:3", "Unresolved"), row("Call", "f", "6:3", "NameOnly")]
    );
}

/// A TypeScript instantiation expression (`f<number>` written apart from
/// its call) is a call of its operand in both directions, behind every
/// transparent wrapper; a member instantiated that way is a name-only
/// suggestion, and an instantiation that is only a value or an argument is
/// no call.
#[test]
fn instantiation_expression_calls_are_listed_as_calls() {
    let scratch = Scratch::new(&[(
        "generic.ts",
        "function f<T>() { (f<number>)(); }\nclass W { m<T>() {} }\nclass C<T> {}\nfunction g(obj: W) {\n  ((f<number>))();\n  (f<number>)!();\n  (f<number> as () => void)();\n  (f<number> satisfies () => void)();\n  (<() => void>f<number>)();\n  new (C<number>)();\n  (obj.m<number>)();\n  const x = f<number>;\n  consume(f<number>);\n}\n",
    )]);

    let callers = refs_json(&scratch, &["f", "--callers", "generic.ts"]);
    assert_eq!(
        rows(&callers, "occurrences"),
        vec![
            row("Call", "f", "1:20", "Scoped"),
            row("Call", "f", "5:5", "Scoped"),
            row("Call", "f", "6:4", "Scoped"),
            row("Call", "f", "7:4", "Scoped"),
            row("Call", "f", "8:4", "Scoped"),
            row("Call", "f", "9:16", "Scoped"),
        ],
        "the value and argument instantiations are usages: {callers}"
    );

    let callees = refs_json(&scratch, &["g", "--callees", "generic.ts"]);
    assert_eq!(
        rows(&callees, "occurrences"),
        vec![
            row("Call", "f", "5:5", "Scoped"),
            row("Call", "f", "6:4", "Scoped"),
            row("Call", "f", "7:4", "Scoped"),
            row("Call", "f", "8:4", "Scoped"),
            row("Call", "f", "9:16", "Scoped"),
            row("Call", "C", "10:8", "Scoped"),
            row("Call", "obj.m", "11:8", "NameOnly"),
            row("Call", "consume", "13:3", "Unresolved"),
        ]
    );

    let member = refs_json(&scratch, &["generic.ts#W.m", "generic.ts"]);
    assert!(rows(&member, "occurrences").is_empty(), "{member}");
    // `obj`'s written type proves the instantiated method call.
    assert_eq!(suggested_or_resolved(&member), vec![row("Call", "obj.m", "11:8", "Resolved")], "{member}");
}

/// Calling a Rust value (`Self::C()` with `const C: fn() = Self::f`) is
/// listed as a call of the value, never of the function its initializer
/// names, and the caller's own region is limited by `indirect_dispatch`, in
/// JSON and text.
#[test]
fn value_calls_are_listed_against_the_value_with_limited_coverage() {
    let scratch = Scratch::new(&[(
        "values.rs",
        "struct S;\nimpl S {\n    const C: fn() = Self::f;\n    fn f() { Self::C(); }\n}\n",
    )]);
    let value_id = declaration_id(&refs_json(&scratch, &["values.rs#S::C", "values.rs"]));
    let id = declaration_id(&refs_json(&scratch, &["values.rs#S::f", "values.rs"]));

    let callees = refs_json(&scratch, &["--id", &id, "--callees", "values.rs"]);
    assert_eq!(rows(&callees, "occurrences"), vec![row("Call", "Self::C", "4:20", "Scoped")]);
    assert_eq!(callees["files"][0]["occurrences"][0]["target"]["id"], value_id.as_str());
    let coverage = callees["files"][0]["coverage"].as_array().expect("coverage");
    let own: Vec<&Value> = coverage.iter().filter(|region| region["owner"]["id"] == id.as_str()).collect();
    assert_eq!(own.len(), 1, "{coverage:?}");
    assert_eq!(own[0]["state"], "Limited", "{coverage:?}");
    assert_eq!(own[0]["reasons"], serde_json::json!(["indirect_dispatch"]), "{coverage:?}");

    let text = scratch.stdout(&["refs", "--id", &id, "--callees", "values.rs"]);
    assert!(text.contains("limited (indirect_dispatch)"), "{text}");
}

/// Only a direct `eval` may add a `var` to its function: after an
/// optional (`eval?.(…)`) or tagged (``eval`…` ``) call, the nested
/// self-call is an established caller row of the inner `f` (fresh and on
/// a warm cache), `f` is recursive and `D` extends `Base`'s ID; after a
/// direct `eval` there is no established row.
#[test]
fn optional_and_tagged_eval_keep_established_callers() {
    let source = |statement: &str| {
        format!(
            "class Base {{}}\nfunction outer() {{\n    function f() {{\n        {statement}\n        class D extends Base {{}}\n        f();\n    }}\n}}\n"
        )
    };
    let files = [
        ("optional.js", source("eval?.(\"var f = 1\");"), true),
        ("tagged.js", source("eval`var f = 1`;"), true),
        ("optional.ts", source("(eval as any)?.(\"var f = 1\");"), true),
        ("tagged.ts", source("(eval)`var f = 1`;"), true),
        ("direct.js", source("eval(\"var f = 1\");"), false),
        ("direct.ts", source("((eval))(\"var f = 1\");"), false),
    ];
    let scratch = Scratch::new(&files.iter().map(|(name, text, _)| (*name, text.as_str())).collect::<Vec<_>>());

    for (file, _, binds_nothing) in &files {
        let id = declaration_id(&refs_json(&scratch, &[&format!("{file}#outer.f"), file]));
        for run in ["fresh", "warm"] {
            let callers = refs_json(&scratch, &["--id", &id, "--callers", file]);
            if *binds_nothing {
                assert_eq!(rows(&callers, "occurrences"), vec![row("Call", "f", "6:9", "Scoped")], "{file} {run}: {callers}");
                assert_eq!(callers["files"][0]["occurrences"][0]["target"]["id"], id.as_str(), "{file} {run}");
                assert_eq!(callers["files"][0]["occurrences"][0]["owner"]["id"], id.as_str(), "{file} {run}");
            } else {
                assert!(rows(&callers, "occurrences").is_empty(), "{file} {run}: {callers}");
            }
            assert!(rows(&callers, "name_only_suggestions").is_empty(), "{file} {run}: {callers}");
        }

        let full = json_of(&scratch.stdout(&["--json-full", "symbols", file]));
        let symbols = full["indexes"][0]["symbols"].as_array().expect("symbols");
        let named = |name: &str| symbols.iter().find(|record| record["identity"]["name"] == name).expect("record");
        let expected = if *binds_nothing { "Yes" } else { "Unknown" };
        assert_eq!(named("f")["semantics"]["is_recursive"], expected, "{file}");
        let base = &named("D")["relations"]["extends"][0];
        if *binds_nothing {
            assert_eq!(base["id"], named("Base")["id"], "{file}: {base}");
        } else {
            assert!(base["id"].is_null(), "{file}: {base}");
        }
    }
}

/// A cached entry whose written path for `Self::h()` was changed to
/// `Other::h` is refused and recomputed, so the callees report shows the
/// path the source writes, in text and JSON; the unedited entry is a hit
/// with the same report.
#[test]
fn a_stored_written_path_the_source_does_not_write_is_recomputed() {
    let scratch = Scratch::new(&[("paths.rs", "struct S;\nimpl S {\n    fn h() {}\n    fn f() { Self::h(); }\n}\n")]);
    let id = declaration_id(&refs_json(&scratch, &["paths.rs#S::f", "paths.rs"]));
    let entry = scratch.db();
    let written = tree_hugger::cache::testing::read_entry(&entry);
    let mut edited = written.clone();
    let occurrence = edited["occurrences"]
        .as_array_mut()
        .expect("occurrences")
        .iter_mut()
        .find(|occurrence| occurrence["target"]["name"] == "h")
        .expect("the `h` call");
    assert_eq!(occurrence["target"]["qualified_name"], "Self::h");
    occurrence["target"]["qualified_name"] = Value::String("Other::h".into());

    for format in [None, Some("--json")] {
        tree_hugger::cache::testing::write_entry(&entry, &edited);
        let mut args: Vec<&str> = format.into_iter().collect();
        args.extend(["--verbose", "refs", "--id", &id, "--callees", "paths.rs"]);
        let output = scratch.hug(&args);
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains("inconsistent stored analysis: an occurrence whose written path is not the source text ending at its name"),
            "{format:?}: {stderr}"
        );
        assert!(stderr.contains("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{format:?}: {stderr}");
        let stdout = stdout_of(output, &args);
        assert!(!stdout.contains("Other::h"), "{format:?}: {stdout}");
        if format.is_some() {
            assert_eq!(rows(&json_of(&stdout), "occurrences"), vec![row("Call", "Self::h", "4:20", "Scoped")]);
        } else {
            assert!(stdout.lines().any(|line| line.trim_end().ends_with("Call Self::h 4:20")), "{stdout}");
        }

        // The recomputed entry is served unedited.
        let warm = scratch.hug(&args);
        assert!(stderr_of(&warm).contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"));
        assert_eq!(stdout_of(warm, &args), stdout);
    }
}

/// A cached entry whose written path for `other::external()` was set to
/// `null` (its stored start kept) is refused and recomputed, so the callees
/// report keeps the path in text and JSON, never the bare `external`; the
/// recomputed entry is then a hit with the same report.
#[test]
fn a_deleted_written_path_is_recomputed_for_callees() {
    let scratch = Scratch::new(&[("lost.rs", "fn g() { other::external(); }\n")]);
    refs_json(&scratch, &["g", "lost.rs"]);
    let entry = scratch.db();
    let mut edited = tree_hugger::cache::testing::read_entry(&entry);
    let occurrence = edited["occurrences"]
        .as_array_mut()
        .expect("occurrences")
        .iter_mut()
        .find(|occurrence| occurrence["target"]["name"] == "external")
        .expect("the `external` call");
    assert_eq!(occurrence["target"]["qualified_name"], "other::external");
    occurrence["target"]["qualified_name"] = Value::Null;

    for format in [None, Some("--json")] {
        tree_hugger::cache::testing::write_entry(&entry, &edited);
        let mut args: Vec<&str> = format.into_iter().collect();
        args.extend(["--verbose", "refs", "g", "--callees", "lost.rs"]);
        let output = scratch.hug(&args);
        let stderr = stderr_of(&output);
        assert!(
            stderr.contains("inconsistent stored analysis: an occurrence whose written path disagrees with its stored start"),
            "{format:?}: {stderr}"
        );
        assert!(stderr.contains("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{format:?}: {stderr}");
        let stdout = stdout_of(output, &args);
        if format.is_some() {
            assert_eq!(rows(&json_of(&stdout), "occurrences"), vec![row("Call", "other::external", "1:17", "Unresolved")]);
        } else {
            assert!(stdout.lines().any(|line| line.contains("Call other::external 1:17")), "{stdout}");
            assert!(!stdout.lines().any(|line| line.contains("Call external ")), "{stdout}");
        }

        let warm = scratch.hug(&args);
        assert!(stderr_of(&warm).contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"));
        assert_eq!(stdout_of(warm, &args), stdout);
    }
}

/// Callees and callers show the full written target (`R4-F1`): roots,
/// right-nested and generic C++ paths, C# conditional receivers, PHP
/// nullsafe receivers and namespaces, Perl package and receiver paths, in
/// JSON and text. A rooted Rust self-call (`::f()`) is a name-only
/// suggestion of the root function, never an established row, and the
/// shadowing `let f` beside a rooted call has no row at all.
#[test]
fn callees_and_callers_show_the_full_written_target() {
    let scratch = Scratch::new(&[
        ("rooted.rs", "fn f() {\n    ::f();\n}\nfn g() {\n    let f = || {};\n    ::f();\n}\n"),
        (
            "paths.cpp",
            "void g() {\n    ::f();\n    A::B::f();\n    r4::f<int>();\n    obj.template m<int>();\n    N::C<int>::member();\n}\n",
        ),
        (
            "paths.cs",
            "class W { public void F() {} public System.Action A; }\nclass G { void g(W obj) {\n    obj?.F();\n    obj?.A?.Invoke();\n    global::N.C.M();\n} }\n",
        ),
        ("paths.php", "<?php\nfunction g($o) {\n    $o?->m();\n    \\Ns\\f();\n}\n"),
        ("paths.pl", "sub g {\n    R4::r4f();\n    R4->r4f();\n    $obj->r4f();\n}\n"),
    ]);

    let callees = |file: &str, name: &str| refs_json(&scratch, &[name, "--callees", file]);
    type Row = (String, String, String, String);
    // `(file, selector, callee rows)`.
    let expected: &[(&str, &str, Vec<Row>)] = &[
        ("rooted.rs", "rooted.rs#f", vec![row("Call", "::f", "2:7", "NameOnly")]),
        ("rooted.rs", "rooted.rs#g", vec![row("Call", "::f", "6:7", "NameOnly")]),
        (
            "paths.cpp",
            "g",
            vec![
                row("Call", "::f", "2:7", "Unresolved"),
                row("Call", "A::B::f", "3:11", "Unresolved"),
                row("Call", "r4::f", "4:9", "Unresolved"),
                row("Call", "obj.template m", "5:18", "Unresolved"),
                row("Call", "N::C<int>::member", "6:16", "Unresolved"),
            ],
        ),
        (
            "paths.cs",
            "paths.cs#G.g",
            vec![
                row("Call", "obj?.F", "3:10", "NameOnly"),
                row("Call", "obj?.A?.Invoke", "4:13", "Unresolved"),
                row("Call", "global::N.C.M", "5:17", "Unresolved"),
            ],
        ),
        (
            "paths.php",
            "g",
            vec![row("Call", "$o?->m", "3:10", "Unresolved"), row("Call", "\\Ns\\f", "4:9", "Unresolved")],
        ),
        (
            "paths.pl",
            "g",
            vec![
                row("Call", "R4::r4f", "2:9", "Unresolved"),
                row("Call", "R4->r4f", "3:9", "Unresolved"),
                row("Call", "$obj->r4f", "4:11", "Unresolved"),
            ],
        ),
    ];
    for (file, name, rows_expected) in expected {
        let json = callees(file, name);
        assert_eq!(&rows(&json, "occurrences"), rows_expected, "{file} {name} fresh: {json}");
        let args = ["--verbose", "--json", "refs", name, "--callees", file];
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let json = json_of(&stdout_of(warm, &args));
        assert_eq!(&rows(&json, "occurrences"), rows_expected, "{file} {name} warm: {json}");
        let text = scratch.stdout(&["refs", name, "--callees", file]);
        for (kind, written, at, _) in rows_expected {
            let listed = format!("{kind} {written} {at}");
            assert!(
                lists_row(&text, &listed),
                "{file} {name}: `{listed}` in {text}"
            );
        }
    }

    // The rooted calls suggest the root function only; nothing is
    // established, and the local `let f` is never a target or candidate.
    let callers = refs_json(&scratch, &["rooted.rs#f", "--callers", "rooted.rs"]);
    assert!(rows(&callers, "occurrences").is_empty(), "{callers}");
    assert_eq!(
        rows(&callers, "name_only_suggestions"),
        vec![row("Call", "::f", "2:7", "NameOnly"), row("Call", "::f", "6:7", "NameOnly")]
    );
    let local = refs_json(&scratch, &["rooted.rs#g::f", "rooted.rs"]);
    assert!(rows(&local, "occurrences").is_empty(), "{local}");
    assert!(rows(&local, "name_only_suggestions").is_empty(), "{local}");
    let text = scratch.stdout(&["refs", "rooted.rs#g::f", "rooted.rs"]);
    assert!(!text.contains("::f 6:7"), "{text}");

    let full = json_of(&scratch.stdout(&["--json-full", "symbols", "rooted.rs"]));
    let symbols = full["indexes"][0]["symbols"].as_array().expect("symbols");
    let recursion = |name: &str| {
        symbols
            .iter()
            .find(|record| record["identity"]["name"] == name && record["kind"] == "Function")
            .map(|record| record["semantics"]["is_recursive"].clone())
    };
    assert_eq!(recursion("f"), Some(Value::String("Unknown".into())), "never a false `No`");
    assert_eq!(recursion("g"), Some(Value::String("No".into())));
}

/// Invocation kinds in both directions (`R4-F2`): rooted wrapped calls,
/// C# conditional member calls, PHP variable calls and dynamic
/// construction, and Perl code-reference calls are listed as calls; PHP
/// callable creation (`f(...)`) is no call, so it is absent from callees
/// and callers and stays a usage in the default report. Cold and warm
/// JSON, and text.
#[test]
fn invocation_kinds_decide_callees_callers_and_the_default_report() {
    let scratch = Scratch::new(&[
        ("rooted.rs", "fn f() {}\nfn g() {\n    (::f)();\n    ((::f))();\n}\n"),
        ("rooted.cpp", "void f() {}\nvoid g() {\n    (::f)();\n    ((::f))();\n}\n"),
        (
            "calls.cs",
            "class W { public void F() {} public void M<T>() {} public System.Action A; }\nclass G { void g(W obj) {\n    obj?.F();\n    obj?.M<int>();\n    obj?.A();\n    obj?.A?.Invoke();\n} }\n",
        ),
        (
            "calls.php",
            "<?php\nfunction f() {}\nfunction g($cb, $o, $args) {\n    f(...);\n    consume(f(...));\n    $o->m(...);\n    $cb(...);\n    $cb();\n    ($cb)();\n    new $C();\n    f(...$args);\n}\n",
        ),
        ("calls.pl", "sub g {\n    $cb->();\n    &$cb();\n    $cb->m();\n}\n"),
    ]);
    type Row = (String, String, String, String);
    // `(file, selector, direction, key, rows)`; for incoming rows `key` is
    // `name_only_suggestions` and a `Resolved` row is one a package
    // resolver proves (PHP's global function `f`).
    let expected: Vec<(&str, &str, &str, &str, Vec<Row>)> = vec![
        (
            "rooted.rs",
            "g",
            "--callees",
            "occurrences",
            vec![row("Call", "::f", "3:8", "NameOnly"), row("Call", "::f", "4:9", "NameOnly")],
        ),
        (
            "rooted.rs",
            "f",
            "--callers",
            "name_only_suggestions",
            vec![row("Call", "::f", "3:8", "NameOnly"), row("Call", "::f", "4:9", "NameOnly")],
        ),
        (
            "rooted.cpp",
            "g",
            "--callees",
            "occurrences",
            vec![row("Call", "::f", "3:8", "NameOnly"), row("Call", "::f", "4:9", "NameOnly")],
        ),
        (
            "calls.cs",
            "calls.cs#G.g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "obj?.F", "3:10", "NameOnly"),
                row("Call", "obj?.M", "4:10", "NameOnly"),
                row("Call", "obj?.A", "5:10", "NameOnly"),
                row("Call", "obj?.A?.Invoke", "6:13", "Unresolved"),
            ],
        ),
        (
            "calls.cs",
            "calls.cs#W.F",
            "--callers",
            "name_only_suggestions",
            vec![row("Call", "obj?.F", "3:10", "NameOnly")],
        ),
        (
            "calls.cs",
            "calls.cs#W.A",
            "--all",
            "name_only_suggestions",
            vec![row("Call", "obj?.A", "5:10", "NameOnly"), row("Usage", "obj?.A", "6:10", "NameOnly")],
        ),
        (
            "calls.php",
            "g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "consume", "5:5", "Unresolved"),
                row("Call", "cb", "8:6", "NameOnly"),
                row("Call", "cb", "9:7", "NameOnly"),
                row("Call", "C", "10:10", "Unresolved"),
                row("Call", "f", "11:5", "NameOnly"),
            ],
        ),
        (
            "calls.php",
            "f",
            "--callers",
            "name_only_suggestions",
            vec![row("Call", "f", "11:5", "Resolved")],
        ),
        (
            "calls.php",
            "f",
            "--all",
            "name_only_suggestions",
            vec![
                row("Usage", "f", "4:5", "Resolved"),
                row("Usage", "f", "5:13", "Resolved"),
                row("Call", "f", "11:5", "Resolved"),
            ],
        ),
        (
            "calls.pl",
            "g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "$cb", "2:5", "Unresolved"),
                row("Call", "$cb", "3:6", "Unresolved"),
                row("Call", "$cb->m", "4:10", "Unresolved"),
            ],
        ),
    ];
    for (file, name, direction, key, rows_expected) in &expected {
        let mut args = vec!["--verbose", "--json", "refs", name];
        if *direction != "--all" {
            args.push(direction);
        }
        args.push(file);
        let listed = |json: &Value| if *key == "occurrences" { rows(json, key) } else { suggested_or_resolved(json) };
        let cold = json_of(&scratch.stdout(&args));
        assert_eq!(&listed(&cold), rows_expected, "{file} {name} {direction} cold: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(&listed(&warm), rows_expected, "{file} {name} {direction} warm: {warm}");

        let text_args: Vec<&str> = args.iter().copied().filter(|arg| !matches!(*arg, "--verbose" | "--json")).collect();
        let text = scratch.stdout(&text_args);
        for (kind, written, at, _) in rows_expected {
            let listed = format!("{kind} {written} {at}");
            assert!(
                lists_row(&text, &listed),
                "{file} {name} {direction}: `{listed}` in {text}"
            );
        }
        // PHP callable creation (lines 4–7) is never a call row.
        if *file == "calls.php" && *direction != "--all" {
            for at in ["4:5", "5:13", "6:9", "7:6"] {
                assert!(!text.contains(&format!(" {at}")), "{name} {direction}: `{at}` listed in {text}");
            }
        }
    }
    let text = scratch.stdout(&["refs", "g", "--callees", "rooted.cpp"]);
    assert!(text.contains("Call ::f 3:8 → rooted.cpp#f\n"), "the C++ resolver proves a rooted path: {text}");
}

/// Swift force-unwrapped and C# null-forgiving invocations (`R6-F1`) at
/// several grouping depths, bare, through a member and after a conditional
/// access, are callees of their owner and calls among the invoked
/// declaration's suggestions, with their written paths; an unwrapped value
/// that is not invoked is a usage, listed only in the default report.
/// ID-selected, cold and warm JSON, and text.
#[test]
fn null_assertion_invocations_are_callees_and_callers() {
    let scratch = Scratch::new(&[
        (
            "unwrap.swift",
            "class X { var cb: (() -> Void)? }\nfunc g(cb: (() -> Void)??, x: X) {\n    (cb!)!()\n    ((cb!)!)()\n    x.cb!()\n    (x.cb!)?()\n    _ = x.cb!\n}\n",
        ),
        (
            "forgiving.cs",
            "class G {\n    System.Action F;\n    void g(System.Action cb, G obj) {\n        cb!();\n        ((cb!)!)();\n        ((obj.F)!)();\n        obj?.F!();\n        obj.F!!();\n        var v = obj.F!;\n    }\n}\n",
        ),
    ]);
    type Row = (String, String, String, String);
    // `(file, selector resolved to an ID, direction, key, rows)`; for
    // incoming rows `key` is `name_only_suggestions` and a `Resolved` row is
    // one the package resolver proves (`obj.F` read through the typed `obj`).
    let expected: Vec<(&str, &str, &str, &str, Vec<Row>)> = vec![
        (
            "unwrap.swift",
            "unwrap.swift#g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "cb", "3:6", "NameOnly"),
                row("Call", "cb", "4:7", "NameOnly"),
                row("Call", "x.cb", "5:7", "NameOnly"),
                row("Call", "x.cb", "6:8", "NameOnly"),
            ],
        ),
        (
            "unwrap.swift",
            "unwrap.swift#X.cb",
            "--callers",
            "name_only_suggestions",
            vec![
                row("Call", "cb", "3:6", "NameOnly"),
                row("Call", "cb", "4:7", "NameOnly"),
                row("Call", "x.cb", "5:7", "NameOnly"),
                row("Call", "x.cb", "6:8", "NameOnly"),
            ],
        ),
        (
            "unwrap.swift",
            "unwrap.swift#X.cb",
            "--all",
            "name_only_suggestions",
            vec![
                row("Call", "cb", "3:6", "NameOnly"),
                row("Call", "cb", "4:7", "NameOnly"),
                row("Call", "x.cb", "5:7", "NameOnly"),
                row("Call", "x.cb", "6:8", "NameOnly"),
                row("Usage", "x.cb", "7:11", "NameOnly"),
            ],
        ),
        (
            "forgiving.cs",
            "forgiving.cs#G.g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "cb", "4:9", "NameOnly"),
                row("Call", "cb", "5:11", "NameOnly"),
                row("Call", "obj.F", "6:15", "NameOnly"),
                row("Call", "obj?.F", "7:14", "NameOnly"),
                row("Call", "obj.F", "8:13", "NameOnly"),
            ],
        ),
        (
            "forgiving.cs",
            "forgiving.cs#G.F",
            "--callers",
            "name_only_suggestions",
            vec![
                row("Call", "obj.F", "6:15", "NameOnly"),
                row("Call", "obj?.F", "7:14", "NameOnly"),
                row("Call", "obj.F", "8:13", "NameOnly"),
            ],
        ),
        (
            "forgiving.cs",
            "forgiving.cs#G.F",
            "--all",
            "name_only_suggestions",
            vec![
                row("Call", "obj.F", "6:15", "NameOnly"),
                row("Call", "obj?.F", "7:14", "NameOnly"),
                row("Call", "obj.F", "8:13", "NameOnly"),
                row("Usage", "obj.F", "9:21", "Resolved"),
            ],
        ),
    ];
    for (file, selector, direction, key, rows_expected) in &expected {
        let id = declaration_id(&refs_json(&scratch, &[selector, file]));
        let mut args = vec!["--verbose", "--json", "refs", "--id", &id];
        if *direction != "--all" {
            args.push(direction);
        }
        args.push(file);
        // The selector lookup above wrote the entries; remove them so this
        // run is cold.
        crate::clear_cache(&scratch);
        let cold = scratch.hug(&args);
        assert!(stderr_of(&cold).contains("0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{file}: {}", stderr_of(&cold));
        let cold = json_of(&stdout_of(cold, &args));
        let listed = if *key == "occurrences" { rows(&cold, key) } else { suggested_or_resolved(&cold) };
        assert_eq!(&listed, rows_expected, "{file} {selector} {direction} cold: {cold}");
        let other = if *key == "occurrences" { "name_only_suggestions" } else { "occurrences" };
        assert!(rows(&cold, other).is_empty(), "{file} {selector} {direction}: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(warm, cold, "{file} {selector} {direction} warm");

        let text_args: Vec<&str> = args.iter().copied().filter(|arg| !matches!(*arg, "--verbose" | "--json")).collect();
        let text = scratch.stdout(&text_args);
        for (kind, written, at, _) in rows_expected {
            let listed = format!("{kind} {written} {at}");
            assert!(
                lists_row(&text, &listed),
                "{file} {selector} {direction}: `{listed}` in {text}"
            );
        }
    }
}

/// Construction and implicit-member invocations (`R5-F1`): Java and Scala
/// generic construction, Swift specialized construction and implicit
/// members, C++ template allocation and braced construction are callees of
/// their owner and calls among the constructed type's incoming rows
/// (resolved where its package resolver proves them, else suggestions); type
/// arguments, qualifiers, receivers, arguments, annotations, an implicit
/// member value and array creation are never call rows. Cold and warm
/// JSON, and text.
#[test]
fn constructed_types_and_implicit_members_are_callees_and_callers() {
    let scratch = Scratch::new(&[
        (
            "construct.java",
            "class C<T> {}\nclass G {\n    void g(Object y) {\n        new C<String>(y);\n        new a.b.C<>();\n        outer.new C<String>() {};\n        C<String> x = null;\n        Object w = new C<String>[2];\n    }\n}\n",
        ),
        (
            "construct.scala",
            "class C[T]\nobject G {\n  def g(y: Int): Unit = {\n    new C[Int](y)\n    new a.b.C[Int] {}\n    new C[Int] with T\n    val x: C[Int] = null\n  }\n}\n",
        ),
        (
            "construct.swift",
            "class C<T> {\n    static func f() -> C<T> { fatalError() }\n}\nfunc g(x: Int) {\n    _ = C /* n */ <Int>()\n    _ = N.C /* n */ <Int>()\n    let _: C<Int> = .f()\n    let _: C<Int> = .f\n    let _: E = .some(x)\n}\n",
        ),
        (
            "construct.cpp",
            "template <typename T> struct C {};\nstruct Plain {};\nvoid g(int x) {\n    new C<int>();\n    new N::C<int>;\n    Plain{x};\n    N::C<int>{};\n    C<int> v{};\n    new Plain[2];\n}\n",
        ),
    ]);
    type Row = (String, String, String, String);
    // `(file, selector, direction, key, rows)`.
    let expected: Vec<(&str, &str, &str, &str, Vec<Row>)> = vec![
        (
            "construct.java",
            "construct.java#G.g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "C", "4:13", "NameOnly"),
                row("Call", "a.b.C", "5:17", "NameOnly"),
                row("Call", "outer.new C", "6:19", "NameOnly"),
            ],
        ),
        (
            "construct.java",
            "construct.java#C",
            "--callers",
            "name_only_suggestions",
            vec![row("Call", "a.b.C", "5:17", "NameOnly"), row("Call", "outer.new C", "6:19", "NameOnly")],
        ),
        (
            "construct.java",
            "construct.java#C",
            "--all",
            "name_only_suggestions",
            vec![row("Call", "a.b.C", "5:17", "NameOnly"), row("Call", "outer.new C", "6:19", "NameOnly")],
        ),
        (
            "construct.scala",
            "construct.scala#G.g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "C", "4:9", "NameOnly"),
                row("Call", "a.b.C", "5:13", "NameOnly"),
                row("Call", "C", "6:9", "NameOnly"),
            ],
        ),
        (
            "construct.scala",
            "construct.scala#C",
            "--all",
            "name_only_suggestions",
            vec![row("Call", "a.b.C", "5:13", "NameOnly")],
        ),
        (
            "construct.swift",
            "construct.swift#g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "C", "5:9", "NameOnly"),
                row("Call", "N.C", "6:11", "NameOnly"),
                row("Call", "f", "7:22", "NameOnly"),
                row("Call", "some", "9:17", "Unresolved"),
            ],
        ),
        (
            "construct.swift",
            "construct.swift#C.f",
            "--all",
            "name_only_suggestions",
            vec![row("Call", "f", "7:22", "NameOnly"), row("Usage", "f", "8:22", "NameOnly")],
        ),
        (
            "construct.cpp",
            "construct.cpp#g",
            "--callees",
            "occurrences",
            vec![
                row("Call", "C", "4:9", "NameOnly"),
                row("Call", "N::C", "5:12", "NameOnly"),
                row("Call", "Plain", "6:5", "NameOnly"),
                row("Call", "N::C", "7:8", "NameOnly"),
            ],
        ),
        (
            "construct.cpp",
            "construct.cpp#Plain",
            "--all",
            "name_only_suggestions",
            vec![],
        ),
    ];
    for (file, name, direction, key, rows_expected) in &expected {
        let mut args = vec!["--verbose", "--json", "refs", name];
        if *direction != "--all" {
            args.push(direction);
        }
        args.push(file);
        let cold = json_of(&scratch.stdout(&args));
        assert_eq!(&rows(&cold, key), rows_expected, "{file} {name} {direction} cold: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(&rows(&warm, key), rows_expected, "{file} {name} {direction} warm: {warm}");

        let text_args: Vec<&str> = args.iter().copied().filter(|arg| !matches!(*arg, "--verbose" | "--json")).collect();
        let text = scratch.stdout(&text_args);
        for (kind, written, at, _) in rows_expected {
            let listed = format!("{kind} {written} {at}");
            assert!(
                lists_row(&text, &listed),
                "{file} {name} {direction}: `{listed}` in {text}"
            );
        }
    }
    let text = scratch.stdout(&["refs", "construct.java#G.g", "--callees", "construct.java"]);
    assert!(text.contains("Call C 4:13 → construct.java#C\n"), "the Java resolver proves the constructed class: {text}");

    // The constructions and type uses a resolver proves in the type's own
    // file are its resolved rows, in place of their suggestions; a written
    // qualifier (`a.b.C`, `outer.new C`) is not proven and stays one.
    for (file, name, direction, proven) in [
        ("construct.java", "construct.java#C", "--callers", &["4:13"][..]),
        ("construct.java", "construct.java#C", "--all", &["4:13", "7:9", "8:24"]),
        ("construct.scala", "construct.scala#C", "--all", &["4:9", "6:9", "7:12"]),
        ("construct.cpp", "construct.cpp#Plain", "--all", &["6:5", "9:9"]),
    ] {
        let mut args = vec![name];
        if direction != "--all" {
            args.push(direction);
        }
        args.push(file);
        let report = refs_json(&scratch, &args);
        assert_eq!(own_spans(&report, "resolved"), proven, "{file} {name} {direction}: {report}");
    }
}

/// Java receivers written before `new` (`R5-F3`): every report row shows
/// the full written target (`outer.new C`, `(outer).new C`, `this.new C`,
/// `factory().new C`, `holder.outer.new C`), type arguments and an anonymous
/// body excluded, in the default report, `--callers` and `--callees`, cold
/// and warm JSON and text; the receiver call `factory()` stays its own row
/// and the constructed type stays a `NameOnly` suggestion.
#[test]
fn receiver_qualified_constructions_report_their_written_target() {
    let scratch = Scratch::new(&[(
        "receivers.java",
        "class G {\n    class C {}\n    void g(G outer) {\n        outer.new C();\n        (outer).new C();\n        this.new C();\n        factory().new C();\n        holder.outer.new C();\n        outer.new C<String>();\n        outer.new C() {};\n    }\n    G factory() { return this; }\n}\n",
    )]);
    let constructed = vec![
        row("Call", "outer.new C", "4:19", "NameOnly"),
        row("Call", "(outer).new C", "5:21", "NameOnly"),
        row("Call", "this.new C", "6:18", "NameOnly"),
        row("Call", "factory().new C", "7:23", "NameOnly"),
        row("Call", "holder.outer.new C", "8:26", "NameOnly"),
        row("Call", "outer.new C", "9:19", "NameOnly"),
        row("Call", "outer.new C", "10:19", "NameOnly"),
    ];
    let mut callees = constructed.clone();
    callees.insert(3, row("Call", "factory", "7:9", "NameOnly"));
    type Row = (String, String, String, String);
    // `(selector, direction, key, rows)`.
    let expected: [(&str, &str, &str, Vec<Row>); 3] = [
        ("receivers.java#G.C", "--all", "name_only_suggestions", constructed.clone()),
        ("receivers.java#G.C", "--callers", "name_only_suggestions", constructed),
        ("receivers.java#G.g", "--callees", "occurrences", callees),
    ];
    for (name, direction, key, rows_expected) in &expected {
        let mut args = vec!["--verbose", "--json", "refs", name];
        if *direction != "--all" {
            args.push(direction);
        }
        args.push("receivers.java");
        let cold = json_of(&scratch.stdout(&args));
        assert_eq!(&rows(&cold, key), rows_expected, "{name} {direction} cold: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{name}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(&rows(&warm, key), rows_expected, "{name} {direction} warm: {warm}");

        let text_args: Vec<&str> = args.iter().copied().filter(|arg| !matches!(*arg, "--verbose" | "--json")).collect();
        let text = scratch.stdout(&text_args);
        for (kind, written, at, _) in rows_expected {
            let listed = format!("{kind} {written} {at}");
            assert!(
                lists_row(&text, &listed),
                "{name} {direction}: `{listed}` in {text}"
            );
        }
    }
}

/// A parameter's default value and type are references, never parameters:
/// selecting the real `external` or `W` is unambiguous, their reads are
/// listed against them alone (resolved rows, proven by the package
/// resolver), the parameter lists name only the real parameters, and two
/// real declarations are still ambiguous.
#[test]
fn parameter_defaults_and_types_are_references_not_declarations() {
    let scratch = Scratch::new(&[
        ("defaults.py", "def external(): pass\ndef g(x=external, y=external()): pass\n"),
        ("types.cs", "class W {}\nclass G { void g(W obj) {} }\n"),
    ]);
    let external = refs_json(&scratch, &["external", "--no-cache"]);
    assert_eq!(external["declaration"]["kind"], "Function", "{external}");
    // File-local lookup leaves the defaults name-only; the Python resolver
    // proves the module's function.
    assert_eq!(
        suggested_or_resolved(&external),
        vec![row("Usage", "external", "2:9", "Resolved"), row("Call", "external", "2:21", "Resolved")],
        "{external}"
    );

    let w = refs_json(&scratch, &["W", "--no-cache"]);
    assert_eq!(w["declaration"]["kind"], "Class", "{w}");
    assert_eq!(suggested_or_resolved(&w), vec![row("Usage", "W", "2:18", "Resolved")], "{w}");

    let json = json_of(&scratch.stdout(&["--json", "symbols", "--all-scopes", "--no-cache"]));
    let mut parameters: Vec<(String, String)> = json["files"]
        .as_array()
        .expect("files")
        .iter()
        .flat_map(|file| file["symbols"].as_array().expect("symbols").clone())
        .filter(|record| record["kind"] == "Parameter")
        .map(|record| {
            let file = record["source"]["file_path"].as_str().expect("file").to_string();
            (file, record["identity"]["name"].as_str().expect("name").to_string())
        })
        .collect();
    parameters.sort();
    let expected: Vec<(String, String)> = [("defaults.py", "x"), ("defaults.py", "y"), ("types.cs", "obj")]
        .into_iter()
        .map(|(file, name)| (file.to_string(), name.to_string()))
        .collect();
    assert_eq!(parameters, expected, "{json}");

    let listing = scratch.stdout(&["--plain", "functions", "types.cs", "--no-cache"]);
    assert!(listing.contains("g(obj: W)"), "{listing}");
    assert!(!listing.contains("W: W"), "{listing}");

    let scratch = Scratch::new(&[
        ("defaults.py", "def external(): pass\ndef g(x=external): pass\n"),
        ("other.py", "def external(): pass\n"),
    ]);
    let output = scratch.hug(&["--json", "refs", "external", "--no-cache"]);
    assert_eq!(output.status.code(), Some(1), "two real declarations stay ambiguous");
    assert!(stderr_of(&output).contains("`external` names 2 declarations"), "{}", stderr_of(&output));
    let narrowed = refs_json(&scratch, &["external", "defaults.py", "--no-cache"]);
    assert_eq!(suggested_or_resolved(&narrowed), vec![row("Usage", "external", "2:9", "Resolved")], "{narrowed}");
}

/// A generic parameter's declaration token is no reference to a same-named
/// class: the default report for `T` lists only the two type reads (bytes
/// 24 and 28) as suggestions, never the declaration `<T>` (byte 19), and the
/// call-only direction lists nothing.
#[test]
fn unreported_declaration_tokens_are_never_suggestions() {
    let source = "class T {} class G<T> { T f(T x){ return x; } }\n";
    let scratch = Scratch::new(&[("Generic.java", source)]);

    let json = refs_json(&scratch, &["T", "--no-cache"]);
    assert_eq!(json["declaration"]["kind"], "Class", "{json}");
    assert_eq!(
        rows(&json, "name_only_suggestions"),
        vec![row("Usage", "T", "1:25", "NameOnly"), row("Usage", "T", "1:29", "NameOnly")]
    );
    let bytes: Vec<u64> = json["files"][0]["name_only_suggestions"]
        .as_array()
        .expect("suggestions")
        .iter()
        .map(|row| row["span"]["start_byte"].as_u64().expect("start byte"))
        .collect();
    assert_eq!(bytes, vec![24, 28], "{json}");
    assert_eq!(&source[19..20], "T", "byte 19 is the declaration token");
    assert_eq!(rows(&json, "occurrences"), Vec::new(), "{json}");

    let callers = refs_json(&scratch, &["T", "--callers", "--no-cache"]);
    assert_eq!(rows(&callers, "name_only_suggestions"), Vec::new(), "{callers}");
}

/// A declaration token no record reports, or one component of a declared
/// path, is no reference (`R7-F2.C5`): the ID-selected default report for
/// the outer Java class `A` lists only the annotation read `@A` (2:59) as a
/// suggestion, never the nested annotation type's own name (2:22), and the
/// one for the TypeScript class `A` lists only the type read (1:58) as a
/// `Scoped` reference, never the namespace prefix `A.B` (1:22); cold and on
/// a verified warm hit, in JSON and text.
#[test]
fn unreported_and_compound_declaration_names_are_never_references() {
    let scratch = Scratch::new(&[
        ("Annotation.java", "class A {}\nclass G { @interface A { int value() default external; } @A void g() {} }\n"),
        ("namespace.ts", "class A {} namespace A.B { export function f(){} } let x:A;\n"),
    ]);
    // `(file, the incoming rows, the suggestions, the declaration positions never listed)`.
    let expected = [
        ("Annotation.java", Vec::new(), vec![row("Usage", "A", "2:59", "NameOnly")], "2:22"),
        ("namespace.ts", vec![row("Usage", "A", "1:58", "Scoped")], Vec::new(), "1:22"),
    ];
    for (file, incoming, suggestions, declared) in &expected {
        let id = declaration_id(&refs_json(&scratch, &["A", file, "--no-cache"]));
        let args = ["--verbose", "--json", "refs", "--id", id.as_str(), file];
        crate::clear_cache(&scratch);
        let cold = scratch.hug(&args);
        assert!(stderr_of(&cold).contains("0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{file}: {}", stderr_of(&cold));
        let cold = json_of(&stdout_of(cold, &args));
        assert_eq!(&rows(&cold, "occurrences"), incoming, "{file} cold: {cold}");
        assert_eq!(&rows(&cold, "name_only_suggestions"), suggestions, "{file} cold: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(warm, cold, "{file} warm");

        let text = scratch.stdout(&["--plain", "refs", "--id", id.as_str(), file]);
        for (kind, written, at, _) in incoming {
            let listed = format!("- {kind} {written} {at}\n");
            assert!(text.contains(&listed), "{file}: `{listed}` in {text}");
        }
        for (kind, written, at, _) in suggestions {
            let listed = format!("{kind} {written} {at} —");
            assert!(text.contains(&listed), "{file}: `{listed}` in {text}");
        }
        assert!(!text.contains(&format!(" {declared}")), "{file}: declaration {declared} listed in {text}");
    }
}

/// A Swift selective import is listed by the name it binds with its path
/// as the source (`R7-F3.S7`); a whole-module import keeps its path.
#[test]
fn swift_selective_imports_are_listed_by_their_bound_name() {
    let scratch = Scratch::new(&[("I.swift", "import Foo.Sub\nimport struct Foo.Bar\nimport func Foo.baz\n")]);
    let json = json_of(&scratch.stdout(&["--json", "imports", "I.swift"]));
    let listed: Vec<(String, Option<String>)> = json["files"][0]["imports"]
        .as_array()
        .expect("imports")
        .iter()
        .map(|import| (import["name"].as_str().expect("name").to_string(), import["source"].as_str().map(str::to_string)))
        .collect();
    let entry = |name: &str, source: &str| (name.to_string(), Some(source.to_string()));
    assert_eq!(listed, [entry("Foo.Sub", "Foo.Sub"), entry("Bar", "Foo.Bar"), entry("baz", "Foo.baz")], "{json}");
    let plain = scratch.stdout(&["--plain", "imports", "I.swift"]);
    for line in ["import Foo.Sub [1:8]", "import Foo.Bar [2:19]", "import Foo.baz [3:17]"] {
        assert!(plain.contains(line), "`{line}` in {plain}");
    }
}

/// A contextual syntax marker is no reference to a same-named declaration
/// (`R6-F3.C4`, `R7-F1.C5`): the ID-selected default report lists only the
/// real reads as suggestions, never the Lua attribute, Java's inferred-type
/// `var` (also beside a static import of a member named `var`, which is no
/// legacy type), PHP's class-relative `static`, a Swift precedence
/// group's directive and associativity value (all seven spellings), a named-argument label (`R7-F1.S5`) or a
/// built-in Swift attribute name (`R7-F1.S6`), cold and on a verified warm
/// hit, in JSON and text. Caller filters preserve the real static-method
/// `var()` Call and reject every marker Usage.
fn check_contextual_syntax_marker(key: &str) {
    let scratch = Scratch::new(&[
        ("attributes.lua", "local const=1; local close=2\nlocal x <const> = const\nlocal y <close> = close\n"),
        ("Inferred.java", "record R() {\n    void g() { var x=factory(); int var=1; use(var); }\n}\n"),
        (
            "relative.php",
            "<?php\nclass C {\n    function static() {}\n    function f(): static { return new static(); }\n    function g() { return $this->static(); }\n}\n",
        ),
        ("StaticImport.java", "import static p.Tools.var;\nrecord G() {\n    void g() { var x = 1; int var = 2; use(var); }\n}\n"),
        ("precedence.swift", "precedencegroup A {\n    associativity: left\n}\nfunc g() {\n    let left = 1\n    use(left)\n}\n"),
        ("StaticMethod.java", "import static p.Methods.var;\nclass G {\n    void var() {}\n    void g() { var x = var(); }\n}\n"),
        ("EveryPrecedence.swift", "precedencegroup A {\n    associativity: left\n    assignment: true\n    higherThan: AdditionPrecedence\n    lowerThan: MultiplicationPrecedence\n}\nprecedencegroup B {\n    associativity: right\n}\nprecedencegroup C {\n    associativity: none\n}\ninfix operator +++ : TernaryPrecedence\nfunc g() {\n    let left = 1, right = 2, none = 3\n    let associativity = 4, assignment = 5, higherThan = 6, lowerThan = 7\n    use(left, right, none, associativity, assignment, higherThan, lowerThan)\n}\n"),
        ("keywords.py", "x = 1\nf(x=x)\n"),
        ("labels.swift", "func g() {\n    let x = 1\n    _ = f(x: x)\n}\n"),
        ("attributes.swift", "@objc func h() {}\nfunc g() {\n    let objc = 1\n    use(objc)\n}\n"),
    ]);
    // `(file, name, the suggestions and resolved rows, the marker positions
    // never listed)`.
    let expected = [
        ("attributes.lua", "const", vec![row("Usage", "const", "2:19", "NameOnly")], vec!["2:10"]),
        ("attributes.lua", "close", vec![row("Usage", "close", "3:19", "NameOnly")], vec!["3:10"]),
        ("Inferred.java", "var", vec![row("Usage", "var", "2:48", "NameOnly")], vec!["2:16"]),
        ("relative.php", "static", vec![row("Call", "$this->static", "5:34", "NameOnly")], vec!["4:19", "4:39"]),
        ("StaticImport.java", "var", vec![row("Usage", "var", "3:44", "NameOnly")], vec!["3:16"]),
        ("precedence.swift", "left", vec![row("Usage", "left", "6:9", "NameOnly")], vec!["2:20"]),
        ("StaticMethod.java", "var", vec![row("Call", "var", "4:24", "NameOnly")], vec!["4:16"]),
        ("EveryPrecedence.swift", "left", vec![row("Usage", "left", "17:9", "NameOnly")], vec!["2:20"]),
        ("EveryPrecedence.swift", "right", vec![row("Usage", "right", "17:15", "NameOnly")], vec!["8:20"]),
        ("EveryPrecedence.swift", "none", vec![row("Usage", "none", "17:22", "NameOnly")], vec!["11:20"]),
        ("EveryPrecedence.swift", "associativity", vec![row("Usage", "associativity", "17:28", "NameOnly")], vec!["2:5", "8:5", "11:5"]),
        ("EveryPrecedence.swift", "assignment", vec![row("Usage", "assignment", "17:43", "NameOnly")], vec!["3:5"]),
        ("EveryPrecedence.swift", "higherThan", vec![row("Usage", "higherThan", "17:55", "NameOnly")], vec!["4:5"]),
        ("EveryPrecedence.swift", "lowerThan", vec![row("Usage", "lowerThan", "17:67", "NameOnly")], vec!["5:5"]),
        ("keywords.py", "x", vec![row("Usage", "x", "2:5", "Resolved")], vec!["2:3"]),
        ("labels.swift", "x", vec![row("Usage", "x", "3:14", "NameOnly")], vec!["3:11"]),
        ("attributes.swift", "objc", vec![row("Usage", "objc", "4:9", "NameOnly")], vec!["1:2"]),
    ];
    assert_eq!(expected.iter().map(|(file, name, _, _)| format!("{file}:{name}")).collect::<Vec<_>>(), contextual_syntax_markers_are_never_suggestions::LISTED);
    for (file, name, suggestions, markers) in expected.iter().filter(|(file, name, _, _)| format!("{file}:{name}") == key) {
        let id = declaration_id(&refs_json(&scratch, &[name, file, "--no-cache"]));
        let args = ["--verbose", "--json", "refs", "--id", id.as_str(), file];
        crate::clear_cache(&scratch);
        let cold = scratch.hug(&args);
        assert!(stderr_of(&cold).contains("0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{file}: {}", stderr_of(&cold));
        let cold = json_of(&stdout_of(cold, &args));
        assert_eq!(&suggested_or_resolved(&cold), suggestions, "{file} `{name}` cold: {cold}");
        assert_eq!(rows(&cold, "occurrences"), Vec::new(), "{file} `{name}`: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(warm, cold, "{file} `{name}` warm");

        let text_args = ["--plain", "refs", "--id", id.as_str(), file];
        let text = scratch.stdout(&text_args);
        for (kind, written, at, confidence) in suggestions {
            let listed = format!("{kind} {written} {at}");
            let shown = if confidence == "Resolved" { lists_row(&text, &listed) } else { text.contains(&format!("{listed} —")) };
            assert!(shown, "{file} `{name}`: `{listed}` in {text}");
        }
        for marker in markers {
            assert!(!text.contains(&format!(" {marker} ")), "{file} `{name}`: marker {marker} listed in {text}");
        }
        let callers = refs_json(&scratch, &["--id", id.as_str(), "--callers", file]);
        let expected_calls: Vec<_> = suggestions.iter().filter(|(kind, _, _, _)| *kind == "Call").cloned().collect();
        assert_eq!(suggested_or_resolved(&callers), expected_calls, "{file} `{name}` callers: {callers}");
        assert_eq!(rows(&callers, "occurrences"), Vec::new(), "{file} `{name}` callers: {callers}");
    }
}

/// A qualified Java annotation or module service is a read, never an
/// import (`R7-F3.C6`): the ID-selected default report for the class lists
/// it as a suggestion with its written path beside the unqualified control
/// (a resolved row: the Java resolver proves the file's own `A`),
/// cold and on a verified warm hit, in JSON and text; it is no callee or
/// caller; and `hug imports` lists only the genuine import's final segment.
#[test]
fn qualified_java_annotations_and_services_are_suggestions_not_imports() {
    let scratch = Scratch::new(&[
        ("G.java", "class A {}\n@p.q.A class G {}\n@A class H {}\n@p.q.r.A(value=external) class I {}\n"),
        ("module-info.java", "module m {\n    uses a.b.C;\n    provides a.b.C with d.e.D;\n}\nclass C {}\n"),
        ("operands.java", "module m {\n    requires a.b.C;\n    exports p.q.C to x.y.C, z.w.C;\n    opens r.s.C to t.u.C;\n    uses a.b.c.C;\n    provides a.b.c.C with d.e.f.C, g.h.i.C;\n}\nclass C {}\n"),
        ("K.java", "import a.b.Z;\n@p.q.A class K {}\n"),
    ]);
    // `(file, name, the suggestions and resolved rows)`.
    let expected = [
        (
            "G.java",
            "A",
            vec![row("Usage", "p.q.A", "2:6", "NameOnly"), row("Usage", "A", "3:2", "Resolved"), row("Usage", "p.q.r.A", "4:8", "NameOnly")],
        ),
        (
            "module-info.java",
            "C",
            vec![row("Usage", "a.b.C", "2:14", "NameOnly"), row("Usage", "a.b.C", "3:18", "NameOnly")],
        ),
        (
            "operands.java",
            "C",
            vec![
                row("Usage", "a.b.C", "2:18", "NameOnly"),
                row("Usage", "p.q.C", "3:17", "NameOnly"),
                row("Usage", "x.y.C", "3:26", "NameOnly"),
                row("Usage", "z.w.C", "3:33", "NameOnly"),
                row("Usage", "r.s.C", "4:15", "NameOnly"),
                row("Usage", "t.u.C", "4:24", "NameOnly"),
                row("Usage", "a.b.c.C", "5:16", "NameOnly"),
                row("Usage", "a.b.c.C", "6:20", "NameOnly"),
                row("Usage", "d.e.f.C", "6:33", "NameOnly"),
                row("Usage", "g.h.i.C", "6:42", "NameOnly"),
            ],
        ),
    ];
    for (file, name, suggestions) in &expected {
        let id = declaration_id(&refs_json(&scratch, &[name, file, "--no-cache"]));
        let args = ["--verbose", "--json", "refs", "--id", id.as_str(), file];
        crate::clear_cache(&scratch);
        let cold = scratch.hug(&args);
        assert!(stderr_of(&cold).contains("0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{file}: {}", stderr_of(&cold));
        let cold = json_of(&stdout_of(cold, &args));
        assert_eq!(&suggested_or_resolved(&cold), suggestions, "{file} `{name}` cold: {cold}");
        assert_eq!(rows(&cold, "occurrences"), Vec::new(), "{file} `{name}`: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(warm, cold, "{file} `{name}` warm");

        let text = scratch.stdout(&["--plain", "refs", "--id", id.as_str(), file]);
        for (kind, written, at, confidence) in suggestions {
            let listed = format!("{kind} {written} {at}");
            let shown = if confidence == "Resolved" { lists_row(&text, &listed) } else { text.contains(&format!("{listed} —")) };
            assert!(shown, "{file} `{name}`: `{listed}` in {text}");
        }
        for direction in ["--callers", "--callees"] {
            let calls = refs_json(&scratch, &["--id", id.as_str(), direction, file]);
            assert_eq!(suggested_or_resolved(&calls), Vec::new(), "{file} {direction}: {calls}");
            assert_eq!(rows(&calls, "occurrences"), Vec::new(), "{file} {direction}: {calls}");
        }
    }

    let imports = json_of(&scratch.stdout(&["--json", "imports", "G.java", "module-info.java", "operands.java", "K.java"]));
    let listed: Vec<(String, String)> = imports["files"]
        .as_array()
        .expect("files")
        .iter()
        .flat_map(|file| {
            let path = std::path::Path::new(file["file"].as_str().expect("file"))
                .file_name()
                .expect("file name")
                .to_string_lossy()
                .into_owned();
            file["imports"]
                .as_array()
                .expect("imports")
                .iter()
                .map(move |import| (path.clone(), import["name"].as_str().expect("name").to_string()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(listed, [("K.java".to_string(), "Z".to_string())], "{imports}");
    let plain = scratch.stdout(&["--plain", "imports", "G.java", "module-info.java", "operands.java", "K.java"]);
    assert_eq!(plain.matches("import ").count(), 1, "{plain}");
}

/// Every C# `using` directive is an import (`R7-F3.S1`): `hug imports`
/// lists the namespace, `static` and alias directives, with the alias and
/// its target, and nothing else.
#[test]
fn csharp_using_directives_are_listed_by_imports() {
    let scratch = Scratch::new(&[(
        "U.cs",
        "using System;\nusing A.B;\nusing static C.D;\nusing E = F.G;\nclass Z { E e; }\n",
    )]);
    let json = json_of(&scratch.stdout(&["--json", "imports", "U.cs"]));
    let files = json["files"].as_array().expect("files");
    assert_eq!(files.len(), 1, "{json}");
    let listed: Vec<(String, Option<String>, Option<String>)> = files[0]["imports"]
        .as_array()
        .expect("imports")
        .iter()
        .map(|import| {
            (
                import["name"].as_str().expect("name").to_string(),
                import["alias"].as_str().map(str::to_string),
                import["source"].as_str().map(str::to_string),
            )
        })
        .collect();
    let entry = |name: &str, alias: Option<&str>, source: &str| (name.to_string(), alias.map(str::to_string), Some(source.to_string()));
    assert_eq!(
        listed,
        [entry("System", None, "System"), entry("B", None, "A.B"), entry("D", None, "C.D"), entry("E", Some("E"), "F.G")],
        "{json}"
    );
    let plain = scratch.stdout(&["--plain", "imports", "U.cs"]);
    for line in ["using System [1:7]", "using A.B [2:9]", "using C.D [3:16]", "using E = F.G [4:7]"] {
        assert!(plain.contains(line), "`{line}` in {plain}");
    }
    assert_eq!(plain.matches("using ").count(), 4, "{plain}");
}

/// A bare-identifier initializer is a read (`R6-F3.X1`) and a zsh
/// declaration-builtin operand is a declaration token (`R6-F3.X2`): the
/// ID-selected report for the Java field `xs` lists its field, local and
/// inferred-local initializer reads (left name-only by file-local lookup,
/// so resolved rows once the Java resolver proves the field), and the one
/// for the zsh function `x` lists only the expansion (a suggestion) and the
/// call (resolved by the shell resolver), never `local x`/`export x`, cold
/// and on a verified warm hit, in JSON and text.
#[test]
fn bare_initializers_are_reads_and_shell_declaration_operands_are_not() {
    let scratch = Scratch::new(&[
        ("Initializer.java", "class A {\n    int xs = 1; int ys = xs;\n    void g() { int k = xs; var v = xs; }\n}\n"),
        ("declare.zsh", "x() { :; }\nf() { local x; export x; echo $x; x; }\n"),
    ]);
    // `(file, name, the suggestions, the resolved rows, the positions never
    // listed)`.
    let expected = [
        ("Initializer.java", "xs", vec![], vec!["Usage xs 2:26", "Usage xs 3:24", "Usage xs 3:36"], vec!["2:9"]),
        (
            "declare.zsh",
            "x",
            vec![row("Usage", "x", "2:32", "NameOnly")],
            vec!["Call x 2:35"],
            vec!["2:13", "2:23"],
        ),
    ];
    for (file, name, suggestions, proven, absent) in &expected {
        let id = declaration_id(&refs_json(&scratch, &[name, file, "--no-cache"]));
        let args = ["--verbose", "--json", "refs", "--id", id.as_str(), file];
        crate::clear_cache(&scratch);
        let cold = scratch.hug(&args);
        assert!(stderr_of(&cold).contains("0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{file}: {}", stderr_of(&cold));
        let cold = json_of(&stdout_of(cold, &args));
        assert_eq!(&rows(&cold, "name_only_suggestions"), suggestions, "{file} `{name}` cold: {cold}");
        assert_eq!(rows(&cold, "occurrences"), Vec::new(), "{file} `{name}`: {cold}");
        let resolved: Vec<String> = cold["files"][0]["resolved"]
            .as_array()
            .expect("resolved")
            .iter()
            .map(|row| {
                let at = &row["span"]["start"];
                format!("{} {} {}:{}", row["kind"].as_str().expect("kind"), row["written"].as_str().expect("written"), at["line"], at["column"])
            })
            .collect();
        assert_eq!(&resolved, proven, "{file} `{name}` cold: {cold}");
        let warm = scratch.hug(&args);
        let stderr = stderr_of(&warm);
        assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
        let warm = json_of(&stdout_of(warm, &args));
        assert_eq!(warm, cold, "{file} `{name}` warm");

        let text_args = ["--plain", "refs", "--id", id.as_str(), file];
        let text = scratch.stdout(&text_args);
        for (kind, written, at, _) in suggestions {
            let listed = format!("{kind} {written} {at} —");
            assert!(text.contains(&listed), "{file} `{name}`: `{listed}` in {text}");
        }
        for listed in proven {
            assert!(lists_row(&text, listed), "{file} `{name}`: `{listed}` in {text}");
        }
        for position in absent {
            assert!(!text.contains(&format!(" {position} ")), "{file} `{name}`: {position} listed in {text}");
        }
    }
}

/// A comment before, after or on both sides of a default's `=` neither
/// erases the default nor becomes it (`R6-F2`): the ID-selected text report
/// heads every C#, PHP and Scala callable form with its real defaults,
/// cold and warm.
#[test]
fn commented_defaults_show_their_real_values_in_the_reference_header() {
    let scratch = Scratch::new(&[
        (
            "defaults.cs",
            "class K {\n    void g(int x /* b */ = 1, int y = /* a */ 2, int z /* b */ = /* a */ 3) {}\n    \
             K(int x /* b */ = 1, int y = /* a */ 2) {}\n    \
             void Outer() { void Local(int x /* b */ = 1, int y = /* a */ 2) {} }\n}\n",
        ),
        (
            "defaults.php",
            "<?php\nfunction g($x /* b */ = 1, $y = /* a */ 2, $z /* b */ = /* a */ 3) {}\nclass K {\n    \
             function __construct($x /* b */ = 1, $y = /* a */ 2) {}\n    \
             function method(int $x /* b */ = 1, int $y = /* a */ 2) {}\n}\n",
        ),
        (
            "defaults.scala",
            "object O {\n  def g(x: Int /* b */ = 1, y: Int = /* a */ 2, z: Int /* b */ = /* a */ 3): Int = x\n}\n\
             class K {\n  def method(x: Int /* b */ = 1, y: Int = /* a */ 2): Int = x\n}\n",
        ),
    ]);
    let listing = json_of(&scratch.stdout(&["--json", "functions", "--no-cache"]));
    let id_of = |file: &str, name: &str| -> String {
        let ids: Vec<&str> = listing["files"]
            .as_array()
            .expect("files")
            .iter()
            .flat_map(|entry| entry["symbols"].as_array().expect("symbols"))
            .filter(|record| record["source"]["file_path"] == file && record["identity"]["name"] == name)
            .map(|record| record["id"].as_str().expect("id"))
            .collect();
        let [id] = ids.as_slice() else { panic!("{file} `{name}`: {ids:?} in {listing}") };
        id.to_string()
    };
    // `(file, callable, the header's signature)`.
    let expected = [
        ("defaults.cs", "g", "g(x: int = 1, y: int = 2, z: int = 3)"),
        ("defaults.cs", "K", "K(x: int = 1, y: int = 2)"),
        ("defaults.cs", "Local", "Local(x: int = 1, y: int = 2)"),
        ("defaults.php", "g", "g(x = 1, y = 2, z = 3)"),
        ("defaults.php", "__construct", "__construct(x = 1, y = 2)"),
        ("defaults.php", "method", "method(x: int = 1, y: int = 2)"),
        ("defaults.scala", "g", "g(x: Int = 1, y: Int = 2, z: Int = 3)"),
        ("defaults.scala", "method", "method(x: Int = 1, y: Int = 2)"),
    ];
    for (file, name, signature) in expected {
        let id = id_of(file, name);
        let args = ["--verbose", "--plain", "refs", "--id", id.as_str(), file];
        // An earlier callable's run wrote this file's entry; remove it so
        // this run is cold.
        crate::clear_cache(&scratch);
        for (run, served) in [("cold", "0 hits, 0 partial hits, 1 misses"), ("warm", "1 hits, 0 partial hits, 0 misses")] {
            let output = scratch.hug(&args);
            assert!(stderr_of(&output).contains(served), "{file} `{name}` {run}: {}", stderr_of(&output));
            let text = stdout_of(output, &args);
            let header = text.lines().next().unwrap_or_default();
            assert!(header.starts_with("References to ") && header.contains(signature), "{file} `{name}` {run}: {text}");
            assert!(!header.contains("/*"), "{file} `{name}` {run}: no comment in {header}");
        }
    }
}

/// `(file, [(name, alias, source)], plain lines)`.
type ListedImports = (&'static str, Vec<(&'static str, Option<&'static str>, Option<&'static str>)>, Vec<&'static str>);

/// Scala, Python, Rust, PHP and TypeScript imports list only the names
/// they bind (`R7-F3.S3`-`.S6` and the TS/JS sweep): never a Scala or
/// Python qualifier or an aliased original, always a braced selector, a
/// one-segment or grouped PHP clause, a Rust `use a;`, glob or nested list
/// entry, and a default import, in JSON and plain text.
#[test]
fn imports_list_only_the_names_each_import_binds() {
    let scratch = Scratch::new(&[
        ("I.scala", "import a.b.C\nimport a.{D, E => F}\nimport c.d.*, e.given\nobject O\n"),
        ("i.py", "import a.b\nimport c.d as e, f\nfrom g.h import i as j, k\nfrom l import *\nfrom __future__ import annotations\n"),
        ("i.rs", "use a;\nuse b::*;\nuse c::{g::h, d, e as f};\nextern crate y as z;\nuse k::{self, l};\n"),
        ("i.php", "<?php\nuse A;\nuse B\\C as D;\nuse E\\{F, G as H};\nuse function I\\j;\n"),
        ("i.ts", "import d, { a as b } from \"m\";\nimport q = require(\"m\");\n"),
    ]);
    let expected: [ListedImports; 5] = [
        (
            "I.scala",
            vec![
                ("C", None, Some("a.b.C")),
                ("D", None, Some("a.D")),
                ("F", Some("F"), Some("a.E")),
                ("d", Some("d"), Some("c.d")),
                ("e", Some("e"), Some("e")),
            ],
            vec!["import a.b.C [1:12]", "import a.D, a.E as F [2:11, 19]", "import c.d.*, e.given [3:10, 15]"],
        ),
        (
            "i.py",
            vec![
                ("a", None, Some("a.b")),
                ("e", Some("e"), Some("c.d")),
                ("f", None, Some("f")),
                ("j", Some("j"), Some("g.h")),
                ("k", None, Some("g.h")),
                ("l", Some("l"), Some("l")),
                ("annotations", None, Some("__future__")),
            ],
            vec![
                "import a.b [1:8]",
                "import c.d as e, f [2:15, 18]",
                "from g.h import i as j, k [3:22, 25]",
                "from l import * [4:6]",
                "from __future__ import annotations [5:24]",
            ],
        ),
        (
            "i.rs",
            vec![
                ("a", None, None),
                ("b", Some("b"), Some("b")),
                ("h", None, Some("c::g")),
                ("d", None, Some("c")),
                ("f", Some("f"), Some("c")),
                ("z", Some("z"), None),
                ("k", None, None),
                ("l", None, Some("k")),
            ],
            vec!["use a [1:5]", "use b::* [2:5]", "use {c::g::h, c::d, c::e as f} [3:12, 15, 23]", "use y as z [4:19]", "use {k, k::l} [5:5, 15]"],
        ),
        (
            "i.php",
            vec![
                ("A", None, Some("A")),
                ("D", Some("D"), Some("B\\C")),
                ("F", None, Some("E\\F")),
                ("H", Some("H"), Some("E\\G")),
                ("j", None, Some("I\\j")),
            ],
            vec!["use A [2:5]", "use B\\C as D [3:12]", "use E\\F, E\\G as H [4:8, 16]", "use I\\j [5:16]"],
        ),
        (
            "i.ts",
            vec![("d", None, Some("m")), ("b", Some("b"), Some("m")), ("q", None, Some("m"))],
            vec!["import { d, a as b } from \"m\" [1:8, 18]", "import { q } from \"m\" [2:8]"],
        ),
    ];
    for (file, entries, lines) in &expected {
        let json = json_of(&scratch.stdout(&["--json", "imports", file]));
        let listed: Vec<(String, Option<String>, Option<String>)> = json["files"][0]["imports"]
            .as_array()
            .expect("imports")
            .iter()
            .map(|import| {
                (
                    import["name"].as_str().expect("name").to_string(),
                    import["alias"].as_str().map(str::to_string),
                    import["source"].as_str().map(str::to_string),
                )
            })
            .collect();
        let entries: Vec<(String, Option<String>, Option<String>)> = entries
            .iter()
            .map(|(name, alias, source)| (name.to_string(), alias.map(str::to_string), source.map(str::to_string)))
            .collect();
        assert_eq!(listed, entries, "{file}: {json}");
        let plain = scratch.stdout(&["--plain", "imports", file]);
        for line in lines {
            assert!(plain.contains(&format!("- {line}\n")), "`{line}` in {plain}");
        }
        assert_eq!(plain.matches("\n  - ").count(), lines.len(), "{file}: {plain}");
    }
}

/// TS/JS export clauses (`R7-F3.X2`): the ID-selected report for the
/// function `k` lists only its local export `export { k as g }` and the
/// call in `g`, never the names of a re-export from `"m"` or of
/// `export * as k`, and the one for `const j` lists nothing for the
/// exported alias `j`, cold and on a verified warm hit, in JSON and text.
#[test]
fn export_clause_names_are_never_references() {
    let source = "function k() {}\nconst j = 1;\nexport { k as j } from \"m\";\nexport { k as g };\nexport * as k from \"m\";\nfunction g() { k(); }\n";
    let scratch = Scratch::new(&[("exports.ts", source), ("exports.js", source)]);
    // `(name, the established rows, the positions never listed)`.
    let expected = [
        ("k", vec![row("Usage", "k", "4:10", "Scoped"), row("Call", "k", "6:16", "Scoped")], vec!["3:10", "5:13"]),
        ("j", vec![], vec!["3:15", "4:15"]),
    ];
    for file in ["exports.ts", "exports.js"] {
        for (name, established, absent) in &expected {
            let id = declaration_id(&refs_json(&scratch, &[name, file, "--no-cache"]));
            let args = ["--verbose", "--json", "refs", "--id", id.as_str(), file];
            crate::clear_cache(&scratch);
            let cold = scratch.hug(&args);
            assert!(stderr_of(&cold).contains("0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{file}: {}", stderr_of(&cold));
            let cold = json_of(&stdout_of(cold, &args));
            assert_eq!(&rows(&cold, "occurrences"), established, "{file} `{name}` cold: {cold}");
            assert_eq!(rows(&cold, "name_only_suggestions"), Vec::new(), "{file} `{name}`: {cold}");
            let warm = scratch.hug(&args);
            let stderr = stderr_of(&warm);
            assert!(stderr.contains("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"), "{file}: {stderr}");
            let warm = json_of(&stdout_of(warm, &args));
            assert_eq!(warm, cold, "{file} `{name}` warm");

            let text = scratch.stdout(&["--plain", "refs", "--id", id.as_str(), file]);
            for (kind, written, at, _) in established {
                let listed = format!("- {kind} {written} {at}\n");
                assert!(text.contains(&listed), "{file} `{name}`: `{listed}` in {text}");
            }
            for position in absent {
                assert!(!text.contains(&format!(" {position}\n")), "{file} `{name}`: {position} listed in {text}");
            }
        }
    }
}

/// A Go raw-string import path is listed by `hug imports` exactly like
/// an interpreted one (`R7-F3.X3`), its source without quotes.
#[test]
fn go_raw_string_imports_are_listed_by_imports() {
    let scratch = Scratch::new(&[("r.go", "package p\nimport `c/d`\nimport x `e/f`\nimport \"m/n\"\n")]);
    let json = json_of(&scratch.stdout(&["--json", "imports", "r.go"]));
    let listed: Vec<(String, Option<String>, Option<String>)> = json["files"][0]["imports"]
        .as_array()
        .expect("imports")
        .iter()
        .map(|import| {
            (
                import["name"].as_str().expect("name").to_string(),
                import["alias"].as_str().map(str::to_string),
                import["source"].as_str().map(str::to_string),
            )
        })
        .collect();
    let entry = |name: &str, alias: Option<&str>, source: &str| (name.to_string(), alias.map(str::to_string), Some(source.to_string()));
    assert_eq!(listed, [entry("d", None, "c/d"), entry("x", Some("x"), "e/f"), entry("n", None, "m/n")], "{json}");
    let plain = scratch.stdout(&["--plain", "imports", "r.go"]);
    for line in ["- import \"c/d\" [2:8]\n", "- import x \"e/f\" [3:8]\n", "- import \"m/n\" [4:8]\n"] {
        assert!(plain.contains(line), "`{line}` in {plain}");
    }
}

const SWIFT_IMPORT_SELECTORS: &[(&str, usize)] = &[
    ("typealias", 22), ("class", 18), ("enum", 17), ("protocol", 21),
    ("struct", 19), ("func", 17), ("var", 16), ("let", 16),
];

fn check_swift_import_selector(selected: &str) {
    for &(selector, column) in SWIFT_IMPORT_SELECTORS {
        if selector != selected { continue; }
        let source = format!("import {selector} Foo.Bar\nstruct Bar {{}}\nlet z = Bar\n");
        let scratch = Scratch::new(&[("selector.swift", &source)]);
        let id = declaration_id(&refs_json(&scratch, &["Bar", "selector.swift", "--no-cache"]));
        let args = ["--verbose", "--json", "refs", "--id", id.as_str(), "selector.swift"];
        for stats in ["0 hits, 0 partial hits, 1 misses; parsed 1 files", "1 hits, 0 partial hits, 0 misses; parsed 0 files"] {
            let output = scratch.hug(&args);
            assert!(stderr_of(&output).contains(stats), "{selector}: {}", stderr_of(&output));
            let json = json_of(&stdout_of(output, &args));
            assert_eq!(rows(&json, "occurrences"), Vec::new(), "{selector}: {json}");
            assert_eq!(rows(&json, "name_only_suggestions"), [row("Usage", "Bar", "3:9", "NameOnly")], "{selector}: {json}");
        }
        let text = scratch.stdout(&["--plain", "refs", "--id", id.as_str(), "selector.swift"]);
        assert!(text.contains("Usage Bar 3:9 —"), "{selector}: {text}");
        assert!(!text.contains(&format!(" 1:{column}")), "{selector}: {text}");
        let imports = json_of(&scratch.stdout(&["--json", "imports", "selector.swift"]));
        let listed = imports["files"][0]["imports"].as_array().expect("imports");
        assert_eq!(listed.len(), 1, "{selector}: {imports}");
        assert_eq!(listed[0]["name"], "Bar", "{selector}: {imports}");
        assert_eq!(listed[0]["source"], "Foo.Bar", "{selector}: {imports}");
        let callers = refs_json(&scratch, &["--id", id.as_str(), "selector.swift", "--callers"]);
        assert_eq!(rows(&callers, "name_only_suggestions"), Vec::new(), "{selector}: {callers}");
    }
}

/// `(name, alias, original, source, line:column)` of a listed import.
type CommentedImport<T> = (T, Option<T>, Option<T>, Option<T>, T);

/// Comments in import syntax (review rows `R8-F1.nn`) never change what an
/// import binds, cold and on a verified warm hit: `hug imports` keeps the
/// TS entity alias's original `N.S` and the Scala imports a comment sits
/// beside; `--json-full` keeps `S`'s dependency `N.S` and its `Unknown`
/// recursion; the ID-selected Scala reports list only the genuine body
/// call, resolved by the Scala resolver, never the imported token, in JSON
/// and text, and both call directions keep their calls.
#[test]
fn commented_imports_keep_their_bindings_in_every_report() {
    let files = [
        ("alias.ts", "import D /* note */ = N.S;\nfunction S() { D(); }\n"),
        ("wild.scala", "import a.b. /* note */ _\nobject U { def b() = 1; def f() = b() }\n"),
        ("comma.scala", "import C /* note */, d.E\nobject W { def C() = 1; def g() = C() }\n"),
    ];
    let scratch = Scratch::new(&files);
    let expected_imports: [(&str, Vec<CommentedImport<&str>>); 3] = [
        ("alias.ts", vec![("D", Some("D"), Some("N.S"), None, "1:8")]),
        ("wild.scala", vec![("b", Some("b"), Some("*"), Some("a.b"), "1:10")]),
        ("comma.scala", vec![("C", None, None, Some("C"), "1:8"), ("E", None, None, Some("d.E"), "1:24")]),
    ];
    for pass in ["cold", "warm"] {
        if pass == "cold" {
            crate::clear_cache(&scratch);
        }
        for (file, entries) in &expected_imports {
            let json = json_of(&scratch.stdout(&["--json", "imports", file]));
            let listed: Vec<CommentedImport<String>> = json["files"][0]["imports"]
                .as_array()
                .expect("imports")
                .iter()
                .map(|import| {
                    (
                        import["name"].as_str().expect("name").to_string(),
                        import["alias"].as_str().map(str::to_string),
                        import["original_name"].as_str().map(str::to_string),
                        import["source"].as_str().map(str::to_string),
                        format!("{}:{}", import["range"]["start_line"], import["range"]["start_column"]),
                    )
                })
                .collect();
            let entries: Vec<CommentedImport<String>> = entries
                .iter()
                .map(|&(name, alias, original, source, at)| {
                    (name.into(), alias.map(Into::into), original.map(Into::into), source.map(Into::into), at.into())
                })
                .collect();
            assert_eq!(listed, entries, "{pass} {file}: {json}");
        }

        let full = json_of(&scratch.stdout(&["--json-full", "symbols", "alias.ts"]));
        let s = full["indexes"][0]["symbols"]
            .as_array()
            .expect("symbols")
            .iter()
            .find(|record| record["identity"]["name"] == "S")
            .expect("S")
            .clone();
        assert_eq!(s["semantics"]["is_recursive"], "Unknown", "{pass}: never a false `No`");
        let dependency = serde_json::json!([{ "name": "D", "qualified_name": "N.S" }]);
        assert_eq!(s["relations"]["dependencies"], dependency, "{pass}");
        assert_eq!(s["relations"]["references"], dependency, "{pass}");

        let alias_id = declaration_id(&refs_json(&scratch, &["S", "alias.ts"]));
        let callees = refs_json(&scratch, &["--id", alias_id.as_str(), "--callees", "alias.ts"]);
        assert_eq!(rows(&callees, "occurrences"), [row("Call", "D", "2:16", "Scoped")], "{pass}: {callees}");
        assert_eq!(callees["files"][0]["occurrences"][0]["absent_id"], "import", "{pass}");
        assert_eq!(callees["declaration"]["relations"]["dependencies"], dependency, "{pass}");

        // `(file, method, its genuine body call)`. File-local lookup leaves
        // the call name-only beside the import; the Scala resolver proves it
        // calls the enclosing object's member, so it is a resolved row.
        for (file, method, call) in [("wild.scala", "b", "2:35"), ("comma.scala", "C", "2:35")] {
            let resolved = [format!("{method} {call}")];
            let resolved_of = |report: &Value| -> Vec<String> {
                report["files"][0]["resolved"]
                    .as_array()
                    .expect("resolved")
                    .iter()
                    .map(|row| format!("{} {}:{}", row["written"].as_str().expect("written"), row["span"]["start"]["line"], row["span"]["start"]["column"]))
                    .collect()
            };
            let id = declaration_id(&refs_json(&scratch, &[method, file]));
            let args = ["--verbose", "--json", "refs", "--id", id.as_str(), file];
            if pass == "cold" {
                crate::clear_cache(&scratch);
            }
            let output = scratch.hug(&args);
            let stderr = stderr_of(&output);
            let counts = if pass == "cold" { "0 hits, 0 partial hits, 1 misses; parsed 1 files" } else { "1 hits, 0 partial hits, 0 misses; parsed 0 files" };
            assert!(stderr.contains(counts), "{pass} {file}: {stderr}");
            let report = json_of(&stdout_of(output, &args));
            assert_eq!(rows(&report, "name_only_suggestions"), [], "{pass} {file}: {report}");
            assert_eq!(resolved_of(&report), resolved, "{pass} {file}: {report}");
            assert_eq!(rows(&report, "occurrences"), Vec::new(), "{pass} {file}: {report}");
            let callers = refs_json(&scratch, &["--id", id.as_str(), "--callers", file]);
            assert_eq!(rows(&callers, "name_only_suggestions"), [], "{pass} {file}: {callers}");
            assert_eq!(resolved_of(&callers), resolved, "{pass} {file}: {callers}");
            let callees = refs_json(&scratch, &["--id", id.as_str(), "--callees", file]);
            assert_eq!(rows(&callees, "occurrences"), Vec::new(), "{pass} {file}: {callees}");
            let text = scratch.stdout(&["--plain", "refs", "--id", id.as_str(), file]);
            let listed = format!("Call {method} {call}");
            assert!(lists_row(&text, &listed), "{pass} {file}: {text}");
            assert!(!text.contains("Name-only suggestions"), "{pass} {file}: {text}");
            assert!(!text.contains(" 1:"), "{pass} {file}: no row at the import: {text}");
        }
    }
}

/// Every parseable Scala import name alternative reaches both cold and warm
/// public reports; symbolic spellings remain import facts, not declarations.
#[test]
fn scala_import_name_alternatives_reach_json_and_text() {
    let source = "import a.b.C as D, x.y.E as F\nimport a.b.C as `D`\nimport a.b.++ as sum\nimport a.b.+, c.d.**\nimport a.{+, ** as mul}\nimport a.{C => ++}\nimport a.{C as D, ++ as sum, E as **}\nimport +.C\nimport a.+.C\nimport a.+.{C}\nimport a.+.*\nimport a.{C as _}\nimport this.C\nimport super.C\nimport _root_.a.C\nobject U { import a. /* n */ +. /* n */ C as /* n */ D; def f() = D() }\n";
    let expected = [
        ("D", Some("D"), Some("C"), "a.b.C"), ("F", Some("F"), Some("E"), "x.y.E"),
        ("`D`", Some("`D`"), Some("C"), "a.b.C"), ("sum", Some("sum"), Some("++"), "a.b.++"),
        ("+", None, None, "a.b.+"), ("**", None, None, "c.d.**"),
        ("+", None, None, "a.+"), ("mul", Some("mul"), Some("**"), "a.**"),
        ("++", Some("++"), Some("C"), "a.C"), ("D", Some("D"), Some("C"), "a.C"),
        ("sum", Some("sum"), Some("++"), "a.++"), ("**", Some("**"), Some("E"), "a.E"),
        ("C", None, None, "+.C"), ("C", None, None, "a.+.C"),
        ("C", None, None, "a.+.C"), ("+", Some("+"), Some("*"), "a.+"),
        ("C", None, None, "this.C"), ("C", None, None, "super.C"),
        ("C", None, None, "_root_.a.C"), ("D", Some("D"), Some("C"), "a. /* n */ +.C"),
    ];
    let scratch = Scratch::new(&[("alternatives.scala", source)]);
    for pass in ["cold", "warm"] {
        let args = ["--verbose", "--json", "imports", "alternatives.scala"];
        let output = scratch.hug(&args);
        let stderr = stderr_of(&output);
        let counts = if pass == "cold" { "0 hits, 0 partial hits, 1 misses; parsed 1 files" }
            else { "1 hits, 0 partial hits, 0 misses; parsed 0 files" };
        assert!(stderr.contains(counts), "{pass}: {stderr}");
        let json = json_of(&stdout_of(output, &args));
        let imports = json["files"][0]["imports"].as_array().expect("imports");
        let facts: Vec<_> = imports.iter().map(|import| (
            import["name"].as_str().expect("name"), import["alias"].as_str(),
            import["original_name"].as_str(), import["source"].as_str().expect("source"),
        )).collect();
        assert_eq!(facts, expected, "{pass}: {json}");
        let text = scratch.stdout(&["--plain", "imports", "alternatives.scala"]);
        for &(name, alias, original, path) in &expected {
            let clause = if original == Some("*") { format!("{path}.*") }
                else if alias.is_some() { format!("{path} as {name}") }
                else { path.to_string() };
            assert!(text.contains(&clause), "{pass}: missing {clause}: {text}");
        }
        let full = json_of(&scratch.stdout(&["--json-full", "symbols", "alternatives.scala"]));
        let index = &full["indexes"][0];
        let index_facts: Vec<_> = index["imports"].as_array().expect("index imports").iter().map(|import| (
            import["name"].as_str().expect("name"), import["alias"].as_str(),
            import["symbol"]["qualified_name"].as_str(), import["source"].as_str().expect("source"),
        )).collect();
        assert_eq!(index_facts, expected, "{pass}: full index import identities");
        for symbol in index["symbols"].as_array().expect("symbols") {
            assert!(symbol["relations"]["references"].is_null() || symbol["relations"]["references"] == serde_json::json!([]), "{pass}: no reference summaries");
            assert!(symbol["relations"]["dependencies"].is_null() || symbol["relations"]["dependencies"] == serde_json::json!([]), "{pass}: no dependency summaries");
            if symbol["semantics"]["is_recursive"].is_string() {
                assert_eq!(symbol["semantics"]["is_recursive"], "Unknown", "{pass}");
            }
        }
    }
}

#[test]
fn commented_swift_generic_calls_survive_id_selected_reports() {
    for direction in ["--all", "--callers", "--callees"] {
        for json in [true, false] {
            let scratch = Scratch::new(&[("generic.swift", "class C<T> {}\nfunc run() {\n _ = C /* n */ <Int>()\n _ = C/*n*/<Int>()\n}\n")]);
            let selected = if direction == "--callees" { "generic.swift#run" } else { "generic.swift#C" };
            let discovered = refs_json(&scratch, &[selected, "generic.swift"]);
            let id = declaration_id(&discovered);
            crate::clear_cache(&scratch);
            for warm in [false, true] {
                let mut args = vec!["--verbose"];
                if json { args.push("--json"); }
                args.extend(["refs", "--id", &id]);
                if direction != "--all" { args.push(direction); }
                args.push("generic.swift");
                let output = scratch.hug(&args);
                let stderr = stderr_of(&output);
                let cache_line = if warm { "cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files" } else { "cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                assert!(stderr.contains(cache_line), "{stderr}");
                let stdout = stdout_of(output, &args);
                if json {
                    let report = json_of(&stdout);
                    let key = if direction == "--callees" { "occurrences" } else { "name_only_suggestions" };
                    assert_eq!(rows(&report, key), vec![row("Call", "C", "3:6", "NameOnly"), row("Call", "C", "4:6", "NameOnly")], "{direction} warm={warm}");
                    if direction != "--callees" { assert!(rows(&report, "occurrences").is_empty()); }
                } else {
                    for at in ["3:6", "4:6"] { assert!(stdout.contains(&format!("Call C {at}")), "{stdout}"); }
                    assert!(!stdout.contains("Usage C"), "{stdout}");
                }
            }
        }
    }
}

const TYPE_ONLY_CLI_MATRIX: &[(&str, &str, &str, bool)] = &[
    ("R9-F2.01", "import type { F } from './types';", "F", false),
    ("R9-F2.02", "import type { F as Alias } from './types';", "Alias", false),
    ("R9-F2.03", "import type Def from './types';", "Def", false),
    ("R9-F2.04", "import { type F } from './types';", "F", false),
    ("R9-F2.05", "import { type F as Alias } from './types';", "Alias", false),
    ("R9-F2.06", "import { type F as Alias, G as g } from './types';", "Alias", true),
    ("R9-F2.07.statement", "import /* a */ type /* b */ { F /* c */ as /* d */ Alias } from './types';", "Alias", false),
    ("R9-F2.07.specifier", "import { /* a */ type /* b */ F /* c */ as /* d */ Alias } from './types';", "Alias", false),
    ("R9-F2.07.default", "import /* a */ type /* b */ Def from './types';", "Def", false),
    ("R9-F2.08", "import type { F } from './types';", "F", false),
];

fn check_type_only_import_reports(selected: &str) {
    for &(label, import, name, mixed) in TYPE_ONLY_CLI_MATRIX.iter().filter(|row| row.0 == selected) {
        let extra = if mixed { " g();" } else { "" };
        let source = format!("{import}\nfunction {name}(): void {{ {name}();{extra} }}\nlet value: {name};\ntype ValueType = typeof {name};\n");
        let scratch = Scratch::new(&[("imports.ts", &source)]);
        let discovered = refs_json(&scratch, &[name, "imports.ts"]);
        let id = declaration_id(&discovered);
        for direction in ["all", "--callers", "--callees"] {
            crate::clear_cache(&scratch);
            for warm in [false, true] {
                let mut args = vec!["--verbose", "--json", "refs", "--id", id.as_str()];
                if direction != "all" { args.push(direction); }
                args.push("imports.ts");
                let output = scratch.hug(&args);
                let stderr = stderr_of(&output);
                let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" }
                    else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                assert!(stderr.contains(counts), "{label} {direction} warm={warm}: {stderr}");
                let json = json_of(&stdout_of(output, &args));
                let occurrences = json["files"][0]["occurrences"].as_array().expect("rows");
                assert_eq!(occurrences.len(), if direction == "all" || (direction == "--callees" && mixed) { 2 } else { 1 }, "{label} {direction}: {json}");
                assert!(rows(&json, "name_only_suggestions").is_empty(), "{label}: no suggestions for proved calls");
                let call = occurrences.iter().find(|occ| occ["kind"] == "Call" && occ["target"]["name"] == name).expect("self-call");
                assert_eq!(call["confidence"], "Scoped");
                assert_eq!(call["target"]["id"], id);
                assert_eq!(call["owner"]["id"], id);
                if direction == "all" {
                    let usage = occurrences.iter().find(|occ| occ["kind"] == "Usage").expect("typeof read");
                    assert_eq!(usage["span"]["start"]["line"], 4);
                    assert_eq!(usage["target"]["id"], id);
                }
                let mut text_args = vec!["--plain", "refs", "--id", id.as_str()];
                if direction != "all" { text_args.push(direction); }
                text_args.push("imports.ts");
                let text = scratch.stdout(&text_args);
                assert!(text.contains(&format!("Call {name} 2:")), "{label}: {text}");
                assert!(text.contains(BOUNDARY), "{label}: {text}");
                assert!(!text.contains("name_only"), "{label}: {text}");
                assert!(!text.contains(&format!("Usage {name} 3:")), "{label}: type annotation does not target the function");
            }
        }
    }
}


fn check_type_only_import_callers_text(selected: &str) {
    for &(_, import, name, mixed) in TYPE_ONLY_CLI_MATRIX.iter().filter(|row| row.0 == selected) {
        let extra = if mixed { " g();" } else { "" };
        let source = format!("{import}\nfunction {name}(): void {{ {name}();{extra} }}\nlet value: {name};\n");
        let scratch = Scratch::new(&[("imports.ts", &source)]);
        let id = declaration_id(&refs_json(&scratch, &[name, "imports.ts"]));
        for direction in ["--callers", "--callees"] {
            crate::clear_cache(&scratch);
            for warm in [false, true] {
                let args = ["--verbose", "--plain", "refs", "--id", id.as_str(), direction, "imports.ts"];
                let output = scratch.hug(&args);
                let stderr = stderr_of(&output);
                let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" } else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                assert!(stderr.contains(counts), "{stderr}");
                let text = stdout_of(output, &args);
                assert!(text.contains(&format!("Call {name} 2:")), "{text}");
                assert!(text.contains(BOUNDARY), "{text}");
                assert!(!text.contains("name_only"), "{text}");
            }
        }
    }
}

const SEMANTIC_NAME_REPORT_ROWS: &[(&str, &str, &str, &str, bool)] = &[
    ("raw.rs", "r#f", "fn r#f(){f();}", "f", true),
    ("raw_call.rs", "f", "fn f(){r#f();}", "r#f", true),
    ("escaped.ts", r"\u0066", r"function \u0066(){f();}", "f", true),
    ("escaped_call.js", "f", r"function f(){\u0066();}", r"\u0066", true),
    ("shadow.rs", "f", "fn f(x:fn()){let r#f=x;f();}", "f", false),
    ("shadow.ts", "f", r"function f(x){let \u0066=x;f();}", "f", false),
];

fn check_semantic_name_reports(selected: &str) {
    for &(file, declaration, source, target, self_call) in SEMANTIC_NAME_REPORT_ROWS {
        if file != selected { continue; }
        let scratch = Scratch::new(&[(file, source)]);
        let listing = json_of(&scratch.stdout(&["--json-full", "symbols", file]));
        let id = listing["indexes"][0]["symbols"].as_array().expect("records").iter()
            .find(|symbol| symbol["identity"]["name"] == declaration && symbol["kind"] == "Function")
            .expect("declared function")["id"].as_str().expect("ID").to_string();
        for direction in ["all", "--callers", "--callees"] {
            crate::clear_cache(&scratch);
            for warm in [false, true] {
                let mut args = vec!["--verbose", "--json", "refs", "--id", id.as_str()];
                if direction != "all" { args.push(direction); }
                args.push(file);
                let output = scratch.hug(&args);
                let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" }
                    else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                assert!(stderr_of(&output).contains(counts), "{file} {direction} warm={warm}");
                let report = json_of(&stdout_of(output, &args));
                let occurrences = report["files"][0]["occurrences"].as_array().expect("occurrences");
                assert_eq!(occurrences.len(), usize::from(self_call || direction == "--callees"), "{file} {direction}: {report}");
                if let Some(call) = occurrences.first() {
                    assert_eq!(call["kind"], "Call");
                    assert_eq!(call["target"]["name"], target);
                    assert_eq!(call["confidence"], "Scoped");
                    assert_eq!(call["owner"]["id"], id);
                    if self_call { assert_eq!(call["target"]["id"], id); }
                    else { assert_ne!(call["target"]["id"], id); }
                }
                let mut text_args = vec!["--plain", "refs", "--id", id.as_str()];
                if direction != "all" { text_args.push(direction); }
                text_args.push(file);
                let text = scratch.stdout(&text_args);
                assert!(text.contains(BOUNDARY));
                if self_call || direction == "--callees" { assert!(text.contains(&format!("Call {target} ")), "{file}: {text}"); }
            }
        }
    }
}

/// Sources whose `run` calls an imported `D`, then a local binding `D` that
/// shadows it; one test each.
const IMPORT_AND_LOCAL_PROVENANCE_ROWS: &[(&str, &str)] = &[
    ("shadow.ts", "import { G as D } from './types';\nfunction run(xs: (() => void)[]) { D(); for (const D of xs) { D(); } }"),
    ("shadow.js", "import { G as D } from './types';\nfunction run(xs) { D(); for (const D of xs) { D(); } }"),
    ("shadow.rs", "use other::G as D;\nfn run(xs: Option<fn()>) { D(); match xs { Some(mut D) => D(), _ => () } }"),
];

macro_rules! import_and_local_provenance_tests {
    ($($name:ident => $file:literal),+ $(,)?) => {
        const IMPORT_AND_LOCAL_PROVENANCE_TESTS: &[&str] = &[$($file),+];
        $(#[test] fn $name() { check_import_and_local_provenance($file); })+
    };
}

import_and_local_provenance_tests! {
    outgoing_import_and_local_provenance_keeps_cold_warm_reports_distinct_ts => "shadow.ts",
    outgoing_import_and_local_provenance_keeps_cold_warm_reports_distinct_js => "shadow.js",
    outgoing_import_and_local_provenance_keeps_cold_warm_reports_distinct_rs => "shadow.rs",
}

#[test]
fn outgoing_import_and_local_provenance_tests_cover_every_row() {
    let rows: Vec<&str> = IMPORT_AND_LOCAL_PROVENANCE_ROWS.iter().map(|(file, _)| *file).collect();
    assert_eq!(IMPORT_AND_LOCAL_PROVENANCE_TESTS, rows);
}

fn check_import_and_local_provenance(selected: &str) {
    for &(file, source) in IMPORT_AND_LOCAL_PROVENANCE_ROWS {
        if file != selected { continue; }
        let scratch = Scratch::new(&[(file, source)]);
        let id = declaration_id(&refs_json(&scratch, &["run", file]));
        for direction in ["all", "--callers", "--callees"] {
            for json in [false, true] {
                crate::clear_cache(&scratch);
                for warm in [false, true] {
                    let mut args = vec!["--verbose", if json { "--json" } else { "--plain" }, "refs", "--id", id.as_str()];
                    if direction != "all" { args.push(direction); }
                    args.push(file);
                    let output = scratch.hug(&args);
                    let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" }
                        else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                    assert!(stderr_of(&output).contains(counts), "{file} {direction} warm={warm}");
                    let text = stdout_of(output, &args);
                    if json {
                        let report = json_of(&text);
                        let calls = report["files"][0]["occurrences"].as_array().expect("calls");
                        assert!(report["files"][0]["suggestions"].as_array().is_none_or(Vec::is_empty));
                        assert_eq!(calls.len(), if direction == "--callees" { 2 } else { 0 }, "{file}: {report}");
                        if direction == "--callees" {
                            assert_eq!(calls[0]["absent_id"], "import");
                            assert_eq!(calls[1]["absent_id"], "binding_without_record");
                            for call in calls {
                                assert_eq!(call["target"]["name"], "D");
                                assert!(call["target"]["id"].is_null());
                                assert_eq!(call["owner"]["id"], id);
                                assert_eq!(call["confidence"], "Scoped");
                                assert_eq!(call["kind"], "Call");
                            }
                            assert_ne!(calls[0]["span"], calls[1]["span"]);
                        }
                    } else {
                        assert!(text.contains(BOUNDARY));
                        if direction == "--callees" {
                            assert_eq!(text.matches("outside this file").count(), 1, "{file}: {text}");
                            assert!(text.contains("binding that is not a declaration record"), "{file}: {text}");
                            assert_eq!(text.matches("Call D ").count(), 2, "{file}: {text}");
                        } else { assert!(!text.contains("Call D "), "{file}: {text}"); }
                    }
                }
            }
        }
    }
}

fn check_corrupted_import_consumers(file: &str, source: &str) {
    let scratch = Scratch::new(&[(file, source)]);
    let full = json_of(&scratch.stdout(&["--json-full", "symbols", file]));
    let function = full["indexes"][0]["symbols"].as_array().expect("symbols").iter()
        .find(|symbol| symbol["identity"]["name"] == "f").expect("function");
    let id = function["id"].as_str().expect("ID");
    assert_eq!(function["semantics"]["is_recursive"], "Unknown");
    let entry = scratch.db();
    let written = tree_hugger::cache::testing::read_entry(&entry);
    for edit in ["deleted imports", "lost original", "changed module"] {
        let mut changed = written.clone();
        match edit {
            "deleted imports" => changed["imports"] = serde_json::json!([]),
            "lost original" => changed["imports"][0]["symbol"]["qualified_name"] = Value::Null,
            "changed module" => changed["imports"][0]["source"] = Value::String("corrupt-origin".into()),
            _ => unreachable!(),
        }
        for report in ["imports JSON", "imports text", "full index", "refs JSON", "refs text"] {
            tree_hugger::cache::testing::write_entry(&entry, &changed);
            let args = match report {
                "imports JSON" => vec!["--verbose", "--json", "imports", file],
                "imports text" => vec!["--verbose", "--plain", "imports", file],
                "full index" => vec!["--verbose", "--json-full", "symbols", file],
                "refs JSON" => vec!["--verbose", "--json", "refs", "--id", id, "--callees", file],
                "refs text" => vec!["--verbose", "--plain", "refs", "--id", id, "--callees", file],
                _ => unreachable!(),
            };
            let mut cold_text = None;
            for warm in [false, true] {
                let output = scratch.hug(&args);
                let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" }
                    else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                assert!(stderr_of(&output).contains(counts), "{file} {edit} {report}: {}", stderr_of(&output));
                let text = stdout_of(output, &args);
                assert!(!text.contains("corrupt-origin"), "{file} {edit} {report}: {text}");
                match report {
                    "imports JSON" | "full index" => {
                        let json = json_of(&text);
                        let index = if report == "full index" { &json["indexes"][0] } else { &json["files"][0] };
                        let imports = index["imports"].as_array().expect("imports");
                        assert_eq!(imports.len(), 1);
                        assert_eq!(imports[0]["name"], "D");
                        assert_eq!(imports[0]["alias"], "D");
                        assert_eq!(imports[0]["source"], if file.ends_with(".rs") { "a" } else { "m" });
                        if report == "full index" {
                            assert_eq!(imports[0]["symbol"]["qualified_name"], "f");
                            let function = index["symbols"].as_array().expect("symbols").iter()
                                .find(|symbol| symbol["id"] == id).expect("same function ID");
                            assert_eq!(function["semantics"]["is_recursive"], "Unknown");
                            let dependencies = function["relations"]["dependencies"].as_array().expect("dependencies");
                            assert_eq!(dependencies.len(), 1);
                            assert_eq!(dependencies[0]["name"], "D");
                            assert_eq!(dependencies[0]["qualified_name"], "f");
                        }
                    }
                    "refs JSON" => {
                        let json = json_of(&text);
                        let calls = json["files"][0]["occurrences"].as_array().expect("calls");
                        assert_eq!(calls.len(), 1);
                        assert_eq!(calls[0]["kind"], "Call");
                        assert_eq!(calls[0]["target"]["name"], "D");
                        assert!(calls[0]["target"]["id"].is_null());
                        assert_eq!(calls[0]["owner"]["id"], id);
                        assert_eq!(calls[0]["absent_id"], "import");
                    }
                    "refs text" => { assert!(text.contains("Call D ")); assert!(text.contains("outside this file")); }
                    "imports text" => { assert!(text.contains("D")); }
                    _ => unreachable!(),
                }
                if let Some(cold) = &cold_text { assert_eq!(&text, cold); }
                else { cold_text = Some(text); }
            }
        }
    }
}

#[test]
fn corrupted_import_consumers_rs() {
    check_corrupted_import_consumers("imports.rs", "use a::f as D; fn f(){D();}");
}

#[test]
fn corrupted_import_consumers_ts() {
    check_corrupted_import_consumers("imports.ts", "import { f as D } from 'm'; function f(){D();}");
}

#[test]
fn corrupted_import_consumers_js() {
    check_corrupted_import_consumers("imports.js", "import { f as D } from 'm'; function f(){D();}");
}

type InventoryCliCase = (&'static str, &'static str, &'static [&'static str], &'static [&'static str]);
const INVENTORY_CLI_CASES: &[InventoryCliCase] = &[
        ("group.ts", "import {f as D,g as E} from 'a'; function f(){D();E();}", &["D", "E"], &["a", "a"]),
        ("mixed.js", "import D,* as E from 'a'; function f(){D();}", &["D", "E"], &["a", "a"]),
        ("later.php", "<?php use A\\F as D,B\\G as E; function f(){}", &["D", "E"], &["A\\F", "B\\G"]),
        ("shallow.java", "import p.C; class W { void f(){} }", &["C"], &["p"]),
        ("static.java", "import static C.f; class W { void f(){} }", &["f"], &["C"]),
    ];

fn check_producer_import_inventory_consumers(case: InventoryCliCase, edit: &str) {
        let (file, source, names, modules) = case;
        let scratch = Scratch::new(&[(file, source)]);
        let full = json_of(&scratch.stdout(&["--json-full", "symbols", file]));
        let imports = full["indexes"][0]["imports"].as_array().expect("imports");
        assert_eq!(imports.iter().map(|i| i["name"].as_str().expect("name")).collect::<Vec<_>>(), names);
        assert_eq!(imports.iter().map(|i| i["source"].as_str().expect("module")).collect::<Vec<_>>(), modules);
        let id = full["indexes"][0]["symbols"].as_array().expect("symbols").iter()
            .find(|s| s["identity"]["name"] == "f").expect("function")["id"].as_str().expect("ID");
        let entry = scratch.db();
        let saved = tree_hugger::cache::testing::read_entry(&entry);
        let point = |byte: usize| { let before = &source[..byte]; serde_json::json!({"line":before.matches('\n').count()+1,"column":byte-before.rfind('\n').map_or(0, |at| at+1)+1}) };
            let mut changed = saved.clone();
            match edit {
                "member" => { changed["imports"].as_array_mut().expect("imports").pop(); }
                "source" => changed["imports"][names.len()-1]["source"] = Value::Null,
                "boundary" => { changed["imports"][0]["statement_span"]["end_byte"] = serde_json::json!(source.len()); changed["imports"][0]["statement_span"]["end"] = point(source.len()); }
                "role" => {
                    let start = source.rfind("f(").expect("function"); let span = serde_json::json!({"start_byte":start,"end_byte":start+1,"start":point(start),"end":point(start+1)});
                    changed["imports"].as_array_mut().expect("imports").push(serde_json::json!({"name":"f","alias":null,"source":null,"span":span,"statement_span":span,"symbol":{"name":"f","qualified_name":null,"id":null,"source_span":null},"reexported":false}));
                }
                _ => unreachable!(),
            }
            let mut reports = vec![vec!["--json", "imports", file], vec!["--plain", "imports", file], vec!["--json-full", "symbols", file]];
            for format in ["--json", "--plain"] {
                reports.push(vec![format, "refs", "--id", id, file]);
                reports.push(vec![format, "refs", "--id", id, "--callers", file]);
                reports.push(vec![format, "refs", "--id", id, "--callees", file]);
            }
            for report in reports {
                let mut uncached = report.clone(); uncached.insert(2, "--no-cache");
                let expected = scratch.stdout(&uncached);
                tree_hugger::cache::testing::write_entry(&entry, &changed);
                let mut args = vec!["--verbose"]; args.extend_from_slice(&report);
                for warm in [false, true] {
                    let output = scratch.hug(&args);
                    let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" }
                        else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
                    assert!(stderr_of(&output).contains(counts), "{file} {edit} {report:?}: {}", stderr_of(&output));
                    assert_eq!(stdout_of(output, &args), expected, "{file} {edit} {report:?}");
                }
            }
}

macro_rules! inventory_cli_tests {
    ($($name:ident => ($case:expr, $edit:literal)),+ $(,)?) => { $(
        #[test]
        fn $name() { check_producer_import_inventory_consumers(INVENTORY_CLI_CASES[$case], $edit); }
    )+ };
}
inventory_cli_tests! {
    producer_import_inventory_group_member => (0, "member"),
    producer_import_inventory_group_source => (0, "source"),
    producer_import_inventory_group_boundary => (0, "boundary"),
    producer_import_inventory_group_role => (0, "role"),
    producer_import_inventory_mixed_member => (1, "member"),
    producer_import_inventory_mixed_source => (1, "source"),
    producer_import_inventory_mixed_boundary => (1, "boundary"),
    producer_import_inventory_mixed_role => (1, "role"),
    producer_import_inventory_php_member => (2, "member"),
    producer_import_inventory_php_source => (2, "source"),
    producer_import_inventory_php_boundary => (2, "boundary"),
    producer_import_inventory_php_role => (2, "role"),
    producer_import_inventory_java_member => (3, "member"),
    producer_import_inventory_java_source => (3, "source"),
    producer_import_inventory_java_boundary => (3, "boundary"),
    producer_import_inventory_java_role => (3, "role"),
    producer_import_inventory_java_static_member => (4, "member"),
    producer_import_inventory_java_static_source => (4, "source"),
    producer_import_inventory_java_static_boundary => (4, "boundary"),
    producer_import_inventory_java_static_role => (4, "role"),
}

const JAVA_SINGLE_SEGMENT_IMPORTS: &[&str] = &[
    "import p.*;", "import static p.*;", "import p /*c*/ . /*d*/ *;", "import static p /*c*/ . /*d*/ *;",
];

fn check_java_single_segment_import(prefix: &str) {
    let source = format!("{prefix}\nclass p {{ void f() {{ p x; }} }}"); let scratch = Scratch::new(&[("single.java", &source)]);
    let discovery = refs_json(&scratch, &["p", "single.java", "--no-cache"]); let id = declaration_id(&discovery);
    for format in ["--json", "--plain"] {
        crate::clear_cache(&scratch);
        let args = ["--verbose", format, "imports", "single.java"];
        for warm in [false, true] {
            let output = scratch.hug(&args); let stderr = stderr_of(&output); let text = stdout_of(output, &args);
            let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" } else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
            assert!(stderr.contains(counts), "{stderr}");
            if format == "--json" { let json = json_of(&text); let imports = json["files"][0]["imports"].as_array().expect("imports"); assert_eq!(imports.len(), 1); assert_eq!(imports[0]["name"], "p"); assert_eq!(imports[0]["alias"], "p"); assert_eq!(imports[0]["source"], "p"); assert_eq!(imports[0]["original_name"], "*"); }
            else { assert!(text.contains("p")); }
        }
    }
    for direction in [None, Some("--callers"), Some("--callees")] {
        for format in ["--json", "--plain"] {
            crate::clear_cache(&scratch);
            let mut args = vec!["--verbose", format, "refs", "--id", id.as_str()]; if let Some(direction) = direction { args.push(direction); } args.push("single.java");
            for warm in [false, true] {
                let output = scratch.hug(&args); let stderr = stderr_of(&output); let text = stdout_of(output, &args);
                let counts = if warm { "1 hits, 0 partial hits, 0 misses; parsed 0 files" } else { "0 hits, 0 partial hits, 1 misses; parsed 1 files" };
            assert!(stderr.contains(counts), "{stderr}");
                if format == "--json" {
                    let json = json_of(&text); assert!(rows(&json, "occurrences").is_empty());
                    let body_column = "class p { void f() { ".len() + 1;
                    // The file's own class outranks the on-demand import, so
                    // the Java resolver proves the body use.
                    let expected = if direction.is_none() { vec![row("Usage", "p", &format!("2:{body_column}"), "Resolved")] } else { vec![] };
                    assert_eq!(suggested_or_resolved(&json), expected, "{prefix}: {json}");
                } else { assert!(!text.contains("1:"), "import token is not a suggestion: {text}"); }
            }
        }
    }
}

/// `refs` over several files reads every file's declarations but analyzes
/// occurrences in the declaring file from the same bytes, and in another
/// file only when the package search selects it as a candidate (`other.ts`
/// imports `parse`; `tools.rs` is another language): the report equals the
/// one-file scan's, cold and warm.
#[test]
fn a_multi_file_scan_analyzes_evidence_only_in_the_declaring_file() {
    let scratch = scratch();
    let single = scratch.hug(&["--json", "refs", "parse", "app.ts"]);
    let single = stdout_of(single, &[]);
    crate::clear_cache(&scratch);

    // The package search's line counts its own work: warm, only the
    // resolvers' per-run parse of the two TypeScript files remains.
    for (warm, counts, package) in [
        (false, "cache: 0 hits, 1 partial hits, 3 misses; parsed 4 files", "package search: 3 files searched; parsed 5 files"),
        (true, "cache: 4 hits, 0 partial hits, 0 misses; parsed 0 files", "package search: 3 files searched; parsed 2 files"),
    ] {
        let output = scratch.hug(&["--json", "--verbose", "refs", "parse"]);
        assert_eq!(output.status.code(), Some(0), "warm={warm}: {}", stderr_of(&output));
        assert!(stderr_of(&output).contains(counts), "warm={warm}: {}", stderr_of(&output));
        assert!(stderr_of(&output).contains(package), "warm={warm}: {}", stderr_of(&output));
        assert_eq!(stdout_of(output, &[]), single, "warm={warm}: the declaring file's report");
    }

    // The analyses are content-addressed, so each file's is found by dumping it.
    let mut evidence: Vec<(String, bool)> = ["app.ts", "other.ts", "tools.rs"]
        .into_iter()
        .map(|name| {
            let dump = json_of(&stdout_of(scratch.hug(&["cache", "dump", name]), &["cache", "dump", name]));
            let occurrences = dump["coverage"]["capabilities"]
                .as_array()
                .expect("capabilities")
                .contains(&Value::from("occurrences"));
            (name.to_string(), occurrences)
        })
        .collect();
    assert_eq!(crate::stored_analyses(scratch.temp.path()).len(), 3, "one analysis per file");
    evidence.sort();
    assert_eq!(
        evidence,
        [("app.ts".to_string(), true), ("other.ts".to_string(), true), ("tools.rs".to_string(), false)]
    );

    // Without the cache the declaring file is parsed once per phase.
    let output = scratch.hug(&["--json", "--verbose", "refs", "--no-cache", "parse"]);
    assert!(stderr_of(&output).contains("cache: disabled; parsed 4 files"), "{}", stderr_of(&output));
    assert_eq!(stdout_of(output, &[]), single);
}

/// No evidence phase runs when the selector is ambiguous or matches
/// nothing: the ambiguity error and the empty report are decided from the
/// declarations alone, before anything is written.
#[test]
fn ambiguous_and_missing_selectors_run_no_evidence_phase() {
    let scratch = Scratch::new(&[
        ("a.ts", "export function twin() {}\ntwin();\n"),
        ("b.ts", "export function twin() {}\n"),
        ("c.rs", "fn other() {}\n"),
    ]);
    let ambiguous = scratch.hug(&["--verbose", "refs", "--no-cache", "twin"]);
    assert_eq!(ambiguous.status.code(), Some(1));
    let stderr = stderr_of(&ambiguous);
    assert!(stderr.contains("cache: disabled; parsed 3 files"), "{stderr}");
    assert!(stderr.contains("`twin` names 2 declarations"), "{stderr}");
    assert!(ambiguous.stdout.is_empty(), "nothing is written for an ambiguous selector");

    let missing = scratch.hug(&["--json", "--verbose", "refs", "--no-cache", "absent"]);
    assert_eq!(missing.status.code(), Some(0));
    assert!(stderr_of(&missing).contains("cache: disabled; parsed 3 files"), "{}", stderr_of(&missing));
    let report = json_of(&stdout_of(missing, &[]));
    assert!(report["declaration"].is_null(), "{report}");
    assert_eq!(report["files"], serde_json::json!([]));
}

/// A file that cannot be read fails the run (exit 1, `errors`) while the
/// declaration in another file is still reported with its evidence.
#[test]
fn a_failed_file_beside_the_declaring_file_keeps_the_report() {
    let scratch = Scratch::new(&[("a.ts", "export function solo() {}\nsolo();\n")]);
    std::fs::write(scratch.repo.path().join("bad.ts"), b"\xff\xfe not utf-8").expect("write bad file");
    let output = scratch.hug(&["--json", "--verbose", "refs", "solo"]);
    assert_eq!(output.status.code(), Some(1), "{}", stderr_of(&output));
    let stderr = stderr_of(&output);
    assert!(stderr.contains("bad.ts"), "{stderr}");
    assert!(stderr.contains("cache: 0 hits, 1 partial hits, 1 misses; parsed 2 files"), "{stderr}");
    let report = json_of(&String::from_utf8(output.stdout).expect("utf-8"));
    assert_eq!(report["declaration"]["identity"]["name"], "solo");
    assert_eq!(report["files"][0]["file"], "a.ts");
    assert_eq!(rows(&report, "occurrences").len(), 1, "{report}");
    let errors = report["errors"].as_array().expect("errors");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0]["file"], "bad.ts");
}

macro_rules! refs_row_tests {
    ($check:path; $($test:ident => $row:literal),* $(,)?) => {
        pub(super) const LISTED: &[&str] = &[$($row),*];
        $(#[test] fn $test() { $check($row); })*
    };
}

mod contextual_syntax_markers_are_never_suggestions {
    use super::*;
    refs_row_tests! { check_contextual_syntax_marker;
        attributes_lua_const => "attributes.lua:const",
        attributes_lua_close => "attributes.lua:close",
        inferred_java_var => "Inferred.java:var",
        relative_php_static => "relative.php:static",
        staticimport_java_var => "StaticImport.java:var",
        precedence_swift_left => "precedence.swift:left",
        staticmethod_java_var => "StaticMethod.java:var",
        everyprecedence_swift_left => "EveryPrecedence.swift:left",
        everyprecedence_swift_right => "EveryPrecedence.swift:right",
        everyprecedence_swift_none => "EveryPrecedence.swift:none",
        everyprecedence_swift_associativity => "EveryPrecedence.swift:associativity",
        everyprecedence_swift_assignment => "EveryPrecedence.swift:assignment",
        everyprecedence_swift_higherthan => "EveryPrecedence.swift:higherThan",
        everyprecedence_swift_lowerthan => "EveryPrecedence.swift:lowerThan",
        keywords_py_x => "keywords.py:x",
        labels_swift_x => "labels.swift:x",
        attributes_swift_objc => "attributes.swift:objc",
    }
}

mod every_swift_selective_import_selector_excludes_only_its_bound_token {
    use super::*;
    refs_row_tests! { check_swift_import_selector;
        typealias => "typealias",
        class => "class",
        enum_selector => "enum",
        protocol => "protocol",
        struct_selector => "struct",
        func => "func",
        var => "var",
        let_selector => "let",
    }
    #[test]
    fn every_row_is_scheduled() { assert_eq!(SWIFT_IMPORT_SELECTORS.iter().map(|row| row.0).collect::<Vec<_>>(), LISTED); }
}

mod type_only_imports_preserve_id_selected_callers_callees_and_text {
    use super::*;
    refs_row_tests! { check_type_only_import_reports;
        r9_f2_01 => "R9-F2.01",
        r9_f2_02 => "R9-F2.02",
        r9_f2_03 => "R9-F2.03",
        r9_f2_04 => "R9-F2.04",
        r9_f2_05 => "R9-F2.05",
        r9_f2_06 => "R9-F2.06",
        r9_f2_07_statement => "R9-F2.07.statement",
        r9_f2_07_specifier => "R9-F2.07.specifier",
        r9_f2_07_default => "R9-F2.07.default",
        r9_f2_08 => "R9-F2.08",
    }
    #[test]
    fn every_row_is_scheduled() { assert_eq!(TYPE_ONLY_CLI_MATRIX.iter().map(|row| row.0).collect::<Vec<_>>(), LISTED); }
}

mod semantic_name_id_reports_preserve_written_calls_and_shadowing {
    use super::*;
    refs_row_tests! { check_semantic_name_reports;
        raw_rs => "raw.rs",
        raw_call_rs => "raw_call.rs",
        escaped_ts => "escaped.ts",
        escaped_call_js => "escaped_call.js",
        shadow_rs => "shadow.rs",
        shadow_ts => "shadow.ts",
    }
    #[test]
    fn every_row_is_scheduled() { assert_eq!(SEMANTIC_NAME_REPORT_ROWS.iter().map(|row| row.0).collect::<Vec<_>>(), LISTED); }
}

mod java_single_segment_on_demand_imports_are_reported_without_token_suggestions {
    use super::*;
    refs_row_tests! { check_java_single_segment_import;
        ordinary => "import p.*;",
        static_import => "import static p.*;",
        commented => "import p /*c*/ . /*d*/ *;",
        commented_static => "import static p /*c*/ . /*d*/ *;",
    }
    #[test]
    fn every_row_is_scheduled() { assert_eq!(JAVA_SINGLE_SEGMENT_IMPORTS, LISTED); }
}

mod type_only_import_callers_text_has_cold_and_warm_evidence {
    use super::*;
    refs_row_tests! { check_type_only_import_callers_text;
        mixed => "R9-F2.06",
        commented_statement => "R9-F2.07.statement",
        commented_specifier => "R9-F2.07.specifier",
        commented_default => "R9-F2.07.default",
    }
    #[test]
    fn every_row_is_scheduled() {
        assert_eq!(TYPE_ONLY_CLI_MATRIX.iter()
            .filter(|row| row.0 == "R9-F2.06" || row.0.starts_with("R9-F2.07"))
            .map(|row| row.0).collect::<Vec<_>>(), LISTED);
    }
}

/// A Rust field's references, every form in its own file and a read in
/// another: `Point { x: 1 }`, `p.x`, `p.x = 2`, `Point { x }` (a pattern
/// and an initializer, whose shorthand also uses a local) and
/// `Point { x, .. }`.
const FIELD_LIB_RS: &str = "\
pub mod other;

pub struct Point {
    pub x: u8,
}

pub fn make() -> Point {
    Point { x: 1 }
}

pub fn read(p: &Point) -> u8 {
    p.x
}

pub fn write(p: &mut Point) {
    p.x = 2;
}

pub fn split(p: Point) -> u8 {
    let Point { x } = p;
    x
}

pub fn rest(p: Point) -> u8 {
    let Point { x, .. } = p;
    x
}

pub fn short(x: u8) -> Point {
    Point { x }
}
";

const FIELD_OTHER_RS: &str = "use crate::Point;\n\npub fn far(p: &Point) -> u8 {\n    p.x\n}\n";

fn field_scratch() -> Scratch {
    Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", FIELD_LIB_RS),
        ("src/other.rs", FIELD_OTHER_RS),
    ])
}

/// `(file, written, line:column, field_access)` of each resolved row.
fn resolved_rows(json: &Value) -> Vec<(String, String, String, String)> {
    json["files"]
        .as_array()
        .expect("files")
        .iter()
        .flat_map(|file| {
            file["resolved"].as_array().expect("resolved").iter().map(move |row| {
                (
                    file["file"].as_str().expect("file").to_string(),
                    row["written"].as_str().expect("written").to_string(),
                    format!("{}:{}", row["span"]["start"]["line"], row["span"]["start"]["column"]),
                    row["field_access"].as_str().unwrap_or("-").to_string(),
                )
            })
        })
        .collect()
}

/// The field's own file lists every form its package resolver proves from
/// the written type, in place of name-only suggestions, and the proven read
/// in another file stays; cold, warm and `--no-cache` runs agree.
#[test]
fn a_rust_fields_same_file_uses_are_resolved_beside_other_files() {
    let scratch = field_scratch();
    let args = ["--json", "refs", "src/lib.rs#Point::x", "src/**"];
    let cold = json_of(&scratch.stdout(&args));
    let row = |file: &str, written: &str, at: &str, access: &str| {
        (file.to_string(), written.to_string(), at.to_string(), access.to_string())
    };
    assert_eq!(
        resolved_rows(&cold),
        [
            row("src/lib.rs", "Point { x", "8:13", "Initializer"),
            row("src/lib.rs", "p.x", "12:7", "Read"),
            row("src/lib.rs", "p.x", "16:7", "Write"),
            row("src/lib.rs", "Point { x", "20:17", "Pattern"),
            row("src/lib.rs", "Point { x", "25:17", "Pattern"),
            row("src/lib.rs", "Point { x", "30:13", "Initializer"),
            row("src/other.rs", "p.x", "4:7", "Read"),
        ],
        "{cold}"
    );
    let own = &cold["files"][0];
    assert_eq!(own["occurrences"], serde_json::json!([]), "a field is never Scoped: {own}");
    assert_eq!(own["name_only_suggestions"], serde_json::json!([]), "each proven use leaves the suggestions: {own}");
    let warm = json_of(&scratch.stdout(&args));
    let uncached = json_of(&scratch.stdout(&["--json", "refs", "src/lib.rs#Point::x", "--no-cache", "src/**"]));
    assert_eq!(warm, cold, "warm equals cold");
    assert_eq!(uncached, cold, "--no-cache equals cold");

    let text = scratch.stdout(&["refs", "src/lib.rs#Point::x", "src/**"]);
    assert!(text.contains("Resolved (proven by package resolution)\n  src/lib.rs#make 7:1\n    - Usage Point { x 8:13"), "{text}");
    assert!(text.contains("src/other.rs#far 3:1\n    - Usage p.x 4:7"), "{text}");
}

/// The shorthand's local stays the local's: `x` in `Point { x }` is a
/// reference of the parameter `short::x`, never of the field.
#[test]
fn a_shorthand_initializer_is_also_a_use_of_its_local() {
    let scratch = field_scratch();
    let json = json_of(&scratch.stdout(&["--json", "refs", "src/lib.rs#short::x", "src/**"]));
    let rows = json["files"][0]["occurrences"].as_array().expect("occurrences");
    assert_eq!(rows.len(), 1, "{json}");
    assert_eq!((rows[0]["span"]["start"]["line"].as_u64(), rows[0]["span"]["start"]["column"].as_u64()), (Some(30), Some(13)));
    assert!(rows[0].get("field_use").is_none(), "the value occurrence: {json}");
    assert_eq!(rows[0]["confidence"], "Scoped");
    assert_eq!(resolved_rows(&json), [], "{json}");
}

/// Field uses are never calls: `--callers` of the field lists none, and
/// `--callees` of a function using it lists only its calls.
#[test]
fn field_uses_are_neither_callers_nor_callees() {
    let scratch = field_scratch();
    let callers = json_of(&scratch.stdout(&["--json", "refs", "src/lib.rs#Point::x", "--callers", "src/**"]));
    assert_eq!(resolved_rows(&callers), [], "{callers}");
    assert_eq!(callers["files"][0]["name_only_suggestions"], serde_json::json!([]), "{callers}");
    assert!(scratch.stdout(&["refs", "src/lib.rs#Point::x", "--callers", "src/**"]).contains("(no callers)"));
    let callees = json_of(&scratch.stdout(&["--json", "refs", "src/lib.rs#write", "--callees", "src/**"]));
    assert_eq!(callees["files"][0]["occurrences"], serde_json::json!([]), "{callees}");
}

/// A Go field's uses in its own file and in another package file: a
/// struct literal's key, a read, a write and an increment through a
/// selector, and a read in a method; a method call is no field use.
const FIELD_GO_POINT: &str = "package geo\n\ntype Point struct {\n\tX int\n}\n\nfunc Make() Point {\n\treturn Point{X: 1}\n}\n\n\
func Read(p Point) int {\n\treturn p.X\n}\n\nfunc Write(p *Point) {\n\tp.X = 2\n\tp.X++\n}\n\n\
func (p Point) Norm() int { return p.X }\n\nfunc Call(p Point) int {\n\treturn p.Norm()\n}\n";

fn go_field_scratch() -> Scratch {
    Scratch::new(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("geo/point.go", FIELD_GO_POINT),
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Far(p geo.Point) int {\n\treturn p.X\n}\n"),
    ])
}

/// The C field `x` and function-pointer field `cb` with uses in their own
/// header and a read in a file that includes it, and a C++ field `w`.
fn c_field_scratch() -> Scratch {
    Scratch::new(&[
        (
            "point.h",
            "struct Point { int x; int (*cb)(void); };\n\n\
static inline int get(struct Point *p) { return p->x; }\n\
static inline void set(struct Point *p) { p->x = 1; (*p).x++; }\n\
static inline int run(struct Point *p) { return p->cb(); }\n",
        ),
        ("use.c", "#include \"point.h\"\nint far(struct Point p) { return p.x; }\n"),
        ("shape.cpp", "struct Shape {\n    int w;\n};\n\nint area(Shape s, Shape *p) {\n    p->w = 2;\n    return s.w;\n}\n"),
    ])
}

/// `(line:column, access, receiver)` of each field-use occurrence of `name`
/// in the first index of a `--json-full` report.
fn indexed_field_uses(full: &Value, name: &str) -> Vec<(String, String, String)> {
    full["indexes"][0]["occurrences"]
        .as_array()
        .expect("occurrences")
        .iter()
        .filter(|occurrence| occurrence["target"]["name"] == name && occurrence.get("field_use").is_some())
        .map(|occurrence| {
            let field = &occurrence["field_use"];
            (
                format!("{}:{}", occurrence["span"]["start"]["line"], occurrence["span"]["start"]["column"]),
                field["access"].as_str().expect("access").to_string(),
                field["receiver"].as_str().expect("receiver").to_string(),
            )
        })
        .collect()
}

fn triple(at: &str, access: &str, receiver: &str) -> (String, String, String) {
    (at.to_string(), access.to_string(), receiver.to_string())
}

fn resolved(file: &str, written: &str, at: &str, access: &str) -> (String, String, String, String) {
    (file.to_string(), written.to_string(), at.to_string(), access.to_string())
}

/// Go field uses are occurrences of the complete index with their role
/// and receiver, and `hug refs` on the field's own file lists each proven
/// one as resolved beside the other file's read; cold, warm and
/// `--no-cache` runs agree.
#[test]
fn go_field_uses_are_indexed_and_resolved_in_their_own_file() {
    let scratch = go_field_scratch();
    let full = json_of(&scratch.stdout(&["--json-full", "symbols", "geo/point.go"]));
    assert_eq!(indexed_field_uses(&full, "X"), [
        triple("8:15", "Initializer", "Point"),
        triple("12:11", "Read", "p"),
        triple("16:4", "Write", "p"),
        triple("17:4", "Write", "p"),
        triple("20:38", "Read", "p"),
    ]);
    assert!(indexed_field_uses(&full, "Norm").is_empty(), "a method call is no field use");
    let warm_full = json_of(&scratch.stdout(&["--json-full", "symbols", "geo/point.go"]));
    let uncached_full = json_of(&scratch.stdout(&["--json-full", "symbols", "--no-cache", "geo/point.go"]));
    assert_eq!((&warm_full, &uncached_full), (&full, &full), "warm and --no-cache indexes equal cold");

    let args = ["--json", "refs", "X", "geo/point.go"];
    let cold = json_of(&scratch.stdout(&args));
    assert_eq!(resolved_rows(&cold), [
        resolved("geo/point.go", "Point{X", "8:15", "Initializer"),
        resolved("geo/point.go", "p.X", "12:11", "Read"),
        resolved("geo/point.go", "p.X", "16:4", "Write"),
        resolved("geo/point.go", "p.X", "17:4", "Write"),
        resolved("geo/point.go", "p.X", "20:38", "Read"),
        resolved("app/use.go", "p.X", "6:11", "Read"),
    ], "{cold}");
    assert_eq!(cold["files"][0]["name_only_suggestions"], serde_json::json!([]), "each proven use leaves the suggestions: {cold}");
    let warm = json_of(&scratch.stdout(&args));
    let uncached = json_of(&scratch.stdout(&["--json", "refs", "X", "--no-cache", "geo/point.go"]));
    assert_eq!(warm, cold, "warm equals cold");
    assert_eq!(uncached, cold, "--no-cache equals cold");
}

/// C and C++ field uses are occurrences of the complete index with their
/// role and receiver, and the field's own file lists each proven one as
/// resolved; a called function-pointer field is a call, never a field use.
/// Cold, warm and `--no-cache` runs agree.
#[test]
fn c_and_cpp_field_uses_are_indexed_and_resolved_in_their_own_file() {
    let scratch = c_field_scratch();
    let full = json_of(&scratch.stdout(&["--json-full", "symbols", "point.h"]));
    assert_eq!(indexed_field_uses(&full, "x"), [
        triple("3:52", "Read", "p"),
        triple("4:46", "Write", "p"),
        triple("4:58", "Write", "(*p)"),
    ]);
    assert!(indexed_field_uses(&full, "cb").is_empty(), "a called field is a call occurrence");
    let cpp = json_of(&scratch.stdout(&["--json-full", "symbols", "shape.cpp"]));
    assert_eq!(indexed_field_uses(&cpp, "w"), [triple("6:8", "Write", "p"), triple("7:14", "Read", "s")]);

    for (args, uncached_args, expected) in [
        (
            ["--json", "refs", "x", "point.h"],
            ["--json", "refs", "x", "--no-cache", "point.h"],
            vec![
                resolved("point.h", "p->x", "3:52", "Read"),
                resolved("point.h", "p->x", "4:46", "Write"),
                resolved("point.h", "(*p).x", "4:58", "Write"),
                resolved("use.c", "p.x", "2:36", "Read"),
            ],
        ),
        (
            ["--json", "refs", "w", "shape.cpp"],
            ["--json", "refs", "w", "--no-cache", "shape.cpp"],
            vec![resolved("shape.cpp", "p->w", "6:8", "Write"), resolved("shape.cpp", "s.w", "7:14", "Read")],
        ),
    ] {
        let cold = json_of(&scratch.stdout(&args));
        assert_eq!(resolved_rows(&cold), expected, "{cold}");
        assert_eq!(json_of(&scratch.stdout(&args)), cold, "{args:?}: warm equals cold");
        assert_eq!(json_of(&scratch.stdout(&uncached_args)), cold, "{args:?}: --no-cache equals cold");
    }
}

/// Go and C field uses are never calls: `--callers` of a field lists none,
/// `--callees` of a function that writes one lists only its calls, and a
/// called function-pointer field stays a caller.
#[test]
fn go_and_c_field_uses_are_neither_callers_nor_callees() {
    let go = go_field_scratch();
    let callers = json_of(&go.stdout(&["--json", "refs", "X", "--callers", "geo/point.go"]));
    assert_eq!(resolved_rows(&callers), [], "{callers}");
    assert_eq!(callers["files"][0]["name_only_suggestions"], serde_json::json!([]), "{callers}");
    let callees = json_of(&go.stdout(&["--json", "refs", "Write", "--callees", "geo/point.go"]));
    assert_eq!(callees["files"][0]["occurrences"], serde_json::json!([]), "{callees}");
    assert_eq!(callees["files"][0]["name_only_suggestions"], serde_json::json!([]), "{callees}");

    let c = c_field_scratch();
    let callers = json_of(&c.stdout(&["--json", "refs", "x", "--callers", "point.h"]));
    assert_eq!(resolved_rows(&callers), [], "{callers}");
    assert_eq!(callers["files"][0]["name_only_suggestions"], serde_json::json!([]), "{callers}");
    let callees = json_of(&c.stdout(&["--json", "refs", "set", "--callees", "point.h"]));
    assert_eq!(callees["files"][0]["occurrences"], serde_json::json!([]), "{callees}");
    assert_eq!(callees["files"][0]["name_only_suggestions"], serde_json::json!([]), "{callees}");
    // The written receiver type proves the called field, so the call is
    // one resolved caller, not a suggestion.
    let pointer = json_of(&c.stdout(&["--json", "refs", "cb", "--callers", "point.h"]));
    assert_eq!(own_resolved(&pointer), [("p->cb".to_string(), "Call".to_string(), "5:52".to_string(), "point.h#run".to_string())], "the called field is one caller: {pointer}");
    assert_eq!(pointer["files"][0]["name_only_suggestions"], serde_json::json!([]), "{pointer}");
}

/// A package whose `config` (`tsconfig.json` or `jsconfig.json`) maps
/// `@api` through `compilerOptions.paths` (`null` when `paths` is
/// `"null"`), with `src/caller.<ext>` calling `serve` through the alias.
fn alias_scratch(config: &str, ext: &str, paths: &str) -> Scratch {
    let config_text = format!("{{\"compilerOptions\":{{\"baseUrl\":\".\",\"paths\":{paths}}}}}\n");
    let serve = if ext == "ts" { "export function serve(): number { return 1; }\n" } else { "export function serve() { return 1; }\n" };
    Scratch::new(&[
        ("package.json", "{\"name\":\"demo\"}\n"),
        (config, &config_text),
        (&format!("src/api/serve.{ext}"), serve),
        (&format!("src/caller.{ext}"), "import { serve } from '@api';\nexport function caller() { return serve(); }\n"),
    ])
}

const VALID_PATHS: &str = "{\"@api\":[\"src/api/serve\"]}";

/// The located limit a `null` `paths` leaves in `config`'s one line.
fn null_paths_limit(config: &str) -> Value {
    serde_json::json!([{"file": config, "pointer": "/compilerOptions/paths", "line": 1, "column": 43,
        "reason": "must be an object"}])
}

/// Incoming and outgoing `hug refs` of one alias call agree: a valid
/// `paths` proves it in both directions with no coverage gap, and a `null`
/// one leaves it unproven with the same located `/compilerOptions/paths`
/// limit and `resolver_config_limited` in every direction, for both
/// configuration file names.
#[test]
fn alias_configuration_limits_reach_both_directions() {
    for (config, ext) in [("tsconfig.json", "ts"), ("jsconfig.json", "js")] {
        let valid = alias_scratch(config, ext, VALID_PATHS);
        let callees = refs_json(&valid, &["--callees", "caller", "src/**"]);
        assert_eq!(
            callees["files"][0]["occurrences"][0]["resolved_target"]["qualified_name"],
            format!("src/api/serve.{ext}#serve"),
            "{config}: {callees}"
        );
        for args in [&["serve", "src/**"][..], &["--callers", "serve", "src/**"]] {
            let incoming = refs_json(&valid, args);
            assert_eq!(incoming["files"][1]["resolved"][0]["written"], "serve", "{config} {args:?}: {incoming}");
            assert_eq!(incoming["coverage"]["config_limits"], serde_json::json!([]), "{config} {args:?}");
            assert_eq!(incoming["coverage"]["limits"], serde_json::json!([]), "{config} {args:?}");
        }
        assert_eq!(callees["coverage"]["config_limits"], serde_json::json!([]), "{config}");
        assert_eq!(callees["coverage"]["limits"], serde_json::json!([]), "{config}");

        let null = alias_scratch(config, ext, "null");
        for args in [&["serve", "src/**"][..], &["--callers", "serve", "src/**"], &["--callees", "caller", "src/**"]] {
            let report = refs_json(&null, args);
            assert_eq!(report["coverage"]["config_limits"], null_paths_limit(config), "{config} {args:?}: {report}");
            assert_eq!(
                report["coverage"]["limits"],
                serde_json::json!(["resolver_config_limited"]),
                "{config} {args:?}: {report}"
            );
            let proven = report["files"].as_array().expect("files").iter().any(|file| {
                file["resolved"].as_array().is_some_and(|rows| !rows.is_empty())
                    || file["occurrences"].as_array().is_some_and(|rows| rows.iter().any(|row| !row["resolved_target"].is_null()))
            });
            assert!(!proven, "{config} {args:?}: nothing is proven through a null `paths`: {report}");
        }
    }
}

/// The text report states the located configuration limit in both
/// directions, including a `--callees` report whose call has no target.
#[test]
fn alias_configuration_limits_are_shown_in_text_in_both_directions() {
    let limit = "Package configuration limited import resolution; uses depending on it are name_only:\n\
                 \x20 - tsconfig.json:1:43 /compilerOptions/paths — must be an object\n";
    let scratch = alias_scratch("tsconfig.json", "ts", "null");
    let callees = scratch.stdout(&["--plain", "refs", "--callees", "caller", "src/**"]);
    assert!(lists_row(&callees, "Call serve 2:35"), "{callees}");
    assert!(callees.contains(limit), "{callees}");
    let incoming = scratch.stdout(&["--plain", "refs", "serve", "src/**"]);
    assert!(incoming.contains("(no references)"), "{incoming}");
    assert!(incoming.contains(limit), "{incoming}");

    let valid = alias_scratch("tsconfig.json", "ts", VALID_PATHS);
    let clean = valid.stdout(&["--plain", "refs", "--callees", "caller", "src/**"]);
    assert!(!clean.contains("Package configuration"), "{clean}");
}

/// `--callees` reports the package's parse-limited and unreadable sources
/// as the incoming report does, in JSON and in text.
#[test]
fn callees_report_limited_and_unreadable_package_sources() {
    let scratch = alias_scratch("tsconfig.json", "ts", VALID_PATHS);
    std::fs::write(scratch.repo.path().join("src/broken.ts"), "import { a, from './x';\nexport const z = 1;\n")
        .expect("write damaged file");
    std::fs::write(scratch.repo.path().join("src/bad.ts"), b"\xff\xfe not utf-8").expect("write unreadable file");
    let mut reports = Vec::new();
    for args in [&["serve", "src/**"][..], &["--callees", "caller", "src/**"]] {
        let mut full = vec!["--json", "refs"];
        full.extend_from_slice(args);
        let output = scratch.hug(&full);
        assert_eq!(output.status.code(), Some(1), "{args:?}: the unreadable file is an error");
        let report = json_of(&String::from_utf8(output.stdout).expect("utf-8"));
        assert_eq!(report["errors"][0]["file"], "src/bad.ts", "{args:?}: {report}");
        assert_eq!(
            report["coverage"]["limited_files"],
            serde_json::json!([{"file": "src/broken.ts", "reasons": ["parse_error"]}]),
            "{args:?}: {report}"
        );
        let inaccessible = report["coverage"]["inaccessible"].as_array().expect("inaccessible");
        assert_eq!(inaccessible.len(), 1, "{args:?}: {report}");
        assert_eq!(inaccessible[0]["file"], "src/bad.ts", "{args:?}: {report}");
        reports.push(report["coverage"].clone());
    }
    assert_eq!(reports[0], reports[1], "both directions report the same package coverage");

    let output = scratch.hug(&["--plain", "refs", "--callees", "caller", "src/**"]);
    let text = String::from_utf8(output.stdout).expect("utf-8");
    assert!(
        text.contains("1 file parsed only with recovery; its references were not searched:\n  - src/broken.ts\n"),
        "{text}"
    );
    assert!(text.contains("1 file could not be read and was not searched:\n  - src/bad.ts — "), "{text}");
}

/// One language's typed method call in the method's own file: the files,
/// the method's selector, its caller's selector, the call as written, its
/// `line:column` and the caller's owner row.
struct TypedCall {
    language: &'static str,
    files: &'static [(&'static str, &'static str)],
    method: &'static str,
    caller: &'static str,
    written: &'static str,
    at: &'static str,
    owner: &'static str,
}

const TYPED_CALLS: &[TypedCall] = &[
    TypedCall {
        language: "rust",
        files: &[
            ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            ("src/lib.rs", "pub struct P;\nimpl P {\n    pub fn norm(&self) -> u32 {\n        1\n    }\n}\npub fn run(p: P) -> u32 {\n    p.norm()\n}\n"),
        ],
        method: "src/lib.rs#P::norm",
        caller: "src/lib.rs#run",
        written: "p.norm",
        at: "8:7",
        owner: "src/lib.rs#run 7:1",
    },
    TypedCall {
        language: "go",
        files: &[
            ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
            ("geo/p.go", "package geo\n\ntype P struct{}\n\nfunc (p P) Norm() int {\n\treturn 1\n}\n\nfunc Run(p P) int {\n\treturn p.Norm()\n}\n"),
        ],
        method: "Norm",
        caller: "Run",
        written: "p.Norm",
        at: "10:11",
        owner: "geo/p.go#geo.Run 9:1",
    },
    TypedCall {
        language: "python",
        files: &[
            ("pyproject.toml", "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n"),
            ("demo/p.py", "class P:\n    def norm(self) -> int:\n        return 1\n\n\ndef run(p: P) -> int:\n    return p.norm()\n"),
        ],
        method: "norm",
        caller: "run",
        written: "p.norm",
        at: "7:14",
        owner: "demo/p.py#run 6:1",
    },
    TypedCall {
        language: "typescript",
        files: &[
            ("package.json", "{\"name\":\"demo\"}\n"),
            ("src/p.ts", "export class P {\n  norm(): number {\n    return 1;\n  }\n}\n\nexport function run(p: P): number {\n  return p.norm();\n}\n"),
        ],
        method: "norm",
        caller: "run",
        written: "p.norm",
        at: "8:12",
        owner: "src/p.ts#run 7:8",
    },
    TypedCall {
        language: "cpp",
        files: &[("p.cpp", "struct P {\n    int norm() {\n        return 1;\n    }\n};\n\nint run(P p) {\n    return p.norm();\n}\n")],
        method: "norm",
        caller: "run",
        written: "p.norm",
        at: "8:14",
        owner: "p.cpp#run 7:5",
    },
];

/// `(written, kind, line:column, owner)` of the declaring file's resolved rows.
fn own_resolved(json: &Value) -> Vec<(String, String, String, String)> {
    json["files"][0]["resolved"]
        .as_array()
        .expect("resolved")
        .iter()
        .map(|row| {
            (
                row["written"].as_str().expect("written").to_string(),
                row["kind"].as_str().expect("kind").to_string(),
                format!("{}:{}", row["span"]["start"]["line"], row["span"]["start"]["column"]),
                row["owner"]["qualified_name"].as_str().expect("owner").to_string(),
            )
        })
        .collect()
}

/// A method called through a typed receiver in its own file is one proven
/// row of the incoming report and of `--callers`, in JSON and in both text
/// renderings, in place of its name-only suggestion; `--callees` of the
/// caller names the method as the call's `resolved_target`.
fn check_same_file_typed_method_call(language: &str) {
    let case = TYPED_CALLS.iter().find(|case| case.language == language).expect("listed language");
    let scratch = Scratch::new(case.files);
    let file = case.files.last().expect("source").0;
    let owner = case.owner.split(' ').next().expect("owner name");
    let expected = [(case.written.to_string(), "Call".to_string(), case.at.to_string(), owner.to_string())];
    for direction in [None, Some("--callers")] {
        let mut args = vec!["--json", "refs"];
        args.extend(direction);
        args.extend([case.method, file]);
        let json = json_of(&scratch.stdout(&args));
        assert_eq!(own_resolved(&json), expected, "{language} {direction:?}: {json}");
        let own = &json["files"][0];
        assert_eq!(own["name_only_suggestions"], serde_json::json!([]), "{language} {direction:?}: {own}");
        assert_eq!(own["occurrences"], serde_json::json!([]), "{language} {direction:?}: {own}");
        assert_eq!(json["files"].as_array().map(Vec::len), Some(1), "{language} {direction:?}: {json}");

        let listing = format!(
            "Resolved (proven by package resolution)\n  {}\n    - Call {} {}\n",
            case.owner, case.written, case.at
        );
        for plain in [&["--plain"][..], &[]] {
            let mut args = plain.to_vec();
            args.push("refs");
            args.extend(direction);
            args.extend([case.method, file]);
            let text = scratch.stdout(&args);
            assert!(text.contains(&listing), "{language} {args:?}:\n{text}");
            assert!(!text.contains("Name-only suggestions"), "{language} {args:?}:\n{text}");
        }
    }
    let callees = json_of(&scratch.stdout(&["--json", "refs", "--callees", case.caller, file]));
    let calls = callees["files"][0]["occurrences"].as_array().expect("occurrences");
    assert_eq!(calls.len(), 1, "{language}: {callees}");
    assert_eq!(
        calls[0]["resolved_target"]["qualified_name"],
        format!("{file}#{}", own_resolved_target(case)),
        "{language}: {callees}"
    );
}

/// The method's in-file qualified name, as `resolved_target` carries it.
fn own_resolved_target(case: &TypedCall) -> &'static str {
    match case.language {
        "rust" | "cpp" => "P::norm",
        "go" => "geo.P.Norm",
        _ => "P.norm",
    }
}

mod same_file_typed_method_calls_are_proven_callers {
    use super::*;
    refs_row_tests! { check_same_file_typed_method_call;
        rust => "rust",
        go => "go",
        python => "python",
        typescript => "typescript",
        cpp => "cpp",
    }
    #[test]
    fn every_row_is_scheduled() { assert_eq!(TYPED_CALLS.iter().map(|case| case.language).collect::<Vec<_>>(), LISTED); }
}

/// A Rust method with typed receiver calls (`self.norm()`, `p.norm()`),
/// written paths file-local lookup binds (`Self::norm`, `P::norm`), a call
/// in another file, a trait implemented apart from its type, a lexically
/// bound function call and a field read.
const OWN_FILE_LIB_RS: &str = "\
pub mod other;

pub trait Tr {
    fn t(&self);
}

pub struct P {
    pub x: u32,
}

impl P {
    pub fn norm(&self) -> u32 {
        self.x
    }

    pub fn twice(&self) -> u32 {
        self.norm() + Self::norm(self)
    }
}

impl Tr for P {
    fn t(&self) {}
}

pub fn helper() -> u32 {
    2
}

pub fn run(p: P) -> u32 {
    p.norm() + P::norm(&p) + helper() + p.x
}
";

fn own_file_scratch() -> Scratch {
    Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", OWN_FILE_LIB_RS),
        ("src/other.rs", "use crate::P;\n\npub fn far(p: P) -> u32 {\n    p.norm()\n}\n"),
    ])
}

/// `line:column` of every row of `key` in the declaring file.
fn own_spans(json: &Value, key: &str) -> Vec<String> {
    json["files"][0][key]
        .as_array()
        .unwrap_or_else(|| panic!("{key}"))
        .iter()
        .map(|row| format!("{}:{}", row["span"]["start"]["line"], row["span"]["start"]["column"]))
        .collect()
}

/// Every own-file site is listed once, by whichever lookup proves it:
/// written paths stay established, typed receiver calls are resolved
/// beside the other file's call, `--callers` lists the same calls, a
/// lexically bound call and a field read keep their rows, a trait's
/// relation adds no row beside its written name, and `--callers` of the
/// field lists nothing.
#[test]
fn own_file_resolver_proofs_are_listed_once_beside_file_local_rows() {
    let scratch = own_file_scratch();
    for direction in [None, Some("--callers")] {
        let mut args = vec!["--json", "refs"];
        args.extend(direction);
        args.extend(["src/lib.rs#P::norm", "src/**"]);
        let json = json_of(&scratch.stdout(&args));
        assert_eq!(own_spans(&json, "occurrences"), ["17:29", "30:19"], "{direction:?}: {json}");
        assert_eq!(own_spans(&json, "resolved"), ["17:14", "30:7"], "{direction:?}: {json}");
        assert_eq!(own_spans(&json, "name_only_suggestions"), Vec::<String>::new(), "{direction:?}: {json}");
        assert_eq!(resolved_rows(&json).last().map(|row| (row.0.as_str(), row.2.as_str())), Some(("src/other.rs", "4:7")));
    }

    let helper = refs_json(&scratch, &["helper", "src/**"]);
    assert_eq!(own_spans(&helper, "occurrences"), ["30:30"], "{helper}");
    assert_eq!(own_spans(&helper, "resolved"), Vec::<String>::new(), "a lexical call is listed once: {helper}");

    let relation = refs_json(&scratch, &["Tr", "src/**"]);
    assert_eq!(own_spans(&relation, "occurrences"), ["21:6"], "{relation}");
    assert_eq!(own_spans(&relation, "resolved"), Vec::<String>::new(), "no row at `P` or `t` for the relation: {relation}");

    let field = refs_json(&scratch, &["src/lib.rs#P::x", "src/**"]);
    assert_eq!(
        resolved_rows(&field),
        [resolved("src/lib.rs", "self.x", "13:14", "Read"), resolved("src/lib.rs", "p.x", "30:43", "Read")],
        "{field}"
    );
    let callers = refs_json(&scratch, &["--callers", "src/lib.rs#P::x", "src/**"]);
    assert_eq!(resolved_rows(&callers), [], "{callers}");
}

/// Python's file-local lookup binds neither a base in a class header nor a
/// qualified method path; the package resolver proves both in their own
/// file, so each is one resolved row (the base an `Extends` relation at the
/// written name) and no suggestion, and `--callers` keeps only the call.
#[test]
fn python_own_file_relations_and_qualified_paths_are_resolved_once() {
    let scratch = Scratch::new(&[
        ("pyproject.toml", "[project]\nname = \"demo\"\n"),
        ("demo/p.py", "class A:\n    def norm(self) -> int:\n        return 1\n\n\nclass B(A):\n    def go(self) -> int:\n        return A.norm(self)\n"),
    ]);
    let class = refs_json(&scratch, &["A", "demo/**"]);
    assert_eq!(
        own_resolved(&class),
        [
            ("A".to_string(), "Usage".to_string(), "6:9".to_string(), "demo/p.py#B".to_string()),
            ("A".to_string(), "Usage".to_string(), "8:16".to_string(), "demo/p.py#B.go".to_string()),
        ],
        "{class}"
    );
    assert_eq!(own_spans(&class, "name_only_suggestions"), Vec::<String>::new(), "{class}");
    assert_eq!(own_resolved(&refs_json(&scratch, &["--callers", "A", "demo/**"])), []);
    for direction in [None, Some("--callers")] {
        let mut args: Vec<&str> = direction.into_iter().collect();
        args.extend(["demo/p.py#A.norm", "demo/**"]);
        let method = refs_json(&scratch, &args);
        assert_eq!(
            own_resolved(&method),
            [("A.norm".to_string(), "Call".to_string(), "8:18".to_string(), "demo/p.py#B.go".to_string())],
            "{direction:?}: {method}"
        );
        assert_eq!(own_spans(&method, "name_only_suggestions"), Vec::<String>::new(), "{direction:?}: {method}");
    }
}

/// A Rust `impl Tr for Q` apart from `struct Q` records `Tr` on `Q` and on
/// `t`, whose names do not write `Tr`: directly or through an alias, the
/// one row is the written `Tr` of the impl header, owned by `Q`, and
/// `--callers` lists no call.
#[test]
fn a_detached_rust_impl_is_one_row_at_its_written_trait() {
    for (import, written) in [("use crate::Tr;", "Tr"), ("use crate::Tr as Other;", "Other")] {
        let other = format!("{import}\n\npub struct Q;\n\nimpl {written} for Q {{\n    fn t(&self) {{}}\n}}\n");
        let scratch = Scratch::new(&[
            ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            ("src/lib.rs", "pub mod other;\npub trait Tr {\n    fn t(&self);\n}\n"),
            ("src/other.rs", other.as_str()),
        ]);
        let json = refs_json(&scratch, &["Tr", "src/**"]);
        assert_eq!(resolved_rows(&json), [resolved("src/other.rs", written, "5:6", "-")], "{json}");
        let owner = &json["files"][1]["resolved"][0]["owner"]["qualified_name"];
        assert_eq!(owner, "src/other.rs#Q", "{json}");
        let text = scratch.stdout(&["--plain", "refs", "Tr", "src/**"]);
        assert!(text.contains(&format!("Usage {written} 5:6")), "{text}");
        assert!(!text.contains("3:12") && !text.contains("6:8"), "{text}");
        let callers = refs_json(&scratch, &["Tr", "--callers", "src/**"]);
        assert_eq!(resolved_rows(&callers), Vec::<(String, String, String, String)>::new(), "{callers}");
    }
}

/// `impl Tr for crate::q::Q` in a file that declares no `Q`, with two
/// members: one row at the written `Tr`, code without a declaration owner,
/// never a member's.
#[test]
fn a_member_only_rust_impl_is_one_ownerless_row_at_its_written_trait() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod other;\npub mod q;\npub trait Tr {\n    fn t(&self);\n}\n"),
        ("src/q.rs", "pub struct Q;\n"),
        ("src/other.rs", "use crate::Tr;\n\nimpl Tr for crate::q::Q {\n    fn t(&self) {}\n    fn u(&self) {}\n}\n"),
    ]);
    let json = refs_json(&scratch, &["Tr", "src/**"]);
    assert_eq!(resolved_rows(&json), [resolved("src/other.rs", "Tr", "3:6", "-")], "{json}");
    let other = json["files"].as_array().unwrap().iter().find(|file| file["file"] == "src/other.rs").expect("other.rs");
    assert_eq!(other["resolved"][0]["owner"], Value::Null, "{json}");
    let text = scratch.stdout(&["--plain", "refs", "Tr", "src/**"]);
    assert!(text.contains("Usage Tr 3:6"), "{text}");
    assert!(!text.contains("4:8") && !text.contains("5:8"), "{text}");
}

/// Two types named `Kid` (`Kid` and `other::Kid`), each with an empty
/// `impl Shape` in the parent module: the trait's two resolved rows have
/// the two distinct owners their impls name.
#[test]
fn same_named_rust_types_each_own_their_impl_row() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod api;\npub mod holder;\n"),
        ("src/api.rs", "pub trait Shape {}\n"),
        ("src/holder.rs", "use crate::api::Shape;\npub struct Kid;\npub mod other { pub struct Kid; }\nimpl Shape for other::Kid {}\nimpl Shape for Kid {}\n"),
    ]);
    let json = refs_json(&scratch, &["Shape", "src/api.rs"]);
    let holder = json["files"].as_array().unwrap().iter().find(|file| file["file"] == "src/holder.rs").expect("holder.rs");
    let rows: Vec<(String, &str)> = holder["resolved"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let at = format!("{}:{}", row["span"]["start"]["line"], row["span"]["start"]["column"]);
            (at, row["owner"]["qualified_name"].as_str().unwrap_or("-"))
        })
        .collect();
    assert_eq!(rows, [("4:6".to_string(), "src/holder.rs#other::Kid"), ("5:6".to_string(), "src/holder.rs#Kid")], "{json}");
}

/// A type written in a struct's field list is a row owned by the struct (a
/// tuple field) or by the field (a named field), not file-level code.
#[test]
fn a_field_type_row_is_owned_by_its_declaration() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod other;\npub trait Tr {\n    fn t(&self);\n}\n"),
        ("src/other.rs", "use crate::Tr;\n\npub struct Held(pub Box<dyn Tr>);\n\npub struct Named {\n    pub t: Box<dyn Tr>,\n}\n"),
    ]);
    let json = refs_json(&scratch, &["Tr", "src/**"]);
    let other = json["files"].as_array().unwrap().iter().find(|file| file["file"] == "src/other.rs").expect("other.rs");
    let owners: Vec<&str> = other["resolved"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["owner"]["qualified_name"].as_str().unwrap_or("-"))
        .collect();
    assert_eq!(owners, ["src/other.rs#Held", "src/other.rs#Named::t"], "{json}");
}

/// The trait's own file: a tuple field, a named field, a variant payload,
/// an impl of a type declared beside the trait and a member-only impl of
/// another file's type, plus a function parameter.
const OWN_FILE_SHAPE_RS: &str = "\
pub mod held;
pub trait Shape { fn area(&self) {} }
pub struct Same(pub Box<dyn Shape>);
pub struct Named { pub s: Box<dyn Shape> }
pub enum E { V(Box<dyn Shape>) }
pub struct Kid;
impl Shape for Kid {}
impl Shape for held::Held { fn area(&self) {} }
fn f(k: &dyn Shape) {}
";

/// Each own-file site as `line:column` with its owner's ID and test flags
/// (`-` for code without a declaration owner).
fn own_file_owners<'a>(sites: impl Iterator<Item = (&'a Value, &'a Value)>) -> Vec<(String, String)> {
    let mut owners: Vec<(String, String)> = sites
        .map(|(span, owner)| {
            let at = format!("{}:{}", span["start"]["line"], span["start"]["column"]);
            let owner = match owner["id"].as_str() {
                Some(id) => format!("{id} is_test={} is_runnable_test={}", owner["is_test"], owner["is_runnable_test"]),
                None => "-".to_string(),
            };
            (at, owner)
        })
        .collect();
    owners.sort();
    owners
}

/// `hug refs` lists each site of the trait's own file under the owner `hug
/// blast-radius` gives it, in `--json` and in text: a bodiless declaration
/// owns the types its fields and payloads write, and `impl Shape for Kid`
/// is `Kid`'s; `--callers` lists none of these usages.
#[test]
fn own_file_rows_have_the_owners_blast_radius_gives_them() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"geo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", OWN_FILE_SHAPE_RS),
        ("src/held.rs", "pub struct Held;\n"),
    ]);
    let json = refs_json(&scratch, &["Shape", "src/lib.rs"]);
    let own = &json["files"][0];
    assert_eq!(own["file"], "src/lib.rs", "{json}");
    let rows = own["occurrences"].as_array().expect("occurrences").iter().map(|row| (&row["span"], &row["owner"]));
    let resolved = own["resolved"].as_array().expect("resolved").iter().map(|row| (&row["span"], &row["owner"]));
    let refs = own_file_owners(rows.chain(resolved));

    let blast = json_of(&scratch.stdout(&["blast-radius", "--json", "Shape"]));
    let shape = blast["changes"].as_array().expect("changes").iter().find(|change| change["name"] == "Shape").expect("Shape");
    let dependents = shape["dependents"].as_array().expect("dependents");
    let in_file = dependents.iter().filter(|dependent| dependent["file"] == "src/lib.rs");
    let blast_owners = own_file_owners(
        in_file.flat_map(|dependent| dependent["evidence"].as_array().expect("evidence").iter().map(move |site| (&site["span"], &dependent["owner"]))),
    );
    assert_eq!(refs, blast_owners, "refs: {json}\nblast: {shape}");
    assert_eq!(refs.len(), 6, "{json}");
    let ownerless: Vec<&str> = refs.iter().filter(|(_, owner)| owner == "-").map(|(at, _)| at.as_str()).collect();
    assert_eq!(ownerless, ["8:6"], "only the member-only impl header is ownerless: {json}");

    let text = scratch.stdout(&["--plain", "refs", "Shape", "src/lib.rs"]);
    for heading in ["src/lib.rs#Same 3:1", "src/lib.rs#Named::s 4:20", "src/lib.rs#E::V 5:14", "src/lib.rs#Kid 6:1"] {
        assert!(text.contains(heading), "{heading}: {text}");
    }

    let callers = refs_json(&scratch, &["Shape", "src/lib.rs", "--callers"]);
    assert_eq!(callers["files"][0]["occurrences"], serde_json::json!([]), "{callers}");
    assert_eq!(callers["files"][0]["resolved"], serde_json::json!([]), "{callers}");
}

/// A `go.mod` with `geo.Add` called from `app/use.go` through its module
/// path, `manifest` replacing the module file.
fn go_module_scratch(manifest: &str) -> Scratch {
    Scratch::new(&[
        ("go.mod", manifest),
        ("geo/point.go", "package geo\n\nfunc Add(a, b int) int { return a + b }\n"),
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
    ])
}

/// Sniff's `go.mod` loader reaches every refs direction: the valid module
/// proves the import route incoming and outgoing, and a repeated `go` or a
/// malformed `require` version leaves it unproven with the located limit.
#[test]
fn go_module_limits_reach_both_directions() {
    let incoming: &[&[&str]] = &[&["Add", "geo/**", "app/**"], &["--callers", "Add", "geo/**", "app/**"]];
    let outgoing: &[&str] = &["--callees", "Run", "app/**", "geo/**"];
    let valid = go_module_scratch("module example.com/demo\n\ngo 1.22\n");
    for args in incoming {
        let report = refs_json(&valid, args);
        let resolved = report["files"].as_array().unwrap().iter().any(|file| {
            file["file"] == "app/use.go" && file["resolved"].as_array().is_some_and(|rows| !rows.is_empty())
        });
        assert!(resolved, "{args:?}: {report}");
        assert_eq!(report["coverage"]["config_limits"], serde_json::json!([]), "{args:?}");
    }
    let callees = refs_json(&valid, outgoing);
    assert_eq!(callees["files"][0]["occurrences"][0]["resolved_target"]["qualified_name"], "geo/point.go#geo.Add", "{callees}");

    for (manifest, pointer, line, column, reason) in [
        ("module example.com/demo\n\ngo 1.22\ngo 1.22\n", "go", 4, 1, "go.mod repeats the `go` directive at 4:1"),
        ("module example.com/demo\n\nrequire example.com/dep banana\n", "require", 3, 25, "go.mod has an invalid `require` version at 3:25"),
    ] {
        let scratch = go_module_scratch(manifest);
        let limit = serde_json::json!([{"file": "go.mod", "pointer": pointer, "line": line, "column": column, "reason": reason}]);
        for args in incoming.iter().copied().chain([outgoing]) {
            let report = refs_json(&scratch, args);
            assert_eq!(report["coverage"]["config_limits"], limit, "{manifest} {args:?}: {report}");
            assert_eq!(report["coverage"]["limits"], serde_json::json!(["resolver_config_limited"]), "{manifest} {args:?}");
            let proven = report["files"].as_array().expect("files").iter().any(|file| {
                file["file"] == "app/use.go" && file["resolved"].as_array().is_some_and(|rows| !rows.is_empty())
                    || file["occurrences"].as_array().is_some_and(|rows| rows.iter().any(|row| !row["resolved_target"].is_null()))
            });
            assert!(!proven, "{manifest} {args:?}: nothing is proven through the rejected go.mod: {report}");
        }
    }
}

const GEO_MANIFEST: &str =
    "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Geo\",\n    targets: [.target(name: \"Geo\")]\n)\n";

/// Both directions search the selected Swift declaration's own package,
/// found by its `Package.swift` under `prefix`: `area`'s caller in another
/// file of module `Geo`, and `run`'s callee there.
fn assert_swift_package_is_searched(prefix: &str, files: &[(&str, &str)]) {
    let manifest = format!("{prefix}Package.swift");
    let api = format!("{prefix}Sources/Geo/Api.swift");
    let caller = format!("{prefix}Sources/Geo/Caller.swift");
    let mut all = vec![
        (manifest.as_str(), GEO_MANIFEST),
        (api.as_str(), "public func area() -> Int { return 1 }\n"),
        (caller.as_str(), "func run() -> Int { return area() }\n"),
    ];
    all.extend_from_slice(files);
    let scratch = Scratch::new(&all);

    let json = refs_json(&scratch, &["area", "--callers"]);
    assert_eq!(json["scope"]["kind"], "package", "{json}");
    let listed: Vec<&str> = json["files"].as_array().expect("files").iter().map(|file| file["file"].as_str().expect("file")).collect();
    assert_eq!(listed, [api.as_str(), caller.as_str()], "{json}");
    assert_eq!(json["files"][1]["resolved"][0]["owner"]["qualified_name"], format!("{caller}#run"), "{json}");

    let json = refs_json(&scratch, &["run", "--callees"]);
    assert_eq!(json["scope"]["kind"], "package", "{json}");
    let target = json["files"][0]["occurrences"]
        .as_array()
        .expect("occurrences")
        .iter()
        .find(|row| row["target"]["name"] == "area")
        .unwrap_or_else(|| panic!("no area row: {json}"))["resolved_target"]
        .clone();
    assert_eq!(target["file"], api.as_str(), "{json}");
    assert_eq!(target["qualified_name"], format!("{api}#area"), "{json}");
}

#[test]
fn swift_refs_search_the_package_of_a_root_package_swift() {
    assert_swift_package_is_searched("", &[]);
}

#[test]
fn swift_refs_search_a_swift_package_nested_in_a_node_package() {
    assert_swift_package_is_searched("web/geo/", &[
        ("web/package.json", "{\"name\": \"web\"}\n"),
        ("web/src/index.js", "export function web() {}\n"),
    ]);
}

/// A generic constraint and the base it constrains, both spelled `Shape`,
/// are two rows at their own tokens, each a usage owned by `Kid` (refs
/// calls a relation a usage); neither is a caller.
#[test]
fn a_constrained_base_is_two_usage_rows_at_their_own_tokens_and_no_caller() {
    let scratch = Scratch::new(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("src/api.ts", "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n"),
        ("src/kid.ts", "import { Shape } from './api';\n\nexport class Kid<T extends Shape> extends Shape {}\n"),
    ]);
    let json = refs_json(&scratch, &["Shape", "src/api.ts"]);
    let kid = json["files"].as_array().expect("files").iter().find(|file| file["file"] == "src/kid.ts").expect("kid.ts");
    let rows: Vec<String> = kid["resolved"]
        .as_array()
        .expect("resolved")
        .iter()
        .filter(|row| row["span"]["start"]["line"] == 3)
        .map(|row| {
            format!(
                "{} {} {}:{} {}",
                row["kind"].as_str().unwrap_or_default(),
                row["written"].as_str().unwrap_or_default(),
                row["span"]["start"]["line"],
                row["span"]["start"]["column"],
                row["owner"]["qualified_name"].as_str().unwrap_or("-"),
            )
        })
        .collect();
    assert_eq!(rows, ["Usage Shape 3:28 src/kid.ts#Kid", "Usage Shape 3:43 src/kid.ts#Kid"], "{json}");
    let callers = refs_json(&scratch, &["Shape", "src/api.ts", "--callers"]);
    assert!(callers["files"].as_array().expect("files").iter().all(|file| file["file"] != "src/kid.ts"), "{callers}");
}

/// A module-qualified Swift conformance (`Kid: Geo.Shape`) is one row, at
/// the protocol's own name, never at the module qualifier.
#[test]
fn a_qualified_swift_conformance_is_one_row_at_its_terminal_name() {
    let scratch = Scratch::new(&[
        (
            "Package.swift",
            "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [.target(name: \"Geo\")]\n)\n",
        ),
        ("Sources/Geo/Shape.swift", "public protocol Shape {\n    func area() -> Int\n}\n"),
        ("Sources/Geo/Kid.swift", "public struct Kid: Geo.Shape {\n    public func area() -> Int { return 1 }\n}\n"),
    ]);
    let json = refs_json(&scratch, &["Shape", "Sources/Geo/Shape.swift"]);
    let rows: Vec<(String, String, String, String)> =
        resolved_rows(&json).into_iter().filter(|row| row.0 == "Sources/Geo/Kid.swift").collect();
    assert_eq!(rows, [resolved("Sources/Geo/Kid.swift", "Geo.Shape", "1:24", "-")], "{json}");
    let text = scratch.stdout(&["--plain", "refs", "Shape", "Sources/Geo/Shape.swift"]);
    assert!(!text.contains("1:20"), "{text}");
}

#[test]
fn generic_constructor_receivers_never_become_concrete_refs_targets() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod holder;\npub mod user;\n"),
        ("src/holder.rs", r#"pub struct Kid { pub x: u8 }
#[derive(Default)]
pub struct Other { pub x: u8 }
impl Kid {
    pub fn make<Kid: Default>() -> Kid { Kid::default() }
    pub fn area(&self) -> u8 { self.x }
}
impl Other { pub fn area(&self) -> u8 { self.x } }
"#),
        ("src/user.rs", r#"use crate::holder::{Kid, Other};
pub fn run() -> u8 {
    let mut k = Kid::make::<Other>();
    k.x = 3;
    k.area() + k.x
}
pub fn control(k: Kid) -> u8 { k.area() + k.x }
"#),
    ]);

    let directions: [&[&str]; 2] = [&[], &["--callers"]];
    for flags in directions {
        let mut args = vec!["src/holder.rs#Kid::area", "src/**"];
        args.extend_from_slice(flags);
        let json = refs_json(&scratch, &args);
        let rows = resolved_rows(&json);
        assert_eq!(rows.len(), 1, "{json}");
        assert_eq!((rows[0].0.as_str(), rows[0].1.as_str()), ("src/user.rs", "k.area"));
        let file = json["files"].as_array().unwrap().iter().find(|file| file["file"] == "src/user.rs").unwrap();
        assert_eq!(file["resolved"][0]["owner"]["qualified_name"], "src/user.rs#control", "{json}");
    }

    let json = refs_json(&scratch, &["src/holder.rs#Kid::x", "src/**"]);
    let rows = resolved_rows(&json);
    assert_eq!(rows.iter().map(|row| (row.0.as_str(), row.1.as_str(), row.3.as_str())).collect::<Vec<_>>(), [
        ("src/holder.rs", "self.x", "Read"),
        ("src/user.rs", "k.x", "Read"),
    ], "{json}");

    let json = refs_json(&scratch, &["run", "--callees", "src/**"]);
    let calls = json["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 2, "{json}");
    assert_eq!(calls[0]["resolved_target"]["qualified_name"], "src/holder.rs#Kid::make", "{json}");
    assert_eq!(calls[1]["target"]["qualified_name"], "k.area", "{json}");
    assert!(calls[1]["resolved_target"].is_null(), "{json}");
}

#[test]
fn a_generic_constructor_qualifier_leaves_both_outgoing_targets_unresolved() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod holder;\npub mod user;\n"),
        ("src/holder.rs", r#"pub struct Kid;
impl Kid {
    pub fn make() -> Self { Self }
    pub fn area(&self) -> u8 { 1 }
}
"#),
        ("src/user.rs", r#"use crate::holder::Kid;
pub trait Factory: Sized { fn make() -> Self; fn area(&self) -> u8; }
pub fn run<Kid: Factory>() -> u8 {
    let k = Kid::make();
    k.area()
}
"#),
    ]);
    let json = refs_json(&scratch, &["run", "--callees", "src/**"]);
    let calls = json["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.iter().map(|row| row["target"]["qualified_name"].as_str().unwrap()).collect::<Vec<_>>(), ["Kid::make", "k.area"], "{json}");
    assert!(calls.iter().all(|row| row["resolved_target"].is_null()), "{json}");
}

#[test]
fn rust_impl_incoming_refs_keeps_written_trait_for_each_same_file_span() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub trait Shape<T> {}\npub struct Kid;\nimpl Shape<u8> for Kid {}\nfn register() {\n    use self::Kid as Alias;\n    impl Shape<u16> for Alias {}\n}\n"),
    ]);
    let json = refs_json(&scratch, &["--no-cache", "Shape", "src/lib.rs"]);
    let file = &json["files"][0];
    let rows = file["occurrences"].as_array().unwrap();
    assert_eq!(rows.iter().map(|row| (
        row["target"]["qualified_name"].as_str(),
        row["span"]["start"]["line"].as_u64(),
        row["span"]["start"]["column"].as_u64(),
        row["owner"]["qualified_name"].as_str(),
    )).collect::<Vec<_>>(), [
        (Some("Shape<u8>"), Some(3), Some(6), Some("src/lib.rs#Kid")),
        (Some("Shape<u16>"), Some(6), Some(10), Some("src/lib.rs#Kid")),
    ], "{json}");
    assert!(file["resolved"].as_array().unwrap().is_empty(), "{json}");
    let plain = scratch.stdout(&["--plain", "refs", "Shape", "src/lib.rs"]);
    assert!(plain.contains("Usage Shape<u8> 3:6") && plain.contains("Usage Shape<u16> 6:10"), "{plain}");
    let callers = refs_json(&scratch, &["Shape", "--callers", "src/lib.rs"]);
    assert!(callers["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{callers}");
    assert!(resolved_rows(&callers).is_empty(), "{callers}");
}

#[test]
fn rust_impl_incoming_refs_keeps_qualified_local_owners_outside_the_module_tree() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod other;\n"),
        ("src/other.rs", "pub struct Kid;\n"),
        ("src/orphan.rs", "pub trait Shape<T> {}\npub mod nested { pub struct Kid; }\nimpl Shape<u8> for nested::Kid {}\nimpl Shape<u16> for nested::Kid {}\nuse crate::other::Kid as Alias;\nimpl Shape<u32> for Alias {}\n"),
    ]);
    let json = refs_json(&scratch, &["--no-cache", "Shape", "src/orphan.rs"]);
    let rows = json["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(rows.iter().map(|row| (
        row["target"]["qualified_name"].as_str(),
        row["span"]["start"]["line"].as_u64(),
        row["owner"]["qualified_name"].as_str(),
    )).collect::<Vec<_>>(), [
        (Some("Shape<u8>"), Some(3), Some("src/orphan.rs#nested::Kid")),
        (Some("Shape<u16>"), Some(4), Some("src/orphan.rs#nested::Kid")),
        (Some("Shape<u32>"), Some(6), None),
    ], "{json}");
}

#[test]
fn r6_f1_rust_refs_agree_on_inner_imports_and_impl_ownership() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]
name = \"demo\"
version = \"0.1.0\"
edition = \"2021\"
"),
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;
"),
        ("src/outer.rs", r#"pub struct Kid { pub x: u8 }
impl Kid {
    pub fn make() -> Self { Self { x: 0 } }
    pub fn area(&self) -> u8 { self.x }
}
pub trait Shape {}
"#),
        ("src/inner.rs", r#"pub struct Kid { pub x: u16 }
impl Kid {
    pub fn make() -> Self { Self { x: 0 } }
    pub fn area(&self) -> u16 { self.x }
}
pub trait Shape {}
pub struct Pick;
"#),
        ("src/user.rs", r#"pub struct Local;
pub fn run() -> u16 {
    use crate::outer::{Kid, Shape};
    use self::Local as Pick;
    {
        use crate::inner::*;
        let typed: Kid = Kid { x: 1 };
        let made = Kid::make();
        impl Shape for Pick {}
        typed.area() + made.area()
    }
}
"#),
    ]);
    for flags in [&[][..], &["--callers"][..]] {
        let lookup = |name| {
            let mut args = vec!["--no-cache", name, "src/**"];
            args.extend_from_slice(flags);
            refs_json(&scratch, &args)
        };
        let outer = lookup("src/outer.rs#Kid::area");
        assert!(resolved_rows(&outer).is_empty(), "{outer}");
        let inner = lookup("src/inner.rs#Kid::area");
        assert_eq!(resolved_rows(&inner), [
            resolved("src/user.rs", "typed.area", "10:15", "-"),
            resolved("src/user.rs", "made.area", "10:29", "-"),
        ], "{inner}");
    }
    let outer = refs_json(&scratch, &["src/outer.rs#Shape", "src/**"]);
    assert!(resolved_rows(&outer).is_empty(), "{outer}");
    let inner = refs_json(&scratch, &["src/inner.rs#Shape", "src/**"]);
    assert_eq!(resolved_rows(&inner), [resolved("src/user.rs", "Shape", "9:14", "-")], "{inner}");
    let relation = &inner["files"][1]["resolved"][0];
    assert_eq!(relation["kind"], "Usage", "{inner}");
    assert!(relation["owner"].is_null(), "{inner}");
    let callers = refs_json(&scratch, &["src/inner.rs#Shape", "--callers", "src/**"]);
    assert!(resolved_rows(&callers).is_empty(), "{callers}");

    let outgoing = refs_json(&scratch, &["run", "--callees", "src/**"]);
    let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.iter().map(|row| row["resolved_target"]["qualified_name"].as_str()).collect::<Vec<_>>(), [
        Some("src/inner.rs#Kid::make"), Some("src/inner.rs#Kid::area"), Some("src/inner.rs#Kid::area"),
    ], "{outgoing}");
}

#[test]
fn r6_f1_scala_nested_imports_reach_incoming_and_outgoing_refs() {
    let scratch = Scratch::new(&[
        ("outer/Kid.scala", "package demo.outer\nclass Kid { final def area(): Int = 1 }\n"),
        ("inner/Kid.scala", "package demo.inner\nclass Kid { final def area(): Int = 2 }\n"),
        ("Use.scala", "package demo.app\nimport demo.outer.Kid\nobject Use {\n  def run(): Int = {\n    import demo.inner.Kid\n    val k: Kid = new Kid()\n    k.area()\n  }\n}\n"),
    ]);
    let outer = refs_json(&scratch, &["demo.outer.Kid.area", "**/*.scala", "--callers"]);
    assert!(resolved_rows(&outer).is_empty(), "{outer}");
    let inner = refs_json(&scratch, &["demo.inner.Kid.area", "**/*.scala", "--callers"]);
    assert_eq!(resolved_rows(&inner), [resolved("Use.scala", "k.area", "7:7", "-")], "{inner}");
    let outgoing = refs_json(&scratch, &["run", "Use.scala", "--callees"]);
    let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.iter().map(|row| row["resolved_target"]["qualified_name"].as_str()).collect::<Vec<_>>(), [
        Some("inner/Kid.scala#demo.inner.Kid"),
        Some("inner/Kid.scala#demo.inner.Kid.area"),
    ], "{outgoing}");
}

#[test]
fn r6_f2_rust_refs_withhold_gated_constructor_call_and_trait_routes() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;\n"),
        ("src/outer.rs", r#"pub struct Kid { pub x: u8 }
impl Kid {
    pub fn make() -> Self { Self { x: 0 } }
    pub fn area(&self) -> u8 { self.x }
}
pub trait Shape {}
"#),
        ("src/inner.rs", r#"pub struct Kid { pub x: u16 }
impl Kid {
    pub fn make() -> Self { Self { x: 0 } }
    pub fn area(&self) -> u16 { self.x }
}
pub trait Shape {}
pub struct Pick;
"#),
        ("src/user.rs", r#"use crate::outer::{Kid, Shape};
use self::Local as Pick;
pub struct Local;
pub fn run() -> u8 {
    {
        #[cfg(any())] use crate::inner::*;
        let typed: Kid = Kid { x: 1 };
        let made = Kid::make();
        struct Holder;
        impl Shape for Holder {}
        impl crate::outer::Shape for Pick {}
        typed.area() + made.area()
    }
}
"#),
    ]);
    for target in ["Kid::area", "Kid::make", "Shape"] {
        let name = format!("src/inner.rs#{target}");
        let report = refs_json(&scratch, &["--no-cache", &name, "src/**"]);
        assert!(resolved_rows(&report).is_empty(), "{report}");
    }
    let callers = refs_json(&scratch, &["--no-cache", "src/inner.rs#Kid::area", "src/**", "--callers"]);
    assert!(resolved_rows(&callers).is_empty(), "{callers}");
    let outgoing = refs_json(&scratch, &["--no-cache", "run", "--callees", "src/**"]);
    let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.iter().map(|row| row["target"]["name"].as_str().unwrap()).collect::<Vec<_>>(), ["make", "area", "area"], "{outgoing}");
    assert!(calls.iter().all(|row| row.get("resolved_target").is_none()), "{outgoing}");
    let qualified = refs_json(&scratch, &["--no-cache", "src/outer.rs#Shape", "src/**"]);
    assert_eq!(resolved_rows(&qualified), [resolved("src/user.rs", "crate::outer::Shape", "11:28", "-")], "{qualified}");
}

#[test]
fn r6_f2_rust_conditional_local_occurrences_are_not_proven_callees() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/outer.rs", "pub fn action() {}\npub trait Shape {}\n"),
        ("src/lib.rs", r#"pub mod outer;
use crate::outer::{Shape, action};
pub fn run() {
    #[cfg(any())] fn action() {}
    #[cfg(any())] trait Shape {}
    struct Holder;
    impl Shape for Holder {}
    action();
}
pub fn control() {
    #[cfg(all())] fn lone() {}
    lone();
}
"#),
    ]);
    let list = |name| refs_json(&scratch, &["--no-cache", name, "--callees", "src/lib.rs"]);
    let run = list("run");
    let calls = run["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 1, "{run}");
    assert_eq!(calls[0]["target"]["name"], "action");
    assert_eq!(calls[0]["confidence"], "NameOnly");
    assert!(calls[0]["target"].get("id").is_none(), "{run}");
    assert!(calls[0].get("resolved_target").is_none(), "{run}");
    let control = list("control");
    let calls = control["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 1, "{control}");
    assert_eq!(calls[0]["target"]["name"], "lone");
    assert_eq!(calls[0]["confidence"], "Scoped");
    assert!(calls[0]["target"]["id"].is_string(), "{control}");
    for name in ["src/lib.rs#run::action", "src/lib.rs#run::Shape"] {
        let incoming = refs_json(&scratch, &["--no-cache", name, "src/lib.rs"]);
        assert!(incoming["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{incoming}");
        assert!(resolved_rows(&incoming).is_empty(), "{incoming}");
    }
    let callers = refs_json(&scratch, &["--no-cache", "src/lib.rs#run::action", "src/lib.rs", "--callers"]);
    assert!(callers["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{callers}");
    assert!(resolved_rows(&callers).is_empty(), "{callers}");
}

#[test]
fn review7_scope_rust_incoming_and_outgoing_share_the_binding_at_each_site() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod new; pub mod caller;"),
        ("src/old.rs", "pub struct Old { pub x: u8 }\nimpl Old { pub fn area(&self) -> u8 { self.x } }\n"),
        ("src/new.rs", "pub struct New { pub x: u8 }\nimpl New { pub fn area(&self) -> u8 { self.x } }\n"),
        ("src/caller.rs", r#"use crate::{new::New, old::Old};
pub fn convert(value: Old) -> u8 {
    let value: New = New { x: value.x + value.area() };
    value.x + value.area()
}
"#),
    ]);
    for flags in [&[][..], &["--callers"][..]] {
        for (name, site) in [("src/old.rs#Old::area", "3:47"), ("src/new.rs#New::area", "4:21")] {
            let mut args = vec![name, "src/**", "--no-cache"];
            args.extend_from_slice(flags);
            let report = refs_json(&scratch, &args);
            assert_eq!(resolved_rows(&report), [resolved("src/caller.rs", "value.area", site, "-")], "{report}");
        }
    }
    let report = refs_json(&scratch, &["convert", "src/**", "--callees", "--no-cache"]);
    let calls = report["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.iter().map(|row| row["resolved_target"]["qualified_name"].as_str()).collect::<Vec<_>>(), [
        Some("src/old.rs#Old::area"), Some("src/new.rs#New::area"),
    ], "{report}");
}

#[test]
fn review7_pointer_rust_refs_keep_foreign_fields_and_calls_out_of_package_proof() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod ext; pub mod user;"),
        ("src/old.rs", r#"pub struct Old { pub start: u8 }
impl Old { pub fn get_mut(&mut self) -> &mut Self { self } }
"#),
        ("src/ext.rs", "pub use std::ops::Range as Arc;"),
        ("src/user.rs", r#"use crate::{ext, old::Old};
use std::cell::RefCell as Box;
pub struct Holder { pub wrapped: ext::Arc<Old> }
pub fn first(value: &mut Box<Old>) -> u8 { value.get_mut().start }
pub fn control(value: &mut Old) -> u8 { value.get_mut().start }
pub fn range(value: &mut ext::Arc<Old>, new: Old) { value.start = new; }
pub fn chain(value: Holder) -> Old { value.wrapped.start }
pub fn local(a: ext::Arc<Old>) -> Old { let v: ext::Arc<Old> = a; v.start }
pub fn genuine(value: ::std::boxed::Box<Old>) -> u8 { value.start }
"#),
    ]);
    let field = ["src/old.rs#Old::start", "src/**"];
    let uncached = refs_json(&scratch, &[field[0], field[1], "--no-cache"]);
    let expected = [resolved("src/user.rs", "value.start", "9:61", "Read")];
    assert_eq!(resolved_rows(&uncached), expected, "{uncached}");
    for _ in 0..2 {
        let cached = refs_json(&scratch, &field);
        assert_eq!(resolved_rows(&cached), expected, "{cached}");
        assert_eq!(cached, uncached);
    }
    for flags in [&[][..], &["--callers"][..]] {
        let mut args = vec!["src/old.rs#Old::get_mut", "src/**", "--no-cache"];
        args.extend_from_slice(flags);
        let incoming = refs_json(&scratch, &args);
        assert_eq!(resolved_rows(&incoming), [resolved("src/user.rs", "value.get_mut", "5:47", "-")], "{incoming}");
    }
    for (function, expected) in [("first", None), ("control", Some("src/old.rs#Old::get_mut"))] {
        let report = refs_json(&scratch, &[function, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["resolved_target"]["qualified_name"].as_str(), expected, "{report}");
    }
}

#[test]
fn review8_dot_refs_require_an_earlier_receiver_check_in_both_directions() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod cursor; pub mod user;"),
        ("src/cursor.rs", r#"#[derive(Clone, Copy)]
pub struct Cursor;
macro_rules! pass { ($arg:expr) => { $arg }; }
impl Cursor {
    pub fn is_sorted(&self) -> u8 { 1 }
    pub fn boxed(self: Box<Self>) -> bool { self.is_sorted() }
    pub fn expanded(self: Box<Self>) -> bool { pass!(self.is_sorted()) }
    pub fn direct(&self) -> u8 { self.is_sorted() }
}
impl Iterator for Cursor {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
}
"#),
        ("src/user.rs", r#"use crate::cursor::Cursor;
pub fn boxed(value: Box<Cursor>) -> bool { value.is_sorted() }
pub fn direct(value: &Cursor) -> u8 { value.is_sorted() }
pub fn qualified(value: Box<Cursor>) -> u8 { Cursor::is_sorted(&value) }
"#),
    ]);
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/cursor.rs#Cursor::is_sorted", "src/**", "--no-cache"];
        args.extend(direction);
        let report = refs_json(&scratch, &args);
        assert_eq!(resolved_rows(&report), [
            resolved("src/cursor.rs", "self.is_sorted", "8:39", "-"),
            resolved("src/user.rs", "value.is_sorted", "3:45", "-"),
            resolved("src/user.rs", "Cursor::is_sorted", "4:54", "-"),
        ], "{report}");
        assert!(rows(&report, "occurrences").is_empty(), "{report}");
    }
    for (name, target) in [
        ("src/user.rs#boxed", None),
        ("src/user.rs#direct", Some("src/cursor.rs#Cursor::is_sorted")),
        ("src/user.rs#qualified", Some("src/cursor.rs#Cursor::is_sorted")),
    ] {
        let report = refs_json(&scratch, &[name, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["resolved_target"]["qualified_name"].as_str(), target, "{report}");
    }
}

#[test]
fn review8_outside_refs_keep_replaced_routes_out_of_package_proofs() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod bridge; pub mod user;"),
        ("src/old.rs", r#"pub fn min(a: u8, b: u8) -> u8 { if a < b { a } else { b } }
pub trait Display { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result; }
pub struct Range<T> { pub start: T, pub end: T }
"#),
        ("src/bridge.rs", "pub use crate::old::{Display, Range, min};"),
        ("src/user.rs", r#"use crate::bridge::{Display, Range, min};
pub fn call() -> u8 { min(1, 2) + crate::bridge::min(1, 2) }
pub struct Item;
impl Display for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "item") }
}
pub fn read(v: Range<u8>) -> u8 { v.start }
"#),
    ]);
    let expected = [
        ("src/old.rs#min", vec![resolved("src/user.rs", "min", "2:23", "-"), resolved("src/user.rs", "crate::bridge::min", "2:50", "-")]),
        ("src/old.rs#Display", vec![resolved("src/user.rs", "Display", "4:6", "-")]),
        ("src/old.rs#Range::start", vec![resolved("src/user.rs", "v.start", "7:37", "Read")]),
    ];
    for (name, rows) in &expected {
        let report = refs_json(&scratch, &["--no-cache", name, "src/**"]);
        assert_eq!(&resolved_rows(&report), rows, "{report}");
    }
    let outgoing = |expected| {
        let report = refs_json(&scratch, &["--no-cache", "src/user.rs#call", "--callees", "src/**"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.iter().map(|row| row["target"]["name"].as_str()).collect::<Vec<_>>(), [Some("min"), Some("min")], "{report}");
        assert!(calls.iter().all(|row| row["resolved_target"]["qualified_name"].as_str() == expected), "{report}");
    };
    outgoing(Some("src/old.rs#min"));

    std::fs::write(scratch.repo.path().join("src/bridge.rs"), "pub use std::{cmp::min, fmt::Display, ops::Range};").unwrap();
    for (name, _) in &expected {
        let report = refs_json(&scratch, &["--no-cache", name, "src/**"]);
        assert!(resolved_rows(&report).is_empty(), "{report}");
    }
    outgoing(None);
}

#[test]
fn review9_scope_refs_use_the_callers_module_in_both_directions() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;"),
        ("src/old.rs", r#"#[derive(Clone)]
pub struct Value;
impl Value {
    fn clone(&self) -> u8 { 1 }
    pub fn inner(&self) -> u8 { self.clone() }
    pub(super) fn open(&self) -> u8 { self.clone() }
}
"#),
        ("src/user.rs", r#"use crate::old::Value;
pub fn dot(v: &Value) -> Value { v.clone() }
pub fn path(v: &Value) -> Value { Value::clone(v) }
pub fn visible(v: &Value) -> u8 { v.open() }
"#),
    ]);
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/old.rs#Value::clone", "src/**", "--no-cache"];
        args.extend(direction);
        let report = refs_json(&scratch, &args);
        assert_eq!(resolved_rows(&report), [
            resolved("src/old.rs", "self.clone", "5:38", "-"),
            resolved("src/old.rs", "self.clone", "6:44", "-"),
        ], "{report}");
        assert!(rows(&report, "occurrences").is_empty(), "{report}");
    }
    for (name, target) in [
        ("src/user.rs#dot", None),
        ("src/user.rs#path", None),
        ("src/user.rs#visible", Some("src/old.rs#Value::open")),
    ] {
        let report = refs_json(&scratch, &[name, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["resolved_target"]["qualified_name"].as_str(), target, "{report}");
    }
}

#[test]
fn review9_scope_refs_exclude_unavailable_trait_impls_and_keep_macro_usages() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;"),
        ("src/old.rs", r#"#[derive(Clone)]
pub struct Value;
pub trait Local {
    fn clone(&self) -> u8;
    fn rank(&self) -> u8;
}
impl Local for Value {
    fn clone(&self) -> u8 { 1 }
    fn rank(&self) -> u8 { 2 }
}
"#),
        ("src/user.rs", r#"use crate::old::Value;
macro_rules! pass { ($arg:expr) => { $arg }; }
pub fn hidden(v: &Value) -> Value { pass!(Value::clone(v)) }
pub fn direct(v: &Value) -> u8 { use crate::old::Local as _; Value::rank(v) }
pub fn visible(v: &Value) -> u8 { use crate::old::Local as _; pass!(Value::rank(v)) }
"#),
    ]);
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/old.rs#Value::clone", "src/**", "--no-cache"];
        args.extend(direction);
        let hidden = refs_json(&scratch, &args);
        assert!(resolved_rows(&hidden).is_empty(), "{hidden}");
        args[0] = "src/old.rs#Value::rank";
        let visible = refs_json(&scratch, &args);
        let mut expected = vec![resolved("src/user.rs", "Value::rank", "4:69", "-")];
        if direction.is_none() {
            expected.push(resolved("src/user.rs", "Value::rank", "5:76", "-"));
        }
        assert_eq!(resolved_rows(&visible), expected, "{visible}");
    }
}

#[test]
fn review9_applicability_refs_resolve_only_the_written_instantiation() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;"),
        ("src/old.rs", r#"#[derive(Clone)]
pub struct Value<T>(pub T);
impl Value<u8> { pub fn clone(&self) -> u8 { self.0 } }
"#),
        ("src/user.rs", r#"use crate::old::Value;
pub fn wrong_dot(v: &Value<u16>) -> Value<u16> { v.clone() }
pub fn wrong_path(v: &Value<u16>) -> Value<u16> { Value::<u16>::clone(v) }
pub fn exact_dot(v: &Value<u8>) -> u8 { v.clone() }
pub fn exact_path(v: &Value<u8>) -> u8 { Value::<u8>::clone(v) }
"#),
    ]);
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/old.rs#Value::clone", "src/**", "--no-cache"];
        args.extend(direction);
        let report = refs_json(&scratch, &args);
        assert_eq!(resolved_rows(&report), [
            resolved("src/user.rs", "v.clone", "4:43", "-"),
            resolved("src/user.rs", "Value::<u8>::clone", "5:55", "-"),
        ], "{report}");
    }
    for (name, proven) in [("wrong_dot", false), ("wrong_path", false), ("exact_dot", true), ("exact_path", true)] {
        let selector = format!("src/user.rs#{name}");
        let report = refs_json(&scratch, &[&selector, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert!(calls[0]["target"]["id"].is_null(), "{report}");
        assert_eq!(calls[0]["resolved_target"]["qualified_name"].as_str(), proven.then_some("src/old.rs#Value::clone"), "{report}");
    }
}

#[test]
fn review9_applicability_does_not_use_the_wrong_lexical_self_target() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", r#"#[derive(Clone)]
pub struct Value<T>(pub T);
impl Value<u8> {
    pub fn clone(&self) -> u8 { self.0 }
    pub fn exact(&self) -> u8 { Self::clone(self) }
}
impl<T: Clone> Value<T> {
    pub fn generic(&self) -> Self { Self::clone(self) }
}
"#),
    ]);
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/lib.rs#Value::clone", "src/**", "--no-cache"];
        args.extend(direction);
        let report = refs_json(&scratch, &args);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["owner"]["name"], "exact", "{report}");
        assert!(resolved_rows(&report).is_empty(), "{report}");
    }
    let generic = refs_json(&scratch, &["src/lib.rs#Value::generic", "src/**", "--callees", "--no-cache"]);
    let calls = generic["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 1, "{generic}");
    assert_eq!(calls[0]["target"]["name"], "clone", "{generic}");
    assert!(calls[0]["target"]["id"].is_null(), "{generic}");
    assert!(calls[0]["resolved_target"].is_null(), "{generic}");
}

#[test]
fn review9_applicability_callees_use_distinct_impl_targets_with_the_same_name() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;"),
        ("src/old.rs", r#"pub struct Value<T: ?Sized>(pub T);
pub trait Pick { fn pick(&self) -> bool; }
impl Pick for Value<str> { fn pick(&self) -> bool { true } }
impl<T> Value<T> { pub fn pick(&self) -> u8 { 8 } }
"#),
        ("src/user.rs", r#"use crate::old::{Pick, Value};
pub fn alternate(v: &Value<str>) -> bool { v.pick() }
pub fn selected(v: &Value<u8>) -> u8 { v.pick() }
"#),
    ]);
    let mut ids = Vec::new();
    for (name, expected_line) in [("alternate", 3), ("selected", 4)] {
        let selector = format!("src/user.rs#{name}");
        let report = refs_json(&scratch, &[&selector, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["resolved_target"]["qualified_name"], "src/old.rs#Value::pick", "{report}");
        assert_eq!(calls[0]["resolved_target"]["span"]["start"]["line"], expected_line, "{report}");
        ids.push(calls[0]["resolved_target"]["id"].as_str().expect("resolved ID").to_owned());
    }
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn review9_prelude_refs_preserve_only_the_exact_inherent_receiver() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "#![no_implicit_prelude]\nextern crate core;\npub mod old; pub mod user;"),
        ("src/old.rs", r#"pub struct Value;
pub struct Output;
impl crate::core::convert::From<Value> for Output {
    fn from(_: Value) -> Self { Self }
}
impl Value { pub fn into(&self) -> u8 { 1 } }
"#),
        ("src/user.rs", r#"use crate::old::{Output, Value};
use crate::core::prelude::v1::*;
pub fn convert(v: Value) -> Output { v.into() }
pub fn exact(v: &Value) -> u8 { v.into() }
"#),
    ]);
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/old.rs#Value::into", "src/**", "--no-cache"];
        args.extend(direction);
        let report = refs_json(&scratch, &args);
        assert_eq!(resolved_rows(&report), [resolved("src/user.rs", "v.into", "4:35", "-")], "{report}");
    }
    for (name, target) in [("convert", None), ("exact", Some("src/old.rs#Value::into"))] {
        let selector = format!("src/user.rs#{name}");
        let report = refs_json(&scratch, &[&selector, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["target"]["name"], "into", "{report}");
        assert!(calls[0]["target"]["id"].is_null(), "{report}");
        assert_eq!(calls[0]["resolved_target"]["qualified_name"].as_str(), target, "{report}");
    }
}

#[test]
fn review9_macro_contextual_paths_are_usages_in_refs() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", "pub struct Value;\nimpl Value { pub fn default() -> Self { Self } }\n"),
        ("src/caller.rs", r#"use crate::old::Value;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn plain() -> Value { Value::default() }
pub fn named() -> Value { pass!(Value::default()) }
pub fn escaped() -> Value { pass!(Value::r#default()) }
"#),
    ]);
    let selector = "src/old.rs#Value::default";
    let incoming = refs_json(&scratch, &[selector, "src/**", "--no-cache"]);
    assert_eq!(resolved_rows(&incoming), [
        resolved("src/caller.rs", "Value::default", "3:34", "-"),
        resolved("src/caller.rs", "Value::default", "4:40", "-"),
        resolved("src/caller.rs", "Value::r#default", "5:42", "-"),
    ], "{incoming}");
    let callers = refs_json(&scratch, &[selector, "src/**", "--callers", "--no-cache"]);
    assert_eq!(resolved_rows(&callers), [resolved("src/caller.rs", "Value::default", "3:34", "-")], "{callers}");
    let outgoing = refs_json(&scratch, &["src/caller.rs#plain", "src/**", "--callees", "--no-cache"]);
    let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 1, "{outgoing}");
    assert_eq!(calls[0]["resolved_target"]["qualified_name"], selector, "{outgoing}");
    let outgoing_macro = refs_json(&scratch, &["src/caller.rs#named", "src/**", "--callees", "--no-cache"]);
    let calls = outgoing_macro["files"][0]["occurrences"].as_array().unwrap();
    assert!(calls.iter().all(|call| call["target"]["name"] != "default"), "{outgoing_macro}");
}

#[test]
fn review10_defaults_refs_share_instantiation_proof_in_every_direction() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;"),
        ("src/old.rs", r#"pub struct Packet<const N: usize = 16>;
pub trait Codec {
    fn decode(&self) -> u16 { 32 }
    fn build() -> Other { Other }
}
pub struct Other;
impl Codec for Packet<32> {}
impl Packet {
    pub fn decode(&self) -> u8 { 16 }
    pub fn build() -> Self { Self }
}
macro_rules! pass { ($e:expr) => { $e }; }
impl Packet<32> {
    fn wrong_self(&self) -> u16 { Self::decode(self) }
    fn wrong_macro(&self) -> u16 { pass!(Self::decode(self)) }
}
impl Packet<16> {
    fn exact_self(&self) -> u8 { Self::decode(self) }
}
"#),
        ("src/user.rs", r#"use crate::old::{Codec, Other, Packet};
pub fn wrong_dot(p: &Packet<32>) -> u16 { p.decode() }
pub fn wrong_path(p: &Packet<32>) -> u16 { Packet::<32>::decode(p) }
pub fn wrong_constructor() -> Other { Packet::<32>::build() }
pub fn exact_dot(p: &Packet) -> u8 { p.decode() }
pub fn exact_path(p: &Packet<16>) -> u8 { Packet::<16>::decode(p) }
"#),
    ]);
    let index = json_of(&scratch.stdout(&["--json-full", "symbols", "src/old.rs", "--no-cache"]));
    let lexical: Vec<_> = index["indexes"][0]["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["qualified_name"] == "Self::decode")
        .map(|site| (site["owner"]["name"].as_str().unwrap(), site["kind"].as_str().unwrap(), site["target"]["id"].is_null()))
        .collect();
    assert_eq!(lexical, [("wrong_self", "Call", true), ("wrong_macro", "Usage", true), ("exact_self", "Call", true)]);

    let mut seed = None;
    for direction in [None, Some("--callers")] {
        let mut args = vec!["src/old.rs#Packet::decode", "src/**"];
        args.extend(direction);
        args.push("--no-cache");
        let report = refs_json(&scratch, &args);
        args.pop();
        if direction.is_none() {
            assert_eq!(refs_json(&scratch, &args), report, "cold refs");
            assert_eq!(refs_json(&scratch, &args), report, "warm refs");
        }
        let local = report["files"][0]["occurrences"].as_array().unwrap();
        assert!(local.is_empty(), "{report}");
        assert_eq!(resolved_rows(&report), [
            resolved("src/old.rs", "Self::decode", "18:40", "-"),
            resolved("src/user.rs", "p.decode", "5:40", "-"),
            resolved("src/user.rs", "Packet::<16>::decode", "6:57", "-"),
        ], "{report}");
        seed = Some(report["declaration"]["id"].clone());
    }
    for (name, expected) in [
        ("wrong_dot", false), ("wrong_path", false), ("wrong_constructor", false),
        ("exact_dot", true), ("exact_path", true),
    ] {
        let selector = format!("src/user.rs#{name}");
        let report = refs_json(&scratch, &[&selector, "src/**", "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert!(calls[0]["target"]["id"].is_null(), "{report}");
        assert_eq!(calls[0]["resolved_target"]["id"], if expected { seed.clone().unwrap() } else { Value::Null }, "{report}");
    }
}

#[test]
fn review10_macro_argument_refs_keep_only_proven_sites_and_their_direction() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", r#"pub fn default() -> bool { true }
pub fn same(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default) if default()) }
"#),
        ("src/caller.rs", r#"use crate::old::default;
macro_rules! pass { ($e:expr) => { $e }; }
macro_rules! default { () => { false }; }
pub fn guarded(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default) if default()) }
pub fn anchored(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default) if crate::old::default()) }
pub fn bare() -> bool { pass!(default()) }
pub fn outside() -> bool { let default = || false; pass!(default()) }
pub fn ordinary(callback: Option<fn() -> bool>) -> bool { match callback { Some(default) => default(), None => false } }
pub fn nested() -> bool { pass!(default!()) }
pub fn plain() -> bool { default() }
"#),
    ]);
    let complete = json_of(&scratch.stdout(&["--json-full", "symbols", "src/**", "--no-cache"]));
    let guarded: Vec<_> = complete["indexes"].as_array().unwrap().iter()
        .filter_map(|file| file["occurrences"].as_array()).flatten()
        .filter(|site| site["target"]["name"] == "default"
            && matches!(site["owner"]["name"].as_str(), Some("same" | "guarded")))
        .map(|site| {
            assert!(site["target"]["id"].is_null(), "{site}");
            assert!(site["import_span"].is_null(), "{site}");
            assert_eq!(site["kind"], "Usage", "{site}");
            (site["owner"]["name"].as_str().unwrap(), site["confidence"].as_str().unwrap())
        }).collect();
    assert_eq!(guarded, [
        ("guarded", "NameOnly"), ("guarded", "NameOnly"),
        ("same", "NameOnly"), ("same", "NameOnly"),
    ]);
    let selector = "src/old.rs#default";
    let incoming = refs_json(&scratch, &[selector, "src/**", "--no-cache"]);
    let files = incoming["files"].as_array().unwrap();
    assert!(files.iter().all(|file| file["occurrences"].as_array().unwrap().is_empty()), "{incoming}");
    assert_eq!(resolved_rows(&incoming), [
        resolved("src/caller.rs", "crate::old::default", "5:107", "-"),
        resolved("src/caller.rs", "default", "6:31", "-"),
        resolved("src/caller.rs", "default", "10:26", "-"),
    ], "{incoming}");
    let callers = refs_json(&scratch, &[selector, "src/**", "--callers", "--no-cache"]);
    assert_eq!(resolved_rows(&callers), [
        resolved("src/caller.rs", "default", "10:26", "-"),
    ], "{callers}");
    for name in ["src/old.rs#same", "src/caller.rs#guarded", "src/caller.rs#anchored"] {
        let outgoing = refs_json(&scratch, &[name, "src/**", "--callees", "--no-cache"]);
        assert!(outgoing["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{outgoing}");
    }
}

#[test]
fn review10_edition_refs_keeps_legacy_methods_in_both_directions() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2018\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;"),
        ("src/old.rs", r#"pub struct Value;
pub struct Output;
impl std::convert::TryFrom<Value> for Output {
    type Error = ();
    fn try_from(_: Value) -> Result<Self, ()> { Ok(Self) }
}
impl Value { pub fn try_into(&self) -> u8 { 8 } }
"#),
        ("src/user.rs", r#"use crate::old::Value;
pub fn owned(v: Value) -> u8 { v.try_into() }
pub fn qualified(v: &Value) -> u8 { Value::try_into(v) }
"#),
    ]);
    let selector = "src/old.rs#Value::try_into";
    let incoming = refs_json(&scratch, &[selector, "src/**", "--no-cache"]);
    assert_eq!(resolved_rows(&incoming), [
        resolved("src/user.rs", "v.try_into", "2:34", "-"),
        resolved("src/user.rs", "Value::try_into", "3:44", "-"),
    ]);
    let callers = refs_json(&scratch, &[selector, "src/**", "--callers", "--no-cache"]);
    assert_eq!(resolved_rows(&callers), resolved_rows(&incoming));
    let outgoing = refs_json(&scratch, &["src/user.rs#owned", "src/**", "--callees", "--no-cache"]);
    let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 1, "{outgoing}");
    assert_eq!(calls[0]["resolved_target"]["id"], incoming["declaration"]["id"], "{outgoing}");
}

#[test]
fn review10_edition_refs_preserves_legacy_import_and_macro_targets() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n"),
        ("src/lib.rs", "#[path = \"old.rs\"] pub mod api; pub mod user;"),
        ("src/old.rs", "pub fn pick() -> u8 { 8 }\n"),
        ("src/user.rs", r#"mod api { pub fn pick() -> u16 { 16 } }
use api::pick;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn imported() -> u8 { pick() }
pub fn qualified() -> u8 { ::api::pick() }
pub fn in_macro() -> u8 { pass!(::api::pick()) }
pub fn relative() -> u16 { api::pick() }
"#),
    ]);
    let selector = "src/old.rs#pick";
    let args = [selector, "src/**"];
    let incoming = refs_json(&scratch, &[selector, "src/**", "--no-cache"]);
    assert_eq!(refs_json(&scratch, &args), incoming, "cold refs");
    assert_eq!(refs_json(&scratch, &args), incoming, "warm refs");
    assert_eq!(resolved_rows(&incoming), [
        resolved("src/user.rs", "pick", "4:27", "-"),
        resolved("src/user.rs", "::api::pick", "5:35", "-"),
        resolved("src/user.rs", "::api::pick", "6:40", "-"),
    ]);
    let route = &incoming["files"][1]["resolved"][0]["route"][0];
    assert_eq!(route["kind"], "import");
    assert_eq!(route["file"], "src/user.rs");
    assert_eq!(route["span"]["start"]["line"], 2);
    let callers = refs_json(&scratch, &[selector, "src/**", "--callers", "--no-cache"]);
    assert_eq!(resolved_rows(&callers), [
        resolved("src/user.rs", "pick", "4:27", "-"),
        resolved("src/user.rs", "::api::pick", "5:35", "-"),
    ]);
    let outgoing = refs_json(&scratch, &["src/user.rs#imported", "src/**", "--callees", "--no-cache"]);
    let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
    assert_eq!(calls.len(), 1, "{outgoing}");
    assert_eq!(calls[0]["resolved_target"]["id"], incoming["declaration"]["id"], "{outgoing}");
}

#[test]
fn cargo_target_override_controls_refs_directions_and_keeps_lexical_occurrences() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n\n[[bin]]\nname = \"probe\"\npath = \"tools/app.rs\"\nedition = \"2018\"\n"),
        ("src/lib.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/bin/probe.rs", "pub fn flat() -> u8 { demo::pick() }\nfn main() { flat(); }"),
        ("tools/app.rs", "pub fn real() -> u8 { demo::pick() }\nfn main() { real(); }"),
    ]);
    let seed = "src/lib.rs#pick";
    let incoming = refs_json(&scratch, &[seed, "--no-cache"]);
    let callers = refs_json(&scratch, &[seed, "--callers", "--no-cache"]);
    for report in [&incoming, &callers] {
        assert_eq!(resolved_rows(report), [resolved("tools/app.rs", "demo::pick", "1:29", "-")]);
        assert_eq!(report["files"][1]["resolved"][0]["owner"]["qualified_name"], "tools/app.rs#real");
    }
    let outgoing = [("tools/app.rs#real", true), ("src/bin/probe.rs#flat", false)].map(|(owner, mounted)| {
        let report = refs_json(&scratch, &[owner, "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), 1, "{report}");
        assert_eq!(calls[0]["target"]["qualified_name"], "demo::pick");
        assert!(calls[0]["target"]["id"].is_null());
        if mounted {
            assert_eq!(calls[0]["resolved_target"]["id"], incoming["declaration"]["id"], "{report}");
        } else {
            assert!(calls[0]["resolved_target"].is_null(), "{report}");
        }
        calls[0]["target"].clone()
    });
    let index = json_of(&scratch.stdout(&["--json-full", "symbols", "src/bin/probe.rs", "--no-cache"]));
    let [file] = index["indexes"].as_array().unwrap().as_slice() else { panic!("{index}") };
    let sites: Vec<_> = file["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["qualified_name"] == "demo::pick")
        .collect();
    assert_eq!(sites.len(), 1, "{index}");
    assert_eq!(sites[0]["owner"]["name"], "flat");
    assert_eq!(sites[0]["target"], outgoing[1]);
    assert_eq!(outgoing[0], outgoing[1]);
    assert!(file["symbols"].as_array().unwrap().iter().any(|symbol| symbol["identity"]["qualified_name"] == "src/bin/probe.rs#flat"), "{index}");
}

#[test]
fn shared_module_refs_keep_the_written_call_without_a_package_target() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod right;\npub mod left;\n"),
        ("src/left.rs", "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 8 }\n"),
        ("src/right.rs", "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 9 }\n"),
        ("src/shared.rs", "pub fn run() -> u8 { super::pick() }\n"),
    ]);
    for root in ["pub mod right;\npub mod left;\n", "pub mod left;\npub mod right;\n"] {
        std::fs::write(scratch.repo.path().join("src/lib.rs"), root).unwrap();
        let incoming = refs_json(&scratch, &["src/left.rs#pick", "--no-cache"]);
        let callers = refs_json(&scratch, &["src/left.rs#pick", "--callers", "--no-cache"]);
        assert!(resolved_rows(&incoming).is_empty(), "{incoming}");
        assert!(resolved_rows(&callers).is_empty(), "{callers}");

        let outgoing = refs_json(&scratch, &["src/shared.rs#run", "--callees", "--no-cache"]);
        let [call] = outgoing["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{outgoing}") };
        assert_eq!(call["kind"], "Call");
        assert_eq!(call["target"]["qualified_name"], "super::pick");
        assert!(call["target"]["id"].is_null());
        assert!(call["resolved_target"].is_null(), "{outgoing}");

        let symbols = json_of(&scratch.stdout(&["--json-full", "symbols", "--file", "src/shared.rs", "--no-cache"]));
        let [file] = symbols["indexes"].as_array().unwrap().as_slice() else { panic!("{symbols}") };
        let sites: Vec<_> = file["occurrences"].as_array().unwrap().iter()
            .filter(|site| site["target"]["qualified_name"] == "super::pick")
            .collect();
        let [site] = sites.as_slice() else { panic!("{symbols}") };
        assert_eq!(site["target"], call["target"]);
        assert_eq!(site["span"], call["span"]);
        assert_eq!(site["owner"]["name"], "run");
    }
}

#[test]
fn inline_path_refs_bind_only_to_the_selected_source_in_both_directions() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "#[path = \"wiring\"] pub mod scope { pub mod inner; }\npub mod entry;"),
        ("src/wiring/inner.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/scope/inner.rs", "pub fn pick() -> u8 { 7 }"),
        ("src/entry.rs", "use crate::scope::inner::pick as chosen;\n\
            pub fn direct() -> u8 { crate::scope::inner::pick() }\n\
            pub fn alias() -> u8 { chosen() }"),
    ]);
    let selected = "src/wiring/inner.rs#pick";
    let stale = "src/scope/inner.rs#pick";
    let expected = [
        ("src/entry.rs".into(), "crate::scope::inner::pick".into(), "2:46".into(), "-".into()),
        ("src/entry.rs".into(), "chosen".into(), "3:24".into(), "-".into()),
    ];
    for settings in [&["--no-cache"][..], &["--no-cache", "--callers"][..]] {
        let incoming = |target| refs_json(&scratch, &[&[target], settings].concat());
        assert_eq!(resolved_rows(&incoming(selected)), expected);
        assert!(resolved_rows(&incoming(stale)).is_empty());
    }

    let outgoing = refs_json(&scratch, &["src/entry.rs#direct", "--callees", "--no-cache"]);
    let [call] = outgoing["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{outgoing}") };
    assert_eq!(call["kind"], "Call");
    assert_eq!(call["target"]["qualified_name"], "crate::scope::inner::pick");
    assert_eq!(call["resolved_target"]["file"], "src/wiring/inner.rs");
    assert_eq!(call["resolved_target"]["qualified_name"], selected);
    let declarations = json_of(&scratch.stdout(&["--json-full", "symbols", "--file", "src/wiring/inner.rs", "--no-cache"]));
    let [declaration] = declarations["indexes"][0]["symbols"].as_array().unwrap().as_slice() else { panic!("{declarations}") };
    assert_eq!(call["resolved_target"]["id"], declaration["id"]);
    assert!(!call["resolved_target"]["id"].is_null());

    let index = json_of(&scratch.stdout(&["--json-full", "symbols", "--file", "src/entry.rs", "--no-cache"]));
    let sites: Vec<_> = index["indexes"][0]["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["qualified_name"] == "crate::scope::inner::pick")
        .collect();
    let [site] = sites.as_slice() else { panic!("{index}") };
    assert_eq!(site["target"], call["target"]);
    assert_eq!(site["span"], call["span"]);
    assert_eq!(site["owner"]["name"], "direct");
    assert!(site["target"]["id"].is_null());
}

#[test]
fn impl_availability_keeps_incoming_and_outgoing_refs_consistent() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", "pub mod entry;
#[cfg(feature = \"alt\")] mod gated;
pub struct Value;
pub trait Fallback { fn pick(&self) -> u8; }
impl Fallback for Value { fn pick(&self) -> u8 { 1 } }
"),
        ("src/gated.rs", "impl crate::Value { pub fn pick(&self) -> u8 { 2 } }"),
        ("src/entry.rs", "use crate::{Fallback, Value};
pub fn dot(v: &Value) -> u8 { v.pick() }
impl Value { pub fn from_self(&self) -> u8 { self.pick() + Self::pick(self) } }
"),
    ]);
    let target = "src/gated.rs#Value::pick";
    for args in [vec![target, "--no-cache"], vec![target, "--callers", "--no-cache"]] {
        let incoming = refs_json(&scratch, &args);
        assert!(resolved_rows(&incoming).is_empty(), "{incoming}");
        assert!(incoming["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{incoming}");
    }
    for (owner, expected) in [
        ("src/entry.rs#dot", &[("v.pick", 2, 33)][..]),
        ("src/entry.rs#Value::from_self", &[("self.pick", 3, 51), ("Self::pick", 3, 66)][..]),
    ] {
        let outgoing = refs_json(&scratch, &[owner, "--callees", "--no-cache"]);
        let calls = outgoing["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), expected.len(), "{outgoing}");
        for (call, &(written, line, column)) in calls.iter().zip(expected) {
            assert_eq!(call["kind"], "Call");
            assert_eq!(call["target"]["qualified_name"], written);
            assert_eq!(call["span"]["start"], serde_json::json!({"line": line, "column": column}));
            assert!(call["target"]["id"].is_null());
            assert!(call["resolved_target"].is_null(), "{call}");
        }
    }

    std::fs::write(scratch.repo.path().join("src/lib.rs"), "pub mod entry;
mod gated;
pub struct Value;
pub trait Fallback { fn pick(&self) -> u8; }
impl Fallback for Value { fn pick(&self) -> u8 { 1 } }
").unwrap();
    let control = refs_json(&scratch, &["src/entry.rs#dot", "--callees", "--no-cache"]);
    let [call] = control["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{control}") };
    assert_eq!(call["resolved_target"]["qualified_name"], target);
    assert!(!call["resolved_target"]["id"].is_null());
}

#[test]
fn impl_availability_keeps_same_file_call_sites_without_target_ids() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", "pub struct Value;
pub trait Fallback { fn pick(&self) -> u8; }
impl Fallback for Value { fn pick(&self) -> u8 { 1 } }
#[cfg(feature = \"alt\")] mod gated {
    impl crate::Value { pub fn pick(&self) -> u8 { 2 } }
}
pub fn dot(v: &Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
impl Value { pub fn from_self(&self) -> u8 { self.pick() + Self::pick(self) } }
"),
    ]);
    for (owner, expected) in [
        ("src/lib.rs#dot", &[("v.pick", 7, 33)][..]),
        ("src/lib.rs#qualified", &[("Value::pick", 8, 44)][..]),
        ("src/lib.rs#Value::from_self", &[("self.pick", 9, 51), ("Self::pick", 9, 66)][..]),
    ] {
        let report = refs_json(&scratch, &[owner, "--callees", "--no-cache"]);
        let calls = report["files"][0]["occurrences"].as_array().unwrap();
        assert_eq!(calls.len(), expected.len(), "{report}");
        for (call, &(written, line, column)) in calls.iter().zip(expected) {
            assert_eq!(call["kind"], "Call");
            assert_eq!(call["target"]["qualified_name"], written);
            assert_eq!(call["span"]["start"], serde_json::json!({"line": line, "column": column}));
            assert!(call["target"]["id"].is_null());
            assert!(call["resolved_target"].is_null(), "{call}");
        }
    }
}

const IMPL_SELF_ALIAS_REF_TYPES: &str = r#"pub struct Inner;
impl Inner { pub fn measure(&self) -> u8 { 1 } }
pub struct Other;
impl Other { pub fn measure(&self) -> u8 { 2 } }
pub struct Target { pub datum: u8, pub inner: Other }
impl Target { pub fn pick(&self) -> u8 { 3 } }
pub struct Wrapper {
    pub target: Target,
    #[cfg(feature = "alt")]
    pub datum: u8,
    #[cfg(feature = "alt")]
    pub inner: Inner,
}
type Access = Wrapper;
impl core::ops::Deref for Access {
    type Target = Target;
    fn deref(&self) -> &Self::Target { &self.target }
}
impl core::ops::DerefMut for Access {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.target }
}
"#;
const IMPL_SELF_ALIAS_REF_SITES: &str = "pub fn dot(v: &Wrapper) -> u8 { v.pick() }
impl Wrapper { pub fn own(&self) -> u8 { self.pick() } }
pub fn chained(v: &Wrapper) -> u8 { v.inner.measure() }
pub fn read(v: &Wrapper) -> u8 { v.datum }
pub fn write(v: &mut Wrapper) { v.datum += 1 }
";

fn impl_self_alias_refs_fixture() -> Scratch {
    Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", &format!("pub mod entry;\n#[cfg(feature = \"alt\")] mod gated;\n{IMPL_SELF_ALIAS_REF_TYPES}")),
        ("src/gated.rs", "impl crate::Wrapper { pub fn pick(&self) -> u8 { 4 } }"),
        ("src/entry.rs", &format!("use crate::Wrapper;\n{IMPL_SELF_ALIAS_REF_SITES}")),
    ])
}

#[test]
fn impl_self_alias_keeps_incoming_refs_and_callers_unproven() {
    let scratch = impl_self_alias_refs_fixture();
    let method = "src/gated.rs#Wrapper::pick";
    for args in [
        &[method, "--no-cache"][..],
        &[method, "--callers", "--no-cache"],
        &["src/lib.rs#Wrapper::datum", "--no-cache"],
    ] {
        let report = refs_json(&scratch, args);
        assert!(resolved_rows(&report).is_empty(), "{report}");
        assert!(report["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{report}");
    }
}

#[test]
fn impl_self_alias_keeps_outgoing_callee_sites_without_package_ids() {
    let scratch = impl_self_alias_refs_fixture();
    for (owner, written, line, column) in [
        ("src/entry.rs#dot", "v.pick", 2, 35),
        ("src/entry.rs#Wrapper::own", "self.pick", 3, 47),
        ("src/entry.rs#chained", "v.inner.measure", 4, 45),
    ] {
        let report = refs_json(&scratch, &[owner, "--callees", "--no-cache"]);
        let [call] = report["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{report}") };
        assert_eq!(call["kind"], "Call");
        assert_eq!(call["target"]["qualified_name"], written);
        assert_eq!(call["span"]["start"], serde_json::json!({"line": line, "column": column}));
        assert!(call["target"]["id"].is_null(), "{call}");
        assert!(call["resolved_target"].is_null(), "{call}");
    }
}

#[test]
fn impl_self_alias_limits_same_file_refs_without_changing_written_index_sites() {
    let root = format!("{IMPL_SELF_ALIAS_REF_TYPES}#[cfg(feature = \"alt\")]
impl Wrapper {{ pub fn pick(&self) -> u8 {{ 4 }} }}
{IMPL_SELF_ALIAS_REF_SITES}");
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", &root),
    ]);
    let outgoing = refs_json(&scratch, &["src/lib.rs#dot", "--callees", "--no-cache"]);
    let [call] = outgoing["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{outgoing}") };
    assert_eq!(call["target"]["qualified_name"], "v.pick");
    assert_eq!(call["span"]["start"], serde_json::json!({"line": 24, "column": 35}));
    assert!(call["target"]["id"].is_null(), "{call}");
    assert!(call["resolved_target"].is_null(), "{call}");

    let index = json_of(&scratch.stdout(&["--json-full", "symbols", "--file", "src/lib.rs", "--no-cache"]));
    let sites: Vec<_> = index["indexes"][0]["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["qualified_name"] == "v.pick")
        .collect();
    let [site] = sites.as_slice() else { panic!("{index}") };
    assert_eq!(site["target"], call["target"]);
    assert_eq!(site["span"], call["span"]);
    assert_eq!(site["owner"]["name"], "dot");
    assert_eq!(indexed_field_uses(&index, "datum"), [
        (triple("27:36", "Read", "v")),
        (triple("28:35", "Write", "v")),
    ]);
    for site in index["indexes"][0]["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["name"] == "datum" && !site["field_use"].is_null())
    {
        assert!(site["target"]["id"].is_null(), "{site}");
    }
}

#[test]
fn impl_self_alias_keeps_qualified_callers_outside_the_gate_unproven() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", r#"pub struct Wrapper;
type Alias = Wrapper;
#[cfg(feature = "alt")]
impl Wrapper {
    pub fn pick(&self) -> u8 { 1 }
    pub fn inside(&self) -> u8 { Self::pick(self) }
}
#[cfg(not(feature = "alt"))]
impl Alias { pub fn pick(&self) -> u8 { 2 } }
pub fn outside(v: &Wrapper) -> u8 { Wrapper::pick(v) }
"#),
    ]);
    let outgoing = refs_json(&scratch, &["src/lib.rs#outside", "--callees", "--no-cache"]);
    let [call] = outgoing["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{outgoing}") };
    assert_eq!(call["kind"], "Call");
    assert_eq!(call["target"]["qualified_name"], "Wrapper::pick");
    assert_eq!(call["span"]["start"], serde_json::json!({"line": 10, "column": 46}));
    assert!(call["target"]["id"].is_null(), "{call}");
    assert!(call["resolved_target"].is_null(), "{call}");

    let incoming = refs_json(&scratch, &["src/lib.rs#Wrapper::pick", "--callers", "--no-cache"]);
    let [call] = incoming["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{incoming}") };
    assert_eq!(call["target"]["qualified_name"], "Self::pick");
    assert_eq!(call["span"]["start"], serde_json::json!({"line": 6, "column": 40}));
    assert!(!call["target"]["id"].is_null(), "{call}");
    assert!(resolved_rows(&incoming).is_empty(), "{incoming}");
}

#[test]
fn impl_self_alias_keeps_the_written_constructor_call_without_its_ambiguous_target() {
    let scratch = Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n[features]\nalt = []\n"),
        ("src/lib.rs", r#"pub mod entry;
pub struct Wrapper { pub datum: u8 }
pub struct Built { pub datum: u8 }
pub trait Makes { fn make() -> Self; }
impl Makes for Wrapper { fn make() -> Self { Self { datum: 11 } } }
type Alias = Wrapper;
#[cfg(feature = "alt")]
impl Alias { pub fn make() -> Built { Built { datum: 21 } } }
"#),
        ("src/entry.rs", "use crate::{Makes, Wrapper};\npub fn read() -> u8 { let v = Wrapper::make(); v.datum }"),
    ]);
    let report = refs_json(&scratch, &["src/entry.rs#read", "--callees", "--no-cache"]);
    let [call] = report["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{report}") };
    assert_eq!(call["kind"], "Call");
    assert_eq!(call["target"]["qualified_name"], "Wrapper::make");
    assert_eq!(call["span"]["start"], serde_json::json!({"line": 2, "column": 40}));
    assert!(call["target"]["id"].is_null(), "{call}");
    assert!(call["resolved_target"].is_null(), "{call}");
}

fn earlier_same_trait_refs_fixture() -> Scratch {
    Scratch::new(&[
        ("Cargo.toml", r#"[package]
name = "demo"
edition = "2021"
"#),
        ("src/lib.rs", "mod other;
pub mod entry;
pub struct Value;
pub trait Picks { fn pick(&self) -> u8 { 2 } }
impl Picks for Value { fn pick(&self) -> u8 { 1 } }
pub struct Cursor;
impl Iterator for Cursor {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
    fn count(self) -> usize { 1 }
}
pub fn same(v: &&Value) -> u8 { v.pick() }
"),
        ("src/other.rs", "use crate::{Cursor, Picks, Value};
type Alias<'a> = &'a Value;
impl Picks for Alias<'_> { fn pick(&self) -> u8 { 3 } }
type Iter<'a> = &'a Cursor;
impl Iterator for Iter<'_> {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
}
"),
        ("src/entry.rs", "use crate::{Cursor, Picks, Value};
pub fn dot(v: &&Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn count(v: &Cursor) -> usize { v.count() }
pub fn qualified_count(v: Cursor) -> usize { Cursor::count(v) }
"),
        ("src/main.rs", "use demo::{Picks, Value};
fn dot(v: &&Value) -> u8 { v.pick() }
fn main() {}
"),
    ])
}

#[test]
fn earlier_same_trait_incoming_refs_and_callers_keep_only_the_qualified_proof() {
    let scratch = earlier_same_trait_refs_fixture();
    for (seed, written, position) in [
        ("src/lib.rs#Value::pick", "Value::pick", "3:44"),
        ("src/lib.rs#Cursor::count", "Cursor::count", "5:54"),
    ] {
        for direction in [&[][..], &["--callers"][..]] {
            let report = refs_json(&scratch, &[&[seed, "src/**", "--no-cache"][..], direction].concat());
            assert_eq!(resolved_rows(&report), [("src/entry.rs".into(), written.into(), position.into(), "-".into())], "{report}");
            assert!(report["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{report}");
        }
    }
}

#[test]
fn earlier_same_trait_outgoing_callees_keep_the_call_without_target_ids() {
    let scratch = earlier_same_trait_refs_fixture();
    for (owner, written, line, column) in [
        ("src/entry.rs#dot", "v.pick", 2, 34),
        ("src/entry.rs#count", "v.count", 4, 39),
        ("src/lib.rs#same", "v.pick", 12, 35),
        ("src/main.rs#dot", "v.pick", 2, 30),
    ] {
        let report = refs_json(&scratch, &[owner, "--callees", "--no-cache"]);
        let [call] = report["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{report}") };
        assert_eq!(call["kind"], "Call");
        assert_eq!(call["target"]["qualified_name"], written);
        assert_eq!(call["span"]["start"], serde_json::json!({"line": line, "column": column}));
        assert!(call["target"]["id"].is_null(), "{call}");
        assert!(call["resolved_target"].is_null(), "{call}");
    }
}

#[test]
fn earlier_same_trait_complete_index_retains_the_written_call() {
    let scratch = earlier_same_trait_refs_fixture();
    let index = json_of(&scratch.stdout(&["--json-full", "symbols", "--file", "src/entry.rs", "--no-cache"]));
    let dot_sites: Vec<_> = index["indexes"][0]["occurrences"].as_array().unwrap().iter()
        .filter(|site| matches!(site["target"]["qualified_name"].as_str(), Some("v.pick" | "v.count")))
        .collect();
    let [dot, count] = dot_sites.as_slice() else { panic!("{index}") };
    for (site, owner, written, line, column) in [
        (dot, "dot", "v.pick", 2, 34),
        (count, "count", "v.count", 4, 39),
    ] {
        assert_eq!(site["kind"], "Call");
        assert_eq!(site["owner"]["name"], owner);
        assert_eq!(site["target"]["qualified_name"], written);
        assert!(site["target"]["id"].is_null(), "{site}");
        assert_eq!(site["span"]["start"], serde_json::json!({"line": line, "column": column}));
    }
}

fn standard_iterator_refs_fixture() -> Scratch {
    Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod entry;
pub struct Value;
impl Iterator for Value {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
    fn count(self) -> usize { 1 }
}
pub fn same(v: Box<Value>) -> usize { v.count() }
"),
        ("src/entry.rs", "use crate::Value;
pub fn dot(v: &mut Value) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
"),
    ])
}

#[test]
fn standard_iterator_incoming_refs_and_callers_keep_the_qualified_proof() {
    let scratch = standard_iterator_refs_fixture();
    for direction in [&[][..], &["--callers"][..]] {
        let report = refs_json(&scratch, &[&["src/lib.rs#Value::count", "src/**", "--no-cache"][..], direction].concat());
        assert_eq!(resolved_rows(&report), [("src/entry.rs".into(), "Value::count".into(), "3:46".into(), "-".into())], "{report}");
        assert!(report["files"][0]["occurrences"].as_array().unwrap().is_empty(), "{report}");
    }
}

#[test]
fn standard_iterator_outgoing_calls_and_file_index_keep_the_written_evidence() {
    let scratch = standard_iterator_refs_fixture();
    for (owner, written, line, column, resolved) in [
        ("src/entry.rs#dot", "v.count", 2, 40, None),
        ("src/lib.rs#same", "v.count", 8, 41, None),
        ("src/entry.rs#qualified", "Value::count", 3, 46, Some("src/lib.rs#Value::count")),
    ] {
        let report = refs_json(&scratch, &[owner, "--callees", "--no-cache"]);
        let [call] = report["files"][0]["occurrences"].as_array().unwrap().as_slice() else { panic!("{report}") };
        assert_eq!(call["kind"], "Call");
        assert_eq!(call["target"]["qualified_name"], written);
        assert_eq!(call["span"]["start"], serde_json::json!({"line": line, "column": column}));
        assert_eq!(call["resolved_target"]["qualified_name"].as_str(), resolved, "{call}");
        if resolved.is_none() {
            assert!(call["target"]["id"].is_null(), "{call}");
            assert!(call["resolved_target"].is_null(), "{call}");
        } else {
            assert!(call["resolved_target"]["id"].is_string(), "{call}");
        }
    }

    let index = json_of(&scratch.stdout(&["--json-full", "symbols", "--file", "src/entry.rs", "--no-cache"]));
    let dots: Vec<_> = index["indexes"][0]["occurrences"].as_array().unwrap().iter()
        .filter(|site| site["target"]["qualified_name"] == "v.count")
        .collect();
    let [dot] = dots.as_slice() else { panic!("{index}") };
    assert_eq!(dot["kind"], "Call");
    assert_eq!(dot["owner"]["name"], "dot");
    assert!(dot["target"]["id"].is_null(), "{dot}");
    assert_eq!(dot["span"]["start"], serde_json::json!({"line": 2, "column": 40}));
}

/// A Rust package with a module-level test, a `#[cfg(test)]` helper, an
/// ordinary caller, a typed method call inside the test, and a test in
/// another file.
fn test_owner_scratch() -> Scratch {
    Scratch::new(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        (
            "src/lib.rs",
            "mod it;\n\
pub fn helper() -> u32 { 1 }\n\
pub struct Counter;\n\
impl Counter { pub fn bump(&self) -> u32 { 1 } }\n\
pub fn user() -> u32 { helper() }\n\
#[cfg(test)]\n\
fn fixture() -> u32 { helper() }\n\
#[test]\n\
fn local() { helper(); let counter: Counter = Counter; counter.bump(); }\n",
        ),
        ("src/it.rs", "use crate::helper;\n#[test]\nfn external() { helper(); }\n"),
    ])
}

/// An owner's `(name, is_test, is_runnable_test)`; a missing flag reads `None`.
fn owner_flags(owner: &Value) -> (String, Option<bool>, Option<bool>) {
    (
        owner["name"].as_str().expect("owner name").to_string(),
        owner["is_test"].as_bool(),
        owner["is_runnable_test"].as_bool(),
    )
}

fn flags(name: &str, is_test: bool, is_runnable_test: bool) -> (String, Option<bool>, Option<bool>) {
    (name.to_string(), Some(is_test), Some(is_runnable_test))
}

/// Every serialized owner carries the record's computed test flags: a
/// module-level `#[test]` is a runnable test, a `#[cfg(test)]` helper is
/// test-only but not runnable, an ordinary caller is neither, in the declaring
/// file's occurrences and coverage, another file's resolved rows, with
/// `--callers` as by default.
#[test]
fn reference_owners_carry_the_test_flags() {
    let scratch = test_owner_scratch();
    for direction in [&[][..], &["--callers"][..]] {
        let json = refs_json(&scratch, &[&["helper", "src/lib.rs"][..], direction].concat());
        let own = &json["files"][0];
        let mut local: Vec<_> = own["occurrences"].as_array().expect("occurrences").iter().map(|row| owner_flags(&row["owner"])).collect();
        local.sort();
        assert_eq!(local, [flags("fixture", true, false), flags("local", true, true), flags("user", false, false)], "{direction:?}: {json}");
        let coverage = own["coverage"].as_array().expect("coverage");
        let region = coverage.iter().find(|region| region["owner"]["name"] == "local").expect("local's region");
        assert_eq!(owner_flags(&region["owner"]), flags("local", true, true), "{direction:?}: {json}");

        let other = &json["files"][1];
        assert_eq!(other["file"], "src/it.rs", "{direction:?}: {json}");
        let resolved: Vec<_> = other["resolved"].as_array().expect("resolved").iter().map(|row| owner_flags(&row["owner"])).collect();
        assert_eq!(resolved, [flags("external", true, true)], "{direction:?}: {json}");
    }
}

/// A test's own declaration reports its computed flags, its callees and its
/// coverage region are owned by a runnable test, and a typed method call it
/// makes in the declaring file, a resolved row there, keeps the same owner
/// facts.
#[test]
fn a_tests_declaration_callees_and_own_file_resolved_rows_carry_the_test_flags() {
    let scratch = test_owner_scratch();
    let callees = refs_json(&scratch, &["local", "src/lib.rs", "--callees"]);
    let visibility = &callees["declaration"]["visibility"];
    assert_eq!((visibility["is_test"].as_bool(), visibility["is_runnable_test"].as_bool()), (Some(true), Some(true)), "{callees}");
    let calls = callees["files"][0]["occurrences"].as_array().expect("occurrences");
    assert!(!calls.is_empty(), "{callees}");
    for call in calls {
        assert_eq!(owner_flags(&call["owner"]), flags("local", true, true), "{callees}");
    }
    let id = declaration_id(&callees);
    let region = callees["files"][0]["coverage"].as_array().expect("coverage").iter().find(|region| region["owner"]["id"] == id.as_str()).cloned();
    assert_eq!(region.as_ref().map(|region| owner_flags(&region["owner"])), Some(flags("local", true, true)), "{callees}");

    let bump = refs_json(&scratch, &["bump", "src/lib.rs"]);
    let resolved: Vec<_> = bump["files"][0]["resolved"].as_array().expect("resolved").iter().map(|row| owner_flags(&row["owner"])).collect();
    assert_eq!(resolved, [flags("local", true, true)], "{bump}");
}
