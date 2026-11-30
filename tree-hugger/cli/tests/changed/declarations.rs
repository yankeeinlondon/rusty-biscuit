//! `--changed` on the declaration commands: only the declarations that were
//! added or modified against the base, with change metadata in `--json` and
//! `--jsonl`, parent context in `classes` and outlines, and the comparison's
//! file errors in the partial report.

use serde_json::Value;

use crate::{Repo, files_and_names, json_of};

/// `(name, kind, classes)` of every `changes_by_id` entry of a `--json`
/// declaration report, in record order.
fn changes(report: &Value) -> Vec<(String, String, Vec<String>)> {
    let mut found = Vec::new();
    for file in report["files"].as_array().expect("files") {
        let by_id = &file["changes_by_id"];
        let members = file["members"].as_object().into_iter().flat_map(|members| members.values());
        let records = file["symbols"]
            .as_array()
            .expect("symbols")
            .iter()
            .chain(members.flat_map(|list| list.as_array().expect("members").iter()));
        for record in records {
            let id = record["id"].as_str().expect("id");
            if let Some(change) = by_id.get(id) {
                let classes = change["classes"].as_array().expect("classes");
                found.push((
                    record["identity"]["name"].as_str().expect("name").to_string(),
                    change["kind"].as_str().expect("kind").to_string(),
                    classes.iter().map(|class| class.as_str().expect("class").to_string()).collect(),
                ));
            }
        }
    }
    found
}

const SHAPES: &str = "\
/// A point.
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn norm(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn scale(&self, by: f64) -> Point {
        Point { x: self.x * by, y: self.y * by }
    }
}
";

#[test]
fn a_method_edit_selects_the_method_alone_with_its_metadata() {
    let repo = Repo::committed(&[("shapes.rs", SHAPES), ("clean.rs", "fn clean() {}\n")]);
    repo.write("shapes.rs", &SHAPES.replace("self.y * by }", "self.y * by * 1.0 }"));

    let report = repo.json(&["--json", "functions", "--changed"]);
    assert_eq!(files_and_names(&report), [("shapes.rs".to_string(), vec!["scale".to_string()])]);
    assert_eq!(changes(&report), [("scale".to_string(), "modified".to_string(), vec!["body".to_string()])]);
    let file = &report["files"][0];
    let id = file["symbols"][0]["id"].as_str().unwrap();
    let change = &file["changes_by_id"][id];
    assert_eq!(change["current"]["path"], "shapes.rs");
    assert_eq!(change["current"]["id"], id);
    assert_eq!(change["base"]["path"], "shapes.rs");
    assert_eq!(change["current"]["span"]["start"]["line"], 12);
    assert_eq!(report["errors"].as_array().map(Vec::len), Some(0));

    // The record itself carries no comparison data.
    assert!(file["symbols"][0].get("change").is_none());
}

#[test]
fn added_and_signature_changes_are_selected_and_formatting_is_not() {
    let repo = Repo::committed(&[("shapes.rs", SHAPES)]);
    let edited = SHAPES
        // Signature: a new parameter.
        .replace("pub fn scale(&self, by: f64)", "pub fn scale(&self, by: f64, _again: bool)")
        // Formatting only: layout and an ordinary comment.
        .replace("pub fn norm(&self) -> f64 {", "pub fn norm(&self) -> f64 { // length")
        // Field type: a member signature change.
        .replace("pub y: f64,", "pub y: f32,");
    repo.write("shapes.rs", &format!("{edited}\npub fn origin() -> Point {{ Point {{ x: 0.0, y: 0.0 }} }}\n"));

    let report = repo.json(&["--json", "symbols", "--changed"]);
    assert_eq!(
        changes(&report),
        [
            ("y".to_string(), "modified".to_string(), vec!["signature".to_string()]),
            ("scale".to_string(), "modified".to_string(), vec!["signature".to_string()]),
            ("origin".to_string(), "added".to_string(), vec![]),
        ],
        "{report}"
    );
    let added = report["files"][0]["changes_by_id"]
        .as_object()
        .unwrap()
        .values()
        .find(|change| change["kind"] == "added")
        .unwrap();
    assert!(added["base"].is_null(), "an addition has no base side: {added}");
}

