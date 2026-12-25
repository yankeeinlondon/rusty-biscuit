//! Written locations across line endings: every structured reader that
//! accepts LF, CRLF, and lone CR as a line break reports the same written
//! line and column for each spelling, with the byte offset of that
//! spelling. TOML rejects a lone CR, and keeps that result.

use std::collections::BTreeMap;

use change_detection::Comparison;
use change_detection::report::{Analysis, DependencyChange, DiagnosticCode, Origin, Report, Side, SideOrBoth, Span};

use crate::common::{Repo, assert_schema_valid};

const ENDINGS: [(&str, &str); 3] = [("lf", "\n"), ("crlf", "\r\n"), ("cr", "\r")];

const MANIFEST: &str = "[package]\nname = \"pkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// `(name, base text, head text)`, LF-spelled; each is written once per
/// ending under `{ending}/`.
type File = (&'static str, &'static str, &'static str);

const FILES: [File; 10] = [
    (
        "docs/guide.md",
        "---\ntitle: Guide\nkind: 42\nblast_radius:\n  - pkg/Cargo.toml\n  - 42\n  - missing/file.rs\n---\n\n# Guide\n",
        "---\ntitle: Guide\nkind: 42\nblast_radius:\n  - pkg/Cargo.toml\n  - 42\n  - missing/file.rs\n---\n\n# Guide\n",
    ),
    ("docs/wrong.md", "---\ntitle: Wrong\nblast_radius: pkg/Cargo.toml\n---\n", "---\ntitle: Wrong\nblast_radius: pkg/Cargo.toml\n---\n"),
    ("docs/duplicate.md", "---\ntitle: A\n---\n", "---\ntitle: A\nother: 1\nother: 2\n---\n"),
    ("docs/tag.md", "---\ntitle: A\n---\n", "---\ntitle: A\nsecret: !tag x\n---\n"),
    ("docs/documents.md", "---\ntitle: A\n---\n", "---\ntitle: A\n--- second\n---\n"),
    ("docs/malformed.md", "---\ntitle: A\n---\n", "---\ntitle: A\n]\n---\n"),
    ("conf/edit.json", "{\n  \"name\": \"a\",\n  \"count\": 1\n}\n", "{\n  \"name\": \"a\",\n  \"count\": 2\n}\n"),
    ("conf/edit.yaml", "name: a\ncount: 1\n", "name: a\ncount: 2\n"),
    ("conf/duplicate.json", "{\n  \"k\": 1\n}\n", "{\n  \"k\": 1,\n  \"k\": 2\n}\n"),
    ("conf/tag.yaml", "name: a\nsecret: x\n", "name: a\nsecret: !tag x\n"),
];

/// A one-based line and column plus the byte offset.
type At = (u32, u32, u64);

fn at(span: &Span) -> (At, Option<At>) {
    let position = |p: &change_detection::report::Position| (p.line, p.column, p.byte);
    (position(&span.start), span.end.as_ref().map(position))
}

/// The byte in `ending`'s spelling of LF `text` at LF byte `byte`.
fn moved(text: &str, (line, column, byte): At, ending: &str) -> At {
    let breaks = text.as_bytes()[..byte as usize].iter().filter(|b| **b == b'\n').count();
    (line, column, byte + (breaks * (ending.len() - 1)) as u64)
}

fn utf8(path: &Option<change_detection::report::GitPath>) -> Option<&str> {
    path.as_ref().and_then(|path| path.as_utf8())
}

/// Every located diagnostic, limit, and configuration change under
/// `{ending}/`, keyed by a label naming the file, the finding, and the side
/// whose text locates it.
fn located(report: &Report, ending: &str) -> BTreeMap<String, (Side, (At, Option<At>))> {
    let prefix = format!("{ending}/");
    let side = |side: Option<SideOrBoth>| if side == Some(SideOrBoth::Old) { Side::Old } else { Side::New };
    let mut out = BTreeMap::new();
    for d in &report.diagnostics {
        if let (Some(name), Some(span)) = (utf8(&d.path).and_then(|p| p.strip_prefix(&prefix)), &d.location) {
            out.insert(format!("{name} {:?} {:?} {:?}", d.code, d.index, d.side), (side(d.side), at(span)));
        }
    }
    for l in &report.limits {
        if let (Some(name), Some(span)) = (utf8(&l.path).and_then(|p| p.strip_prefix(&prefix)), &l.location) {
            out.insert(format!("{name} {:?} {:?}", l.code, l.side), (side(l.side), at(span)));
        }
    }
    for c in &report.config_changes {
        let Some(name) = utf8(&c.new_path).and_then(|p| p.strip_prefix(&prefix)) else { continue };
        for (which, location) in [(Side::Old, &c.old_location), (Side::New, &c.new_location)] {
            if let Some(span) = location {
                out.insert(format!("{name} {:?} {which:?}", c.key), (which, at(span)));
            }
        }
    }
    out
}

fn analyzed(repo: &Repo, comparison: Comparison) -> (Report, String) {
    let report = repo.analyze(comparison);
    let json = assert_schema_valid(&report).to_string();
    (report, json)
}

/// R14-F3.1–.3: frontmatter field, element, and unresolved-target spans,
/// fenced YAML loader problems, and native JSON and YAML change and
/// diagnostic locations give the written line and column for LF, CRLF, and
/// lone CR, with each spelling's own byte offset; valid declarations still
/// match.
#[test]
fn line_endings_locate_structured_findings_on_their_written_lines() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    for (ending, eol) in ENDINGS {
        for (name, base, _) in FILES {
            repo.write(&format!("{ending}/{name}"), &base.replace('\n', eol));
        }
    }
    let base = repo.commit_all("base");
    repo.write("pkg/Cargo.toml", &format!("{MANIFEST}description = \"x\"\n"));
    for (ending, eol) in ENDINGS {
        for (name, _, head) in FILES {
            repo.write(&format!("{ending}/{name}"), &head.replace('\n', eol));
        }
    }
    let head = repo.commit_all("head");
    let (report, json) = analyzed(&repo, Comparison::Commits { base, head });

    let control = located(&report, "lf");
    let written: Vec<(&str, (u32, u32))> = control.iter().map(|(label, (_, ((line, column, _), _)))| (label.as_str(), (*line, *column))).collect();
    let expect = |label: &str, line_column: (u32, u32)| {
        assert!(written.contains(&(label, line_column)), "{label} at {line_column:?}: {written:#?}");
    };
    expect("docs/guide.md KindInvalid None Some(Both)", (3, 7));
    expect("docs/guide.md BlastRadiusInvalidEntry Some(1) Some(Both)", (6, 5));
    expect("docs/guide.md BlastRadiusUnresolved Some(Both)", (7, 5));
    expect("docs/wrong.md BlastRadiusInvalidEntry None Some(Both)", (3, 15));
    expect("docs/duplicate.md DuplicateKey None Some(New)", (4, 1));
    expect("docs/tag.md UnsupportedTag None Some(New)", (3, 9));
    expect("docs/documents.md MultipleDocuments None Some(New)", (3, 1));
    expect("docs/malformed.md MalformedDocument None Some(New)", (3, 1));
    expect("conf/edit.json [\"count\"] Old", (3, 12));
    expect("conf/edit.json [\"count\"] New", (3, 12));
    expect("conf/edit.yaml [\"count\"] Old", (2, 1));
    expect("conf/edit.yaml [\"count\"] New", (2, 1));
    expect("conf/duplicate.json DuplicateKey None Some(New)", (3, 5));
    expect("conf/tag.yaml UnsupportedTag None Some(New)", (2, 1));
    assert_eq!(control.len(), 14, "{control:#?}");

    let text = |name: &str, side: Side| {
        let (_, base, head) = FILES.iter().find(|file| file.0 == name).expect("fixture");
        if side == Side::Old { *base } else { *head }
    };
    for (ending, eol) in ENDINGS {
        let expected: BTreeMap<String, (Side, (At, Option<At>))> = control
            .iter()
            .map(|(label, (side, (start, end)))| {
                let source = text(label.split(' ').next().expect("name"), *side);
                (label.clone(), (*side, (moved(source, *start, eol), end.map(|end| moved(source, end, eol)))))
            })
            .collect();
        assert_eq!(located(&report, ending), expected, "{ending}: {json}");

        let declared: Vec<Side> = report
            .relationships
            .iter()
            .filter(|rel| rel.origin == Origin::DocumentationDeclared && utf8(&rel.to.path) == Some(&format!("{ending}/docs/guide.md")))
            .filter(|rel| utf8(&rel.from.path) == Some("pkg/Cargo.toml"))
            .map(|rel| rel.side)
            .collect();
        assert_eq!(declared, [Side::Old, Side::New], "{ending}: {json}");
    }
}

