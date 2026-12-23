//! Cross-package resolution over captured fixture workspaces.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::package::references::resolver::RouteKind;
use crate::file::source_file::file_identity;
use crate::package::references::inventory::PackageScope;
use crate::package::references::rust::dependencies::inventory_edges;

const ROOT_MANIFEST: &str = r#"[workspace]
members = ["prov", "app", "inherit", "tester", "mid", "top", "other", "fake", "opt", "cond", "named", "via"]

[workspace.dependencies]
prov = { path = "prov" }
"#;

const PROV_LIB: &str = "mod imp;
pub use imp::Thing;

pub fn helper() -> u8 {
    1
}

pub(crate) fn internal() -> u8 {
    2
}

pub fn gone() -> u8 {
    4
}
";

const PROV_IMP: &str = "pub struct Thing;

impl Thing {
    pub fn new() -> Self {
        Thing
    }
}
";

fn manifest(name: &str, rest: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n{rest}")
}

/// Every package of the fixture workspace, as (relative path, text).
fn files() -> Vec<(String, String)> {
    let call = |name: &str, body: &str| format!("pub fn {name}() -> u8 {{\n    {body}\n}}\n");
    vec![
        ("Cargo.toml".into(), ROOT_MANIFEST.into()),
        ("prov/Cargo.toml".into(), manifest("prov", "")),
        ("prov/src/lib.rs".into(), PROV_LIB.into()),
        ("prov/src/imp.rs".into(), PROV_IMP.into()),
        ("app/Cargo.toml".into(), manifest("app", "[dependencies]\np = { path = \"../prov\", package = \"prov\" }\n")),
        (
            "app/src/lib.rs".into(),
            "use p::helper;\n\npub fn run() -> u8 {\n    helper() + p::helper()\n}\n\npub fn make() -> p::Thing {\n    p::Thing::new()\n}\n\npub fn hidden() -> u8 {\n    p::internal()\n}\n\npub fn old() -> u8 {\n    p::gone()\n}\n"
                .into(),
        ),
        ("inherit/Cargo.toml".into(), manifest("inherit", "[dependencies]\nprov = { workspace = true }\n")),
        ("inherit/src/lib.rs".into(), call("go", "prov::helper()")),
        ("tester/Cargo.toml".into(), manifest("tester", "[dev-dependencies]\nprov = { path = \"../prov\" }\n")),
        (
            "tester/src/lib.rs".into(),
            "pub fn shipped() -> u8 {\n    prov::helper()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn unit() {\n        assert_eq!(prov::helper(), 1);\n    }\n}\n".into(),
        ),
        ("tester/tests/it.rs".into(), "#[test]\nfn integration() {\n    assert_eq!(prov::helper(), 1);\n}\n".into()),
        ("mid/Cargo.toml".into(), manifest("mid", "[dependencies]\nprov = { path = \"../prov\" }\n")),
        ("mid/src/lib.rs".into(), "pub use prov::helper;\npub use prov::helper as assist;\n".into()),
        ("top/Cargo.toml".into(), manifest("top", "[dependencies]\nmid = { path = \"../mid\" }\n")),
        ("top/src/lib.rs".into(), call("twice", "mid::helper() + mid::assist()")),
        ("other/Cargo.toml".into(), manifest("other", "")),
        ("other/src/lib.rs".into(), format!("{}{}", call("helper", "3"), call("call", "helper()"))),
        ("fake/Cargo.toml".into(), manifest("fake", "[dependencies]\nprov = \"0.1\"\n")),
        ("fake/src/lib.rs".into(), call("remote", "prov::helper()")),
        ("opt/Cargo.toml".into(), manifest("opt", "[dependencies]\nprov = { path = \"../prov\", optional = true }\n")),
        ("opt/src/lib.rs".into(), call("maybe", "prov::helper()")),
        ("cond/Cargo.toml".into(), manifest("cond", "[target.'cfg(unix)'.dependencies]\nprov = { path = \"../prov\" }\n")),
        ("cond/src/lib.rs".into(), call("unixy", "prov::helper()")),
        ("named/Cargo.toml".into(), manifest("named", "[lib]\nname = \"named_lib\"\npath = \"src/core.rs\"\n")),
        ("named/src/core.rs".into(), call("value", "5")),
        ("via/Cargo.toml".into(), manifest("via", "[dependencies]\nnamed = { path = \"../named\" }\n")),
        ("via/src/lib.rs".into(), call("read", "named_lib::value() + named::value()")),
    ]
}

