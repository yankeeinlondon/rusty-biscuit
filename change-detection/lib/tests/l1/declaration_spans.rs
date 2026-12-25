//! Whole-declaration spans through the public `analyze` API: an edit to any
//! part of a constant, macro, field, variant or associated item modifies
//! that declaration, an `impl` header edit stays on the file with its
//! uncertainty, and attributes stay attached across ordinary comments.

use change_detection::report::{
    Declaration, DeclarationChangeKind, FacetFlags, LimitCode, Origin, Report, Side, UnassignedRange, UnassignedRegion,
};
use change_detection::Comparison;

use crate::common::{Repo, assert_schema_valid};

const MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const LIB: &str = "src/lib.rs";

/// The schema-validated report of committing `old`, then `new`, as
/// `src/lib.rs`, and its JSON text for failure messages.
pub(crate) fn analyzed(old: &str, new: &str) -> (Report, String) {
    let repo = Repo::new();
    repo.write("Cargo.toml", MANIFEST);
    repo.write(LIB, old);
    let base = repo.commit_all("base");
    repo.write(LIB, new);
    let head = repo.commit_all("head");
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report).to_string();
    (report, json)
}

pub(crate) fn declaration<'a>(report: &'a Report, name: &str) -> &'a Declaration {
    let found: Vec<&Declaration> = report.declarations.iter().filter(|decl| decl.name == name).collect();
    assert_eq!(found.len(), 1, "{name}: {:#?}", report.declarations);
    found[0]
}

pub(crate) fn change(report: &Report, name: &str) -> DeclarationChangeKind {
    declaration(report, name).change
}

pub(crate) fn flags(report: &Report, name: &str) -> FacetFlags {
    declaration(report, name).facets.clone().expect("paired declarations carry facets")
}

pub(crate) fn unassigned(report: &Report) -> Vec<UnassignedRange> {
    report.files.iter().filter_map(|row| row.unassigned_ranges.clone()).flatten().collect()
}

pub(crate) fn outside(side: Side, line: u32) -> UnassignedRange {
    UnassignedRange { side, start_line: line, end_line: line, region: UnassignedRegion::OutsideDeclarations }
}

/// Names of the declarations a limit of `code` originates from.
fn limit_origins(report: &Report, code: LimitCode) -> Vec<String> {
    report
        .limits
        .iter()
        .filter(|limit| limit.code == code)
        .filter_map(|limit| limit.origin.as_ref().and_then(|origin| origin.name.clone()))
        .collect()
}

const CONSTANT: &str = "const F: u8 = 1;\npub fn read() -> u8 { F }\n";

#[test]
fn raw_identifier_unresolved_reference_limit_keeps_written_origin() {
    let old = "fn r#known() { 1; }\nfn unrelated() { 1; }\nfn caller(x: &Missing) { x.known(); }\n";
    let new = old.replace("{ 1; }", "{ 2; }");
    let (report, json) = analyzed(old, &new);
    assert_eq!(limit_origins(&report, LimitCode::UnresolvedReference), ["r#known"], "{json}");
    assert!(report.relationships.is_empty(), "{json}");
}

#[test]
fn raw_identifier_include_macro_preserves_generated_code_limit() {
    let old = "r#include!(\"one.rs\");\nr#include_other!(\"one.rs\");\n";
    let new = old.replace("one.rs", "two.rs");
    let (report, json) = analyzed(old, &new);
    let generated: Vec<_> = report.limits.iter().filter(|limit| limit.code == LimitCode::GeneratedCode)
        .map(|limit| limit.location.map(|span| span.start.line)).collect();
    assert_eq!(generated, [Some(1)], "{json}");
}

#[test]
fn declaration_constant_initializer_type_and_visibility_edits_modify_it() {
    for (edit, signature, visibility) in [("const F: u8 = 2;", true, false), ("const F: u16 = 1;", true, false), ("pub const F: u8 = 1;", false, true)] {
        let (report, json) = analyzed(CONSTANT, &CONSTANT.replace("const F: u8 = 1;", edit));
        assert_eq!(change(&report, "F"), DeclarationChangeKind::Modified, "{edit}: {json}");
        let facets = flags(&report, "F");
        assert_eq!((facets.signature, facets.visibility), (Some(signature), Some(visibility)), "{edit}: {json}");
        assert_eq!(change(&report, "read"), DeclarationChangeKind::Unchanged, "{edit}");
        // The edit belongs to the constant, so nothing is left on the file.
        assert_eq!(unassigned(&report), vec![], "{edit}: {json}");
    }
}

