use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::report::{FileAnalysis, GitOid, Position, Severity};
use crate::side::{
    DocumentHeader, MAX_ANALYZED_FILE_BYTES, MAX_DOCUMENT_HEADER_BYTES, MAX_FRONTMATTER_BYTES, MAX_RELATIONSHIPS_PER_ORIGIN,
    MemorySnapshot, ReadError, ReadOutcome,
};

const DOC: &str = "docs/guide.md";

fn row(kind: FileKind, old: Option<&str>, new: Option<&str>) -> FileChange {
    FileChange {
        old_path: old.map(GitPath::from),
        new_path: new.map(GitPath::from),
        old_entry: None,
        new_entry: None,
        kind,
        content_changed: true,
        mode_changed: false,
        type_changed: false,
        rename_evidence: None,
        staging: None,
        owners: None,
        analysis: FileAnalysis::FileLevel,
        unassigned_ranges: None,
    }
}

fn modified(path: &str) -> FileChange {
    row(FileKind::Modified, Some(path), Some(path))
}

fn sides() -> (MemorySnapshot, MemorySnapshot) {
    (
        MemorySnapshot::new(Side::Old).with_file("src/lib.rs", "old"),
        MemorySnapshot::new(Side::New).with_file("src/lib.rs", "new"),
    )
}

/// Both sides carry `doc` unchanged at [`DOC`] beside a modified `src/lib.rs`.
fn unchanged_doc(doc: &str) -> (MemorySnapshot, MemorySnapshot, Vec<FileChange>) {
    let (old, new) = sides();
    (old.with_file(DOC, doc), new.with_file(DOC, doc), vec![modified("src/lib.rs")])
}

struct Outcome {
    relationships: Vec<Relationship>,
    findings: Findings,
    interpreted: PathInterpretations,
}

impl Outcome {
    fn codes(&self) -> Vec<DiagnosticCode> {
        let mut codes: Vec<_> = self.findings.diagnostics.iter().map(|d| d.code).collect();
        codes.sort();
        codes
    }

    fn limit_codes(&self) -> Vec<LimitCode> {
        let mut codes: Vec<_> = self.findings.limits.iter().map(|l| l.code).collect();
        codes.sort();
        codes
    }

    fn only_diagnostic(&self) -> &Diagnostic {
        assert_eq!(self.findings.diagnostics.len(), 1, "{:?}", self.findings.diagnostics);
        &self.findings.diagnostics[0]
    }

    fn only_limit(&self) -> &Limit {
        assert_eq!(self.findings.limits.len(), 1, "{:?}", self.findings.limits);
        &self.findings.limits[0]
    }

    fn is_empty(&self) -> bool {
        self.relationships.is_empty() && self.findings.limits.is_empty() && self.findings.diagnostics.is_empty()
    }
}

fn run_with_root(
    old: &dyn Snapshot,
    new: &dyn Snapshot,
    files: &[FileChange],
    root: Option<&Path>,
) -> Outcome {
    let mut findings = Findings::default();
    let changed_paths = crate::changed_paths_by_side(files);
    let (relationships, interpreted) = match_documents(old, new, files, &changed_paths, root, &mut findings);
    Outcome {
        relationships,
        findings,
        interpreted,
    }
}

fn run(old: &dyn Snapshot, new: &dyn Snapshot, files: &[FileChange]) -> Outcome {
    run_with_root(old, new, files, Some(Path::new("/repo")))
}

fn declared(side: Side, from: &str, document: &str, index: u32) -> (Side, GitPath, GitPath, Option<u32>) {
    (side, GitPath::from(from), GitPath::from(document), Some(index))
}

fn matches(outcome: &Outcome) -> Vec<(Side, GitPath, GitPath, Option<u32>)> {
    outcome
        .relationships
        .iter()
        .map(|r| {
            assert_eq!(r.origin, Origin::DocumentationDeclared);
            assert_eq!(r.from.kind_of, EndpointType::Path);
            assert_eq!(r.to.kind_of, EndpointType::Document);
            let evidence = r.evidence.as_ref().expect("evidence");
            assert_eq!(evidence.field.as_deref(), Some("blast_radius"));
            (
                r.side,
                r.from.path.clone().expect("from path"),
                r.to.path.clone().expect("to path"),
                evidence.index,
            )
        })
        .collect()
}

fn line_col(span: Option<Span>) -> (u32, u32) {
    let start = span.expect("location").start;
    (start.line, start.column)
}

#[test]
fn documentation_unchanged_doc_matches_changed_input_on_both_sides() {
    let (old, new, files) =
        unchanged_doc("---\nkind: canonical-documentation\nblast_radius:\n  - src/lib.rs\n---\n# Guide\n");

    let outcome = run(&old, &new, &files);

    assert_eq!(
        matches(&outcome),
        vec![declared(Side::Old, "src/lib.rs", DOC, 0), declared(Side::New, "src/lib.rs", DOC, 0)]
    );
    for relationship in &outcome.relationships {
        let evidence = relationship.evidence.as_ref().expect("evidence");
        assert_eq!(evidence.document_exists_on_new_side, Some(true));
        assert_eq!(evidence.document_kind.as_deref(), Some("canonical-documentation"));
        assert!(relationship.via.is_empty());
    }
    assert!(outcome.findings.diagnostics.is_empty());
    assert!(outcome.findings.limits.is_empty());
}

#[test]
fn documentation_absent_field_and_empty_list_declare_nothing() {
    for doc in ["---\ntitle: Guide\n---\n", "---\nblast_radius: []\n---\n", "# no frontmatter\n", ""] {
        let (old, new, files) = unchanged_doc(doc);
        assert!(run(&old, &new, &files).is_empty(), "{doc:?}");
    }
}

