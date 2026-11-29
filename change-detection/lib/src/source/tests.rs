use super::*;
use crate::report::{
    Confidence, DeclarationChangeKind, EndpointType, FacetFlags, LineRange, Origin, Role, SideOrBoth, TargetKind,
    TestChangeKind, TestTarget,
    UnassignedRegion,
};
use crate::side::{BuildScriptModule, PlacementPackage, TargetModule};

const PATH: &str = "src/lib.rs";

fn lib_context() -> RustFileContext {
    RustFileContext {
        package: Some("demo".into()),
        targets: vec![TargetModule {
            package: PlacementPackage { name: Some("demo".into()), ..PlacementPackage::default() },
            kind: TargetKind::Lib, name: "demo".into(), module_path: Some(vec![]), conditional: false, test_only: false,
        }],
        ..RustFileContext::default()
    }
}

struct Run {
    comparison: RustFileComparison,
    limits: Vec<Limit>,
}

impl Run {
    fn decl(&self, name: &str) -> &Declaration {
        let mut found = self.comparison.declarations.iter().filter(|decl| decl.name == name);
        let decl = found.next().unwrap_or_else(|| panic!("no declaration {name}: {:#?}", self.comparison.declarations));
        assert!(found.next().is_none(), "{name} is not unique");
        decl
    }

    fn has_limit(&self, code: LimitCode) -> bool {
        self.limits.iter().any(|limit| limit.code == code)
    }
}

fn compare_with(old: Option<&[u8]>, new: Option<&[u8]>, context: &RustFileContext, cache: &RustCache) -> Run {
    let path = GitPath::from(PATH);
    let side = |side, bytes| RustSide { side, path: &path, bytes, context };
    let mut findings = Findings::default();
    let comparison =
        compare_rust_file(old.map(|b| side(Side::Old, b)), new.map(|b| side(Side::New, b)), cache, &mut findings);
    Run { comparison, limits: findings.limits }
}

fn compare(old: &str, new: &str) -> Run {
    compare_with(Some(old.as_bytes()), Some(new.as_bytes()), &lib_context(), &RustCache::default())
}

fn flags(body: Option<bool>, signature: bool, visibility: bool, attributes: bool, documentation: bool) -> FacetFlags {
    FacetFlags {
        body,
        signature: Some(signature),
        visibility: Some(visibility),
        attributes: Some(attributes),
        documentation: Some(documentation),
    }
}

#[test]
fn source_body_only_change() {
    let run = compare("pub fn a() -> u32 {\n    1\n}\n", "pub fn a() -> u32 {\n    2\n}\n");
    let decl = run.decl("a");
    assert!(run.comparison.analyzed);
    assert_eq!(decl.change, DeclarationChangeKind::Modified);
    assert_eq!(decl.kind, "function");
    assert_eq!(decl.facets, Some(flags(Some(true), false, false, false, false)));
    assert_eq!(decl.other_text_changed, Some(false));
    assert_eq!(decl.possible_interface_change, Some(false));
    assert_eq!(decl.roles, vec![Role::Production]);
    assert_eq!(
        decl.changed_ranges,
        Some(vec![
            LineRange { side: Side::Old, start_line: 2, end_line: 2 },
            LineRange { side: Side::New, start_line: 2, end_line: 2 },
        ])
    );
    assert_eq!(decl.old_path, Some(GitPath::from(PATH)));
    assert_eq!(decl.new_path, Some(GitPath::from(PATH)));
    let span = decl.new_span.expect("new span");
    assert_eq!((span.start.line, span.start.column, span.start.byte), (1, 1, 0));
    assert!(run.comparison.unassigned_ranges.is_empty());
}

#[test]
fn source_signature_change_is_a_possible_interface_change_only_when_visible() {
    let run = compare("pub fn a(x: u32) {}\nfn b(x: u32) {}\n", "pub fn a(x: u64) {}\nfn b(x: u64) {}\n");
    for (name, visible) in [("a", true), ("b", false)] {
        let decl = run.decl(name);
        assert_eq!(decl.facets, Some(flags(Some(false), true, false, false, false)), "{name}");
        assert_eq!(decl.possible_interface_change, Some(visible), "{name}");
    }
}

#[test]
fn source_visibility_change() {
    let run = compare("fn a() {}\n", "pub(crate) fn a() {}\n");
    let decl = run.decl("a");
    assert_eq!(decl.facets, Some(flags(Some(false), false, true, false, false)));
    assert_eq!(decl.possible_interface_change, Some(true));
}

