//! Side-local Cargo internal-target identity checks shared by automatic
//! workspace membership, manifest dependency facts, and reverse impact edges
//! (R5-F3).

use change_detection::Comparison;
use change_detection::report::{
    Analysis, ChangedField, DependencyChange, DiagnosticCode, LimitCode, ManifestChangeKind,
    Membership, Origin, Side, SideOrBoth, SourceClass, Tristate,
};

use crate::common::{Repo, assert_schema_valid};

const CORE_MANIFEST: &str = "[package]\nname = \"core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const APP_LIB: &str = "pub fn app() {}\n";

fn workspace_commits(
    old_root: &str,
    new_root: &str,
    old_app: &str,
    new_app: &str,
) -> (Repo, String, String) {
    let repo = Repo::new();
    let (first, second) = commit_pair(&repo, old_root, new_root, old_app, new_app);
    (repo, first, second)
}

/// Commit the old workspace, then the new one, on top of whatever `repo`
/// already holds, and return both commit IDs.
fn commit_pair(repo: &Repo, old_root: &str, new_root: &str, old_app: &str, new_app: &str) -> (String, String) {
    repo.write("Cargo.toml", old_root);
    repo.write("app/Cargo.toml", old_app);
    repo.write("app/src/lib.rs", APP_LIB);
    repo.write("core/Cargo.toml", CORE_MANIFEST);
    repo.write("core/src/lib.rs", "pub fn core_fn() -> u32 { 1 }\n");
    let first = repo.commit_all("first");

    repo.write("Cargo.toml", new_root);
    repo.write("app/Cargo.toml", new_app);
    repo.write("core/src/lib.rs", "pub fn core_fn() -> u32 { 2 }\n");
    let second = repo.commit_all("second");
    (first, second)
}

fn core_membership(report: &change_detection::Report, side: Side) -> Option<Membership> {
    let row = report
        .files
        .iter()
        .find(|file| file.old_path.as_ref().and_then(|p| p.as_utf8()) == Some("core/src/lib.rs"))
        .expect("core/src/lib.rs row");
    let owners = row.owners.as_ref()?;
    let owner = match side {
        Side::Old => owners.old.as_ref()?,
        Side::New => owners.new.as_ref()?,
    };
    Some(owner.membership)
}

fn cargo_edge_sides(report: &change_detection::Report) -> Vec<Side> {
    report
        .relationships
        .iter()
        .filter(|rel| {
            rel.origin == Origin::CargoDeclared
                && rel.from.package.as_deref() == Some("core")
                && rel.to.package.as_deref() == Some("app")
        })
        .map(|rel| rel.side)
        .collect()
}

fn manifest_dep<'a>(
    report: &'a change_detection::Report,
    manifest: &str,
    alias: &str,
) -> &'a change_detection::report::ManifestDependencyChange {
    report
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Manifest(dep) => Some(dep),
            DependencyChange::Lock(_) => None,
        })
        .find(|dep| {
            dep.alias == alias
                && (dep.old_manifest.as_ref().and_then(|p| p.as_utf8()) == Some(manifest)
                    || dep.new_manifest.as_ref().and_then(|p| p.as_utf8()) == Some(manifest))
        })
        .unwrap_or_else(|| panic!("missing manifest change for {manifest}:{alias}"))
}

