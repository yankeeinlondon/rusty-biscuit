use super::*;
use crate::report::{
    DeclaredField as F, DependencyFacts, DependencyScope, DependencyTable, DiagnosticCode as D, LimitCode as L,
    FeatureSelection, LockChangeKind, SourceClass, TargetKind, Tristate,
};
use crate::side::{MemorySnapshot, TargetModule};

const SECRET: &str = "s3cr3t-sentinel-value";

struct Fixture {
    snapshot: MemorySnapshot,
    cargo: CargoSide,
    findings: Findings,
}

fn fixture_on(side: Side, files: &[(&str, &str)]) -> Fixture {
    let mut snapshot = MemorySnapshot::new(side);
    for (path, content) in files {
        snapshot = snapshot.with_file(path, content);
    }
    let mut findings = Findings::default();
    let cargo = CargoSide::read(&snapshot, &ParseCache::new(), &mut findings);
    Fixture {
        snapshot,
        cargo,
        findings,
    }
}

fn fixture(files: &[(&str, &str)]) -> Fixture {
    fixture_on(Side::New, files)
}

impl Fixture {
    fn owner(&self, path: &str) -> Option<Owner> {
        self.cargo.owner_of(path.as_bytes())
    }

    fn membership(&self, path: &str) -> Option<Membership> {
        self.owner(path).map(|owner| owner.membership)
    }

    fn diagnostics(&self, code: D) -> Vec<&crate::report::Diagnostic> {
        self.findings.diagnostics.iter().filter(|diagnostic| diagnostic.code == code).collect()
    }

    fn limits(&self, code: L) -> Vec<&Limit> {
        self.findings.limits.iter().filter(|limit| limit.code == code).collect()
    }

    fn has_limit_at(&self, code: L, path: &str) -> bool {
        self.limits(code).iter().any(|limit| limit.path == Some(GitPath::from(path)))
    }

    fn facts(&self, manifest: &str, alias: &str) -> &DependencyFacts {
        &self
            .cargo
            .resolved
            .iter()
            .find(|resolved| resolved.key.manifest == GitPath::from(manifest) && resolved.key.alias == alias)
            .unwrap_or_else(|| panic!("no declaration {alias} in {manifest}"))
            .facts
    }

    fn context(&self, path: &str) -> (RustFileContext, Findings) {
        let mut findings = Findings::default();
        let context = self.cargo.rust_context_with(&self.snapshot, path.as_bytes(), &fake_modules, &mut findings);
        (context, findings)
    }

    fn assert_no_secret(&self, extra: &str) {
        let text = format!(
            "{}{}{extra}",
            serde_json::to_string(&self.findings.limits).expect("limits"),
            serde_json::to_string(&self.findings.diagnostics).expect("diagnostics"),
        );
        let facts: Vec<_> = self.cargo.resolved.iter().map(|resolved| &resolved.facts).collect();
        let text = text + &serde_json::to_string(&facts).expect("facts");
        assert!(!text.contains(SECRET), "sentinel leaked: {text}");
    }
}

/// Module declarations from a tiny line syntax, so these tests do not
/// depend on the Tree Hugger extraction: `[path=P] [unsupported] [in=A::B]
/// mod NAME;`. A file containing `unparseable` yields `None`.
fn fake_modules(bytes: &[u8]) -> Option<Vec<ModuleDecl>> {
    use tree_hugger::{RustInlineModule, RustPathAttribute};

    let text = std::str::from_utf8(bytes).ok()?;
    if text.contains("unparseable") {
        return None;
    }
    let mut out = Vec::new();
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(name) = tokens.last().and_then(|last| last.strip_suffix(';')) else { continue };
        if tokens.len() < 2 || tokens[tokens.len() - 2] != "mod" {
            continue;
        }
        let mut decl = ModuleDecl {
            name: name.to_owned(),
            inline_ancestry: Vec::new(),
            path: RustPathAttribute::Absent,
            conditional: false,
            test_only: false,
        };
        for option in &tokens[..tokens.len() - 2] {
            if let Some(path) = option.strip_prefix("path=") {
                decl.path = RustPathAttribute::Literal(path.to_owned());
            } else if let Some(ancestry) = option.strip_prefix("in=") {
                decl.inline_ancestry = ancestry.split("::").map(|name| RustInlineModule {
                    name: name.to_owned(), path: RustPathAttribute::Absent,
                }).collect();
            } else if *option == "unsupported" {
                decl.path = RustPathAttribute::Unsupported;
            }
        }
        out.push(decl);
    }
    Some(out)
}

