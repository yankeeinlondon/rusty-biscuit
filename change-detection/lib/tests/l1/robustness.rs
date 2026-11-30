//! The input robustness matrix through the public `analyze` API: document
//! shapes per loader and field shapes per Cargo and documentation validator.
//!
//! Every cell starts from an unmodified, committed control fixture and makes
//! one edit in the worktree. An invalid shape must produce a located
//! diagnostic on the edited (new) side, keep the file's row, keep an
//! independent result (the `notes/side.json` change every cell makes), and
//! leave no raw value in the serialized report: every fixture value that
//! must not leak contains `SENTINEL`.

use change_detection::report::{
    Analysis, ChangedField, ConfigChangeKind, DependencyChange, Diagnostic, DiagnosticCode, FeatureSelection, FileAnalysis, GitPath, LimitCode, LockChangeKind,
    ManifestChangeKind, ManifestDependencyChange, Membership, Origin, Report, Side, SideOrBoth, TargetKind, Tristate, ValueType,
};
use change_detection::{AnalysisRequest, Comparison, SideTestInputFacts, TestInputFacts, TestInputReference, TestReader};

use crate::common::{Repo, assert_schema_valid};

const SIDE_FILE: &str = "notes/side.json";

/// A committed control fixture; each cell edits its worktree.
struct Bench {
    repo: Repo,
}

/// One analyzed cell.
struct Cell {
    report: Report,
    json: String,
}

impl Bench {
    fn new(files: &[(&str, &str)]) -> Self {
        let repo = Repo::new();
        for (path, content) in files {
            repo.write(path, content);
        }
        repo.write(SIDE_FILE, "{\"k\": 1}\n");
        repo.commit_all("control");
        Self { repo }
    }

    /// Write `edits` (a `None` content deletes the path) plus the
    /// independent side-file change, and analyze the worktree.
    fn cell(&self, edits: &[(&str, Option<&str>)]) -> Cell {
        for (path, content) in edits {
            match content {
                Some(content) => self.repo.write(path, content),
                None => std::fs::remove_file(self.repo.root.join(path)).expect("delete"),
            }
        }
        self.repo.write(SIDE_FILE, "{\"k\": 2}\n");
        let report = self.repo.analyze(Comparison::Worktree);
        let json = assert_schema_valid(&report).to_string();
        assert_eq!(report.outcome, change_detection::report::Outcome::Completed, "{json}");
        assert!(!json.contains("SENTINEL"), "a raw value reached the report: {json}");
        let side = report.config_changes.iter().any(|change| {
            change.new_path.as_ref().and_then(|path| path.as_utf8()) == Some(SIDE_FILE) && change.key == ["k"]
        });
        assert!(side, "the independent result was lost: {json}");
        Cell { report, json }
    }
}

fn utf8(path: &Option<change_detection::report::GitPath>) -> Option<&str> {
    path.as_ref().and_then(|path| path.as_utf8())
}

impl Cell {
    /// Every diagnostic on `path`.
    fn diagnostics(&self, path: &str) -> Vec<&Diagnostic> {
        self.report.diagnostics.iter().filter(|diagnostic| utf8(&diagnostic.path) == Some(path)).collect()
    }

    /// The one new-side diagnostic with `code` on `path`, which must be
    /// located; every diagnostic on `path` must be on the new side (the
    /// control is clean).
    fn located(&self, path: &str, code: DiagnosticCode) -> &Diagnostic {
        let all = self.diagnostics(path);
        assert!(all.iter().all(|diagnostic| diagnostic.side == Some(SideOrBoth::New)), "the control side is clean: {}", self.json);
        let found: Vec<&&Diagnostic> = all.iter().filter(|diagnostic| diagnostic.code == code).collect();
        assert!(!found.is_empty(), "no {code:?} on {path}: {}", self.json);
        let diagnostic = *found[0];
        assert!(diagnostic.location.is_some(), "{code:?} on {path} is unlocated: {}", self.json);
        diagnostic
    }

    fn row(&self, path: &str) -> FileAnalysis {
        let row = self.report.files.iter().find(|row| utf8(&row.new_path) == Some(path) || utf8(&row.old_path) == Some(path));
        row.unwrap_or_else(|| panic!("the row for {path} is retained: {}", self.json)).analysis
    }

    fn has_limit(&self, code: LimitCode, path: &str) -> bool {
        self.report.limits.iter().any(|limit| limit.code == code && utf8(&limit.path) == Some(path))
    }

    fn line(&self, diagnostic: &Diagnostic) -> u32 {
        diagnostic.location.expect("located").start.line
    }
}

// ---------------------------------------------------------------------------
// Native document loaders: TOML, JSON and YAML configuration

/// A malformed configuration document: a located diagnostic at `line`, the
/// row kept at file level, and a `structured_comparison_unavailable` limit.
fn malformed_config(path: &str, control: &str, edit: &str, code: DiagnosticCode, line: u32) {
    let bench = Bench::new(&[(path, control)]);
    let cell = bench.cell(&[(path, Some(edit))]);
    let diagnostic = cell.located(path, code);
    assert_eq!(diagnostic.operation, Analysis::Config);
    assert_eq!(cell.line(diagnostic), line, "{}", cell.json);
    assert_eq!(cell.row(path), FileAnalysis::FileLevel);
    assert!(cell.has_limit(LimitCode::StructuredComparisonUnavailable, path), "{}", cell.json);
    assert!(!cell.report.config_changes.iter().any(|change| utf8(&change.new_path) == Some(path)));
}

macro_rules! malformed_config {
    ($($name:ident: $path:literal, $control:literal => $edit:literal, $code:ident at $line:literal;)*) => {
        $(
            #[test]
            fn $name() {
                malformed_config($path, $control, $edit, DiagnosticCode::$code, $line);
            }
        )*
    };
}

const TOML_CONTROL: &str = "name = \"SENTINEL-TOML-VALID\"\n\n[table]\nkey = 1\n";
const JSON_CONTROL: &str = "{\n  \"name\": \"SENTINEL-JSON-VALID\",\n  \"o\": {\"k\": 1}\n}\n";
const YAML_CONTROL: &str = "name: SENTINEL-YAML-VALID\nnested:\n  key: 1\n";

malformed_config! {
    toml_duplicate_field: "conf.toml", "name = \"SENTINEL-A\"\n" => "name = \"SENTINEL-A\"\nname = \"SENTINEL-B\"\n", DuplicateKey at 2;
    toml_duplicate_table: "conf.toml", "[t]\na = 1\n" => "[t]\na = \"SENTINEL\"\n\n[t]\nb = 2\n", DuplicateKey at 4;
    toml_trailing_garbage: "conf.toml", "name = \"x\"\n" => "name = \"SENTINEL\" trailing\n", MalformedDocument at 1;
    json_nested_duplicate_key: "conf.json", "{\"o\": {\"k\": 1}}\n" => "{\n  \"o\": {\n    \"k\": \"SENTINEL\",\n    \"k\": 2\n  }\n}\n", DuplicateKey at 4;
    json_escaped_duplicate_key: "conf.json", "{\"k\": 1}\n" => "{\n  \"k\": \"SENTINEL\",\n  \"\\u006b\": 2\n}\n", DuplicateKey at 3;
    json_trailing_tokens: "conf.json", "{\"k\": 1}\n" => "{\"k\": \"SENTINEL\"}\n{\"k\": 2}\n", TrailingContent at 2;
    yaml_duplicate_key: "conf.yaml", "name: x\n" => "name: SENTINEL-A\nname: SENTINEL-B\n", DuplicateKey at 1;
    yaml_malformed_trailing_content: "conf.yaml", "name: x\n" => "name: SENTINEL\n]\n", MalformedDocument at 2;
    yaml_second_document: "conf.yaml", "name: x\n" => "name: SENTINEL\n---\nother: 1\n", MultipleDocuments at 2;
    yaml_tag: "conf.yaml", "name: x\n" => "name: !secret SENTINEL\n", UnsupportedTag at 1;
    yaml_nested_tag: "conf.yaml", "outer:\n  name: x\n" => "outer:\n  name: !secret SENTINEL\n", UnsupportedTag at 2;
    // A root-level key has no locatable parent: the document start.
    yaml_non_string_key: "conf.yaml", "name: x\n" => "name: SENTINEL\n1: one\n", UnsupportedKeyType at 1;
    yaml_nested_non_string_key: "conf.yaml", "outer:\n  name: x\n" => "outer:\n  name: SENTINEL\n  2: two\n", UnsupportedKeyType at 1;
    yml_duplicate_key: "conf.yml", "name: x\n" => "name: SENTINEL-A\nname: SENTINEL-B\n", DuplicateKey at 1;
}

/// A configuration file ending halfway through a UTF-8 character (the
/// first two bytes of an em dash) is a whole-file `malformed_document` on
/// the edited side, with the row kept at file level: native loaders read the
/// whole file, so no end of file is mistaken for a cut (R15-F1.5).
#[test]
fn config_partial_character_at_end_of_file_is_malformed() {
    let files = [("conf.toml", TOML_CONTROL), ("conf.json", JSON_CONTROL), ("conf.yaml", YAML_CONTROL)];
    let bench = Bench::new(&files);
    for (path, control) in files {
        let mut bytes = control.trim_end().as_bytes().to_vec();
        bytes.extend_from_slice(b" \xE2\x80");
        std::fs::write(bench.repo.root.join(path), bytes).expect("write");
    }
    let cell = bench.cell(&[]);
    for (path, _) in files {
        let found: Vec<_> = cell.diagnostics(path).iter().map(|diagnostic| (diagnostic.code, diagnostic.side, diagnostic.operation)).collect();
        assert_eq!(found, [(DiagnosticCode::MalformedDocument, Some(SideOrBoth::New), Analysis::Config)], "{path}: {}", cell.json);
        assert_eq!(cell.row(path), FileAnalysis::FileLevel, "{path}");
        assert!(cell.has_limit(LimitCode::StructuredComparisonUnavailable, path), "{path}: {}", cell.json);
        assert!(!cell.has_limit(LimitCode::AnalysisLimitReached, path), "{path}: {}", cell.json);
    }
}

/// `(key, change, old type, new type)` of one configuration change.
type KeyChange = (Vec<String>, ConfigChangeKind, Option<ValueType>, Option<ValueType>);

fn changes(cell: &Cell, path: &str) -> Vec<KeyChange> {
    cell.report
        .config_changes
        .iter()
        .filter(|change| utf8(&change.new_path) == Some(path) || utf8(&change.old_path) == Some(path))
        .map(|change| (change.key.clone(), change.change, change.old_type, change.new_type))
        .collect()
}

fn key(segments: &[&str]) -> Vec<String> {
    segments.iter().map(|segment| segment.to_string()).collect()
}

#[test]
fn config_loaders_controls_are_clean_and_unchanged_documents_report_nothing() {
    let bench = Bench::new(&[("conf.toml", TOML_CONTROL), ("conf.json", JSON_CONTROL), ("conf.yaml", YAML_CONTROL), ("conf.yml", YAML_CONTROL)]);
    let cell = bench.cell(&[]);
    assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
    assert_eq!(cell.report.files.len(), 1, "only the side file changed: {}", cell.json);
}

#[test]
fn config_valid_toml_values_compare_by_type_and_literal_key() {
    let control = "\"a.b\" = 1\nlist = [1, 2]\nnumber = 1\nfloat = 1\ntext = \"SENTINEL-1\"\nday = 1979-05-27\nremoved = true\n";
    let edit = "a.b = 1\nlist = [2, 1]\nnumber = \"1\"\nfloat = 1.0\ntext = \"SENTINEL-2\"\nday = 1979-05-27T07:32:00Z\nadded = true\n";
    let bench = Bench::new(&[("conf.toml", control)]);
    let cell = bench.cell(&[("conf.toml", Some(edit))]);
    use ConfigChangeKind::*;
    use ValueType::*;
    assert_eq!(
        changes(&cell, "conf.toml"),
        vec![
            // A literal dotted key and a nested key are different keys.
            (key(&["a"]), Added, None, Some(Mapping)),
            (key(&["a.b"]), Removed, Some(Integer), None),
            (key(&["added"]), Added, None, Some(Boolean)),
            (key(&["day"]), TypeChanged, Some(LocalDate), Some(OffsetDatetime)),
            (key(&["float"]), TypeChanged, Some(Integer), Some(Float)),
            // Arrays compare in order and are reported whole.
            (key(&["list"]), ValueChanged, Some(Array), Some(Array)),
            (key(&["number"]), TypeChanged, Some(Integer), Some(String)),
            (key(&["removed"]), Removed, Some(Boolean), None),
            (key(&["text"]), ValueChanged, Some(String), Some(String)),
        ],
        "{}",
        cell.json
    );
    assert!(cell.report.config_changes.iter().all(|change| change.key.is_empty() || change.old_location.is_some() || change.new_location.is_some()));
}

#[test]
fn config_valid_json_and_yaml_keep_null_empty_array_and_mapping_distinct() {
    let json_control = "{\"null\": 1, \"empty\": 1, \"array\": 1, \"mapping\": 1, \"gone\": \"SENTINEL\"}\n";
    let json_edit = "{\"null\": null, \"empty\": \"\", \"array\": [], \"mapping\": {}, \"new\": 1}\n";
    // `null:` as a YAML key would be a null key, so YAML names it `none`.
    let yaml_control = "none: 1\nempty: 1\narray: 1\nmapping: 1\n";
    let yaml_edit = "none:\nempty: \"\"\narray: []\nmapping: {}\n";
    let bench = Bench::new(&[("conf.json", json_control), ("conf.yaml", yaml_control)]);
    let cell = bench.cell(&[("conf.json", Some(json_edit)), ("conf.yaml", Some(yaml_edit))]);
    use ConfigChangeKind::*;
    use ValueType::*;
    let distinct = vec![
        (key(&["array"]), TypeChanged, Some(Integer), Some(Array)),
        (key(&["empty"]), TypeChanged, Some(Integer), Some(String)),
        (key(&["mapping"]), TypeChanged, Some(Integer), Some(Mapping)),
        (key(&["null"]), TypeChanged, Some(Integer), Some(Null)),
    ];
    let mut json = distinct.clone();
    json.insert(2, (key(&["gone"]), Removed, Some(String), None));
    json.insert(4, (key(&["new"]), Added, None, Some(Integer)));
    assert_eq!(changes(&cell, "conf.json"), json, "{}", cell.json);
    let mut yaml = distinct;
    yaml[3].0 = key(&["none"]);
    assert_eq!(changes(&cell, "conf.yaml"), yaml, "{}", cell.json);
}

#[test]
fn config_reordered_keys_and_resolved_aliases_are_bytes_only() {
    let bench = Bench::new(&[
        ("order.json", "{\"a\": 1, \"b\": [1, 2]}\n"),
        ("order.toml", "a = 1\nb = 2\n"),
        ("alias.yaml", "base: &base\n  k: 1\ncopy:\n  k: 1\n"),
    ]);
    let cell = bench.cell(&[
        ("order.json", Some("{\"b\": [1, 2], \"a\": 1}\n")),
        ("order.toml", Some("b = 2\na = 1\n")),
        ("alias.yaml", Some("base: &base\n  k: 1\ncopy: *base\n")),
    ]);
    for path in ["order.json", "order.toml", "alias.yaml"] {
        assert_eq!(changes(&cell, path), vec![(Vec::new(), ConfigChangeKind::BytesOnly, None, None)], "{path}: {}", cell.json);
    }
}

// ---------------------------------------------------------------------------
// Native document loaders: Markdown frontmatter (its own strict YAML loader)

const DOC: &str = "docs/guide.md";
const DOC_CONTROL: &str = "---\ntitle: SENTINEL-DOC-VALID\nblast_radius:\n  - src/lib.rs\n---\n\n# Guide\n";

/// A malformed frontmatter document: a located documentation diagnostic at
/// the document line (not the payload line), the row kept.
fn malformed_frontmatter(edit: &str, code: DiagnosticCode, line: u32) {
    let bench = Bench::new(&[(DOC, DOC_CONTROL), ("src/lib.rs", "pub fn f() {}\n")]);
    let cell = bench.cell(&[(DOC, Some(edit))]);
    let diagnostic = cell.located(DOC, code);
    assert_eq!((diagnostic.operation, diagnostic.severity), (Analysis::Documentation, change_detection::report::Severity::Warning));
    assert_eq!(cell.line(diagnostic), line, "{}", cell.json);
    assert_eq!(cell.row(DOC), FileAnalysis::MarkdownFrontmatter);
    // The control's declaration still matches on the old side only.
    let doc_sides: Vec<Side> =
        cell.report.relationships.iter().filter(|rel| rel.origin == Origin::DocumentationDeclared).map(|rel| rel.side).collect();
    assert!(doc_sides.iter().all(|side| *side == Side::Old), "{}", cell.json);
}

macro_rules! malformed_frontmatter {
    ($($name:ident: $edit:literal, $code:ident at $line:literal;)*) => {
        $(
            #[test]
            fn $name() {
                malformed_frontmatter($edit, DiagnosticCode::$code, $line);
            }
        )*
    };
}