#[test]
fn a_staged_edit_restored_on_disk_selects_nothing() {
    let repo = Repo::committed(&[("doc.rs", "fn original() {}\n")]);
    repo.write("doc.rs", "fn original() {}\nfn staged_edit() {}\n");
    repo.stage("doc.rs");
    repo.write("doc.rs", "fn original() {}\n");

    let report = repo.json(&["--json", "symbols", "--changed"]);
    assert_eq!(report["files"], serde_json::json!([]));
    assert_eq!(report["errors"], serde_json::json!([]));
    assert_eq!(repo.stdout(&["symbols", "--changed", "--count"]), "0\n");
    // The whole-file selection still selects the staged path.
    assert_eq!(repo.stdout(&["symbols", "--changed-files", "--count"]), "1\n");
}

#[test]
fn nested_functions_and_explicit_locals_are_compared_without_absorbing_their_owner() {
    let source = "pub fn outer() -> u32 {\n    fn inner() -> u32 { 1 }\n    let total = inner();\n    total\n}\n\npub fn other() {}\n";
    let repo = Repo::committed(&[("lib.rs", source)]);
    repo.write("lib.rs", &source.replace("{ 1 }", "{ 2 }").replace("let total = inner();", "let total = inner() + 1;"));

    let functions = repo.json(&["--json", "functions", "--changed"]);
    assert_eq!(
        files_and_names(&functions),
        [("lib.rs".to_string(), vec!["outer".to_string(), "inner".to_string()])],
        "the edited nested function and its enclosing function; `other` is unchanged"
    );
    let locals = repo.json(&["--json", "symbols", "--changed", "--scope", "local"]);
    let names = files_and_names(&locals);
    assert!(names[0].1.contains(&"total".to_string()), "{names:?}");
    assert!(!names[0].1.contains(&"outer".to_string()), "{names:?}");
}

const SERVICE: &str = "\
class Service:
    def start(self):
        return 1

    def stop(self):
        return 2
";