fn targets(context: &RustFileContext) -> Vec<(TargetKind, &str, Option<Vec<&str>>)> {
    context
        .targets
        .iter()
        .map(|target: &TargetModule| {
            (
                target.kind,
                target.name.as_str(),
                target.module_path.as_ref().map(|path| path.iter().map(String::as_str).collect()),
            )
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Workspace membership and ownership

const WORKSPACE: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\", \"tools/x\"]\nexclude = [\"crates/skip\"]\n",
    ),
    ("crates/a/Cargo.toml", "[package]\nname = \"a\"\n"),
    ("crates/a/src/lib.rs", ""),
    ("crates/b/Cargo.toml", "[package]\nname = \"b\"\n[dependencies]\na = { path = \"../a\" }\n"),
    ("crates/skip/Cargo.toml", "[package]\nname = \"skip\"\n"),
    ("crates/skip/src/lib.rs", ""),
    ("crates/notes/readme.md", ""),
    ("tools/x/Cargo.toml", "[package]\nname = \"x\"\n"),
    ("nested/Cargo.toml", "[workspace]\nmembers = [\"inner\"]\n"),
    ("nested/inner/Cargo.toml", "[package]\nname = \"inner\"\n"),
    ("nested/inner/src/x.rs", ""),
    ("loose/Cargo.toml", "[package]\nname = \"loose\"\n"),
    ("README.md", ""),
];

#[test]
fn cargo_workspace_members_exclude_and_nested_roots() {
    let fx = fixture(WORKSPACE);
    let a = fx.owner("crates/a/src/lib.rs").expect("owner");
    assert_eq!(a.package.as_deref(), Some("a"));
    assert_eq!(a.manifest, Some(GitPath::from("crates/a/Cargo.toml")));
    assert_eq!(a.workspace_root, Some(GitPath::from("Cargo.toml")));
    assert_eq!(a.area.as_deref(), Some("crates"));
    assert_eq!(a.membership, Membership::Member);
    assert_eq!(fx.membership("tools/x/Cargo.toml"), Some(Membership::Member));

    let skip = fx.owner("crates/skip/src/lib.rs").expect("excluded owner");
    assert_eq!((skip.membership, skip.workspace_root), (Membership::Excluded, Some(GitPath::from("Cargo.toml"))));

    let inner = fx.owner("nested/inner/src/x.rs").expect("nested owner");
    assert_eq!(inner.membership, Membership::Member);
    assert_eq!(inner.workspace_root, Some(GitPath::from("nested/Cargo.toml")));
    assert_eq!(inner.area.as_deref(), Some("nested"));

    assert_eq!(fx.membership("loose/src/lib.rs"), Some(Membership::Unestablished));
    assert!(fx.has_limit_at(L::MembershipUnestablished, "loose/Cargo.toml"));

    assert_eq!(fx.owner("README.md"), None, "a virtual root owns nothing");
    assert_eq!(fx.owner("nested/notes.md"), None);
    assert!(fx.findings.diagnostics.is_empty(), "{:?}", fx.findings.diagnostics);
}

#[test]
fn cargo_standalone_packages_and_path_dependency_auto_membership() {
    let fx = fixture(&[
        ("tool/Cargo.toml", "[package]\nname = \"tool\"\n"),
        (
            "app/Cargo.toml",
            "[package]\nname = \"app\"\n[workspace]\n[dependencies]\nhelper = { path = \"helper\" }\nfar = { path = \"../far\" }\n",
        ),
        ("app/helper/Cargo.toml", "[package]\nname = \"helper\"\n[dev-dependencies]\ndeep = { path = \"../deep\" }\n"),
        ("app/deep/Cargo.toml", "[package]\nname = \"deep\"\n"),
        ("app/unused/Cargo.toml", "[package]\nname = \"unused\"\n"),
        ("far/Cargo.toml", "[package]\nname = \"far\"\n"),
    ]);
    assert_eq!(fx.membership("tool/src/main.rs"), Some(Membership::Standalone));
    assert_eq!(fx.owner("tool/src/main.rs").and_then(|owner| owner.area), None, "a top-level package has no area");
    assert_eq!(fx.membership("app/src/lib.rs"), Some(Membership::Member));
    assert_eq!(fx.membership("app/helper/src/lib.rs"), Some(Membership::Member));
    assert_eq!(fx.membership("app/deep/src/lib.rs"), Some(Membership::Member), "transitive dev path dependency");
    assert_eq!(fx.membership("app/unused/src/lib.rs"), Some(Membership::Unestablished));
    // Outside the root directory: linked, not a member.
    assert_eq!(fx.membership("far/src/lib.rs"), Some(Membership::Standalone));
    let edges = fx.cargo.dependency_edges();
    assert!(edges.iter().any(|edge| edge.dependent.name == "app" && edge.dependency.name == "far"));
}

#[test]
fn cargo_membership_diagnostics_keep_valid_members() {
    let fx = fixture(&[
        (
            "Cargo.toml",
            "[workspace]\nmembers = [\"ok\", \"missing\", \"none-*\", \"[bad\", 7]\n",
        ),
        ("ok/Cargo.toml", "[package]\nname = \"ok\"\n"),
        ("other/Cargo.toml", "[package]\nname = \"other\"\n"),
    ]);
    assert_eq!(fx.membership("ok/src/lib.rs"), Some(Membership::Member));
    // The member list could not be read whole, so an unlisted package is
    // not known to be outside it.
    assert_eq!(fx.membership("other/src/lib.rs"), Some(Membership::Unestablished));
    let located = |code| {
        let found = fx.diagnostics(code);
        assert_eq!(found.len(), 1, "{code:?}: {:?}", fx.findings.diagnostics);
        assert!(found[0].location.is_some() && found[0].index.is_some());
        found[0].index
    };
    assert_eq!(located(D::MemberMissing), Some(1));
    assert_eq!(located(D::MemberGlobUnmatched), Some(2));
    assert_eq!(located(D::MembershipInvalid), Some(3));
    assert_eq!(located(D::InvalidElement), Some(4));
}

#[test]
fn cargo_membership_whole_field_shapes() {
    for (members, expected) in [
        ("members = \"ok\"", Membership::Unestablished),
        ("members = []", Membership::Unestablished),
        ("", Membership::Unestablished),
        ("members = [\"ok\"]", Membership::Member),
    ] {
        let manifest = format!("[workspace]\n{members}\n");
        let fx = fixture(&[("Cargo.toml", &manifest), ("ok/Cargo.toml", "[package]\nname = \"ok\"\n")]);
        assert_eq!(fx.membership("ok/x.rs"), Some(expected), "{members}");
        assert_eq!(fx.diagnostics(D::InvalidField).len(), usize::from(members == "members = \"ok\""));
    }
    let fx = fixture(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"*\"]\nexclude = [3]\n"),
        ("ok/Cargo.toml", "[package]\nname = \"ok\"\n"),
    ]);
    assert_eq!(fx.membership("ok/x.rs"), Some(Membership::Unestablished), "exclude unknown");
    assert_eq!(fx.diagnostics(D::InvalidElement).len(), 1);
}