malformed_frontmatter! {
    frontmatter_duplicate_key: "---\ntitle: SENTINEL-A\ntitle: SENTINEL-B\n---\n", DuplicateKey at 3;
    frontmatter_malformed_trailing_content: "---\ntitle: SENTINEL\n]\n---\n", MalformedDocument at 3;
    frontmatter_second_document: "---\ntitle: SENTINEL\n--- second\n---\n", MultipleDocuments at 3;
    frontmatter_malformed_second_document: "---\ntitle: SENTINEL\n--- x\nother: 1\n---\n", TrailingContent at 4;
    frontmatter_tag: "---\ntitle: !secret SENTINEL\n---\n", UnsupportedTag at 2;
    // A root-level key has no locatable parent: the payload start.
    frontmatter_non_string_key: "---\ntitle: SENTINEL\n1: one\n---\n", UnsupportedKeyType at 2;
    frontmatter_fence_offset_translation: "\u{feff}---\r\ntitle: SENTINEL\r\nother: 1\r\nother: 2\r\n---\r\n", DuplicateKey at 4;
    frontmatter_malformed_fenced_document: "---\ntitle: [SENTINEL\n---\n\n# Body\n", MalformedDocument at 3;
    frontmatter_root_not_a_mapping: "---\n- SENTINEL\n---\n", MalformedDocument at 2;
}

#[test]
fn frontmatter_absent_and_explicit_empty_values() {
    let bench = Bench::new(&[(DOC, DOC_CONTROL), ("src/lib.rs", "pub fn f() {}\n"), ("docs/other.md", DOC_CONTROL)]);
    let cell = bench.cell(&[
        (DOC, Some("# No frontmatter at all\n")),
        ("docs/other.md", Some("---\ntitle:\nkind: \"\"\nempty: []\nmapping: {}\n---\n")),
        ("src/lib.rs", Some("pub fn f() { 1; }\n")),
    ]);
    assert!(cell.diagnostics(DOC).is_empty(), "{}", cell.json);
    assert!(cell.diagnostics("docs/other.md").is_empty(), "{}", cell.json);
    assert_eq!(cell.row(DOC), FileAnalysis::MarkdownFrontmatter);
}

// ---------------------------------------------------------------------------
// Cargo shape validators
//
// One Cargo-authored workspace is the control. Each shared validator gets
// its full shape walk through one consumer; every other consumer of it gets
// one wrong-type cell.

const ROOT: &str = r#"[workspace]
members = ["app", "engine"]
exclude = ["scratch"]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2021"

[workspace.dependencies]
serde = { version = "1.0", default-features = false, features = ["derive"] }
engine = { path = "engine" }
"#;

const APP: &str = r#"[package]
name = "app"
version.workspace = true
edition.workspace = true
build = "build.rs"
autolib = true
autobins = true
autoexamples = true
autotests = true
autobenches = true

[lib]
name = "app"
path = "src/lib.rs"

[[bin]]
name = "app"
path = "src/main.rs"
required-features = ["cli"]

[[test]]
name = "it"
path = "tests/it.rs"

[[example]]
name = "demo"
path = "examples/demo.rs"

[[bench]]
name = "speed"
path = "benches/speed.rs"
harness = false

[features]
cli = []

[dependencies]
engine = { workspace = true }
serde = { workspace = true, features = ["std"] }
regex = { version = "1", optional = true, default-features = true, features = ["unicode"], package = "regex" }
remote = { git = "https://SENTINEL-USER:SENTINEL-PASS@example.com/r.git?SENTINEL-QUERY#SENTINEL-FRAGMENT", branch = "main" }
private = { version = "1", registry = "corp" }
indexed = { version = "1", registry-index = "sparse+https://index.example.com/" }

[dev-dependencies]
tempfile = "3"

[build-dependencies]
cc = "1"

[target.'cfg(unix)'.dependencies]
libc = "0.2"

[package.metadata.ci.tests]
source-inputs = ["engine/src/lib.rs"]
"#;

const ENGINE: &str = "[package]\nname = \"engine\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const LOCK: &str = r#"# This file is automatically @generated by Cargo.
# It is not intended for manual editing.
version = 4

[[package]]
name = "app"
version = "0.1.0"
dependencies = [
 "engine",
 "regex",
]

[[package]]
name = "engine"
version = "0.1.0"

[[package]]
name = "regex"
version = "1.0.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "SENTINEL-CHECKSUM"
"#;

const LIB_BLOCK_FIND: &str = "[lib]\nname = \"app\"\npath = \"src/lib.rs\"\n\n";
const BIN_BLOCK_FIND: &str = "[[bin]]\nname = \"app\"\npath = \"src/main.rs\"\nrequired-features = [\"cli\"]\n\n";

fn cargo_bench() -> Bench {
    cargo_bench_with(ROOT, APP, LOCK)
}

/// The Cargo control with `root`, `app` and `lock` committed in place of
/// `ROOT`, `APP` and `LOCK`.
fn cargo_bench_with(root: &str, app: &str, lock: &str) -> Bench {
    Bench::new(&[
        ("Cargo.toml", root),
        ("Cargo.lock", lock),
        ("app/Cargo.toml", app),
        ("app/build.rs", "fn main() {}\n"),
        ("app/src/lib.rs", "pub fn app() {}\n"),
        ("app/src/main.rs", "fn main() {}\n"),
        ("app/tests/it.rs", "#[test]\nfn it() {}\n"),
        ("app/examples/demo.rs", "fn main() {}\n"),
        ("app/benches/speed.rs", "fn main() {}\n"),
        ("engine/Cargo.toml", ENGINE),
        ("engine/src/lib.rs", "pub fn engine() {}\n"),
    ])
}

fn control(path: &str) -> &'static str {
    match path {
        "Cargo.toml" => ROOT,
        "Cargo.lock" => LOCK,
        "app/Cargo.toml" => APP,
        "engine/Cargo.toml" => ENGINE,
        other => panic!("no control for {other}"),
    }
}

/// `text` with each `(find, replace)` applied once. An empty `find`
/// prepends (a root-level key must precede every table header) and `*`
/// replaces the whole text.
fn edited(text: &str, swaps: &[(&str, &str)]) -> String {
    let mut text = text.to_owned();
    for (find, replace) in swaps {
        text = match *find {
            "" => format!("{replace}{text}"),
            "*" => (*replace).to_owned(),
            find => {
                assert!(text.contains(find), "the control no longer contains {find:?}");
                text.replacen(find, replace, 1)
            }
        };
    }
    text
}

/// One wrong-shape cell: a located Cargo diagnostic with the exact field
/// (and element index), the manifest's row kept as structured TOML.
fn cargo_cell(path: &str, swaps: &[(&str, &str)], code: DiagnosticCode, field: &[&str], index: Option<u32>) -> Cell {
    let bench = cargo_bench();
    let text = edited(control(path), swaps);
    let cell = bench.cell(&[(path, Some(&text))]);
    let field: Vec<String> = field.iter().map(|segment| segment.to_string()).collect();
    let matching: Vec<&Diagnostic> = cell
        .diagnostics(path)
        .into_iter()
        .filter(|diagnostic| diagnostic.code == code && diagnostic.field.as_ref() == Some(&field) && diagnostic.index == index)
        .collect();
    assert_eq!(matching.len(), 1, "{code:?} {field:?} {index:?} on {path}: {}", cell.json);
    let diagnostic = matching[0];
    assert_eq!((diagnostic.operation, diagnostic.side), (Analysis::Cargo, Some(SideOrBoth::New)));
    assert!(diagnostic.location.is_some(), "unlocated: {}", cell.json);
    assert!(
        cell.report.diagnostics.iter().all(|diagnostic| diagnostic.side == Some(SideOrBoth::New)),
        "the control side is clean: {}",
        cell.json
    );
    assert_eq!(cell.row(path), FileAnalysis::Toml);
    cell
}

macro_rules! cargo_shapes {
    ($($name:ident: $path:literal, [$(($find:expr, $replace:expr)),* $(,)?] => $code:ident [$($field:literal),*] $(@ $index:literal)?;)*) => {
        $(
            #[test]
            fn $name() {
                let index: Option<u32> = None $(.or(Some($index)))?;
                cargo_cell($path, &[$(($find, $replace)),*], DiagnosticCode::$code, &[$($field),*], index);
            }
        )*
    };
}