struct Checkout {
    dir: tempfile::TempDir,
}

/// One captured side of the checkout.
struct Captured {
    inventories: Vec<PackageInventory>,
    edges: DependencyEdges,
}

impl Checkout {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        // Bounds the configuration walk upward.
        std::fs::create_dir(dir.path().join(".git")).expect(".git");
        let checkout = Self { dir };
        for (path, text) in files() {
            checkout.write(&path, &text);
        }
        checkout
    }

    fn root(&self) -> PathBuf {
        file_identity(self.dir.path())
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.dir.path().join(relative);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        std::fs::write(path, text).expect("write");
    }

    fn capture(&self) -> Captured {
        let root = self.root();
        let members = ["prov", "app", "inherit", "tester", "mid", "top", "other", "fake", "opt", "cond", "named", "via"];
        let inventories: Vec<PackageInventory> = members
            .iter()
            .map(|member| {
                let scope = PackageScope::discover(&root.join(member), &root).expect("scope");
                PackageInventory::capture(scope, HashMap::new()).expect("inventory")
            })
            .collect();
        let workspace = root.join("Cargo.toml");
        let bytes = std::fs::read(&workspace).expect("workspace manifest");
        let refs: Vec<&PackageInventory> = inventories.iter().collect();
        let edges = inventory_edges(&root, Some((&workspace, &bytes)), &refs);
        Captured { inventories, edges }
    }

    fn manifest(&self, member: &str) -> PathBuf {
        self.root().join(member).join("Cargo.toml")
    }

    /// The seed for the declaration `name` of `file` in `side`.
    fn seed(&self, side: &Captured, member: &str, file: &str, name: &str) -> CrossPackageSeed {
        let path = self.root().join(member).join(file);
        let inventory = side.inventories.iter().find(|inventory| inventory.files.iter().any(|known| known.path == path)).expect("captured");
        let file = inventory.files.iter().find(|known| known.path == path).expect("file");
        let mut analyses = Analyses::new(CachePolicy::Disabled);
        let record = analyses.get(file).expect("analyzed").symbols.iter().find(|record| record.identity.name == name).expect("record").clone();
        CrossPackageSeed {
            provider: self.manifest(member),
            seed: ReferenceSeed {
                file: path,
                language: ProgrammingLanguage::Rust,
                id: Some(record.id.clone()),
                name: name.to_owned(),
                qualified_name: record.identity.qualified_name.clone(),
                kind: record.kind,
                scope: record.scope,
                container_name: record.identity.container_name.clone(),
            },
            base_id: None,
            export: None,
        }
    }

    /// `tier path#owner [written ...]` per dependent, plus each site's
    /// package hops as `alias>provider-dir`.
    fn render(&self, found: &CrossSeedDependents) -> Vec<String> {
        let root = self.root();
        found
            .dependents
            .iter()
            .map(|dependent| {
                let entry = &dependent.dependent;
                let path = entry.path.strip_prefix(&root).expect("in checkout").to_string_lossy().replace('\\', "/");
                let owner = entry.owner.as_ref().map_or("-", |owner| owner.qualified_name.as_str());
                let sites: Vec<String> = entry
                    .evidence
                    .iter()
                    .zip(&dependent.witnesses)
                    .map(|(site, witness)| {
                        let hops: Vec<String> = witness
                            .hops
                            .iter()
                            .map(|hop| {
                                let provider = hop.provider.parent().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
                                format!("{}>{}", hop.alias, provider.unwrap_or_default())
                            })
                            .collect();
                        let limit = site.limit.map(|limit| format!(" !{limit:?}")).unwrap_or_default();
                        let edge = witness.edge_limit.map(|edge| format!(" ~{edge:?}")).unwrap_or_default();
                        format!("{} via [{}]{limit}{edge}", site.written, hops.join(","))
                    })
                    .collect();
                let dangling = if entry.dangling { " dangling" } else { "" };
                format!("{:?}{dangling} {path}#{owner}: {}", entry.tier, sites.join("; "))
            })
            .collect()
    }
}

