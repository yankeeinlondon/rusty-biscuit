//! Declaration text comparison through the public `analyze` API: whitespace
//! inside a string or character literal is part of the facet that holds it,
//! and a declaration whose text differs is never reported unchanged because
//! every normalized facet compares equal.

use change_detection::report::{DeclarationChangeKind, FacetFlags, LimitCode, Origin, Side, TestChangeKind};

use crate::declaration_spans::{analyzed, change, declaration, flags, outside, unassigned};

/// `(body, signature, visibility, attributes, documentation)`.
fn facets(flags: FacetFlags) -> Facets {
    (flags.body, flags.signature, flags.visibility, flags.attributes, flags.documentation)
}

fn other(report: &change_detection::report::Report, name: &str) -> Option<bool> {
    declaration(report, name).other_text_changed
}

type Facets = (Option<bool>, Option<bool>, Option<bool>, Option<bool>, Option<bool>);

/// The `old` → `new` edit modifies `name` with exactly `expected` facets and
/// `other_text_changed`. One repository per test, so nextest spreads the
/// cases across cores.
fn assert_facet_case(old: &str, new: &str, name: &str, expected: Facets, expected_other: bool) {
    let (report, json) = analyzed(old, new);
    assert_eq!(change(&report, name), DeclarationChangeKind::Modified, "{new}: {json}");
    assert_eq!(facets(flags(&report, name)), expected, "{new}: {json}");
    assert_eq!(other(&report, name), Some(expected_other), "{new}: {json}");
}

/// A whitespace edit that no normalized facet owns still modifies `name`,
/// flags no facet, and records changed ranges.
fn assert_unowned_whitespace(old: &str, new: &str, name: &str, expected: Facets) {
    let (report, json) = analyzed(old, new);
    assert_eq!(change(&report, name), DeclarationChangeKind::Modified, "{new}: {json}");
    assert_eq!(facets(flags(&report, name)), expected, "{new}: {json}");
    assert_eq!(other(&report, name), Some(true), "{new}: {json}");
    assert!(!declaration(&report, name).changed_ranges.clone().unwrap_or_default().is_empty(), "{new}: {json}");
}

const UNFLAGGED: Facets = (Some(false), Some(false), Some(false), Some(false), Some(false));

const DOC_ATTRIBUTE: &str = "#[doc = \"first\n\nsecond\"]\npub fn f() {}\nfn g() { f() }\n";