cargo_shapes! {
    // table: the full walk through `[lib]`.
    table_walk_integer: "app/Cargo.toml", [(LIB_BLOCK_FIND, ""), ("", "lib = 1\n")] => InvalidField ["lib"];
    table_walk_string: "app/Cargo.toml", [(LIB_BLOCK_FIND, ""), ("", "lib = \"SENTINEL\"\n")] => InvalidField ["lib"];
    table_walk_boolean: "app/Cargo.toml", [(LIB_BLOCK_FIND, ""), ("", "lib = true\n")] => InvalidField ["lib"];
    table_walk_array: "app/Cargo.toml", [(LIB_BLOCK_FIND, ""), ("", "lib = [\"SENTINEL\"]\n")] => InvalidField ["lib"];
    table_walk_float: "app/Cargo.toml", [(LIB_BLOCK_FIND, ""), ("", "lib = 1.5\n")] => InvalidField ["lib"];
    table_walk_datetime: "app/Cargo.toml", [(LIB_BLOCK_FIND, ""), ("", "lib = 1979-05-27\n")] => InvalidField ["lib"];
    // table: every other consumer.
    table_root_workspace: "Cargo.toml", [("*", "workspace = 1\n")] => InvalidField ["workspace"];
    table_root_package: "engine/Cargo.toml", [("*", "package = 1\n")] => InvalidField ["package"];
    table_workspace_dependencies: "Cargo.toml", [("[workspace.dependencies]\nserde = { version = \"1.0\", default-features = false, features = [\"derive\"] }\nengine = { path = \"engine\" }\n", ""), ("[workspace]\n", "[workspace]\ndependencies = 1\n")] => InvalidField ["workspace", "dependencies"];
    table_workspace_package: "Cargo.toml", [("[workspace.package]\nversion = \"0.1.0\"\nedition = \"2021\"\n\n", ""), ("[workspace]\n", "[workspace]\npackage = 1\n")] => InvalidField ["workspace", "package"];
    table_dependencies: "app/Cargo.toml", [("[dependencies]\n", "[dependencies-were-here]\n"), ("", "dependencies = 1\n")] => InvalidField ["dependencies"];
    table_dev_dependencies: "app/Cargo.toml", [("[dev-dependencies]\ntempfile = \"3\"\n", ""), ("", "dev-dependencies = 1\n")] => InvalidField ["dev-dependencies"];
    table_build_dependencies: "app/Cargo.toml", [("[build-dependencies]\ncc = \"1\"\n", ""), ("", "build-dependencies = 1\n")] => InvalidField ["build-dependencies"];
    table_target: "app/Cargo.toml", [("[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n", ""), ("", "target = 1\n")] => InvalidField ["target"];
    table_target_expression: "app/Cargo.toml", [("[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n", "[target]\n\"cfg(unix)\" = 1\n")] => InvalidField ["target", "cfg(unix)"];
    table_target_dependencies: "app/Cargo.toml", [("[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n", "[target.'cfg(unix)']\ndependencies = 1\n")] => InvalidField ["target", "cfg(unix)", "dependencies"];
    table_package_metadata: "app/Cargo.toml", [("[package.metadata.ci.tests]\nsource-inputs = [\"engine/src/lib.rs\"]\n", ""), ("[package]\n", "[package]\nmetadata = 1\n")] => InvalidField ["package", "metadata"];
    table_package_metadata_ci: "app/Cargo.toml", [("[package.metadata.ci.tests]\nsource-inputs = [\"engine/src/lib.rs\"]\n", "[package.metadata]\nci = 1\n")] => InvalidField ["package", "metadata", "ci"];
    table_package_metadata_ci_tests: "app/Cargo.toml", [("[package.metadata.ci.tests]\nsource-inputs = [\"engine/src/lib.rs\"]\n", "[package.metadata.ci]\ntests = 1\n")] => InvalidField ["package", "metadata", "ci", "tests"];
    table_lock_root: "Cargo.lock", [("", "root = 1\n")] => InvalidField ["root"];

    // string: the full walk through `package.name`.
    string_walk_absent: "engine/Cargo.toml", [("name = \"engine\"\n", "")] => InvalidField ["package", "name"];
    string_walk_empty: "engine/Cargo.toml", [("name = \"engine\"", "name = \"\"")] => InvalidField ["package", "name"];
    string_walk_integer: "engine/Cargo.toml", [("name = \"engine\"", "name = 1")] => InvalidField ["package", "name"];
    string_walk_boolean: "engine/Cargo.toml", [("name = \"engine\"", "name = true")] => InvalidField ["package", "name"];
    string_walk_array: "engine/Cargo.toml", [("name = \"engine\"", "name = [\"SENTINEL\"]")] => InvalidField ["package", "name"];
    string_walk_table: "engine/Cargo.toml", [("name = \"engine\"", "name = { value = \"SENTINEL\" }")] => InvalidField ["package", "name"];
    string_walk_float: "engine/Cargo.toml", [("name = \"engine\"", "name = 1.5")] => InvalidField ["package", "name"];
    string_walk_datetime: "engine/Cargo.toml", [("name = \"engine\"", "name = 1979-05-27")] => InvalidField ["package", "name"];
    // string: every other consumer.
    string_package_workspace: "engine/Cargo.toml", [("[package]\n", "[package]\nworkspace = 1\n")] => InvalidField ["package", "workspace"];
    string_package_version: "engine/Cargo.toml", [("version = \"0.1.0\"", "version = 1")] => InvalidField ["package", "version"];
    string_package_edition: "engine/Cargo.toml", [("edition = \"2021\"", "edition = 1")] => InvalidField ["package", "edition"];
    string_package_build: "app/Cargo.toml", [("build = \"build.rs\"", "build = 1")] => InvalidField ["package", "build"];
    string_lib_name: "app/Cargo.toml", [("name = \"app\"\npath = \"src/lib.rs\"", "name = 1\npath = \"src/lib.rs\"")] => InvalidField ["lib", "name"];
    string_lib_path: "app/Cargo.toml", [("path = \"src/lib.rs\"", "path = 1")] => InvalidField ["lib", "path"];
    string_bin_name: "app/Cargo.toml", [("name = \"app\"\npath = \"src/main.rs\"", "name = 1\npath = \"src/main.rs\"")] => InvalidField ["bin", "0", "name"];
    string_bin_path: "app/Cargo.toml", [("path = \"src/main.rs\"", "path = [\"SENTINEL\"]")] => InvalidField ["bin", "0", "path"];
    string_test_name: "app/Cargo.toml", [("name = \"it\"", "name = 1")] => InvalidField ["test", "0", "name"];
    string_example_path: "app/Cargo.toml", [("path = \"examples/demo.rs\"", "path = 1")] => InvalidField ["example", "0", "path"];
    string_bench_name: "app/Cargo.toml", [("name = \"speed\"", "name = \"\"")] => InvalidField ["bench", "0", "name"];
    string_dependency_version: "app/Cargo.toml", [("regex = { version = \"1\"", "regex = { version = 1")] => InvalidField ["dependencies", "regex", "version"];
    string_dependency_path: "Cargo.toml", [("engine = { path = \"engine\" }", "engine = { path = 1 }")] => InvalidField ["workspace", "dependencies", "engine", "path"];
    string_dependency_git: "app/Cargo.toml", [("git = \"https://SENTINEL-USER", "git = 1, x = \"https://SENTINEL-USER")] => InvalidField ["dependencies", "remote", "git"];
    string_dependency_branch: "app/Cargo.toml", [("branch = \"main\"", "branch = 1")] => InvalidField ["dependencies", "remote", "branch"];
    string_dependency_registry: "app/Cargo.toml", [("registry = \"corp\"", "registry = 1")] => InvalidField ["dependencies", "private", "registry"];
    string_dependency_registry_index: "app/Cargo.toml", [("registry-index = \"sparse+https://index.example.com/\"", "registry-index = 1")] => InvalidField ["dependencies", "indexed", "registry-index"];
    string_dependency_package: "app/Cargo.toml", [("package = \"regex\"", "package = 1")] => InvalidField ["dependencies", "regex", "package"];
    string_workspace_package_version: "Cargo.toml", [("version = \"0.1.0\"", "version = 1")] => InvalidField ["workspace", "package", "version"];
    string_workspace_package_edition: "Cargo.toml", [("edition = \"2021\"", "edition = [\"SENTINEL\"]")] => InvalidField ["workspace", "package", "edition"];

    // boolean: the full walk through a dependency's `optional`.
    boolean_walk_string: "app/Cargo.toml", [("optional = true", "optional = \"true\"")] => InvalidField ["dependencies", "regex", "optional"];
    boolean_walk_integer: "app/Cargo.toml", [("optional = true", "optional = 1")] => InvalidField ["dependencies", "regex", "optional"];
    boolean_walk_array: "app/Cargo.toml", [("optional = true", "optional = [true]")] => InvalidField ["dependencies", "regex", "optional"];
    boolean_walk_table: "app/Cargo.toml", [("optional = true", "optional = {}")] => InvalidField ["dependencies", "regex", "optional"];
    boolean_walk_float: "app/Cargo.toml", [("optional = true", "optional = 1.0")] => InvalidField ["dependencies", "regex", "optional"];
    // boolean: every other consumer.
    boolean_default_features: "app/Cargo.toml", [("default-features = true", "default-features = \"no\"")] => InvalidField ["dependencies", "regex", "default-features"];
    boolean_dependency_workspace: "app/Cargo.toml", [("serde = { workspace = true", "serde = { workspace = \"yes\"")] => InvalidField ["dependencies", "serde", "workspace"];
    boolean_autolib: "app/Cargo.toml", [("autolib = true", "autolib = \"yes\"")] => InvalidField ["package", "autolib"];
    boolean_autobins: "app/Cargo.toml", [("autobins = true", "autobins = 1")] => InvalidField ["package", "autobins"];
    boolean_autoexamples: "app/Cargo.toml", [("autoexamples = true", "autoexamples = []")] => InvalidField ["package", "autoexamples"];
    boolean_autotests: "app/Cargo.toml", [("autotests = true", "autotests = \"SENTINEL\"")] => InvalidField ["package", "autotests"];
    boolean_autobenches: "app/Cargo.toml", [("autobenches = true", "autobenches = 0")] => InvalidField ["package", "autobenches"];
    boolean_inherited_version_flag: "app/Cargo.toml", [("version.workspace = true", "version.workspace = \"yes\"")] => InvalidField ["package", "version", "workspace"];
    boolean_inherited_edition_flag: "app/Cargo.toml", [("edition.workspace = true", "edition.workspace = 1")] => InvalidField ["package", "edition", "workspace"];
    // The inheritance table itself: exactly `{ workspace = true }`.
    inherit_false: "app/Cargo.toml", [("version.workspace = true", "version = { workspace = false }")] => InvalidField ["package", "version"];
    inherit_extra_key: "app/Cargo.toml", [("version.workspace = true", "version = { workspace = true, extra = 1 }")] => InvalidField ["package", "version"];
    inherit_empty_table: "app/Cargo.toml", [("edition.workspace = true", "edition = {}")] => InvalidField ["package", "edition"];

    // string list: the full walk through `workspace.members`.
    list_walk_mixed: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = [\"app\", 1, \"engine\"]")] => InvalidElement ["workspace", "members"] @ 1;
    list_walk_empty_element: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = [\"app\", \"\", \"engine\"]")] => InvalidElement ["workspace", "members"] @ 1;
    list_walk_all_invalid: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = [[\"SENTINEL\"], true]")] => InvalidElement ["workspace", "members"] @ 1;
    list_walk_string: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = \"app\"")] => InvalidField ["workspace", "members"];
    list_walk_integer: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = 1")] => InvalidField ["workspace", "members"];
    list_walk_table: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = { app = \"SENTINEL\" }")] => InvalidField ["workspace", "members"];
    list_walk_boolean: "Cargo.toml", [("members = [\"app\", \"engine\"]", "members = true")] => InvalidField ["workspace", "members"];
    // string list: every other consumer.
    list_exclude: "Cargo.toml", [("exclude = [\"scratch\"]", "exclude = \"scratch\"")] => InvalidField ["workspace", "exclude"];
    list_exclude_element: "Cargo.toml", [("exclude = [\"scratch\"]", "exclude = [\"scratch\", 1]")] => InvalidElement ["workspace", "exclude"] @ 1;
    list_features: "app/Cargo.toml", [("features = [\"unicode\"]", "features = \"unicode\"")] => InvalidField ["dependencies", "regex", "features"];
    list_features_element: "app/Cargo.toml", [("features = [\"unicode\"]", "features = [\"unicode\", 7]")] => InvalidElement ["dependencies", "regex", "features"] @ 1;
    list_workspace_dependency_features: "Cargo.toml", [("features = [\"derive\"]", "features = [{ x = \"SENTINEL\" }]")] => InvalidElement ["workspace", "dependencies", "serde", "features"] @ 0;
    list_required_features: "app/Cargo.toml", [("required-features = [\"cli\"]", "required-features = \"cli\"")] => InvalidField ["bin", "0", "required-features"];
    list_source_inputs: "app/Cargo.toml", [("source-inputs = [\"engine/src/lib.rs\"]", "source-inputs = \"engine/src/lib.rs\"")] => InvalidField ["package", "metadata", "ci", "tests", "source-inputs"];
    list_source_inputs_element: "app/Cargo.toml", [("source-inputs = [\"engine/src/lib.rs\"]", "source-inputs = [\"engine/src/lib.rs\", \"\"]")] => InvalidElement ["package", "metadata", "ci", "tests", "source-inputs"] @ 1;

    // table list: the full walk through `[[bin]]`.
    tables_walk_integer: "app/Cargo.toml", [(BIN_BLOCK_FIND, ""), ("", "bin = 1\n")] => InvalidField ["bin"];
    tables_walk_table: "app/Cargo.toml", [(BIN_BLOCK_FIND, ""), ("", "bin = { name = \"app\" }\n")] => InvalidField ["bin"];
    tables_walk_string: "app/Cargo.toml", [(BIN_BLOCK_FIND, ""), ("", "bin = \"SENTINEL\"\n")] => InvalidField ["bin"];
    tables_walk_mixed: "app/Cargo.toml", [(BIN_BLOCK_FIND, ""), ("", "bin = [{ name = \"app\", path = \"src/main.rs\" }, 1]\n")] => InvalidElement ["bin"] @ 1;
    tables_walk_all_invalid: "app/Cargo.toml", [(BIN_BLOCK_FIND, ""), ("", "bin = [1, \"SENTINEL\"]\n")] => InvalidElement ["bin"] @ 1;
    // table list: every other consumer.
    tables_test: "app/Cargo.toml", [("[[test]]\nname = \"it\"\npath = \"tests/it.rs\"\n", ""), ("", "test = 1\n")] => InvalidField ["test"];
    tables_example: "app/Cargo.toml", [("[[example]]\nname = \"demo\"\npath = \"examples/demo.rs\"\n", ""), ("", "example = \"demo\"\n")] => InvalidField ["example"];
    tables_bench: "app/Cargo.toml", [("[[bench]]\nname = \"speed\"\npath = \"benches/speed.rs\"\nharness = false\n", ""), ("", "bench = [true]\n")] => InvalidElement ["bench"] @ 0;

    // string or dependency table: the full walk through a dev-dependency.
    dependency_walk_empty: "app/Cargo.toml", [("tempfile = \"3\"", "tempfile = \"\"")] => InvalidField ["dev-dependencies", "tempfile"];
    dependency_walk_integer: "app/Cargo.toml", [("tempfile = \"3\"", "tempfile = 3")] => InvalidField ["dev-dependencies", "tempfile"];
    dependency_walk_boolean: "app/Cargo.toml", [("tempfile = \"3\"", "tempfile = true")] => InvalidField ["dev-dependencies", "tempfile"];
    dependency_walk_array: "app/Cargo.toml", [("tempfile = \"3\"", "tempfile = [\"SENTINEL\"]")] => InvalidField ["dev-dependencies", "tempfile"];
    dependency_walk_float: "app/Cargo.toml", [("tempfile = \"3\"", "tempfile = 3.0")] => InvalidField ["dev-dependencies", "tempfile"];
    dependency_walk_datetime: "app/Cargo.toml", [("tempfile = \"3\"", "tempfile = 1979-05-27")] => InvalidField ["dev-dependencies", "tempfile"];
    // string or dependency table: every other consumer.
    dependency_normal: "app/Cargo.toml", [("engine = { workspace = true }", "engine = 1")] => InvalidField ["dependencies", "engine"];
    dependency_build: "app/Cargo.toml", [("cc = \"1\"", "cc = 1")] => InvalidField ["build-dependencies", "cc"];
    dependency_target: "app/Cargo.toml", [("libc = \"0.2\"", "libc = false")] => InvalidField ["target", "cfg(unix)", "dependencies", "libc"];
    dependency_workspace_definition: "Cargo.toml", [("engine = { path = \"engine\" }", "engine = [\"SENTINEL\"]")] => InvalidField ["workspace", "dependencies", "engine"];

    // lock version: the full walk.
    lock_version_zero: "Cargo.lock", [("version = 4", "version = 0")] => InvalidField ["version"];
    lock_version_five: "Cargo.lock", [("version = 4", "version = 5")] => InvalidField ["version"];
    lock_version_string: "Cargo.lock", [("version = 4", "version = \"4\"")] => InvalidField ["version"];
    lock_version_float: "Cargo.lock", [("version = 4", "version = 4.0")] => InvalidField ["version"];
    lock_version_boolean: "Cargo.lock", [("version = 4", "version = true")] => InvalidField ["version"];
    lock_version_array: "Cargo.lock", [("version = 4", "version = [4]")] => InvalidField ["version"];

    // lock package records: the record-list walk.
    lock_packages_whole_field: "Cargo.lock", [("*", "version = 4\npackage = 1\n")] => InvalidField ["package"];
    lock_packages_wrong_element: "Cargo.lock", [("*", "version = 4\npackage = [1]\n")] => InvalidElement ["package"] @ 0;
    lock_record_name_wrong_type: "Cargo.lock", [("name = \"engine\"", "name = 1")] => InvalidElement ["package", "name"] @ 1;
    lock_record_name_absent: "Cargo.lock", [("name = \"engine\"\n", "")] => InvalidElement ["package", "name"] @ 1;
    lock_record_version_wrong_type: "Cargo.lock", [("version = \"1.0.0\"", "version = 1")] => InvalidElement ["package", "version"] @ 2;
    lock_record_version_empty: "Cargo.lock", [("version = \"1.0.0\"", "version = \"\"")] => InvalidElement ["package", "version"] @ 2;
    lock_record_source_wrong_type: "Cargo.lock", [("source = \"registry+https://github.com/rust-lang/crates.io-index\"", "source = [\"SENTINEL\"]")] => InvalidElement ["package", "source"] @ 2;
    lock_record_invalid_locator: "Cargo.lock", [("source = \"registry+https://github.com/rust-lang/crates.io-index\"", "source = \"registry+SENTINEL-NOT-A-URL\"")] => LocatorOmitted ["package", "source"] @ 2;
    manifest_invalid_locator: "app/Cargo.toml", [("git = \"https://SENTINEL-USER", "git = \"git@SENTINEL-HOST:org/repo.git\", x = \"https://SENTINEL-USER")] => LocatorOmitted ["dependencies", "remote", "git"];
}

// Deliberately keep the root manifest short (5 lines) and place the member's
// `[dependencies]` much farther down so using the member's byte offset against
// the root text would clamp to EOF (line 6:1).
const INHERIT_BASE_ROOT: &str = "\
[workspace]
members = [\"member\"]

[workspace.dependencies]
pkg = { git = \"https://example.com/repo.git\" }
";

const INHERIT_PADDED_MEMBER: &str = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2021\"
# padding line 1
# padding line 2
# padding line 3
# padding line 4
# padding line 5
# padding line 6
# padding line 7
# padding line 8
# padding line 9

[dependencies]
pkg = { workspace = true }
";

fn analyze_workspace_pair(old_root: &str, new_root: &str, old_member: &str, new_member: &str) -> Report {
    let repo = Repo::new();
    repo.write("Cargo.toml", old_root);
    repo.write("member/Cargo.toml", old_member);
    repo.write("member/src/lib.rs", "pub fn m() {}\n");
    let base = repo.commit_all("base");
    repo.write("Cargo.toml", new_root);
    repo.write("member/Cargo.toml", new_member);
    let head = repo.commit_all("head");
    let report = repo.analyze(Comparison::Commits { base, head });
    assert_schema_valid(&report);
    report
}

type DiagTuple = (Option<SideOrBoth>, Option<String>, Option<Vec<String>>, Option<(u32, u32)>);

fn diags_of(report: &Report, code: DiagnosticCode) -> Vec<DiagTuple> {
    report
        .diagnostics
        .iter()
        .filter(|d| d.code == code)
        .map(|d| {
            (
                d.side,
                d.path.as_ref().and_then(GitPath::as_utf8).map(str::to_owned),
                d.field.clone(),
                d.location.map(|s| (s.start.line, s.start.column)),
            )
        })
        .collect()
}

/// Source conflict reached through inheritance reports the workspace
/// definition's actual field and span on the appropriate side in both
/// directions (R4-F3.1).
#[test]
fn cargo_inherited_source_conflict_uses_workspace_field_and_span_both_sides() {
    let conflict_root = INHERIT_BASE_ROOT.replace(
        "pkg = { git = \"https://example.com/repo.git\" }",
        "pkg = { path = \"member\", git = \"https://example.com/repo.git\" }",
    );
    let forward = analyze_workspace_pair(INHERIT_BASE_ROOT, &conflict_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&forward, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::New),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "path".into()]),
            Some((5, 16)),
        )]
    );
    let reversed = analyze_workspace_pair(&conflict_root, INHERIT_BASE_ROOT, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&reversed, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::Old),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "path".into()]),
            Some((5, 16)),
        )]
    );
}

/// Source omission for an inherited Git dependency collapses to one diagnostic
/// on the workspace definition's actual field and value span (R4-F3.2).
#[test]
fn cargo_inherited_git_locator_omission_uses_workspace_field_and_span() {
    let bad_git_root = INHERIT_BASE_ROOT.replace(
        "git = \"https://example.com/repo.git\"",
        "git = \"invalid-locator\"",
    );
    let git_report = analyze_workspace_pair(INHERIT_BASE_ROOT, &bad_git_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&git_report, DiagnosticCode::LocatorOmitted),
        vec![(
            Some(SideOrBoth::New),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "git".into()]),
            Some((5, 15)),
        )]
    );
    for change in &git_report.dependency_changes {
        if let DependencyChange::Manifest(m) = change {
            assert_eq!(m.new.as_ref().and_then(|f| f.locator.as_deref()), None);
        }
    }
}

/// Source omission for an inherited registry-index collapses to one diagnostic
/// on the workspace definition's actual field and value span (R4-F3.3).
#[test]
fn cargo_inherited_registry_index_locator_omission_uses_workspace_field_and_span() {
    let bad_index_root = INHERIT_BASE_ROOT.replace(
        "git = \"https://example.com/repo.git\"",
        "version = \"1\", registry-index = \"invalid-locator\"",
    );
    let index_report = analyze_workspace_pair(INHERIT_BASE_ROOT, &bad_index_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&index_report, DiagnosticCode::LocatorOmitted),
        vec![(
            Some(SideOrBoth::New),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "registry-index".into()]),
            Some((5, 41)),
        )]
    );
}

/// Workspace definition forbidden `optional = true` emits separate
/// `["workspace", "dependencies", ...]` segments (R4-F3.4).
#[test]
fn cargo_workspace_definition_forbidden_optional_uses_separate_segments() {
    let optional_root = INHERIT_BASE_ROOT.replace(
        "git = \"https://example.com/repo.git\"",
        "git = \"https://example.com/repo.git\", optional = true",
    );
    let optional_report = analyze_workspace_pair(INHERIT_BASE_ROOT, &optional_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&optional_report, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::New),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "optional".into()]),
            Some((5, 58)),
        )]
    );
}

/// Direct declarations across normal, dev, build, and target tables keep the
/// declaring manifest and emit the actual key for omitted locators.
#[test]
fn cargo_direct_dependency_tables_use_declaring_manifest_and_actual_locator_key() {
    let direct_member = format!(
        "{INHERIT_PADDED_MEMBER}\
         bad_git = {{ git = \"invalid-locator\" }}\n\
         bad_idx = {{ version = \"1\", registry-index = \"invalid-locator\" }}\n\
         n = {{ path = \".\", git = \"https://example.com/r.git\" }}\n\
         [dev-dependencies]\n\
         d = {{ path = \".\", git = \"https://example.com/r.git\" }}\n\
         [build-dependencies]\n\
         b = {{ path = \".\", git = \"https://example.com/r.git\" }}\n\
         [target.'cfg(unix)'.dependencies]\n\
         t = {{ path = \".\", git = \"https://example.com/r.git\" }}\n\
         [target.'cfg(unix)'.dev-dependencies]\n\
         td = {{ path = \".\", git = \"https://example.com/r.git\" }}\n\
         [target.'cfg(unix)'.build-dependencies]\n\
         tb = {{ path = \".\", git = \"https://example.com/r.git\" }}\n"
    );
    let direct_report = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, INHERIT_PADDED_MEMBER, &direct_member);
    assert_eq!(
        diags_of(&direct_report, DiagnosticCode::LocatorOmitted),
        vec![
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "bad_git".into(), "git".into()]),
                Some((17, 19)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "bad_idx".into(), "registry-index".into()]),
                Some((18, 45)),
            ),
        ]
    );
    assert_eq!(
        diags_of(&direct_report, DiagnosticCode::InvalidField),
        vec![
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "n".into(), "path".into()]),
                Some((19, 14)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dev-dependencies".into(), "d".into(), "path".into()]),
                Some((21, 14)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["build-dependencies".into(), "b".into(), "path".into()]),
                Some((23, 14)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "dependencies".into(), "t".into(), "path".into()]),
                Some((25, 14)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "dev-dependencies".into(), "td".into(), "path".into()]),
                Some((27, 15)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "build-dependencies".into(), "tb".into(), "path".into()]),
                Some((29, 15)),
            ),
        ]
    );
}

/// Shape validation controls (`git = 123`, `git = ""`) keep the workspace
/// definition's field and span (R4-F3.6).
#[test]
fn cargo_inherited_shape_controls_keep_workspace_field_and_span() {
    let bad_type_root = INHERIT_BASE_ROOT.replace("git = \"https://example.com/repo.git\"", "git = 123");
    let bad_type = analyze_workspace_pair(INHERIT_BASE_ROOT, &bad_type_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&bad_type, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::New),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "git".into()]),
            Some((5, 15)),
        )]
    );
    let empty_git_root = INHERIT_BASE_ROOT.replace("git = \"https://example.com/repo.git\"", "git = \"\"");
    let empty_git = analyze_workspace_pair(INHERIT_BASE_ROOT, &empty_git_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert_eq!(
        diags_of(&empty_git, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::New),
            Some("Cargo.toml".to_owned()),
            Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "git".into()]),
            Some((5, 15)),
        )]
    );
}