fn run(current: &Captured, base: Option<&Captured>, seeds: &[CrossPackageSeed]) -> Vec<CrossSeedDependents> {
    let current_refs: Vec<&PackageInventory> = current.inventories.iter().collect();
    let base_refs: Vec<&PackageInventory> = base.map(|base| base.inventories.iter().collect()).unwrap_or_default();
    let request = CrossPackageRequest {
        current: WorkspaceSide { packages: &current_refs, edges: &current.edges },
        base: base.map(|base| WorkspaceSide { packages: &base_refs, edges: &base.edges }),
        seeds,
        cache: CachePolicy::Disabled,
    };
    cross_package_references(&request)
}

fn in_package<'a>(lines: &'a [String], member: &str) -> Vec<&'a str> {
    lines.iter().map(String::as_str).filter(|line| line.split(' ').any(|word| word.starts_with(&format!("{member}/")))).collect()
}

#[test]
fn consumers_resolve_through_renamed_inherited_and_two_hop_edges() {
    let checkout = Checkout::new();
    let current = checkout.capture();
    let seed = checkout.seed(&current, "prov", "src/lib.rs", "helper");
    let found = run(&current, None, std::slice::from_ref(&seed));
    let lines = checkout.render(&found[0]);

    // A local rename (`p`), an import and a qualified path.
    assert_eq!(in_package(&lines, "app"), ["Resolved app/src/lib.rs#run: helper via [p>prov]; p::helper via [p>prov]"]);
    // `workspace = true` through the workspace's path entry.
    assert_eq!(in_package(&lines, "inherit"), ["Resolved inherit/src/lib.rs#go: prov::helper via [prov>prov]"]);
    // A re-export and a renaming re-export in `mid`, used from `top`.
    assert_eq!(in_package(&lines, "top"), ["Resolved top/src/lib.rs#twice: mid::helper via [mid>mid,prov>prov]; mid::assist via [mid>mid,prov>prov]"]);
    // A re-export statement is a route step, not a dependent.
    assert_eq!(in_package(&lines, "mid"), Vec::<&str>::new(), "{lines:?}");
    let top = found[0].dependents.iter().find(|dependent| dependent.consumer == checkout.manifest("top")).expect("top");
    let routes: Vec<Vec<(RouteKind, u32)>> = top
        .dependent
        .evidence
        .iter()
        .map(|site| site.route.iter().map(|step| (step.kind, step.span.start.line)).collect())
        .collect();
    let mid_lib = checkout.root().join("mid/src/lib.rs");
    assert!(top.dependent.evidence.iter().all(|site| site.route.iter().all(|step| step.path == mid_lib)));
    assert_eq!(routes[0].iter().map(|step| step.0).collect::<Vec<_>>(), [RouteKind::Reexport]);
    assert_eq!(routes[1].iter().map(|step| step.0).collect::<Vec<_>>(), [RouteKind::Reexport]);
    assert_ne!(routes[0][0].1, routes[1][0].1, "each name follows its own re-export");
    assert_eq!(top.witnesses[1].hops[0].pointer, "/dependencies/mid");
    assert_eq!(top.witnesses[1].hops[1].pointer, "/dependencies/prov");
}

#[test]
fn a_dev_dependency_binds_only_from_test_code() {
    let checkout = Checkout::new();
    let current = checkout.capture();
    let seed = checkout.seed(&current, "prov", "src/lib.rs", "helper");
    let lines = checkout.render(&run(&current, None, std::slice::from_ref(&seed))[0]);
    assert_eq!(in_package(&lines, "tester"), [
        "Resolved tester/src/lib.rs#tests::unit: prov::helper via [prov>prov]",
        "Resolved tester/tests/it.rs#integration: prov::helper via [prov>prov]",
    ]);
}