#[test]
fn cargo_conflicting_workspace_claims_skip_the_assignment() {
    let fx = fixture(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"nested/inner\", \"nested\"]\n"),
        ("nested/Cargo.toml", "[workspace]\nmembers = [\"inner\"]\n"),
        ("nested/inner/Cargo.toml", "[package]\nname = \"inner\"\n"),
    ]);
    assert_eq!(fx.membership("nested/inner/src/lib.rs"), Some(Membership::Unestablished));
    assert!(fx.has_limit_at(L::OwnershipAmbiguous, "nested/inner/Cargo.toml"));
    let conflicts = fx.diagnostics(D::ConflictingWorkspaceClaims);
    assert_eq!(conflicts.len(), 2, "the member and the nested root: {conflicts:?}");
    assert!(conflicts.iter().all(|diagnostic| diagnostic.path == Some(GitPath::from("Cargo.toml"))));
}

#[test]
fn cargo_duplicate_package_names_in_one_workspace() {
    let fx = fixture(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\", \"c\"]\n"),
        ("a/Cargo.toml", "[package]\nname = \"dup\"\n"),
        ("b/Cargo.toml", "[package]\nname = \"dup\"\n"),
        ("c/Cargo.toml", "[package]\nname = \"c\"\n"),
    ]);
    assert_eq!(fx.diagnostics(D::DuplicatePackage).len(), 2);
    assert_eq!(fx.membership("a/x.rs"), Some(Membership::Unestablished));
    assert_eq!(fx.membership("b/x.rs"), Some(Membership::Unestablished));
    assert_eq!(fx.membership("c/x.rs"), Some(Membership::Member));
}

#[test]
fn cargo_explicit_package_workspace_pointer() {
    let fx = fixture(&[
        ("ws/Cargo.toml", "[workspace]\nmembers = [\"../far/p\"]\n"),
        ("far/p/Cargo.toml", "[package]\nname = \"p\"\nworkspace = \"../../ws\"\n"),
        ("far/q/Cargo.toml", "[package]\nname = \"q\"\nworkspace = \"../nowhere\"\n"),
        ("far/r/Cargo.toml", "[package]\nname = \"r\"\nworkspace = 1\n"),
    ]);
    let p = fx.owner("far/p/src/lib.rs").expect("p");
    assert_eq!((p.membership, p.workspace_root), (Membership::Member, Some(GitPath::from("ws/Cargo.toml"))));
    assert_eq!(fx.membership("far/q/src/lib.rs"), Some(Membership::Unestablished));
    assert_eq!(fx.diagnostics(D::MembershipInvalid).len(), 1);
    assert_eq!(fx.membership("far/r/src/lib.rs"), Some(Membership::Unestablished));
    assert_eq!(fx.diagnostics(D::InvalidField).len(), 1);
}

#[test]
fn cargo_unreadable_workspace_manifest_cannot_establish_ownership() {
    let oversized = format!("[workspace]\n# {}\n", "x".repeat(MAX_ANALYZED_FILE_BYTES as usize));
    for root in [oversized.as_str(), "[workspace]\nmembers = [\"a\"]\nmembers = []\n"] {
        let fx = fixture(&[("Cargo.toml", root), ("a/Cargo.toml", "[package]\nname = \"a\"\n")]);
        assert_eq!(fx.membership("a/src/lib.rs"), Some(Membership::Unestablished));
        assert!(fx.has_limit_at(L::MembershipUnestablished, "Cargo.toml"));
        assert!(fx.has_limit_at(L::MembershipUnestablished, "a/Cargo.toml"));
        let root_owner = fx.owner("Cargo.toml").expect("unknown manifest owner");
        assert_eq!((root_owner.package, root_owner.membership), (None, Membership::Unestablished));
    }
    let fx = fixture(&[("Cargo.toml", &oversized)]);
    assert!(fx.has_limit_at(L::AnalysisLimitReached, "Cargo.toml"));
    let fx = fixture(&[("Cargo.toml", "[workspace]\na = 1\na = 2\n")]);
    let diagnostic = fx.diagnostics(D::DuplicateKey)[0];
    assert_eq!(diagnostic.operation, Analysis::Cargo);
    assert!(diagnostic.location.is_some());
}

#[test]
fn cargo_package_field_shapes() {
    let fx = fixture(&[
        ("a/Cargo.toml", "package = \"x\"\n"),
        ("b/Cargo.toml", "[package]\nname = \"\"\n"),
        ("c/Cargo.toml", "[package]\nname = 3\nversion = []\nedition = { workspace = false }\n"),
        ("d/Cargo.toml", "[package]\nname = \"d\"\nversion = { workspace = true }\nedition = { workspace = true }\n"),
        ("e/Cargo.toml", "[package]\nversion = \"1.0.0\"\n"),
    ]);
    assert_eq!(fx.membership("a/x.rs"), Some(Membership::Unestablished));
    let b = fx.owner("b/x.rs").expect("b");
    assert_eq!((b.package, b.membership), (None, Membership::Standalone));
    assert!(fx.cargo.packages().iter().all(|id| id.name == "d"));
    // `package`, b's name, c's name, version and edition, e's missing name.
    assert_eq!(fx.diagnostics(D::InvalidField).len(), 6, "{:?}", fx.findings.diagnostics);
    // A standalone package cannot inherit its version or edition.
    assert_eq!(fx.limits(L::UnresolvedInheritance).len(), 2);
}

// ---------------------------------------------------------------------------
// Dependency declarations

const INHERIT_ROOT: &str = "[workspace]\nmembers = [\"m\", \"local\"]\n\
    [workspace.package]\nedition = \"2024\"\n\
    [workspace.dependencies]\n\
    serde = { version = \"1\", features = [\"derive\"], default-features = false }\n\
    tokio = \"1.40\"\n\
    local = { path = \"local\" }\n";