/// Valid Git inheritance control and absent workspace definition keep their
/// attribution (R4-F3.6).
#[test]
fn cargo_inherited_valid_and_missing_definition_controls_keep_attribution() {
    let valid_member = format!("{INHERIT_PADDED_MEMBER}# valid control edit\n");
    let valid_control = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, INHERIT_PADDED_MEMBER, &valid_member);
    assert!(valid_control.diagnostics.is_empty(), "{:#?}", valid_control.diagnostics);

    let missing_def_root = "[workspace]\nmembers = [\"member\"]\n\n[workspace.dependencies]\n";
    let missing_def = analyze_workspace_pair(INHERIT_BASE_ROOT, missing_def_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    assert!(
        missing_def.limits.iter().any(|l| {
            l.code == LimitCode::UnresolvedInheritance
                && l.path == Some(GitPath::from("member/Cargo.toml"))
                && l.location.map(|s| s.start.line) == Some(16)
        }),
        "{:#?}",
        missing_def.limits
    );
}

/// Inherited external and unresolved path limits keep the proper root and
/// member declaration spans (R4-F3.7).
#[test]
fn cargo_inherited_path_limits_keep_root_and_member_spans() {
    let external_root = INHERIT_BASE_ROOT.replace("git = \"https://example.com/repo.git\"", "path = \"../outside\"");
    let external = analyze_workspace_pair(INHERIT_BASE_ROOT, &external_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    let ext_locs: Vec<_> = external
        .limits
        .iter()
        .filter(|l| l.code == LimitCode::ExternalDependency)
        .map(|l| (l.path.as_ref().and_then(GitPath::as_utf8), l.location.map(|s| s.start.line)))
        .collect();
    assert_eq!(ext_locs, vec![(Some("Cargo.toml"), Some(5)), (Some("member/Cargo.toml"), Some(16))]);

    let unresolved_root = INHERIT_BASE_ROOT.replace("git = \"https://example.com/repo.git\"", "path = \"no_such_member\"");
    let unresolved = analyze_workspace_pair(INHERIT_BASE_ROOT, &unresolved_root, INHERIT_PADDED_MEMBER, INHERIT_PADDED_MEMBER);
    let unresolved_locs: Vec<_> = unresolved
        .limits
        .iter()
        .filter(|l| l.code == LimitCode::UnresolvedPathDependency)
        .map(|l| (l.path.as_ref().and_then(GitPath::as_utf8), l.location.map(|s| s.start.line)))
        .collect();
    assert_eq!(unresolved_locs, vec![(Some("Cargo.toml"), Some(5)), (Some("member/Cargo.toml"), Some(16))]);
}

/// Rejected member override beside `workspace = true` points to the member
/// declaration (R4-F3.7).
#[test]
fn cargo_inherited_member_override_keeps_member_attribution() {
    let override_member = INHERIT_PADDED_MEMBER.replace(
        "pkg = { workspace = true }",
        "pkg = { workspace = true, version = \"1\" }",
    );
    let override_report = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, INHERIT_PADDED_MEMBER, &override_member);
    assert_eq!(
        diags_of(&override_report, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::New),
            Some("member/Cargo.toml".to_owned()),
            Some(vec!["dependencies".into(), "pkg".into(), "version".into()]),
            Some((16, 37)),
        )]
    );
}

/// Multiline edition-2024 `default_features` / `default-features` semantic
/// diagnostics emit the authored key spelling and the value's span on both
/// sides, across direct, inherited, and target-conditioned tables (R5-F4.1–.3).
#[test]
fn cargo_multiline_inherited_default_features_uses_authored_key_and_value_span() {
    let base_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
[dependencies.pkg]
workspace = true
";
    let bad_member = format!("{base_member}default_features = false\n");
    let forward = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, base_member, &bad_member);
    assert_eq!(
        diags_of(&forward, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::New),
            Some("member/Cargo.toml".to_owned()),
            Some(vec!["dependencies".into(), "pkg".into(), "default_features".into()]),
            Some((7, 20)),
        )]
    );
    let reversed = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, &bad_member, base_member);
    assert_eq!(
        diags_of(&reversed, DiagnosticCode::InvalidField),
        vec![(
            Some(SideOrBoth::Old),
            Some("member/Cargo.toml".to_owned()),
            Some(vec!["dependencies".into(), "pkg".into(), "default_features".into()]),
            Some((7, 20)),
        )]
    );

    // Target-conditioned inherited `default_features = false`, direct
    // `default_features = false`, inherited `default-features = false`, both
    // spellings together, and wrong-type `"false"`.
    let combined_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
[target.'cfg(unix)'.dependencies.pkg]
workspace = true
default_features = false
[dependencies.direct]
version = \"1\"
default_features = false
[dependencies.hyphen]
workspace = true
default-features = false
[dependencies.both]
workspace = true
default-features = false
default_features = false
[dependencies.wrong]
workspace = true
default_features = \"false\"
";
    let root_with_defs = "\
[workspace]
members = [\"member\"]
[workspace.dependencies]
pkg = { git = \"https://example.com/repo.git\" }
hyphen = { git = \"https://example.com/repo.git\" }
both = { git = \"https://example.com/repo.git\" }
wrong = { git = \"https://example.com/repo.git\" }
";
    let report = analyze_workspace_pair(root_with_defs, root_with_defs, base_member, combined_member);
    assert_eq!(
        diags_of(&report, DiagnosticCode::InvalidField),
        vec![
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "dependencies".into(), "pkg".into(), "default_features".into()]),
                Some((7, 20)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "direct".into(), "default_features".into()]),
                Some((10, 20)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "hyphen".into(), "default-features".into()]),
                Some((13, 20)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "both".into(), "default-features".into()]),
                Some((16, 20)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "wrong".into(), "default_features".into()]),
                Some((20, 20)),
            ),
        ]
    );
    assert_eq!(
        diags_of(&report, DiagnosticCode::DuplicateKey),
        vec![(
            Some(SideOrBoth::New),
            Some("member/Cargo.toml".to_owned()),
            Some(vec!["dependencies".into(), "both".into(), "default_features".into()]),
            Some((17, 20)),
        )]
    );

    // Edition-2021 control: `default_features = false` produces no error.
    let e2021_base = base_member.replace("2024", "2021");
    let e2021_member = bad_member.replace("2024", "2021");
    let e2021 = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, &e2021_base, &e2021_member);
    assert!(e2021.diagnostics.is_empty(), "{:#?}", e2021.diagnostics);
}

const DEFAULT_FEATURES_WORKSPACE: &str = "[workspace]\nmembers = [\"member\"]\n\n";
const DEFAULT_FEATURES_DEFINITION: &str = "[workspace.dependencies.pkg]\nversion = \"1\"\n";
const DEFAULT_FEATURES_PACKAGE: &str = "[package]\nname = \"member\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n";
const DEFAULT_FEATURES_MEMBER: &str = "[dependencies.pkg]\nworkspace = true\n";

fn default_feature_changes(report: &Report) -> Vec<(&str, &str, Option<Tristate>, Option<Tristate>)> {
    report.dependency_changes.iter().map(|change| {
        let DependencyChange::Manifest(change) = change else { panic!("expected a manifest dependency") };
        (
            change.new_manifest.as_ref().or(change.old_manifest.as_ref())
                .and_then(GitPath::as_utf8).expect("fixture manifest"),
            change.alias.as_str(),
            change.old.as_ref().map(|facts| facts.default_features),
            change.new.as_ref().map(|facts| facts.default_features),
        )
    }).collect()
}

fn member_default_diagnostic(side: SideOrBoth) -> DiagTuple {
    (
        Some(side),
        Some("member/Cargo.toml".into()),
        Some(key(&["dependencies", "pkg", "default_features"])),
        Some((8, 20)),
    )
}

fn definition_default_diagnostic(side: SideOrBoth, spelling: &str, line: u32) -> DiagTuple {
    (
        Some(side),
        Some("Cargo.toml".into()),
        Some(key(&["workspace", "dependencies", "pkg", spelling])),
        Some((line, 20)),
    )
}

#[test]
fn cargo_multiline_member_legacy_default_features_keeps_value_location_for_each_definition_shape() {
    let definition = format!("{DEFAULT_FEATURES_WORKSPACE}{DEFAULT_FEATURES_DEFINITION}");
    let malformed = format!("{definition}default-features = 1\n");
    let member = format!("{DEFAULT_FEATURES_PACKAGE}{DEFAULT_FEATURES_MEMBER}default_features = true\n");
    for (root, supply, malformed) in [
        (definition.as_str(), true, false),
        (DEFAULT_FEATURES_WORKSPACE, false, false),
        (malformed.as_str(), true, true),
    ] {
        let report = analyze_workspace_pair(root, root, DEFAULT_FEATURES_PACKAGE, &member);
        let mut expected = Vec::new();
        if malformed {
            expected.push(definition_default_diagnostic(SideOrBoth::Old, "default-features", 6));
            expected.push(definition_default_diagnostic(SideOrBoth::New, "default-features", 6));
        }
        expected.push(member_default_diagnostic(SideOrBoth::New));
        assert_eq!(diags_of(&report, DiagnosticCode::InvalidField), expected);
        assert_eq!(
            default_feature_changes(&report),
            [("member/Cargo.toml", "pkg", None, Some(Tristate::Unestablished))]
        );
        assert_eq!(report.limits.iter().any(|limit| {
            limit.code == LimitCode::UnresolvedInheritance
                && limit.side == Some(SideOrBoth::New)
                && limit.path.as_ref().and_then(GitPath::as_utf8) == Some("member/Cargo.toml")
        }), !supply);
    }
}

#[test]
fn cargo_multiline_member_legacy_default_features_keeps_diagnostic_beside_rejected_selectors() {
    let root = format!("{DEFAULT_FEATURES_WORKSPACE}{DEFAULT_FEATURES_DEFINITION}");
    for (selector, inheritance_unknown) in [("false", false), ("123", true)] {
        let member = format!("{DEFAULT_FEATURES_PACKAGE}[dependencies.pkg]\nworkspace = {selector}\ndefault_features = true\n");
        let report = analyze_workspace_pair(&root, &root, DEFAULT_FEATURES_PACKAGE, &member);
        assert_eq!(
            diags_of(&report, DiagnosticCode::InvalidField),
            [
                (
                    Some(SideOrBoth::New),
                    Some("member/Cargo.toml".into()),
                    Some(key(&["dependencies", "pkg", "workspace"])),
                    Some((7, 13)),
                ),
                member_default_diagnostic(SideOrBoth::New),
            ]
        );
        assert_eq!(
            default_feature_changes(&report),
            [("member/Cargo.toml", "pkg", None, Some(Tristate::Unestablished))]
        );
        assert_eq!(
            report.limits.iter().any(|limit| limit.code == LimitCode::UnresolvedInheritance),
            inheritance_unknown
        );
    }
}

#[test]
fn cargo_multiline_workspace_legacy_default_features_uses_consumer_edition_and_declaring_span() {
    let canonical = format!("{DEFAULT_FEATURES_WORKSPACE}{DEFAULT_FEATURES_DEFINITION}default-features = false\n");
    let legacy = canonical.replace("default-features", "default_features");
    let member = format!("{DEFAULT_FEATURES_PACKAGE}{DEFAULT_FEATURES_MEMBER}default-features = true\n");
    for (old, new, side, before, after) in [
        (&canonical, &legacy, SideOrBoth::New, Tristate::True, Tristate::Unestablished),
        (&legacy, &canonical, SideOrBoth::Old, Tristate::Unestablished, Tristate::True),
    ] {
        let report = analyze_workspace_pair(old, new, &member, &member);
        assert_eq!(
            diags_of(&report, DiagnosticCode::InvalidField),
            [definition_default_diagnostic(side, "default_features", 6)]
        );
        assert_eq!(default_feature_changes(&report), [("member/Cargo.toml", "pkg", Some(before), Some(after))]);
    }
}

#[test]
fn cargo_multiline_workspace_legacy_default_features_does_not_use_root_package_edition() {
    let root_package = "[package]\nname = \"root\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n";
    let definition = format!("{root_package}{DEFAULT_FEATURES_WORKSPACE}{DEFAULT_FEATURES_DEFINITION}");
    let canonical = format!("{definition}default-features = true\n");
    let legacy = format!("{definition}default_features = false\n");
    let member = format!("{DEFAULT_FEATURES_PACKAGE}{DEFAULT_FEATURES_MEMBER}").replace("2024", "2021");
    let root_change = ("Cargo.toml", "pkg", Some(Tristate::True), Some(Tristate::False));
    let inherited_change = ("member/Cargo.toml", "pkg", Some(Tristate::True), Some(Tristate::False));
    let inherited = analyze_workspace_pair(&canonical, &legacy, &member, &member);
    assert!(inherited.diagnostics.is_empty(), "{:#?}", inherited.diagnostics);
    assert_eq!(default_feature_changes(&inherited), [root_change, inherited_change]);
    let unused = analyze_workspace_pair(&canonical, &legacy, DEFAULT_FEATURES_PACKAGE, DEFAULT_FEATURES_PACKAGE);
    assert!(unused.diagnostics.is_empty(), "{:#?}", unused.diagnostics);
    assert_eq!(default_feature_changes(&unused), [root_change]);
}

#[test]
fn cargo_multiline_legacy_default_features_is_unestablished_in_an_unrecognized_edition() {
    let root = format!(
        "{DEFAULT_FEATURES_WORKSPACE}{DEFAULT_FEATURES_DEFINITION}default_features = false\n\
        [workspace.dependencies.member_only]\nversion = \"1\"\n"
    );
    let older = format!(
        "{DEFAULT_FEATURES_PACKAGE}{DEFAULT_FEATURES_MEMBER}\
        [dependencies.direct]\nversion = \"1\"\ndefault_features = false\n\
        [dependencies.member_only]\nworkspace = true\ndefault_features = true\n"
    ).replace("2024", "2021");
    let wrong_type = (
        Some(SideOrBoth::New),
        Some("member/Cargo.toml".into()),
        Some(key(&["package", "edition"])),
        Some((4, 11)),
    );
    for (edition, expected) in [("\"2099\"", vec![]), ("2099", vec![wrong_type])] {
        let unknown = older.replace("\"2021\"", edition);
        let report = analyze_workspace_pair(&root, &root, &older, &unknown);
        assert_eq!(diags_of(&report, DiagnosticCode::InvalidField), expected);
        assert_eq!(default_feature_changes(&report), [
            ("member/Cargo.toml", "direct", Some(Tristate::False), Some(Tristate::Unestablished)),
            ("member/Cargo.toml", "member_only", Some(Tristate::True), Some(Tristate::Unestablished)),
            ("member/Cargo.toml", "pkg", Some(Tristate::False), Some(Tristate::Unestablished)),
        ]);
    }
}

#[test]
fn cargo_multiline_workspace_legacy_default_features_keeps_value_diagnostic_beside_rejected_definition_selector() {
    let definition = format!("{DEFAULT_FEATURES_WORKSPACE}{DEFAULT_FEATURES_DEFINITION}");
    let old = format!("{definition}default-features = false\n");
    let new = format!("{definition}workspace = 123\ndefault_features = false\n");
    let member = format!("{DEFAULT_FEATURES_PACKAGE}{DEFAULT_FEATURES_MEMBER}");
    let report = analyze_workspace_pair(&old, &new, &member, &member);
    assert_eq!(
        diags_of(&report, DiagnosticCode::InvalidField),
        [
            (
                Some(SideOrBoth::New),
                Some("Cargo.toml".into()),
                Some(key(&["workspace", "dependencies", "pkg", "workspace"])),
                Some((6, 13)),
            ),
            definition_default_diagnostic(SideOrBoth::New, "default_features", 7),
        ]
    );
    assert_eq!(default_feature_changes(&report), [
        ("Cargo.toml", "pkg", Some(Tristate::False), Some(Tristate::Unestablished)),
        ("member/Cargo.toml", "pkg", Some(Tristate::False), Some(Tristate::Unestablished)),
    ]);
    assert!(report.limits.iter().any(|limit| {
        limit.code == LimitCode::UnresolvedInheritance
            && limit.side == Some(SideOrBoth::New)
            && limit.path.as_ref().and_then(GitPath::as_utf8) == Some("member/Cargo.toml")
    }));
}