#[test]
fn source_attribute_change() {
    let run = compare("#[inline]\nfn a() {}\n", "#[inline(always)]\nfn a() {}\n");
    let decl = run.decl("a");
    assert_eq!(decl.facets, Some(flags(Some(false), false, false, true, false)));
    assert_eq!(decl.changed_ranges.as_ref().map(Vec::len), Some(2), "the attribute line is inside the declaration");
    assert!(run.comparison.unassigned_ranges.is_empty());
}

#[test]
fn source_documentation_change() {
    let run = compare("/// One.\nfn a() {}\n", "/// Two.\nfn a() {}\n");
    let decl = run.decl("a");
    assert_eq!(decl.facets, Some(flags(Some(false), false, false, false, true)));
    assert_eq!(decl.other_text_changed, Some(false));
    assert!(run.comparison.unassigned_ranges.is_empty());
}

#[test]
fn source_other_text_change() {
    let run = compare("fn a() -> u32 { 1 }\n", "fn a()  ->  u32 { 1 }\n");
    let decl = run.decl("a");
    assert_eq!(decl.change, DeclarationChangeKind::Modified);
    assert_eq!(decl.facets, Some(flags(Some(false), false, false, false, false)));
    assert_eq!(decl.other_text_changed, Some(true));
    assert_eq!(decl.possible_interface_change, Some(false));
}

#[test]
fn source_unchanged_declarations_are_listed_even_when_moved() {
    let run = compare("fn a() {}\nfn b() {}\n", "\n\nfn a() {}\nfn b() { 1; }\n");
    let decl = run.decl("a");
    assert_eq!(decl.change, DeclarationChangeKind::Unchanged);
    assert_eq!(decl.changed_ranges, None);
    assert_eq!(decl.new_span.expect("span").start.line, 3);
    assert_eq!(run.decl("b").change, DeclarationChangeKind::Modified);
}

#[test]
fn source_added_and_removed_declarations() {
    let run = compare("fn a() {}\npub fn b() {}\n", "fn a() {}\npub fn c() {}\n");
    let removed = run.decl("b");
    assert_eq!(removed.change, DeclarationChangeKind::Removed);
    assert_eq!((removed.old_path.is_some(), removed.new_path.is_some()), (true, false));
    assert!(removed.new_span.is_none() && removed.facets.is_none());
    assert_eq!(removed.possible_interface_change, Some(true));
    let added = run.decl("c");
    assert_eq!(added.change, DeclarationChangeKind::Added);
    assert_eq!((added.old_path.is_some(), added.new_path.is_some()), (false, true));
    assert_eq!(run.decl("a").change, DeclarationChangeKind::Unchanged);
}

#[test]
fn source_added_file_lists_every_declaration_as_added() {
    let run = compare_with(None, Some(b"use std::fmt;\nfn a() {}\n"), &lib_context(), &RustCache::default());
    assert_eq!(run.decl("a").change, DeclarationChangeKind::Added);
    assert_eq!(
        run.comparison.unassigned_ranges,
        vec![UnassignedRange { side: Side::New, start_line: 1, end_line: 1, region: UnassignedRegion::OutsideDeclarations }]
    );
}

#[test]
fn source_duplicate_names_stay_unpaired() {
    let source = "struct A;\nimpl A { fn new() {} }\nimpl A { fn new() {} }\n";
    let run = compare(source, &source.replace("fn new() {} }\n", "fn new() { 1; } }\n"));
    let news: Vec<_> = run.comparison.declarations.iter().filter(|decl| decl.name == "A::new").collect();
    assert_eq!(news.len(), 4);
    assert_eq!(news.iter().filter(|d| d.change == DeclarationChangeKind::Removed).count(), 2);
    assert_eq!(news.iter().filter(|d| d.change == DeclarationChangeKind::Added).count(), 2);
    let ambiguous: Vec<_> =
        run.limits.iter().filter(|limit| limit.code == LimitCode::AmbiguousDeclarationMatch).collect();
    assert_eq!(ambiguous.len(), 1);
    assert_eq!(ambiguous[0].side, Some(SideOrBoth::Both));
    assert_eq!(ambiguous[0].origin.as_ref().and_then(|o| o.name.as_deref()), Some("A::new"));
}