#[test]
fn conditional_edges_are_leads_and_unconnected_spellings_are_absent() {
    let checkout = Checkout::new();
    let current = checkout.capture();
    let seed = checkout.seed(&current, "prov", "src/lib.rs", "helper");
    let found = run(&current, None, std::slice::from_ref(&seed));
    let lines = checkout.render(&found[0]);
    assert_eq!(in_package(&lines, "opt"), ["NameOnly opt/src/lib.rs#maybe: prov::helper via [prov>prov] !ConditionalDeclaration ~Optional"]);
    assert_eq!(in_package(&lines, "cond"), [
        "NameOnly cond/src/lib.rs#unixy: prov::helper via [prov>prov] !ConditionalDeclaration ~TargetConditional",
    ]);
    // A same-named package of its own, and a registry dependency spelled
    // like the provider, have no edge to it.
    assert!(in_package(&lines, "other").is_empty(), "{lines:?}");
    assert!(in_package(&lines, "fake").is_empty(), "{lines:?}");
    let mut kinds: Vec<EdgeLimitKind> = found[0]
        .limits
        .iter()
        .filter_map(|limit| match limit {
            CrossLimit::Edge(edge) => Some(edge.kind),
            _ => None,
        })
        .collect();
    kinds.sort();
    assert_eq!(kinds, [EdgeLimitKind::Optional, EdgeLimitKind::TargetConditional]);
}

#[test]
fn only_public_exports_and_their_public_members_are_proven() {
    let checkout = Checkout::new();
    let current = checkout.capture();
    let internal = checkout.seed(&current, "prov", "src/lib.rs", "internal");
    let thing = checkout.seed(&current, "prov", "src/imp.rs", "Thing");
    let new = checkout.seed(&current, "prov", "src/imp.rs", "new");
    let found = run(&current, None, &[internal, thing, new]);
    assert!(found[0].dependents.is_empty(), "a `pub(crate)` item is not exported: {:?}", checkout.render(&found[0]));
    assert_eq!(in_package(&checkout.render(&found[1]), "app"), ["Resolved app/src/lib.rs#make: p::Thing via [p>prov]; p::Thing via [p>prov]"]);
    assert_eq!(in_package(&checkout.render(&found[2]), "app"), ["Resolved app/src/lib.rs#make: p::Thing::new via [p>prov]"]);
}

#[test]
fn a_changed_library_target_name_is_the_alias() {
    let checkout = Checkout::new();
    let current = checkout.capture();
    let seed = checkout.seed(&current, "named", "src/core.rs", "value");
    let lines = checkout.render(&run(&current, None, std::slice::from_ref(&seed))[0]);
    assert_eq!(lines, ["Resolved via/src/lib.rs#read: named_lib::value via [named_lib>named]"]);
}

#[test]
fn a_removed_export_keeps_only_unrebound_current_uses_as_dangling() {
    let checkout = Checkout::new();
    let base = checkout.capture();
    let mut seed = checkout.seed(&base, "prov", "src/lib.rs", "gone");
    seed.base_id = seed.seed.id.take();
    checkout.write("prov/src/lib.rs", &PROV_LIB.replace("pub fn gone() -> u8 {\n    4\n}\n", ""));
    let current = checkout.capture();
    let lines = checkout.render(&run(&current, Some(&base), std::slice::from_ref(&seed))[0]);
    assert_eq!(lines, ["Resolved dangling app/src/lib.rs#old: p::gone via [p>prov]"]);

    // Rebound to another declaration now: no longer a use of the removed one.
    checkout.write("prov/src/lib.rs", &PROV_LIB.replace("pub fn gone() -> u8 {\n    4\n}\n", "pub use imp::gone;\n"));
    checkout.write("prov/src/imp.rs", &format!("{PROV_IMP}\npub fn gone() -> u8 {{\n    5\n}}\n"));
    let rebound = checkout.capture();
    assert!(run(&rebound, Some(&base), std::slice::from_ref(&seed))[0].dependents.is_empty());
}

const HELPER: &str = "pub fn helper() -> u8 {\n    1\n}\n";

/// The trace of the export `prov::<name>`, whatever it bound.
fn export_seed(checkout: &Checkout, name: &str) -> CrossPackageSeed {
    let manifest = checkout.manifest("prov");
    CrossPackageSeed {
        seed: ReferenceSeed {
            file: manifest.clone(),
            language: ProgrammingLanguage::Rust,
            id: None,
            name: name.to_owned(),
            qualified_name: format!("prov::{name}"),
            kind: crate::shared::SymbolKindV2::Unknown,
            scope: crate::shared::SymbolScope::Item,
            container_name: None,
        },
        provider: manifest,
        base_id: None,
        export: Some(vec![name.to_owned()]),
    }
}

