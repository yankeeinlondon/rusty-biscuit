//! Per-side analysis domain routing for renames, including cross-format,
//! cross-domain, and same-format equal-byte moves (R5-F2).

use change_detection::report::{
    Analysis, ConfigChangeKind, ConfigFormat, DeclarationChangeKind, DependencyChange, DiagnosticCode,
    FileAnalysis, FileKind, LimitCode, LockChangeKind, ManifestChangeKind, Origin, Outcome, Side, SideOrBoth,
    TestChangeKind,
};
use change_detection::testing::{Parser, analyze_recording_parses};
use change_detection::{AnalysisRequest, Comparison};

use crate::common::{Damage, Repo, assert_schema_valid};

const MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";

fn move_history(base: &[(&str, &str)], from: &str, to: &str) -> (Repo, String, String) {
    let repo = Repo::new();
    for (path, content) in base {
        repo.write(path, content);
    }
    let first = repo.commit_all("first");
    let bytes = std::fs::read(repo.root.join(from)).expect("read moved file");
    std::fs::remove_file(repo.root.join(from)).expect("remove source");
    let target = repo.root.join(to);
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).expect("create parent");
    }
    std::fs::write(&target, bytes).expect("write destination");
    let second = repo.commit_all("second");
    (repo, first, second)
}

fn utf8(path: &Option<change_detection::report::GitPath>) -> Option<&str> {
    path.as_ref().and_then(|path| path.as_utf8())
}

#[test]
fn rename_rust_test_to_and_from_disabled_reports_own_side_observations() {
    let probe = "fn helper() -> u32 { 1 }\n\n#[test]\nfn checks() {\n    assert_eq!(helper(), 1);\n}\n";
    let (repo, first, second) = move_history(
        &[("Cargo.toml", MANIFEST), ("src/lib.rs", "pub fn ok() {}\n"), ("tests/probe.rs", probe)],
        "tests/probe.rs",
        "tests/probe.rs.disabled",
    );

    // Forward: `tests/probe.rs` -> `tests/probe.rs.disabled`.
    let forward_request = AnalysisRequest::new(&repo.root, Comparison::Commits {
        base: first.clone(),
        head: second.clone(),
    });
    let (forward, forward_parses) = analyze_recording_parses(&forward_request);
    let json = assert_schema_valid(&forward).to_string();
    assert_eq!(forward.outcome, Outcome::Completed, "{json}");
    assert_eq!(forward.files.len(), 1, "{json}");
    let row = &forward.files[0];
    assert_eq!(row.kind, FileKind::Renamed, "{json}");
    assert_eq!((utf8(&row.old_path), utf8(&row.new_path)), (Some("tests/probe.rs"), Some("tests/probe.rs.disabled")));
    assert_eq!(row.analysis, FileAnalysis::Rust, "{json}");
    assert_eq!(forward.declarations.len(), 2, "{json}");
    assert!(
        forward
            .declarations
            .iter()
            .all(|decl| decl.change == DeclarationChangeKind::Removed && utf8(&decl.old_path) == Some("tests/probe.rs") && decl.new_path.is_none()),
        "{json}"
    );
    assert_eq!(forward.test_changes.len(), 1, "{json}");
    assert_eq!(forward.test_changes[0].change, TestChangeKind::Removed, "{json}");
    assert_eq!(forward.test_changes[0].name, "checks", "{json}");
    assert!(
        forward.relationships.iter().any(|rel| rel.origin == Origin::FileLocal && rel.side == Side::Old),
        "expected old-side file_local edge from helper to checks:\n{json}"
    );
    assert!(
        forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat
                && limit.analysis == Analysis::Config
                && limit.side == Some(SideOrBoth::New)
                && utf8(&limit.path) == Some("tests/probe.rs.disabled")
        }),
        "{json}"
    );
    assert!(
        !forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat && utf8(&limit.path) == Some("tests/probe.rs")
        }),
        "old .rs path must not be labeled unsupported_format:\n{json}"
    );

    // Reverse: `tests/probe.rs.disabled` -> `tests/probe.rs`.
    let reverse_request = AnalysisRequest::new(&repo.root, Comparison::Commits {
        base: second,
        head: first,
    });
    let (reverse, reverse_parses) = analyze_recording_parses(&reverse_request);
    let json = assert_schema_valid(&reverse).to_string();
    assert_eq!(reverse.files[0].kind, FileKind::Renamed, "{json}");
    assert_eq!(reverse.files[0].analysis, FileAnalysis::Rust, "{json}");
    assert_eq!(reverse.declarations.len(), 2, "{json}");
    assert!(
        reverse
            .declarations
            .iter()
            .all(|decl| decl.change == DeclarationChangeKind::Added && decl.old_path.is_none() && utf8(&decl.new_path) == Some("tests/probe.rs")),
        "{json}"
    );
    assert_eq!(reverse.test_changes.len(), 1, "{json}");
    assert_eq!(reverse.test_changes[0].change, TestChangeKind::Added, "{json}");
    assert!(
        reverse.relationships.iter().any(|rel| rel.origin == Origin::FileLocal && rel.side == Side::New),
        "{json}"
    );
    assert!(
        !reverse.limits.iter().any(|limit| {
            limit.code == LimitCode::TargetUnknown && utf8(&limit.path) == Some("tests/probe.rs.disabled")
        }),
        "old non-Rust path must not get a spurious target_unknown limit:\n{json}"
    );
    assert!(
        reverse.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat
                && limit.side == Some(SideOrBoth::Old)
                && utf8(&limit.path) == Some("tests/probe.rs.disabled")
        }),
        "{json}"
    );
    for parses in [forward_parses, reverse_parses] {
        let syntax: Vec<_> = parses.iter().filter_map(|(parser, bytes)| {
            (*parser == Parser::Rust).then_some(bytes.as_slice())
        }).collect();
        assert_eq!(syntax, ["pub fn ok() {}\n".as_bytes(), probe.as_bytes()]);
        let detailed: Vec<_> = parses.iter().filter_map(|(parser, bytes)| {
            (*parser == Parser::RustAnalysis).then_some(bytes.as_slice())
        }).collect();
        assert_eq!(detailed, [probe.as_bytes()]);
    }
}