#[test]
fn documentation_explicit_null_is_a_located_whole_field_diagnostic() {
    let (old, new, files) = unchanged_doc("---\ntitle: x\nblast_radius:\n---\n");

    let outcome = run(&old, &new, &files);

    let diagnostic = outcome.only_diagnostic();
    assert_eq!(diagnostic.code, DiagnosticCode::BlastRadiusInvalidEntry);
    assert_eq!(diagnostic.severity, Severity::Warning);
    assert_eq!(diagnostic.operation, Analysis::Documentation);
    assert_eq!(diagnostic.side, Some(SideOrBoth::Both));
    assert_eq!(diagnostic.path, Some(GitPath::from(DOC)));
    assert_eq!(diagnostic.field, Some(vec!["blast_radius".to_owned()]));
    assert_eq!(diagnostic.index, None);
    assert_eq!(line_col(diagnostic.location), (3, 1));
    assert!(outcome.relationships.is_empty());
}

#[test]
fn documentation_wrong_whole_field_type_is_diagnosed() {
    let (old, new, files) = unchanged_doc("---\nblast_radius: src/lib.rs\n---\n");

    let outcome = run(&old, &new, &files);

    let diagnostic = outcome.only_diagnostic();
    assert_eq!(diagnostic.code, DiagnosticCode::BlastRadiusInvalidEntry);
    assert_eq!(diagnostic.index, None);
    assert_eq!(line_col(diagnostic.location), (2, 15));
    assert!(outcome.relationships.is_empty());
}

#[test]
fn documentation_valid_strings_are_kept_beside_malformed_elements() {
    let (old, new, files) = unchanged_doc("---\nblast_radius:\n  - 42\n  - ''\n  - src/lib.rs\n---\n");

    let outcome = run(&old, &new, &files);

    assert_eq!(
        matches(&outcome),
        vec![declared(Side::Old, "src/lib.rs", DOC, 2), declared(Side::New, "src/lib.rs", DOC, 2)]
    );
    let located: Vec<_> = outcome
        .findings
        .diagnostics
        .iter()
        .map(|d| (d.code, d.index, line_col(d.location)))
        .collect();
    assert_eq!(
        located,
        vec![
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(0), (3, 5)),
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(1), (4, 5)),
        ]
    );
}

#[test]
fn documentation_all_bad_elements_are_each_diagnosed() {
    let (old, new, files) = unchanged_doc("---\nblast_radius: [1, null, '']\n---\n");

    let outcome = run(&old, &new, &files);

    let indices: Vec<_> = outcome.findings.diagnostics.iter().map(|d| d.index).collect();
    assert_eq!(indices, vec![Some(0), Some(1), Some(2)]);
    assert!(outcome.relationships.is_empty());
}

#[test]
fn documentation_kind_is_classification_only() {
    let cases = [
        ("", None, false),
        ("kind: reference\n", Some("reference"), false),
        ("kind: 7\n", None, true),
        ("kind: [a]\n", None, true),
        ("kind:\n", None, true),
    ];
    for (kind, expected, invalid) in cases {
        let (old, new, files) = unchanged_doc(&format!("---\n{kind}blast_radius: [src/lib.rs]\n---\n"));

        let outcome = run(&old, &new, &files);

        assert_eq!(outcome.relationships.len(), 2, "{kind:?}");
        for relationship in &outcome.relationships {
            let evidence = relationship.evidence.as_ref().expect("evidence");
            assert_eq!(evidence.document_kind.as_deref(), expected, "{kind:?}");
        }
        if invalid {
            let diagnostic = outcome.only_diagnostic();
            assert_eq!(diagnostic.code, DiagnosticCode::KindInvalid);
            assert_eq!(diagnostic.field, Some(vec!["kind".to_owned()]));
            assert_eq!(line_col(diagnostic.location).0, 2, "{kind:?}");
        } else {
            assert!(outcome.findings.diagnostics.is_empty(), "{kind:?}");
        }
    }
}

#[test]
fn documentation_removed_declaration_stays_visible_on_the_old_side() {
    let (old, new) = sides();
    let old = old.with_file(DOC, "---\nblast_radius: [src/lib.rs]\n---\n");
    let new = new.with_file(DOC, "---\ntitle: x\n---\n");
    let files = [modified("src/lib.rs"), modified(DOC)];

    let outcome = run(&old, &new, &files);

    assert_eq!(matches(&outcome), vec![declared(Side::Old, "src/lib.rs", DOC, 0)]);
    let evidence = outcome.relationships[0].evidence.as_ref().expect("evidence");
    assert_eq!(evidence.document_exists_on_new_side, Some(true));
}

#[test]
fn documentation_deleted_input_matches_its_old_path() {
    let doc = "---\nblast_radius: [src/gone.rs]\n---\n";
    let old = MemorySnapshot::new(Side::Old)
        .with_file("src/gone.rs", "x")
        .with_file(DOC, doc);
    let new = MemorySnapshot::new(Side::New).with_file(DOC, doc);
    let files = [row(FileKind::Deleted, Some("src/gone.rs"), None)];

    let outcome = run(&old, &new, &files);

    assert_eq!(matches(&outcome), vec![declared(Side::Old, "src/gone.rs", DOC, 0)]);
    // Present on the old side, so the new-side declaration is not unresolved.
    assert!(outcome.findings.limits.is_empty());
    assert!(outcome.findings.diagnostics.is_empty());
}

