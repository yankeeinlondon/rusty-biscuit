//! The trial index over the control fixtures: stored declarations, links,
//! aliases, suggestions and selections must give the written answers, both
//! graph directions must agree with today's search, and the Rust body guard
//! must admit exactly the body edit, whose file-only refresh must equal a
//! full rebuild.

use std::collections::{BTreeSet, HashMap};

use super::expected::{self, ExpectedOutcome, KindFilter, Upkeep};
use super::fixtures::{Fixture, RustVariant, python_control, rust_control, rust_ownerless_control};
use super::index::{StoredQuery, TrialIndex};
use super::measure::{FullRefresh, capture_live, refresh_full, same_configuration, same_membership};
use super::model::{self, GuardRefusal};
use crate::cache::SymbolCache;
use crate::change::CachePolicy;
use crate::package::references::trial_targets_many;

struct Built {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    index: TrialIndex,
    refreshed: FullRefresh,
    inventory: crate::package::references::PackageInventory,
    cache: SymbolCache,
}

fn build(fixture: &Fixture) -> Built {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("pkg");
    fixture.write(&root).unwrap();
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let mut index = TrialIndex::open(&db).unwrap();
    let inventory = capture_live(&root).unwrap();
    let scope = index.scope(dir.path(), "package", &inventory.scope.root).unwrap();
    let refreshed = refresh_full(&mut index, scope, &inventory, Some(&cache)).unwrap();
    let root = inventory.scope.root.clone();
    Built { _dir: dir, root, index, refreshed, inventory, cache }
}

fn qualified(built: &Built, id: &str) -> (String, String) {
    built
        .refreshed
        .files
        .iter()
        .find_map(|file| {
            file.declarations.iter().find(|d| d.id.0 == id).map(|d| (file.relative.clone(), d.qualified_name().to_string()))
        })
        .unwrap()
}

