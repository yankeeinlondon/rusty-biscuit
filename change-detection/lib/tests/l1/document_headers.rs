//! A Markdown document is read only through its frontmatter header, so the
//! size of its body never hides or changes a `blast_radius` effect (R10-F1).

use change_detection::report::{
    Analysis, DiagnosticCode, FileAnalysis, LimitCode, Origin, Outcome, Report, Role, Side, SideOrBoth, TargetKind, TestTarget,
};
use change_detection::testing::{Parser, analyze_recording_parses};
use change_detection::{AnalysisRequest, Comparison};

use crate::common::{Damage, Repo, assert_schema_valid};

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
        // Identical documents are read once. The large guide is read, and
        // kept, only through its closing fence; the unclosed-looking
        // overflow keeps the whole bounded window.
        let mut inputs = inputs;
        inputs.sort_unstable();
        assert_eq!(inputs, [HEADER.len(), HEADER.len(), HEADER_BOUND], "{mode}");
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
        assert!(inputs.iter().all(|len| *len < HEADER.len() + 16), "{inputs:?}");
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
fn document_header_body_only_edit_in_local_modes() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("docs/guide.md", &format!("{HEADER}{}", large_body()));
    repo.commit_all("long");
    repo.write("pkg/Cargo.toml", EDITED);
    repo.write("docs/guide.md", &format!("{HEADER}# Short\n"));

    let worktree = analyzed(&repo, Comparison::Worktree);
    repo.git(&["add", "-A"]);
    let staged = analyzed(&repo, Comparison::Staged);

    for (mode, (report, json, inputs)) in [("worktree", worktree), ("staged", staged)] {
        assert_eq!(
            doc_effects(&report),
            vec![effect(Side::Old, "docs/guide.md"), effect(Side::New, "docs/guide.md")],
            "{mode}: {json}"
        );
        let guide = report
            .files
            .iter()
            .find(|row| row.new_path.as_ref().and_then(|path| path.as_utf8()) == Some("docs/guide.md"))
            .expect("guide row");
        assert!(guide.content_changed, "{mode}: {json}");
        assert_eq!(guide.analysis, FileAnalysis::MarkdownFrontmatter, "{mode}: {json}");
        assert!(documentation_limits(&report).is_empty(), "{mode}: {json}");
        assert!(inputs.iter().all(|len| *len <= HEADER_BOUND), "{mode}: {inputs:?}");
    }
}

/// A target that exists only on the old side still matches a large document.
#[test]
fn document_header_large_body_matches_a_deleted_target_in_every_mode() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("docs/guide.md", &format!("{HEADER}{}", large_body()));
    repo.write("docs/short.md", HEADER);
    let base = repo.commit_all("base");
    std::fs::remove_file(repo.root.join("pkg/Cargo.toml")).expect("remove manifest");

    let worktree = analyzed(&repo, Comparison::Worktree);
    repo.git(&["add", "-A"]);
    let staged = analyzed(&repo, Comparison::Staged);
    let head = repo.commit_staged("delete");
    let commits = analyzed(&repo, Comparison::Commits { base, head });

    for (mode, (report, json, _)) in [("worktree", worktree), ("staged", staged), ("commits", commits)] {
        assert_eq!(
            doc_effects(&report),
            vec![effect(Side::Old, "docs/guide.md"), effect(Side::Old, "docs/short.md")],
            "{mode}: {json}"
        );
        assert!(documentation_limits(&report).is_empty(), "{mode}: {json}");
    }
}

fn utf8(path: &Option<change_detection::report::GitPath>) -> Option<&str> {
    path.as_ref().and_then(|path| path.as_utf8())
}

fn side_of(side: Side) -> SideOrBoth {
    match side {
        Side::Old => SideOrBoth::Old,
        Side::New => SideOrBoth::New,
    }
}

/// An exact rename between the large `docs/guide.md` and `other`, a path in
/// another analysis domain, in both directions and in every mode. Only the
/// guide's header is read, so the Markdown side labels the row and keeps its
/// effect; the oversized peer keeps its located size limit and contributes
/// no observation.
fn assert_large_rename_across_domains(other: &str) {
    let guide = "docs/guide.md";
    for (from, to, markdown_side) in [(guide, other, Side::Old), (other, guide, Side::New)] {
        let other_side = match markdown_side {
            Side::Old => Side::New,
            Side::New => Side::Old,
        };
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        repo.write(from, &format!("{HEADER}{}", large_body()));
        let base = repo.commit_all("base");
        std::fs::rename(repo.root.join(from), repo.root.join(to)).expect("move guide");
        repo.write("pkg/Cargo.toml", EDITED);

        let worktree = analyzed(&repo, Comparison::Worktree);
        repo.git(&["add", "-A"]);
        let staged = analyzed(&repo, Comparison::Staged);
        let head = repo.commit_staged("move");
        let commits = analyzed(&repo, Comparison::Commits { base, head });

        for (mode, (report, json, inputs)) in [("worktree", worktree), ("staged", staged), ("commits", commits)] {
            let row = report
                .files
                .iter()
                .find(|row| utf8(&row.old_path) == Some(from) && utf8(&row.new_path) == Some(to))
                .unwrap_or_else(|| panic!("{mode} {from}: rename row: {json}"));
            assert_eq!(row.analysis, FileAnalysis::MarkdownFrontmatter, "{mode} {from}: {json}");
            assert!(
                report.limits.iter().any(|limit| limit.code == LimitCode::AnalysisLimitReached
                    && limit.analysis == Analysis::Capture
                    && limit.side == Some(side_of(other_side))
                    && utf8(&limit.path) == Some(other)),
                "{mode} {from}: {json}"
            );
            assert!(
                report.limits.iter().all(|limit| utf8(&limit.path) != Some(guide)),
                "{mode} {from}: {json}"
            );
            assert_eq!(doc_effects(&report), vec![effect(markdown_side, guide)], "{mode} {from}: {json}");
            assert!(documentation_limits(&report).is_empty(), "{mode} {from}: {json}");
            assert!(
                report.config_changes.iter().all(|change| utf8(&change.old_path) == Some("pkg/Cargo.toml")
                    && utf8(&change.new_path) == Some("pkg/Cargo.toml")),
                "{mode} {from}: {json}"
            );
            assert!(report.declarations.is_empty(), "{mode} {from}: {json}");
            assert!(report.dependency_changes.is_empty(), "{mode} {from}: {json}");
            assert!(inputs.iter().all(|len| *len <= HEADER_BOUND), "{mode} {from}: {inputs:?}");
        }
    }
}

macro_rules! large_rename_across_domains {
    ($($name:ident => $other:literal,)*) => {
        $(
            #[test]
            fn $name() {
                assert_large_rename_across_domains($other);
            }
        )*
    };
}

large_rename_across_domains! {
    document_header_large_markdown_rename_across_domains_in_every_mode => "docs/guide.md.disabled",
    document_header_large_rename_to_text => "docs/guide.txt",
    document_header_large_rename_to_python => "docs/guide.py",
    document_header_large_rename_to_rust => "docs/guide.rs",
    document_header_large_rename_to_json => "docs/guide.json",
    document_header_large_rename_to_toml => "docs/guide.toml",
    document_header_large_rename_to_yaml => "docs/guide.yml",
    document_header_large_rename_to_cargo_manifest => "docs/Cargo.toml",
    document_header_large_rename_to_cargo_lock => "docs/Cargo.lock",
}

/// `(old, new)` paths and the label of every rename row.
fn renames(report: &Report) -> Vec<(String, String, FileAnalysis)> {
    report
        .files
        .iter()
        .filter(|row| row.old_path.is_some() && row.new_path.is_some() && row.old_path != row.new_path)
        .map(|row| (utf8(&row.old_path).unwrap_or_default().to_owned(), utf8(&row.new_path).unwrap_or_default().to_owned(), row.analysis))
        .collect()
}

fn size_limits(report: &Report) -> Vec<(Option<SideOrBoth>, String)> {
    let mut limits: Vec<_> = report
        .limits
        .iter()
        .filter(|limit| limit.code == LimitCode::AnalysisLimitReached && limit.analysis == Analysis::Capture)
        .map(|limit| (limit.side, utf8(&limit.path).unwrap_or_default().to_owned()))
        .collect();
    limits.sort();
    limits
}