#[test]
fn classes_keep_an_unchanged_container_as_uncounted_context() {
    let repo = Repo::committed(&[("service.py", SERVICE)]);
    repo.write("service.py", &SERVICE.replace("return 2", "return 3"));

    let report = repo.json(&["--json", "classes", "--changed"]);
    let file = &report["files"][0];
    assert_eq!(file["symbols"][0]["identity"]["name"], "Service");
    let members: Vec<&str> = file["members"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|members| members.as_array().unwrap())
        .map(|member| member["identity"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(members, ["stop"], "only the changed member is displayed");
    assert_eq!(changes(&report), [("stop".to_string(), "modified".to_string(), vec!["body".to_string()])]);
    assert_eq!(repo.stdout(&["classes", "--changed", "--count"]), "1\n", "the context container is not counted");
    let plain = repo.stdout(&["--plain", "classes", "--changed"]);
    let rows: Vec<&str> = plain.lines().map(str::trim).filter(|row| !row.is_empty()).collect();
    assert_eq!(rows[1], "[in class Service]", "the container is a context line, not a class row:\n{plain}");

    // Changing the container's own header counts it as well.
    repo.write("service.py", &SERVICE.replace("class Service:", "class Service(Base):").replace("return 2", "return 3"));
    assert_eq!(repo.stdout(&["classes", "--changed", "--count"]), "2\n");
    let plain = repo.stdout(&["--plain", "classes", "--changed"]);
    assert!(!plain.contains("[in class Service]\n"), "a changed container is a class row:\n{plain}");
}

#[test]
fn every_report_mode_lists_the_same_selection() {
    let repo = Repo::committed(&[("shapes.rs", SHAPES)]);
    repo.write("shapes.rs", &SHAPES.replace("self.y * by }", "self.y * by * 1.0 }"));

    assert_eq!(repo.stdout(&["functions", "--changed", "--count"]), "1\n");
    let lines = repo.stdout(&["functions", "--changed", "--jsonl"]);
    let lines: Vec<Value> = lines.lines().map(json_of).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["record"]["identity"]["name"], "scale");
    assert_eq!(lines[0]["change"]["kind"], "modified");
    assert_eq!(lines[0]["change"]["classes"], serde_json::json!(["body"]));

    let stats = repo.json(&["--json", "functions", "--changed", "--stats"]);
    assert_eq!(stats["stats"]["doc_coverage"]["total"], 1, "{stats}");

    let tsv = repo.stdout(&["functions", "--changed", "--format", "tsv"]);
    assert!(tsv.contains("scale") && !tsv.contains("norm"), "{tsv}");

    let tree = repo.stdout(&["--plain", "functions", "--changed", "--tree"]);
    assert!(tree.contains("scale") && !tree.contains("norm"), "{tree}");
    assert!(tree.contains("[in "), "the unchanged parent is context only: {tree}");
}

#[test]
fn json_full_rejects_changed_but_accepts_changed_files() {
    let repo = Repo::committed(&[("lib.rs", "fn one() {}\n")]);
    let output = repo.hug(&["--json-full", "symbols", "--changed"]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--changed"), "{stderr}");
    assert!(output.stdout.is_empty());
    repo.write("lib.rs", "fn one() {}\nfn two() {}\n");
    let full = repo.json(&["--json-full", "symbols", "--changed-files"]);
    assert_eq!(full["indexes"].as_array().map(Vec::len), Some(1));
}

#[test]
fn an_unparsable_side_is_a_file_error_that_keeps_other_files() {
    let repo = Repo::committed(&[("good.rs", "fn good() {}\n"), ("bad.rs", "fn bad() {}\n")]);
    repo.write("good.rs", "fn good() { let _ = 1; }\n");
    repo.write("bad.rs", "fn bad( {}\n");

    let output = repo.hug(&["--json", "symbols", "--changed"]);
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    let report = json_of(&String::from_utf8(output.stdout).unwrap());
    assert_eq!(files_and_names(&report), [("good.rs".to_string(), vec!["good".to_string()])]);
    let errors = report["errors"].as_array().unwrap();
    assert_eq!(errors.len(), 1, "{report}");
    assert_eq!(errors[0]["file"], "bad.rs");
    assert_eq!(errors[0]["kind"], "current_unanalyzable");
    assert!(String::from_utf8_lossy(&output.stderr).contains("bad.rs"));
}

#[test]
fn an_exact_move_selects_nothing_and_an_edited_move_selects_the_new_file() {
    let repo = Repo::committed(&[("old.rs", "fn moved() {}\n"), ("edit.rs", "fn edited() {}\n")]);
    std::fs::rename(repo.dir.path().join("old.rs"), repo.dir.path().join("new.rs")).unwrap();
    std::fs::remove_file(repo.dir.path().join("edit.rs")).unwrap();
    repo.write("edited.rs", "fn edited() { let _ = 1; }\n");

    let report = repo.json(&["--json", "symbols", "--changed"]);
    assert_eq!(
        files_and_names(&report),
        [("edited.rs".to_string(), vec!["edited".to_string()])],
        "an exact move changes no declaration; an edited one is a removal and an addition"
    );
    assert_eq!(changes(&report), [("edited".to_string(), "added".to_string(), vec![])]);
}

#[test]
fn line_endings_converted_by_git_are_not_changes() {
    let repo = Repo::committed(&[("lib.rs", "fn text() -> &'static str {\n    \"a\n b\"\n}\n")]);
    let config = repo.dir.path().join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str("[core]\n\tautocrlf = true\n");
    std::fs::write(&config, text).unwrap();
    repo.write("lib.rs", "fn text() -> &'static str {\r\n    \"a\r\n b\"\r\n}\r\n");

    let report = repo.json(&["--json", "symbols", "--changed"]);
    assert_eq!(report["files"], serde_json::json!([]), "a CRLF checkout of an LF blob is unchanged: {report}");

    // A real edit in the same checkout is still reported, at raw offsets.
    repo.write("lib.rs", "fn text() -> &'static str {\r\n    \"a\r\n c\"\r\n}\r\n");
    let report = repo.json(&["--json", "symbols", "--changed"]);
    assert_eq!(changes(&report), [("text".to_string(), "modified".to_string(), vec!["body".to_string()])]);
    let file = &report["files"][0];
    let id = file["symbols"][0]["id"].as_str().unwrap();
    assert_eq!(file["changes_by_id"][id]["current"]["span"]["end_byte"], 43, "{file}");
}

/// A file filter naming one path of an exact move: `--changed` selects
/// nothing, since no declaration of a moved file changed, while
/// `--changed-files` keeps its whole-file selection of the current path.
#[test]
fn an_exact_move_selects_no_changed_declaration_whichever_path_is_filtered() {
    let repo = Repo::committed(&[("src/old.rs", "pub fn kept() {}\n")]);
    std::fs::remove_file(repo.dir.path().join("src/old.rs")).unwrap();
    repo.write("src/new.rs", "pub fn kept() {}\n");
    for filter in [None, Some("src/new.rs"), Some("src/old.rs")] {
        let mut args = vec!["functions", "--json", "--changed"];
        args.extend(filter.iter().flat_map(|side| ["--file", side]));
        assert_eq!(files_and_names(&repo.json(&args)), [], "filter {filter:?}");
    }
    let whole = repo.json(&["functions", "--json", "--changed-files", "--file", "src/new.rs"]);
    assert_eq!(files_and_names(&whole), [("src/new.rs".to_string(), vec!["kept".to_string()])]);
}

/// An unedited move that is exact only after Git's line-ending conversion
/// (by attribute or `core.autocrlf`) selects no changed declaration, while
/// `--changed-files` still selects the new file whole.
#[test]
fn a_move_exact_after_line_ending_conversion_selects_no_changed_declaration() {
    let lf = "pub fn text() -> &'static str {\n    \"a\n b\"\n}\n";
    for by in ["attribute", "autocrlf"] {
        let repo = Repo::committed(&[("src/old.rs", lf)]);
        if by == "attribute" {
            repo.write(".gitattributes", "*.rs text eol=crlf\n");
        } else {
            let config = repo.dir.path().join(".git/config");
            let mut text = std::fs::read_to_string(&config).unwrap();
            text.push_str("[core]\n\tautocrlf = true\n");
            std::fs::write(config, text).unwrap();
        }
        std::fs::remove_file(repo.dir.path().join("src/old.rs")).unwrap();
        repo.write("src/new.rs", &lf.replace('\n', "\r\n"));
        for filter in [None, Some("src/new.rs")] {
            let mut args = vec!["functions", "--json", "--changed"];
            args.extend(filter.iter().flat_map(|side| ["--file", side]));
            assert_eq!(files_and_names(&repo.json(&args)), [], "{by}, filter {filter:?}");
        }
        assert_eq!(repo.stdout(&["functions", "--changed", "--count", "--file", "src/new.rs"]), "0\n", "{by}");
        let whole = repo.json(&["functions", "--json", "--changed-files", "--file", "src/new.rs"]);
        assert_eq!(files_and_names(&whole), [("src/new.rs".to_string(), vec!["text".to_string()])], "{by}");
    }
}

/// A byte-identical move of a file with a recovered syntax error is a file
/// error on both sides for `--changed`, and the command exits 1.
#[test]
fn a_moved_file_with_a_syntax_error_is_a_changed_file_error() {
    let repo = Repo::committed(&[("src/old.rs", "pub fn f(\n")]);
    std::fs::remove_file(repo.dir.path().join("src/old.rs")).unwrap();
    repo.write("src/new.rs", "pub fn f(\n");
    for filter in [None, Some("src/new.rs")] {
        let mut args = vec!["--json", "functions", "--changed"];
        args.extend(filter.iter().flat_map(|side| ["--file", side]));
        let output = repo.hug(&args);
        assert_eq!(output.status.code(), Some(1), "{filter:?}: {}", String::from_utf8_lossy(&output.stderr));
        let report = json_of(&String::from_utf8(output.stdout).unwrap());
        assert_eq!(files_and_names(&report), [], "{filter:?}");
        let errors: Vec<(&str, &str)> = report["errors"]
            .as_array()
            .unwrap()
            .iter()
            .map(|error| (error["file"].as_str().unwrap(), error["kind"].as_str().unwrap()))
            .collect();
        assert_eq!(errors, [("src/new.rs", "current_unanalyzable"), ("src/old.rs", "base_unanalyzable")], "{filter:?}");
    }
}

/// The comparison looks the base side up through the same cache as the
/// scan: an unusable database is reported once, whether the scan reads a
/// changed file or (with only a deletion) none.
#[test]
fn an_unusable_database_is_reported_once_with_or_without_scanned_files() {
    let repo = Repo::committed(&[("src/kept.rs", "pub fn kept() {}\n"), ("src/gone.rs", "pub fn gone() {}\n")]);
    std::fs::write(crate::db_in(repo.temp.path()), "not a database").unwrap();
    let fallbacks = |output: &std::process::Output| {
        String::from_utf8_lossy(&output.stderr)
            .lines()
            .filter(|line| line.starts_with("cache: uncached fallback: corrupt database"))
            .count()
    };
    std::fs::remove_file(repo.dir.path().join("src/gone.rs")).unwrap();
    let deleted_only = repo.hug(&["--verbose", "functions", "--changed", "--count"]);
    assert_eq!(String::from_utf8_lossy(&deleted_only.stdout), "0\n");
    assert_eq!(fallbacks(&deleted_only), 1, "{}", String::from_utf8_lossy(&deleted_only.stderr));
    repo.write("src/kept.rs", "pub fn kept(flag: bool) {}\n");
    let modified = repo.hug(&["--verbose", "functions", "--changed", "--count"]);
    assert_eq!(String::from_utf8_lossy(&modified.stdout), "1\n");
    assert_eq!(fallbacks(&modified), 1, "{}", String::from_utf8_lossy(&modified.stderr));
}