fn assert_index_answers(fixture: &Fixture, expected: &ExpectedOutcome) {
    let built = build(fixture);
    let refreshed = &built.refreshed;
    assert_eq!(refreshed.unbound_links, 0, "{}", fixture.name);

    // Declarations and their predicates, as stored.
    let mut declarations: Vec<_> = refreshed
        .files
        .iter()
        .flat_map(|file| {
            file.declarations.iter().map(move |d| {
                (file.relative.clone(), d.span.start_byte, d.qualified_name().to_string(), d.kind(), d.authored_struct, d.span.start.line as usize, d.docblocked, d.commented)
            })
        })
        .collect();
    declarations.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let declarations: Vec<_> = declarations.into_iter().map(|d| (d.0, d.2, d.3, d.4, d.5, d.6, d.7)).collect();
    let wanted: Vec<_> = expected
        .declarations
        .iter()
        .map(|d| (d.path.to_string(), d.qualified_name.to_string(), d.kind, d.authored_struct, d.line, d.docblocked, d.commented))
        .collect();
    assert_eq!(declarations, wanted, "{}: declarations", fixture.name);

    // Links, read back from the database.
    let stored = built.index.stored_links(refreshed.link_claim.capture).unwrap();
    let mut links: Vec<_> = stored
        .iter()
        .map(|(source, owner, target, target_path, kind, tier, _, written, route)| {
            let site = refreshed.links.iter().find(|l| &l.source == source && &l.target == target && &l.written == written).unwrap();
            (
                source.clone(),
                owner.as_ref().map(|owner| qualified(&built, owner).1),
                target_path.clone(),
                qualified(&built, target).1,
                *kind,
                *tier,
                site.line as usize,
                written.clone(),
                route.iter().map(|(kind, path, line)| (*kind, path.clone(), *line as usize)).collect::<Vec<_>>(),
            )
        })
        .collect();
    links.sort();
    let mut wanted: Vec<_> = expected
        .links
        .iter()
        .map(|l| {
            (
                l.source.to_string(),
                l.owner.map(str::to_string),
                l.target_path.to_string(),
                l.target.to_string(),
                l.kind as i64,
                l.tier as i64,
                l.line,
                l.written.to_string(),
                l.route.iter().map(|s| (s.kind as i64, s.path.to_string(), s.line)).collect::<Vec<_>>(),
            )
        })
        .collect();
    wanted.sort();
    assert_eq!(links, wanted, "{}: stored links", fixture.name);
    // Leads stay out of stored links. A file's locals are searched in that
    // file alone, so a lead from another file at a local is not produced.
    let local = |path: &str, name: &str| {
        expected.declarations.iter().any(|d| {
            d.path == path && d.qualified_name == name && matches!(d.kind, crate::shared::SymbolKindV2::Parameter | crate::shared::SymbolKindV2::Variable)
        })
    };
    let leads = expected.leads.iter().filter(|lead| !local(lead.target_path, lead.target) || lead.source == lead.target_path).count();
    assert_eq!(refreshed.coverage.name_only_sites, leads, "{}: name-only leads", fixture.name);

    // Aliases and suggestions.
    let aliases: Vec<_> = refreshed
        .routes
        .names
        .iter()
        .filter(|name| name.alias)
        .map(|name| {
            let route: Vec<_> = name.route.iter().map(|(kind, path, line)| (*kind, path.clone(), *line as usize)).collect();
            (name.spelling.clone(), name.target_relative.clone(), qualified(&built, &name.target).1, route)
        })
        .collect();
    let wanted: Vec<_> = expected
        .aliases
        .iter()
        .map(|a| {
            let route: Vec<_> = a.route.iter().map(|s| (s.kind, s.path.to_string(), s.line)).collect();
            (a.spelling.to_string(), a.target_path.to_string(), a.target.to_string(), route)
        })
        .collect();
    assert_eq!(aliases, wanted, "{}: aliases", fixture.name);
    let suggestions: Vec<_> = refreshed
        .suggestions
        .iter()
        .map(|s| (s.spelling.clone(), s.target_relative.clone(), qualified(&built, &s.target).1))
        .collect();
    let wanted: Vec<_> =
        expected.suggestions.iter().map(|s| (s.spelling.to_string(), s.target_path.to_string(), s.target.to_string())).collect();
    assert_eq!(suggestions, wanted, "{}: suggestions", fixture.name);
    for (module, reason) in &expected.suggestion_limits {
        assert!(refreshed.routes.limits.contains(&(module.to_string(), *reason)), "{}: {:?}", fixture.name, refreshed.routes.limits);
    }
    let admitted = built.inventory.files.iter().map(|file| super::index::path_key(&file.path)).collect();
    let stored: Vec<_> = built
        .index
        .stored_suggestions(refreshed.declarations.capture, &admitted, 5000)
        .unwrap();
    assert_eq!(stored, suggestions, "{}: stored suggestions", fixture.name);
    // A denied file's rows never consume a slot.
    let denied: std::collections::HashSet<Vec<u8>> =
        built.inventory.files.iter().filter(|file| !file.path.ends_with("shapes.rs")).map(|file| super::index::path_key(&file.path)).collect();
    let capped = built.index.stored_suggestions(refreshed.declarations.capture, &denied, 2).unwrap();
    let permitted: Vec<_> = suggestions.iter().filter(|s| s.1 != "src/shapes.rs").take(2).cloned().collect();
    assert_eq!(capped, permitted, "{}: admission before the cap", fixture.name);

    // Selections through the stored query paths.
    for selection in &expected.selections {
        let query = StoredQuery {
            name: selection.name,
            kinds: selection
                .kinds
                .iter()
                .map(|kind| match kind {
                    KindFilter::Kind(kind) => Some(*kind),
                    KindFilter::Struct => None,
                })
                .collect(),
            docblocked: selection.docblocked,
            commented: selection.commented,
            depends_on: selection.depends_on.clone(),
            dependants: selection.dependants.clone(),
        };
        let found: Vec<_> = built
            .index
            .query(refreshed.declarations.capture, Some(refreshed.link_claim.capture), &query)
            .unwrap()
            .into_iter()
            .map(|m| (m.relative, m.qualified_name))
            .collect();
        let wanted: Vec<_> = selection.matches.iter().map(|(p, n)| (p.to_string(), n.to_string())).collect();
        assert_eq!(found, wanted, "{}: {selection:?}", fixture.name);
    }

    // The outgoing direction: every target today's per-file resolution
    // proves is a stored link at the same site, and every stored cross-file
    // call or use is one it proves.
    let paths: Vec<_> = built.inventory.files.iter().map(|file| file.path.clone()).collect();
    let targets = trial_targets_many(&built.inventory, &paths, CachePolicy::Use(&built.cache));
    let mut outgoing = BTreeSet::new();
    for (path, found) in paths.iter().zip(targets) {
        for (span, target) in found {
            outgoing.insert((model::relative(&built.root, path), span.start_byte, target.id.0.clone()));
        }
    }
    let stored: BTreeSet<_> = refreshed.links.iter().map(|link| (link.source.clone(), link.start_byte, link.target.clone())).collect();
    let stored_cross: BTreeSet<_> = refreshed
        .links
        .iter()
        .filter(|link| !link.route.is_empty())
        .map(|link| (link.source.clone(), link.start_byte, link.target.clone()))
        .collect();
    // Per-file resolution also proves impl-header uses bound in their own
    // file, which the search stores as established links without a route.
    assert!(outgoing.is_subset(&stored), "{}: {:?}", fixture.name, outgoing.difference(&stored).collect::<Vec<_>>());
    assert!(stored_cross.is_subset(&outgoing), "{}: {:?}", fixture.name, stored_cross.difference(&outgoing).collect::<Vec<_>>());
}