#[test]
fn declaration_changed_constant_reaches_its_readers_and_limits() {
    let old = "pub const F: u32 = 1;\npub fn read() -> u32 { F }\n";
    let (report, json) = analyzed(old, &old.replace("= 1;", "= 2;"));
    assert_eq!(change(&report, "F"), DeclarationChangeKind::Modified, "{json}");
    let readers: Vec<(Side, Option<&str>)> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::FileLocal && rel.from.name.as_deref() == Some("F"))
        .map(|rel| (rel.side, rel.to.name.as_deref()))
        .collect();
    assert_eq!(readers, vec![(Side::Old, Some("read")), (Side::New, Some("read"))], "{json}");
    assert!(report.limits.iter().any(|limit| limit.code == LimitCode::CrossFileReference), "{json}");
}

#[test]
fn declaration_associated_constants_are_compared_whole() {
    let inherent = "pub struct S;\nimpl S { pub const F: u8 = 1; }\n";
    let (report, json) = analyzed(inherent, &inherent.replace("= 1;", "= 2;"));
    assert_eq!(change(&report, "S::F"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(unassigned(&report), vec![], "{json}");

    let trait_default = "pub trait T {\n    const D: u8 = 1;\n}\n";
    let (report, json) = analyzed(trait_default, &trait_default.replace("= 1;", "= 2;"));
    assert_eq!(change(&report, "T::D"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(change(&report, "T"), DeclarationChangeKind::Modified, "{json}");
    let dispatch = limit_origins(&report, LimitCode::TraitDispatch);
    assert!(dispatch.iter().any(|name| name == "T::D") && dispatch.iter().any(|name| name == "T"), "{json}");
}

#[test]
fn declaration_macro_rules_edits_modify_the_macro_with_its_uncertainty() {
    let one_line = "macro_rules! m { () => { 1 } }\n";
    let multiline = "macro_rules! m {\n    () => {\n        1\n    };\n}\n";
    for old in [one_line, multiline] {
        let (report, json) = analyzed(old, &old.replace('1', "2"));
        let decl = declaration(&report, "m");
        assert_eq!((decl.kind.as_str(), decl.change), ("macro", DeclarationChangeKind::Modified), "{json}");
        assert_eq!(limit_origins(&report, LimitCode::MacroExpansion), vec!["m".to_string()], "{json}");
        assert_eq!(unassigned(&report), vec![], "{json}");
    }
}

#[test]
fn declaration_struct_and_union_field_edits_modify_the_field() {
    let old = "pub struct S {\n    a: u8,\n    b: u8,\n}\n";
    let multiline = "pub struct S {\n    a:\n        u8,\n    b: u8,\n}\n";
    for (old, new, signature, visibility) in [
        (old, old.replace("a: u8", "a: u16"), true, false),
        (old, old.replace("a: u8", "pub a: u8"), false, true),
        (multiline, multiline.replace("        u8,", "        u16,"), true, false),
    ] {
        let (report, json) = analyzed(old, &new);
        assert_eq!(change(&report, "S::a"), DeclarationChangeKind::Modified, "{new}: {json}");
        let facets = flags(&report, "S::a");
        assert_eq!((facets.signature, facets.visibility), (Some(signature), Some(visibility)), "{new}: {json}");
        assert_eq!(change(&report, "S::b"), DeclarationChangeKind::Unchanged, "{new}");
        assert_eq!(change(&report, "S"), DeclarationChangeKind::Modified, "{new}");
    }

    let union = "union U {\n    a: u8,\n    b: u8,\n}\n";
    let (report, json) = analyzed(union, &union.replace("a: u8", "a: u16"));
    assert_eq!(change(&report, "U::a"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(change(&report, "U::b"), DeclarationChangeKind::Unchanged, "{json}");
}

#[test]
fn declaration_enum_variant_discriminant_and_payload_edits_modify_the_variant() {
    for (old, new, variant) in [
        ("enum E {\n    A = 1,\n    B = 2,\n}\n", "enum E {\n    A = 3,\n    B = 2,\n}\n", "E::A"),
        ("enum E {\n    A(u8),\n    B(u8),\n}\n", "enum E {\n    A(u16),\n    B(u8),\n}\n", "E::A"),
    ] {
        let (report, json) = analyzed(old, new);
        assert_eq!(change(&report, variant), DeclarationChangeKind::Modified, "{new}: {json}");
        assert_eq!(change(&report, "E::B"), DeclarationChangeKind::Unchanged, "{new}");
        assert_eq!(change(&report, "E"), DeclarationChangeKind::Modified, "{new}");
    }
}

#[test]
fn declaration_impl_header_edit_beside_a_method_stays_on_the_file() {
    let old = "pub struct S;\npub trait A { fn f(); }\npub trait B { fn f(); }\nimpl A for S { fn f() {} }\n";
    let (report, json) = analyzed(old, &old.replace("impl A for S", "impl B for S"));
    // The method's own text is unchanged; the header beside it is not.
    for decl in &report.declarations {
        assert_eq!(decl.change, DeclarationChangeKind::Unchanged, "{}: {json}", decl.name);
    }
    assert_eq!(unassigned(&report), vec![outside(Side::Old, 4), outside(Side::New, 4)], "{json}");
    let header_limits: Vec<(Option<u32>, Option<u32>)> = report
        .limits
        .iter()
        .filter(|limit| limit.code == LimitCode::TraitDispatch)
        .map(|limit| (limit.location.map(|span| span.start.line), limit.location.map(|span| span.start.column)))
        .collect();
    assert_eq!(header_limits, vec![(Some(4), Some(1))], "{json}");
}

#[test]
fn declaration_attribute_attaches_across_an_ordinary_comment() {
    let old = "#[inline]\n// Hot path: keep it inlined.\npub fn f() {}\n";
    let (report, json) = analyzed(old, &old.replace("#[inline]", "#[inline(always)]"));
    let decl = declaration(&report, "f");
    assert_eq!(decl.change, DeclarationChangeKind::Modified, "{json}");
    assert_eq!(decl.facets.as_ref().and_then(|facets| facets.attributes), Some(true), "{json}");
    assert_eq!(decl.new_span.expect("span").start.line, 1, "the span starts at the attribute");
    assert_eq!(unassigned(&report), vec![], "{json}");
}

#[test]
fn declaration_controls_with_full_spans_stay_modified() {
    let old = "pub fn func() -> u8 { 1 }\npub struct S;\nimpl S {\n    pub fn method(&self) -> u8 { 1 }\n}\npub trait T {\n    type Item;\n    fn provided(&self) -> u8 { 1 }\n}\nimpl T for S {\n    type Item = u8;\n}\npub static STATIC: u8 = 1;\npub type Alias = u8;\n";
    let new = old
        .replace("func() -> u8 { 1 }", "func() -> u8 { 2 }")
        .replace("method(&self) -> u8 { 1 }", "method(&self) -> u8 { 2 }")
        .replace("provided(&self) -> u8 { 1 }", "provided(&self) -> u8 { 2 }")
        .replace("type Item = u8;", "type Item = u16;")
        .replace("STATIC: u8 = 1;", "STATIC: u8 = 2;")
        .replace("Alias = u8;", "Alias = u16;");
    let (report, json) = analyzed(old, &new);
    for name in ["func", "S::method", "T::provided", "S::Item", "STATIC", "Alias"] {
        assert_eq!(change(&report, name), DeclarationChangeKind::Modified, "{name}: {json}");
    }
    assert_eq!(unassigned(&report), vec![], "{json}");
}

#[test]
fn declaration_parent_bodies_keep_their_changes_and_children() {
    let old = "pub struct Named {\n    a: u8,\n}\npub union Un {\n    a: u8,\n}\npub enum En {\n    A,\n}\npub trait Tr {\n    fn m(&self);\n}\nmod inner {\n    fn x() {}\n}\npub struct Tuple(u8);\n";
    let new = old
        .replace("pub struct Named {\n    a: u8,\n}", "pub struct Named {\n    a: u8,\n    b: u8,\n}")
        .replace("pub union Un {\n    a: u8,\n}", "pub union Un {\n    a: u8,\n    b: u8,\n}")
        .replace("    A,\n", "    A,\n    B,\n")
        .replace("    fn m(&self);\n", "    fn m(&self);\n    fn n(&self);\n")
        .replace("    fn x() {}\n", "    fn x() {}\n    fn y() {}\n")
        .replace("Tuple(u8)", "Tuple(u16)");
    let (report, json) = analyzed(old, &new);
    for name in ["Named", "Un", "En", "Tr", "inner", "Tuple"] {
        assert_eq!(change(&report, name), DeclarationChangeKind::Modified, "{name}: {json}");
    }
    for name in ["Named::b", "Un::b", "En::B", "Tr::n", "inner::y"] {
        assert_eq!(change(&report, name), DeclarationChangeKind::Added, "{name}: {json}");
    }
    for name in ["Named::a", "Un::a", "En::A", "Tr::m", "inner::x"] {
        assert_eq!(change(&report, name), DeclarationChangeKind::Unchanged, "{name}: {json}");
    }
}

#[test]
fn declaration_changed_use_without_a_declaration_stays_on_the_file() {
    let old = "pub mod a {\n    pub fn b() {}\n    pub fn c() {}\n}\npub use a::b;\n";
    let (report, json) = analyzed(old, &old.replace("pub use a::b;", "pub use a::c;"));
    assert_eq!(unassigned(&report), vec![outside(Side::Old, 5), outside(Side::New, 5)], "{json}");
}