/// Controls for the cross-domain routing: two Markdown sides, a short guide
/// whose peer is readable, and two oversized full-read peers.
#[test]
fn document_header_rename_controls_keep_their_labels() {
    let short = format!("{HEADER}# Short\n");
    let large = format!("{HEADER}{}", large_body());
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("docs/guide.md", &large);
    repo.write("docs/short.md", &short);
    // Distinct content, so each exact rename pairs unambiguously.
    repo.write("data/a.rs", &format!("// data\n{}", large_body()));
    let base = repo.commit_all("base");
    repo.git(&["mv", "docs/guide.md", "docs/moved.md"]);
    repo.git(&["mv", "docs/short.md", "docs/short.md.disabled"]);
    repo.git(&["mv", "data/a.rs", "data/a.json"]);
    repo.write("pkg/Cargo.toml", EDITED);
    let head = repo.commit_all("move");

    for (old, new, forward) in [(base.clone(), head.clone(), true), (head, base, false)] {
        let (report, json, _) = analyzed(&repo, Comparison::Commits { base: old, head: new });
        // `(old path, new path)` of a pair committed as `before` -> `after`.
        let pair = |before: &str, after: &str| {
            if forward { (before.to_owned(), after.to_owned()) } else { (after.to_owned(), before.to_owned()) }
        };
        let row = |before, after, analysis| {
            let (old, new) = pair(before, after);
            (old, new, analysis)
        };
        let mut expected = vec![
            row("data/a.rs", "data/a.json", FileAnalysis::FileLevel),
            row("docs/guide.md", "docs/moved.md", FileAnalysis::MarkdownFrontmatter),
            row("docs/short.md", "docs/short.md.disabled", FileAnalysis::MarkdownFrontmatter),
        ];
        expected.sort();
        let mut actual = renames(&report);
        actual.sort();
        assert_eq!(actual, expected, "{json}");

        let (old_data, new_data) = pair("data/a.rs", "data/a.json");
        assert_eq!(
            size_limits(&report),
            vec![(Some(SideOrBoth::Old), old_data), (Some(SideOrBoth::New), new_data)],
            "{json}"
        );
        let (old_guide, new_guide) = pair("docs/guide.md", "docs/moved.md");
        let short_side = if forward { Side::Old } else { Side::New };
        let mut expected_effects =
            vec![effect(Side::Old, &old_guide), effect(Side::New, &new_guide), effect(short_side, "docs/short.md")];
        expected_effects.sort();
        let mut effects = doc_effects(&report);
        effects.sort();
        assert_eq!(effects, expected_effects, "{json}");
        assert!(report.declarations.is_empty() && report.dependency_changes.is_empty(), "{json}");
        assert!(report.config_changes.iter().all(|change| utf8(&change.new_path) == Some("pkg/Cargo.toml")), "{json}");
    }
}

/// Within one domain an unreadable side leaves nothing to compare: the row
/// stays `file_level` with the size limit, and the readable side is not
/// reported as a one-sided addition or deletion of every key.
#[test]
fn document_header_same_domain_unreadable_side_keeps_file_level() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("data/config.json", &format!("{{\"pad\": \"{}\"}}\n", "x".repeat(9 * 1024 * 1024)));
    let base = repo.commit_all("base");
    repo.write("data/config.json", "{\"key\": 1}\n");
    let head = repo.commit_all("shrink");

    for (old, new, large_side) in [(base.clone(), head.clone(), SideOrBoth::Old), (head, base, SideOrBoth::New)] {
        let (report, json, _) = analyzed(&repo, Comparison::Commits { base: old, head: new });
        let row = report
            .files
            .iter()
            .find(|row| utf8(&row.new_path) == Some("data/config.json"))
            .unwrap_or_else(|| panic!("{json}"));
        assert_eq!(row.analysis, FileAnalysis::FileLevel, "{json}");
        assert_eq!(size_limits(&report), vec![(Some(large_side), "data/config.json".to_owned())], "{json}");
        assert!(report.config_changes.is_empty(), "{json}");
    }
}

/// A Rust module stored at a `.md` path is read in full by module discovery,
/// although capture keeps only a header for Markdown paths whose blob Git
/// can reload.
#[test]
fn document_header_rust_module_at_markdown_path_is_read_whole() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("pkg/src/lib.rs", "#[path = \"notes.md\"]\nmod notes;\n");
    repo.write("pkg/src/notes.md", "#[path = \"deep.rs\"]\nmod deep;\n");
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(1, 1);\n}\n");
    let base = repo.commit_all("base");
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(2, 2);\n}\n");

    // Unchanged on disk, the worktree's `notes.md` is served by its blob.
    let worktree = analyzed(&repo, Comparison::Worktree);
    repo.git(&["add", "-A"]);
    let staged = analyzed(&repo, Comparison::Staged);
    let head = repo.commit_staged("edit");
    let commits = analyzed(&repo, Comparison::Commits { base, head });

    for (mode, (report, json, _)) in [("worktree", worktree), ("staged", staged), ("commits", commits)] {
        assert!(
            report.limits.iter().all(|limit| limit.path.as_ref().and_then(|path| path.as_utf8()) != Some("pkg/src/notes.md")),
            "{mode}: {json}"
        );
        let probe = report.test_changes.iter().find(|test| test.name == "probe").unwrap_or_else(|| panic!("{mode}: {json}"));
        assert_eq!(probe.package.as_deref(), Some("pkg"), "{mode}: {json}");
        assert_eq!(probe.module_path, Some(vec!["notes".to_owned(), "deep".to_owned()]), "{mode}: {json}");
    }
}

/// Worktree bytes unknown to Git cannot be reloaded, so a `.md` module
/// without frontmatter is kept whole and still read in full.
#[test]
fn document_header_disk_only_rust_module_at_markdown_path_is_read_whole() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("pkg/src/lib.rs", "#[path = \"notes.md\"]\nmod notes;\n");
    repo.write("pkg/src/notes.md", "#[path = \"deep.rs\"]\nmod deep;\n");
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(1, 1);\n}\n");
    repo.commit_all("base");
    repo.write("pkg/src/notes.md", "// Edited on disk only.\n#[path = \"deep.rs\"]\nmod deep;\n");
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(2, 2);\n}\n");

    let (report, json, _) = analyzed(&repo, Comparison::Worktree);

    assert!(
        report.limits.iter().all(|limit| limit.path.as_ref().and_then(|path| path.as_utf8()) != Some("pkg/src/notes.md")),
        "{json}"
    );
    let probe = report.test_changes.iter().find(|test| test.name == "probe").unwrap_or_else(|| panic!("{json}"));
    assert_eq!(probe.module_path, Some(vec!["notes".to_owned(), "deep".to_owned()]), "{json}");
}

/// Disk-only Markdown that opens with completed frontmatter cannot be Rust
/// source, so only its header is kept and a module route to it is a
/// `module_path_unknown` limit rather than a parse of Markdown text as Rust.
#[test]
fn document_header_disk_only_frontmatter_at_module_path_is_a_limit() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("pkg/src/lib.rs", "#[path = \"notes.md\"]\nmod notes;\n");
    repo.write("pkg/src/notes.md", "mod deep;\n");
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {}\n");
    repo.commit_all("base");
    repo.write("pkg/src/notes.md", &format!("{HEADER}mod deep;\n"));
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(2, 2);\n}\n");

    let (report, json, inputs) = analyzed(&repo, Comparison::Worktree);

    assert!(
        report.limits.iter().any(|limit| limit.code == LimitCode::ModulePathUnknown
            && limit.side == Some(SideOrBoth::New)
            && limit.path.as_ref().and_then(|path| path.as_utf8()) == Some("pkg/src/notes.md")),
        "{json}"
    );
    assert!(placement_limits(&report, "pkg/src/notes.md").iter().all(|(code, ..)| *code != LimitCode::AnalysisLimitReached), "{json}");
    assert!(inputs.contains(&HEADER.len()), "{inputs:?}");
}

/// A guide below the header bound keeps only its header too: committed and
/// unchanged, modified on disk, or untracked, in every mode.
#[test]
fn document_header_guides_below_the_bound_keep_only_the_header() {
    let body = |seed: &str| format!("{seed} guide text that no frontmatter reader needs.\n").repeat(256 * 1024 / 48);
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("docs/guide.md", &format!("{HEADER}{}", body("Committed")));
    repo.write("docs/modified.md", &format!("{HEADER}{}", body("Original")));
    let base = repo.commit_all("base");
    repo.write("pkg/Cargo.toml", EDITED);
    repo.write("docs/modified.md", &format!("{HEADER}{}", body("Rewritten")));
    let untracked = format!("{HEADER}{}", body("Untracked"));
    assert!(untracked.len() > 200 * 1024 && untracked.len() < HEADER_BOUND);
    repo.write("docs/untracked.md", &untracked);

    let worktree = analyzed(&repo, Comparison::Worktree);
    repo.git(&["add", "-A"]);
    let staged = analyzed(&repo, Comparison::Staged);
    let head = repo.commit_staged("edit");
    let commits = analyzed(&repo, Comparison::Commits { base, head });

    for (mode, (report, json, inputs)) in [("worktree", worktree), ("staged", staged), ("commits", commits)] {
        assert_eq!(
            doc_effects(&report),
            vec![
                effect(Side::Old, "docs/guide.md"),
                effect(Side::Old, "docs/modified.md"),
                effect(Side::New, "docs/guide.md"),
                effect(Side::New, "docs/modified.md"),
                effect(Side::New, "docs/untracked.md"),
            ],
            "{mode}: {json}"
        );
        assert!(documentation_limits(&report).is_empty(), "{mode}: {json}");
        assert!(!inputs.is_empty() && inputs.iter().all(|len| *len == HEADER.len()), "{mode}: {inputs:?}");
    }
}

const NOTES: &str = "#[path = \"deep.rs\"]\nmod deep;\n";
const DEEP_EDITED: &str = "#[test]\nfn probe() {\n    assert_eq!(2, 2);\n}\n";

