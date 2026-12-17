use std::collections::BTreeSet;
use std::path::Path;

use super::expected::{self, ExpectedOutcome, ExpectedSelection, KindFilter};
use super::fixtures::{Fixture, RustVariant, python_control, rust_control, rust_ownerless_control};
use super::observe::{Observed, observe};
use super::pin::{OwnerKind, PackageRow, PathClass, PinRequest, pin};
use crate::glob_match;
use crate::shared::SymbolKindV2;

fn observed(fixture: &Fixture) -> Observed {
    let dir = tempfile::tempdir().unwrap();
    fixture.write(dir.path()).unwrap();
    observe(dir.path()).unwrap()
}

/// The parts of `expected` today's extractor and package search produce.
fn assert_matches_today(fixture: &Fixture, expected: &ExpectedOutcome) {
    let observed = observed(fixture);
    let declarations: Vec<_> = observed
        .declarations
        .iter()
        .map(|d| {
            let authored_struct = d.kind == SymbolKindV2::Type && d.keyword.as_deref() == Some("struct");
            (d.path.as_str(), d.qualified_name.as_str(), d.kind, authored_struct, d.line, d.has_docs)
        })
        .collect();
    let wanted: Vec<_> = expected
        .declarations
        .iter()
        .map(|d| (d.path, d.qualified_name, d.kind, d.authored_struct, d.line, d.docblocked))
        .collect();
    assert_eq!(declarations, wanted, "{}: declarations", fixture.name);

    let links: Vec<_> = observed
        .links
        .iter()
        .map(|l| {
            let route: Vec<_> = l.route.iter().map(|(kind, path, line)| (*kind, path.clone(), *line)).collect();
            (l.source.clone(), l.owner.clone(), l.target_path.clone(), l.target.clone(), l.target_kind, l.kind, l.tier, l.line, l.written.clone(), route)
        })
        .collect();
    let wanted: Vec<_> = expected
        .links
        .iter()
        .map(|l| {
            let route: Vec<_> = l.route.iter().map(|step| (step.kind, step.path.to_string(), step.line)).collect();
            (
                l.source.to_string(),
                l.owner.map(str::to_string),
                l.target_path.to_string(),
                l.target.to_string(),
                l.target_kind,
                l.kind,
                l.tier,
                l.line,
                l.written.to_string(),
                route,
            )
        })
        .collect::<Vec<_>>();
    // Observed links are ordered by file, line, spelling, then target.
    let mut wanted = wanted;
    wanted.sort_by(|a, b| (&a.0, a.7, &a.8, &a.2, &a.3, a.4).cmp(&(&b.0, b.7, &b.8, &b.2, &b.3, b.4)));
    assert_eq!(links, wanted, "{}: proven links", fixture.name);

    let leads: Vec<_> = observed
        .name_only
        .iter()
        .map(|l| (l.source.as_str(), l.line, l.written.as_str(), l.target_path.as_str(), l.target.as_str()))
        .collect();
    let wanted: Vec<_> = expected.leads.iter().map(|l| (l.source, l.line, l.written, l.target_path, l.target)).collect();
    assert_eq!(leads, wanted, "{}: name-only leads", fixture.name);

    let limits: Vec<_> =
        observed.limits.iter().map(|l| (l.path.as_str(), l.owner.as_deref(), l.line, l.reasons.clone())).collect();
    let wanted: Vec<_> = expected.limits.iter().map(|l| (l.path, l.owner, l.line, l.reasons.clone())).collect();
    assert_eq!(limits, wanted, "{}: limited regions", fixture.name);
}

#[test]
fn rust_variants_match_todays_declarations_links_and_coverage() {
    for variant in RustVariant::ALL {
        assert_matches_today(&variant.fixture(), &expected::rust(variant));
    }
}

#[test]
fn ownerless_and_python_controls_match_todays_declarations_links_and_coverage() {
    assert_matches_today(&rust_ownerless_control(), &expected::rust_ownerless());
    assert_matches_today(&python_control(), &expected::python());
}

