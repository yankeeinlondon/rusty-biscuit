//! One remedy per failure, keyed on the construct that wrote it: the
//! failure's record, its status block, and the warning it becomes when
//! composition tolerates it all show the same non-empty hint, which names
//! the construct's own edit and no other construct's, and one edit clears
//! the finding.
use std::path::{Path, PathBuf};

use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use darkmatter::findings::Severity;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
use darkmatter::markdown::compose::{ComposeContext, ComposeFailure, ComposeOptions, ComposeReport};

/// `doc.md` of `dir` composed with `options` over the frozen context.
fn compose(
    dir: &Path,
    options: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> (PathBuf, Result<(Markdown, ComposeReport), Box<ComposeFailure>>) {
    let path = dir.join("doc.md");
    let base = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")).with_source_file(path.clone());
    let request = crate::request_support::request_at(dir, options(base));
    let result = Markdown::try_from(path.as_path()).unwrap().compose_with_warnings(&request);
    (path, result)
}

/// A defect, the document and files that raise it, the construct's
/// edit token its hint must name, and the files a one-edit fix writes.
struct Case {
    name: &'static str,
    doc: &'static str,
    files: &'static [(&'static str, &'static str)],
    token: &'static str,
    /// Other constructs' edit tokens the hint must not name.
    absent: &'static [&'static str],
    /// Whether composition tolerates the failure when it ignores invalid
    /// references (`md compose`'s recovery).
    tolerated: bool,
    fix: (&'static str, &'static str),
}

const CASES: &[Case] = &[
    Case { name: "file missing", doc: "# Doc\n\n::file ./missing.md\n", files: &[], token: "`::file`", absent: &["`::code`", "`prologue:`", "`epilogue:`"], tolerated: true, fix: ("missing.md", "text\n") },
    Case { name: "code missing", doc: "# Doc\n\n::code ./missing.txt\n", files: &[], token: "`::code`", absent: &["`::file`", "`prologue:`", "`epilogue:`"], tolerated: true, fix: ("missing.txt", "text\n") },
    Case { name: "prologue missing", doc: "---\nprologue: ./intro.md\n---\n# Doc\n", files: &[], token: "`prologue:`", absent: &["`::file`", "`::code`", "`epilogue:`"], tolerated: true, fix: ("intro.md", "text\n") },
    Case { name: "epilogue missing", doc: "---\nepilogue: ./outro.md\n---\n# Doc\n", files: &[], token: "`epilogue:`", absent: &["`::file`", "`::code`", "`prologue:`"], tolerated: true, fix: ("outro.md", "text\n") },
    Case {
        name: "file unsupported",
        doc: "# Doc\n\n::file ./notes.txt\n",
        files: &[("notes.txt", "notes\n")],
        token: "`::code`",
        absent: &["`prologue:`", "`epilogue:`"],
        tolerated: true,
        fix: ("doc.md", "# Doc\n\n::code ./notes.txt\n"),
    },
    Case {
        name: "prologue unsupported",
        doc: "---\nprologue: ./notes.txt\n---\n# Doc\n",
        files: &[("notes.txt", "notes\n")],
        token: "`prologue:`",
        absent: &["`::file`", "`::code`", "`epilogue:`"],
        tolerated: true,
        fix: ("doc.md", "---\nprologue: ./notes.md\n---\n# Doc\n"),
    },
    Case {
        name: "prologue null",
        doc: "---\nprologue:\n---\n# Doc\n",
        files: &[],
        token: "`prologue:`",
        absent: &["`::file`", "`::code`", "`epilogue:`"],
        tolerated: false,
        fix: ("doc.md", "---\nprologue: []\n---\n# Doc\n"),
    },
    Case {
        name: "child unparseable",
        doc: "# Doc\n\n::file ./part.md\n",
        files: &[("part.md", "---\ntitle: [\n---\nx\n")],
        token: "`---`",
        absent: &["`::code`", "`prologue:`", "`epilogue:`"],
        tolerated: true,
        fix: ("part.md", "---\ntitle: closed\n---\nx\n"),
    },
];

fn write(dir: &Path, case: &Case) {
    std::fs::write(dir.join("doc.md"), case.doc).unwrap();
    std::fs::write(dir.join("notes.md"), "notes\n").unwrap();
    for (name, text) in case.files {
        std::fs::write(dir.join(name), text).unwrap();
    }
}

/// The plain hint a status block shows for a record's `hint`.
fn shown(hint: &str) -> String {
    let mut chars = hint.replace('`', "").chars().collect::<Vec<_>>();
    chars[0] = chars[0].to_ascii_uppercase();
    chars.into_iter().collect()
}

