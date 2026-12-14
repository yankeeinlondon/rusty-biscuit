//! Every place in `darkmatter-cli` that gives a diagnostic an authored line
//! either retains its captured site or is listed here with the reason it does
//! not. This crate owns the shared engine
//! (`tests/common/located_diagnostic_guard.rs`), so the engine's self-tests,
//! which scan small source trees written to a temporary directory, live here
//! too.

#[path = "../common/located_diagnostic_guard.rs"]
mod engine;

use engine::{By, Entry, Form};


const ENTRIES: &[Entry] = &[
    captured_by(
        "render_style.rs",
        "CliStyleInputs::source_of",
        1,
        ("render_style.rs", "CliStyleInputs::failure"),
        "`failure` and `warning` attach the site `captured_of` cuts from the text the position counts",
    ),
    no_site(
        "render_style.rs",
        "malformed",
        1,
        "it is given the `--style` argument, the path, and the parse error; the style file's bytes went to the parser",
    ),
    no_site(
        "commands/compose.rs",
        "compose_baseline",
        1,
        "the record names the YAML parser's position in the baseline schema file and keeps no line of it",
    ),
    captures("commands/compose/combined.rs", "empty_body_finding", 1, "attaches the excluded block's authored line from the cause"),
    captures(
        "commands/schema/validate.rs",
        "located_warning",
        1,
        "a prompt warning keeps the loaded document's line at its declaration or missing input as its excerpt",
    ),
    no_site(
        "commands/schema/validate.rs",
        "completion_warning",
        1,
        "the related declaration in a referenced schema file is a link; the record's own site, the document's `$schema` reference, carries the excerpt",
    ),
    no_site(
        "commands/trigger_findings.rs",
        "finding_diagnostic",
        1,
        "the position is in a trigger file, whose text the finding does not carry",
    ),
];

const fn captures(path: &'static str, item: &'static str, count: usize, how: &'static str) -> Entry {
    Entry::Captures { path, item, count, how }
}

const fn captured_by(
    path: &'static str,
    item: &'static str,
    count: usize,
    by: (&'static str, &'static str),
    how: &'static str,
) -> Entry {
    Entry::CapturedBy { path, item, count, by: By::Local { path: by.0, item: by.1 }, how }
}

const fn no_site(path: &'static str, item: &'static str, count: usize, reason: &'static str) -> Entry {
    Entry::NoSite { path, item, count, reason }
}

#[test]
fn every_located_diagnostic_retains_its_site_or_is_a_named_exception() {
    engine::assert_accounted(&biscuit_test_harness::manifest_dir!().join("src"), ENTRIES);
}

const FILE: &str = "report.rs";

/// The problems of `entries` against one source file, `report.rs`.
fn problems(source: &str, entries: &[Entry]) -> Vec<String> {
    problems_in(&[(FILE, source)], entries)
}

fn problems_in(files: &[(&str, &str)], entries: &[Entry]) -> Vec<String> {
    engine::problems(&sources(files), entries)
}

fn sources(files: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    let temp = tempfile::tempdir().expect("temp dir");
    for (path, text) in files {
        let file = temp.path().join(path);
        std::fs::create_dir_all(file.parent().expect("a file has a parent")).expect("source dir");
        std::fs::write(file, text).expect("source file");
    }
    engine::sources(temp.path())
}

/// `(item, form, line)` of every construction in one source file.
fn sites(source: &str) -> Vec<(String, Form, usize)> {
    engine::scan(&sources(&[(FILE, source)])).into_iter().map(|site| (site.item, site.form, site.line)).collect()
}

const fn capturing(item: &'static str, count: usize) -> Entry {
    Entry::Captures { path: FILE, item, count, how: "sets the excerpt beside the position" }
}

const fn excepted(item: &'static str, count: usize) -> Entry {
    Entry::NoSite { path: FILE, item, count, reason: "the value was supplied, not authored" }
}

#[track_caller]
fn assert_one(problems: &[String], needles: &[&str]) {
    assert!(
        problems.len() == 1 && needles.iter().all(|needle| problems[0].contains(needle)),
        "expected one problem containing {needles:?}, got {problems:#?}"
    );
}