/// R14-F3.2: an LF opener followed by lone-CR lines places an invalid UTF-8
/// byte at its written line and column.
#[test]
fn line_endings_mixed_utf8_cut_is_located_on_its_written_line() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    let guide = b"---\ntitle: Guide\rsummary: bad by\xffte\rblast_radius: [pkg/Cargo.toml]\r---\r";
    std::fs::create_dir_all(repo.root.join("docs")).unwrap();
    std::fs::write(repo.root.join("docs/guide.md"), guide).unwrap();
    let base = repo.commit_all("base");
    repo.write("pkg/Cargo.toml", &format!("{MANIFEST}description = \"x\"\n"));
    let head = repo.commit_all("head");
    let (report, json) = analyzed(&repo, Comparison::Commits { base, head });
    let byte = guide.iter().position(|byte| *byte == 0xff).expect("invalid byte") as u64;
    let malformed: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagnosticCode::MalformedDocument && utf8(&d.path) == Some("docs/guide.md"))
        .map(|d| (d.side, d.location.as_ref().map(|span| at(span).0)))
        .collect();
    assert_eq!(malformed, [(Some(SideOrBoth::Both), Some((3, 16, byte)))], "{json}");
}

/// `(path, operation, code, side, start)` of every located diagnostic
/// under `{ending}/`, sorted.
type Located = (String, Analysis, DiagnosticCode, Option<SideOrBoth>, At);