macro_rules! rust_variant_tests {
    ($($name:ident => $variant:expr,)*) => {
        $(
            #[test]
            fn $name() {
                assert_index_answers(&$variant.fixture(), &expected::rust($variant));
            }
        )*

        /// Every variant has its own index test above.
        #[test]
        fn every_rust_variant_has_an_index_test() {
            let tested = [$($variant),*];
            assert_eq!(tested.len(), RustVariant::ALL.len());
            for variant in RustVariant::ALL {
                assert!(tested.contains(&variant), "{variant:?}");
            }
        }
    };
}

rust_variant_tests! {
    index_answers_rust_control => RustVariant::Control,
    index_answers_rust_span_shift => RustVariant::SpanShift,
    index_answers_rust_body_edit => RustVariant::BodyEdit,
    index_answers_rust_alias_retarget => RustVariant::AliasRetarget,
    index_answers_rust_trait_change => RustVariant::TraitChange,
    index_answers_rust_macro_input => RustVariant::MacroInput,
    index_answers_rust_edition_change => RustVariant::EditionChange,
    index_answers_rust_second_worktree => RustVariant::SecondWorktree,
}

#[test]
fn index_answers_rust_ownerless_control() {
    assert_index_answers(&rust_ownerless_control(), &expected::rust_ownerless());
}

#[test]
fn index_answers_python_control() {
    assert_index_answers(&python_control(), &expected::python());
}

/// The guard admits exactly the variants the expectations mark file-only,
/// and for the body edit a file-only refresh equals a full rebuild: both
/// directions, tiers, routes, site spans and current endpoint spans.
#[test]
fn body_guard_admits_only_the_body_edit_and_its_refresh_equals_a_rebuild() {
    let control = build(&rust_control());
    let control_text = |path: &str| rust_control().text(path).to_string();
    for variant in RustVariant::ALL {
        if matches!(variant, RustVariant::Control | RustVariant::SecondWorktree) {
            continue;
        }
        let fixture = variant.fixture();
        // The edited variant written over a copy of the control's root.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("pkg");
        rust_control().write(&root).unwrap();
        let control_inventory = capture_live(&root).unwrap();
        let control_files = model::analyze(&control_inventory, None).unwrap();
        fixture.write(&root).unwrap();
        let edited = capture_live(&root).unwrap();
        let files = model::analyze(&edited, None).unwrap();
        let changed = fixture.files.iter().zip(&rust_control().files).find(|(a, b)| a.text != b.text).map(|(a, _)| a.path).unwrap();
        let old = control_files.iter().find(|f| f.relative == changed);
        let new = files.iter().find(|f| f.relative == changed);
        let guard = match (old, new) {
            (Some(old), Some(new)) => model::body_guard(
                old,
                new,
                &control_text(changed),
                fixture.text(changed),
                same_membership(&control_inventory, &edited),
                same_configuration(&control_inventory, &edited),
            ),
            // A manifest edit: no source changed.
            _ => {
                assert!(!same_configuration(&control_inventory, &edited), "{variant:?}");
                Err(GuardRefusal::Configuration)
            }
        };
        match expected::rust(variant).upkeep {
            Upkeep::FileOnly { file } => {
                assert_eq!(guard, Ok(()), "{variant:?}");
                assert_eq!(file, changed);
                let control_links = model::links(&control_inventory, &model::seeds(&control_files), None, None).unwrap().0;
                let (full, full_coverage) = model::links(&edited, &model::seeds(&files), None, None).unwrap();
                let only = std::collections::BTreeSet::from([edited.scope.root.join(changed)]);
                let (outgoing, coverage) = model::links(&edited, &model::seeds(&files), None, Some(&only)).unwrap();
                assert_eq!(
                    (&coverage.limited_files, &coverage.inaccessible, coverage.config_limits),
                    (&full_coverage.limited_files, &full_coverage.inaccessible, full_coverage.config_limits),
                    "{variant:?}: package limitations"
                );
                let region_limits = |files: &[model::AnalyzedFile]| files.iter().map(|f| f.limits.clone()).collect::<Vec<_>>();
                assert_eq!(region_limits(&control_files), region_limits(&files), "{variant:?}: region limits");
                assert!(outgoing.iter().all(|link| link.source == changed));
                let updated =
                    model::file_only_update(&control_links, changed, &control_text(changed), fixture.text(changed), outgoing).unwrap();
                assert_eq!(model::normalize(&updated, &files), model::normalize(&full, &files), "{variant:?}");
            }
            Upkeep::PackageRebuild { reason } => assert!(guard.is_err(), "{variant:?} must rebuild: {reason}"),
            Upkeep::None => unreachable!(),
        }
    }
    // The span shift moves only spans; the guard still refuses it (outside
    // every body), as the expectation records.
    drop(control);
}