#[test]
fn documentation_renamed_doc_pairs_its_locations() {
    let doc = "---\nblast_radius: [src/lib.rs]\n---\n";
    let (old, new) = sides();
    let old = old.with_file("docs/a.md", doc).with_file("docs/deleted.md", doc);
    let new = new.with_file("docs/b.md", doc);
    let files = [
        modified("src/lib.rs"),
        row(FileKind::Renamed, Some("docs/a.md"), Some("docs/b.md")),
        row(FileKind::Deleted, Some("docs/deleted.md"), None),
    ];

    let outcome = run(&old, &new, &files);

    let exists: Vec<_> = outcome
        .relationships
        .iter()
        .map(|r| {
            let evidence = r.evidence.as_ref().expect("evidence");
            (r.side, r.to.path.clone().expect("path"), evidence.document_exists_on_new_side)
        })
        .collect();
    assert_eq!(
        exists,
        vec![
            (Side::Old, GitPath::from("docs/a.md"), Some(true)),
            (Side::Old, GitPath::from("docs/deleted.md"), Some(false)),
            (Side::New, GitPath::from("docs/b.md"), Some(true)),
        ]
    );
}

#[test]
fn documentation_matches_manifest_paths() {
    let doc = "---\nblast_radius:\n  - example/lib/src/parser.rs\n  - example/lib/Cargo.toml\n---\n";
    let old = MemorySnapshot::new(Side::Old)
        .with_file("example/lib/Cargo.toml", "a")
        .with_file("example/lib/src/parser.rs", "p")
        .with_file(DOC, doc);
    let new = MemorySnapshot::new(Side::New)
        .with_file("example/lib/Cargo.toml", "b")
        .with_file("example/lib/src/parser.rs", "p")
        .with_file(DOC, doc);
    let files = [modified("example/lib/Cargo.toml")];

    let outcome = run(&old, &new, &files);

    assert_eq!(
        matches(&outcome),
        vec![
            declared(Side::Old, "example/lib/Cargo.toml", DOC, 1),
            declared(Side::New, "example/lib/Cargo.toml", DOC, 1),
        ]
    );
    assert!(outcome.findings.limits.is_empty());
}

#[test]
fn documentation_normalizes_dot_segments_and_absolute_in_root_paths() {
    let (old, new, files) =
        unchanged_doc("---\nblast_radius:\n  - ./src/./lib.rs\n  - /repo/src/lib.rs\n---\n");

    let outcome = run(&old, &new, &files);

    let indices: Vec<_> = matches(&outcome).into_iter().map(|m| (m.0, m.1, m.3)).collect();
    assert_eq!(
        indices,
        vec![
            (Side::Old, GitPath::from("src/lib.rs"), Some(0)),
            (Side::Old, GitPath::from("src/lib.rs"), Some(1)),
            (Side::New, GitPath::from("src/lib.rs"), Some(0)),
            (Side::New, GitPath::from("src/lib.rs"), Some(1)),
        ]
    );
    assert!(outcome.findings.diagnostics.is_empty());
}

#[test]
fn documentation_rejects_absolute_entries_without_or_outside_the_root() {
    let (old, new, files) = unchanged_doc("---\nblast_radius: [/repo/src/lib.rs, /elsewhere/x.rs]\n---\n");

    let bare = run_with_root(&old, &new, &files, None);
    let outside = run(&old, &new, &files);

    assert!(bare.relationships.is_empty());
    assert_eq!(bare.codes(), vec![DiagnosticCode::BlastRadiusInvalidEntry; 2]);
    assert_eq!(outside.relationships.len(), 2);
    let diagnostic = outside.only_diagnostic();
    assert_eq!((diagnostic.code, diagnostic.index), (DiagnosticCode::BlastRadiusInvalidEntry, Some(1)));
}

#[test]
fn documentation_records_how_each_side_interpreted_rooted_entries() {
    // One content digest on both sides: the cached facts still yield a
    // record per side.
    let (old, new, files) = unchanged_doc("---\nblast_radius: [/repo/src/lib.rs, src/lib.rs, ./src/./lib.rs]\n---\n");
    let record = |side, target: Option<&str>| (side, "/repo/src/lib.rs".to_owned(), target.map(str::to_owned));

    let in_root = run(&old, &new, &files);
    let bare = run_with_root(&old, &new, &files, None);

    assert_eq!(
        in_root.interpreted,
        PathInterpretations::from([record(Side::Old, Some("src/lib.rs")), record(Side::New, Some("src/lib.rs"))])
    );
    assert_eq!(
        bare.interpreted,
        PathInterpretations::from([record(Side::Old, None), record(Side::New, None)])
    );
}

#[test]
fn documentation_records_native_interpretation_for_backslash_and_drive_prefix_entries() {
    let (old, new, files) = unchanged_doc(
        "---\nblast_radius:\n  - 'src\\lib.rs'\n  - 'C:src/lib.rs'\n  - './C:src/lib.rs'\n---\n",
    );
    let expected_backslash = if cfg!(windows) { Some("src/lib.rs") } else { Some("src\\lib.rs") };
    let expected_drive = if cfg!(windows) { None } else { Some("C:src/lib.rs") };
    let expected = PathInterpretations::from([
        (Side::Old, "src\\lib.rs".to_owned(), expected_backslash.map(str::to_owned)),
        (Side::New, "src\\lib.rs".to_owned(), expected_backslash.map(str::to_owned)),
        (Side::Old, "C:src/lib.rs".to_owned(), expected_drive.map(str::to_owned)),
        (Side::New, "C:src/lib.rs".to_owned(), expected_drive.map(str::to_owned)),
        (Side::Old, "./C:src/lib.rs".to_owned(), expected_drive.map(str::to_owned)),
        (Side::New, "./C:src/lib.rs".to_owned(), expected_drive.map(str::to_owned)),
    ]);

    assert_eq!(run(&old, &new, &files).interpreted, expected);
    assert_eq!(run_with_root(&old, &new, &files, None).interpreted, expected);
}