#[test]
fn rename_rust_test_staged_and_worktree_modes_preserve_rename_and_test_removal() {
    let probe = "fn helper() -> u32 { 1 }\n\n#[test]\nfn checks() {\n    assert_eq!(helper(), 1);\n}\n";
    let repo = Repo::new();
    repo.write("Cargo.toml", MANIFEST);
    repo.write("src/lib.rs", "pub fn ok() {}\n");
    repo.write("tests/probe.rs", probe);
    repo.commit_all("base");
    std::fs::rename(repo.root.join("tests/probe.rs"), repo.root.join("tests/probe.rs.disabled")).expect("rename");
    repo.git(&["add", "-A"]);

    for mode in [Comparison::Staged, Comparison::Worktree] {
        let report = repo.analyze(mode.clone());
        let json = assert_schema_valid(&report).to_string();
        assert_eq!(report.files.len(), 1, "{mode:?}: {json}");
        assert_eq!(report.files[0].kind, FileKind::Renamed, "{mode:?}: {json}");
        assert_eq!(report.files[0].analysis, FileAnalysis::Rust, "{mode:?}: {json}");
        assert_eq!(report.test_changes.len(), 1, "{mode:?}: {json}");
        assert_eq!(report.test_changes[0].change, TestChangeKind::Removed, "{mode:?}: {json}");
    }
}