/// Expanded multiline semantic dependency checks (`version` override beside
/// `workspace = true`, direct `workspace = false`, and workspace definition
/// `optional = true`) locate each named value's span (R5-F4.4).
#[test]
fn cargo_multiline_semantic_dependency_fields_use_value_spans() {
    let base_root = "\
[workspace]
members = [\"member\"]
[workspace.dependencies.pkg]
git = \"https://example.com/repo.git\"
";
    let bad_root = format!("{base_root}optional = true\n");
    let base_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
[dependencies.pkg]
workspace = true
";
    let bad_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
[dependencies.pkg]
workspace = true
version = \"1\"
[dependencies.direct]
path = \".\"
workspace = false
";
    let report = analyze_workspace_pair(base_root, &bad_root, base_member, bad_member);
    assert_eq!(
        diags_of(&report, DiagnosticCode::InvalidField),
        vec![
            (
                Some(SideOrBoth::New),
                Some("Cargo.toml".to_owned()),
                Some(vec!["workspace".into(), "dependencies".into(), "pkg".into(), "optional".into()]),
                Some((5, 12)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "pkg".into(), "version".into()]),
                Some((7, 11)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dependencies".into(), "direct".into(), "workspace".into()]),
                Some((10, 13)),
            ),
        ]
    );
}

/// Edition-2024 legacy underscore dependency tables emit one diagnostic per
/// table at the table header, while child source conflicts and locator
/// omissions keep their own field and value spans (R5-F4.5, R5-F4.6).
#[test]
fn cargo_edition_2024_legacy_dependency_table_diagnoses_table_once() {
    let base_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
";
    let legacy_member = "\
[package]
name = \"member\"
version = \"0.1.0\"
edition = \"2024\"
[dev_dependencies]
a = \"1\"
b = \"2\"
[build_dependencies]
bad = { version = \"1\", registry-index = \"invalid\" }
[target.'cfg(unix)'.dev_dependencies]
c = { path = \".\", git = \"https://example.com/r.git\" }
[target.'cfg(unix)'.build_dependencies]
d = \"1\"
e = \"2\"
";
    let report = analyze_workspace_pair(INHERIT_BASE_ROOT, INHERIT_BASE_ROOT, base_member, legacy_member);
    assert_eq!(
        diags_of(&report, DiagnosticCode::InvalidField),
        vec![
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["dev_dependencies".into()]),
                Some((5, 2)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["build_dependencies".into()]),
                Some((8, 2)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "dev_dependencies".into()]),
                Some((10, 21)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "dev_dependencies".into(), "c".into(), "path".into()]),
                Some((11, 14)),
            ),
            (
                Some(SideOrBoth::New),
                Some("member/Cargo.toml".to_owned()),
                Some(vec!["target".into(), "cfg(unix)".into(), "build_dependencies".into()]),
                Some((12, 21)),
            ),
        ]
    );
    assert_eq!(
        diags_of(&report, DiagnosticCode::LocatorOmitted),
        vec![(
            Some(SideOrBoth::New),
            Some("member/Cargo.toml".to_owned()),
            Some(vec!["build_dependencies".into(), "bad".into(), "registry-index".into()]),
            Some((9, 41)),
        )]
    );
}

fn manifest_record<'a>(cell: &'a Cell, manifest: &str, alias: &str) -> &'a ManifestDependencyChange {
    let found: Vec<&ManifestDependencyChange> = cell
        .report
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Manifest(record)
                if record.alias == alias && (utf8(&record.new_manifest) == Some(manifest) || utf8(&record.old_manifest) == Some(manifest)) =>
            {
                Some(record)
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{alias} in {manifest}: {}", cell.json);
    found[0]
}

fn owner_of(cell: &Cell, path: &str) -> Option<(Membership, Option<String>)> {
    let row = cell.report.files.iter().find(|row| utf8(&row.new_path) == Some(path))?;
    let owner = row.owners.as_ref()?.new.as_ref()?;
    Some((owner.membership, owner.package.clone()))
}

fn cargo_limits(cell: &Cell) -> Vec<(LimitCode, Option<String>)> {
    cell.report
        .limits
        .iter()
        .filter(|limit| limit.analysis == Analysis::Cargo)
        .map(|limit| (limit.code, utf8(&limit.path).map(str::to_owned)))
        .collect()
}

#[test]
fn cargo_control_is_clean_and_fully_established() {
    let bench = cargo_bench();
    let cell = bench.cell(&[("app/src/lib.rs", Some("pub fn app() { 1; }\n")), ("engine/src/lib.rs", Some("pub fn engine() { 1; }\n"))]);
    assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
    assert!(cargo_limits(&cell).is_empty(), "{}", cell.json);
    assert_eq!(owner_of(&cell, "app/src/lib.rs"), Some((Membership::Member, Some("app".into()))));
    assert_eq!(owner_of(&cell, "engine/src/lib.rs"), Some((Membership::Member, Some("engine".into()))));
    // The inherited path dependency and the declared source input both
    // reach `app` from the changed `engine`.
    let to_app: Vec<Origin> = cell
        .report
        .relationships
        .iter()
        .filter(|rel| rel.side == Side::New && rel.to.package.as_deref() == Some("app"))
        .map(|rel| rel.origin)
        .collect();
    assert_eq!(to_app, vec![Origin::CargoDeclared, Origin::Candidate], "{}", cell.json);
}

#[test]
fn cargo_valid_shapes_and_explicit_empty_collections_produce_no_diagnostics() {
    let bench = cargo_bench();
    let app = |swaps: &[(&str, &str)]| edited(APP, swaps);
    let root = |swaps: &[(&str, &str)]| edited(ROOT, swaps);
    let lock = |swaps: &[(&str, &str)]| edited(LOCK, swaps);
    let cells: Vec<(&str, String)> = vec![
        ("app/Cargo.toml", app(&[(LIB_BLOCK_FIND, "")])),
        ("app/Cargo.toml", app(&[(LIB_BLOCK_FIND, "[lib]\n\n")])),
        ("app/Cargo.toml", app(&[(BIN_BLOCK_FIND, ""), ("", "bin = []\n")])),
        ("app/Cargo.toml", app(&[("optional = true, ", "")])),
        ("app/Cargo.toml", app(&[("optional = true", "optional = false")])),
        ("app/Cargo.toml", app(&[("tempfile = \"3\"", "tempfile = { version = \"3\" }")])),
        ("app/Cargo.toml", app(&[("features = [\"unicode\"]", "features = []")])),
        ("app/Cargo.toml", app(&[("source-inputs = [\"engine/src/lib.rs\"]", "source-inputs = []")])),
        ("app/Cargo.toml", app(&[("[dev-dependencies]\ntempfile = \"3\"\n", "[dev-dependencies]\n")])),
        ("Cargo.toml", root(&[("exclude = [\"scratch\"]\n", "")])),
        ("Cargo.toml", root(&[("exclude = [\"scratch\"]", "exclude = []")])),
        ("Cargo.lock", lock(&[("version = 4\n", "")])),
        ("Cargo.lock", lock(&[("version = 4", "version = 1")])),
        ("Cargo.lock", lock(&[("version = 4", "version = 3")])),
        ("Cargo.lock", "version = 4\npackage = []\n".to_owned()),
    ];
    for (path, text) in cells {
        // Restore every control first; the cell's own edit is written last.
        let cell = bench.cell(&[("Cargo.toml", Some(ROOT)), ("app/Cargo.toml", Some(APP)), ("Cargo.lock", Some(LOCK)), (path, Some(&text))]);
        assert!(cell.report.diagnostics.is_empty(), "{path}: {text}\n{}", cell.json);
        assert!(
            !cargo_limits(&cell).iter().any(|(code, _)| *code == LimitCode::LockResolutionUnestablished || *code == LimitCode::TargetUnknown),
            "{path}: {text}\n{}",
            cell.json
        );
    }
}

// ---------------------------------------------------------------------------
// Cargo field exceptions: absent and empty values that are valid

fn limit_at(cell: &Cell, code: LimitCode, path: &str) -> bool {
    cell.report.limits.iter().any(|limit| {
        limit.code == code && utf8(&limit.path) == Some(path) && limit.side == Some(SideOrBoth::New) && limit.location.is_some()
    })
}

#[test]
fn cargo_exception_virtual_and_non_package_manifests_own_nothing() {
    let bench = cargo_bench();
    let cell = bench.cell(&[("README.txt", Some("x\n")), ("tools/Cargo.toml", Some("[patch.crates-io]\n")), ("tools/notes.txt", Some("x\n"))]);
    assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
    for path in ["README.txt", "tools/notes.txt", "tools/Cargo.toml"] {
        assert_eq!(owner_of(&cell, path), None, "{path}: {}", cell.json);
    }
}

#[test]
fn cargo_exception_absent_and_empty_collections_are_distinguishable() {
    let bench = cargo_bench();
    let config = |cell: &Cell, path: &str| -> Vec<(Vec<String>, ConfigChangeKind)> {
        cell.report
            .config_changes
            .iter()
            .filter(|change| utf8(&change.new_path) == Some(path))
            .map(|change| (change.key.clone(), change.change))
            .collect()
    };
    // `members = []` and no `members` both claim nothing, so nothing is a
    // member, but the structural diff tells them apart.
    for (members, change) in [("members = []", ConfigChangeKind::ValueChanged), ("", ConfigChangeKind::Removed)] {
        let root = edited(ROOT, &[("members = [\"app\", \"engine\"]", members)]);
        let cell = bench.cell(&[("Cargo.toml", Some(&root)), ("app/src/lib.rs", Some("pub fn app() { 1; }\n"))]);
        assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
        assert_eq!(config(&cell, "Cargo.toml"), vec![(key(&["workspace", "members"]), change)], "{}", cell.json);
        assert_eq!(owner_of(&cell, "app/src/lib.rs"), Some((Membership::Unestablished, Some("app".into()))));
        assert!(cell.has_limit(LimitCode::MembershipUnestablished, "app/Cargo.toml"), "{}", cell.json);
    }
    bench.cell(&[("Cargo.toml", Some(ROOT))]);

    for (table, changed_key) in [("[dev-dependencies]\n", key(&["dev-dependencies", "tempfile"])), ("", key(&["dev-dependencies"]))] {
        let app = edited(APP, &[("[dev-dependencies]\ntempfile = \"3\"\n", table)]);
        let cell = bench.cell(&[("app/Cargo.toml", Some(&app))]);
        assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
        assert_eq!(config(&cell, "app/Cargo.toml"), vec![(changed_key, ConfigChangeKind::Removed)], "{}", cell.json);
        assert_eq!(manifest_record(&cell, "app/Cargo.toml", "tempfile").change, change_detection::report::ManifestChangeKind::Removed);
    }
}

#[test]
fn cargo_exception_omitted_booleans_follow_cargo_defaults() {
    let bench = cargo_bench();
    let app = edited(APP, &[("tempfile = \"3\"", "tempfile = \"4\""), ("optional = true, default-features = true, ", "")]);
    let cell = bench.cell(&[("app/Cargo.toml", Some(&app))]);
    let tempfile = manifest_record(&cell, "app/Cargo.toml", "tempfile").new.clone().expect("facts");
    assert_eq!((tempfile.package.as_str(), tempfile.requirement.as_deref()), ("tempfile", Some("4")));
    assert_eq!((tempfile.optional, tempfile.default_features, tempfile.workspace_inherited), (Tristate::False, Tristate::True, false));
    assert_eq!(tempfile.declared_fields, vec![change_detection::report::DeclaredField::Version]);
    // Dropping an explicit `optional = true` and `default-features = true`
    // changes only optionality: `true` is the default-features default.
    let regex = manifest_record(&cell, "app/Cargo.toml", "regex");
    assert_eq!(regex.changed_fields, Some(vec![change_detection::report::ChangedField::Optional]), "{}", cell.json);

    // Auto discovery defaults on when the flag is absent.
    let tool_test = "#[test]\nfn tool() {}\n";
    let app = edited(APP, &[("autobins = true\n", "")]);
    let cell = bench.cell(&[("app/Cargo.toml", Some(&app)), ("app/src/bin/tool.rs", Some(tool_test))]);
    let targets: Vec<(TargetKind, String)> =
        cell.report.test_changes.iter().flat_map(|test| test.targets.iter().map(|target| (target.kind, target.name.clone()))).collect();
    assert_eq!(targets, vec![(TargetKind::Bin, "tool".to_owned())], "{}", cell.json);
    bench.cell(&[("app/Cargo.toml", Some(APP)), ("app/src/bin/tool.rs", None)]);

    // An explicit `[[bin]]` turns bin discovery off in edition 2015 only.
    for (edition, discovered) in [("2015", false), ("2021", true)] {
        let engine = format!("{}\n[[bin]]\nname = \"cli\"\npath = \"src/cli.rs\"\n", ENGINE.replace("2021", edition));
        let cell = bench.cell(&[
            ("engine/Cargo.toml", Some(&engine)),
            ("engine/src/cli.rs", Some("fn main() {}\n")),
            ("engine/src/bin/extra.rs", Some(tool_test)),
        ]);
        let found = cell.report.test_changes.iter().any(|test| test.targets.iter().any(|target| target.name == "extra"));
        assert_eq!(found, discovered, "{edition}: {}", cell.json);
        assert_eq!(cell.has_limit(LimitCode::TargetUnknown, "engine/src/bin/extra.rs"), !discovered, "{edition}: {}", cell.json);
    }
}

#[test]
fn cargo_exception_inheritance_needs_a_matching_workspace_value() {
    let bench = cargo_bench();
    for (find, replace) in [("version = \"0.1.0\"\n", ""), ("edition = \"2021\"\n", ""), ("[workspace.package]\nversion = \"0.1.0\"\nedition = \"2021\"\n\n", "")] {
        let cell = bench.cell(&[("Cargo.toml", Some(&edited(ROOT, &[(find, replace)])))]);
        assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
        assert!(limit_at(&cell, LimitCode::UnresolvedInheritance, "app/Cargo.toml"), "{find:?}: {}", cell.json);
    }
    let root = edited(ROOT, &[("serde = { version = \"1.0\", default-features = false, features = [\"derive\"] }\n", "")]);
    let cell = bench.cell(&[("Cargo.toml", Some(&root))]);
    assert!(limit_at(&cell, LimitCode::UnresolvedInheritance, "app/Cargo.toml"), "{}", cell.json);
    let serde = manifest_record(&cell, "app/Cargo.toml", "serde").new.clone().expect("facts");
    assert_eq!((serde.source_class, serde.workspace_inherited, serde.requirement), (change_detection::report::SourceClass::Unresolved, true, None));
    assert_eq!(serde.default_features, Tristate::Unestablished);
}

#[test]
fn cargo_exception_dependency_package_and_source_defaults() {
    let bench = cargo_bench();
    let app = edited(APP, &[("engine = { workspace = true }", "engine = { path = \"../engine\" }")]);
    let cell = bench.cell(&[("app/Cargo.toml", Some(&app))]);
    assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
    let engine = manifest_record(&cell, "app/Cargo.toml", "engine").new.clone().expect("facts");
    assert_eq!((engine.package.as_str(), engine.requirement.as_deref()), ("engine", None));
    assert_eq!((engine.source_class, engine.locator.as_deref()), (change_detection::report::SourceClass::PathInternal, Some("engine")));
    assert_eq!(engine.internal_target.as_ref().and_then(|target| target.manifest.as_utf8()), Some("engine/Cargo.toml"));
    assert_eq!(engine.declared_fields, vec![change_detection::report::DeclaredField::Source]);
}

#[test]
fn cargo_exception_target_names_and_paths_follow_conventions() {
    let bench = cargo_bench();
    let unknown = |cell: &Cell| limit_at(cell, LimitCode::TargetUnknown, "app/Cargo.toml");
    // A `[lib]` without a name takes the package's; a test without a path
    // has a conventional root.
    let app = edited(APP, &[("name = \"app\"\npath = \"src/lib.rs\"\n", "path = \"src/lib.rs\"\n"), ("path = \"tests/it.rs\"\n", "")]);
    let cell = bench.cell(&[("app/Cargo.toml", Some(&app)), ("app/src/lib.rs", Some("#[test]\nfn lib_test() {}\n"))]);
    assert!(cell.report.diagnostics.is_empty() && !unknown(&cell), "{}", cell.json);
    let targets: Vec<&str> = cell.report.test_changes.iter().flat_map(|test| test.targets.iter().map(|target| target.name.as_str())).collect();
    assert_eq!(targets, vec!["app"], "{}", cell.json);
    // A bin has no default name, and a test without a path or file has no root.
    for swap in [("name = \"app\"\npath = \"src/main.rs\"\n", "path = \"src/main.rs\"\n"), ("name = \"it\"\npath = \"tests/it.rs\"\n", "name = \"nope\"\n")] {
        let cell = bench.cell(&[("app/Cargo.toml", Some(&edited(APP, &[swap]))), ("app/src/lib.rs", Some("pub fn app() {}\n"))]);
        assert!(cell.report.diagnostics.is_empty(), "{}", cell.json);
        assert!(unknown(&cell), "{swap:?}: {}", cell.json);
    }
}

#[test]
fn cargo_exception_spelling_is_validated_before_defaults() {
    let bench = cargo_bench();
    let engine = |edition: &str, tail: &str| format!("{}{tail}", ENGINE.replace("2021", edition));
    let underscore = "\n[dev_dependencies]\nx = \"1\"\n\n[dependencies]\ny = { version = \"1\", default_features = false }\n";
    let cell = bench.cell(&[("engine/Cargo.toml", Some(&engine("2021", underscore)))]);
    assert!(cell.report.diagnostics.is_empty(), "accepted before 2024: {}", cell.json);
    assert_eq!(manifest_record(&cell, "engine/Cargo.toml", "y").new.as_ref().expect("facts").default_features, Tristate::False);

    let cell = bench.cell(&[("engine/Cargo.toml", Some(&engine("2024", underscore)))]);
    let fields: Vec<Vec<String>> = cell
        .diagnostics("engine/Cargo.toml")
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::InvalidField && diagnostic.location.is_some())
        .filter_map(|diagnostic| diagnostic.field.clone())
        .collect();
    assert_eq!(fields, vec![key(&["dev_dependencies"]), key(&["dependencies", "y", "default_features"])], "{}", cell.json);
    assert_eq!(manifest_record(&cell, "engine/Cargo.toml", "y").new.as_ref().expect("facts").default_features, Tristate::Unestablished);

    let both = "\n[dev-dependencies]\nx = \"1\"\n\n[dev_dependencies]\nz = \"1\"\n";
    let cell = bench.cell(&[("engine/Cargo.toml", Some(&engine("2021", both)))]);
    cell.located("engine/Cargo.toml", DiagnosticCode::DuplicateKey);
}