/// A package whose `lib.rs` reaches `deep.rs` through the Rust module at
/// `src/notes.md`, committed as `base`, with `deep.rs`'s test edited on disk.
fn module_repo(notes: &str) -> (Repo, String) {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    repo.write("pkg/src/lib.rs", "#[path = \"notes.md\"]\nmod notes;\n");
    repo.write("pkg/src/notes.md", notes);
    repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(1, 1);\n}\n");
    let base = repo.commit_all("base");
    repo.write("pkg/src/deep.rs", DEEP_EDITED);
    (repo, base)
}

fn report_of(repo: &Repo, comparison: Comparison) -> (Report, String) {
    let report = repo.analyze(comparison);
    let json = assert_schema_valid(&report).to_string();
    (report, json)
}

/// The module path of every `probe` test record.
fn probe_paths(report: &Report) -> Vec<Option<Vec<String>>> {
    report.test_changes.iter().filter(|test| test.name == "probe").map(|test| test.module_path.clone()).collect()
}

fn notes_deep() -> Option<Vec<String>> {
    Some(vec!["notes".to_owned(), "deep".to_owned()])
}

/// `(code, side, path)` of every Git object read failure.
fn object_failures(report: &Report) -> Vec<(DiagnosticCode, Option<SideOrBoth>, Option<String>)> {
    let mut failures: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|diagnostic| matches!(diagnostic.code, DiagnosticCode::ObjectMissing | DiagnosticCode::ObjectUnreadable))
        .map(|diagnostic| (diagnostic.code, diagnostic.side, utf8(&diagnostic.path).map(str::to_owned)))
        .collect();
    failures.sort();
    failures
}

fn code_of(damage: Damage) -> DiagnosticCode {
    match damage {
        Damage::Remove => DiagnosticCode::ObjectMissing,
        Damage::Corrupt => DiagnosticCode::ObjectUnreadable,
    }
}

/// A staged `.md` module whose index blob is unavailable is still on disk:
/// the worktree reads it from the captured bytes, and only the staged mode,
/// which has no other copy, reports the object (R12-F1.1, R12-F1.4).
#[test]
fn document_header_staged_module_with_an_unavailable_index_blob_keeps_its_placement() {
    for damage in [None, Some(Damage::Remove), Some(Damage::Corrupt)] {
        let (repo, _) = module_repo(NOTES);
        repo.write("pkg/src/notes.md", &format!("// Staged.\n{NOTES}"));
        repo.git(&["add", "pkg/src/notes.md"]);
        let staged_id = repo.git(&["rev-parse", ":pkg/src/notes.md"]);
        if let Some(damage) = damage {
            repo.damage_object(&staged_id, damage);
        }

        let (worktree, json) = report_of(&repo, Comparison::Worktree);
        assert_eq!(worktree.outcome, Outcome::Completed, "{damage:?}: {json}");
        assert!(object_failures(&worktree).is_empty(), "{damage:?}: {json}");
        let paths = probe_paths(&worktree);
        assert!(!paths.is_empty() && paths.iter().all(|path| *path == notes_deep()), "{damage:?}: {json}");

        let (staged, json) = report_of(&repo, Comparison::Staged);
        match damage {
            None => {
                assert_eq!(staged.outcome, Outcome::Completed, "{json}");
                assert!(object_failures(&staged).is_empty(), "{json}");
            }
            Some(damage) => {
                assert_ne!(staged.outcome, Outcome::Completed, "{damage:?}: {json}");
                assert_eq!(
                    object_failures(&staged),
                    vec![(code_of(damage), Some(SideOrBoth::New), Some("pkg/src/notes.md".to_owned()))],
                    "{damage:?}: {json}"
                );
                assert!(staged.test_changes.is_empty(), "{damage:?}: {json}");
            }
        }
    }
}

/// When HEAD and the index name the same unavailable `.md` module blob, the
/// disk copy has exactly the blob's bytes, so both worktree sides keep their
/// placement without a Git error; the commits mode has no disk copy and
/// reports the object (R12-F1.2, R12-F1.4).
#[test]
fn document_header_module_blob_named_by_head_and_index_keeps_the_disk_placement() {
    for damage in [Damage::Remove, Damage::Corrupt] {
        let (repo, base) = module_repo(NOTES);
        let head = repo.commit_all("edit");
        repo.git(&["reset", "-q", &base]);
        let id = repo.git(&["rev-parse", "HEAD:pkg/src/notes.md"]);
        repo.damage_object(&id, damage);

        let (worktree, json) = report_of(&repo, Comparison::Worktree);
        assert_eq!(worktree.outcome, Outcome::Completed, "{damage:?}: {json}");
        assert!(object_failures(&worktree).is_empty(), "{damage:?}: {json}");
        let paths = probe_paths(&worktree);
        assert!(!paths.is_empty() && paths.iter().all(|path| *path == notes_deep()), "{damage:?}: {json}");

        let (commits, json) = report_of(&repo, Comparison::Commits { base, head });
        assert_ne!(commits.outcome, Outcome::Completed, "{damage:?}: {json}");
        assert!(
            object_failures(&commits).iter().all(|(code, _, path)| *code == code_of(damage) && path.as_deref() == Some("pkg/src/notes.md"))
                && !object_failures(&commits).is_empty(),
            "{damage:?}: {json}"
        );
        assert!(!probe_paths(&commits).contains(&notes_deep()), "{damage:?}: {json}");
    }
}

/// An ordinary guide, unchanged or renamed on disk, keeps its header and
/// effects from the disk copy when its blob is unavailable. Without a disk
/// copy the old side reports the object, and the Git-only modes fail
/// (R12-F1.3, R12-F1.4).
#[test]
fn document_header_guide_with_an_unavailable_blob_reads_the_disk_header() {
    for damage in [Damage::Remove, Damage::Corrupt] {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        repo.write("docs/guide.md", &format!("{HEADER}# Guide\n"));
        repo.write("docs/moved.md", &format!("{HEADER}# Moved\n"));
        let base = repo.commit_all("base");
        let ids = [repo.git(&["rev-parse", "HEAD:docs/guide.md"]), repo.git(&["rev-parse", "HEAD:docs/moved.md"])];
        repo.write("pkg/Cargo.toml", EDITED);
        std::fs::rename(repo.root.join("docs/moved.md"), repo.root.join("docs/renamed.md")).unwrap();
        // Every commit is written before the objects become unavailable;
        // the index keeps the edits staged on top of `base`.
        let head = repo.commit_all("edit");
        repo.git(&["reset", "-q", "--soft", &base]);
        for id in &ids {
            repo.damage_object(id, damage);
        }

        let (worktree, json) = report_of(&repo, Comparison::Worktree);
        assert_eq!(worktree.outcome, Outcome::Completed, "{damage:?}: {json}");
        assert!(object_failures(&worktree).is_empty(), "{damage:?}: {json}");
        let mut effects = doc_effects(&worktree);
        effects.sort();
        assert_eq!(
            effects,
            vec![
                effect(Side::Old, "docs/guide.md"),
                effect(Side::Old, "docs/moved.md"),
                effect(Side::New, "docs/guide.md"),
                effect(Side::New, "docs/renamed.md"),
            ],
            "{damage:?}: {json}"
        );

        let (staged, json) = report_of(&repo, Comparison::Staged);
        assert_eq!(staged.outcome, Outcome::Failed, "{damage:?}: {json}");
        assert!(!object_failures(&staged).is_empty(), "{damage:?}: {json}");
        assert!(staged.relationships.is_empty(), "{damage:?}: {json}");
        let (commits, json) = report_of(&repo, Comparison::Commits { base, head });
        assert_eq!(commits.outcome, Outcome::Failed, "{damage:?}: {json}");
        assert!(!object_failures(&commits).is_empty(), "{damage:?}: {json}");
        assert!(commits.relationships.is_empty(), "{damage:?}: {json}");

        // Negative control: with no disk copy, the bytes cannot be recovered.
        std::fs::remove_file(repo.root.join("docs/guide.md")).unwrap();
        let (deleted, json) = report_of(&repo, Comparison::Worktree);
        assert_ne!(deleted.outcome, Outcome::Completed, "{damage:?}: {json}");
        assert!(
            object_failures(&deleted).contains(&(code_of(damage), Some(SideOrBoth::Old), Some("docs/guide.md".to_owned()))),
            "{damage:?}: {json}"
        );
        assert!(!doc_effects(&deleted).contains(&effect(Side::Old, "docs/guide.md")), "{damage:?}: {json}");
    }
}