fn assert_clean_vs_bad_both_directions(
    clean_root: &str,
    bad_root: &str,
    clean_app: &str,
    bad_app: &str,
    alias: &str,
) {
    let (repo, first, second) = workspace_commits(clean_root, bad_root, clean_app, bad_app);

    // Forward: Old is clean, New is bad.
    let forward = repo.analyze(Comparison::Commits {
        base: first.clone(),
        head: second.clone(),
    });
    let json = assert_schema_valid(&forward).to_string();
    assert_eq!(core_membership(&forward, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&forward, Side::New), Some(Membership::Unestablished), "{json}");
    assert_eq!(cargo_edge_sides(&forward), vec![Side::Old], "{json}");
    let dep = manifest_dep(&forward, "app/Cargo.toml", alias);
    assert_eq!(dep.old.as_ref().map(|f| f.source_class), Some(SourceClass::PathInternal), "{json}");
    assert_eq!(dep.new.as_ref().map(|f| f.source_class), Some(SourceClass::Unresolved), "{json}");
    assert!(dep.new.as_ref().and_then(|f| f.internal_target.as_ref()).is_none(), "{json}");

    // Reverse: Old is bad, New is clean.
    let reverse = repo.analyze(Comparison::Commits {
        base: second,
        head: first,
    });
    let json = assert_schema_valid(&reverse).to_string();
    assert_eq!(core_membership(&reverse, Side::Old), Some(Membership::Unestablished), "{json}");
    assert_eq!(core_membership(&reverse, Side::New), Some(Membership::Member), "{json}");
    assert_eq!(cargo_edge_sides(&reverse), vec![Side::New], "{json}");
    let dep = manifest_dep(&reverse, "app/Cargo.toml", alias);
    assert_eq!(dep.old.as_ref().map(|f| f.source_class), Some(SourceClass::Unresolved), "{json}");
    assert!(dep.old.as_ref().and_then(|f| f.internal_target.as_ref()).is_none(), "{json}");
    assert_eq!(dep.new.as_ref().map(|f| f.source_class), Some(SourceClass::PathInternal), "{json}");
}