#[test]
fn documentation_records_no_path_interpretation_for_portable_relative_entries() {
    let (old, new, files) = unchanged_doc("---\nblast_radius: [src/lib.rs, ./src/./lib.rs]\n---\n");

    assert!(run(&old, &new, &files).interpreted.is_empty());
    assert!(run_with_root(&old, &new, &files, None).interpreted.is_empty());
}

#[test]
fn documentation_rejects_parent_bearing_and_dot_only_entries() {
    let (old, new, files) = unchanged_doc("---\nblast_radius: [../src/lib.rs, src/../src/lib.rs, ./]\n---\n");

    let outcome = run(&old, &new, &files);

    assert!(outcome.relationships.is_empty());
    let indices: Vec<_> = outcome.findings.diagnostics.iter().map(|d| (d.code, d.index)).collect();
    assert_eq!(
        indices,
        vec![
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(0)),
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(1)),
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(2)),
        ]
    );
    assert!(outcome.findings.limits.is_empty());
}

#[test]
fn documentation_rejects_directory_and_gitlink_targets() {
    let (old, mut new, files) = unchanged_doc("---\nblast_radius: [src, vendor/sub]\n---\n");
    let mut old = old;
    for snapshot in [&mut old, &mut new] {
        let gitlink = Entry::Gitlink {
            commit: GitOid("4aee4f18274eb0bd3d956189d95b60e5234582d8".to_owned()),
        };
        snapshot.insert_entry(b"vendor/sub", gitlink, None);
    }
    let files = [files, vec![modified("vendor/sub")]].concat();

    let outcome = run(&old, &new, &files);

    assert!(outcome.relationships.is_empty());
    let indices: Vec<_> = outcome.findings.diagnostics.iter().map(|d| (d.code, d.index, d.side)).collect();
    assert_eq!(
        indices,
        vec![
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(0), Some(SideOrBoth::Both)),
            (DiagnosticCode::BlastRadiusInvalidEntry, Some(1), Some(SideOrBoth::Both)),
        ]
    );
}

#[test]
fn documentation_target_absent_from_both_sides_is_unresolved() {
    let doc = "---\nblast_radius:\n  - src/lib.rs\n  - src/missing.rs\n---\n";
    let (old, new, files) = unchanged_doc(doc);
    let old = old.with_file("src/old_only.rs", "x");

    let outcome = run(&old, &new, &files);

    assert_eq!(outcome.relationships.len(), 2);
    let limit = outcome.only_limit();
    assert_eq!(limit.code, LimitCode::BlastRadiusUnresolved);
    assert_eq!(limit.analysis, Analysis::Documentation);
    assert_eq!(limit.side, Some(SideOrBoth::Both));
    assert_eq!(limit.path, Some(GitPath::from(DOC)));
    assert_eq!(line_col(limit.location), (4, 5));

    // A target present on only one side is not unresolved.
    let (old, new, files) = unchanged_doc("---\nblast_radius: [src/old_only.rs]\n---\n");
    let old = old.with_file("src/old_only.rs", "x");
    assert!(run(&old, &new, &files).is_empty());
}

#[test]
fn documentation_malformed_fenced_frontmatter_is_located_in_the_document() {
    let doc = "---\ntitle: x\nblast_radius: [src/lib.rs\n---\n";
    let (old, new, files) = unchanged_doc(doc);

    let outcome = run(&old, &new, &files);

    let diagnostic = outcome.only_diagnostic();
    assert_eq!(diagnostic.code, DiagnosticCode::MalformedDocument);
    assert!(line_col(diagnostic.location).0 >= 3, "{:?}", diagnostic.location);
    assert!(outcome.relationships.is_empty());
}

#[test]
fn documentation_fence_mismatch_is_malformed() {
    let (old, new, files) = unchanged_doc("----\nblast_radius: [src/lib.rs]\n----\n");

    let outcome = run(&old, &new, &files);

    assert_eq!(outcome.codes(), vec![DiagnosticCode::MalformedDocument]);
    assert!(outcome.relationships.is_empty());
}

#[test]
fn documentation_duplicate_key_location_is_translated_to_the_document() {
    let doc = "---\ntitle: x\nblast_radius: [src/lib.rs]\nblast_radius: []\n---\n";
    let (old, new, files) = unchanged_doc(doc);

    let outcome = run(&old, &new, &files);

    let diagnostic = outcome.only_diagnostic();
    assert_eq!(diagnostic.code, DiagnosticCode::DuplicateKey);
    let expected = doc.find("blast_radius: []").expect("duplicate") as u64;
    let start = diagnostic.location.expect("location").start;
    assert_eq!(start, Position { line: 4, column: 1, byte: expected });
    assert!(outcome.relationships.is_empty());
}

#[test]
fn documentation_duplicate_key_offset_accounts_for_a_bom_and_crlf() {
    let doc = "\u{feff}---\r\nblast_radius: []\r\nblast_radius: []\r\n---\r\n";
    let (old, new, files) = unchanged_doc(doc);

    let outcome = run(&old, &new, &files);

    let start = outcome.only_diagnostic().location.expect("location").start;
    assert_eq!(start.byte, doc.rfind("blast_radius").expect("duplicate") as u64);
    assert_eq!(start.line, 3);
}