#[test]
fn rename_config_to_unsupported_and_across_formats_validates_each_side() {
    // 1. `settings.json` <-> `settings.json.example`
    let (repo, first, second) = move_history(
        &[("settings.json", "{\"enabled\": true}\n")],
        "settings.json",
        "settings.json.example",
    );
    let forward = repo.analyze(Comparison::Commits { base: first.clone(), head: second.clone() });
    let json = assert_schema_valid(&forward).to_string();
    assert_eq!(forward.files[0].analysis, FileAnalysis::Json, "{json}");
    assert_eq!(forward.config_changes.len(), 1, "{json}");
    assert_eq!(forward.config_changes[0].change, ConfigChangeKind::Removed, "{json}");
    assert_eq!(forward.config_changes[0].format, ConfigFormat::Json, "{json}");
    assert_eq!((utf8(&forward.config_changes[0].old_path), utf8(&forward.config_changes[0].new_path)), (Some("settings.json"), None));
    assert!(
        forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat
                && limit.side == Some(SideOrBoth::New)
                && utf8(&limit.path) == Some("settings.json.example")
        }),
        "{json}"
    );
    let reverse = repo.analyze(Comparison::Commits { base: second, head: first });
    let json = assert_schema_valid(&reverse).to_string();
    assert_eq!(reverse.config_changes.len(), 1, "{json}");
    assert_eq!(reverse.config_changes[0].change, ConfigChangeKind::Added, "{json}");
    assert_eq!((utf8(&reverse.config_changes[0].old_path), utf8(&reverse.config_changes[0].new_path)), (None, Some("settings.json")));

    // 2. Valid YAML (`enabled: true`) moved to `settings.json` -> YAML removed + JSON malformed.
    let (repo, first, second) = move_history(
        &[("settings.yml", "enabled: true\n")],
        "settings.yml",
        "settings.json",
    );
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(report.files[0].analysis, FileAnalysis::Yaml, "{json}");
    assert_eq!(report.config_changes.len(), 1, "{json}");
    assert_eq!(report.config_changes[0].format, ConfigFormat::Yaml, "{json}");
    assert_eq!(report.config_changes[0].change, ConfigChangeKind::Removed, "{json}");
    assert!(
        report.diagnostics.iter().any(|diag| {
            diag.code == DiagnosticCode::MalformedDocument
                && diag.operation == Analysis::Config
                && diag.side == Some(SideOrBoth::New)
                && utf8(&diag.path) == Some("settings.json")
        }),
        "{json}"
    );
    assert!(
        report.limits.iter().any(|limit| {
            limit.code == LimitCode::StructuredComparisonUnavailable
                && limit.analysis == Analysis::Config
                && limit.side == Some(SideOrBoth::New)
                && utf8(&limit.path) == Some("settings.json")
        }),
        "{json}"
    );

    // 3. Valid JSON bytes moved from `.yml` to `.json` -> per-format removal and addition, no cross-format diff.
    let (repo, first, second) = move_history(
        &[("settings.yml", "{\"enabled\": true}\n")],
        "settings.yml",
        "settings.json",
    );
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(report.files[0].analysis, FileAnalysis::Json, "{json}");
    assert_eq!(report.config_changes.len(), 2, "{json}");
    assert!(report.config_changes.iter().any(|c| c.format == ConfigFormat::Yaml && c.change == ConfigChangeKind::Removed));
    assert!(report.config_changes.iter().any(|c| c.format == ConfigFormat::Json && c.change == ConfigChangeKind::Added));
    assert!(report.diagnostics.is_empty(), "{json}");
}

#[test]
fn rename_same_format_reuses_parse_and_diagnoses_malformed_duplicates() {
    // Valid JSON control: zero config changes, Json analysis, parsed once.
    let (repo, first, second) = move_history(&[("a.json", "{\"k\": 1}\n")], "a.json", "b.json");
    let (report, parses) = analyze_recording_parses(&AnalysisRequest::new(
        &repo.root,
        Comparison::Commits { base: first, head: second },
    ));
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(report.files[0].analysis, FileAnalysis::Json, "{json}");
    assert!(report.config_changes.is_empty(), "{json}");
    assert!(report.diagnostics.is_empty(), "{json}");
    assert_eq!(parses.iter().filter(|(parser, _)| *parser == Parser::Config).count(), 1);

    // Duplicate-key JSON, TOML, and YAML moved within the same format.
    for (from, to, content) in [
        ("a.json", "b.json", "{\"k\": 1, \"k\": 2}\n"),
        ("a.toml", "b.toml", "k = 1\nk = 2\n"),
        ("a.yml", "b.yml", "k: 1\nk: 2\n"),
    ] {
        let (repo, first, second) = move_history(&[(from, content)], from, to);
        let (report, parses) = analyze_recording_parses(&AnalysisRequest::new(
            &repo.root,
            Comparison::Commits { base: first, head: second },
        ));
        let json = assert_schema_valid(&report).to_string();
        assert_eq!(report.files[0].analysis, FileAnalysis::FileLevel, "{from}->{to}:\n{json}");
        assert!(report.config_changes.is_empty(), "{from}->{to}:\n{json}");
        assert_eq!(parses.iter().filter(|(parser, _)| *parser == Parser::Config).count(), 1, "{from}->{to}");
        for (side, path) in [(SideOrBoth::Old, from), (SideOrBoth::New, to)] {
            assert!(
                report.diagnostics.iter().any(|diag| {
                    diag.code == DiagnosticCode::DuplicateKey
                        && diag.operation == Analysis::Config
                        && diag.side == Some(side)
                        && utf8(&diag.path) == Some(path)
                }),
                "{from}->{to} missing {side:?} duplicate_key:\n{json}"
            );
            assert!(
                report.limits.iter().any(|limit| {
                    limit.code == LimitCode::StructuredComparisonUnavailable
                        && limit.analysis == Analysis::Config
                        && limit.side == Some(side)
                        && utf8(&limit.path) == Some(path)
                }),
                "{from}->{to} missing {side:?} structured_comparison_unavailable:\n{json}"
            );
        }
    }
}