#[test]
fn cargo_identity_competing_git_beside_path_withholds_membership_and_edge() {
    let root = "[workspace]\nmembers = [\"app\"]\n";
    let clean_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { path = \"../core\" }\n";
    let bad_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { path = \"../core\", git = \"https://example.com/core.git\" }\n";
    assert_clean_vs_bad_both_directions(root, root, clean_app, bad_app, "core");
}

#[test]
fn cargo_identity_rejected_package_name_withholds_target_edge_and_membership() {
    let root = "[workspace]\nmembers = [\"app\"]\n";
    let clean_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dev-dependencies]\ncore = { path = \"../core\" }\n";
    let bad_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dev-dependencies]\ncore = { path = \"../core\", package = 123 }\n";
    assert_clean_vs_bad_both_directions(root, root, clean_app, bad_app, "core");
}

#[test]
fn cargo_identity_rejected_workspace_selector_withholds_membership_and_edge() {
    let root = "[workspace]\nmembers = [\"app\"]\n";
    // Wrong type: `workspace = 123` on build-dependencies.
    let clean_build = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[build-dependencies]\ncore = { path = \"../core\" }\n";
    let bad_type = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[build-dependencies]\ncore = { path = \"../core\", workspace = 123 }\n";
    assert_clean_vs_bad_both_directions(root, root, clean_build, bad_type, "core");

    // Explicit `workspace = false` on target-conditioned build-dependencies.
    let clean_target = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[target.'cfg(unix)'.build-dependencies]\ncore = { path = \"../core\" }\n";
    let bad_false = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[target.'cfg(unix)'.build-dependencies]\ncore = { path = \"../core\", workspace = false }\n";
    assert_clean_vs_bad_both_directions(root, root, clean_target, bad_false, "core");
}

#[test]
fn cargo_identity_mismatched_package_and_empty_path_withhold_membership_and_edge() {
    let root = "[workspace]\nmembers = [\"app\"]\n";
    let clean_normal = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[target.'cfg(unix)'.dependencies]\ncore = { path = \"../core\" }\n";
    let bad_mismatch = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[target.'cfg(unix)'.dependencies]\ncore = { path = \"../core\", package = \"other\" }\n";
    assert_clean_vs_bad_both_directions(root, root, clean_normal, bad_mismatch, "core");

    let clean_dev = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[target.'cfg(unix)'.dev-dependencies]\ncore = { path = \"../core\" }\n";
    let bad_empty = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[target.'cfg(unix)'.dev-dependencies]\ncore = { path = \"\" }\n";
    assert_clean_vs_bad_both_directions(root, root, clean_dev, bad_empty, "core");
}

#[test]
fn cargo_identity_inherited_bad_definition_agrees_across_definition_consumer_and_membership() {
    let clean_root = "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\ncore = { path = \"core\" }\n";
    let bad_defs = [
        ("package = 123", "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\ncore = { path = \"core\", package = 123 }\n"),
        ("workspace = 123", "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\ncore = { path = \"core\", workspace = 123 }\n"),
        ("workspace = false", "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\ncore = { path = \"core\", workspace = false }\n"),
        ("competing path+git", "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\ncore = { path = \"core\", git = \"https://example.com/core.git\" }\n"),
        ("package mismatch", "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\ncore = { path = \"core\", package = \"other\" }\n"),
    ];
    let tables = [
        "[dependencies]",
        "[dev-dependencies]",
        "[build-dependencies]",
        "[target.'cfg(unix)'.dependencies]",
    ];
    // One repository holds every clean/bad commit pair; a commit comparison
    // reads only its two commits.
    let repo = Repo::new();
    for (idx, (label, bad_root)) in bad_defs.iter().enumerate() {
        let table = tables[idx % tables.len()];
        let app = format!("[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{table}\ncore = {{ workspace = true }}\n");
        let (first, second) = commit_pair(&repo, clean_root, bad_root, &app, &app);
        let report = repo.analyze(Comparison::Commits { base: first, head: second });
        let json = assert_schema_valid(&report).to_string();
        assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{label}:\n{json}");
        assert_eq!(core_membership(&report, Side::New), Some(Membership::Unestablished), "{label}:\n{json}");
        assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{label}:\n{json}");
        let ws_def = manifest_dep(&report, "Cargo.toml", "core");
        let consumer = manifest_dep(&report, "app/Cargo.toml", "core");
        assert_eq!(ws_def.new.as_ref().map(|f| f.source_class), Some(SourceClass::Unresolved), "{label}:\n{json}");
        assert_eq!(consumer.new.as_ref().map(|f| f.source_class), Some(SourceClass::Unresolved), "{label}:\n{json}");
    }
}

#[test]
fn cargo_identity_explicit_membership_excluded_and_git_controls() {
    // Explicit membership keeps `core` as member even beside `package = 123`, while withholding the edge.
    let explicit_root = "[workspace]\nmembers = [\"app\", \"core\"]\n";
    let clean_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { path = \"../core\" }\n";
    let bad_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { path = \"../core\", package = 123 }\n";
    let (repo, first, second) = workspace_commits(explicit_root, explicit_root, clean_app, bad_app);
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Member), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{json}");

    // Excluded package keeps `Excluded` membership while a valid path still establishes the reverse edge.
    let excluded_root = "[workspace]\nmembers = [\"app\"]\nexclude = [\"core\"]\n";
    let git_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { git = \"https://example.com/core.git\" }\n";
    let (repo, first, second) = workspace_commits(excluded_root, excluded_root, clean_app, git_app);
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Excluded), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Excluded), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{json}");

    // Git-only dependency does not enroll `core` when `core` is not in `members`.
    let implicit_root = "[workspace]\nmembers = [\"app\"]\n";
    let (repo, first, second) = workspace_commits(implicit_root, implicit_root, clean_app, git_app);
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Unestablished), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{json}");
}

#[test]
fn cargo_identity_unrelated_rejected_optional_keeps_path_membership_and_edge() {
    let root = "[workspace]\nmembers = [\"app\"]\n";
    let clean_app = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { path = \"../core\" }\n";
    let bad_opt = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\ncore = { path = \"../core\", optional = \"yes\" }\n";
    let (repo, first, second) = workspace_commits(root, root, clean_app, bad_opt);
    let report = repo.analyze(Comparison::Commits { base: first, head: second });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Member), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old, Side::New], "{json}");
    let new_edge = report
        .relationships
        .iter()
        .find(|rel| rel.origin == Origin::CargoDeclared && rel.side == Side::New)
        .expect(&json);
    assert_eq!(new_edge.conditional.as_ref().and_then(|c| c.optional), None, "{json}");
    assert!(report.diagnostics.iter().any(|d| d.code == DiagnosticCode::InvalidField), "{json}");
}

const APP_2024: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const INHERITED_ROOT: &str = "[workspace]\nmembers = [\"app\"]\n[workspace.package]\nedition = \"2024\"\n[workspace.dependencies]\ncore = { path = \"core\" }\n";

fn assert_ignored_inherited_field(key: &str, value: &str, diagnosed: bool) {
    let root = "[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\nalias = { path = \"core\", package = \"core\", version = \"0.1\" }\n";
    let old_app = format!("{APP_2024}[dependencies.alias]\nworkspace = true\n");
    let new_app = format!("{old_app}{key} = {value}\n");
    let (repo, base, head) = workspace_commits(root, root, &old_app, &new_app);
    let report = repo.analyze(Comparison::Commits { base: base.clone(), head });
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member));
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Member));
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old, Side::New]);
    assert!(report.dependency_changes.is_empty(), "{:?}", report.dependency_changes);
    let diagnostics: Vec<_> = report.diagnostics.iter().filter(|d| d.operation == Analysis::Cargo).collect();
    assert_eq!(diagnostics.len(), usize::from(diagnosed), "{diagnostics:?}");
    if let [diagnostic] = diagnostics.as_slice() {
        assert_eq!(diagnostic.code, DiagnosticCode::InvalidField);
        assert_eq!(diagnostic.side, Some(SideOrBoth::New));
        assert_eq!(diagnostic.path.as_ref().and_then(|path| path.as_utf8()), Some("app/Cargo.toml"));
        assert_eq!(diagnostic.field.as_deref(), Some(&["dependencies".to_owned(), "alias".to_owned(), key.to_owned()][..]));
        assert_eq!(diagnostic.location.as_ref().map(|span| (span.start.line, span.start.column)), Some((7, key.len() as u32 + 4)));
    }

    // A real optional override makes both effective identities observable.
    repo.write("app/Cargo.toml", &format!("{new_app}optional = true\n"));
    let head = repo.commit_all("enable optional");
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    let change = manifest_dep(&report, "app/Cargo.toml", "alias");
    assert_eq!(report.dependency_changes.len(), 1, "{json}");
    assert_eq!(change.change, ManifestChangeKind::Modified, "{json}");
    assert_eq!(change.changed_fields.as_deref(), Some(&[ChangedField::Optional][..]), "{json}");
    for (facts, optional) in [(&change.old, Tristate::False), (&change.new, Tristate::True)] {
        let facts = facts.as_ref().expect(&json);
        assert!(facts.workspace_inherited, "{json}");
        assert_eq!(facts.package, "core", "{json}");
        assert_eq!(facts.requirement.as_deref(), Some("0.1"), "{json}");
        assert_eq!(facts.source_class, SourceClass::PathInternal, "{json}");
        assert_eq!(facts.locator.as_deref(), Some("core"), "{json}");
        let target = facts.internal_target.as_ref().expect(&json);
        assert_eq!(target.manifest.as_utf8(), Some("core/Cargo.toml"), "{json}");
        assert_eq!(target.package.as_deref(), Some("core"), "{json}");
        assert_eq!(facts.optional, optional, "{json}");
    }
}

macro_rules! ignored_inherited_fields {
    ($($name:ident: $key:literal = $value:literal, $diagnosed:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_ignored_inherited_field($key, $value, $diagnosed);
            }
        )*
    };
}

ignored_inherited_fields! {
    cargo_identity_ignored_member_path: "path" = "\"other\"", true;
    cargo_identity_ignored_member_path_invalid: "path" = "123", true;
    cargo_identity_ignored_member_git: "git" = "\"https://example.invalid/other.git\"", true;
    cargo_identity_ignored_member_git_invalid: "git" = "123", true;
    cargo_identity_ignored_member_package: "package" = "\"other\"", true;
    cargo_identity_ignored_member_package_invalid: "package" = "123", true;
    cargo_identity_ignored_member_registry: "registry" = "\"other\"", true;
    cargo_identity_ignored_member_registry_invalid: "registry" = "123", true;
    cargo_identity_ignored_member_registry_index: "registry-index" = "\"https://example.invalid/index\"", true;
    cargo_identity_ignored_member_registry_index_invalid: "registry-index" = "123", true;
    cargo_identity_ignored_member_version: "version" = "\"2.0\"", true;
    cargo_identity_ignored_member_version_invalid: "version" = "123", true;
    cargo_identity_ignored_member_branch: "branch" = "\"other\"", false;
    cargo_identity_ignored_member_branch_invalid: "branch" = "123", true;
    cargo_identity_ignored_member_tag: "tag" = "\"other\"", false;
    cargo_identity_ignored_member_tag_invalid: "tag" = "123", true;
    cargo_identity_ignored_member_rev: "rev" = "\"other\"", false;
    cargo_identity_ignored_member_rev_invalid: "rev" = "123", true;
}

fn assert_ignored_field_keeps_external_inheritance(
    source: &str,
    member_fields: &str,
    class: SourceClass,
    locator: Option<&str>,
) {
    let root = format!("[workspace]\nmembers = [\"app\"]\n[workspace.dependencies]\nalias = {{ package = \"core\", version = \"0.1\"{source} }}\n");
    let old_app = format!("{APP_2024}[dependencies]\nalias = {{ workspace = true }}\n");
    let new_app = format!("{APP_2024}[dependencies]\nalias = {{ workspace = true, {member_fields}, optional = true }}\n");
    let (repo, base, head) = workspace_commits(&root, &root, &old_app, &new_app);
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    let change = manifest_dep(&report, "app/Cargo.toml", "alias");
    assert_eq!(change.changed_fields.as_deref(), Some(&[ChangedField::Optional][..]), "{json}");
    for facts in [&change.old, &change.new] {
        let facts = facts.as_ref().expect(&json);
        assert_eq!(facts.package, "core", "{json}");
        assert_eq!(facts.requirement.as_deref(), Some("0.1"), "{json}");
        assert_eq!(facts.source_class, class, "{json}");
        assert_eq!(facts.locator.as_deref(), locator, "{json}");
        assert!(facts.internal_target.is_none(), "{json}");
    }
    assert!(cargo_edge_sides(&report).is_empty(), "{json}");
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Unestablished), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Unestablished), "{json}");
}