#[test]
fn cargo_workspace_inheritance_merges_effective_facts() {
    let member = "[package]\nname = \"m\"\nedition.workspace = true\n[dependencies]\n\
        serde = { workspace = true, features = [\"std\", \"derive\"], optional = true }\n\
        tokio = { workspace = true, default-features = false }\n\
        local.workspace = true\n\
        missing = { workspace = true }\n";
    let fx = fixture(&[
        ("Cargo.toml", INHERIT_ROOT),
        ("m/Cargo.toml", member),
        ("local/Cargo.toml", "[package]\nname = \"local\"\n"),
    ]);
    let serde = fx.facts("m/Cargo.toml", "serde");
    assert_eq!(serde.requirement.as_deref(), Some("1"));
    assert_eq!(serde.features, FeatureSelection::Known(vec!["derive".to_owned(), "std".to_owned()]));
    assert_eq!((serde.optional, serde.default_features), (Tristate::True, Tristate::False));
    assert!(serde.workspace_inherited);
    assert_eq!(serde.declared_fields, vec![F::Optional, F::Features, F::Workspace]);
    assert_eq!(serde.source_class, SourceClass::Registry);

    // Edition 2024 rejects disabling features the workspace enables.
    let tokio = fx.facts("m/Cargo.toml", "tokio");
    assert_eq!(tokio.default_features, Tristate::Unestablished);
    assert_eq!(fx.diagnostics(D::InvalidField).len(), 1);

    let local = fx.facts("m/Cargo.toml", "local");
    assert_eq!(local.source_class, SourceClass::PathInternal);
    assert_eq!(local.locator.as_deref(), Some("local"));
    assert_eq!(local.internal_target.as_ref().map(|target| target.manifest.clone()), Some(GitPath::from("local/Cargo.toml")));

    let missing = fx.facts("m/Cargo.toml", "missing");
    assert_eq!(missing.source_class, SourceClass::Unresolved);
    assert!(fx.has_limit_at(L::UnresolvedInheritance, "m/Cargo.toml"));

    let definition = fx
        .cargo
        .resolved
        .iter()
        .find(|resolved| resolved.key.scope == DependencyScope::WorkspaceDefinition && resolved.key.alias == "serde")
        .expect("workspace definition record");
    assert!(!definition.facts.workspace_inherited);

    let edges = fx.cargo.dependency_edges();
    assert_eq!(edges.len(), 1);
    assert_eq!((edges[0].dependent.name.as_str(), edges[0].dependency.name.as_str()), ("m", "local"));
    assert_eq!(edges[0].conditional.table, Some(DependencyTable::Normal));
}

#[test]
fn cargo_default_features_override_before_2024_is_ignored() {
    let root = INHERIT_ROOT.replace("edition = \"2024\"", "edition = \"2021\"");
    let member = "[package]\nname = \"m\"\nedition.workspace = true\n[dependencies]\n\
        tokio = { workspace = true, default_features = false }\n";
    let fx = fixture(&[("Cargo.toml", &root), ("m/Cargo.toml", member)]);
    assert_eq!(fx.facts("m/Cargo.toml", "tokio").default_features, Tristate::True);
    assert!(fx.diagnostics(D::InvalidField).is_empty());
}

#[test]
fn cargo_dependency_sources_tables_and_shapes() {
    let manifest = format!(
        "[package]\nname = \"app\"\nedition = \"2021\"\n\
        [dependencies]\n\
        plain = \"1.2\"\n\
        renamed = {{ package = \"real\", version = \"2\" }}\n\
        remote = {{ git = \"https://user:{SECRET}@example.com/r.git?token={SECRET}#{SECRET}\", branch = \"main\" }}\n\
        scp = {{ git = \"git@example.com:org/{SECRET}.git\" }}\n\
        indexed = {{ version = \"1\", registry-index = \"file:///{SECRET}\" }}\n\
        outside = {{ path = \"../../outside\" }}\n\
        nowhere = {{ path = \"nothing-here\" }}\n\
        wrong = {{ path = \"../lib\" }}\n\
        bad-optional = {{ version = \"1\", optional = \"yes\" }}\n\
        bad-features = {{ version = \"1\", features = [\"ok\", 1] }}\n\
        all-bad = {{ version = \"1\", features = [1, 2] }}\n\
        empty = {{ version = \"1\", features = [] }}\n\
        number = 5\n\
        [dev-dependencies]\nd = \"1\"\n\
        [dev_dependencies]\nshadowed = \"1\"\n\
        [build_dependencies]\nb = {{ version = \"1\", default_features = false }}\n\
        [target.'cfg(windows)'.dependencies]\nw = \"0.3\"\n"
    );
    let fx = fixture(&[("app/Cargo.toml", &manifest), ("lib/Cargo.toml", "[package]\nname = \"lib\"\n")]);
    let facts = |alias| fx.facts("app/Cargo.toml", alias);

    assert_eq!((facts("plain").requirement.as_deref(), facts("plain").declared_fields.clone()), (Some("1.2"), vec![F::Version]));
    assert_eq!(facts("plain").default_features, Tristate::True);
    assert_eq!(facts("renamed").package, "real");
    assert_eq!(facts("remote").source_class, SourceClass::Git);
    assert_eq!(facts("remote").locator.as_deref(), Some("https://example.com/r.git"));
    assert_eq!((facts("scp").source_class, facts("scp").locator.clone()), (SourceClass::Git, None));
    assert_eq!((facts("indexed").source_class, facts("indexed").locator.clone()), (SourceClass::Registry, None));
    assert_eq!(fx.diagnostics(D::LocatorOmitted).len(), 2);
    assert_eq!(facts("outside").source_class, SourceClass::PathExternal);
    assert!(fx.has_limit_at(L::ExternalDependency, "app/Cargo.toml"));
    assert_eq!(facts("nowhere").source_class, SourceClass::Unresolved);
    assert_eq!(facts("wrong").source_class, SourceClass::Unresolved, "path names another package");
    assert_eq!(fx.limits(L::UnresolvedPathDependency).len(), 2);
    assert_eq!(facts("bad-optional").optional, Tristate::Unestablished);
    assert_eq!(facts("bad-features").features, FeatureSelection::Unestablished, "a partly valid list is not complete");
    assert_eq!(facts("all-bad").features, FeatureSelection::Unestablished);
    assert!(facts("all-bad").declared_fields.contains(&F::Features));
    assert_eq!(facts("empty").features, FeatureSelection::Known(Vec::new()));
    assert_eq!(facts("number").source_class, SourceClass::Unresolved);
    assert_eq!(fx.diagnostics(D::InvalidElement).len(), 3);
    // optional = "yes" and number = 5.
    assert_eq!(fx.diagnostics(D::InvalidField).len(), 2, "{:?}", fx.findings.diagnostics);

    let resolved = |alias: &str| {
        fx.cargo
            .resolved
            .iter()
            .find(|resolved| resolved.key.alias == alias)
            .unwrap_or_else(|| panic!("{alias}"))
    };
    // Both table spellings: one diagnostic, and the hyphen spelling is read.
    assert_eq!(fx.diagnostics(D::DuplicateKey).len(), 1);
    assert_eq!(resolved("d").key.table, DependencyTable::Dev);
    assert!(!fx.cargo.resolved.iter().any(|resolved| resolved.key.alias == "shadowed"));
    assert_eq!(resolved("b").key.table, DependencyTable::Build);
    assert_eq!(resolved("b").facts.default_features, Tristate::False);
    assert_eq!(resolved("w").key.target.as_deref(), Some("cfg(windows)"));
    assert!(resolved("plain").location.is_some());
    fx.assert_no_secret("");
}