#[test]
fn every_route_shows_the_one_remedy_of_its_construct() {
    for case in CASES {
        let dir = tempfile::tempdir().unwrap();
        let dir = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        write(&dir, case);
        let (_, strict) = compose(&dir, |options| options.with_fail_fast(true));
        let failure = strict.err().unwrap_or_else(|| panic!("{}: fails when strict", case.name));
        let record = error_diagnostics(&failure.error).pop().unwrap();
        let hint = record.hint.clone().unwrap_or_else(|| panic!("{}: no hint: {record:#?}", case.name));
        assert!(!hint.is_empty(), "{}", case.name);
        assert!(hint.contains(case.token), "{}: {hint}", case.name);
        for other in case.absent {
            assert!(!hint.contains(other), "{}: names {other}: {hint}", case.name);
        }

        let block = darkmatter::markdown::errors::as_block_error(&failure.error).expect("a block error");
        let block = strip_escape_codes(block.report_block_error_optimistic(Some(400)));
        let flat = block.replace("┃ ", "").replace('\n', " ");
        assert!(flat.contains(shown(&hint).trim_end_matches('.')), "{}: block hint differs from {hint}: {block}", case.name);

        // Tolerated, the failure is the warning with the same remedy.
        let (_, tolerant) = compose(&dir, |options| options.with_ignore_invalid_references(Some(true)));
        assert_eq!(tolerant.is_ok(), case.tolerated, "{}: {:?}", case.name, tolerant.as_ref().err().map(|failure| &failure.error));
        if let Ok((_, report)) = tolerant {
            let warnings: Vec<_> = report.warnings.iter().map(warning_diagnostic).collect();
            let warning = warnings
                .iter()
                .find(|warning| warning.hint.as_deref() == Some(hint.as_str()))
                .unwrap_or_else(|| panic!("{}: no tolerated warning keeps {hint}: {warnings:#?}", case.name));
            assert_eq!(warning.severity, Severity::Warning, "{}", case.name);
        }

        // One edit clears the finding.
        std::fs::write(dir.join(case.fix.0), case.fix.1).unwrap();
        let (_, fixed) = compose(&dir, |options| options.with_fail_fast(true));
        let (_, report) = fixed.unwrap_or_else(|failure| panic!("{}: the fix composes: {:?}", case.name, failure.error));
        assert!(report.warnings.iter().all(|warning| warning_diagnostic(warning).hint.as_deref() != Some(hint.as_str())), "{}", case.name);
    }
}

/// The tolerated warning's hint of `doc` composed beside `notes.md`, `files`,
/// and the directory `folder`.
fn tolerated_hint(doc: &str, files: &[(&str, &[u8])]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let dir = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    std::fs::write(dir.join("doc.md"), doc).unwrap();
    std::fs::create_dir(dir.join("folder")).unwrap();
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    let (_, result) = compose(&dir, |options| options.with_ignore_invalid_references(Some(true)));
    let (_, report) = result.unwrap_or_else(|failure| panic!("{doc}: tolerated: {:?}", failure.error));
    let [warning] = report.warnings.as_slice() else { panic!("{doc}: {:?}", report.warnings) };
    let record = warning_diagnostic(warning);
    assert_eq!(record.severity, Severity::Warning, "{doc}");
    record.hint.unwrap_or_else(|| panic!("{doc}: no hint"))
}

#[test]
fn a_binary_target_is_never_offered_as_code() {
    let binary: &[(&str, &[u8])] = &[("blob.bin", b"\x89PNG\r\n\x1a\n\xff")];
    let hint = tolerated_hint("# Doc\n\n::file ./blob.bin\n", binary);
    assert!(hint.contains("`.markdown`") && hint.contains("is not UTF-8 text"), "{hint}");
    assert!(!hint.contains("as text with `::code`"), "{hint}");
    let hint = tolerated_hint("---\nprologue: ./blob.bin\n---\n# Doc\n", binary);
    assert_eq!(hint, "point `prologue:` at a Markdown file (`.md` or `.markdown`)");
}

#[test]
fn a_directory_target_is_not_offered_for_creation() {
    for (doc, construct) in [
        ("# Doc\n\n::file ./folder\n", "`::file`"),
        ("# Doc\n\n::code ./folder\n", "`::code`"),
        ("---\nepilogue: ./folder\n---\n# Doc\n", "`epilogue:`"),
    ] {
        let hint = tolerated_hint(doc, &[]);
        assert_eq!(hint, format!("correct the {construct} reference to name a file; folder is a directory"));
    }
}