#[test]
fn each_construction_form_is_found_with_its_item_and_line() {
    let found = sites(
        "impl Report {\n\
         \x20   fn at(&self) -> DiagnosticSource {\n\
         \x20       crate::findings::DiagnosticSource::at(None, 1, 2)\n\
         \x20   }\n\
         }\n\
         fn literal(line: usize) -> Option<DiagnosticSource> {\n\
         \x20   Some(DiagnosticSource { line: Some(line), ..DiagnosticSource::file_only(None) })\n\
         }\n\
         fn shorthand(line: Option<usize>) {\n\
         \x20   let _ = DiagnosticSource { file: None, line, column: None, section: None, inserted: false };\n\
         }\n\
         fn assign(record: &mut Diagnostic) {\n\
         \x20   if let Some(source) = &mut record.source {\n\
         \x20       source.line = Some(3);\n\
         \x20   }\n\
         \x20   record.source.line = Some(4);\n\
         }\n\
         mod events {\n\
         \x20   fn event() {\n\
         \x20       let _ = EventLocation {\n\
         \x20           file: String::new(),\n\
         \x20           line: NonZeroUsize::new(1),\n\
         \x20           column: None,\n\
         \x20           section: None,\n\
         \x20       };\n\
         \x20   }\n\
         }\n\
         fn warning(line: usize) {\n\
         \x20   let _ = x.map(|line| WarningLocation { line, column: None, span: None });\n\
         }\n\
         fn reference(position: Option<(usize, usize)>) {\n\
         \x20   let _ = position.map(|(line, column)| DiagnosticSource::at(None, line, column));\n\
         }\n",
    );

    assert_eq!(
        found,
        [
            ("Report::at".to_string(), Form::At, 3),
            ("literal".to_string(), Form::SourceLiteral, 7),
            ("shorthand".to_string(), Form::SourceLiteral, 10),
            ("assign".to_string(), Form::LineAssignment, 14),
            ("assign".to_string(), Form::LineAssignment, 16),
            ("events::event".to_string(), Form::EventLocation, 20),
            ("warning".to_string(), Form::WarningLocation, 29),
            ("reference".to_string(), Form::At, 32),
        ]
    );
}

#[test]
fn a_shape_that_builds_no_located_position_is_not_found() {
    let found = sites(
        "pub struct DiagnosticSource {\n    pub line: Option<usize>,\n}\n\
         pub struct EventLocation { pub line: Option<usize> }\n\
         impl DiagnosticSource {\n    pub fn file_only() -> Self { Self { line: None } }\n}\n\
         impl<'a> From<&'a str> for WarningLocation { fn from(_: &str) -> Self { todo!() } }\n\
         fn signature() -> DiagnosticSource {\n    todo!()\n}\n\
         fn qualified() -> crate::findings::DiagnosticSource {\n    todo!()\n}\n\
         fn file_only() {\n\
         \x20   let _ = DiagnosticSource { file: None, line: None, column: None, section: None, inserted: false };\n\
         \x20   let _ = EventLocation { file: String::new(), line: None, column: None, section: None };\n\
         \x20   let _ = DiagnosticSource { inserted: true, ..base };\n\
         }\n\
         fn patterns(source: DiagnosticSource, other: &Diagnostic) {\n\
         \x20   let DiagnosticSource { line, .. } = source;\n\
         \x20   let DiagnosticSource { line: first, column: _, file: _, section: _, inserted: _ } = other.source.clone();\n\
         \x20   if let Some(DiagnosticSource { line: Some(line), column, .. }) = &other.source {}\n\
         \x20   match event {\n\
         \x20       EventLocation { line: Some(line), file, column, section } => {}\n\
         \x20       _ => {}\n\
         \x20   }\n\
         }\n\
         fn parameter(WarningLocation { line, column, span }: WarningLocation) {}\n\
         fn other_lines(problem: &mut ValidationProblem, source: &mut DiagnosticSource) {\n\
         \x20   problem.line = Some(1);\n\
         \x20   directive.line = Some(2);\n\
         \x20   source.line = None;\n\
         \x20   let _ = source.line == Some(3);\n\
         \x20   source.line_number = Some(4);\n\
         }\n\
         // DiagnosticSource::at(None, 1, 1) and source.line = Some(1)\n\
         /// `DiagnosticSource { line: Some(1), .. }`\n\
         fn text() -> &'static str {\n    \"DiagnosticSource::at(None, 1, 1) EventLocation { line: Some(1) }\"\n}\n\
         #[cfg(test)]\nmod tests {\n    fn fixture() {\n        let _ = DiagnosticSource::at(None, 1, 1);\n    }\n}\n",
    );

    assert_eq!(found, []);
}