#[test]
fn cargo_compare_manifests_reports_changed_declarations_only() {
    let old = fixture_on(
        Side::Old,
        &[(
            "Cargo.toml",
            "[package]\nname = \"app\"\n[dependencies]\nkeep = \"1\"\nbump = \"1\"\ngone = \"1\"\n[dev_dependencies]\nspelled = \"1\"\n",
        )],
    );
    let new = fixture(&[(
        "Cargo.toml",
        "[package]\nname = \"app\"\n[dev-dependencies]\nspelled = \"1\"\n[dependencies]\nbump = { version = \"2\", optional = true }\nkeep = \"1\"\nfresh = \"1\"\n",
    )]);
    let changes = compare_manifests(&old.cargo, &new.cargo, &mut Findings::default());
    let summary: Vec<_> = changes
        .iter()
        .map(|change| match change {
            DependencyChange::Manifest(record) => (record.alias.as_str(), record.change, record.changed_fields.clone()),
            DependencyChange::Lock(_) => panic!("lock record"),
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("bump", ManifestChangeKind::Modified, Some(vec![ChangedField::Requirement, ChangedField::Optional])),
            ("fresh", ManifestChangeKind::Added, None),
            ("gone", ManifestChangeKind::Removed, None),
        ]
    );
    let DependencyChange::Manifest(gone) = &changes[2] else { unreachable!() };
    assert!(gone.old_location.is_some() && gone.new_location.is_none());
    assert_eq!((gone.old_manifest.clone(), gone.new_manifest.clone()), (Some(GitPath::from("Cargo.toml")), None));
}

#[test]
fn cargo_dependency_edges_survive_cycles() {
    let fx = fixture(&[
        ("Cargo.toml", "[package]\nname = \"root\"\n[workspace]\n[dependencies]\na = { path = \"a\" }\n"),
        ("a/Cargo.toml", "[package]\nname = \"a\"\n[dependencies]\nb = { path = \"../b\" }\n"),
        (
            "b/Cargo.toml",
            "[package]\nname = \"b\"\n[target.'cfg(unix)'.dependencies]\na = { path = \"../a\", optional = true }\n",
        ),
    ]);
    assert_eq!(fx.membership("b/src/lib.rs"), Some(Membership::Member));
    let edges: Vec<_> = fx
        .cargo
        .dependency_edges()
        .into_iter()
        .map(|edge| (edge.dependent.name, edge.dependency.name, edge.conditional))
        .collect();
    assert_eq!(edges.len(), 3);
    let back = edges.iter().find(|(from, to, _)| from == "b" && to == "a").expect("cycle edge");
    assert_eq!(back.2.target.as_deref(), Some("cfg(unix)"));
    assert_eq!(back.2.optional, Some(true));
    let mut names: Vec<_> = fx.cargo.packages().into_iter().map(|id| id.name).collect();
    names.sort();
    assert_eq!(names, ["a", "b", "root"]);
}

#[test]
fn cargo_source_inputs_shapes() {
    let fx = fixture(&[
        (
            "a/Cargo.toml",
            "[package]\nname = \"a\"\n[package.metadata.ci.tests]\nsource-inputs = [\"scripts/x.py\", 4, \"\"]\n",
        ),
        ("b/Cargo.toml", "[package]\nname = \"b\"\n[package.metadata]\nci = \"nope\"\n"),
        ("c/Cargo.toml", "[package]\nname = \"c\"\n[package.metadata.ci.tests]\nsource-inputs = []\n"),
        ("scripts/x.py", "print(1)\n"),
    ]);
    let inputs = fx.cargo.source_inputs();
    assert_eq!(inputs.len(), 1);
    assert_eq!((inputs[0].0.name.as_str(), inputs[0].1.clone()), ("a", GitPath::from("scripts/x.py")));
    assert_eq!(fx.diagnostics(D::InvalidElement).len(), 2);
    assert_eq!(fx.diagnostics(D::InvalidField).len(), 1);
}

// ---------------------------------------------------------------------------
// Targets and modules