#[test]
fn every_variant_differs_from_the_control_by_one_edit() {
    let control = rust_control();
    for variant in RustVariant::ALL {
        let fixture = variant.fixture();
        let changed: Vec<_> = fixture
            .files
            .iter()
            .zip(&control.files)
            .filter(|(edited, original)| edited.text != original.text)
            .map(|(edited, _)| edited.path)
            .collect();
        let expected_changes = usize::from(!matches!(variant, RustVariant::Control | RustVariant::SecondWorktree));
        assert_eq!(changed.len(), expected_changes, "{variant:?}: {changed:?}");
        if let Some(path) = changed.first() {
            assert!(variant.edit().starts_with(path), "{variant:?} names its file: {}", variant.edit());
        }
    }
}

/// A span shift keeps every ID at the same checkout path; the same bytes
/// at a second checkout path give different IDs (the ID is derived from the
/// file's path) over identical declarations.
#[test]
fn span_shift_keeps_ids_and_a_second_checkout_changes_only_ids() {
    let dir = tempfile::tempdir().unwrap();
    rust_control().write(dir.path()).unwrap();
    let control = observe(dir.path()).unwrap();
    RustVariant::SpanShift.fixture().write(dir.path()).unwrap();
    let shifted = observe(dir.path()).unwrap();
    let ids = |o: &Observed| o.declarations.iter().map(|d| d.id.0.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&control), ids(&shifted));
    let parse = |o: &Observed| o.declarations.iter().find(|d| d.path == "src/alpha.rs" && d.qualified_name == "parse").unwrap().line;
    assert_eq!((parse(&control), parse(&shifted)), (2, 3));

    let second = observed(&RustVariant::SecondWorktree.fixture());
    let locator = |o: &Observed| {
        o.declarations.iter().map(|d| (d.path.clone(), d.qualified_name.clone(), d.kind, d.line)).collect::<Vec<_>>()
    };
    assert_eq!(locator(&control), locator(&second));
    let raw = |o: &Observed| o.declarations.iter().map(|d| d.id.0.clone()).collect::<BTreeSet<_>>();
    assert!(raw(&control).is_disjoint(&raw(&second)), "IDs are derived from the checkout path");
    assert!(expected::rust(RustVariant::SecondWorktree).shares_analyses_with_control);
    assert!(!expected::rust(RustVariant::SecondWorktree).ids_match_control);
}

/// Evaluates `selection` over `observed` as the planned selector contract
/// defines it, with the expectation's aliases and `commented` flags (which
/// no code computes yet).
fn evaluate(selection: &ExpectedSelection, observed: &Observed, expected: &ExpectedOutcome) -> Vec<(String, String)> {
    let select = |pattern: &str| -> BTreeSet<(String, String)> {
        let (path, name) = match pattern.rsplit_once('#') {
            Some((path, name)) => (Some(path), name),
            None => (None, pattern),
        };
        let mut found: BTreeSet<(String, String)> = observed
            .declarations
            .iter()
            .filter(|d| path.is_none_or(|path| glob_match(path, &d.path)) && glob_match(name, &d.qualified_name))
            .map(|d| (d.path.clone(), d.qualified_name.clone()))
            .collect();
        for alias in &expected.aliases {
            if path.is_none_or(|path| glob_match(path, alias.target_path)) && glob_match(name, alias.spelling) {
                found.insert((alias.target_path.to_string(), alias.target.to_string()));
            }
        }
        found
    };
    let flags = |path: &str, name: &str| {
        expected.declarations.iter().find(|d| d.path == path && d.qualified_name == name).unwrap()
    };
    let mut matches = Vec::new();
    let mut seen = BTreeSet::new();
    for d in &observed.declarations {
        let key = (d.path.clone(), d.qualified_name.clone());
        if !select(selection.name).contains(&key) || !seen.insert(key.clone()) {
            continue;
        }
        let authored_struct = d.kind == SymbolKindV2::Type && d.keyword.as_deref() == Some("struct");
        if !selection.kinds.is_empty()
            && !selection.kinds.iter().any(|kind| match kind {
                KindFilter::Kind(kind) => *kind == d.kind,
                KindFilter::Struct => authored_struct,
            })
        {
            continue;
        }
        let expected_flags = flags(&d.path, &d.qualified_name);
        if selection.docblocked.is_some() && selection.docblocked != d.has_docs {
            continue;
        }
        if selection.commented.is_some() && selection.commented != expected_flags.commented {
            continue;
        }
        let owned = |link: &super::observe::ObservedLink| link.owner.as_deref() == Some(d.qualified_name.as_str()) && link.source == d.path;
        if !selection.depends_on.is_empty() {
            let targets: BTreeSet<_> = selection.depends_on.iter().flat_map(|pattern| select(pattern)).collect();
            if !observed.links.iter().any(|link| owned(link) && targets.contains(&(link.target_path.clone(), link.target.clone()))) {
                continue;
            }
        }
        if !selection.dependants.is_empty() {
            let owners: BTreeSet<_> = selection.dependants.iter().flat_map(|pattern| select(pattern)).collect();
            let used = observed.links.iter().any(|link| {
                link.target_path == d.path
                    && link.target == d.qualified_name
                    && link.owner.as_ref().is_some_and(|owner| owners.contains(&(link.source.clone(), owner.clone())))
            });
            if !used {
                continue;
            }
        }
        matches.push(key);
    }
    matches
}