#[test]
fn cargo_exception_malformed_entries_keep_independent_siblings() {
    let bench = cargo_bench();
    // A malformed dependency is kept as an unresolved declaration beside
    // its valid, changed sibling.
    let app = edited(APP, &[("tempfile = \"3\"", "tempfile = \"4\"\nbad = 1")]);
    let cell = bench.cell(&[("app/Cargo.toml", Some(&app))]);
    cell.located("app/Cargo.toml", DiagnosticCode::InvalidField);
    assert_eq!(manifest_record(&cell, "app/Cargo.toml", "tempfile").change, change_detection::report::ManifestChangeKind::Modified);
    let bad = manifest_record(&cell, "app/Cargo.toml", "bad").new.clone().expect("facts");
    assert_eq!((bad.source_class, bad.optional), (change_detection::report::SourceClass::Unresolved, Tristate::Unestablished));

    // A malformed member list keeps the ownership its valid entries (and
    // path dependencies) authorize; an unreadable `exclude` does not
    // override literal members.
    for (find, replace) in [("members = [\"app\", \"engine\"]", "members = [\"app\", 1]"), ("exclude = [\"scratch\"]", "exclude = [1]")] {
        let cell = bench.cell(&[
            ("Cargo.toml", Some(&edited(ROOT, &[(find, replace)]))),
            ("app/src/lib.rs", Some("pub fn app() { 1; }\n")),
            ("engine/src/lib.rs", Some("pub fn engine() { 1; }\n")),
        ]);
        cell.located("Cargo.toml", DiagnosticCode::InvalidElement);
        assert_eq!(owner_of(&cell, "app/src/lib.rs"), Some((Membership::Member, Some("app".into()))), "{}", cell.json);
        assert_eq!(owner_of(&cell, "engine/src/lib.rs"), Some((Membership::Member, Some("engine".into()))), "{}", cell.json);
    }
}

fn lock_rows(cell: &Cell) -> Vec<(String, LockChangeKind)> {
    cell.report
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Lock(lock) => Some((lock.name.clone(), lock.change)),
            DependencyChange::Manifest(_) => None,
        })
        .collect()
}

#[test]
fn cargo_exception_lockfile_forms() {
    let bench = cargo_bench();
    let bump = ("version = \"1.0.0\"", "version = \"1.1.0\"");
    let unestablished = |cell: &Cell| cell.has_limit(LimitCode::LockResolutionUnestablished, "Cargo.lock");
    let version_changed = |name: &str| vec![(name.to_owned(), LockChangeKind::VersionChanged)];

    // The legacy unversioned form.
    let cell = bench.cell(&[("Cargo.lock", Some(&edited(LOCK, &[("version = 4\n", ""), bump])))]);
    assert_eq!((lock_rows(&cell), unestablished(&cell)), (version_changed("regex"), false), "{}", cell.json);

    // An omitted source is a local package.
    let cell = bench.cell(&[("Cargo.lock", Some(&edited(LOCK, &[("name = \"engine\"\nversion = \"0.1.0\"", "name = \"engine\"\nversion = \"0.2.0\"")])))]);
    let engine = cell.report.dependency_changes.iter().find_map(|change| match change {
        DependencyChange::Lock(lock) if lock.name == "engine" => Some(lock.source_class),
        _ => None,
    });
    assert_eq!(engine, Some(change_detection::report::LockSourceClass::Local), "{}", cell.json);

    // An explicit empty package list is valid: every row is removed.
    let cell = bench.cell(&[("Cargo.lock", Some("version = 4\npackage = []\n"))]);
    assert_eq!(lock_rows(&cell).len(), 3, "{}", cell.json);
    assert!(!unestablished(&cell) && cell.report.diagnostics.is_empty());

    // No package list and no legacy root cannot establish resolutions.
    let cell = bench.cell(&[("Cargo.lock", Some("version = 4\n"))]);
    assert!(lock_rows(&cell).is_empty() && unestablished(&cell), "{}", cell.json);

    // A legacy `[root]` table is a row of its own.
    let cell = bench.cell(&[("Cargo.lock", Some("[root]\nname = \"app\"\nversion = \"0.1.0\"\n"))]);
    assert!(!unestablished(&cell) && cell.report.diagnostics.is_empty(), "{}", cell.json);
    assert_eq!(lock_rows(&cell), vec![("engine".to_owned(), LockChangeKind::Removed), ("regex".to_owned(), LockChangeKind::Removed)]);

    // A malformed `root` is no legacy root: nothing is established.
    let cell = bench.cell(&[("Cargo.lock", Some("root = 1\n"))]);
    cell.located("Cargo.lock", DiagnosticCode::InvalidField);
    assert!(lock_rows(&cell).is_empty() && unestablished(&cell), "{}", cell.json);

    // A record whose name is unreadable could be any package: the bumped
    // sibling is a proven addition, but no old row is proven removed.
    let cell = bench.cell(&[("Cargo.lock", Some(&edited(LOCK, &[("name = \"engine\"", "name = 1"), bump])))]);
    cell.located("Cargo.lock", DiagnosticCode::InvalidElement);
    assert_eq!(lock_rows(&cell), vec![("regex".to_owned(), LockChangeKind::Added)], "{}", cell.json);
    assert!(lock_limit(&cell, SideOrBoth::New), "{}", cell.json);
}

// ---------------------------------------------------------------------------
// Cargo validation state reaches dependency decisions
//
// A rejected value keeps its diagnostic and is never compared as the valid
// value it falls back to: an invalid feature list is `unestablished`, not
// `[]` or its valid subset, and an unreadable lock record never proves a
// row absent.

/// Every dependency site with an explicit empty feature list.
fn empty_features_bench() -> Bench {
    let root = edited(ROOT, &[("features = [\"derive\"]", "features = []")]);
    let app = edited(
        APP,
        &[
            ("features = [\"unicode\"]", "features = []"),
            ("serde = { workspace = true, features = [\"std\"] }", "serde = { workspace = true, features = [] }"),
            ("tempfile = \"3\"", "tempfile = { version = \"3\", features = [] }"),
            ("cc = \"1\"", "cc = { version = \"1\", features = [] }"),
            ("libc = \"0.2\"", "libc = { version = \"0.2\", features = [] }"),
        ],
    );
    cargo_bench_with(&root, &app, LOCK)
}

fn known(features: &[&str]) -> Option<FeatureSelection> {
    Some(FeatureSelection::Known(features.iter().map(|feature| feature.to_string()).collect()))
}

const UNESTABLISHED: Option<FeatureSelection> = Some(FeatureSelection::Unestablished);

/// No record for `alias` in `manifest`.
fn no_manifest_record(cell: &Cell, manifest: &str, alias: &str) -> bool {
    !cell.report.dependency_changes.iter().any(|change| {
        matches!(change, DependencyChange::Manifest(record)
            if record.alias == alias && (utf8(&record.new_manifest) == Some(manifest) || utf8(&record.old_manifest) == Some(manifest)))
    })
}

/// One edit of `path` over the empty-feature baseline. Each expectation
/// names a record and its new features (`None`: no record at all); a
/// changed record must name `features` and keep the old `[]`.
fn feature_cell(path: &str, find: &str, replace: &str, expected: &[(&str, &str, Option<FeatureSelection>)]) {
    let bench = empty_features_bench();
    let text = edited(&std::fs::read_to_string(bench.repo.root.join(path)).expect("control"), &[(find, replace)]);
    let cell = bench.cell(&[(path, Some(&text))]);
    for (manifest, alias, features) in expected {
        let Some(features) = features else {
            assert!(no_manifest_record(&cell, manifest, alias), "{alias} in {manifest}: {}", cell.json);
            continue;
        };
        let record = manifest_record(&cell, manifest, alias);
        assert_eq!(record.change, ManifestChangeKind::Modified, "{}", cell.json);
        assert!(record.changed_fields.as_ref().is_some_and(|fields| fields.contains(&ChangedField::Features)), "{}", cell.json);
        assert_eq!(record.old.as_ref().map(|facts| facts.features.clone()), known(&[]), "{}", cell.json);
        assert_eq!(record.new.as_ref().map(|facts| &facts.features), Some(features), "{}", cell.json);
    }
    let rejected = expected.iter().any(|(_, _, features)| *features == UNESTABLISHED);
    let located = cell.diagnostics(path).iter().any(|diagnostic| {
        matches!(diagnostic.code, DiagnosticCode::InvalidField | DiagnosticCode::InvalidElement)
            && diagnostic.side == Some(SideOrBoth::New)
            && diagnostic.location.is_some()
    });
    assert_eq!(located, rejected, "{}", cell.json);
}

macro_rules! feature_cells {
    ($($name:ident: $path:literal, $find:expr => $replace:expr, [$(($manifest:literal, $alias:literal, $features:expr)),* $(,)?];)*) => {
        $(
            #[test]
            fn $name() {
                feature_cell($path, $find, $replace, &[$(($manifest, $alias, $features)),*]);
            }
        )*
    };
}

const REGEX_FEATURES: &str = "features = [], package";
const MEMBER_FEATURES: &str = "serde = { workspace = true, features = [] }";

feature_cells! {
    // R1-F4.1: every package table, with a valid control beside each.
    features_normal_control: "app/Cargo.toml", REGEX_FEATURES => "features = [\"x\"], package", [("app/Cargo.toml", "regex", known(&["x"]))];
    features_normal_integer: "app/Cargo.toml", REGEX_FEATURES => "features = 123, package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
    features_dev_control: "app/Cargo.toml", "tempfile = { version = \"3\", features = [] }" => "tempfile = { version = \"3\", features = [\"x\"] }", [("app/Cargo.toml", "tempfile", known(&["x"]))];
    features_dev_integer: "app/Cargo.toml", "tempfile = { version = \"3\", features = [] }" => "tempfile = { version = \"3\", features = 123 }", [("app/Cargo.toml", "tempfile", UNESTABLISHED)];
    features_build_control: "app/Cargo.toml", "cc = { version = \"1\", features = [] }" => "cc = { version = \"1\", features = [\"x\"] }", [("app/Cargo.toml", "cc", known(&["x"]))];
    features_build_integer: "app/Cargo.toml", "cc = { version = \"1\", features = [] }" => "cc = { version = \"1\", features = 123 }", [("app/Cargo.toml", "cc", UNESTABLISHED)];
    features_target_control: "app/Cargo.toml", "libc = { version = \"0.2\", features = [] }" => "libc = { version = \"0.2\", features = [\"x\"] }", [("app/Cargo.toml", "libc", known(&["x"]))];
    features_target_integer: "app/Cargo.toml", "libc = { version = \"0.2\", features = [] }" => "libc = { version = \"0.2\", features = 123 }", [("app/Cargo.toml", "libc", UNESTABLISHED)];

    // R1-F4.2 and R1-F4.3: a workspace definition and the member that
    // inherits it; the union is unestablished when either list is.
    features_workspace_definition_control: "Cargo.toml", "features = []" => "features = [\"x\"]", [("Cargo.toml", "serde", known(&["x"])), ("app/Cargo.toml", "serde", known(&["x"]))];
    features_workspace_definition_integer: "Cargo.toml", "features = []" => "features = 123", [("Cargo.toml", "serde", UNESTABLISHED), ("app/Cargo.toml", "serde", UNESTABLISHED)];
    features_inherited_member_control: "app/Cargo.toml", MEMBER_FEATURES => "serde = { workspace = true, features = [\"x\"] }", [("app/Cargo.toml", "serde", known(&["x"]))];
    features_inherited_member_integer: "app/Cargo.toml", MEMBER_FEATURES => "serde = { workspace = true, features = 123 }", [("app/Cargo.toml", "serde", UNESTABLISHED)];
    features_inherited_member_mixed: "app/Cargo.toml", MEMBER_FEATURES => "serde = { workspace = true, features = [\"x\", 1] }", [("app/Cargo.toml", "serde", UNESTABLISHED)];

    // R1-F4.4 and R1-F4.5: the shared list validator's full shape walk.
    features_walk_absent: "app/Cargo.toml", REGEX_FEATURES => "package", [("app/Cargo.toml", "regex", None)];
    features_walk_empty: "app/Cargo.toml", REGEX_FEATURES => "features = [ ], package", [("app/Cargo.toml", "regex", None)];
    features_walk_duplicates: "app/Cargo.toml", REGEX_FEATURES => "features = [\"x\", \"x\"], package", [("app/Cargo.toml", "regex", known(&["x"]))];
    features_walk_string: "app/Cargo.toml", REGEX_FEATURES => "features = \"x\", package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
    features_walk_boolean: "app/Cargo.toml", REGEX_FEATURES => "features = true, package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
    features_walk_table: "app/Cargo.toml", REGEX_FEATURES => "features = { x = \"SENTINEL\" }, package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
    features_walk_mixed: "app/Cargo.toml", REGEX_FEATURES => "features = [\"x\", 1], package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
    features_walk_empty_element: "app/Cargo.toml", REGEX_FEATURES => "features = [\"x\", \"\"], package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
    features_walk_all_invalid: "app/Cargo.toml", REGEX_FEATURES => "features = [1, 2], package", [("app/Cargo.toml", "regex", UNESTABLISHED)];
}

#[test]
fn features_inherited_subset_is_not_the_effective_list() {
    // The workspace's `derive` and the member's `std`: a rejected element on
    // either side must not leave the old union standing.
    let bench = cargo_bench();
    for (path, find, replace) in [
        ("app/Cargo.toml", "features = [\"std\"]", "features = [\"std\", 1]"),
        ("Cargo.toml", "features = [\"derive\"]", "features = [\"derive\", 1]"),
    ] {
        let cell = bench.cell(&[("Cargo.toml", Some(ROOT)), ("app/Cargo.toml", Some(APP)), (path, Some(&edited(control(path), &[(find, replace)])))]);
        cell.located(path, DiagnosticCode::InvalidElement);
        let record = manifest_record(&cell, "app/Cargo.toml", "serde");
        assert_eq!(record.changed_fields, Some(vec![ChangedField::Features]), "{}", cell.json);
        assert_eq!(record.old.as_ref().map(|facts| facts.features.clone()), known(&["derive", "std"]));
        assert_eq!(record.new.as_ref().map(|facts| facts.features.clone()), UNESTABLISHED, "{}", cell.json);
    }
}

#[test]
fn features_unestablished_to_known_is_a_change() {
    let app = edited(APP, &[("features = [\"unicode\"]", "features = 123")]);
    let bench = cargo_bench_with(ROOT, &app, LOCK);
    let cell = bench.cell(&[("app/Cargo.toml", Some(&edited(APP, &[("features = [\"unicode\"]", "features = []")])))]);
    let record = manifest_record(&cell, "app/Cargo.toml", "regex");
    assert_eq!(record.changed_fields, Some(vec![ChangedField::Features]), "{}", cell.json);
    assert_eq!(record.old.as_ref().map(|facts| facts.features.clone()), UNESTABLISHED);
    assert_eq!(record.new.as_ref().map(|facts| facts.features.clone()), known(&[]));
}

#[test]
fn cargo_rejected_scalar_fields_differ_from_absent_ones() {
    // A rejected `package`, `version` or git reference is reported as its
    // default, but never compared equal to the absent field.
    let bench = cargo_bench();
    let cases = [
        ("app/Cargo.toml", ("tempfile = \"3\"", "tempfile = { version = \"3\", package = 1 }"), "tempfile", ChangedField::Package),
        ("Cargo.toml", ("engine = { path = \"engine\" }", "engine = { path = \"engine\", version = 1 }"), "engine", ChangedField::Requirement),
        ("app/Cargo.toml", ("branch = \"main\"", "branch = \"main\", tag = 1"), "remote", ChangedField::Source),
    ];
    for (path, swap, alias, field) in cases {
        let cell = bench.cell(&[("Cargo.toml", Some(ROOT)), ("app/Cargo.toml", Some(APP)), (path, Some(&edited(control(path), &[swap])))]);
        cell.located(path, DiagnosticCode::InvalidField);
        assert_eq!(manifest_record(&cell, path, alias).changed_fields, Some(vec![field]), "{}", cell.json);
    }
    // The inheriting member reports the definition's rejected version too.
    let root = edited(ROOT, &[("engine = { path = \"engine\" }", "engine = { path = \"engine\", version = 1 }")]);
    let cell = bench.cell(&[("Cargo.toml", Some(&root)), ("app/Cargo.toml", Some(APP))]);
    assert_eq!(manifest_record(&cell, "app/Cargo.toml", "engine").changed_fields, Some(vec![ChangedField::Requirement]), "{}", cell.json);
}