#[test]
fn a_redirected_export_keeps_every_use_that_the_base_led_through_it() {
    let checkout = Checkout::new();
    let base = checkout.capture();
    let mut declaration = checkout.seed(&base, "prov", "src/lib.rs", "helper");
    declaration.base_id = declaration.seed.id.take();
    checkout.write("prov/src/lib.rs", &PROV_LIB.replace(HELPER, "pub use imp::other as helper;\n"));
    checkout.write("prov/src/imp.rs", &format!("{PROV_IMP}\npub fn other() -> u8 {{\n    5\n}}\n"));
    let current = checkout.capture();
    let found = run(&current, Some(&base), &[export_seed(&checkout, "helper"), declaration, export_seed(&checkout, "gone")]);

    let lines = checkout.render(&found[0]);
    assert_eq!(in_package(&lines, "app"), ["Resolved app/src/lib.rs#run: helper via [p>prov]; p::helper via [p>prov]"]);
    assert_eq!(in_package(&lines, "inherit"), ["Resolved inherit/src/lib.rs#go: prov::helper via [prov>prov]"]);
    assert_eq!(in_package(&lines, "top"), ["Resolved top/src/lib.rs#twice: mid::helper via [mid>mid,prov>prov]; mid::assist via [mid>mid,prov>prov]"]);
    assert_eq!(in_package(&lines, "opt"), ["NameOnly opt/src/lib.rs#maybe: prov::helper via [prov>prov] !ConditionalDeclaration ~Optional"]);
    assert!(in_package(&lines, "other").is_empty() && in_package(&lines, "fake").is_empty(), "{lines:?}");

    // The removed declaration itself has no current use: every path that led
    // to it binds something else.
    assert!(found[1].dependents.is_empty(), "{:?}", checkout.render(&found[1]));
    // Another export of the same library has its own uses only.
    assert_eq!(checkout.render(&found[2]), ["Resolved app/src/lib.rs#old: p::gone via [p>prov]"]);
}

#[test]
fn a_removed_export_leaves_its_uses_dangling_through_reexports() {
    let checkout = Checkout::new();
    let base = checkout.capture();
    checkout.write("prov/src/lib.rs", &PROV_LIB.replace(HELPER, "fn helper() -> u8 {\n    1\n}\n"));
    let current = checkout.capture();
    let lines = checkout.render(&run(&current, Some(&base), &[export_seed(&checkout, "helper")])[0]);
    assert_eq!(in_package(&lines, "app"), ["Resolved dangling app/src/lib.rs#run: helper via [p>prov]; p::helper via [p>prov]"]);
    assert_eq!(in_package(&lines, "top"), ["Resolved dangling top/src/lib.rs#twice: mid::helper via [mid>mid,prov>prov]; mid::assist via [mid>mid,prov>prov]"]);
}

#[test]
fn a_redirected_export_is_followed_through_a_renaming_import() {
    let checkout = Checkout::new();
    checkout.write("app/src/lib.rs", "use p::helper as assistant;\n\npub fn run() -> u8 {\n    assistant()\n}\n");
    let base = checkout.capture();
    checkout.write("prov/src/lib.rs", &PROV_LIB.replace(HELPER, "pub use gone as helper;\n"));
    let current = checkout.capture();
    let lines = checkout.render(&run(&current, Some(&base), &[export_seed(&checkout, "helper")])[0]);
    assert_eq!(in_package(&lines, "app"), ["Resolved app/src/lib.rs#run: assistant via [p>prov]"]);
}

/// `map.helper()` cannot be resolved, so it may be a use of a public item of
/// that name, never of a private one.
#[test]
fn an_unresolved_use_is_no_lead_to_an_item_other_packages_cannot_name() {
    let checkout = Checkout::new();
    checkout.write("app/src/lib.rs", "pub fn run(map: &p::Thing) -> u8 {\n    map.helper() + map.internal()\n}\n");
    let current = checkout.capture();
    let public = checkout.seed(&current, "prov", "src/lib.rs", "helper");
    let private = checkout.seed(&current, "prov", "src/lib.rs", "internal");
    let found = run(&current, None, &[public, private]);
    assert_eq!(in_package(&checkout.render(&found[0]), "app").len(), 1, "control: {:?}", checkout.render(&found[0]));
    assert!(found[1].dependents.is_empty(), "{:?}", checkout.render(&found[1]));
}