#[test]
fn a_test_only_module_file_is_not_scanned() {
    let files = [
        ("lib.rs", "#[cfg(test)]\nmod tests;\nfn run() {}\n"),
        ("tests.rs", "fn fixture() { let _ = DiagnosticSource::at(None, 1, 1); }\n"),
    ];

    assert_eq!(problems_in(&files, &[]), Vec::<String>::new());
}

#[test]
fn a_match_arm_value_is_a_construction() {
    let found = sites(
        "fn arm(column: Option<usize>, line: usize) -> DiagnosticSource {\n\
         \x20   match column {\n\
         \x20       Some(column) => DiagnosticSource::at(None, line, column),\n\
         \x20       None => DiagnosticSource { line: Some(line), ..DiagnosticSource::file_only(None) },\n\
         \x20   }\n\
         }\n",
    );

    assert_eq!(found, [("arm".to_string(), Form::At, 3), ("arm".to_string(), Form::SourceLiteral, 4)]);
}

#[test]
fn a_closure_belongs_to_its_enclosing_function() {
    let source = "impl Report {\n\
                  \x20   fn rows(&self) -> Vec<DiagnosticSource> {\n\
                  \x20       self.rows.iter().map(|row| {\n\
                  \x20           DiagnosticSource::at(None, row.line, row.column)\n\
                  \x20       }).collect()\n\
                  \x20   }\n\
                  }\n";

    assert_eq!(sites(source), [("Report::rows".to_string(), Form::At, 4)]);
    assert_eq!(problems(source, &[excepted("Report::rows", 1)]), Vec::<String>::new());
}

const MIXED: &str = "fn mixed(text: &str, supplied: bool) -> Diagnostic {\n\
                     \x20   if supplied {\n\
                     \x20       return Diagnostic::new().with_source(DiagnosticSource::at(None, 1, 1));\n\
                     \x20   }\n\
                     \x20   Diagnostic::new().with_source(DiagnosticSource::at(None, 2, 1)).with_excerpt(text)\n\
                     }\n";

#[test]
fn a_fully_accounted_set_passes() {
    let files = [
        (FILE, MIXED),
        ("build.rs", "fn position() -> DiagnosticSource {\n    DiagnosticSource::at(None, 1, 1)\n}\nfn attach(record: Diagnostic) -> Diagnostic {\n    record.with_excerpt(line())\n}\n"),
        ("seed.rs", "fn seed(path: PathBuf) -> DiagnosticSource {\n    DiagnosticSource::file_only(Some(path))\n}\n"),
        ("remote.rs", "fn remote() -> DiagnosticSource {\n    DiagnosticSource::at(None, 1, 1)\n}\n"),
    ];
    let entries = [
        capturing("mixed", 1),
        excepted("mixed", 1),
        Entry::CapturedBy {
            path: "build.rs",
            item: "position",
            count: 1,
            by: By::Local { path: "build.rs", item: "attach" },
            how: "attach adds the line it was given",
        },
        Entry::CapturedBy {
            path: "remote.rs",
            item: "remote",
            count: 1,
            by: By::External { krate: "darkmatter", item: "report_diagnostics::warning_diagnostic" },
            how: "the library attaches the excerpt it holds",
        },
        Entry::LinkOnly { path: "seed.rs", item: "seed", anchor: "DiagnosticSource::file_only", reason: "a seed names only its file" },
    ];

    assert_eq!(problems_in(&files, &entries), Vec::<String>::new());
}

#[test]
fn an_unaccounted_construction_fails_with_both_ways_out() {
    let found = problems("fn build() -> DiagnosticSource {\n    DiagnosticSource::at(None, 1, 1)\n}\n", &[]);

    assert_one(&found, &["unaccounted located diagnostic in `build`", "report.rs:2", "retain the captured site", "Entry::NoSite", "one reason"]);
}

#[test]
fn a_count_that_does_not_add_up_fails() {
    assert_one(&problems(MIXED, &[capturing("mixed", 1)]), &["changed count in `mixed`", "account for 1", "found 2", "report.rs:3", "report.rs:5"]);
}