#[test]
fn documentation_strict_yaml_rejects_tags_keys_and_extra_documents() {
    let cases = [
        ("---\nkind: !custom x\nblast_radius: [src/lib.rs]\n---\n", DiagnosticCode::UnsupportedTag, 2),
        ("---\n1: x\nblast_radius: [src/lib.rs]\n---\n", DiagnosticCode::UnsupportedKeyType, 2),
        ("---\nblast_radius: [src/lib.rs]\n--- x\n---\n", DiagnosticCode::MultipleDocuments, 3),
        ("---\nblast_radius: [src/lib.rs]\n...\nzz\n---\n", DiagnosticCode::TrailingContent, 4),
        ("---\n- src/lib.rs\n---\n", DiagnosticCode::MalformedDocument, 2),
    ];
    for (doc, code, line) in cases {
        let (old, new, files) = unchanged_doc(doc);

        let outcome = run(&old, &new, &files);

        let diagnostic = outcome.only_diagnostic();
        assert_eq!(diagnostic.code, code, "{doc:?}");
        assert_eq!(line_col(diagnostic.location).0, line, "{doc:?}");
        assert!(outcome.relationships.is_empty(), "{doc:?}");
    }
}

#[test]
fn documentation_oversized_frontmatter_is_a_located_limit() {
    let big_frontmatter = format!("---\ntitle: {}\nblast_radius: [src/lib.rs]\n---\n", "x".repeat(MAX_FRONTMATTER_BYTES));
    let unclosed_big = format!("---\ntitle: {}\n", "x".repeat(MAX_FRONTMATTER_BYTES + 8 * 1024));
    for doc in [&big_frontmatter, &unclosed_big] {
        let (old, new, files) = unchanged_doc(doc);

        let outcome = run(&old, &new, &files);

        let limit = outcome.only_limit();
        assert_eq!(limit.code, LimitCode::AnalysisLimitReached);
        assert_eq!(limit.path, Some(GitPath::from(DOC)));
        assert_eq!(limit.side, Some(SideOrBoth::Both));
        assert!(outcome.relationships.is_empty());
    }
}

#[test]
fn documentation_large_body_after_small_frontmatter_is_read() {
    for body in [2 * MAX_FRONTMATTER_BYTES, MAX_ANALYZED_FILE_BYTES as usize + 1] {
        let doc = format!("---\nblast_radius: [src/lib.rs]\n---\n{}", "x".repeat(body));
        let (old, new, files) = unchanged_doc(&doc);

        let outcome = run(&old, &new, &files);

        assert_eq!(outcome.relationships.len(), 2, "body of {body} bytes");
        assert!(outcome.findings.limits.is_empty(), "body of {body} bytes");
    }
}

/// A header cut inside an unclosed fence is a size limit, while the same
/// bytes as a complete document are a document without frontmatter.
#[test]
fn documentation_header_cut_differs_from_end_of_file() {
    let unclosed = format!("---\ntitle: {}", "x".repeat(MAX_DOCUMENT_HEADER_BYTES - 11));
    assert_eq!(unclosed.len(), MAX_DOCUMENT_HEADER_BYTES);

    let cut = frontmatter::read_document(unclosed.as_bytes(), false, Path::new(""));
    let whole = frontmatter::read_document(unclosed.as_bytes(), true, Path::new(""));

    assert!(matches!(cut, frontmatter::DocFacts::FrontmatterTooLarge { .. }), "{cut:?}");
    assert!(matches!(whole, frontmatter::DocFacts::Read(_)), "{whole:?}");
}

/// A character left unfinished by the end of a short document is damage at
/// its first byte, whether the fence is unclosed or the closing line runs
/// into it; the same bytes as a cut prefix are the size limit (R15-F1).
#[test]
fn documentation_partial_character_at_end_of_file_is_malformed() {
    for bytes in [&b"---\nsummary: \xE2\x80"[..], &b"---\nk: v\n---\xE2\x80"[..]] {
        let at = bytes.len() as u64 - 2;
        let whole = frontmatter::read_document(bytes, true, Path::new(""));
        let cut = frontmatter::read_document(bytes, false, Path::new(""));

        match &whole {
            DocFacts::Malformed(problems) => {
                let starts: Vec<_> = problems.iter().map(|problem| (problem.code, problem.location.map(|span| span.start.byte))).collect();
                assert_eq!(starts, [(DiagnosticCode::MalformedDocument, Some(at))], "{bytes:?}");
            }
            other => panic!("{bytes:?}: {other:?}"),
        }
        assert!(matches!(cut, DocFacts::FrontmatterTooLarge { .. }), "{bytes:?}: {cut:?}");
    }
}

#[test]
fn documentation_invalid_utf8_body_does_not_hide_frontmatter() {
    let mut doc = b"---\nblast_radius: [src/lib.rs]\n---\n".to_vec();
    doc.extend_from_slice(&[0xff, 0xfe]);
    let (old, new) = sides();
    let (old, new) = (old.with_file(DOC, &doc), new.with_file(DOC, &doc));

    let outcome = run(&old, &new, &[modified("src/lib.rs")]);

    assert_eq!(outcome.relationships.len(), 2);
}