#[test]
fn selections_follow_from_the_observed_graph() {
    let mut cases: Vec<(Fixture, ExpectedOutcome)> =
        RustVariant::ALL.iter().map(|variant| (variant.fixture(), expected::rust(*variant))).collect();
    cases.push((rust_ownerless_control(), expected::rust_ownerless()));
    cases.push((python_control(), expected::python()));
    for (fixture, expected) in cases {
        let observed = observed(&fixture);
        for selection in &expected.selections {
            let wanted: Vec<_> = selection.matches.iter().map(|(p, n)| (p.to_string(), n.to_string())).collect();
            assert_eq!(evaluate(selection, &observed, &expected), wanted, "{}: {selection:?}", fixture.name);
        }
    }
}

/// Every suggestion is a spelling the common selector resolves to exactly
/// its target, in the planned order (public functions, structs and enums
/// first, then by spelling).
#[test]
fn suggestions_identify_one_target_in_ranked_order() {
    let observed = observed(&rust_control());
    let expected = expected::rust(RustVariant::Control);
    for suggestion in &expected.suggestions {
        let selection = ExpectedSelection {
            name: suggestion.spelling,
            kinds: vec![],
            docblocked: None,
            commented: None,
            depends_on: vec![],
            dependants: vec![],
            matches: vec![],
        };
        // A module-qualified exposed spelling is a proven route, not an
        // in-file name: test the in-file remainder.
        let in_file = suggestion.spelling.strip_prefix("shapes::").unwrap_or(suggestion.spelling);
        let selection = ExpectedSelection { name: in_file, ..selection };
        assert_eq!(
            evaluate(&selection, &observed, &expected),
            vec![(suggestion.target_path.to_string(), suggestion.target.to_string())],
            "{}",
            suggestion.spelling
        );
    }
    let preferred = |spelling: &str| {
        let s = expected.suggestions.iter().find(|s| s.spelling == spelling).unwrap();
        let d = expected.declarations.iter().find(|d| d.path == s.target_path && d.qualified_name == s.target).unwrap();
        matches!(d.kind, SymbolKindV2::Function | SymbolKindV2::Enum) || d.authored_struct
    };
    let ranked: Vec<_> = expected.suggestions.iter().map(|s| (!preferred(s.spelling), s.spelling)).collect();
    let mut sorted = ranked.clone();
    sorted.sort();
    assert_eq!(ranked, sorted);
}

fn commit(dir: &Path, entries: &[(&str, u32, &[u8])]) -> String {
    let repo = git2::Repository::init(dir).unwrap();
    let mut index = repo.index().unwrap();
    for (path, mode, bytes) in entries {
        let entry = git2::IndexEntry {
            ctime: git2::IndexTime::new(0, 0),
            mtime: git2::IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: *mode,
            uid: 0,
            gid: 0,
            file_size: bytes.len() as u32,
            id: git2::Oid::zero(),
            flags: 0,
            flags_extended: 0,
            path: path.as_bytes().to_vec(),
        };
        index.add_frombuffer(&entry, bytes).unwrap();
    }
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let signature = git2::Signature::now("trial", "trial@example.com").unwrap();
    repo.commit(Some("HEAD"), &signature, &signature, "pin", &tree, &[]).unwrap().to_string()
}