#[test]
fn cargo_rejected_booleans_and_source_inputs_keep_their_state() {
    // R1-F4.14 and R1-F4.15 controls: rejected booleans are unestablished,
    // and only valid `source-inputs` elements reach a relationship.
    let bench = cargo_bench();
    for (find, replace, field) in [
        ("optional = true", "optional = \"yes\"", ChangedField::Optional),
        ("default-features = true", "default-features = \"no\"", ChangedField::DefaultFeatures),
    ] {
        let cell = bench.cell(&[("app/Cargo.toml", Some(&edited(APP, &[(find, replace)])))]);
        let record = manifest_record(&cell, "app/Cargo.toml", "regex");
        assert_eq!(record.changed_fields, Some(vec![field]), "{}", cell.json);
        let new = record.new.as_ref().expect("facts");
        let state = if field == ChangedField::Optional { new.optional } else { new.default_features };
        assert_eq!(state, Tristate::Unestablished, "{}", cell.json);
    }
    let candidate = |cell: &Cell| {
        cell.report.relationships.iter().any(|rel| rel.side == Side::New && rel.origin == Origin::Candidate && rel.to.package.as_deref() == Some("app"))
    };
    for (inputs, expected) in [("source-inputs = [\"engine/src/lib.rs\", \"\"]", true), ("source-inputs = [1]", false)] {
        let app = edited(APP, &[("source-inputs = [\"engine/src/lib.rs\"]", inputs)]);
        let cell = bench.cell(&[("app/Cargo.toml", Some(&app)), ("engine/src/lib.rs", Some("pub fn engine() { 1; }\n"))]);
        cell.located("app/Cargo.toml", DiagnosticCode::InvalidElement);
        assert_eq!(candidate(&cell), expected, "{inputs}: {}", cell.json);
    }
}

const SOURCE_INPUT_FIELD: [&str; 5] = ["package", "metadata", "ci", "tests", "source-inputs"];
const SOURCE_INPUT_DECLARATION: &str = "source-inputs = [\"engine/src/lib.rs\"]";

fn source_input_candidates(report: &Report) -> Vec<(Side, &str, &str)> {
    report.relationships.iter().filter(|rel| {
        rel.origin == Origin::Candidate
            && rel.evidence.as_ref().and_then(|evidence| evidence.field.as_deref()) == Some("source-inputs")
    }).map(|rel| (rel.side, utf8(&rel.from.path).unwrap(), rel.to.package.as_deref().unwrap())).collect()
}

fn source_input_diagnostics(report: &Report) -> Vec<(SideOrBoth, DiagnosticCode, Option<u32>, u32, u32)> {
    report.diagnostics.iter().filter(|d| d.field.as_deref().is_some_and(|field| field == SOURCE_INPUT_FIELD)).map(|d| {
        assert_eq!(d.operation, Analysis::Cargo);
        assert_eq!(utf8(&d.path), Some("app/Cargo.toml"));
        let start = d.location.expect("located source-inputs diagnostic").start;
        (d.side.unwrap(), d.code, d.index, start.line, start.column)
    }).collect()
}

fn source_input_line() -> u32 {
    u32::try_from(APP.lines().position(|line| line == SOURCE_INPUT_DECLARATION).unwrap() + 1).unwrap()
}

#[test]
fn cargo_source_inputs_validate_each_path_and_keep_the_first_valid_entry() {
    let bench = cargo_bench();
    let control = bench.cell(&[("engine/src/lib.rs", Some("pub fn engine() { 1; }\n"))]);
    let expected = [(Side::Old, "engine/src/lib.rs", "app"), (Side::New, "engine/src/lib.rs", "app")];
    assert_eq!(source_input_candidates(&control.report), expected, "{}", control.json);
    assert!(source_input_diagnostics(&control.report).is_empty(), "{}", control.json);

    let app = APP.replace(SOURCE_INPUT_DECLARATION, r#"source-inputs = [
  "engine/src/lib.rs",
  "app/src/lib.rs",
  "docs/input.md",
  "./engine/src/lib.rs",
  "engine/../engine/src/lib.rs",
  "engine//src/lib.rs",
  "engine\\src\\lib.rs",
  "engine/src/lib.rs/",
  "engine/src/SENTINEL.rs",
  "engine/src/lib.rs",
  "tools/.rs",
  "tools/SCRIPT.SH",
  "application/tool.py",
]"#);
    let cell = bench.cell(&[
        ("app/Cargo.toml", Some(&app)),
        ("app/src/lib.rs", Some("pub fn app() { 2; }\n")),
        ("docs/input.md", Some("# Test input\n")),
        ("tools/.rs", Some("hidden without an extension\n")),
        ("tools/SCRIPT.SH", Some("exit 0\n")),
        ("application/tool.py", Some("pass\n")),
    ]);
    let mut expected = expected.to_vec();
    expected.extend([(Side::New, "application/tool.py", "app"), (Side::New, "tools/SCRIPT.SH", "app")]);
    expected.sort();
    let mut actual = source_input_candidates(&cell.report);
    actual.sort();
    assert_eq!(actual, expected, "source-input candidates");
    assert_eq!(source_input_diagnostics(&cell.report), (1..=10).map(|index| {
        (SideOrBoth::New, DiagnosticCode::InvalidElement, Some(index), source_input_line() + index + 1, 3)
    }).collect::<Vec<_>>());
}

#[test]
fn cargo_source_inputs_shape_controls_keep_independent_candidates() {
    let bench = cargo_bench();
    for (declaration, expected, diagnostic) in [
        ("", false, None),
        ("source-inputs = []", false, None),
        ("source-inputs = 1", false, Some((DiagnosticCode::InvalidField, None, 17))),
        ("source-inputs = [1]", false, Some((DiagnosticCode::InvalidElement, Some(0), 18))),
        ("source-inputs = [\"\"]", false, Some((DiagnosticCode::InvalidElement, Some(0), 18))),
        ("source-inputs = [\"engine/src/lib.rs\", 1]", true, Some((DiagnosticCode::InvalidElement, Some(1), 39))),
        (SOURCE_INPUT_DECLARATION, true, None),
    ] {
        let app = APP.replace(SOURCE_INPUT_DECLARATION, declaration);
        let cell = bench.cell(&[("app/Cargo.toml", Some(&app)), ("engine/src/lib.rs", Some("pub fn engine() { 1; }\n"))]);
        let mut candidates = vec![(Side::Old, "engine/src/lib.rs", "app")];
        if expected {
            candidates.push((Side::New, "engine/src/lib.rs", "app"));
        }
        assert_eq!(source_input_candidates(&cell.report), candidates, "{declaration}");
        assert_eq!(source_input_diagnostics(&cell.report), diagnostic.into_iter().map(|(code, index, column)| {
            (SideOrBoth::New, code, index, source_input_line(), column)
        }).collect::<Vec<_>>(), "{declaration}");
    }
}

#[test]
fn cargo_source_inputs_use_the_inventory_on_the_declaring_side() {
    let bench = cargo_bench();
    let cell = bench.cell(&[("engine/src/lib.rs", None)]);
    assert_eq!(source_input_candidates(&cell.report), [(Side::Old, "engine/src/lib.rs", "app")]);
    assert_eq!(source_input_diagnostics(&cell.report), [(
        SideOrBoth::New, DiagnosticCode::InvalidElement, Some(0), source_input_line(), 18,
    )]);
}

#[test]
fn cargo_source_inputs_diagnostics_do_not_need_a_valid_package_name() {
    let bench = cargo_bench();
    let app = APP.replacen("name = \"app\"", "name = 1", 1).replace(
        SOURCE_INPUT_DECLARATION,
        "source-inputs = [\n  \"engine/src/lib.rs\",\n  \"app/src/lib.rs\",\n]",
    );
    let cell = bench.cell(&[("app/Cargo.toml", Some(&app)), ("engine/src/lib.rs", Some("pub fn engine() { 1; }\n"))]);
    assert_eq!(source_input_candidates(&cell.report), [(Side::Old, "engine/src/lib.rs", "app")]);
    assert_eq!(source_input_diagnostics(&cell.report), [(
        SideOrBoth::New, DiagnosticCode::InvalidElement, Some(1), source_input_line() + 2, 3,
    )]);
}

#[test]
fn cargo_source_inputs_prompt_exclusion_applies_to_declarations_and_supplied_facts() {
    let app = APP.replace(SOURCE_INPUT_DECLARATION, r#"source-inputs = [
  "engine/src/lib.rs",
  "docs/input.md",
  "prompts/template.rs",
  "darkmatter/prompts/template.rs",
  "claudine/prompts/template.rs",
]"#);
    let bench = cargo_bench_with(ROOT, &app, LOCK);
    let prompts = ["prompts/template.rs", "darkmatter/prompts/template.rs", "claudine/prompts/template.rs"];
    for path in prompts {
        bench.repo.write(path, "fn template() {}\n");
    }
    bench.repo.write("docs/input.md", "# Reader input\n");
    bench.repo.commit_all("existing inputs");
    let cell = bench.cell(&[
        (prompts[0], Some("fn template() { 1; }\n")),
        (prompts[1], Some("fn template() { 1; }\n")),
        (prompts[2], Some("fn template() { 1; }\n")),
        ("docs/input.md", Some("# Reader input changed\n")),
        ("engine/src/lib.rs", Some("pub fn engine() { 1; }\n")),
    ]);
    let candidates = [(Side::Old, "engine/src/lib.rs", "app"), (Side::New, "engine/src/lib.rs", "app")];
    assert_eq!(source_input_candidates(&cell.report), candidates);
    assert_eq!(source_input_diagnostics(&cell.report), [
        (SideOrBoth::Old, DiagnosticCode::InvalidElement, Some(1), source_input_line() + 2, 3),
        (SideOrBoth::New, DiagnosticCode::InvalidElement, Some(1), source_input_line() + 2, 3),
    ]);

    let mut request = AnalysisRequest::new(&bench.repo.root, Comparison::Worktree);
    let make_facts = |capture: &change_detection::report::CapturedSide, cover_prompts| {
        let mut covered_paths = ["docs/input.md", "engine/src/lib.rs", SIDE_FILE].map(|path| path.as_bytes().to_vec()).to_vec();
        if cover_prompts {
            covered_paths.extend(prompts.map(|path| path.as_bytes().to_vec()));
        }
        let references = ["docs/input.md"].into_iter().chain(prompts).map(|path| TestInputReference {
            changed_path: path.as_bytes().to_vec(),
            reader_path: b"app/tests/it.rs".to_vec(),
            line: 2,
            package: "app".to_owned(),
            reader: TestReader::Test { target: "it".to_owned(), name: "it".to_owned() },
            transclusion: Vec::new(),
        }).collect();
        SideTestInputFacts {
            inventory_id: capture.inventory_id.as_ref().unwrap().0.clone(),
            rule: "ci-test-inputs-v1".to_owned(),
            producer: "fixture".to_owned(),
            covered_paths,
            references,
        }
    };
    request.test_input_facts = Some(TestInputFacts {
        sides: vec![
            make_facts(cell.report.comparison.base.as_ref().unwrap(), false),
            make_facts(cell.report.comparison.head.as_ref().unwrap(), true),
        ],
    });
    let with_facts = change_detection::analyze(&request);
    assert_eq!(source_input_candidates(&with_facts), candidates);
    let readers: Vec<_> = with_facts.relationships.iter().filter(|rel| rel.origin == Origin::TestInput)
        .map(|rel| (rel.side, utf8(&rel.from.path).unwrap(), utf8(&rel.to.path).unwrap())).collect();
    assert_eq!(readers, [(Side::Old, "docs/input.md", "app/tests/it.rs"), (Side::New, "docs/input.md", "app/tests/it.rs")]);
    assert!(!with_facts.limits.iter().any(|limit| limit.code == LimitCode::TestInputFactsIncomplete));
}

#[test]
fn cargo_source_inputs_cannot_be_outside_a_root_package() {
    let bench = Bench::new(&[
        ("Cargo.toml", "[package]\nname = 'root'\n[package.metadata.ci.tests]\nsource-inputs = ['src/lib.rs', 'other/tool.py']\n"),
        ("src/lib.rs", "pub fn root() {}\n"),
        ("other/tool.py", "pass\n"),
    ]);
    let cell = bench.cell(&[("src/lib.rs", Some("pub fn root() { 1; }\n")), ("other/tool.py", Some("print(1)\n"))]);
    assert!(source_input_candidates(&cell.report).is_empty());
    let rejected: Vec<_> = cell.diagnostics("Cargo.toml").iter().map(|d| {
        assert_eq!(d.code, DiagnosticCode::InvalidElement);
        assert_eq!(d.field.as_deref().unwrap(), SOURCE_INPUT_FIELD);
        assert_eq!(d.location.unwrap().start.line, 4);
        (d.side.unwrap(), d.index.unwrap())
    }).collect();
    assert_eq!(rejected, [(SideOrBoth::Old, 0), (SideOrBoth::Old, 1), (SideOrBoth::New, 0), (SideOrBoth::New, 1)]);
}

/// The `lock_resolution_unestablished` limits on `side`, as whether each
/// is located.
fn lock_limits(cell: &Cell, side: SideOrBoth) -> Vec<bool> {
    cell.report
        .limits
        .iter()
        .filter(|limit| {
            limit.code == LimitCode::LockResolutionUnestablished && utf8(&limit.path) == Some("Cargo.lock") && limit.side == Some(side)
        })
        .map(|limit| limit.location.is_some())
        .collect()
}

fn lock_limit(cell: &Cell, side: SideOrBoth) -> bool {
    !lock_limits(cell, side).is_empty()
}

fn sorted_lock_rows(cell: &Cell) -> Vec<(String, LockChangeKind)> {
    let mut rows = lock_rows(cell);
    rows.sort();
    rows
}

const REGEX_SOURCE: &str = "source = \"registry+https://github.com/rust-lang/crates.io-index\"";
const REGEX_RECORD: &str = "name = \"regex\"\nversion = \"1.0.0\"";

/// One lockfile edit over the valid control (`old_side: false`) or the
/// reverse (`true`: the edit is committed and the worktree restores the
/// control). `rows` are the expected lock records; `limit` whether the
/// malformed side carries a `lock_resolution_unestablished` limit.
fn lock_cell(swaps: &[(&str, &str)], old_side: bool, rows: &[(&str, LockChangeKind)], limit: bool) {
    let malformed = edited(LOCK, swaps);
    let cell = if old_side {
        cargo_bench_with(ROOT, APP, &malformed).cell(&[("Cargo.lock", Some(LOCK))])
    } else {
        cargo_bench().cell(&[("Cargo.lock", Some(&malformed))])
    };
    let mut expected: Vec<(String, LockChangeKind)> = rows.iter().map(|(name, kind)| (name.to_string(), *kind)).collect();
    expected.sort();
    assert_eq!(sorted_lock_rows(&cell), expected, "{}", cell.json);
    let side = if old_side { SideOrBoth::Old } else { SideOrBoth::New };
    assert_eq!(lock_limit(&cell, side), limit, "{}", cell.json);
    if limit {
        let diagnosed = cell.report.diagnostics.iter().any(|diagnostic| diagnostic.side == Some(side) && diagnostic.location.is_some());
        assert!(diagnosed, "{}", cell.json);
    }
}

macro_rules! lock_cells {
    ($($name:ident: $side:ident [$(($find:expr, $replace:expr)),* $(,)?] => [$(($row:literal, $kind:ident)),* $(,)?], $limit:literal;)*) => {
        $(
            #[test]
            fn $name() {
                let old_side = stringify!($side) == "old";
                lock_cell(&[$(($find, $replace)),*], old_side, &[$(($row, LockChangeKind::$kind)),*], $limit);
            }
        )*
    };
}

const MIXED_PACKAGES: &str = "version = 4\npackage = [\n { name = \"app\", version = \"0.1.0\" },\n { name = \"engine\", version = \"0.1.0\" },\n { name = \"regex\", version = \"1.1.0\", source = \"registry+https://github.com/rust-lang/crates.io-index\" },\n 1,\n]\n";
const ENGINE_BUMP: (&str, &str) = ("name = \"engine\"\nversion = \"0.1.0\"", "name = \"engine\"\nversion = \"0.2.0\"");

lock_cells! {
    // R1-F4.6: the whole package list.
    lock_decision_list_whole_field: new [("*", "version = 4\npackage = 1\n")] => [], true;
    // R1-F4.7 and R1-F4.8: unreadable elements beside readable ones.
    lock_decision_list_wrong_element: new [("*", "version = 4\npackage = [1]\n")] => [], true;
    lock_decision_list_all_invalid: new [("*", "version = 4\npackage = [1, \"SENTINEL\"]\n")] => [], true;
    lock_decision_list_mixed: new [("*", MIXED_PACKAGES)] => [("regex", Added)], true;
    // R1-F4.9: the record's name.
    lock_decision_name_absent: new [("name = \"regex\"\n", "")] => [], true;
    lock_decision_name_empty: new [("name = \"regex\"", "name = \"\"")] => [], true;
    lock_decision_name_wrong_type: new [("name = \"regex\"", "name = 1")] => [], true;
    // R1-F4.10: the record's version.
    lock_decision_version_absent: new [(REGEX_RECORD, "name = \"regex\"")] => [], true;
    lock_decision_version_empty: new [(REGEX_RECORD, "name = \"regex\"\nversion = \"\"")] => [], true;
    lock_decision_version_wrong_type: new [(REGEX_RECORD, "name = \"regex\"\nversion = 1")] => [], true;
    // R1-F4.11: the record's source; an absent one is a local package.
    lock_decision_source_absent: new [(&format!("{REGEX_SOURCE}\n"), "")] => [("regex", Added), ("regex", Removed)], false;
    lock_decision_source_empty: new [(REGEX_SOURCE, "source = \"\"")] => [], true;
    lock_decision_source_wrong_type: new [(REGEX_SOURCE, "source = 1")] => [], true;
    // R1-F4.12: pairing needs both sides to rule out the name; another
    // name still pairs.
    lock_decision_pairing_withheld_for_unreadable_name: new [(REGEX_RECORD, "name = \"regex\"\nversion = 1"), (ENGINE_BUMP.0, ENGINE_BUMP.1)] => [("engine", VersionChanged)], true;
    lock_decision_old_side_version_unreadable: old [(REGEX_RECORD, "name = \"regex\"\nversion = 1")] => [], true;
    lock_decision_old_side_name_unreadable: old [("name = \"regex\"", "name = 1")] => [], true;
    lock_decision_old_side_keeps_other_names: old [(REGEX_RECORD, "name = \"regex\"\nversion = 1"), (ENGINE_BUMP.0, ENGINE_BUMP.1)] => [("engine", VersionChanged)], true;
}