#[test]
fn documentation_ignores_non_markdown_and_matches_suffix_case_insensitively() {
    let doc = "---\nblast_radius: [src/lib.rs]\n---\n";
    let (old, new) = sides();
    let old = old.with_file("README.MD", doc).with_file("notes.txt", doc);
    let new = new.with_file("README.MD", doc).with_file("notes.txt", doc);

    let outcome = run(&old, &new, &[modified("src/lib.rs")]);

    let documents: BTreeSet<_> = outcome.relationships.iter().map(|r| r.to.path.clone()).collect();
    assert_eq!(documents, BTreeSet::from([Some(GitPath::from("README.MD"))]));
}

#[test]
fn documentation_changed_doc_reports_findings_per_side() {
    let (old, new) = sides();
    let old = old.with_file(DOC, "---\nblast_radius: [1]\n---\n");
    let new = new.with_file(DOC, "---\ntitle: x\nblast_radius: [1]\n---\n");

    let outcome = run(&old, &new, &[modified(DOC)]);

    let sides: Vec<_> = outcome.findings.diagnostics.iter().map(|d| d.side).collect();
    assert_eq!(sides, vec![Some(SideOrBoth::Old), Some(SideOrBoth::New)]);
}

#[test]
fn documentation_never_serializes_frontmatter_values() {
    const SENTINEL: &str = "SENTINEL-c0ffee";
    let doc = format!(
        "---\nkind: [{SENTINEL}]\nsecret: {SENTINEL}\nblast_radius:\n  - src/lib.rs\n  - src/{SENTINEL}.rs\n  - ../{SENTINEL}\n  - /{SENTINEL}/x\n---\n"
    );
    let malformed = format!("---\nblast_radius: [{SENTINEL}\n---\n");
    let duplicate = format!("---\n{SENTINEL}: 1\n{SENTINEL}: 2\n---\n");
    let (old, new) = sides();
    let (old, new) = (
        old.with_file(DOC, &doc).with_file("a.md", &malformed).with_file("b.md", &duplicate),
        new.with_file(DOC, &doc).with_file("a.md", &malformed).with_file("b.md", &duplicate),
    );

    let outcome = run(&old, &new, &[modified("src/lib.rs")]);

    assert!(outcome.findings.diagnostics.len() >= 5);
    assert_eq!(outcome.limit_codes(), vec![LimitCode::BlastRadiusUnresolved]);
    let serialized = serde_json::to_string(&(
        &outcome.relationships,
        &outcome.findings.limits,
        &outcome.findings.diagnostics,
    ))
    .expect("serialize");
    assert!(!serialized.contains(SENTINEL), "{serialized}");
}

/// Counts reads across both sides.
struct Counting<'a> {
    inner: MemorySnapshot,
    reads: &'a AtomicUsize,
}

impl Snapshot for Counting<'_> {
    fn side(&self) -> Side {
        self.inner.side()
    }

    fn entries(&self) -> &BTreeMap<Vec<u8>, Entry> {
        self.inner.entries()
    }

    fn read(&self, path: &[u8], limit: u64) -> Result<ReadOutcome, ReadError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.inner.read(path, limit)
    }

    fn read_header(&self, path: &[u8]) -> Result<Option<DocumentHeader>, ReadError> {
        self.reads.fetch_add(1, Ordering::Relaxed);
        self.inner.read_header(path)
    }
}

#[test]
fn documentation_identical_content_is_read_once_for_both_sides() {
    let reads = AtomicUsize::new(0);
    let doc = "---\nblast_radius: [src/lib.rs]\n---\n";
    let (old, new) = sides();
    let old = Counting {
        inner: old.with_file(DOC, doc).with_file("docs/copy.md", doc),
        reads: &reads,
    };
    let new = Counting {
        inner: new.with_file(DOC, doc),
        reads: &reads,
    };

    let outcome = run(&old, &new, &[modified("src/lib.rs")]);

    assert_eq!(outcome.relationships.len(), 3);
    assert_eq!(reads.load(Ordering::Relaxed), 1);
}

#[test]
fn documentation_relationships_are_capped_per_origin() {
    let relationship = |side: Side, from: &str, document: String| Relationship {
        origin: Origin::DocumentationDeclared,
        side,
        from: Endpoint::path(GitPath::from(from)),
        to: Endpoint {
            path: Some(GitPath::new(document)),
            ..Endpoint::new(EndpointType::Document)
        },
        via: Vec::new(),
        conditional: None,
        evidence: None,
    };
    let mut relationships: Vec<_> = (0..=MAX_RELATIONSHIPS_PER_ORIGIN)
        .rev()
        .map(|i| relationship(Side::New, "src/lib.rs", format!("docs/{i:05}.md")))
        .collect();
    relationships.push(relationship(Side::Old, "src/other.rs", "docs/x.md".to_owned()));
    let mut findings = Findings::default();

    cap_per_origin(&mut relationships, &mut findings, Analysis::Documentation);

    assert_eq!(relationships.len(), MAX_RELATIONSHIPS_PER_ORIGIN + 1);
    assert!(!relationships.iter().any(|r| r.to.path == Some(GitPath::from("docs/10000.md"))));
    assert_eq!(findings.limits.len(), 1);
    assert_eq!(findings.limits[0].code, LimitCode::AnalysisLimitReached);
    assert_eq!(findings.limits[0].analysis, Analysis::Documentation);
    assert_eq!(findings.limits[0].origin, Some(Endpoint::path(GitPath::from("src/lib.rs"))));
}

