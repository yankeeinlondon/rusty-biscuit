//! Comparison facts (`Capability::Comparison`) and the historical sources
//! they are read from: which edit moves which fingerprint of which
//! declaration, and which leaves a container untouched.
//!
//! Every source here is built with `SourceFile::from_historical_bytes` under
//! a path that does not exist, as a committed blob is.

use std::path::PathBuf;

use tempfile::TempDir;
use tree_hugger::change::{ComparisonFacts, DeclarationFacts, FileFacts};
use tree_hugger::{Capability, ProgrammingLanguage, SourceFile, SymbolKindV2, SymbolQuery, SymbolScope, TreeHuggerError};

/// An absolute path that is never created.
fn virtual_path(name: &str) -> PathBuf {
    std::env::temp_dir().join("tree-hugger-comparison-never-created").join(name)
}

fn comparison(name: &str, source: &str) -> ComparisonFacts {
    let file = SourceFile::from_historical_bytes(virtual_path(name), source.as_bytes().to_vec(), None, |_| false)
        .expect("historical source");
    let result = file
        .query(&SymbolQuery::new().capabilities([Capability::Comparison]))
        .expect("comparison query");
    assert!(result.completed_capabilities.contains(&Capability::Comparison));
    result.index.comparison.expect("comparison facts under the capability")
}

fn facts(name: &str, source: &str) -> FileFacts {
    match comparison(name, source) {
        ComparisonFacts::Analyzable(facts) => facts,
        ComparisonFacts::Unanalyzable { reason, byte } => panic!("{name}: unanalyzable ({reason} at {byte})"),
    }
}

/// The `ordinal`-th declaration of `kind` named `qualified_name`.
fn nth<'a>(facts: &'a FileFacts, kind: SymbolKindV2, qualified_name: &str, ordinal: u32) -> &'a DeclarationFacts {
    facts
        .declarations
        .iter()
        .find(|declaration| {
            declaration.kind == kind && declaration.qualified_name == qualified_name && declaration.ordinal == ordinal
        })
        .unwrap_or_else(|| {
            let names: Vec<_> = facts
                .declarations
                .iter()
                .map(|declaration| format!("{:?} {}#{}", declaration.kind, declaration.qualified_name, declaration.ordinal))
                .collect();
            panic!("no {kind:?} {qualified_name}#{ordinal} among {names:?}")
        })
}

fn one<'a>(facts: &'a FileFacts, kind: SymbolKindV2, qualified_name: &str) -> &'a DeclarationFacts {
    nth(facts, kind, qualified_name, 0)
}

/// Which of `header`, `body`, `docs` and `text` differ between `a` and `b`.
fn changed(a: &DeclarationFacts, b: &DeclarationFacts) -> Vec<&'static str> {
    let mut parts = Vec::new();
    if a.header != b.header {
        parts.push("header");
    }
    if a.body != b.body {
        parts.push("body");
    }
    if a.docs != b.docs {
        parts.push("docs");
    }
    if a.text != b.text {
        parts.push("text");
    }
    parts
}

/// The parts of the declaration `kind`/`qualified_name` that differ between
/// two versions of one file.
fn edit(name: &str, before: &str, after: &str, kind: SymbolKindV2, qualified_name: &str) -> Vec<&'static str> {
    let (before, after) = (facts(name, before), facts(name, after));
    changed(one(&before, kind, qualified_name), one(&after, kind, qualified_name))
}

#[test]
fn the_comparison_capability_is_appended_and_needs_only_declarations() {
    // Appended after the earlier capabilities; `Documentation`, `Imports`
    // and `InputReads` follow it.
    assert_eq!(Capability::ALL[Capability::ALL.len() - 4], Capability::Comparison);
    assert_eq!(serde_json::to_value(Capability::Comparison).expect("json"), serde_json::json!("comparison"));
    let query = SymbolQuery::new().capabilities([Capability::Comparison]);
    assert_eq!(query.required_capabilities(), [Capability::Declarations, Capability::Comparison]);
    assert!(!SymbolQuery::complete_index().requires(Capability::Comparison));
}