/// Size controls for a committed `.md` module unchanged on disk: just above
/// the header window it still resolves through its readable blob, and past
/// the 8 MiB analysis bound it is a located limit on both sides (R12-F1.6).
#[test]
fn document_header_pinned_module_size_controls_in_every_mode() {
    let pad = |target: usize| format!("{NOTES}{}", "// Padding that keeps this module long.\n".repeat(target / 40 + 1));
    for (notes, resolves) in [(pad(HEADER_BOUND + 16 * 1024), true), (pad(9 * 1024 * 1024), false)] {
        let (repo, base) = module_repo(&notes);
        let (worktree, worktree_json) = report_of(&repo, Comparison::Worktree);
        repo.git(&["add", "-A"]);
        let (staged, staged_json) = report_of(&repo, Comparison::Staged);
        let head = repo.commit_staged("edit");
        let (commits, commits_json) = report_of(&repo, Comparison::Commits { base, head });

        for (mode, report, json) in [("worktree", worktree, worktree_json), ("staged", staged, staged_json), ("commits", commits, commits_json)] {
            assert_eq!(report.outcome, Outcome::Completed, "{mode}: {json}");
            let notes_limits: Vec<_> = report
                .limits
                .iter()
                .filter(|limit| utf8(&limit.path) == Some("pkg/src/notes.md"))
                .map(|limit| (limit.code, limit.side))
                .collect();
            if resolves {
                assert!(notes_limits.is_empty(), "{mode}: {json}");
                assert!(probe_paths(&report).contains(&notes_deep()), "{mode}: {json}");
            } else {
                for side in [SideOrBoth::Old, SideOrBoth::New] {
                    assert!(notes_limits.contains(&(LimitCode::AnalysisLimitReached, Some(side))), "{mode}: {json}");
                }
                assert!(!probe_paths(&report).contains(&notes_deep()), "{mode}: {json}");
            }
        }
    }
}

/// `(path, line)` of every located malformed-document diagnostic.
fn malformed_documents(report: &Report) -> Vec<(String, Option<u32>)> {
    report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::MalformedDocument && diagnostic.operation == Analysis::Documentation)
        .map(|diagnostic| (utf8(&diagnostic.path).unwrap_or_default().to_owned(), diagnostic.location.map(|span| span.start.line)))
        .collect()
}

/// One guide or several byte-identical copies, opened by an intact `---`
/// fence, a four-dash near-miss, or no fence, in every mode: each content
/// is parsed once, and choosing its kept prefix examines only the lines up
/// to the deciding fence, never the body (R12-F2).
#[test]
fn document_header_copied_guides_are_parsed_once_and_scanned_to_the_fence() {
    let body = "Guide text that no frontmatter reader needs.\n".repeat(128 * 1024 / 45);
    let intact = "---\nblast_radius: [pkg/Cargo.toml]\n---\n";
    let near_miss = "----\nblast_radius: [pkg/Cargo.toml]\n----\n";
    let unfenced = "blast_radius: [pkg/Cargo.toml]\n";
    // `(header, kept prefix, most bytes a scan may examine)`.
    for (header, kept, scanned) in [(intact, intact.len(), intact.len()), (near_miss, near_miss.len(), near_miss.len()), (unfenced, 0, 1)] {
        // Six copies of one content: the matcher must parse it once, which
        // also covers the single-copy outcome at each path.
        {
            let copies = 6;
            let repo = Repo::new();
            repo.write("pkg/Cargo.toml", MANIFEST);
            let base = repo.commit_all("base");
            repo.write("pkg/Cargo.toml", EDITED);
            let guide = format!("{header}{body}");
            let paths: Vec<String> = (0..copies).map(|copy| format!("docs/guide{copy}.md")).collect();
            for path in &paths {
                repo.write(path, &guide);
            }

            let worktree = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Worktree));
            repo.git(&["add", "-A"]);
            let staged = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Staged));
            let head = repo.commit_staged("guides");
            let commits = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Commits { base, head }));

            for (mode, (report, parses)) in [("worktree", worktree), ("staged", staged), ("commits", commits)] {
                let case = format!("{mode}, {copies} x {header:?}");
                let json = assert_schema_valid(&report).to_string();
                assert_eq!(report.outcome, Outcome::Completed, "{case}: {json}");
                let mut effects = doc_effects(&report);
                effects.sort();
                let mut malformed = malformed_documents(&report);
                malformed.sort();
                let (expect_effects, expect_malformed) = match header {
                    _ if header == intact => (paths.iter().map(|path| effect(Side::New, path)).collect(), Vec::new()),
                    _ if header == near_miss => (Vec::new(), paths.iter().map(|path| (path.clone(), Some(1))).collect()),
                    _ => (Vec::new(), Vec::new()),
                };
                assert_eq!(effects, expect_effects, "{case}: {json}");
                assert_eq!(malformed, expect_malformed, "{case}: {json}");

                let inputs = |parser: Parser| -> Vec<&[u8]> {
                    parses.iter().filter(|(logged, _)| *logged == parser).map(|(_, bytes)| bytes.as_slice()).collect()
                };
                assert_eq!(inputs(Parser::Documentation), [&guide.as_bytes()[..kept]], "{case}");
                let scans = inputs(Parser::DocumentHeader);
                assert!(!scans.is_empty(), "{case}");
                assert!(scans.iter().all(|scan| scan.len() <= scanned && guide.as_bytes().starts_with(scan)), "{case}: {:?}", scans.iter().map(|scan| scan.len()).collect::<Vec<_>>());
            }
        }
    }
}

/// A short closed header ending in lone CRs, ahead of a long body of lone-CR
/// lines or of lone-CR lines and then LF lines, keeps its effect in every
/// mode, and every prefix selection examines the header plus the one byte
/// after its closing CR, never the body (R14-F1.5, R14-F1.6).
#[test]
fn document_header_lone_cr_header_scan_stops_at_the_closing_line() {
    let header = "---\rblast_radius: [pkg/Cargo.toml]\r---\r";
    let line = "Guide text that no frontmatter reader needs.";
    let cr_body = format!("{line}\r").repeat(128 * 1024 / 45);
    let mixed_body = format!("{}{}", format!("{line}\r").repeat(64 * 1024 / 45), format!("{line}\n").repeat(64 * 1024 / 45));
    for (name, body) in [("lone cr", cr_body), ("cr then lf", mixed_body)] {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        let base = repo.commit_all("base");
        repo.write("pkg/Cargo.toml", EDITED);
        let guide = format!("{header}{body}");
        repo.write("docs/guide.md", &guide);

        let worktree = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Worktree));
        repo.git(&["add", "-A"]);
        let pinned = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Worktree));
        let staged = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Staged));
        let head = repo.commit_staged("guide");
        let commits = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Commits { base, head }));

        for (mode, (report, parses)) in [("worktree", worktree), ("worktree-pinned", pinned), ("staged", staged), ("commits", commits)] {
            let json = assert_schema_valid(&report).to_string();
            assert_eq!(report.outcome, Outcome::Completed, "{name} {mode}: {json}");
            assert_eq!(doc_effects(&report), [effect(Side::New, "docs/guide.md")], "{name} {mode}: {json}");
            let inputs = |parser: Parser| -> Vec<&[u8]> {
                parses.iter().filter(|(logged, _)| *logged == parser).map(|(_, bytes)| bytes.as_slice()).collect()
            };
            assert_eq!(inputs(Parser::Documentation), [header.as_bytes()], "{name} {mode}");
            let scans = inputs(Parser::DocumentHeader);
            assert!(!scans.is_empty(), "{name} {mode}");
            assert!(scans.iter().all(|scan| *scan == &guide.as_bytes()[..header.len() + 1]), "{name} {mode}: {:?}", scans.iter().map(|scan| scan.len()).collect::<Vec<_>>());
        }
    }
}

