//! A Markdown document is read only through its frontmatter header, so the
//! size of its body never hides or changes a `blast_radius` effect (R10-F1).

use change_detection::report::{Analysis, FileAnalysis, LimitCode, Origin, Outcome, Report, Side};
use change_detection::testing::{Parser, analyze_recording_parses};
use change_detection::{AnalysisRequest, Comparison};

use crate::common::{Repo, assert_schema_valid};

const MANIFEST: &str = "[package]\nname = \"pkg\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const EDITED: &str = "[package]\nname = \"pkg\"\nversion = \"0.2.0\"\nedition = \"2024\"\n";
const HEADER: &str = "---\nblast_radius:\n  - pkg/Cargo.toml\n---\n";

/// The documentation reader's input bound: 1 MiB of frontmatter plus 4 KiB
/// of fence slack.
const HEADER_BOUND: usize = 1024 * 1024 + 4 * 1024;

/// A body past the 8 MiB whole-file analysis bound.
fn large_body() -> String {
    "Generated guide text that no frontmatter reader needs.\n".repeat(9 * 1024 * 1024 / 55 + 1)
}

fn analyzed(repo: &Repo, comparison: Comparison) -> (Report, String, Vec<usize>) {
    let (report, parses) = analyze_recording_parses(&AnalysisRequest::new(&repo.root, comparison));
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(report.outcome, Outcome::Completed, "{json}");
    let documentation_inputs = parses
        .iter()
        .filter(|(parser, _)| *parser == Parser::Documentation)
        .map(|(_, bytes)| bytes.len())
        .collect();
    (report, json, documentation_inputs)
}

/// `(side, changed path, document)` for every documentation effect.
fn doc_effects(report: &Report) -> Vec<(Side, String, String)> {
    report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::DocumentationDeclared)
        .map(|rel| {
            let path = |endpoint: &change_detection::report::Endpoint| {
                endpoint.path.as_ref().and_then(|path| path.as_utf8()).unwrap_or_default().to_owned()
            };
            (rel.side, path(&rel.from), path(&rel.to))
        })
        .collect()
}

fn documentation_limits(report: &Report) -> Vec<(LimitCode, Option<String>, Option<u32>)> {
    report
        .limits
        .iter()
        .filter(|limit| limit.analysis == Analysis::Documentation)
        .map(|limit| {
            let path = limit.path.as_ref().and_then(|path| path.as_utf8()).map(str::to_owned);
            (limit.code, path, limit.location.map(|span| span.start.line))
        })
        .collect()
}

fn effect(side: Side, document: &str) -> (Side, String, String) {
    (side, "pkg/Cargo.toml".to_owned(), document.to_owned())
}

#[test]
fn document_header_large_body_keeps_effects_in_every_mode() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("pkg/src/lib.rs", "pub fn f() {}\n");
    repo.write("docs/guide.md", &format!("{HEADER}{}", large_body()));
    repo.write("docs/short.md", HEADER);
    // Frontmatter that itself exceeds the bound stays a located limit.
    let overflow = format!("---\ntitle: {}\nblast_radius: [pkg/Cargo.toml]\n---\n", "x".repeat(HEADER_BOUND));
    repo.write("docs/overflow.md", &overflow);
    let base = repo.commit_all("base");
    repo.write("pkg/Cargo.toml", EDITED);

    let worktree = analyzed(&repo, Comparison::Worktree);
    repo.git(&["add", "pkg/Cargo.toml"]);
    let staged = analyzed(&repo, Comparison::Staged);
    let head = repo.commit_all("edit");
    let commits = analyzed(&repo, Comparison::Commits { base, head });

    for (mode, (report, json, inputs)) in [("worktree", worktree), ("staged", staged), ("commits", commits)] {
        assert_eq!(
            doc_effects(&report),
            vec![
                effect(Side::Old, "docs/guide.md"),
                effect(Side::Old, "docs/short.md"),
                effect(Side::New, "docs/guide.md"),
                effect(Side::New, "docs/short.md"),
            ],
            "{mode}: {json}"
        );
        assert_eq!(
            documentation_limits(&report),
            vec![(LimitCode::AnalysisLimitReached, Some("docs/overflow.md".to_owned()), Some(1))],
            "{mode}: {json}"
        );
        // Identical documents are read once, and never past the header.
        assert_eq!(inputs.len(), 3, "{mode}: {inputs:?}");
        assert!(inputs.iter().all(|len| *len <= HEADER_BOUND), "{mode}: {inputs:?}");
    }
}

#[test]
fn document_header_body_only_edit_matches_on_both_sides() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("docs/guide.md", &format!("{HEADER}{}", large_body()));
    let long = repo.commit_all("long");
    repo.write("pkg/Cargo.toml", EDITED);
    repo.write("docs/guide.md", &format!("{HEADER}# Short\n"));
    let short = repo.commit_all("short");

    for (base, head) in [(long.clone(), short.clone()), (short, long)] {
        let (report, json, inputs) = analyzed(&repo, Comparison::Commits { base, head });

        assert_eq!(
            doc_effects(&report),
            vec![effect(Side::Old, "docs/guide.md"), effect(Side::New, "docs/guide.md")],
            "{json}"
        );
        let guide = report
            .files
            .iter()
            .find(|row| row.new_path.as_ref().and_then(|path| path.as_utf8()) == Some("docs/guide.md"))
            .expect("guide row");
        assert!(guide.content_changed, "{json}");
        assert_eq!(guide.analysis, FileAnalysis::MarkdownFrontmatter, "{json}");
        assert!(
            report.limits.iter().all(|limit| limit.path.as_ref().and_then(|path| path.as_utf8()) != Some("docs/guide.md")),
            "{json}"
        );
        assert!(inputs.iter().all(|len| *len <= HEADER_BOUND), "{inputs:?}");
    }
}

#[test]
fn document_header_large_markdown_renamed_out_of_domain_keeps_old_effect() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("docs/guide.md", &format!("{HEADER}{}", large_body()));
    let base = repo.commit_all("base");
    let bytes = std::fs::read(repo.root.join("docs/guide.md")).expect("read guide");
    std::fs::remove_file(repo.root.join("docs/guide.md")).expect("remove guide");
    std::fs::write(repo.root.join("docs/guide.md.disabled"), bytes).expect("write moved guide");
    repo.write("pkg/Cargo.toml", EDITED);
    let head = repo.commit_all("move");

    let (report, json, _) = analyzed(&repo, Comparison::Commits { base, head });

    assert!(
        report.files.iter().any(|row| row.old_path.as_ref().and_then(|path| path.as_utf8()) == Some("docs/guide.md")
            && row.new_path.as_ref().and_then(|path| path.as_utf8()) == Some("docs/guide.md.disabled")),
        "{json}"
    );
    assert_eq!(doc_effects(&report), vec![effect(Side::Old, "docs/guide.md")], "{json}");
}