#[test]
fn historical_bytes_are_never_looked_up_and_key_records_as_a_read_at_that_path() {
    let dir = TempDir::new().expect("temp");
    let path = dir.path().join("lib.rs");
    let source = "/// Adds.\npub fn add(a: i32) -> i32 { a + 1 }\n";
    std::fs::write(&path, source).expect("write");
    let identity = tree_hugger::file_identity(&path);
    let query = SymbolQuery::new();

    let read = SourceFile::read(&path).expect("read").query(&query).expect("read query");
    let historical = SourceFile::from_historical_bytes(identity.clone(), source.as_bytes().to_vec(), None, |_| false)
        .expect("historical");
    assert_eq!(historical.path(), identity.as_path());
    assert_eq!(historical.hash(), SourceFile::read(&path).expect("read").hash());
    assert_eq!(historical.forced_language(), None);
    let historical = historical.query(&query).expect("historical query");
    let ids = |index: &tree_hugger::FileSymbolIndex| -> Vec<_> { index.symbols.iter().map(|record| record.id.clone()).collect() };
    assert_eq!(ids(&historical.index), ids(&read.index));
    assert_eq!(
        serde_json::to_value(&historical.index).expect("json"),
        serde_json::to_value(&read.index).expect("json")
    );

    // A path that does not exist, and whose spelling is not resolved.
    let missing = virtual_path("gone/../deleted.rs");
    let file = SourceFile::from_historical_bytes(missing.clone(), source.as_bytes().to_vec(), None, |_| false).expect("missing");
    assert_eq!(file.path(), missing.as_path());
    assert!(!missing.exists());
    let forced = SourceFile::from_historical_bytes(virtual_path("script"), b"x = 1\n".to_vec(), Some(ProgrammingLanguage::Python), |_| false)
        .expect("forced");
    assert_eq!(forced.forced_language(), Some(ProgrammingLanguage::Python));
}

#[test]
fn historical_bytes_that_are_not_utf8_or_of_no_language_are_refused_naming_the_path() {
    let path = virtual_path("bad.rs");
    match SourceFile::from_historical_bytes(path.clone(), vec![b'f', 0xFF, b'n'], None, |_| false) {
        Err(TreeHuggerError::Io { path: named, source }) => {
            assert_eq!(named, path);
            assert_eq!(source.kind(), std::io::ErrorKind::InvalidData);
        }
        other => panic!("expected an InvalidData I/O error, got {other:?}"),
    }
    let unknown = virtual_path("notes.unknown-extension");
    assert!(matches!(
        SourceFile::from_historical_bytes(unknown.clone(), b"x".to_vec(), None, |_| false),
        Err(TreeHuggerError::UnsupportedLanguage { path }) if path == unknown
    ));
}

#[test]
fn facts_follow_the_records_in_order_kind_name_and_ordinal() {
    let source = "\
pub struct Point { pub x: i32 }
impl Point {
    pub fn norm(&self) -> i32 { let squared = self.x; squared }
}
#[cfg(unix)]
fn twin() {}
#[cfg(windows)]
fn twin() {}
";
    let file = SourceFile::from_historical_bytes(virtual_path("lib.rs"), source.as_bytes().to_vec(), None, |_| false).expect("source");
    let query = SymbolQuery::new().capabilities([Capability::Comparison]);
    let result = file.query(&query).expect("query");
    let prefix = result.name_prefix().to_string();
    let index = result.index;
    let ComparisonFacts::Analyzable(facts) = index.comparison.clone().expect("facts") else {
        panic!("analyzable");
    };
    assert_eq!(facts.declarations.len(), index.symbols.len());
    for (declaration, record) in facts.declarations.iter().zip(&index.symbols) {
        assert_eq!(declaration.kind, record.kind);
        assert_eq!(declaration.scope, record.scope);
        assert_eq!(declaration.name, record.identity.name);
        assert_eq!(format!("{prefix}{}", declaration.qualified_name), record.identity.qualified_name);
        assert!(record.identity.stable_key.ends_with(&format!("::{}", declaration.ordinal)), "{}", record.identity.stable_key);
        let start = declaration.declaration.start as usize;
        assert!(start <= record.source.declaration_span.start_byte as usize, "{}", declaration.qualified_name);
    }
    let point = facts.declarations.iter().position(|declaration| declaration.qualified_name == "Point").expect("Point");
    let x = one(&facts, SymbolKindV2::Field, "Point::x");
    assert_eq!(x.parent, Some(point as u32));
    let norm = facts.declarations.iter().position(|declaration| declaration.qualified_name == "Point::norm").expect("norm");
    let squared = facts.declarations.iter().find(|declaration| declaration.name == "squared").expect("local");
    assert_eq!(squared.scope, SymbolScope::Local);
    assert_eq!(squared.parent, Some(norm as u32));
    // The twins' declarations include their attributes.
    let twin = nth(&facts, SymbolKindV2::Function, "twin", 1);
    assert!(source[twin.declaration.start as usize..].starts_with("#[cfg(windows)]"));
    assert_eq!(&source[twin.name_span.start as usize..twin.name_span.end as usize], "twin");

    // The facts cover every kind whatever the query selects.
    let narrow = SourceFile::from_historical_bytes(virtual_path("lib.rs"), source.as_bytes().to_vec(), None, |_| false)
        .expect("source")
        .query(&SymbolQuery::new().kinds([SymbolKindV2::Function]).capabilities([Capability::Comparison]))
        .expect("narrow");
    assert_eq!(narrow.index.comparison, index.comparison);
    // And exist only under the capability.
    let without = SourceFile::from_historical_bytes(virtual_path("lib.rs"), source.as_bytes().to_vec(), None, |_| false)
        .expect("source")
        .query(&SymbolQuery::new())
        .expect("without");
    assert!(without.index.comparison.is_none());
}