/// A guide's selected prefix is chosen once per content in every mode,
/// even when a full reader holds the same bytes (a `.txt` path renamed to
/// `.md`, or the same bytes at both suffixes) or the view is the whole
/// document (a closed header with no body, or an unclosed `---` opener
/// ending within the window), and the matcher parses exactly that prefix
/// once (R13-F2.3, R13-F2.4).
#[test]
fn document_header_selected_prefix_is_reused_by_full_readers_and_the_matcher() {
    let closed = "---\nblast_radius: [pkg/Cargo.toml]\n---\n";
    let opener = "---\nblast_radius: [pkg/Cargo.toml]\n";
    let line = "Guide text that no frontmatter reader needs.\n";
    let filled = |len: usize| {
        let mut text = format!("{opener}{}", line.repeat(len / line.len() + 1));
        text.truncate(len - 1);
        text.push('\n');
        text
    };
    let at_window = filled(HEADER_BOUND);
    let below_window = filled(900_015);
    let with_body = format!("{closed}# Guide\n\nBody text.\n");
    struct Shape<'a> {
        case: &'a str,
        base_files: Vec<(&'a str, &'a str)>,
        new_files: Vec<(&'a str, &'a str)>,
        kept: usize,
        guide_effect: bool,
    }
    let shape = |case, base_files, new_files, kept, guide_effect| Shape { case, base_files, new_files, kept, guide_effect };
    let shapes = [
        shape("unclosed at the window, .txt renamed", vec![("docs/guide.txt", &at_window)], vec![("docs/guide.md", &at_window)], HEADER_BOUND, false),
        shape("unclosed at the window, both suffixes", vec![], vec![("docs/guide.txt", &at_window), ("docs/guide.md", &at_window)], HEADER_BOUND, false),
        shape("closed with a body, .txt renamed", vec![("docs/guide.txt", &with_body)], vec![("docs/guide.md", &with_body)], closed.len(), true),
        shape("closed with no body", vec![], vec![("docs/guide.md", closed)], closed.len(), true),
        shape("unclosed below the window", vec![], vec![("docs/guide.md", &below_window)], below_window.len(), false),
    ];
    // Every shape starts from one committed manifest; those with no
    // base-side files use that commit as their base.
    let bare = Repo::new();
    bare.write("pkg/Cargo.toml", MANIFEST);
    let bare_base = bare.commit_all("base");
    for Shape { case, base_files, new_files, kept, guide_effect } in shapes {
        let (repo, base) = if base_files.is_empty() {
            (bare.duplicate(), bare_base.clone())
        } else {
            let repo = bare.duplicate();
            for (path, content) in &base_files {
                repo.write(path, content);
            }
            let base = repo.commit_all("base");
            (repo, base)
        };
        for (path, _) in &base_files {
            std::fs::remove_file(repo.root.join(path)).expect("remove the old path");
        }
        repo.write("pkg/Cargo.toml", EDITED);
        for (path, content) in &new_files {
            repo.write(path, content);
        }
        let guide = new_files.iter().find(|(path, _)| path.ends_with(".md")).map(|(_, content)| *content).expect("a guide");

        let worktree = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Worktree));
        repo.git(&["add", "-A"]);
        let pinned = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Worktree));
        let staged = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Staged));
        let head = repo.commit_staged("guide");
        let commits = analyze_recording_parses(&AnalysisRequest::new(&repo.root, Comparison::Commits { base, head }));

        for (mode, (report, parses)) in [("worktree", worktree), ("worktree-pinned", pinned), ("staged", staged), ("commits", commits)] {
            let json = assert_schema_valid(&report).to_string();
            assert_eq!(report.outcome, Outcome::Completed, "{case} {mode}: {json}");
            let expected = if guide_effect { vec![effect(Side::New, "docs/guide.md")] } else { Vec::new() };
            assert_eq!(doc_effects(&report), expected, "{case} {mode}: {json}");
            assert!(documentation_limits(&report).is_empty(), "{case} {mode}: {json}");
            let inputs = |parser: Parser| -> Vec<usize> {
                parses.iter().filter(|(logged, _)| *logged == parser).map(|(_, bytes)| bytes.len()).collect()
            };
            assert_eq!(inputs(Parser::Documentation), [kept], "{case} {mode}");
            let scans = inputs(Parser::DocumentHeader);
            assert_eq!(scans.len(), 1, "{case} {mode}: one prefix selection, scanned {scans:?}");
            assert!(scans[0] <= kept.max(1) && guide.len() >= scans[0], "{case} {mode}: {scans:?}");
        }
    }
}

/// The `notes.md` module's own Rust, quoted as a YAML example inside a
/// closed frontmatter envelope opened by `fence` (`---` or the four-dash
/// near miss), ending at the closing line or followed by a brief body.
fn fenced_notes(fence: &str, body: bool) -> String {
    let mut notes = format!("{fence}\nblast_radius: [pkg/Cargo.toml]\nsummary: |\n  #[path = \"deep.rs\"]\n  mod deep;\n{fence}\n");
    if body {
        notes.push_str("# Notes\n\nThe module above is only an example.\n");
    }
    notes
}

/// Every fenced shape: both fences, header-only and with a body.
const FENCED: [(&str, bool); 4] = [("---", false), ("---", true), ("----", false), ("----", true)];

/// Reports for the unstaged edits in `repo`, read as disk-only worktree
/// bytes, then staged and read as a known worktree, staged, and committed.
fn every_mode(repo: &Repo, base: &str) -> Vec<(&'static str, Report, String)> {
    let (disk_only, disk_only_json) = report_of(repo, Comparison::Worktree);
    repo.git(&["add", "-A"]);
    let (pinned, pinned_json) = report_of(repo, Comparison::Worktree);
    let (staged, staged_json) = report_of(repo, Comparison::Staged);
    let head = repo.commit_staged("edit");
    let (commits, commits_json) = report_of(repo, Comparison::Commits { base: base.to_owned(), head });
    vec![
        ("disk-only", disk_only, disk_only_json),
        ("worktree-pinned", pinned, pinned_json),
        ("staged", staged, staged_json),
        ("commits", commits, commits_json),
    ]
}

/// `(code, analysis, side)` of every non-documentation limit at `path`.
fn placement_limits(report: &Report, path: &str) -> Vec<(LimitCode, Analysis, Option<SideOrBoth>)> {
    let mut limits: Vec<_> = report
        .limits
        .iter()
        .filter(|limit| limit.analysis != Analysis::Documentation && utf8(&limit.path) == Some(path))
        .map(|limit| (limit.code, limit.analysis, limit.side))
        .collect();
    limits.sort();
    limits
}

/// `(old side placed, new side placed)` for every `probe` record at
/// `module_path` in `targets`.
fn probe_sides(report: &Report, targets: &[TestTarget], module_path: &[&str]) -> Vec<(bool, bool)> {
    let module_path: Vec<String> = module_path.iter().map(|part| (*part).to_owned()).collect();
    report
        .test_changes
        .iter()
        .filter(|test| test.name == "probe" && test.targets == targets && test.module_path.as_ref() == Some(&module_path))
        .map(|test| (test.old_path.is_some(), test.new_path.is_some()))
        .collect()
}

fn lib_target() -> Vec<TestTarget> {
    vec![TestTarget { kind: TargetKind::Lib, name: "pkg".to_owned() }]
}

const NOTES_MD: &str = "pkg/src/notes.md";

/// Markdown whose frontmatter quotes the module's Rust cannot place the
/// modules below it on the side it is on, in any mode, with or without a
/// body: the new side declines with a located `module_path_unknown` limit
/// and the old side keeps the placement its genuine Rust bytes establish.
/// The same document still gives its documentation effect (three dashes)
/// or near-miss diagnostic (four), and genuine Rust at the same path still
/// places both sides (R13-F1.1, R13-F1.2, R13-F1.6).
#[test]
fn document_header_fenced_markdown_module_declines_its_rust_placement_in_every_mode() {
    let control = format!("// Edited.\n{NOTES}");
    let cases = FENCED.iter().map(|(fence, body)| (format!("{fence} body={body}"), fenced_notes(fence, *body), Some(*fence)))
        .chain([("genuine Rust".to_owned(), control, None)]);
    // Every case starts from the same committed module tree.
    let (template, base) = module_repo(NOTES);
    for (case, notes, fence) in cases {
        let repo = template.duplicate();
        repo.write("pkg/Cargo.toml", EDITED);
        repo.write(NOTES_MD, &notes);
        for (mode, report, json) in every_mode(&repo, &base) {
            assert_eq!(report.outcome, Outcome::Completed, "{case} {mode}: {json}");
            let sides = probe_sides(&report, &lib_target(), &["notes", "deep"]);
            match fence {
                Some(fence) => {
                    assert_eq!(
                        placement_limits(&report, NOTES_MD),
                        vec![(LimitCode::ModulePathUnknown, Analysis::Cargo, Some(SideOrBoth::New))],
                        "{case} {mode}: {json}"
                    );
                    assert_eq!(sides, vec![(true, false)], "{case} {mode}: {json}");
                    if fence == "---" {
                        assert!(doc_effects(&report).contains(&effect(Side::New, NOTES_MD)), "{case} {mode}: {json}");
                    } else {
                        assert!(malformed_documents(&report).iter().any(|(path, _)| path == NOTES_MD), "{case} {mode}: {json}");
                    }
                }
                None => {
                    assert!(placement_limits(&report, NOTES_MD).is_empty(), "{case} {mode}: {json}");
                    assert_eq!(sides, vec![(true, true)], "{case} {mode}: {json}");
                }
            }
        }
    }
}

/// The decision needs only the header, so a fenced module whose index
/// object is unavailable is still declined from the worktree's captured
/// bytes without a Git error, while the staged mode, which has no other
/// copy, reports the object (R13-F1.2).
#[test]
fn document_header_fenced_markdown_module_with_an_unavailable_blob_keeps_object_failures() {
    for ((fence, body), damage) in [(FENCED[0], Damage::Remove), (FENCED[3], Damage::Corrupt), (FENCED[1], Damage::Remove)] {
        let case = format!("{fence} body={body} {damage:?}");
        let (repo, _) = module_repo(NOTES);
        repo.write(NOTES_MD, &fenced_notes(fence, body));
        repo.git(&["add", NOTES_MD]);
        let staged_id = repo.git(&["rev-parse", &format!(":{NOTES_MD}")]);
        repo.damage_object(&staged_id, damage);

        let (worktree, json) = report_of(&repo, Comparison::Worktree);
        assert_eq!(worktree.outcome, Outcome::Completed, "{case}: {json}");
        assert!(object_failures(&worktree).is_empty(), "{case}: {json}");
        assert_eq!(
            placement_limits(&worktree, NOTES_MD),
            vec![(LimitCode::ModulePathUnknown, Analysis::Cargo, Some(SideOrBoth::New))],
            "{case}: {json}"
        );
        assert_eq!(probe_sides(&worktree, &lib_target(), &["notes", "deep"]), vec![(true, false)], "{case}: {json}");

        let (staged, json) = report_of(&repo, Comparison::Staged);
        assert_ne!(staged.outcome, Outcome::Completed, "{case}: {json}");
        assert_eq!(
            object_failures(&staged),
            vec![(code_of(damage), Some(SideOrBoth::New), Some(NOTES_MD.to_owned()))],
            "{case}: {json}"
        );
        assert!(staged.test_changes.is_empty(), "{case}: {json}");
    }
}