#[test]
fn cargo_identity_ignored_member_path_keeps_inherited_git_source() {
    assert_ignored_field_keeps_external_inheritance(
        ", git = \"https://example.invalid/core.git\", branch = \"main\"",
        "path = \"../core\"",
        SourceClass::Git,
        Some("https://example.invalid/core.git"),
    );
}

#[test]
fn cargo_identity_ignored_member_path_keeps_inherited_registry_source() {
    assert_ignored_field_keeps_external_inheritance("", "path = \"../core\"", SourceClass::Registry, None);
}

#[test]
fn cargo_identity_ignored_member_refs_keep_inherited_git_identity() {
    assert_ignored_field_keeps_external_inheritance(
        ", git = \"https://example.invalid/core.git\", branch = \"main\"",
        "branch = \"other\", tag = 123, rev = \"another\"",
        SourceClass::Git,
        Some("https://example.invalid/core.git"),
    );
}

fn assert_rejected_legacy_dependency_table(
    root: &str,
    package: &str,
    canonical: &str,
    legacy: &str,
    declaration: &str,
    field: &[&str],
) {
    let old_app = format!("{package}[dependencies]\nkeep = \"1\"\n{canonical}\n{declaration}\n");
    let new_app = format!("{package}[dependencies]\nkeep = \"2\"\n{legacy}\n{declaration}\n");
    let (repo, old, new) = workspace_commits(root, root, &old_app, &new_app);
    for (base, head, accepted, rejected, rejected_diagnostic) in [
        (old.clone(), new.clone(), Side::Old, Side::New, SideOrBoth::New),
        (new, old, Side::New, Side::Old, SideOrBoth::Old),
    ] {
        let report = repo.analyze(Comparison::Commits { base, head });
        let json = assert_schema_valid(&report).to_string();
        assert_eq!(core_membership(&report, accepted), Some(Membership::Member), "{json}");
        assert_eq!(core_membership(&report, rejected), Some(Membership::Unestablished), "{json}");
        assert_eq!(cargo_edge_sides(&report), vec![accepted], "{json}");

        let effect = report.relationships.iter().find(|rel| rel.origin == Origin::CargoDeclared).expect(&json);
        assert_eq!(effect.conditional.as_ref().and_then(|conditional| conditional.target.as_deref()), field.get(1).copied(), "{json}");

        assert_eq!(report.dependency_changes.len(), 1, "{json}");
        assert_eq!(manifest_dep(&report, "app/Cargo.toml", "keep").change, ManifestChangeKind::Modified, "{json}");

        let diagnostic = report.diagnostics.iter().find(|diagnostic| {
            diagnostic.code == DiagnosticCode::InvalidField
                && diagnostic.side == Some(rejected_diagnostic)
                && diagnostic.path.as_ref().and_then(|p| p.as_utf8()) == Some("app/Cargo.toml")
                && diagnostic.field.as_deref().is_some_and(|keys| keys == field)
        }).expect(&json);
        let span = diagnostic.location.as_ref().expect(&json);
        assert_eq!((span.start.line, span.start.column), (7, if field.len() == 1 { 2 } else { 21 }), "{json}");
        assert!(report.limits.iter().any(|limit| {
            limit.code == LimitCode::StructuredComparisonUnavailable
                && limit.analysis == Analysis::Cargo
                && limit.side == Some(rejected_diagnostic)
                && limit.path.as_ref().and_then(|p| p.as_utf8()) == Some("app/Cargo.toml")
                && limit.location.as_ref() == Some(span)
        }), "{json}");
    }
}

