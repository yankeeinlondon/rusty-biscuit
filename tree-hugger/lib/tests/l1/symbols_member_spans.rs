//! A field's or enum variant's `declaration_span` covers the whole member
//! (`name: Type`, `Io(std::io::Error)`, `A = 1`) and its `name_span` the name
//! token alone, so an edit to the member's type or payload lands inside its
//! own span (`docs/symbol-records/fields.md#member-spans-fields-and-enum-variants`).

use tree_hugger::{SymbolKindV2, SymbolRecord, TextSpan};

use crate::symbols_fixtures::{Extracted, extract_inline};

/// `(extension, source, kind, name, declaration text, name text)`.
type MemberRow = (&'static str, &'static str, SymbolKindV2, &'static str, &'static str, &'static str);

const RUST: &str = "pub struct S {\n    pub name: String,\n    count: u32,\n}\n\
pub enum E {\n    Io(std::io::Error),\n    A = 1,\n    B { x: i32 },\n    C,\n}\n";
const TYPESCRIPT: &str = "class K {\n  public x: number = 1;\n}\ninterface I {\n  readonly b?: string;\n}\nenum E { A = 1, B }\n";
const JAVA: &str = "class A {\n  private int a, b = 2;\n  @Deprecated\n  String s;\n  enum E { X(1), Y }\n}\n";
const GO: &str = "package p\n\ntype S struct {\n\tA, B int\n\tC string `json:\"c\"`\n}\n";
const C: &str = "struct S { int a, b; char *c; };\nenum E { A = 1, B };\n";
const PYTHON: &str = "class K:\n    x: int = 1\n    y = 2\n";
const CSHARP: &str = "class K {\n  public int a, b;\n  private string s = \"\";\n  public int P { get; set; }\n}\nenum E { A = 1, B }\n";
const SWIFT: &str = "struct S { var a: Int = 1 }\nenum E { case a(Int), b; case c = 3 }\n";

const ROWS: &[MemberRow] = &[
    ("rs", RUST, SymbolKindV2::Field, "name", "pub name: String", "name"),
    ("rs", RUST, SymbolKindV2::Field, "count", "count: u32", "count"),
    ("rs", RUST, SymbolKindV2::EnumVariant, "Io", "Io(std::io::Error)", "Io"),
    ("rs", RUST, SymbolKindV2::EnumVariant, "A", "A = 1", "A"),
    ("rs", RUST, SymbolKindV2::EnumVariant, "B", "B { x: i32 }", "B"),
    ("rs", RUST, SymbolKindV2::Field, "x", "x: i32", "x"),
    ("rs", RUST, SymbolKindV2::EnumVariant, "C", "C", "C"),
    // TypeScript members already had whole spans; they must keep them.
    ("ts", TYPESCRIPT, SymbolKindV2::Property, "x", "public x: number = 1", "x"),
    ("ts", TYPESCRIPT, SymbolKindV2::Property, "b", "readonly b?: string", "b"),
    ("ts", TYPESCRIPT, SymbolKindV2::EnumVariant, "A", "A = 1", "A"),
    ("java", JAVA, SymbolKindV2::Field, "a", "private int a, b = 2;", "a"),
    ("java", JAVA, SymbolKindV2::Field, "b", "private int a, b = 2;", "b"),
    ("java", JAVA, SymbolKindV2::Field, "s", "@Deprecated\n  String s;", "s"),
    ("java", JAVA, SymbolKindV2::EnumVariant, "X", "X(1)", "X"),
    ("go", GO, SymbolKindV2::Field, "A", "A, B int", "A"),
    ("go", GO, SymbolKindV2::Field, "B", "A, B int", "B"),
    ("go", GO, SymbolKindV2::Field, "C", "C string `json:\"c\"`", "C"),
    ("c", C, SymbolKindV2::Field, "a", "int a, b;", "a"),
    ("c", C, SymbolKindV2::Field, "c", "char *c;", "c"),
    ("c", C, SymbolKindV2::EnumVariant, "A", "A = 1", "A"),
    ("py", PYTHON, SymbolKindV2::Field, "x", "x: int = 1", "x"),
    ("py", PYTHON, SymbolKindV2::Field, "y", "y = 2", "y"),
    ("cs", CSHARP, SymbolKindV2::Field, "a", "public int a, b;", "a"),
    ("cs", CSHARP, SymbolKindV2::Field, "s", "private string s = \"\";", "s"),
    ("cs", CSHARP, SymbolKindV2::Property, "P", "public int P { get; set; }", "P"),
    ("cs", CSHARP, SymbolKindV2::EnumVariant, "A", "A = 1", "A"),
    ("swift", SWIFT, SymbolKindV2::Field, "a", "var a: Int = 1", "a"),
    ("swift", SWIFT, SymbolKindV2::EnumVariant, "a", "case a(Int), b;", "a"),
    ("swift", SWIFT, SymbolKindV2::EnumVariant, "c", "case c = 3", "c"),
];

fn text<'a>(source: &'a str, span: &TextSpan) -> &'a str {
    &source[span.start_byte as usize..span.end_byte as usize]
}

fn member<'a>(extracted: &'a Extracted, kind: SymbolKindV2, name: &str) -> &'a SymbolRecord {
    let matches: Vec<&SymbolRecord> = extracted
        .records
        .iter()
        .filter(|record| record.kind == kind && record.identity.name == name)
        .collect();
    assert_eq!(matches.len(), 1, "{}: one {kind:?} `{name}`", extracted.label);
    matches[0]
}

#[test]
fn member_declaration_spans_cover_the_whole_member_and_name_spans_the_name() {
    for &(extension, source, kind, name, declaration, name_text) in ROWS {
        let extracted = extract_inline(source, extension);
        let record = member(&extracted, kind, name);
        let label = format!("{extension} {kind:?} `{name}`");

        assert_eq!(text(source, &record.source.declaration_span), declaration, "{label}: declaration span");
        let name_span = record.source.name_span.as_ref().unwrap_or_else(|| panic!("{label}: a name span"));
        assert_eq!(text(source, name_span), name_text, "{label}: name span");
    }
}

/// A declaration of several names is shared by each of them, which their
/// name spans tell apart.
#[test]
fn names_of_one_member_declaration_share_its_span_with_distinct_name_spans() {
    for (extension, source, [first, second]) in
        [("java", JAVA, ["a", "b"]), ("c", C, ["a", "b"]), ("cs", CSHARP, ["a", "b"]), ("go", GO, ["A", "B"])]
    {
        let extracted = extract_inline(source, extension);
        let first = member(&extracted, SymbolKindV2::Field, first);
        let second = member(&extracted, SymbolKindV2::Field, second);

        assert_eq!(first.source.declaration_span, second.source.declaration_span, "{extension}: one shared span");
        assert!(
            first.source.name_span.as_ref().map(|span| span.start_byte)
                < second.source.name_span.as_ref().map(|span| span.start_byte),
            "{extension}: name spans in written order"
        );
    }
}

/// A struct-like variant's span encloses the spans of the fields it declares.
#[test]
fn rust_struct_variant_span_encloses_its_fields() {
    let extracted = extract_inline(RUST, "rs");
    let variant = member(&extracted, SymbolKindV2::EnumVariant, "B");
    let field = member(&extracted, SymbolKindV2::Field, "x");

    let (outer, inner) = (&variant.source.declaration_span, &field.source.declaration_span);
    assert!(outer.start_byte <= inner.start_byte && inner.end_byte <= outer.end_byte, "{outer:?} encloses {inner:?}");
}