/// An explicit `[[test]]` target rooted at `notes.md` keeps its declared
/// target and old placement, and fenced Markdown at the root places no
/// descendant on the new side (R13-F1.3).
#[test]
fn document_header_fenced_markdown_test_target_root_keeps_only_the_old_placement() {
    let checks = vec![TestTarget { kind: TargetKind::Test, name: "checks".to_owned() }];
    let manifest = format!("{MANIFEST}\n[[test]]\nname = \"checks\"\npath = \"src/notes.md\"\n");
    for (notes, fenced) in [(fenced_notes("---", false), true), (fenced_notes("----", true), true), (format!("// Edited.\n{NOTES}"), false)] {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", &manifest);
        repo.write("pkg/src/lib.rs", "");
        repo.write(NOTES_MD, NOTES);
        repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(1, 1);\n}\n");
        let base = repo.commit_all("base");
        repo.write("pkg/src/deep.rs", DEEP_EDITED);
        repo.write(NOTES_MD, &notes);
        for (mode, report, json) in every_mode(&repo, &base) {
            assert_eq!(report.outcome, Outcome::Completed, "{fenced} {mode}: {json}");
            let sides = probe_sides(&report, &checks, &["deep"]);
            if fenced {
                assert_eq!(sides, vec![(true, false)], "{mode}: {json}");
                assert_eq!(
                    placement_limits(&report, NOTES_MD),
                    vec![(LimitCode::ModulePathUnknown, Analysis::Cargo, Some(SideOrBoth::New))],
                    "{mode}: {json}"
                );
            } else {
                assert_eq!(sides, vec![(true, true)], "control {mode}: {json}");
                assert!(placement_limits(&report, NOTES_MD).is_empty(), "control {mode}: {json}");
            }
        }
    }
}

/// `(side)` of every `build_script` limit at `path`.
fn build_script_sides(report: &Report, path: &str) -> Vec<Option<SideOrBoth>> {
    report.limits.iter().filter(|limit| limit.code == LimitCode::BuildScript && utf8(&limit.path) == Some(path)).map(|limit| limit.side).collect()
}

/// A build script that imports `notes.md` keeps its old-side involvement
/// with `deep.rs`; fenced Markdown on the new side adds only a scoped limit
/// at `notes.md`, never new-side build-script evidence (R13-F1.4).
#[test]
fn document_header_fenced_markdown_build_script_module_keeps_old_side_evidence() {
    for (notes, fenced) in [(fenced_notes("---", false), true), (fenced_notes("----", true), true), (format!("// Edited.\n{NOTES}"), false)] {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        repo.write("pkg/build.rs", "#[path = \"src/notes.md\"]\nmod notes;\nfn main() {}\n");
        repo.write("pkg/src/lib.rs", "");
        repo.write(NOTES_MD, NOTES);
        repo.write("pkg/src/deep.rs", "#[test]\nfn probe() {\n    assert_eq!(1, 1);\n}\n");
        let base = repo.commit_all("base");
        repo.write("pkg/src/deep.rs", DEEP_EDITED);
        repo.write(NOTES_MD, &notes);
        for (mode, report, json) in every_mode(&repo, &base) {
            assert_eq!(report.outcome, Outcome::Completed, "{fenced} {mode}: {json}");
            if fenced {
                assert_eq!(build_script_sides(&report, "pkg/src/deep.rs"), vec![Some(SideOrBoth::Old)], "{mode}: {json}");
                assert_eq!(
                    placement_limits(&report, NOTES_MD),
                    vec![(LimitCode::ModulePathUnknown, Analysis::Cargo, Some(SideOrBoth::New))],
                    "{mode}: {json}"
                );
            } else {
                assert_eq!(build_script_sides(&report, "pkg/src/deep.rs"), vec![Some(SideOrBoth::Both)], "control {mode}: {json}");
            }
        }
    }
}

/// A file with a genuine ordinary route keeps its production role when a
/// fenced Markdown alias behind `#[cfg(test)]` quotes a route to it: the
/// alias contributes no `test` role and no `conditional_compilation` limit
/// to the descendant. Genuine Rust at the alias gives both (R13-F1.5).
#[test]
fn document_header_fenced_markdown_test_alias_adds_no_role_or_gate() {
    let lib = "mod deep;\n#[cfg(test)]\n#[path = \"notes.md\"]\nmod notes;\n";
    let cases = [(fenced_notes("---", false), true), (fenced_notes("----", true), true), (NOTES.to_owned(), false)];
    for (notes, fenced) in cases {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        repo.write("pkg/src/lib.rs", lib);
        repo.write(NOTES_MD, &notes);
        repo.write("pkg/src/deep.rs", "fn helper() { 1; }\n#[test]\nfn probe() { 1; }\n");
        let base = repo.commit_all("base");
        repo.write("pkg/src/deep.rs", "fn helper() { 2; }\n#[test]\nfn probe() { 2; }\n");
        for (mode, report, json) in every_mode(&repo, &base) {
            assert_eq!(report.outcome, Outcome::Completed, "{fenced} {mode}: {json}");
            let roles = |name: &str| {
                report.declarations.iter().find(|declaration| declaration.name == name).map(|declaration| declaration.roles.clone())
            };
            let gates: Vec<_> = report
                .limits
                .iter()
                .filter(|limit| limit.code == LimitCode::ConditionalCompilation && utf8(&limit.path) == Some("pkg/src/deep.rs"))
                .map(|limit| limit.side)
                .collect();
            assert_eq!(roles("probe"), Some(vec![Role::Test]), "{fenced} {mode}: {json}");
            if fenced {
                assert_eq!(roles("helper"), Some(vec![Role::Production]), "{mode}: {json}");
                assert!(gates.is_empty(), "{mode}: {json}");
                let limits = placement_limits(&report, NOTES_MD);
                assert!(!limits.is_empty() && limits.iter().all(|(code, _, _)| *code == LimitCode::ModulePathUnknown), "{mode}: {json}");
            } else {
                assert_eq!(roles("helper"), Some(vec![Role::Production, Role::Test]), "control {mode}: {json}");
                assert_eq!(gates, vec![Some(SideOrBoth::Both)], "control {mode}: {json}");
            }
        }
    }
}

/// How a fixture guide spells its opener and line terminators: an optional
/// BOM, the opener's terminator, and every later line's terminator.
#[derive(Clone, Copy)]
struct Ending {
    bom: &'static str,
    opener: &'static str,
    line: &'static str,
}

const LF: Ending = Ending { bom: "", opener: "\n", line: "\n" };
const CRLF: Ending = Ending { bom: "", opener: "\r\n", line: "\r\n" };
const CR_OPENER: Ending = Ending { bom: "", opener: "\r", line: "\n" };
const CR: Ending = Ending { bom: "", opener: "\r", line: "\r" };
const BOM_CR: Ending = Ending { bom: "\u{feff}", opener: "\r", line: "\r" };
const ENDINGS: [(&str, Ending); 5] = [("lf", LF), ("crlf", CRLF), ("cr opener", CR_OPENER), ("cr", CR), ("bom cr", BOM_CR)];

impl Ending {
    /// A `---` fenced guide holding `fields` (raw bytes, so a field may hold
    /// an invalid UTF-8 byte) and then `tail` after the closing line.
    fn guide(self, fields: &[&[u8]], tail: &[u8]) -> Vec<u8> {
        let mut bytes = format!("{}---{}", self.bom, self.opener).into_bytes();
        for field in fields {
            bytes.extend_from_slice(field);
            bytes.extend_from_slice(self.line.as_bytes());
        }
        bytes.extend_from_slice(format!("---{}", self.line).as_bytes());
        bytes.extend_from_slice(tail);
        bytes
    }

    /// A guide matching `pkg/Cargo.toml` whose `summary` is `summary` bytes
    /// long, so its closing line lies `summary` bytes into the document.
    fn sized(self, summary: usize) -> Vec<u8> {
        let summary = format!("summary: {}", "x".repeat(summary));
        self.guide(&[summary.as_bytes(), b"blast_radius: [pkg/Cargo.toml]"], b"")
    }

    /// A short guide whose second field holds an invalid UTF-8 byte ahead of
    /// the closing line, and the invalid byte's offset.
    fn invalid(self) -> (Vec<u8>, u64) {
        let bytes = self.guide(&[b"title: Guide", b"summary: bad \xff byte", b"blast_radius: [pkg/Cargo.toml]"], b"");
        let at = bytes.iter().position(|byte| *byte == 0xff).expect("invalid byte");
        (bytes, at as u64)
    }
}