#[test]
fn an_attached_doc_edit_changes_only_docs_and_an_ordinary_comment_edit_only_text() {
    let cases: &[(&str, &str, &str, SymbolKindV2, &str)] = &[
        ("lib.rs", "/// One.\npub fn f() -> i32 { 1 }\n", "/// Two.\npub fn f() -> i32 { 1 }\n", SymbolKindV2::Function, "f"),
        (
            "lib.rs",
            "#[doc = \"One.\"]\n#[inline]\npub fn f() -> i32 { 1 }\n",
            "#[doc = \"Two.\"]\n#[inline]\npub fn f() -> i32 { 1 }\n",
            SymbolKindV2::Function,
            "f",
        ),
        (
            "lib.rs",
            "#[derive(Debug)]\n/// One.\npub struct S;\n",
            "#[derive(Debug)]\n/// Two.\npub struct S;\n",
            SymbolKindV2::Type,
            "S",
        ),
        (
            "a.ts",
            "/** One. */\nexport function f(): number { return 1; }\n",
            "/** Two. */\nexport function f(): number { return 1; }\n",
            SymbolKindV2::Function,
            "f",
        ),
        (
            "a.py",
            "def f():\n    \"\"\"One.\"\"\"\n    return 1\n",
            "def f():\n    \"\"\"Two.\"\"\"\n    return 1\n",
            SymbolKindV2::Function,
            "f",
        ),
    ];
    for (name, before, after, kind, qualified_name) in cases {
        assert_eq!(edit(name, before, after, *kind, qualified_name), ["docs"], "{name}: {before:?}");
    }

    let comments: &[(&str, &str, &str)] = &[
        ("lib.rs", "pub fn f() -> i32 {\n    // one\n    1\n}\n", "pub fn f() -> i32 {\n    // two\n    1\n}\n"),
        ("lib.rs", "pub fn f() -> i32 { 1 }\n", "pub fn f() -> i32 {\n    1\n}\n"),
        ("a.ts", "export function f(): number { /* one */ return 1; }\n", "export function f(): number { /* two */ return 1; }\n"),
        ("a.py", "def f():\n    # one\n    return 1\n", "def f():\n    # two\n    return 1\n"),
    ];
    for (name, before, after) in comments {
        assert_eq!(edit(name, before, after, SymbolKindV2::Function, "f"), ["text"], "{name}: {before:?}");
    }
}

#[test]
fn conditional_twins_share_their_key_but_not_their_header() {
    let source = "#[cfg(unix)]\npub fn open() -> u8 { 1 }\n#[cfg(windows)]\npub fn open() -> u8 { 1 }\n";
    let facts = facts("lib.rs", source);
    let (unix, windows) = (nth(&facts, SymbolKindV2::Function, "open", 0), nth(&facts, SymbolKindV2::Function, "open", 1));
    assert_ne!(unix.header, windows.header);
    assert_eq!(unix.body, windows.body);
}