/// Every document keeps only the prefix that decides its frontmatter, and
/// that prefix reads exactly as the whole document does: as the window for
/// one past the header bound, and as the complete file below it. Choosing
/// the prefix examines nothing past the deciding line, except the byte after
/// a lone CR that tells it from CRLF and the rest of a line holding an
/// invalid byte.
#[test]
fn documentation_kept_header_reads_like_the_whole_window() {
    struct Case {
        name: &'static str,
        bytes: Vec<u8>,
        /// The kept length; `None` keeps the whole window.
        kept: Option<usize>,
        /// The most bytes prefix selection may examine; `None` allows the
        /// whole window (an envelope undecided until its end).
        scanned: Option<usize>,
        /// The document reads as malformed: broken YAML, or a near-miss
        /// fence around a mapping.
        malformed: bool,
    }
    let case = |name, bytes: Vec<u8>, kept: Option<usize>, scanned: Option<usize>| Case { name, bytes, kept, scanned, malformed: false };
    let header = |text: &str, body: &str| format!("{text}{body}").into_bytes();
    let fence = "---\nblast_radius: [src/lib.rs]\n---\n";
    let near_miss = |text: &'static str, body: &str| -> Case {
        let scanned = text.len() + usize::from(text.ends_with('\r'));
        Case { malformed: true, ..case(text, header(text, body), Some(text.len()), Some(scanned)) }
    };
    let cases = |body: &str| -> Vec<Case> {
        let at = |text: &str| Some(text.len());
        let crlf = "---\r\nblast_radius: [src/lib.rs]\r\n---\r\n";
        let malformed_yaml = "---\nblast_radius: [\n---\n";
        vec![
            case("lf", header(fence, body), at(fence), at(fence)),
            case("crlf", header(crlf, body), at(crlf), at(crlf)),
            case("bom", header(&format!("\u{feff}{fence}"), body), Some(fence.len() + 3), Some(fence.len() + 3)),
            case("lone cr", header("---\rblast_radius: [src/lib.rs]\r---\r", body), at(fence), Some(fence.len() + 1)),
            Case { malformed: true, ..case("malformed yaml", header(malformed_yaml, body), at(malformed_yaml), at(malformed_yaml)) },
            case("no frontmatter", header("# Guide\n", body), Some(0), Some(1)),
            case("invalid utf-8 first", [b"\xff\xfe".as_slice(), body.as_bytes()].concat(), Some(0), Some(1)),
            case("invalid utf-8 body", [fence.as_bytes(), b"\xff", body.as_bytes()].concat(), at(fence), at(fence)),
            case("two-dash lines", header("--\nblast_radius: [src/lib.rs]\n--\n", body), Some(0), Some(3)),
            case("unclosed fence", header("---\ntitle: x\n", body), None, None),
            // A lone CR ends a blank first line, as it does for the
            // extractor, so the `---` after it opens nothing; only the CR's
            // lookahead byte is examined.
            case("blank lone-cr line then fence", header("\r---\n", body), Some(0), Some(2)),
            case("blank lone-cr lines then fence", header("\r\r---\nblast_radius: [src/lib.rs]\n", body), Some(0), Some(2)),
            near_miss("----\nblast_radius: [src/lib.rs]\n----\n", body),
            near_miss("----\r\nblast_radius: [src/lib.rs]\r\n----\r\n", body),
            near_miss("----\rblast_radius: [src/lib.rs]\r----\r", body),
            near_miss("-----\nblast_radius: [src/lib.rs]\n-----\n", body),
            near_miss("  ----  \nblast_radius: [src/lib.rs]\n----\n", body),
            near_miss("\u{feff}----\nblast_radius: [src/lib.rs]\n----\n", body),
            // Not a mapping: a thematic break around prose reads as no
            // frontmatter, from the same lines.
            case("near-miss prose", header("----\nJust prose.\n----\n", body), Some(22), Some(22)),
            // Never repeated: no frontmatter, decided only at the window's
            // end (or the first invalid byte).
            case("unclosed near-miss", header("----\nblast_radius: [src/lib.rs]\n", body), Some(0), None),
            case("mismatched near-miss", header("----\nblast_radius: [src/lib.rs]\n-----\n", body), Some(0), None),
            case(
                "near-miss cut by invalid utf-8",
                [b"----\nblast_radius: [src/lib.rs]\n\xff".as_slice(), b"----\n", body.as_bytes()].concat(),
                Some(0),
                Some(38),
            ),
        ]
    };
    let line = "Body text that no frontmatter reader needs.\n";
    let long_body = line.repeat(MAX_DOCUMENT_HEADER_BYTES / line.len() + 2);
    for Case { name, bytes, kept, scanned, malformed } in cases(&long_body) {
        assert!(bytes.len() > MAX_DOCUMENT_HEADER_BYTES, "{name}");
        let (kept_len, scanned_len) = frontmatter::header_scan(&bytes);
        assert!(scanned_len <= scanned.unwrap_or(MAX_DOCUMENT_HEADER_BYTES), "{name}: scanned {scanned_len}");
        assert_eq!(kept_len, kept.unwrap_or(MAX_DOCUMENT_HEADER_BYTES), "{name}");
        let header = DocumentHeader::of_vec(bytes.clone());
        let from_arc = DocumentHeader::of(&Arc::from(bytes.clone()));
        let unpinned = DocumentHeader::of_unpinned(bytes.clone());
        assert!(!header.complete && !from_arc.complete && !unpinned.complete, "{name}");
        assert_eq!(header.bytes, from_arc.bytes, "{name}");
        assert_eq!(header.bytes, unpinned.bytes, "{name}");
        assert_eq!(header.bytes.len(), kept_len, "{name}");
        let window = frontmatter::read_document(&bytes[..MAX_DOCUMENT_HEADER_BYTES], false, Path::new(""));
        let kept_facts = frontmatter::read_document(&header.bytes, false, Path::new(""));
        assert_eq!(kept_facts, window, "{name}");
        assert_eq!(matches!(window, DocFacts::Malformed(_)), malformed, "{name}: {window:?}");
    }

    // Below the bound: an undecided envelope is the whole file, and only a
    // document without a leading fence stays whole when Git cannot reload it.
    let short_body = line.repeat(64);
    for Case { name, bytes, kept, scanned, malformed } in cases(&short_body) {
        assert!(bytes.len() <= MAX_DOCUMENT_HEADER_BYTES, "{name}");
        let kept = kept.unwrap_or(bytes.len());
        let (kept_len, scanned_len) = frontmatter::header_scan(&bytes);
        assert_eq!(kept_len, kept, "{name}");
        assert!(scanned_len <= scanned.unwrap_or(bytes.len()), "{name}: scanned {scanned_len}");
        let whole = frontmatter::read_document(&bytes, true, Path::new(""));
        assert_eq!(matches!(whole, DocFacts::Malformed(_)), malformed, "{name}: {whole:?}");
        let header = DocumentHeader::of_vec(bytes.clone());
        let from_arc = DocumentHeader::of(&Arc::from(bytes.clone()));
        assert_eq!(header.bytes, from_arc.bytes, "{name}");
        assert_eq!(header.bytes.len(), kept, "{name}");
        assert_eq!((header.complete, from_arc.complete), (kept == bytes.len(), kept == bytes.len()), "{name}");
        let kept_facts = frontmatter::read_document(&header.bytes, header.complete, Path::new(""));
        assert_eq!(kept_facts, whole, "{name}");

        let unpinned = DocumentHeader::of_unpinned(bytes.clone());
        let unpinned_len = if kept == 0 { bytes.len() } else { kept };
        assert_eq!(unpinned.bytes.len(), unpinned_len, "{name}");
        assert_eq!(unpinned.complete, unpinned_len == bytes.len(), "{name}");
        let unpinned_facts = frontmatter::read_document(&unpinned.bytes, unpinned.complete, Path::new(""));
        assert_eq!(unpinned_facts, whole, "{name}");
    }
}