const APP: &[(&str, &str)] = &[
    ("Cargo.toml", "[package]\nname = \"my-app\"\nedition = \"2021\"\n"),
    ("build.rs", ""),
    ("src/lib.rs", "mod a;\nmod b;\nmod amb;\npath=gen/x.rs mod x;\nin=outer mod nested;\n"),
    ("src/a.rs", "mod inner;\n"),
    ("src/a/inner.rs", ""),
    ("src/b/mod.rs", "mod c;\n"),
    ("src/b/c.rs", ""),
    ("src/amb.rs", ""),
    ("src/amb/mod.rs", ""),
    ("src/gen/x.rs", "mod y;\n"),
    ("src/gen/y.rs", ""),
    ("src/outer/nested.rs", ""),
    ("src/orphan.rs", ""),
    ("src/main.rs", ""),
    ("src/bin/tool.rs", ""),
    ("src/bin/multi/main.rs", "mod part;\n"),
    ("src/bin/multi/part.rs", ""),
    ("tests/it.rs", "mod common;\n"),
    ("tests/common/mod.rs", ""),
    ("examples/demo.rs", ""),
    ("benches/speed.rs", ""),
];

#[test]
fn cargo_module_walk_from_target_roots() {
    let fx = fixture(APP);
    let lib = |path| {
        let (context, _) = fx.context(path);
        assert_eq!(context.package.as_deref(), Some("my-app"));
        targets(&context).into_iter().map(|(kind, name, module)| (kind, name.to_owned(), module.map(|m| m.join("::")))).collect::<Vec<_>>()
    };
    assert_eq!(lib("src/lib.rs"), vec![(TargetKind::Lib, "my_app".to_owned(), Some(String::new()))]);
    assert_eq!(lib("src/a/inner.rs"), vec![(TargetKind::Lib, "my_app".to_owned(), Some("a::inner".to_owned()))]);
    assert_eq!(lib("src/b/c.rs"), vec![(TargetKind::Lib, "my_app".to_owned(), Some("b::c".to_owned()))]);
    assert_eq!(lib("src/gen/y.rs"), vec![(TargetKind::Lib, "my_app".to_owned(), Some("x::y".to_owned()))]);
    assert_eq!(lib("src/outer/nested.rs"), vec![(TargetKind::Lib, "my_app".to_owned(), Some("outer::nested".to_owned()))]);
    assert_eq!(lib("src/bin/multi/part.rs"), vec![(TargetKind::Bin, "multi".to_owned(), Some("part".to_owned()))]);
    assert_eq!(lib("src/main.rs"), vec![(TargetKind::Bin, "my-app".to_owned(), Some(String::new()))]);
    assert_eq!(lib("benches/speed.rs"), vec![(TargetKind::Bench, "speed".to_owned(), Some(String::new()))]);

    let (common, _) = fx.context("tests/common/mod.rs");
    assert_eq!(targets(&common), vec![(TargetKind::Test, "it", Some(vec!["common"]))]);
    assert!(common.targets.iter().all(TargetModule::is_test));
    let (build, _) = fx.context("build.rs");
    assert!(!build.build_scripts.is_empty() && build.targets.is_empty());

    // `amb` has two candidate files, so a file the walk did not reach may
    // belong to the library at an unknown module path.
    let (orphan, findings) = fx.context("src/orphan.rs");
    assert_eq!(targets(&orphan), vec![(TargetKind::Lib, "my_app", None)]);
    assert!(findings.limits.iter().any(|limit| limit.code == L::ModulePathUnknown && limit.path == Some(GitPath::from("src/orphan.rs"))));
    let (amb, findings) = fx.context("src/amb.rs");
    assert_eq!(targets(&amb), vec![(TargetKind::Lib, "my_app", None)]);
    assert!(!findings.limits.iter().any(|limit| limit.path == Some(GitPath::from("src/lib.rs"))), "walk findings are reported once");
}

#[test]
fn cargo_unknown_module_paths_and_unreachable_files() {
    let fx = fixture(&[
        ("Cargo.toml", "[package]\nname = \"p\"\n"),
        ("src/lib.rs", "unsupported mod weird;\nmod ok;\n"),
        ("src/ok.rs", ""),
        ("src/weird.rs", ""),
        ("src/main.rs", "unparseable"),
    ]);
    let (weird, findings) = fx.context("src/weird.rs");
    let mut kinds: Vec<_> = targets(&weird).into_iter().map(|(kind, _, module)| (kind, module)).collect();
    kinds.sort();
    assert_eq!(kinds, vec![(TargetKind::Lib, None), (TargetKind::Bin, None)]);
    assert!(findings.limits.iter().any(|limit| limit.code == L::ModulePathUnknown && limit.path == Some(GitPath::from("src/lib.rs"))));
    assert!(findings.limits.iter().any(|limit| limit.code == L::ModulePathUnknown && limit.path == Some(GitPath::from("src/main.rs"))));

    let fx = fixture(&[("Cargo.toml", "[package]\nname = \"p\"\n"), ("src/lib.rs", ""), ("src/dead.rs", "")]);
    let (dead, findings) = fx.context("src/dead.rs");
    assert!(dead.targets.is_empty());
    assert!(findings.limits.iter().any(|limit| limit.code == L::TargetUnknown));
    let (outside, _) = fx.context("elsewhere.rs");
    assert_eq!(outside.package.as_deref(), Some("p"), "the deepest package still owns it");
}