#[test]
fn lock_unreadable_record_withholds_only_its_name() {
    // A second, valid `regex` row on the malformed side is a proven
    // addition; its sibling's removal or pairing is not.
    let malformed = format!(
        "{}\n[[package]]\nname = \"regex\"\nversion = \"1.1.0\"\n{REGEX_SOURCE}\n",
        edited(LOCK, &[(REGEX_RECORD, "name = \"regex\"\nversion = 1")])
    );
    let cell = cargo_bench().cell(&[("Cargo.lock", Some(&malformed))]);
    assert_eq!(sorted_lock_rows(&cell), vec![("regex".to_owned(), LockChangeKind::Added)], "{}", cell.json);
    assert_eq!(lock_limits(&cell, SideOrBoth::New), vec![true], "one limit, at the record: {}", cell.json);
}

const LOCK_DIAGNOSTIC_ROW: &str =
    "name = \"regex\"\nversion = \"1.0.0\"\nsource = \"registry+https://example.invalid/index\"\n";
const LOCK_PACKAGE_HEADER: &str = "version = 4\n\n[[package]]\n";
const LOCK_LEGACY_HEADER: &str = "[root]\n";

fn assert_lock_diagnostic(
    cell: &Cell,
    code: DiagnosticCode,
    side: SideOrBoth,
    field: &[&str],
    index: Option<u32>,
    position: (u32, u32),
) {
    let diagnostics = cell.diagnostics("Cargo.lock");
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one lockfile diagnostic: {}", cell.json);
    };
    assert_eq!(diagnostic.code, code, "{}", cell.json);
    assert_eq!(diagnostic.operation, Analysis::Cargo, "{}", cell.json);
    assert_eq!(diagnostic.side, Some(side), "{}", cell.json);
    assert_eq!(diagnostic.field, Some(key(field)), "{}", cell.json);
    assert_eq!(diagnostic.index, index, "{}", cell.json);
    let start = diagnostic.location.expect("located diagnostic").start;
    assert_eq!((start.line, start.column), position, "{}", cell.json);
}

fn lock_diagnostic_record_values(header: &str, table: &str, index: Option<u32>, row_line: u32) {
    let control = format!("{header}{LOCK_DIAGNOSTIC_ROW}");
    let bench = Bench::new(&[("Cargo.lock", &control)]);
    let bumped = control.replace("\"1.0.0\"", "\"1.1.0\"");
    let cell = bench.cell(&[("Cargo.lock", Some(&bumped))]);
    assert_eq!(sorted_lock_rows(&cell), [("regex".to_owned(), LockChangeKind::VersionChanged)], "{}", cell.json);
    assert!(cell.diagnostics("Cargo.lock").is_empty(), "{}", cell.json);
    assert!(!lock_limit(&cell, SideOrBoth::New), "{}", cell.json);

    for (field, valid, position) in [
        ("name", "name = \"regex\"\n", (row_line + 1, 8)),
        ("version", "version = \"1.0.0\"\n", (row_line + 2, 11)),
        ("source", "source = \"registry+https://example.invalid/index\"\n", (row_line + 3, 10)),
    ] {
        for value in ["\"\"", "123"] {
            let edited = control.replace(valid, &format!("{field} = {value}\n"));
            let cell = bench.cell(&[("Cargo.lock", Some(&edited))]);
            assert_lock_diagnostic(&cell, DiagnosticCode::InvalidElement, SideOrBoth::New, &[table, field], index, position);
            assert_eq!(lock_limits(&cell, SideOrBoth::New), [true], "{}", cell.json);
            assert!(sorted_lock_rows(&cell).is_empty(), "{}", cell.json);
        }

        let omitted = control.replace(valid, "");
        let cell = bench.cell(&[("Cargo.lock", Some(&omitted))]);
        if field == "source" {
            assert!(cell.diagnostics("Cargo.lock").is_empty(), "{}", cell.json);
            assert!(!lock_limit(&cell, SideOrBoth::New), "{}", cell.json);
            assert_eq!(
                sorted_lock_rows(&cell),
                [("regex".to_owned(), LockChangeKind::Added), ("regex".to_owned(), LockChangeKind::Removed)],
                "{}",
                cell.json,
            );
            assert!(cell.report.dependency_changes.iter().any(|change| matches!(
                change,
                DependencyChange::Lock(row) if row.change == LockChangeKind::Added
                    && row.source_class == change_detection::report::LockSourceClass::Local
                    && row.locator.is_none()
            )), "{}", cell.json);
        } else {
            assert_lock_diagnostic(&cell, DiagnosticCode::InvalidElement, SideOrBoth::New, &[table, field], index, (row_line, 1));
            assert_eq!(lock_limits(&cell, SideOrBoth::New), [true], "{}", cell.json);
            assert!(sorted_lock_rows(&cell).is_empty(), "{}", cell.json);
        }
    }
}

#[test]
fn lock_diagnostic_package_values_use_written_spans() {
    lock_diagnostic_record_values(LOCK_PACKAGE_HEADER, "package", Some(0), 3);
}

#[test]
fn lock_diagnostic_legacy_values_use_written_spans() {
    lock_diagnostic_record_values(LOCK_LEGACY_HEADER, "root", None, 1);
}

fn lock_diagnostic_record_locator(header: &str, table: &str, index: Option<u32>, position: (u32, u32)) {
    let control = format!("{header}{LOCK_DIAGNOSTIC_ROW}");
    let bad = control.replace("https://example.invalid/index", "SENTINEL-INVALID-LOCATOR");
    for (before, after, side, kind) in [
        (&control, &bad, SideOrBoth::New, LockChangeKind::Added),
        (&bad, &control, SideOrBoth::Old, LockChangeKind::Removed),
    ] {
        let cell = Bench::new(&[("Cargo.lock", before)]).cell(&[("Cargo.lock", Some(after))]);
        assert_lock_diagnostic(&cell, DiagnosticCode::LocatorOmitted, side, &[table, "source"], index, position);
        assert!(!lock_limit(&cell, side), "{}", cell.json);
        assert_eq!(
            sorted_lock_rows(&cell),
            [("regex".to_owned(), LockChangeKind::Added), ("regex".to_owned(), LockChangeKind::Removed)],
            "{}",
            cell.json,
        );
        assert!(cell.report.dependency_changes.iter().any(|change| matches!(
            change,
            DependencyChange::Lock(row) if row.change == kind
                && row.source_class == change_detection::report::LockSourceClass::Registry
                && row.locator.is_none()
        )), "{}", cell.json);
    }
}

#[test]
fn lock_diagnostic_package_locator_uses_written_span_on_both_sides() {
    lock_diagnostic_record_locator(LOCK_PACKAGE_HEADER, "package", Some(0), (6, 10));
}

#[test]
fn lock_diagnostic_legacy_locator_uses_written_span_on_both_sides() {
    lock_diagnostic_record_locator(LOCK_LEGACY_HEADER, "root", None, (4, 10));
}

#[test]
fn lock_diagnostic_whole_fields_and_rows_keep_scope_and_location() {
    let control = format!("{LOCK_PACKAGE_HEADER}{LOCK_DIAGNOSTIC_ROW}");
    let duplicate = format!("{control}\n[[package]]\n{LOCK_DIAGNOSTIC_ROW}");
    let bench = Bench::new(&[("Cargo.lock", &control)]);
    for (input, code, field, index, position, limit) in [
        ("version = \"four\"\n", DiagnosticCode::InvalidField, "version", None, (1, 11), true),
        ("version = 4\npackage = 1\n", DiagnosticCode::InvalidField, "package", None, (2, 11), true),
        ("version = 4\npackage = [\n  1,\n]\n", DiagnosticCode::InvalidElement, "package", Some(0), (3, 3), true),
        ("root = 1\n", DiagnosticCode::InvalidField, "root", None, (1, 8), true),
        (&duplicate, DiagnosticCode::DuplicatePackage, "package", Some(1), (8, 1), false),
    ] {
        let cell = bench.cell(&[("Cargo.lock", Some(input))]);
        assert_lock_diagnostic(&cell, code, SideOrBoth::New, &[field], index, position);
        assert_eq!(lock_limit(&cell, SideOrBoth::New), limit, "{}", cell.json);
        assert!(sorted_lock_rows(&cell).is_empty(), "{}", cell.json);
    }
}

// ---------------------------------------------------------------------------
// Documentation list exceptions, compared with Sniff's legacy projection

const GUIDE_CONTROL: &str =
    "---\nkind: canonical-documentation\ntitle: SENTINEL-DOC-VALID\nblast_radius:\n  - app/src/lib.rs\n  - engine/src/lib.rs\n---\n\n# Guide\n";

fn docs_bench() -> Bench {
    Bench::new(&[(DOC, GUIDE_CONTROL), ("app/src/lib.rs", "pub fn app() {}\n"), ("engine/src/lib.rs", "pub fn engine() {}\n")])
}

/// New-side `blast_radius` matches of the guide: `(index, kind)`.
fn new_matches(cell: &Cell) -> Vec<(u32, Option<String>)> {
    cell.report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::DocumentationDeclared && rel.side == Side::New)
        .map(|rel| {
            let evidence = rel.evidence.as_ref().expect("evidence");
            (evidence.index.expect("index"), evidence.document_kind.clone())
        })
        .collect()
}

/// Sniff's legacy list for the guide, read from the worktree.
fn legacy_guide(bench: &Bench) -> Option<Vec<String>> {
    let docs = sniff::filesystem::docs::detect_blast_radius_docs(&bench.repo.root).unwrap_or_default();
    let guide = docs.into_iter().find(|doc| doc.relative == DOC)?;
    Some(guide.blast_radius.unwrap_or_default().iter().map(|path| path.to_string_lossy().replace('\\', "/")).collect())
}

/// One `blast_radius` shape: the guide's frontmatter body is `body`; the
/// changed `app/src/lib.rs` is index-matched as `matches`; each invalid
/// shape is a located field/index diagnostic; Sniff's legacy projection of
/// the same bytes is `legacy`, and every index the report matched names a
/// path that projection keeps.
fn blast_radius_cell(body: &str, invalid: &[Option<u32>], matches: &[u32], legacy: Option<&[&str]>) {
    let bench = docs_bench();
    let doc = format!("---\ntitle: SENTINEL-DOC-VALID\n{body}---\n\n# Guide\n");
    let cell = bench.cell(&[(DOC, Some(&doc)), ("app/src/lib.rs", Some("pub fn app() { 1; }\n"))]);
    let found: Vec<Option<u32>> = cell
        .diagnostics(DOC)
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code, DiagnosticCode::BlastRadiusInvalidEntry, "{}", cell.json);
            assert_eq!(diagnostic.field.as_deref(), Some(&["blast_radius".to_owned()][..]));
            assert_eq!(diagnostic.side, Some(SideOrBoth::New));
            assert!(diagnostic.location.is_some(), "{}", cell.json);
            diagnostic.index
        })
        .collect();
    assert_eq!(found, invalid, "{}", cell.json);
    let matched: Vec<u32> = new_matches(&cell).into_iter().map(|(index, _)| index).collect();
    assert_eq!(matched, matches, "{}", cell.json);
    // The control's two declarations still match on the old side.
    assert!(cell.report.relationships.iter().any(|rel| rel.origin == Origin::DocumentationDeclared && rel.side == Side::Old));

    let projected = legacy_guide(&bench);
    assert_eq!(projected, legacy.map(|paths| paths.iter().map(|path| path.to_string()).collect()), "Sniff's legacy projection changed");
    for _ in matches {
        assert!(projected.as_ref().is_some_and(|paths| paths.iter().any(|path| path == "app/src/lib.rs")));
    }
}

macro_rules! blast_radius_shapes {
    ($($name:ident: $body:literal => invalid [$($invalid:expr),*], matches [$($index:literal),*], legacy $legacy:expr;)*) => {
        $(
            #[test]
            fn $name() {
                blast_radius_cell($body, &[$($invalid),*], &[$($index),*], $legacy);
            }
        )*
    };
}

blast_radius_shapes! {
    blast_radius_absent: "" => invalid [], matches [], legacy None;
    blast_radius_empty_list: "blast_radius: []\n" => invalid [], matches [], legacy Some(&[]);
    blast_radius_explicit_null: "blast_radius: null\n" => invalid [None], matches [], legacy Some(&[]);
    blast_radius_empty_value: "blast_radius:\n" => invalid [None], matches [], legacy Some(&[]);
    blast_radius_one_bad_element: "blast_radius:\n  - app/src/lib.rs\n  - 42\n" => invalid [Some(1)], matches [0], legacy Some(&["app/src/lib.rs"]);
    blast_radius_all_bad_elements: "blast_radius:\n  - 1\n  - {note: SENTINEL-MAP}\n" => invalid [Some(0), Some(1)], matches [], legacy Some(&[]);
    blast_radius_empty_string: "blast_radius:\n  - \"\"\n  - app/src/lib.rs\n" => invalid [Some(0)], matches [1], legacy Some(&["", "app/src/lib.rs"]);
    blast_radius_wrong_type_string: "blast_radius: app/src/lib.rs\n" => invalid [None], matches [], legacy Some(&[]);
    blast_radius_wrong_type_integer: "blast_radius: 7\n" => invalid [None], matches [], legacy Some(&[]);
    blast_radius_wrong_type_mapping: "blast_radius: {path: SENTINEL-MAP}\n" => invalid [None], matches [], legacy Some(&[]);
    blast_radius_flow_list_mixed: "blast_radius: [app/src/lib.rs, true, ./app/src/lib.rs]\n" => invalid [Some(1)], matches [0, 2], legacy Some(&["app/src/lib.rs", "app/src/lib.rs"]);
}

#[test]
fn blast_radius_kind_classifies_without_suppressing_matches() {
    let bench = docs_bench();
    let list = "blast_radius:\n  - app/src/lib.rs\n";
    let cases: [(&str, Option<&str>, bool); 3] =
        [("kind: canonical-documentation\n", Some("canonical-documentation"), false), ("", None, false), ("kind: [SENTINEL-KIND]\n", None, true)];
    for (kind, expected, invalid) in cases {
        let doc = format!("---\n{kind}{list}---\n");
        let cell = bench.cell(&[(DOC, Some(&doc)), ("app/src/lib.rs", Some(&format!("pub fn app() {{ {}; }}\n", kind.len())))]);
        assert_eq!(new_matches(&cell), vec![(0, expected.map(str::to_owned))], "{kind:?}: {}", cell.json);
        if invalid {
            let diagnostic = cell.located(DOC, DiagnosticCode::KindInvalid);
            assert_eq!(diagnostic.field.as_deref(), Some(&["kind".to_owned()][..]));
        } else {
            assert!(cell.diagnostics(DOC).is_empty(), "{kind:?}: {}", cell.json);
        }
    }
}

#[test]
fn blast_radius_matches_old_side_deletions_and_resolves_against_both_sides() {
    let bench = docs_bench();
    // The guide is unchanged; its deleted input matches on the old side and
    // is not unresolved.
    let cell = bench.cell(&[("engine/src/lib.rs", None)]);
    let old: Vec<(Side, Option<u32>)> = cell
        .report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::DocumentationDeclared)
        .map(|rel| (rel.side, rel.evidence.as_ref().and_then(|evidence| evidence.index)))
        .collect();
    assert_eq!(old, vec![(Side::Old, Some(1))], "{}", cell.json);
    assert!(!cell.has_limit(LimitCode::BlastRadiusUnresolved, DOC), "{}", cell.json);
    bench.cell(&[("engine/src/lib.rs", Some("pub fn engine() {}\n"))]);

    // A path on neither side is unresolved, at its element.
    let doc = "---\nblast_radius:\n  - app/src/lib.rs\n  - missing/SENTINEL.rs\n---\n";
    let cell = bench.cell(&[(DOC, Some(doc))]);
    let unresolved: Vec<_> = cell.report.limits.iter().filter(|limit| limit.code == LimitCode::BlastRadiusUnresolved).collect();
    assert_eq!(unresolved.len(), 1, "{}", cell.json);
    assert_eq!(
        (unresolved[0].side, unresolved[0].location.map(|span| span.start.line)),
        (Some(SideOrBoth::New), Some(4)),
        "{}",
        cell.json
    );
}