#[test]
fn source_changes_outside_declarations_stay_on_the_file() {
    let base = "use std::fmt;\n\nfn a() {}\n";
    let inserted = compare(base, "use std::fmt;\nuse std::io;\n\nfn a() {}\n");
    assert_eq!(
        inserted.comparison.unassigned_ranges,
        vec![UnassignedRange { side: Side::New, start_line: 2, end_line: 2, region: UnassignedRegion::OutsideDeclarations }]
    );
    assert_eq!(inserted.decl("a").change, DeclarationChangeKind::Unchanged);
    let deleted = compare(base, "\nfn a() {}\n");
    assert_eq!(
        deleted.comparison.unassigned_ranges,
        vec![UnassignedRange { side: Side::Old, start_line: 1, end_line: 1, region: UnassignedRegion::OutsideDeclarations }]
    );
}

#[test]
fn source_unassigned_text_is_located_by_byte_not_by_line() {
    // Whitespace the word diff may align between two edited declarations is
    // not a change outside them.
    let adjacent = compare("fn a() {}\nfn b() {}\n", "fn a() { 1; }\nfn c() {}\nfn b() { 2; }\n");
    assert_eq!(adjacent.comparison.unassigned_ranges, vec![]);
    // An inserted blank line is still a change outside every declaration.
    let blank = compare("fn a() {}\nfn b() {}\n", "fn a() {}\n\nfn b() {}\n");
    assert_eq!(
        blank.comparison.unassigned_ranges,
        vec![UnassignedRange { side: Side::New, start_line: 2, end_line: 2, region: UnassignedRegion::OutsideDeclarations }]
    );
    // An inherent `impl` header edit beside an unchanged method is retained
    // without the trait limit.
    let inherent = compare("struct S<T>(T);\nimpl<T> S<T> { fn f() {} }\n", "struct S<T>(T);\nimpl<T: Copy> S<T> { fn f() {} }\n");
    assert_eq!(inherent.decl("S::f").change, DeclarationChangeKind::Unchanged);
    assert_eq!(
        inherent.comparison.unassigned_ranges,
        vec![
            UnassignedRange { side: Side::Old, start_line: 2, end_line: 2, region: UnassignedRegion::OutsideDeclarations },
            UnassignedRange { side: Side::New, start_line: 2, end_line: 2, region: UnassignedRegion::OutsideDeclarations },
        ]
    );
    assert!(!inherent.has_limit(LimitCode::TraitDispatch));
}

#[test]
fn source_recovered_syntax_is_an_unassigned_region() {
    let run = compare("fn a() {}\n", "fn a() {}\nfn b( {\n");
    assert!(run.comparison.analyzed);
    assert!(
        run.comparison
            .unassigned_ranges
            .iter()
            .any(|range| range.side == Side::New && range.region == UnassignedRegion::RecoveredSyntax)
    );
}

const MIXED_OLD: &str = "pub fn add(x: u32) -> u32 {\n    x + 1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn adds() {\n        assert_eq!(add(1), 2);\n    }\n}\n";

#[test]
fn source_mixed_file_keeps_both_roles_and_reports_test_changes() {
    let new = MIXED_OLD.replace("assert_eq!(add(1), 2);", "assert_eq!(add(2), 3);")
        + "\n#[cfg(test)]\nmod more {\n    #[tokio::test]\n    async fn later() {}\n}\n";
    let run = compare(MIXED_OLD, &new);
    assert_eq!(run.decl("add").roles, vec![Role::Production]);
    assert_eq!(run.decl("tests::adds").roles, vec![Role::Test]);
    assert_eq!(run.decl("tests").roles, vec![Role::Test]);
    let tests: Vec<_> = run
        .comparison
        .test_changes
        .iter()
        .map(|test| (test.change, test.module_path.clone(), test.name.as_str(), test.package.as_deref()))
        .collect();
    assert_eq!(
        tests,
        vec![
            (TestChangeKind::Added, Some(vec!["more".to_string()]), "later", Some("demo")),
            (TestChangeKind::Modified, Some(vec!["tests".to_string()]), "adds", Some("demo")),
        ]
    );
    let test = &run.comparison.test_changes[1];
    assert_eq!(test.targets, vec![TestTarget { kind: TargetKind::Lib, name: "demo".into() }]);
    assert_eq!((test.old_path.is_some(), test.new_path.is_some()), (true, true));
    // The `cfg(test)` module guards the changed test.
    assert!(run.has_limit(LimitCode::ConditionalCompilation));
}