/// Every class on one pinned tree: owners are the deepest Sniff package,
/// else area, else the checkout; the sample's captured count matches the
/// metadata count; a source-named link is a flagged excluded input.
#[test]
fn pin_classifies_a_pinned_tree_by_deepest_owner() {
    let dir = tempfile::tempdir().unwrap();
    const FILE: u32 = 0o100644;
    let revision = commit(
        dir.path(),
        &[
            (".gitignore", FILE, b"skipped/\n"),
            ("build.rs", FILE, b"fn main() {}\n"),
            ("area/notes.py", FILE, b"x = 1\n"),
            ("area/pkg/Cargo.toml", FILE, b"[package]\nname = \"pkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
            ("area/pkg/src/lib.rs", FILE, b"pub fn kept() {}\n"),
            ("area/pkg/src/readme.txt", FILE, b"text\n"),
            ("area/pkg/src/link.rs", 0o120000, b"lib.rs"),
            ("area/pkg/skipped/gen.rs", FILE, b"fn gen() {}\n"),
            ("area/pkg/tests/fixtures/case.rs", FILE, b"fn case() {}\n"),
            ("area/pkg/nested/package.json", FILE, b"{}\n"),
            ("area/pkg/nested/index.js", FILE, b"x;\n"),
            ("area/pkg/tests/fixtures/inner/Cargo.toml", FILE, b"[package]\nname = \"inner\"\n"),
            ("area/pkg/tests/fixtures/inner/src/lib.rs", FILE, b"fn inner() {}\n"),
        ],
    );
    let report = pin(&PinRequest {
        start: dir.path().to_path_buf(),
        revision: revision.clone(),
        packages: vec![PackageRow { relative: "area/pkg".into(), name: "pkg".into(), area: "area".into() }],
        samples: vec!["area/pkg".into()],
    })
    .unwrap();
    assert_eq!(report.base_commit.as_deref(), Some(revision.as_str()));
    assert_eq!(report.entries, 13);
    let scope = |kind, relative: &str| report.scopes.iter().find(|s| s.kind == kind && s.relative == relative).unwrap();
    let package = &scope(OwnerKind::Package, "area/pkg").counts;
    assert_eq!(package.get(PathClass::Eligible), 1, "{package:?}");
    assert_eq!(package.get(PathClass::Symlink), 1);
    assert_eq!(package.get(PathClass::Ignored), 2, "ignore file and default fixture exclusion");
    assert_eq!(package.get(PathClass::NestedBoundary), 4);
    assert_eq!(package.get(PathClass::Unsupported), 2, "the manifest and readme");
    let area = &scope(OwnerKind::Area, "area").counts;
    assert_eq!((area.get(PathClass::Eligible), area.eligible_by_language.get("python")), (1, Some(&1)));
    let checkout = &scope(OwnerKind::Checkout, "").counts;
    assert_eq!((checkout.get(PathClass::Eligible), checkout.get(PathClass::Unsupported)), (1, 1));
    assert_eq!(report.areas["area"].get(PathClass::Eligible), 2);
    assert_eq!(report.totals.get(PathClass::Eligible), 3);
    let sample = &report.samples[0];
    assert_eq!((sample.analyzed, sample.matches_metadata), (1, true), "{sample:?}");
    assert_eq!(sample.config_files, vec!["Cargo.toml".to_string()]);
    assert!(report.excluded_inputs.iter().any(|input| input.path == "area/pkg/src/link.rs" && input.class == PathClass::Symlink));
    assert!(
        report.excluded_inputs.iter().any(|input| input.path == "area/pkg/nested" && input.class == PathClass::NestedBoundary && input.sources == 1),
        "{:?}",
        report.excluded_inputs
    );
    // A nested package inside a fixture tree is excluded by the default
    // exclusions anyway: not an unseen input.
    assert!(!report.excluded_inputs.iter().any(|input| input.path.contains("fixtures")), "{:?}", report.excluded_inputs);
}

#[test]
fn pin_refuses_a_revision_the_repository_does_not_hold() {
    let dir = tempfile::tempdir().unwrap();
    commit(dir.path(), &[("a.rs", 0o100644, b"fn a() {}\n")]);
    let error = pin(&PinRequest {
        start: dir.path().to_path_buf(),
        revision: "0123456789abcdef0123456789abcdef01234567".into(),
        packages: vec![],
        samples: vec![],
    });
    assert!(error.is_err());
}