#[test]
fn rust_impl_members_carry_their_written_trait_and_impl_context() {
    let source = "\
use std::fmt;
struct A;
struct B;
impl fmt::Display for A {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) }
}
impl fmt::Debug for A {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) }
}
impl fmt::Display for B {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { Ok(()) }
}
impl From<u8> for A {
    fn from(value: u8) -> Self { A }
}
impl A {
    fn plain(&self) {}
}
";
    let facts = facts("lib.rs", source);
    let fmt: Vec<&DeclarationFacts> = facts.declarations.iter().filter(|declaration| declaration.name == "fmt").collect();
    assert_eq!(fmt.len(), 3);
    let (display_a, debug_a, display_b) = (fmt[0], fmt[1], fmt[2]);
    assert_eq!(display_a.impl_trait.as_deref(), Some("fmt::Display"));
    assert_eq!(debug_a.impl_trait.as_deref(), Some("fmt::Debug"));
    assert_eq!(display_b.impl_trait.as_deref(), Some("fmt::Display"));
    assert_eq!(display_a.qualified_name, display_b.qualified_name.replace('B', "A"));
    assert_ne!(display_a.context, display_b.context, "self types differ");
    assert_ne!(display_a.header, display_b.header, "same trait, other self type");
    assert_eq!(display_a.context, debug_a.context, "the trait is not part of the context");
    assert_ne!(display_a.header, debug_a.header, "other trait");
    assert_eq!(display_a.body, display_b.body);
    let from = facts.declarations.iter().find(|declaration| declaration.name == "from").expect("from");
    assert_eq!(from.impl_trait.as_deref(), Some("From<u8>"));
    let plain = facts.declarations.iter().find(|declaration| declaration.name == "plain").expect("plain");
    assert_eq!(plain.impl_trait, None);
    assert!(plain.context.is_some(), "an inherent impl has a context too");
    let point = one(&facts, SymbolKindV2::Type, "A");
    assert_eq!((point.impl_trait.as_deref(), point.context), (None, None));
}

#[test]
fn overloaded_declarations_have_different_headers() {
    let cases: &[(&str, &str, SymbolKindV2, &str)] = &[
        ("a.cpp", "void f(int a);\nvoid f(double a);\n", SymbolKindV2::Function, "f"),
        ("A.java", "class A {\n  void f(int a) {}\n  void f(String a) {}\n}\n", SymbolKindV2::Method, "A.f"),
        (
            "a.ts",
            "function f(a: string): void;\nfunction f(a: number): void;\nfunction f(a: any): void {}\n",
            SymbolKindV2::Function,
            "f",
        ),
    ];
    for (name, source, kind, qualified_name) in cases {
        let facts = facts(name, source);
        let (first, second) = (nth(&facts, *kind, qualified_name, 0), nth(&facts, *kind, qualified_name, 1));
        assert_ne!(first.header, second.header, "{name}");
    }
}