fn write_bytes(repo: &Repo, path: &str, bytes: &[u8]) {
    let path = repo.root.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// `(code, side, start byte)` of every documentation limit at `path`.
fn limits_at(report: &Report, path: &str) -> Vec<(LimitCode, Option<SideOrBoth>, Option<u64>)> {
    report
        .limits
        .iter()
        .filter(|limit| limit.analysis == Analysis::Documentation && utf8(&limit.path) == Some(path))
        .map(|limit| (limit.code, limit.side, limit.location.map(|span| span.start.byte)))
        .collect()
}

/// `(side, start byte)` of every malformed-document diagnostic at `path`.
fn malformed_at(report: &Report, path: &str) -> Vec<(Option<SideOrBoth>, Option<u64>)> {
    report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::MalformedDocument && utf8(&diagnostic.path) == Some(path))
        .map(|diagnostic| (diagnostic.side, diagnostic.location.map(|span| span.start.byte)))
        .collect()
}

/// `(line, column)` of every located malformed-document diagnostic at `path`.
fn malformed_line_column(report: &Report, path: &str) -> Vec<(u32, u32)> {
    report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::MalformedDocument && utf8(&diagnostic.path) == Some(path))
        .filter_map(|diagnostic| diagnostic.location.map(|span| (span.start.line, span.start.column)))
        .collect()
}

/// Each `docs/*.md` guide in `guides` is committed unchanged while the
/// manifest it names is edited; the worktree, staged, and commit reports.
fn unchanged_guides(guides: &[(&str, Vec<u8>)]) -> Vec<(&'static str, Report, String)> {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    for (path, bytes) in guides {
        write_bytes(&repo, path, bytes);
    }
    let base = repo.commit_all("base");
    repo.write("pkg/Cargo.toml", EDITED);
    let report = |comparison| {
        let (report, json, _) = analyzed(&repo, comparison);
        (report, json)
    };
    let (worktree, worktree_json) = report(Comparison::Worktree);
    repo.git(&["add", "-A"]);
    let (staged, staged_json) = report(Comparison::Staged);
    let head = repo.commit_staged("edit");
    let (commits, commits_json) = report(Comparison::Commits { base, head });
    vec![("worktree", worktree, worktree_json), ("staged", staged, staged_json), ("commits", commits, commits_json)]
}

/// A recognized `---` opener whose closing line lies past the header window
/// is the documentation size limit at the guide's first byte on both sides,
/// with no candidate, for every opener and line ending; a closing line
/// within the window's slack after an oversized payload is the same limit
/// (R14-F2.1, R14-F2.3).
fn assert_window_cut_is_a_limit(ending: Ending) {
    let reports = unchanged_guides(&[
        ("docs/guide.md", ending.sized(HEADER_BOUND)),
        ("docs/slack.md", ending.sized(1024 * 1024 + 16)),
    ]);
    for (mode, report, json) in reports {
        assert!(doc_effects(&report).is_empty(), "{mode}: {json}");
        for path in ["docs/guide.md", "docs/slack.md"] {
            assert_eq!(limits_at(&report, path), [(LimitCode::AnalysisLimitReached, Some(SideOrBoth::Both), Some(0))], "{path} {mode}: {json}");
            assert!(malformed_at(&report, path).is_empty(), "{path} {mode}: {json}");
        }
    }
}

macro_rules! window_cut_is_a_limit {
    ($($name:ident: $ending:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_window_cut_is_a_limit($ending);
        }
    )*};
}

window_cut_is_a_limit! {
    document_header_window_cut_lf_is_a_limit: LF;
    document_header_window_cut_crlf_is_a_limit: CRLF;
    document_header_window_cut_lone_cr_opener_is_a_limit: CR_OPENER;
    document_header_window_cut_lone_cr_is_a_limit: CR;
    document_header_window_cut_bom_lone_cr_is_a_limit: BOM_CR;
}

/// An invalid UTF-8 byte ahead of the closing line is a malformed header at
/// that byte on both sides, for every opener and line ending, while the same
/// byte after a valid closing line keeps the guide's effects; a short valid
/// unclosed guide and an unrepeated four-dash opener still read as having no
/// frontmatter (R14-F2.2, R14-F2.3).
#[test]
fn document_header_invalid_byte_and_complete_controls_for_every_ending() {
    let mut guides = Vec::new();
    let mut invalid_at = Vec::new();
    for (index, (_, ending)) in ENDINGS.iter().enumerate() {
        let (invalid, at) = ending.invalid();
        guides.push((format!("docs/invalid{index}.md"), invalid));
        invalid_at.push(at);
        guides.push((format!("docs/body{index}.md"), ending.guide(&[b"blast_radius: [pkg/Cargo.toml]"], b"# Body \xff\xfe\n")));
        let unclosed = format!("{}---{}blast_radius: [pkg/Cargo.toml]{}", ending.bom, ending.opener, ending.line);
        guides.push((format!("docs/unclosed{index}.md"), unclosed.into_bytes()));
        let near_miss = format!("{}----{}blast_radius: [pkg/Cargo.toml]{}", ending.bom, ending.opener, ending.line);
        guides.push((format!("docs/near{index}.md"), near_miss.into_bytes()));
    }
    let guides: Vec<(&str, Vec<u8>)> = guides.iter().map(|(path, bytes)| (path.as_str(), bytes.clone())).collect();
    for (mode, report, json) in unchanged_guides(&guides) {
        let mut effects = doc_effects(&report);
        effects.sort();
        let mut expected: Vec<_> = (0..ENDINGS.len())
            .flat_map(|index| [effect(Side::Old, &format!("docs/body{index}.md")), effect(Side::New, &format!("docs/body{index}.md"))])
            .collect();
        expected.sort();
        assert_eq!(effects, expected, "{mode}: {json}");
        for (index, (name, _)) in ENDINGS.iter().enumerate() {
            let case = format!("{name} {mode}");
            let invalid = format!("docs/invalid{index}.md");
            assert_eq!(malformed_at(&report, &invalid), [(Some(SideOrBoth::Both), Some(invalid_at[index]))], "{case}: {json}");
            // `summary: bad ` precedes the byte on the guide's third line.
            assert_eq!(malformed_line_column(&report, &invalid), [(3, 14)], "{case}: {json}");
            assert!(limits_at(&report, &invalid).is_empty(), "{case}: {json}");
            for control in ["body", "unclosed", "near"] {
                let path = format!("docs/{control}{index}.md");
                assert!(malformed_at(&report, &path).is_empty() && limits_at(&report, &path).is_empty(), "{path} {case}: {json}");
            }
        }
    }
}

/// A short valid lone-CR guide changed to an oversized or invalid-UTF-8
/// lone-CR guide, compared in both directions: the good side keeps its
/// effect and the Markdown file row, and the limit or malformed header sits
/// on the affected side only (R14-F2.4).
#[test]
fn document_header_lone_cr_cut_is_reported_on_the_affected_side_only() {
    let short = CR.sized(8);
    let oversized = CR.sized(HEADER_BOUND);
    let (invalid, invalid_byte) = CR.invalid();
    for (name, bad) in [("oversized", oversized), ("invalid", invalid)] {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        write_bytes(&repo, "docs/guide.md", &short);
        let good = repo.commit_all("good");
        repo.write("pkg/Cargo.toml", EDITED);
        write_bytes(&repo, "docs/guide.md", &bad);
        let bad = repo.commit_all("bad");

        for (direction, base, head, good_side, bad_side) in [
            ("forward", &good, &bad, Side::Old, SideOrBoth::New),
            ("reverse", &bad, &good, Side::New, SideOrBoth::Old),
        ] {
            let case = format!("{name} {direction}");
            let (report, json, _) = analyzed(&repo, Comparison::Commits { base: base.clone(), head: head.clone() });
            assert_eq!(doc_effects(&report), [effect(good_side, "docs/guide.md")], "{case}: {json}");
            let row = report.files.iter().find(|row| utf8(&row.new_path) == Some("docs/guide.md")).unwrap_or_else(|| panic!("{case}: {json}"));
            assert_eq!(row.analysis, FileAnalysis::MarkdownFrontmatter, "{case}: {json}");
            let (limits, malformed) = (limits_at(&report, "docs/guide.md"), malformed_at(&report, "docs/guide.md"));
            if name == "oversized" {
                assert_eq!(limits, [(LimitCode::AnalysisLimitReached, Some(bad_side), Some(0))], "{case}: {json}");
                assert!(malformed.is_empty(), "{case}: {json}");
            } else {
                assert_eq!(malformed, [(Some(bad_side), Some(invalid_byte))], "{case}: {json}");
                assert_eq!(malformed_line_column(&report, "docs/guide.md"), [(3, 14)], "{case}: {json}");
                assert!(limits.is_empty(), "{case}: {json}");
            }
        }
    }
}

/// A blank first line ended by a lone CR opens no frontmatter, as the
/// extractor splits it, so a `---` line after it with no closing line in the
/// window is neither a size limit nor a diagnostic, and a closed block after
/// it declares nothing.
#[test]
fn document_header_blank_lone_cr_line_before_a_fence_opens_nothing() {
    let unclosed = format!("\r\r---\nsummary: {}\nblast_radius: [pkg/Cargo.toml]\n---\n", "x".repeat(HEADER_BOUND));
    let closed = "\r---\nblast_radius: [pkg/Cargo.toml]\n---\n";
    let reports = unchanged_guides(&[("docs/unclosed.md", unclosed.into_bytes()), ("docs/closed.md", closed.as_bytes().to_vec())]);
    for (mode, report, json) in reports {
        assert!(doc_effects(&report).is_empty(), "{mode}: {json}");
        for path in ["docs/unclosed.md", "docs/closed.md"] {
            assert!(limits_at(&report, path).is_empty() && malformed_at(&report, path).is_empty(), "{path} {mode}: {json}");
        }
    }
}