/// Every short sequence of fence-shaped pieces keeps a prefix that reads as
/// the whole document does, both as a complete file and as a window cut
/// at its end.
#[test]
fn documentation_header_prefix_matches_the_whole_read_for_every_small_shape() {
    let pieces: [&[u8]; 9] = [b"---", b"----", b"\n", b"\r", b" ", b"a: b", "\u{feff}".as_bytes(), b"\xff", b"x"];
    let mut shapes: Vec<Vec<u8>> = vec![Vec::new()];
    let mut frontier = shapes.clone();
    for _ in 0..5 {
        frontier = frontier
            .iter()
            .flat_map(|shape| pieces.iter().map(move |piece| [shape.as_slice(), piece].concat()))
            .collect();
        shapes.extend(frontier.iter().cloned());
    }
    for bytes in shapes {
        let kept = header_len(&bytes);
        let prefix = &bytes[..kept];
        let complete = kept == bytes.len();
        assert_eq!(
            frontmatter::read_document(prefix, complete, Path::new("")),
            frontmatter::read_document(&bytes, true, Path::new("")),
            "{bytes:?} kept {kept}"
        );
        assert_eq!(
            frontmatter::read_document(prefix, false, Path::new("")),
            frontmatter::read_document(&bytes, false, Path::new("")),
            "{bytes:?} cut, kept {kept}"
        );
    }
}

/// The Rust-placement check recognizes exactly the closed envelopes whose
/// prefix `header_len` keeps, and a closing line at the last byte only
/// when the bytes are the whole document.
#[test]
fn documentation_closed_envelope_matches_the_header_decision() {
    let long = format!("---\ntitle: {}\n---\n", "x".repeat(MAX_DOCUMENT_HEADER_BYTES));
    // `(name, bytes, closed when complete, closed when cut)`.
    let cases: [(&str, &[u8], bool, bool); 15] = [
        ("three dashes", b"---\na: 1\n---\n", true, true),
        ("three dashes and body", b"---\na: 1\n---\n# Body\n", true, true),
        ("four dashes", b"----\na: 1\n----\n", true, true),
        ("crlf", b"---\r\na: 1\r\n---\r\n", true, true),
        ("bom", "\u{feff}---\na: 1\n---\n".as_bytes(), true, true),
        ("closing at the end of the file", b"---\na: 1\n---", true, false),
        ("unclosed", b"---\na: 1\n", false, false),
        ("unrepeated near miss", b"----\na: 1\n---\n", false, false),
        ("mismatched near miss", b"----\na: 1\n-----\n", false, false),
        ("rust", b"#[path = \"deep.rs\"]\nmod deep;\n", false, false),
        ("rust after a blank line", b"\n---\na: 1\n---\n", false, false),
        ("cargo script frontmatter", b"---cargo\n[dependencies]\n---\nfn main() {}\n", false, false),
        ("closing past the window", long.as_bytes(), false, false),
        ("partial character after the closing line", b"---\nk: v\n---\xE2\x80", false, false),
        ("unclosed partial character", b"---\nsummary: \xE2\x80", false, false),
    ];
    for (name, bytes, complete, cut) in cases {
        assert_eq!(opens_closed_envelope(bytes, true), complete, "{name}");
        assert_eq!(opens_closed_envelope(bytes, false), cut, "{name}");
        if complete && cut {
            assert!(header_len(bytes) > 0, "{name}");
        }
    }
}