#[test]
fn cargo_circular_module_paths_cut_the_cycle_and_keep_sibling_reuse() {
    // Direct self-cycle: `src/common.rs` aliases itself.
    let self_cycle = fixture(&[
        ("Cargo.toml", "[package]\nname = \"p\"\n"),
        ("src/lib.rs", "mod common;\n"),
        ("src/common.rs", "path=common.rs mod common;\n"),
        ("src/orphan.rs", ""),
    ]);
    let (common, findings) = self_cycle.context("src/common.rs");
    assert_eq!(targets(&common), vec![(TargetKind::Lib, "p", Some(vec!["common"]))]);
    assert!(
        findings
            .limits
            .iter()
            .any(|limit| limit.code == L::ModulePathUnknown && limit.path == Some(GitPath::from("src/common.rs")))
    );
    let (orphan, findings) = self_cycle.context("src/orphan.rs");
    assert_eq!(targets(&orphan), vec![(TargetKind::Lib, "p", None)]);
    assert!(
        findings
            .limits
            .iter()
            .any(|limit| limit.code == L::ModulePathUnknown && limit.path == Some(GitPath::from("src/orphan.rs")))
    );

    // Multi-file cycle: `src/common.rs` <-> `src/support.rs`.
    let mutual = fixture(&[
        ("Cargo.toml", "[package]\nname = \"p\"\n"),
        ("src/lib.rs", "mod common;\n"),
        ("src/common.rs", "path=support.rs mod support;\n"),
        ("src/support.rs", "path=common.rs mod common;\n"),
    ]);
    let (support, findings) = mutual.context("src/support.rs");
    assert_eq!(targets(&support), vec![(TargetKind::Lib, "p", Some(vec!["common", "support"]))]);
    assert!(
        findings
            .limits
            .iter()
            .any(|limit| limit.code == L::ModulePathUnknown && limit.path == Some(GitPath::from("src/support.rs")))
    );

    // Legitimate reuse: two sibling module names backed by the same file with no cycle.
    let reuse = fixture(&[
        ("Cargo.toml", "[package]\nname = \"p\"\n"),
        ("src/lib.rs", "path=common.rs mod first;\npath=common.rs mod second;\n"),
        ("src/common.rs", ""),
    ]);
    let (reused, findings) = reuse.context("src/common.rs");
    assert_eq!(
        targets(&reused),
        vec![
            (TargetKind::Lib, "p", Some(vec!["first"])),
            (TargetKind::Lib, "p", Some(vec!["second"])),
        ]
    );
    assert!(findings.limits.is_empty(), "sibling reuse has no limit: {:?}", findings.limits);
}

#[test]
fn cargo_explicit_targets_and_autodiscovery_flags() {
    let manifest = "example = 1\n[package]\nname = \"p\"\nedition = \"2018\"\nautoexamples = false\nautotests = \"no\"\n\
        [lib]\nname = \"renamed\"\n\
        [[bin]]\nname = \"tool2\"\npath = \"tools/t.rs\"\nrequired-features = [\"x\", 1]\n\
        [[bin]]\nname = \"both\"\n\
        [[test]]\nname = \"missing\"\n\
        [[bench]]\npath = \"benches/b.rs\"\n";
    let fx = fixture(&[
        ("Cargo.toml", manifest),
        ("src/lib.rs", ""),
        ("tools/t.rs", ""),
        ("src/bin/both.rs", ""),
        ("src/bin/both/main.rs", ""),
        ("src/bin/auto.rs", ""),
        ("examples/e.rs", ""),
        ("tests/t.rs", ""),
        ("benches/b.rs", ""),
    ]);
    let all = &fx.cargo.targets[&b"Cargo.toml".to_vec()].targets;
    let names: Vec<_> = all.iter().map(|target| (target.kind, target.name.as_str(), String::from_utf8_lossy(&target.root).into_owned())).collect();
    assert_eq!(
        names,
        vec![
            (TargetKind::Lib, "renamed", "src/lib.rs".to_owned()),
            (TargetKind::Bin, "auto", "src/bin/auto.rs".to_owned()),
            (TargetKind::Bin, "tool2", "tools/t.rs".to_owned()),
        ],
        "only independently established explicit and conventional targets survive"
    );
    assert_eq!(fx.limits(L::TargetUnknown).len(), 5, "two kind-level limits and three unresolved explicit declarations");
    assert_eq!(fx.diagnostics(D::InvalidElement).len(), 1, "required-features element");
    // `autotests` and `example`; an absent bench name is not a shape error.
    assert_eq!(fx.diagnostics(D::InvalidField).len(), 2);

    let (both, findings) = fx.context("src/bin/both/main.rs");
    assert!(targets(&both).is_empty());
    assert!(findings.limits.iter().any(|limit| limit.code == L::TargetUnknown));
}

#[test]
fn cargo_edition_2015_explicit_targets_disable_discovery() {
    let fx = fixture(&[
        ("Cargo.toml", "[package]\nname = \"p\"\n[[bin]]\nname = \"one\"\npath = \"src/one.rs\"\n"),
        ("src/one.rs", ""),
        ("src/bin/auto.rs", ""),
        ("src/main.rs", ""),
    ]);
    let all = &fx.cargo.targets[&b"Cargo.toml".to_vec()].targets;
    assert_eq!(all.iter().map(|target| target.name.as_str()).collect::<Vec<_>>(), ["one"]);
}

// ---------------------------------------------------------------------------
// Lockfiles

fn lock(old: Option<&str>, new: Option<&str>) -> (Vec<crate::report::LockDependencyChange>, Findings) {
    let path = GitPath::from("Cargo.lock");
    let mut findings = Findings::default();
    let changes = compare_lockfile(
        old.map(|text| (&path, text.as_bytes())),
        new.map(|text| (&path, text.as_bytes())),
        &ParseCache::new(),
        &mut findings,
    );
    let records = changes
        .into_iter()
        .map(|change| match change {
            DependencyChange::Lock(record) => record,
            DependencyChange::Manifest(_) => panic!("manifest record"),
        })
        .collect();
    (records, findings)
}

fn rows(records: &[crate::report::LockDependencyChange]) -> Vec<(&str, LockChangeKind, Option<&str>, Option<&str>)> {
    records
        .iter()
        .map(|record| (record.name.as_str(), record.change, record.old_version.as_deref(), record.new_version.as_deref()))
        .collect()
}

const REG: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn package(name: &str, version: &str, source: Option<&str>) -> String {
    let source = source.map_or_else(String::new, |source| format!("source = \"{source}\"\n"));
    format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}\n")
}