#[test]
fn member_edits_insertions_and_reordering_leave_the_container_unchanged() {
    let cases: &[(&str, SymbolKindV2, &str, &[&str])] = &[
        (
            "lib.rs",
            SymbolKindV2::Type,
            "S",
            &[
                "pub struct S {\n    pub a: u8,\n    b: u16,\n}\n",
                "pub struct S {\n    b: u16,\n    pub a: u8\n}\n",
                "pub struct S {\n    pub a: u8,\n    /// The new one.\n    #[serde(default)]\n    c: String,\n    b: u16,\n}\n",
                "pub struct S {\n    pub a: u32,\n    b: u16,\n}\n",
            ],
        ),
        (
            "lib.rs",
            SymbolKindV2::Enum,
            "E",
            &[
                "enum E {\n    A,\n    B(u8),\n}\n",
                "enum E {\n    B(u8),\n    A\n}\n",
                "enum E {\n    A,\n    B(u8),\n    C { x: i32 },\n}\n",
                "enum E { A = 1, B(u16) }\n",
            ],
        ),
        (
            "lib.rs",
            SymbolKindV2::Module,
            "m",
            &["mod m {\n    fn a() {}\n    fn b() {}\n}\n", "mod m {\n    fn b() {}\n    fn a() { let x = 1; }\n}\n"],
        ),
        (
            "a.ts",
            SymbolKindV2::Class,
            "C",
            &[
                "export class C extends Base {\n  a = 1;\n  m(): void {}\n}\n",
                "export class C extends Base {\n  m(): void { return; }\n  a = 2\n  n(): number { return 1; }\n}\n",
            ],
        ),
        (
            "A.java",
            SymbolKindV2::Enum,
            "E",
            &["enum E { A, B; void m() {} }\n", "enum E { B, A, C }\n", "enum E { A }\n"],
        ),
        (
            "A.java",
            SymbolKindV2::Class,
            "A",
            &["class A {\n  int x;\n  void m() {}\n}\n", "class A {\n  void m() { x = 1; }\n  int x, y;\n}\n"],
        ),
    ];
    for (name, kind, qualified_name, versions) in cases {
        let first = facts(name, versions[0]);
        let container = one(&first, *kind, qualified_name);
        for version in &versions[1..] {
            let other = facts(name, version);
            let other = one(&other, *kind, qualified_name);
            assert_eq!(container.header, other.header, "{name} {qualified_name}: header after {version:?}");
            assert_eq!(container.body, other.body, "{name} {qualified_name}: body after {version:?}");
            assert_eq!(container.text, other.text, "{name} {qualified_name}: text after {version:?}");
        }
    }

    // An impl is no declaration: adding a member to it leaves the other
    // members and the file-level syntax as they were.
    let before = facts("lib.rs", "struct S;\nimpl S {\n    fn a(&self) {}\n}\n");
    let after = facts("lib.rs", "struct S;\nimpl S {\n    fn b(&self) -> u8 { 1 }\n    fn a(&self) {}\n}\n");
    let (a_before, a_after) = (one(&before, SymbolKindV2::Method, "S::a"), one(&after, SymbolKindV2::Method, "S::a"));
    assert!(changed(a_before, a_after).is_empty());
    assert_eq!(a_before.context, a_after.context);
    let atoms = |facts: &FileFacts| facts.file_atoms.iter().map(|atom| atom.hash).collect::<Vec<_>>();
    assert_eq!(atoms(&before), atoms(&after));
    assert_eq!(before.file_text, after.file_text);

    // The container's own header still counts.
    assert_eq!(
        edit("lib.rs", "pub struct S {\n    a: u8,\n}\n", "pub(crate) struct S {\n    a: u8,\n}\n", SymbolKindV2::Type, "S"),
        ["header", "text"]
    );
}

#[test]
fn a_nested_local_edit_changes_the_enclosing_body_and_a_literal_edit_its_body() {
    let cases: &[(&str, &str, &str)] = &[
        (
            "lib.rs",
            "pub fn f() -> i32 {\n    let g = |x: i32| x + 1;\n    g(1)\n}\n",
            "pub fn f() -> i32 {\n    let g = |x: i32| x + 2;\n    g(1)\n}\n",
        ),
        (
            "a.js",
            "function f() {\n  function inner() { return 1; }\n  return inner();\n}\n",
            "function f() {\n  function inner() { return 2; }\n  return inner();\n}\n",
        ),
        ("lib.rs", "pub fn f() -> &'static str { r#\"one\"# }\n", "pub fn f() -> &'static str { r#\"two\"# }\n"),
        ("lib.rs", "pub fn f() -> &'static str { \"one\" }\n", "pub fn f() -> &'static str { \"two\" }\n"),
    ];
    for (name, before, after) in cases {
        assert_eq!(edit(name, before, after, SymbolKindV2::Function, "f"), ["body", "text"], "{name}: {before:?}");
    }
}

#[test]
fn line_breaks_count_only_where_they_change_the_parse() {
    let ts = |body: &str| format!("export function f(x: number): number {{\n{body}\n}}\n");
    // ASI: `return` followed by a line break returns nothing.
    assert_eq!(
        edit("a.ts", &ts("  return x;"), &ts("  return\n  x;"), SymbolKindV2::Function, "f"),
        ["body", "text"]
    );
    // A break inside an argument list, or an implied semicolon, does not.
    assert_eq!(
        edit("a.ts", &ts("  return g(x, 1);"), &ts("  return g(x,\n    1)"), SymbolKindV2::Function, "f"),
        ["text"]
    );
    assert_eq!(
        edit("a.js", "function f() {\n  a = 1;\n  b()\n}\n", "function f() {\n  a = 1\n  b();\n}\n", SymbolKindV2::Function, "f"),
        ["text"]
    );
    // Moving a statement out of a Python block changes the body.
    assert_eq!(
        edit(
            "a.py",
            "def f(a):\n    if a:\n        b()\n        c()\n",
            "def f(a):\n    if a:\n        b()\n    c()\n",
            SymbolKindV2::Function,
            "f"
        ),
        ["body", "text"]
    );
}