const IMPLICIT_ROOT: &str = "[workspace]\nmembers = [\"app\"]\n";
const DIRECT_CORE: &str = "core = { path = \"../core\" }";

#[test]
fn legacy_dependency_table_root_dev_withholds_membership_comparison_and_effect() {
    assert_rejected_legacy_dependency_table(
        IMPLICIT_ROOT, APP_2024, "[dev-dependencies]", "[dev_dependencies]", DIRECT_CORE,
        &["dev_dependencies"],
    );
}

#[test]
fn legacy_dependency_table_root_build_withholds_membership_comparison_and_effect() {
    assert_rejected_legacy_dependency_table(
        IMPLICIT_ROOT, APP_2024, "[build-dependencies]", "[build_dependencies]", DIRECT_CORE,
        &["build_dependencies"],
    );
}

#[test]
fn legacy_dependency_table_target_dev_withholds_membership_comparison_and_effect() {
    assert_rejected_legacy_dependency_table(
        IMPLICIT_ROOT, APP_2024, "[target.'cfg(unix)'.dev-dependencies]",
        "[target.'cfg(unix)'.dev_dependencies]", DIRECT_CORE,
        &["target", "cfg(unix)", "dev_dependencies"],
    );
}

#[test]
fn legacy_dependency_table_target_build_uses_inherited_edition_and_dependency() {
    let package = APP_2024.replace("edition = \"2024\"", "edition.workspace = true");
    assert_rejected_legacy_dependency_table(
        INHERITED_ROOT, &package, "[target.'cfg(unix)'.build-dependencies]",
        "[target.'cfg(unix)'.build_dependencies]", "core = { workspace = true }",
        &["target", "cfg(unix)", "build_dependencies"],
    );
}