#[test]
fn cargo_lock_version_pairs_and_duplicates() {
    let old = format!(
        "version = 4\n{}{}{}{}",
        package("same", "1.0.0", Some(REG)),
        package("solo", "1.0.0", Some(REG)),
        package("multi", "1.0.0", Some(REG)),
        package("multi", "2.0.0", Some(REG)),
    );
    let new = format!(
        "version = 4\n{}{}{}{}{}",
        package("same", "1.0.0", Some(REG)),
        package("solo", "1.1.0", Some(REG)),
        package("multi", "1.1.0", Some(REG)),
        package("multi", "2.1.0", Some(REG)),
        package("local", "0.1.0", None),
    );
    let (records, findings) = lock(Some(&old), Some(&new));
    assert!(findings.diagnostics.is_empty() && findings.limits.is_empty());
    assert_eq!(
        rows(&records),
        vec![
            ("local", LockChangeKind::Added, None, Some("0.1.0")),
            ("multi", LockChangeKind::Removed, Some("1.0.0"), None),
            ("multi", LockChangeKind::Removed, Some("2.0.0"), None),
            ("multi", LockChangeKind::Added, None, Some("1.1.0")),
            ("multi", LockChangeKind::Added, None, Some("2.1.0")),
            ("solo", LockChangeKind::VersionChanged, Some("1.0.0"), Some("1.1.0")),
        ]
    );
    assert_eq!(records[0].source_class, crate::report::LockSourceClass::Local);
    assert_eq!(records[5].locator.as_deref(), Some(REG));

    // Exact tuples first: one remaining pair per name is a version change.
    let narrowed = new.replace("2.1.0", "2.0.0");
    let (records, _) = lock(Some(&old), Some(&narrowed));
    assert!(rows(&records).contains(&("multi", LockChangeKind::VersionChanged, Some("1.0.0"), Some("1.1.0"))));
}

#[test]
fn cargo_lock_formats_and_shapes() {
    let rows_v = |version: &str| format!("{version}{}", package("a", "1.0.0", Some(REG)));
    for version in ["", "version = 1\n", "version = 2\n", "version = 3\n", "version = 4\n"] {
        let (records, findings) = lock(Some(&rows_v(version)), Some(&rows_v(version).replace("1.0.0", "1.0.1")));
        assert_eq!(records.len(), 1, "{version:?}: {findings:?}");
        assert!(findings.limits.is_empty());
    }
    for version in ["version = 5\n", "version = \"3\"\n"] {
        let (records, findings) = lock(Some(&rows_v("")), Some(&rows_v(version)));
        assert!(records.is_empty());
        assert!(findings.limits.iter().any(|limit| limit.code == L::LockResolutionUnestablished));
        assert_eq!(findings.diagnostics[0].code, D::InvalidField);
    }

    let legacy = format!("[root]\nname = \"app\"\nversion = \"0.1.0\"\n{}[metadata]\n\"checksum a\" = \"x\"\n", package("a", "1.0.0", Some(REG)));
    let (records, findings) = lock(None, Some(&legacy));
    assert_eq!(rows(&records), vec![("a", LockChangeKind::Added, None, Some("1.0.0")), ("app", LockChangeKind::Added, None, Some("0.1.0"))]);
    assert!(findings.diagnostics.is_empty());

    let (records, findings) = lock(Some(&rows_v("version = 3\n")), Some("version = 3\npackage = []\n"));
    assert_eq!(rows(&records), vec![("a", LockChangeKind::Removed, Some("1.0.0"), None)]);
    assert!(findings.limits.is_empty());
    let (records, findings) = lock(Some(&rows_v("version = 3\n")), Some("version = 3\n"));
    assert!(records.is_empty());
    assert_eq!(findings.limits[0].code, L::LockResolutionUnestablished);
    let (records, findings) = lock(Some(&rows_v("version = 3\n")), Some("version = 3\npackage = 1\n"));
    assert!(records.is_empty() && findings.limits.len() == 1);

    let mixed = format!("version = 3\n{}[[package]]\nname = \"broken\"\n\n{}", package("a", "1.0.0", Some(REG)), package("a", "1.0.0", Some(REG)));
    let (records, findings) = lock(Some(&rows_v("version = 3\n")), Some(&mixed));
    assert!(records.is_empty(), "the valid sibling is kept and unchanged");
    let codes: Vec<_> = findings.diagnostics.iter().map(|diagnostic| (diagnostic.code, diagnostic.index)).collect();
    assert_eq!(codes, vec![(D::InvalidElement, Some(1)), (D::DuplicatePackage, Some(2))]);
    assert!(findings.diagnostics.iter().all(|diagnostic| diagnostic.location.is_some()));

    let (records, findings) = lock(Some("version = 3\n[[package]]\n"), Some("x = \n"));
    assert!(records.is_empty());
    assert_eq!(findings.diagnostics.last().map(|diagnostic| diagnostic.operation), Some(Analysis::Cargo));
}

#[test]
fn cargo_lock_sources_are_sanitized() {
    let secret_git = format!("git+https://u:{SECRET}@example.com/r?rev={SECRET}#{SECRET}");
    let secret_path = format!("path+file:///home/{SECRET}");
    let new = format!("version = 3\n{}{}", package("g", "1.0.0", Some(&secret_git)), package("p", "1.0.0", Some(&secret_path)));
    let (records, findings) = lock(None, Some(&new));
    assert_eq!(records[0].locator.as_deref(), Some("git+https://example.com/r"));
    assert_eq!(records[0].source_class, crate::report::LockSourceClass::Git);
    assert_eq!((records[1].source_class, records[1].locator.clone()), (crate::report::LockSourceClass::Unresolved, None));
    assert_eq!(findings.diagnostics.iter().filter(|diagnostic| diagnostic.code == D::LocatorOmitted).count(), 1);
    let text = serde_json::to_string(&records).expect("records") + &serde_json::to_string(&findings.diagnostics).expect("diagnostics");
    assert!(!text.contains(SECRET), "{text}");
}