#[test]
fn field_types_and_variant_payloads_are_headers_and_initializers_bodies() {
    assert_eq!(
        edit("lib.rs", "struct S {\n    a: u8,\n}\n", "struct S {\n    a: u16,\n}\n", SymbolKindV2::Field, "S::a"),
        ["header", "text"]
    );
    assert_eq!(
        edit("a.ts", "class C {\n  a: number = 1;\n}\n", "class C {\n  a: string = 1;\n}\n", SymbolKindV2::Property, "C.a")
            .first()
            .copied(),
        Some("header")
    );
    assert_eq!(
        edit("a.ts", "class C {\n  a: number = 1;\n}\n", "class C {\n  a: number = 2;\n}\n", SymbolKindV2::Property, "C.a"),
        ["body", "text"]
    );
    assert_eq!(
        edit("lib.rs", "const N: u8 = 1;\n", "const N: u8 = 2;\n", SymbolKindV2::Constant, "N"),
        ["body", "text"]
    );
    assert_eq!(
        edit("lib.rs", "enum E {\n    Io(std::io::Error),\n}\n", "enum E {\n    Io(String),\n}\n", SymbolKindV2::EnumVariant, "E::Io"),
        ["header", "text"]
    );
    assert_eq!(
        edit("lib.rs", "enum E {\n    A = 1,\n}\n", "enum E {\n    A = 2,\n}\n", SymbolKindV2::EnumVariant, "E::A"),
        ["header", "text"]
    );
}

#[test]
fn a_rename_leaves_the_header_and_body_and_bodies_say_whether_they_hold_code() {
    let before = facts("lib.rs", "pub fn old(a: u8) -> u8 { a + 1 }\npub fn empty() {}\n");
    let after = facts("lib.rs", "pub fn new(a: u8) -> u8 { a + 1 }\npub fn empty() {}\n");
    let (old, new) = (one(&before, SymbolKindV2::Function, "old"), one(&after, SymbolKindV2::Function, "new"));
    assert_eq!((old.header, old.body), (new.header, new.body));
    assert_ne!(old.text, new.text);
    assert!(old.body_significant);
    assert!(!one(&before, SymbolKindV2::Function, "empty").body_significant);
}

#[test]
fn file_level_syntax_is_the_source_outside_every_item_and_member() {
    let atoms = |facts: &FileFacts| facts.file_atoms.iter().map(|atom| atom.hash).collect::<Vec<_>>();
    let base = facts("lib.rs", "use std::fmt;\n\n/// Doc.\npub fn f() {}\n");
    let import = facts("lib.rs", "use std::io;\n\n/// Doc.\npub fn f() {}\n");
    let item = facts("lib.rs", "use std::fmt;\n\n/// Other doc.\npub fn f() -> u8 { 1 }\n");
    let layout = facts("lib.rs", "use std::fmt ;\n\n\n/// Doc.\npub fn f() {}\n");
    assert_ne!(atoms(&base), atoms(&import));
    assert_eq!(atoms(&base), atoms(&item));
    assert_eq!(base.file_text, item.file_text);
    assert_eq!(atoms(&base), atoms(&layout));
    assert_ne!(base.file_text, layout.file_text);
    let first = &base.file_atoms[0];
    assert_eq!(first.range, 0..3, "`use`");
}

#[test]
fn a_recovered_syntax_error_makes_the_file_unanalyzable_for_comparison_only() {
    let source = "pub fn f( {\n}\npub fn g() {}\n";
    match comparison("lib.rs", source) {
        ComparisonFacts::Unanalyzable { byte, reason } => {
            assert!((byte as usize) < source.len(), "{reason}");
        }
        ComparisonFacts::Analyzable(_) => panic!("a recovered parse is not analyzable"),
    }
    let missing = comparison("a.ts", "function f() { return (1; }\n");
    assert!(matches!(missing, ComparisonFacts::Unanalyzable { .. }), "{missing:?}");
    // Ordinary queries keep recovering.
    let records = SourceFile::from_historical_bytes(virtual_path("lib.rs"), source.as_bytes().to_vec(), None, |_| false)
        .expect("source")
        .query(&SymbolQuery::new())
        .expect("query");
    assert!(records.index.symbols.iter().any(|record| record.identity.name == "g"));
}