#[test]
fn legacy_dependency_table_empty_and_shadowed_spelling_keeps_canonical_and_explicit_membership() {
    let root = "[workspace]\nmembers = [\"app\", \"core\"]\n";
    let old_app = format!("{APP_2024}[dev-dependencies]\n{DIRECT_CORE}\n");
    let new_app = format!("{old_app}[dev_dependencies]\n[target.'cfg(unix)'.build_dependencies]\n");
    let (repo, base, head) = workspace_commits(root, root, &old_app, &new_app);
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Member), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old, Side::New], "{json}");
    assert!(report.dependency_changes.is_empty(), "{json}");
    let diagnostics: Vec<_> = report.diagnostics.iter().filter(|d| d.code == DiagnosticCode::InvalidField).collect();
    assert_eq!(diagnostics.len(), 2, "{json}");
    for (field, expected) in [
        (&["dev_dependencies"][..], (7, 2)),
        (&["target", "cfg(unix)", "build_dependencies"][..], (8, 21)),
    ] {
        let diagnostic = diagnostics.iter().find(|d| d.field.as_deref().is_some_and(|keys| keys == field)).expect(&json);
        assert_eq!(diagnostic.side, Some(SideOrBoth::New), "{json}");
        assert_eq!(diagnostic.location.as_ref().map(|s| (s.start.line, s.start.column)), Some(expected), "{json}");
    }
}