/// A body edit that adds a macro call or declares an item is refused; so
/// is an edit straddling two callables.
#[test]
fn body_guard_refuses_opaque_and_structural_body_edits() {
    let base = "pub fn a() -> u8 {\n    let x = 1;\n    x\n}\n\npub fn b() -> u8 {\n    2\n}\n";
    let cases = [
        ("pub fn a() -> u8 {\n    let x = 3;\n    x\n}\n\npub fn b() -> u8 {\n    2\n}\n", Ok(())),
        ("pub fn a() -> u8 {\n    let x = m!(1);\n    x\n}\n\npub fn b() -> u8 {\n    2\n}\n", Err(GuardRefusal::OpaqueBody)),
        ("pub fn a() -> u8 {\n    fn inner() {}\n    let x = 1;\n    x\n}\n\npub fn b() -> u8 {\n    2\n}\n", Err(GuardRefusal::Declarations)),
        ("pub fn a() -> u16 {\n    let x = 1;\n    x\n}\n\npub fn b() -> u8 {\n    2\n}\n", Err(GuardRefusal::Declarations)),
        ("pub fn a() -> u8 {\n    let x = 1;\n    x\n}\n\npub fn b() -> u8 {\n    2\n}\n// tail\n", Err(GuardRefusal::OutsideBody)),
    ];
    let analyzed = |text: &str| {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lib.rs");
        std::fs::write(&path, text).unwrap();
        let source = crate::SourceFile::read(&path).unwrap();
        model::analyze_one(dir.path(), &crate::file_identity(&path), &source, None).unwrap()
    };
    let old = analyzed(base);
    for (text, wanted) in cases {
        let mut new = analyzed(text);
        new.relative = old.relative.clone();
        assert_eq!(model::body_guard(&old, &new, base, text, true, true), wanted, "{text}");
    }
    assert_eq!(model::body_guard(&old, &old, base, base, false, true), Err(GuardRefusal::Membership));
    assert_eq!(model::body_guard(&old, &old, base, base, true, false), Err(GuardRefusal::Configuration));
}

/// The same bytes at a second checkout path share every analysis key and
/// fact row, with their own instances.
#[test]
fn a_second_checkout_shares_analyses_and_facts() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let mut index = TrialIndex::open(&db).unwrap();
    let mut keys = Vec::new();
    for name in ["one", "two"] {
        let root = dir.path().join(name).join("pkg");
        RustVariant::SecondWorktree.fixture().write(&root).unwrap();
        let inventory = capture_live(&root).unwrap();
        let scope = index.scope(&dir.path().join(name), "package", &inventory.scope.root).unwrap();
        let refreshed = refresh_full(&mut index, scope, &inventory, Some(&cache)).unwrap();
        keys.push(refreshed.files.iter().map(|file| (file.relative.clone(), file.analysis_key.clone())).collect::<HashMap<_, _>>());
    }
    assert_eq!(keys[0], keys[1]);
    let count = |sql: &str| index.conn.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    let facts = count("SELECT COUNT(*) FROM trial_symbol_fact");
    let instances = count("SELECT COUNT(*) FROM trial_symbol_instance");
    assert_eq!(instances, 2 * facts, "one fact per analysis, one instance per checkout path");
}

/// A superseded claim cannot publish, and cleanup leaves only the live
/// snapshot's rows.
#[test]
fn a_superseded_claim_cannot_publish_and_cleanup_keeps_the_live_snapshot() {
    let built = build(&rust_control());
    let mut index = built.index;
    let scope = built.refreshed.declarations.scope;
    let old = index.claim(scope, super::index::Family::Declarations, None).unwrap();
    let newer = index.claim(scope, super::index::Family::Declarations, None).unwrap();
    assert!(matches!(index.publish(&old, "complete", 0, ""), Err(super::index::PublishError::Superseded)));
    index.stage_files(&newer, &built.refreshed.files).unwrap();
    index.publish(&newer, "complete", 0, "").unwrap();
    // The links capture still pins the old declarations capture: it stays.
    index.cleanup().unwrap();
    let count = |sql: &str| index.conn.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM trial_capture WHERE state = 'superseded'"), 1, "the pinned declarations capture");
    assert!(count("SELECT COUNT(*) FROM trial_reference_site") > 0);
}