impl Ending {
    /// A short unclosed guide matching `pkg/Cargo.toml` whose file ends
    /// `tail` bytes into its `summary` value on the third line.
    fn unclosed_summary(self, tail: &[u8]) -> Vec<u8> {
        let mut bytes = format!("{}---{}blast_radius: [pkg/Cargo.toml]{}summary: ", self.bom, self.opener, self.line).into_bytes();
        bytes.extend_from_slice(tail);
        bytes
    }

    /// A short guide matching `pkg/Cargo.toml` whose closing line runs,
    /// without a terminator, into `tail` at the end of the file.
    fn unterminated_closer(self, tail: &[u8]) -> Vec<u8> {
        let mut bytes = format!("{}---{}blast_radius: [pkg/Cargo.toml]{}---", self.bom, self.opener, self.line).into_bytes();
        bytes.extend_from_slice(tail);
        bytes
    }
}

/// The first two bytes of an em dash, a character the end of the file cuts.
const PARTIAL_DASH: &[u8] = b"\xE2\x80";

fn partial_at(bytes: &[u8]) -> u64 {
    (bytes.len() - PARTIAL_DASH.len()) as u64
}

/// A short guide that ends halfway through a UTF-8 character, in an unclosed
/// fence or right after an unterminated closing line, is a malformed header
/// at the character's first byte on both sides, never the size limit, for
/// every opener and line ending (R15-F1.1, R15-F1.2).
#[test]
fn document_header_partial_character_at_end_of_file_is_malformed_for_every_ending() {
    let mut guides = Vec::new();
    for (index, (_, ending)) in ENDINGS.iter().enumerate() {
        guides.push((format!("docs/unclosed{index}.md"), ending.unclosed_summary(PARTIAL_DASH)));
        guides.push((format!("docs/closer{index}.md"), ending.unterminated_closer(PARTIAL_DASH)));
    }
    let guides: Vec<(&str, Vec<u8>)> = guides.iter().map(|(path, bytes)| (path.as_str(), bytes.clone())).collect();
    for (mode, report, json) in unchanged_guides(&guides) {
        assert!(doc_effects(&report).is_empty(), "{mode}: {json}");
        for (index, (name, ending)) in ENDINGS.iter().enumerate() {
            // `summary: ` is nine characters; `---` is three.
            for (kind, bytes, column) in [("unclosed", ending.unclosed_summary(PARTIAL_DASH), 10), ("closer", ending.unterminated_closer(PARTIAL_DASH), 4)] {
                let path = format!("docs/{kind}{index}.md");
                let case = format!("{path} {name} {mode}");
                assert_eq!(malformed_at(&report, &path), [(Some(SideOrBoth::Both), Some(partial_at(&bytes)))], "{case}: {json}");
                assert_eq!(malformed_line_column(&report, &path), [(3, column)], "{case}: {json}");
                assert!(limits_at(&report, &path).is_empty(), "{case}: {json}");
            }
        }
    }
}

/// The same damaged guides added in the worktree read alike from disk-only
/// bytes, a worktree Git names, the index, and a commit: the diagnostic is
/// on the new side only (R15-F1.1, R15-F1.2).
#[test]
fn document_header_partial_character_at_end_of_file_is_malformed_in_every_mode() {
    let repo = Repo::new();
    repo.write("pkg/Cargo.toml", MANIFEST);
    let base = repo.commit_all("base");
    repo.write("pkg/Cargo.toml", EDITED);
    let guides = [("docs/unclosed.md", CR.unclosed_summary(PARTIAL_DASH)), ("docs/closer.md", LF.unterminated_closer(PARTIAL_DASH))];
    for (path, bytes) in &guides {
        write_bytes(&repo, path, bytes);
    }
    for (mode, report, json) in every_mode(&repo, &base) {
        assert_eq!(report.outcome, Outcome::Completed, "{mode}: {json}");
        assert!(doc_effects(&report).is_empty(), "{mode}: {json}");
        for (path, bytes) in &guides {
            assert_eq!(malformed_at(&report, path), [(Some(SideOrBoth::New), Some(partial_at(bytes)))], "{path} {mode}: {json}");
            assert!(limits_at(&report, path).is_empty(), "{path} {mode}: {json}");
        }
    }
}

/// Nearby shapes keep their results: an em dash the header window cuts is
/// the size limit at the first byte, a completed em dash at the end of an
/// unclosed guide declares nothing, and a completed em dash before the
/// closer, or a partial one after a terminated closing line, keeps the
/// guide's effect (R15-F1.3).
#[test]
fn document_header_partial_character_controls_for_every_ending() {
    const DASH: &[u8] = "\u{2014}".as_bytes();
    let mut guides = Vec::new();
    for (index, (_, ending)) in ENDINGS.iter().enumerate() {
        // The em dash starts two bytes before the window ends.
        let mut cut = format!("{}---{}summary: ", ending.bom, ending.opener).into_bytes();
        cut.resize(HEADER_BOUND - 2, b'x');
        cut.extend_from_slice(DASH);
        cut.extend_from_slice(format!("{}blast_radius: [pkg/Cargo.toml]{}---{}", ending.line, ending.line, ending.line).as_bytes());
        assert_eq!(&cut[HEADER_BOUND - 2..HEADER_BOUND + 1], DASH);
        guides.push((format!("docs/cut{index}.md"), cut));
        guides.push((format!("docs/complete{index}.md"), ending.unclosed_summary(DASH)));
        let closed = [b"blast_radius: [pkg/Cargo.toml]".as_slice(), b"summary: \xE2\x80\x94"];
        guides.push((format!("docs/closed{index}.md"), ending.guide(&closed, b"")));
        guides.push((format!("docs/body{index}.md"), ending.guide(&[b"blast_radius: [pkg/Cargo.toml]"], PARTIAL_DASH)));
    }
    let guides: Vec<(&str, Vec<u8>)> = guides.iter().map(|(path, bytes)| (path.as_str(), bytes.clone())).collect();
    for (mode, report, json) in unchanged_guides(&guides) {
        let mut effects = doc_effects(&report);
        effects.sort();
        let mut expected: Vec<_> = (0..ENDINGS.len())
            .flat_map(|index| ["closed", "body"].map(|kind| format!("docs/{kind}{index}.md")))
            .flat_map(|path| [effect(Side::Old, &path), effect(Side::New, &path)])
            .collect();
        expected.sort();
        assert_eq!(effects, expected, "{mode}: {json}");
        for (index, (name, _)) in ENDINGS.iter().enumerate() {
            let cut = format!("docs/cut{index}.md");
            assert_eq!(limits_at(&report, &cut), [(LimitCode::AnalysisLimitReached, Some(SideOrBoth::Both), Some(0))], "{cut} {name} {mode}: {json}");
            assert!(malformed_at(&report, &cut).is_empty(), "{cut} {name} {mode}: {json}");
            for kind in ["complete", "closed", "body"] {
                let path = format!("docs/{kind}{index}.md");
                assert!(malformed_at(&report, &path).is_empty() && limits_at(&report, &path).is_empty(), "{path} {name} {mode}: {json}");
            }
        }
    }
}

/// A short valid guide changed to one ending halfway through a character,
/// compared in both directions: the good side keeps its effect and the
/// Markdown file row, and the malformed header at the character's first byte
/// sits on the damaged side only (R15-F1.4).
#[test]
fn document_header_partial_character_at_end_of_file_is_reported_on_the_affected_side_only() {
    for (name, bad) in [("unclosed", LF.unclosed_summary(PARTIAL_DASH)), ("closer", CR.unterminated_closer(PARTIAL_DASH))] {
        let repo = Repo::new();
        repo.write("pkg/Cargo.toml", MANIFEST);
        write_bytes(&repo, "docs/guide.md", &LF.sized(8));
        let good = repo.commit_all("good");
        repo.write("pkg/Cargo.toml", EDITED);
        write_bytes(&repo, "docs/guide.md", &bad);
        let damaged = repo.commit_all("bad");

        for (direction, base, head, good_side, bad_side) in [
            ("forward", &good, &damaged, Side::Old, SideOrBoth::New),
            ("reverse", &damaged, &good, Side::New, SideOrBoth::Old),
        ] {
            let case = format!("{name} {direction}");
            let (report, json, _) = analyzed(&repo, Comparison::Commits { base: base.clone(), head: head.clone() });
            assert_eq!(doc_effects(&report), [effect(good_side, "docs/guide.md")], "{case}: {json}");
            let row = report.files.iter().find(|row| utf8(&row.new_path) == Some("docs/guide.md")).unwrap_or_else(|| panic!("{case}: {json}"));
            assert_eq!(row.analysis, FileAnalysis::MarkdownFrontmatter, "{case}: {json}");
            assert_eq!(malformed_at(&report, "docs/guide.md"), [(Some(bad_side), Some(partial_at(&bad)))], "{case}: {json}");
            assert!(limits_at(&report, "docs/guide.md").is_empty(), "{case}: {json}");
        }
    }
}