#[test]
fn legacy_dependency_table_edition_only_edit_uses_known_and_default_editions() {
    let old_app = format!("{APP_2024}[dev_dependencies]\n{DIRECT_CORE}\n").replace("edition = \"2024\"\n", "");
    let new_app = format!("{APP_2024}[dev_dependencies]\n{DIRECT_CORE}\n");
    let (repo, base, head) = workspace_commits(IMPLICIT_ROOT, IMPLICIT_ROOT, &old_app, &new_app);
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Unestablished), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{json}");
    assert!(report.dependency_changes.is_empty(), "{json}");
}

#[test]
fn legacy_dependency_table_rejection_keeps_an_independently_listed_member() {
    let root = "[workspace]\nmembers = [\"app\", \"core\"]\n";
    let old_app = format!("{APP_2024}[dev-dependencies]\n{DIRECT_CORE}\n");
    let new_app = old_app.replace("dev-dependencies", "dev_dependencies");
    let (repo, base, head) = workspace_commits(root, root, &old_app, &new_app);
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Member), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{json}");
    assert!(report.dependency_changes.is_empty(), "{json}");
}

fn assert_legacy_dependency_table_needs_a_known_inherited_edition(new_root: &str) {
    let old_root = "[workspace]\nmembers = [\"app\"]\n[workspace.package]\nedition = \"2021\"\n";
    let app = format!("{APP_2024}[build_dependencies]\n{DIRECT_CORE}\n")
        .replace("edition = \"2024\"", "edition.workspace = true");
    let (repo, base, head) = workspace_commits(old_root, new_root, &app, &app);
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(core_membership(&report, Side::Old), Some(Membership::Member), "{json}");
    assert_eq!(core_membership(&report, Side::New), Some(Membership::Unestablished), "{json}");
    assert_eq!(cargo_edge_sides(&report), vec![Side::Old], "{json}");
    assert!(report.dependency_changes.is_empty(), "{json}");
    assert!(report.limits.iter().any(|limit| {
        limit.code == LimitCode::StructuredComparisonUnavailable
            && limit.analysis == Analysis::Cargo
            && limit.side == Some(SideOrBoth::New)
            && limit.path.as_ref().and_then(|p| p.as_utf8()) == Some("app/Cargo.toml")
            && limit.location.as_ref().map(|s| (s.start.line, s.start.column)) == Some((5, 2))
    }), "{json}");
}

#[test]
fn legacy_dependency_table_missing_inherited_edition_is_uncertain() {
    assert_legacy_dependency_table_needs_a_known_inherited_edition(IMPLICIT_ROOT);
}

#[test]
fn legacy_dependency_table_wrong_type_inherited_edition_is_uncertain() {
    let root = format!("{IMPLICIT_ROOT}[workspace.package]\nedition = 2024\n");
    assert_legacy_dependency_table_needs_a_known_inherited_edition(&root);
}

#[test]
fn legacy_dependency_table_unrecognized_inherited_edition_is_uncertain() {
    let root = format!("{IMPLICIT_ROOT}[workspace.package]\nedition = \"9999\"\n");
    assert_legacy_dependency_table_needs_a_known_inherited_edition(&root);
}