#[test]
fn source_test_identities_with_unknown_module_path_or_target() {
    let old = "#[test]\nfn t() {}\n";
    let new = "#[test]\nfn t() { 1; }\n";
    let mut context = RustFileContext {
        package: Some("demo".into()),
        targets: vec![
            TargetModule {
                package: PlacementPackage { name: Some("demo".into()), ..PlacementPackage::default() },
                kind: TargetKind::Test, name: "it".into(), module_path: None, conditional: false, test_only: false,
            },
            TargetModule {
                package: PlacementPackage { name: Some("demo".into()), ..PlacementPackage::default() },
                kind: TargetKind::Lib, name: "demo".into(), module_path: Some(vec!["shared".into()]),
                conditional: false, test_only: false,
            },
        ],
        ..RustFileContext::default()
    };
    let run = compare_with(Some(old.as_bytes()), Some(new.as_bytes()), &context, &RustCache::default());
    let records: Vec<_> =
        run.comparison.test_changes.iter().map(|test| (test.module_path.clone(), test.targets.len())).collect();
    assert_eq!(records.len(), 2, "one record per module path");
    assert!(records.contains(&(None, 1)) && records.contains(&(Some(vec!["shared".to_string()]), 1)));
    assert!(run.has_limit(LimitCode::ModulePathUnknown));
    assert!(!run.has_limit(LimitCode::TargetUnknown));

    context.targets.clear();
    context.package = None;
    let run = compare_with(Some(old.as_bytes()), Some(new.as_bytes()), &context, &RustCache::default());
    let test = &run.comparison.test_changes[0];
    assert!(test.targets.is_empty() && test.module_path.is_none() && test.package.is_none());
    assert!(run.has_limit(LimitCode::TargetUnknown) && run.has_limit(LimitCode::ModulePathUnknown));
}

#[test]
fn source_test_context_marks_every_declaration_test() {
    let mut context = lib_context();
    context.targets[0].test_only = true;
    let run = compare_with(Some(b"fn helper() {}\n"), Some(b"fn helper() { 1; }\n"), &context, &RustCache::default());
    assert_eq!(run.decl("helper").roles, vec![Role::Test]);
    assert!(run.comparison.test_changes.is_empty(), "a helper is not a test");
}

#[test]
fn source_scoped_in_file_reference_is_file_local() {
    let run = compare(
        "fn helper() -> u32 { 1 }\nfn caller() -> u32 { helper() }\n",
        "fn helper() -> u32 { 2 }\nfn caller() -> u32 { helper() }\n",
    );
    let local: Vec<_> = run.comparison.relationships.iter().filter(|r| r.origin == Origin::FileLocal).collect();
    assert_eq!(local.len(), 2, "one per side: {local:#?}");
    for relationship in local {
        assert_eq!(relationship.from.kind_of, EndpointType::Declaration);
        assert_eq!(relationship.from.name.as_deref(), Some("helper"));
        assert_eq!(relationship.to.name.as_deref(), Some("caller"));
        assert_eq!(relationship.to.path, Some(GitPath::from(PATH)));
        let evidence = relationship.evidence.as_ref().expect("evidence");
        assert_eq!(evidence.confidence, Some(Confidence::Scoped));
        assert_eq!(evidence.occurrence.expect("occurrence").start.line, 2);
    }
}

#[test]
fn source_name_only_reference_is_a_candidate() {
    let new = MIXED_OLD.replace("x + 1", "x + 2");
    let run = compare(MIXED_OLD, &new);
    let candidates: Vec<_> =
        run.comparison.relationships.iter().filter(|r| r.origin == Origin::Candidate).collect();
    assert!(!candidates.is_empty());
    assert!(candidates.iter().all(|r| r.to.name.as_deref() == Some("tests::adds")));
    assert!(run.has_limit(LimitCode::NameOnlyReference));
    assert!(run.comparison.test_changes.is_empty(), "the test itself did not change");
}

#[test]
fn source_macro_trait_cfg_generated_and_runtime_limits() {
    let old = "trait T {\n    fn m(&self) {}\n}\n#[cfg(unix)]\nfn gated() {}\nfn logs() {\n    println!(\"a\");\n}\ninclude!(\"gen.rs\");\nfn reads() {}\n";
    let new = "trait T {\n    fn m(&self) { 1; }\n}\n#[cfg(unix)]\nfn gated() { 1; }\nfn logs() {\n    println!(\"b\");\n}\ninclude!(\"gen.rs\");\nfn reads() { let _ = std::env::var(\"X\"); }\n";
    let run = compare(old, new);
    for code in [
        LimitCode::TraitDispatch,
        LimitCode::ConditionalCompilation,
        LimitCode::MacroExpansion,
        LimitCode::GeneratedCode,
        LimitCode::RuntimeInput,
    ] {
        assert!(run.has_limit(code), "{code:?}: {:#?}", run.limits);
    }
    assert!(run.limits.iter().all(|limit| limit.analysis == Analysis::Source && limit.path.is_some()));
    assert!(!run.has_limit(LimitCode::BuildScript));
    assert!(!run.has_limit(LimitCode::CrossFileReference), "nothing changed is visible outside the file");
}