#[test]
fn a_new_construction_in_a_listed_mixed_item_fails() {
    let grown = MIXED.replace(
        "    if supplied {",
        "    if text.is_empty() {\n        return Diagnostic::new().with_source(DiagnosticSource::at(None, 3, 1));\n    }\n    if supplied {",
    );

    assert_one(&problems(&grown, &[capturing("mixed", 1), excepted("mixed", 1)]), &["changed count in `mixed`", "Captures 1 + NoSite 1", "found 3"]);
}

#[test]
fn a_stale_entry_fails() {
    let source = "fn build() -> DiagnosticSource {\n    DiagnosticSource::file_only(None)\n}\n";

    assert_one(&problems(source, &[excepted("build", 1)]), &["stale NoSite entry for build (report.rs)", "builds no located position"]);
    assert_one(
        &problems(source, &[Entry::NoSite { path: "gone.rs", item: "build", count: 1, reason: "the value was supplied" }]),
        &["stale NoSite entry for build (gone.rs)", "did not read"],
    );
}

#[test]
fn a_duplicate_entry_fails() {
    let source = "fn build() -> DiagnosticSource {\n    DiagnosticSource::at(None, 1, 1)\n}\n";

    assert_one(&problems(source, &[excepted("build", 1), excepted("build", 1)]), &["duplicate NoSite entry for build"]);
}

#[test]
fn an_entry_without_a_reason_or_a_count_fails() {
    let source = "fn build() -> DiagnosticSource {\n    DiagnosticSource::at(None, 1, 1)\n}\n";

    assert_one(
        &problems(source, &[Entry::NoSite { path: FILE, item: "build", count: 1, reason: " " }]),
        &["NoSite entry for build (report.rs) has no reason"],
    );
    let zero = problems(source, &[excepted("build", 0)]);
    assert!(zero.iter().any(|problem| problem.contains("has a zero count")), "{zero:#?}");
}

#[test]
fn a_capturing_entry_on_an_item_that_captures_nothing_fails() {
    let source = "fn build() -> Diagnostic {\n    Diagnostic { source: DiagnosticSource::at(None, 1, 1), excerpt: None }\n}\n";

    assert_one(&problems(source, &[capturing("build", 1)]), &["Captures entry for build", "holds no capture spelling"]);
    assert_eq!(problems(&source.replace("excerpt: None", "excerpt: Some(line)"), &[capturing("build", 1)]), Vec::<String>::new());
}

#[test]
fn a_captured_by_entry_must_name_an_existing_capturing_item() {
    let source = "fn position() -> DiagnosticSource {\n    DiagnosticSource::at(None, 1, 1)\n}\nfn plain(record: Diagnostic) -> Diagnostic {\n    record\n}\n";
    let by = |item: &'static str| Entry::CapturedBy {
        path: FILE,
        item: "position",
        count: 1,
        by: By::Local { path: FILE, item },
        how: "the caller attaches the line",
    };

    assert_one(&problems(source, &[by("attach")]), &["names a capturer that does not exist", "`attach` in report.rs"]);
    assert_one(&problems(source, &[by("plain")]), &["its capturer `plain` (report.rs) holds no capture spelling"]);
    assert_one(
        &problems(source, &[Entry::CapturedBy { path: FILE, item: "position", count: 1, by: By::External { krate: "", item: "x" }, how: "elsewhere" }]),
        &["external capturer without its crate and item"],
    );
}

#[test]
fn a_link_only_entry_must_keep_its_item_and_anchor() {
    let source = "fn seed(path: PathBuf) -> DiagnosticSource {\n    DiagnosticSource::file_only(Some(path))\n}\n";
    let link = |item: &'static str, anchor: &'static str| Entry::LinkOnly { path: FILE, item, anchor, reason: "a seed names only its file" };

    assert_eq!(problems(source, &[link("seed", "file_only(")]), Vec::<String>::new());
    assert_one(&problems(source, &[link("seed", "seed_site(")]), &["stale LinkOnly entry for seed", "no longer contains its anchor `seed_site(`"]);
    assert_one(&problems(source, &[link("gone", "file_only(")]), &["stale LinkOnly entry for gone", "holds no item `gone`"]);
}

#[test]
fn an_empty_scan_fails() {
    assert_one(&engine::problems(&std::collections::BTreeMap::new(), &[]), &["scanned no production source"]);
}