#[test]
fn declaration_text_doc_attribute_paragraph_break_is_an_attribute_change() {
    let (report, json) = analyzed(DOC_ATTRIBUTE, &DOC_ATTRIBUTE.replace("first\n\nsecond", "first second"));
    assert_eq!(change(&report, "f"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(facets(flags(&report, "f")), (Some(false), Some(false), Some(false), Some(true), Some(false)), "{json}");
    assert_eq!(other(&report, "f"), Some(false), "{json}");
    let ranges = declaration(&report, "f").changed_ranges.clone().unwrap_or_default();
    assert!(ranges.iter().any(|range| range.side == Side::Old) && ranges.iter().any(|range| range.side == Side::New), "{json}");
    // The change reaches the in-file caller and the visibility limit.
    let callers: Vec<(Side, Option<&str>)> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::FileLocal && rel.from.name.as_deref() == Some("f"))
        .map(|rel| (rel.side, rel.to.name.as_deref()))
        .collect();
    assert_eq!(callers, vec![(Side::Old, Some("g")), (Side::New, Some("g"))], "{json}");
    assert!(report.limits.iter().any(|limit| limit.code == LimitCode::CrossFileReference), "{json}");
    assert_eq!(change(&report, "g"), DeclarationChangeKind::Unchanged, "{json}");
}

#[test]
fn declaration_text_doc_attribute_edit_on_a_test_is_a_test_change() {
    let old = "#[test]\n#[doc = \"first\n\nsecond\"]\nfn checks() {}\n";
    let (report, json) = analyzed(old, &old.replace("first\n\nsecond", "first second"));
    assert_eq!(change(&report, "checks"), DeclarationChangeKind::Modified, "{json}");
    let tests: Vec<(&str, TestChangeKind)> =
        report.test_changes.iter().map(|test| (test.name.as_str(), test.change)).collect();
    assert_eq!(tests, vec![("checks", TestChangeKind::Modified)], "{json}");
}

#[test]
fn declaration_text_raw_string_literal_keeps_its_whitespace() {
    let raw = "#[doc = r#\"a  b\"#]\npub fn f() {}\n";
    let (report, json) = analyzed(raw, &raw.replace("a  b", "a b"));
    assert_eq!(flags(&report, "f").attributes, Some(true), "{json}");
}

#[test]
fn declaration_text_char_literal_keeps_its_whitespace() {
    let character = "pub const C: char = ' ';\n";
    let (report, json) = analyzed(character, &character.replace("' '", "'\t'"));
    assert_eq!(change(&report, "C"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(flags(&report, "C").signature, Some(true), "{json}");
}

#[test]
fn declaration_text_attribute_edit_keeps_its_flag() {
    assert_facet_case(
        "#[allow(dead_code)]\nfn f() {}\n",
        "#[allow(unused)]\nfn f() {}\n",
        "f",
        (Some(false), Some(false), Some(false), Some(true), Some(false)),
        false,
    );
}

#[test]
fn declaration_text_doc_comment_edit_keeps_its_flag() {
    assert_facet_case(
        "/// first\n///\n/// second\npub fn f() {}\n",
        "/// first second\npub fn f() {}\n",
        "f",
        (Some(false), Some(false), Some(false), Some(false), Some(true)),
        false,
    );
}

#[test]
fn declaration_text_body_string_edit_keeps_its_flag() {
    assert_facet_case(
        "pub fn f() -> &'static str { \"a  b\" }\n",
        "pub fn f() -> &'static str { \"a b\" }\n",
        "f",
        (Some(true), Some(false), Some(false), Some(false), Some(false)),
        false,
    );
}

#[test]
fn declaration_text_static_initializer_string_edit_is_a_signature_change() {
    assert_facet_case(
        "pub static S: &str = \"a  b\";\n",
        "pub static S: &str = \"a b\";\n",
        "S",
        (None, Some(true), Some(false), Some(false), Some(false)),
        false,
    );
}

#[test]
fn declaration_text_parameter_type_edit_is_a_signature_change() {
    assert_facet_case(
        "pub fn f(x: u8) {}\n",
        "pub fn f(x: u16) {}\n",
        "f",
        (Some(false), Some(true), Some(false), Some(false), Some(false)),
        false,
    );
}

#[test]
fn declaration_text_visibility_edit_keeps_its_flag_and_marks_an_interface_change() {
    let (report, json) = analyzed("fn f() {}\n", "pub fn f() {}\n");
    assert_eq!(change(&report, "f"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(facets(flags(&report, "f")), (Some(false), Some(false), Some(true), Some(false), Some(false)), "{json}");
    assert_eq!(other(&report, "f"), Some(false), "{json}");
    assert_eq!(declaration(&report, "f").possible_interface_change, Some(true), "{json}");
}

/// Attribute arguments rewrapped: normalized equal, text differs.
#[test]
fn declaration_text_rewrapped_attribute_arguments_still_modify_it() {
    assert_unowned_whitespace("#[allow(dead_code,\n    unused)]\nfn f() {}\n", "#[allow(dead_code, unused)]\nfn f() {}\n", "f", UNFLAGGED);
}

#[test]
fn declaration_text_comment_between_attribute_and_item_still_modifies_it() {
    assert_unowned_whitespace("#[inline]\n// a  b\nfn f() {}\n", "#[inline]\n// a b\nfn f() {}\n", "f", UNFLAGGED);
}

/// Outside the literals of headers holding a lifetime and a quote byte.
#[test]
fn declaration_text_header_whitespace_beside_a_lifetime_still_modifies_it() {
    assert_unowned_whitespace("fn f<'a>(x:  &'a str) {}\n", "fn f<'a>(x: &'a str) {}\n", "f", UNFLAGGED);
}

#[test]
fn declaration_text_header_whitespace_beside_a_quote_byte_still_modifies_it() {
    assert_unowned_whitespace(
        "const Q: (u8, &str) = (b'\"',  \"x\");\n",
        "const Q: (u8, &str) = (b'\"', \"x\");\n",
        "Q",
        (None, Some(false), Some(false), Some(false), Some(false)),
    );
}

#[test]
fn declaration_text_whitespace_inside_a_macro_string_modifies_the_macro() {
    let old = "macro_rules! m {\n    () => {\n        \"a  b\"\n    };\n}\n";
    let (report, json) = analyzed(old, &old.replace("a  b", "a b"));
    assert_eq!(change(&report, "m"), DeclarationChangeKind::Modified, "{json}");
    assert_eq!(flags(&report, "m").signature, Some(true), "{json}");
}

#[test]
fn declaration_text_whitespace_inside_a_top_level_macro_invocation_stays_on_the_file() {
    let old = "macro_rules! m { ($s:expr) => {}; }\nm!(\"a\n   \nb\");\n";
    let (report, json) = analyzed(old, &old.replace("\n   \n", "\n\n"));
    assert_eq!(change(&report, "m"), DeclarationChangeKind::Unchanged, "{json}");
    assert_eq!(unassigned(&report), vec![outside(Side::Old, 3), outside(Side::New, 3)], "{json}");
}