#[test]
fn rename_cargo_lock_leaving_entering_and_preserving_domain() {
    let lock = "version = 4\n\n[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n";
    let (repo, first, second) = move_history(&[("Cargo.lock", lock)], "Cargo.lock", "Cargo.lock.saved");

    // Leaving lockfile domain -> lock row removed, TOML root removed, new side unsupported.
    let forward = repo.analyze(Comparison::Commits { base: first.clone(), head: second.clone() });
    let json = assert_schema_valid(&forward).to_string();
    assert_eq!(forward.files[0].analysis, FileAnalysis::Toml, "{json}");
    let locks: Vec<_> = forward
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Lock(lock) => Some(lock),
            DependencyChange::Manifest(_) => None,
        })
        .collect();
    assert_eq!(locks.len(), 1, "{json}");
    assert_eq!(locks[0].change, LockChangeKind::Removed, "{json}");
    assert_eq!(locks[0].name, "demo", "{json}");
    assert!(
        !forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat && utf8(&limit.path) == Some("Cargo.lock")
        }),
        "{json}"
    );
    assert!(
        forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat
                && limit.side == Some(SideOrBoth::New)
                && utf8(&limit.path) == Some("Cargo.lock.saved")
        }),
        "{json}"
    );

    // Entering lockfile domain -> lock row added.
    let reverse = repo.analyze(Comparison::Commits { base: second, head: first });
    let json = assert_schema_valid(&reverse).to_string();
    let locks: Vec<_> = reverse
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Lock(lock) => Some(lock),
            DependencyChange::Manifest(_) => None,
        })
        .collect();
    assert_eq!(locks.len(), 1, "{json}");
    assert_eq!(locks[0].change, LockChangeKind::Added, "{json}");

    // Preserving lockfile name (`Cargo.lock` -> `nested/Cargo.lock`) -> zero lock changes.
    let (repo, first, second) = move_history(&[("Cargo.lock", lock)], "Cargo.lock", "nested/Cargo.lock");
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert!(report.dependency_changes.is_empty(), "{json}");
    assert!(report.config_changes.is_empty(), "{json}");
    assert_eq!(report.files[0].analysis, FileAnalysis::Toml, "{json}");
}

#[test]
fn rename_malformed_cargo_lock_to_nested_reports_limits_on_both_sides() {
    let bad_lock = "version = 4\n\n[[package]]\nname = \"demo\"\nversion = 1\n";
    let (repo, first, second) = move_history(&[("Cargo.lock", bad_lock)], "Cargo.lock", "nested/Cargo.lock");
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert!(report.dependency_changes.is_empty(), "{json}");
    for (side, path) in [(SideOrBoth::Old, "Cargo.lock"), (SideOrBoth::New, "nested/Cargo.lock")] {
        assert!(
            report.limits.iter().any(|limit| {
                limit.code == LimitCode::LockResolutionUnestablished
                    && limit.analysis == Analysis::Cargo
                    && limit.side == Some(side)
                    && utf8(&limit.path) == Some(path)
            }),
            "expected {side:?} lock_resolution_unestablished on {path}:\n{json}"
        );
    }
}

#[test]
fn rename_cargo_manifest_to_and_from_saved_preserves_manifest_and_toml_classification() {
    let manifest = format!("{MANIFEST}\n[dependencies]\nserde = \"1.0\"\n");
    let (repo, first, second) = move_history(&[("Cargo.toml", &manifest)], "Cargo.toml", "Cargo.toml.saved");

    let forward = repo.analyze(Comparison::Commits { base: first.clone(), head: second.clone() });
    let json = assert_schema_valid(&forward).to_string();
    assert_eq!(forward.files[0].analysis, FileAnalysis::Toml, "{json}");
    assert_eq!(forward.config_changes.len(), 1, "{json}");
    assert_eq!(forward.config_changes[0].change, ConfigChangeKind::Removed, "{json}");
    assert!(forward.dependency_changes.iter().any(|change| {
        matches!(change, DependencyChange::Manifest(dep) if dep.alias == "serde" && dep.change == ManifestChangeKind::Removed)
    }), "{json}");

    let reverse = repo.analyze(Comparison::Commits { base: second, head: first });
    let json = assert_schema_valid(&reverse).to_string();
    assert_eq!(reverse.files[0].analysis, FileAnalysis::Toml, "{json}");
    assert_eq!(reverse.config_changes.len(), 1, "{json}");
    assert_eq!(reverse.config_changes[0].change, ConfigChangeKind::Added, "{json}");
    assert!(reverse.dependency_changes.iter().any(|change| {
        matches!(change, DependencyChange::Manifest(dep) if dep.alias == "serde" && dep.change == ManifestChangeKind::Added)
    }), "{json}");
}