fn diagnostics(report: &Report, ending: &str) -> Vec<Located> {
    let prefix = format!("{ending}/");
    let mut found: Vec<Located> = report
        .diagnostics
        .iter()
        .filter_map(|d| {
            let name = utf8(&d.path)?.strip_prefix(&prefix)?;
            Some((name.replace(&format!("p-{ending}"), "pkg"), d.operation, d.code, d.side, at(d.location.as_ref()?).0))
        })
        .collect();
    found.sort();
    found
}

/// R14-F3.4: TOML configuration, a Cargo manifest's typed dependency, and a
/// lockfile's package version keep their field locations with LF and CRLF;
/// TOML still rejects a lone CR as a malformed document, with no structured
/// result.
#[test]
fn line_endings_toml_keeps_crlf_locations_and_rejects_lone_cr() {
    let manifest = |name: &str, dep: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nserde = {dep}\n")
    };
    let lock = |version: &str| format!("version = 4\n\n[[package]]\nname = \"regex\"\nversion = {version}\n");
    let scalar = |count: u8| format!("name = \"a\"\ncount = {count}\n");
    let repo = Repo::new();
    for (ending, eol) in ENDINGS {
        let pkg = format!("p-{ending}");
        repo.write(&format!("{ending}/conf/scalar.toml"), &scalar(1).replace('\n', eol));
        repo.write(&format!("{ending}/{pkg}/Cargo.toml"), &manifest(&pkg, "\"1\"").replace('\n', eol));
        repo.write(&format!("{ending}/{pkg}/src/lib.rs"), "pub fn f() {}\n");
        repo.write(&format!("{ending}/{pkg}/Cargo.lock"), &lock("\"1.0.0\"").replace('\n', eol));
    }
    let base = repo.commit_all("base");
    for (ending, eol) in ENDINGS {
        let pkg = format!("p-{ending}");
        repo.write(&format!("{ending}/conf/scalar.toml"), &scalar(2).replace('\n', eol));
        repo.write(&format!("{ending}/{pkg}/Cargo.toml"), &manifest(&pkg, "5").replace('\n', eol));
        repo.write(&format!("{ending}/{pkg}/Cargo.lock"), &lock("1.0").replace('\n', eol));
    }
    let head = repo.commit_all("head");
    let (report, json) = analyzed(&repo, Comparison::Commits { base, head });

    let scalar_change = |ending: &str| {
        report
            .config_changes
            .iter()
            .find(|c| utf8(&c.new_path) == Some(&format!("{ending}/conf/scalar.toml")) && c.key == ["count"])
            .map(|c| (at(c.old_location.as_ref().expect("old")).0, at(c.new_location.as_ref().expect("new")).0))
    };
    assert_eq!(scalar_change("lf"), Some(((2, 1, 11), (2, 1, 11))), "{json}");
    assert_eq!(scalar_change("crlf"), Some(((2, 1, 12), (2, 1, 12))), "{json}");
    assert_eq!(scalar_change("cr"), None, "{json}");

    let lines = |found: Vec<Located>| found.into_iter().map(|(name, operation, code, side, (line, column, _))| (name, operation, code, side, line, column)).collect::<Vec<_>>();
    let lf = diagnostics(&report, "lf");
    assert!(lf.iter().any(|(name, ..)| name == "pkg/Cargo.toml") && lf.iter().any(|(name, ..)| name == "pkg/Cargo.lock"), "{json}");
    assert!(lf.iter().all(|(.., (line, _, _))| *line > 1), "{json}");
    assert_eq!(lines(diagnostics(&report, "crlf")), lines(lf), "{json}");

    // TOML stops one byte past the first lone CR, which begins line 2.
    let rejected = |file: &str, operation, first: &str| {
        let at = (2, 1, first.len() as u64 + 1);
        [(file.to_owned(), operation, DiagnosticCode::MalformedDocument, Some(SideOrBoth::Old), at), (file.to_owned(), operation, DiagnosticCode::MalformedDocument, Some(SideOrBoth::New), at)]
    };
    let mut expected: Vec<Located> = [
        rejected("conf/scalar.toml", Analysis::Config, "name = \"a\""),
        rejected("pkg/Cargo.lock", Analysis::Cargo, "version = 4"),
        rejected("pkg/Cargo.lock", Analysis::Config, "version = 4"),
        rejected("pkg/Cargo.toml", Analysis::Cargo, "[package]"),
        rejected("pkg/Cargo.toml", Analysis::Config, "[package]"),
    ]
    .into_iter()
    .flatten()
    .collect();
    expected.sort();
    assert_eq!(diagnostics(&report, "cr"), expected, "{json}");
    let dependency_lines = |ending: &str| {
        report
            .dependency_changes
            .iter()
            .filter_map(|change| match change {
                DependencyChange::Manifest(change) if utf8(&change.new_manifest).is_some_and(|path| path.starts_with(&format!("{ending}/"))) => {
                    Some((change.old_location.map(|span| span.start.line), change.new_location.map(|span| span.start.line)))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(dependency_lines("lf"), [(Some(7), Some(7))], "{json}");
    assert_eq!(dependency_lines("crlf"), [(Some(7), Some(7))], "{json}");
    assert!(
        !report.dependency_changes.iter().any(|change| serde_json::to_string(change).expect("serializes").contains("\"cr/")),
        "a rejected manifest or lockfile invents no dependency change: {json}"
    );
}