#[test]
fn source_build_script_and_cross_file_limits() {
    let context = RustFileContext {
        build_scripts: [BuildScriptModule { root: true, conditional: false, test_only: false }].into(),
        ..lib_context()
    };
    let run = compare_with(Some(b"pub fn a() {}\n"), Some(b"pub fn a() { 1; }\n"), &context, &RustCache::default());
    let codes: Vec<_> = run.limits.iter().map(|limit| (limit.code, limit.side)).collect();
    assert!(codes.contains(&(LimitCode::BuildScript, Some(SideOrBoth::Both))));
    assert!(codes.contains(&(LimitCode::CrossFileReference, Some(SideOrBoth::Both))));
}

#[test]
fn source_invalid_utf8_side_is_file_level_only() {
    let run = compare_with(Some(b"fn a() {}\n"), Some(b"fn a() { \xff }\n"), &lib_context(), &RustCache::default());
    assert!(!run.comparison.analyzed);
    assert!(run.comparison.declarations.is_empty());
    assert_eq!(run.limits.len(), 1);
    assert_eq!(run.limits[0].code, LimitCode::InvalidUtf8Source);
    assert_eq!(run.limits[0].side, Some(SideOrBoth::New));
    assert_eq!(run.limits[0].path, Some(GitPath::from(PATH)));
}

#[test]
fn source_module_declarations() {
    let source = r#"mod plain;
#[path = "other.rs"]
mod moved;
#[cfg(unix)]
mod gated;
#[cfg_attr(unix, path = "u.rs")]
mod conditional_path;
mod outer {
    mod inner {
        mod leaf;
    }
}
#[path = "dir"]
mod relocated {
    mod child;
}
mod inline_body {}
"#;
    let cache = RustCache::default();
    let modules = cache.module_declarations(source.as_bytes()).expect("parsed");
    use tree_hugger::{RustInlineModule, RustPathAttribute};
    let decl = |name: &str, ancestry: &[(&str, RustPathAttribute)], path: RustPathAttribute, conditional: bool| ModuleDecl {
        name: name.into(),
        inline_ancestry: ancestry.iter().map(|(name, path)| RustInlineModule {
            name: (*name).to_owned(), path: path.clone(),
        }).collect(),
        path,
        conditional,
        test_only: false,
    };
    assert_eq!(
        modules,
        vec![
            decl("plain", &[], RustPathAttribute::Absent, false),
            decl("moved", &[], RustPathAttribute::Literal("other.rs".into()), false),
            decl("gated", &[], RustPathAttribute::Absent, true),
            decl("conditional_path", &[], RustPathAttribute::Unsupported, true),
            decl("leaf", &[("outer", RustPathAttribute::Absent), ("inner", RustPathAttribute::Absent)], RustPathAttribute::Absent, false),
            decl("child", &[("relocated", RustPathAttribute::Literal("dir".into()))], RustPathAttribute::Absent, false),
        ]
    );
    assert_eq!(cache.module_declarations(b"mod a;\xff"), None);
}

#[test]
fn source_report_records_never_carry_source_text() {
    let sentinel = "SENTINEL_SOURCE_TEXT_7f3a";
    let old = format!("/// Doc {sentinel}.\npub fn a() -> &'static str {{\n    // {sentinel}\n    \"{sentinel}\"\n}}\nfn b() {{ a(); }}\n");
    let new = old.replace("\"SENTINEL", "\"X_SENTINEL") + "fn broken( {\n";
    let run = compare(&old, &new);
    assert!(run.comparison.analyzed && !run.comparison.declarations.is_empty());
    assert!(!run.comparison.relationships.is_empty());
    let json = serde_json::to_string(&(
        &run.comparison.declarations,
        &run.comparison.test_changes,
        &run.comparison.unassigned_ranges,
        &run.comparison.relationships,
        &run.limits,
    ))
    .expect("serialize");
    assert!(!json.contains(sentinel), "{json}");
    assert!(!json.contains(NEUTRAL_IDENTITY), "the neutral identity never reaches the report");
}