#[test]
fn rename_markdown_and_unsupported_paths_classify_each_side_independently() {
    // Markdown <-> non-Markdown: candidate preserved, markdown_frontmatter analysis, no old-side unsupported_format.
    let doc = "---\nblast_radius:\n  - README.md\n---\n# Title\n";
    let (repo, first, second) = move_history(&[("README.md", doc)], "README.md", "README.md.disabled");
    let forward = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&forward).to_string();
    assert_eq!(forward.files[0].analysis, FileAnalysis::MarkdownFrontmatter, "{json}");
    assert!(
        forward.relationships.iter().any(|rel| {
            rel.origin == Origin::DocumentationDeclared
                && rel.side == Side::Old
                && utf8(&rel.to.path) == Some("README.md")
        }),
        "{json}"
    );
    assert!(
        !forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat && utf8(&limit.path) == Some("README.md")
        }),
        "{json}"
    );
    assert!(
        forward.limits.iter().any(|limit| {
            limit.code == LimitCode::UnsupportedFormat
                && limit.side == Some(SideOrBoth::New)
                && utf8(&limit.path) == Some("README.md.disabled")
        }),
        "{json}"
    );

    // Unsupported source <-> unsupported config: `r.py` <-> `r.txt`.
    let (repo, first, second) = move_history(&[("r.py", "print(1)\n")], "r.py", "r.txt");
    let forward = repo.analyze(Comparison::Commits { base: first.clone(), head: second.clone() });
    let json = assert_schema_valid(&forward).to_string();
    assert!(forward.limits.iter().any(|l| l.code == LimitCode::UnsupportedLanguage && l.analysis == Analysis::Source && l.side == Some(SideOrBoth::Old) && utf8(&l.path) == Some("r.py")), "{json}");
    assert!(forward.limits.iter().any(|l| l.code == LimitCode::UnsupportedFormat && l.analysis == Analysis::Config && l.side == Some(SideOrBoth::New) && utf8(&l.path) == Some("r.txt")), "{json}");

    let reverse = repo.analyze(Comparison::Commits { base: second, head: first });
    let json = assert_schema_valid(&reverse).to_string();
    assert!(reverse.limits.iter().any(|l| l.code == LimitCode::UnsupportedFormat && l.analysis == Analysis::Config && l.side == Some(SideOrBoth::Old) && utf8(&l.path) == Some("r.txt")), "{json}");
    assert!(reverse.limits.iter().any(|l| l.code == LimitCode::UnsupportedLanguage && l.analysis == Analysis::Source && l.side == Some(SideOrBoth::New) && utf8(&l.path) == Some("r.py")), "{json}");
}

/// Exact renames of full-read inputs to `.disabled` whose blob is
/// unavailable. The worktree captured the moved bytes from disk, and the
/// blob id names exactly those bytes, so both sides read that copy: the
/// report matches the intact one, with no Git error. The Git-only modes have
/// no other copy, fail, and report no detail from the unavailable bytes
/// (R12-F1.5).
fn rename_to_disabled_cases() -> [(&'static str, &'static str, FileAnalysis); 5] {
    [
        ("data/config.json", "{\"key\": 1}\n", FileAnalysis::Json),
        ("src/extra.rs", "pub fn extra() {}\n", FileAnalysis::Rust),
        ("tools/Cargo.toml", "[package]\nname = \"tools\"\nversion = \"0.1.0\"\nedition = \"2024\"\n", FileAnalysis::Toml),
        ("Cargo.lock", "version = 4\n\n[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n", FileAnalysis::Toml),
        ("docs/guide.md", "---\nblast_radius: [Cargo.toml]\n---\n# Guide\n", FileAnalysis::MarkdownFrontmatter),
    ]
}

/// One test per case, so nextest spreads the Git fixtures across cores.
macro_rules! rename_to_disabled_tests {
    ($($name:ident => $index:expr),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                rename_to_disabled_with_an_unavailable_blob_reads_the_disk_side($index);
            }
        )+

        #[test]
        fn rename_to_disabled_every_case_has_a_test() {
            assert_eq!(rename_to_disabled_cases().len(), [$($index),+].len());
        }
    };
}

rename_to_disabled_tests! {
    rename_to_disabled_json_with_an_unavailable_blob_reads_the_disk_side => 0,
    rename_to_disabled_rust_with_an_unavailable_blob_reads_the_disk_side => 1,
    rename_to_disabled_manifest_with_an_unavailable_blob_reads_the_disk_side => 2,
    rename_to_disabled_lockfile_with_an_unavailable_blob_reads_the_disk_side => 3,
    rename_to_disabled_markdown_with_an_unavailable_blob_reads_the_disk_side => 4,
}

fn rename_to_disabled_with_an_unavailable_blob_reads_the_disk_side(index: usize) {
    let (from, content, label) = rename_to_disabled_cases()[index];
    {
        let to = format!("{from}.disabled");
        for damage in [None, Some(Damage::Remove), Some(Damage::Corrupt)] {
            let repo = Repo::new();
            repo.write("Cargo.toml", MANIFEST);
            repo.write("src/lib.rs", "pub fn ok() {}\n");
            repo.write(from, content);
            let base = repo.commit_all("base");
            let id = repo.git(&["rev-parse", &format!("HEAD:{from}")]);
            std::fs::rename(repo.root.join(from), repo.root.join(&to)).unwrap();
            let head = repo.commit_all("disable");
            repo.git(&["reset", "-q", "--soft", &base]);
            if let Some(damage) = damage {
                repo.damage_object(&id, damage);
            }
            let failures = |report: &change_detection::report::Report| -> Vec<(DiagnosticCode, Option<SideOrBoth>, Option<String>)> {
                report
                    .diagnostics
                    .iter()
                    .filter(|diagnostic| matches!(diagnostic.code, DiagnosticCode::ObjectMissing | DiagnosticCode::ObjectUnreadable))
                    .map(|diagnostic| (diagnostic.code, diagnostic.side, utf8(&diagnostic.path).map(str::to_owned)))
                    .collect()
            };
            let no_detail_from = |report: &change_detection::report::Report, json: &str| {
                assert!(
                    report.config_changes.iter().all(|change| utf8(&change.old_path) != Some(from)),
                    "{from} {damage:?}: {json}"
                );
                assert!(report.declarations.iter().all(|decl| utf8(&decl.old_path) != Some(from)), "{from} {damage:?}: {json}");
                assert!(report.relationships.iter().all(|rel| rel.side != Side::Old || rel.origin != Origin::DocumentationDeclared), "{from} {damage:?}: {json}");
            };

            let worktree = repo.analyze(Comparison::Worktree);
            let json = assert_schema_valid(&worktree).to_string();
            let row = worktree
                .files
                .iter()
                .find(|row| utf8(&row.old_path) == Some(from) && utf8(&row.new_path) == Some(to.as_str()))
                .unwrap_or_else(|| panic!("{from} {damage:?}: rename row: {json}"));
            assert!(
                worktree.limits.iter().any(|limit| limit.code == LimitCode::UnsupportedFormat
                    && limit.side == Some(SideOrBoth::New)
                    && utf8(&limit.path) == Some(to.as_str())),
                "{from} {damage:?}: {json}"
            );
            assert_eq!(worktree.outcome, Outcome::Completed, "{from} {damage:?}: {json}");
            assert!(failures(&worktree).is_empty(), "{from} {damage:?}: {json}");
            assert_eq!(row.analysis, label, "{from} {damage:?}: {json}");
            let Some(damage) = damage else {
                continue;
            };
            let code = match damage {
                Damage::Remove => DiagnosticCode::ObjectMissing,
                Damage::Corrupt => DiagnosticCode::ObjectUnreadable,
            };

            for comparison in [Comparison::Staged, Comparison::Commits { base: base.clone(), head: head.clone() }] {
                let report = repo.analyze(comparison);
                let json = assert_schema_valid(&report).to_string();
                assert_eq!(report.outcome, Outcome::Failed, "{from} {damage:?}: {json}");
                assert!(!failures(&report).is_empty() && failures(&report).iter().all(|(found, _, _)| *found == code), "{from} {damage:?}: {json}");
                no_detail_from(&report, &json);
            }
        }
    }
}
