use std::fs;
use std::path::PathBuf;

use biscuit_test_harness::manifest_dir;
use tempfile::TempDir;
use tree_hugger::{ProgrammingLanguage, TreeFile, TreeHuggerError};

crate::language_cases::language_tests!(parses_all_fixtures => check_parse_fixture);

fn check_parse_fixture(language: ProgrammingLanguage) {
    parse_fixture(language).expect("fixture parse and extraction");
}

fn parse_fixture(language: ProgrammingLanguage) -> Result<(), TreeHuggerError> {
    let fixtures = vec![
        ("sample.rs", ProgrammingLanguage::Rust, true),
        ("sample.js", ProgrammingLanguage::JavaScript, true),
        ("sample.ts", ProgrammingLanguage::TypeScript, true),
        ("sample.go", ProgrammingLanguage::Go, true),
        ("sample.py", ProgrammingLanguage::Python, true),
        ("Sample.java", ProgrammingLanguage::Java, true),
        ("sample.php", ProgrammingLanguage::Php, true),
        ("sample.pl", ProgrammingLanguage::Perl, false),
        ("sample.sh", ProgrammingLanguage::Bash, true),
        ("sample.zsh", ProgrammingLanguage::Zsh, true),
        ("sample.c", ProgrammingLanguage::C, true),
        ("sample.cpp", ProgrammingLanguage::Cpp, true),
        ("sample.cs", ProgrammingLanguage::CSharp, true),
        ("sample.swift", ProgrammingLanguage::Swift, true),
        ("sample.scala", ProgrammingLanguage::Scala, true),
        ("sample.lua", ProgrammingLanguage::Lua, true),
    ];

    assert!(fixtures.iter().any(|row| row.1 == language), "{language}: no fixture row");
    for (file, language, expect_symbols) in fixtures.into_iter().filter(|row| row.1 == language) {
        let path = fixture_path(file);
        let tree_file = TreeFile::new(&path)?;
        assert_eq!(tree_file.language, language, "language mismatch for {file}");
        assert!(tree_file.syntax_diagnostics().is_empty());

        let symbols = tree_file.symbols()?;
        if expect_symbols {
            assert!(!symbols.is_empty(), "expected symbols for {file}");
        }
    }

    Ok(())
}

// ============================================================================
// Syntax diagnostics
// ============================================================================

#[test]
fn reports_rust_syntax_errors() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "invalid.rs",
        r#"fn main() {
    let value = 1;
"#,
    );

    let tree_file = TreeFile::new(&path).unwrap();
    let diagnostics = tree_file.syntax_diagnostics();
    assert!(
        !diagnostics.is_empty(),
        "Expected syntax diagnostics for invalid Rust"
    );
}

#[test]
fn reports_javascript_syntax_errors() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "invalid.js",
        r#"function demo() {
  if (true) {
    console.log("oops");
  }
"#,
    );

    let tree_file = TreeFile::new(&path).unwrap();
    let diagnostics = tree_file.syntax_diagnostics();
    assert!(
        !diagnostics.is_empty(),
        "Expected syntax diagnostics for invalid JavaScript"
    );
}

#[test]
fn reports_python_syntax_errors() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "invalid.py",
        r#"def demo()
    return 1
"#,
    );

    let tree_file = TreeFile::new(&path).unwrap();
    let diagnostics = tree_file.syntax_diagnostics();
    assert!(
        !diagnostics.is_empty(),
        "Expected syntax diagnostics for invalid Python"
    );
}

#[test]
fn captures_imports_for_javascript() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.js"))?;
    let imports = tree_file.imported_symbols()?;
    assert!(!imports.is_empty());
    Ok(())
}

#[test]
fn captures_exports_for_javascript() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.js"))?;
    let exports = tree_file.exported_symbols()?;
    assert!(!exports.is_empty(), "should find exported 'greet' function");
    assert_eq!(exports[0].name, "greet");
    Ok(())
}

fn fixture_path(file: &str) -> PathBuf {
    manifest_dir!()
        .join("tests")
        .join("fixtures")
        .join(file)
}

fn create_temp_file(dir: &TempDir, name: &str, content: &str) -> PathBuf {
    let path = dir.path().join(name);
    fs::write(&path, content).unwrap();
    path
}

// ============================================================================
// Regression tests for function signature and doc comment extraction
// These tests ensure return types, parameters, and doc comments are captured.
// ============================================================================

#[test]
fn extracts_rust_function_return_type() -> Result<(), TreeHuggerError> {
    // Regression test: Rust return types were not being extracted because the
    // code looked for a "return_type" node, but Rust's AST has the type as a
    // direct child after the "->" token.
    let tree_file = TreeFile::new(fixture_path("sample.rs"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    // Check return type
    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("String"),
        "Rust function return type should be extracted"
    );

    // Check parameters
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("&str"),
        "parameter type should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_rust_doc_comments() -> Result<(), TreeHuggerError> {
    // Regression test: Doc comments should be extracted from preceding /// comments
    let tree_file = TreeFile::new(fixture_path("sample.rs"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let doc = greet.doc_comment.as_ref().expect("should have doc comment");
    assert!(
        doc.contains("Greets a person by name"),
        "doc comment should be extracted: {doc}"
    );

    Ok(())
}

#[test]
fn extracts_typescript_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript return types should be extracted from type_annotation
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("string"),
        "TypeScript function return type should be extracted"
    );

    // Check that variadic parameters are captured
    let greet_many = symbols
        .iter()
        .find(|s| s.name == "greetMany")
        .expect("should find greetMany function");

    let sig = greet_many
        .signature
        .as_ref()
        .expect("should have signature");
    assert!(
        !sig.parameters.is_empty(),
        "variadic parameter should be captured"
    );
    assert!(
        sig.parameters[0].is_variadic,
        "parameter should be marked as variadic"
    );
    assert_eq!(sig.parameters[0].name, "names");

    Ok(())
}

#[test]
fn extracts_typescript_doc_comments_through_export() -> Result<(), TreeHuggerError> {
    // Regression test: Doc comments for exported functions should be found by
    // looking at the parent export_statement's siblings
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let doc = greet
        .doc_comment
        .as_ref()
        .expect("should have doc comment for exported function");
    assert!(
        doc.contains("Greets a person by name"),
        "doc comment should be extracted through export: {doc}"
    );

    Ok(())
}

#[test]
fn extracts_python_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: Python return types should be extracted from type nodes
    let tree_file = TreeFile::new(fixture_path("sample.py"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("str"),
        "Python function return type should be extracted"
    );

    // Check default value
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert!(
        sig.parameters[0].default_value.is_some(),
        "default value should be captured"
    );

    // Check variadic parameter
    let greet_many = symbols
        .iter()
        .find(|s| s.name == "greet_many")
        .expect("should find greet_many function");

    let sig = greet_many
        .signature
        .as_ref()
        .expect("should have signature");
    assert!(
        !sig.parameters.is_empty(),
        "variadic parameter should be captured"
    );
    assert!(
        sig.parameters[0].is_variadic,
        "parameter should be marked as variadic"
    );

    Ok(())
}

#[test]
fn captures_method_container_context() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.rs"))?;
    let symbols = tree_file.symbols()?;

    let method = symbols
        .iter()
        .find(|symbol| symbol.name == "greet" && symbol.kind == tree_hugger::SymbolKind::Method)
        .expect("should find Greeter::greet method");

    assert!(
        method
            .container_name
            .as_deref()
            .is_some_and(|name| name.contains("Greeter")),
        "method container should include impl target"
    );

    Ok(())
}

#[test]
fn emits_symbol_records_v2() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.rs"))?;
    let records = tree_file.symbol_records()?;

    assert!(!records.is_empty(), "expected v2 symbol records");
    assert!(
        records
            .iter()
            .all(|record| record.schema_version.major == 5)
    );

    Ok(())
}

#[test]
fn emits_symbol_index_v2_with_completed_passes() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.rs"))?;
    let index = tree_file.symbol_index_v2()?;

    assert_eq!(index.schema_version.major, 5);
    assert!(
        index
            .completed_passes
            .contains(&tree_hugger::AnalysisPass::Parse)
    );
    assert!(
        index
            .completed_passes
            .contains(&tree_hugger::AnalysisPass::Bind)
    );
    assert!(
        index
            .completed_passes
            .contains(&tree_hugger::AnalysisPass::Semantic)
    );
    assert!(
        index
            .completed_passes
            .contains(&tree_hugger::AnalysisPass::Docs)
    );

    Ok(())
}

#[test]
fn extracts_go_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: Go return types and method parameters should be correct
    let tree_file = TreeFile::new(fixture_path("sample.go"))?;
    let symbols = tree_file.symbols()?;

    // Check function return type
    let greet = symbols
        .iter()
        .find(|s| s.name == "Greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find Greet function");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("string"),
        "Go function return type should be extracted"
    );

    // Check method parameters (should NOT include receiver)
    let method_greet = symbols
        .iter()
        .find(|s| s.name == "Greet" && s.kind == tree_hugger::SymbolKind::Method)
        .expect("should find Greet method");

    let sig = method_greet
        .signature
        .as_ref()
        .expect("should have signature");
    assert!(!sig.parameters.is_empty(), "method should have parameters");
    // The first parameter should be "name", not the receiver "g"
    assert_eq!(
        sig.parameters[0].name, "name",
        "Go method parameters should not include receiver"
    );

    Ok(())
}

#[test]
fn extracts_go_doc_comments() -> Result<(), TreeHuggerError> {
    // Regression test: Go doc comments should be extracted from // comments
    let tree_file = TreeFile::new(fixture_path("sample.go"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "Greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find Greet function");

    let doc = greet.doc_comment.as_ref().expect("should have doc comment");
    assert!(
        doc.contains("greets a person by name"),
        "Go doc comment should be extracted: {doc}"
    );

    Ok(())
}

// ============================================================================
// Regression tests for generics support
// ============================================================================

#[test]
fn extracts_rust_generic_types() -> Result<(), TreeHuggerError> {
    // Regression test: Generic types in parameters and return types should be captured
    let tree_file = TreeFile::new(fixture_path("generics.rs"))?;
    let symbols = tree_file.symbols()?;

    // Check generic return type
    let identity = symbols
        .iter()
        .find(|s| s.name == "identity")
        .expect("should find identity function");
    let sig = identity.signature.as_ref().expect("should have signature");
    assert_eq!(sig.return_type.as_deref(), Some("T"), "generic return type");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("T"),
        "generic param type"
    );

    // Check complex generic return type
    let try_parse = symbols
        .iter()
        .find(|s| s.name == "try_parse")
        .expect("should find try_parse function");
    let sig = try_parse.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("Result<T, E>"),
        "complex generic return type"
    );

    // Check impl Trait return type
    let make_iter = symbols
        .iter()
        .find(|s| s.name == "make_iter")
        .expect("should find make_iter function");
    let sig = make_iter.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("impl Iterator<Item = usize>"),
        "impl Trait return type"
    );

    // Check primitive type in parameters (previously broken)
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("usize"),
        "primitive param type should be captured"
    );

    Ok(())
}

#[test]
fn extracts_typescript_generic_types() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript generics should be captured
    let tree_file = TreeFile::new(fixture_path("generics.ts"))?;
    let symbols = tree_file.symbols()?;

    // Check generic identity function
    let identity = symbols
        .iter()
        .find(|s| s.name == "identity")
        .expect("should find identity function");
    let sig = identity.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("T"),
        "TS generic return type"
    );

    // Check complex generic types
    let map_array = symbols
        .iter()
        .find(|s| s.name == "mapArray")
        .expect("should find mapArray function");
    let sig = map_array.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("U[]"),
        "array generic return type"
    );
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("T[]"),
        "array generic param type"
    );
    assert_eq!(
        sig.parameters[1].type_annotation.as_deref(),
        Some("(item: T) => U"),
        "function type param"
    );

    // Check Promise generic
    let fetch_data = symbols
        .iter()
        .find(|s| s.name == "fetchData")
        .expect("should find fetchData function");
    let sig = fetch_data
        .signature
        .as_ref()
        .expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("Promise<T>"),
        "Promise generic return type"
    );

    Ok(())
}

#[test]
fn extracts_python_generic_types() -> Result<(), TreeHuggerError> {
    // Regression test: Python typing generics should be captured
    let tree_file = TreeFile::new(fixture_path("generics.py"))?;
    let symbols = tree_file.symbols()?;

    // Check List generic
    let map_list = symbols
        .iter()
        .find(|s| s.name == "map_list")
        .expect("should find map_list function");
    let sig = map_list.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("List[U]"),
        "List generic return"
    );
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("List[T]"),
        "List generic param"
    );

    // Check Optional generic
    let first_or_none = symbols
        .iter()
        .find(|s| s.name == "first_or_none")
        .expect("should find first_or_none function");
    let sig = first_or_none
        .signature
        .as_ref()
        .expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("Optional[T]"),
        "Optional generic return"
    );

    Ok(())
}

#[test]
fn extracts_go_generic_types() -> Result<(), TreeHuggerError> {
    // Regression test: Go 1.18+ generics should be captured
    let tree_file = TreeFile::new(fixture_path("generics.go"))?;
    let symbols = tree_file.symbols()?;

    // Check generic function
    let identity = symbols
        .iter()
        .find(|s| s.name == "Identity")
        .expect("should find Identity function");
    let sig = identity.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("T"),
        "Go generic return type"
    );

    // Check generic pointer return type
    let new_container = symbols
        .iter()
        .find(|s| s.name == "NewContainer")
        .expect("should find NewContainer function");
    let sig = new_container
        .signature
        .as_ref()
        .expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("*Container[T]"),
        "Go generic pointer return type"
    );

    // Check multi-parameter declaration (a, b T should capture both)
    let max = symbols
        .iter()
        .find(|s| s.name == "Max")
        .expect("should find Max function");
    let sig = max.signature.as_ref().expect("should have signature");
    assert_eq!(sig.parameters.len(), 2, "should have 2 parameters");
    assert_eq!(sig.parameters[0].name, "a");
    assert_eq!(sig.parameters[1].name, "b");
    assert_eq!(sig.parameters[0].type_annotation.as_deref(), Some("T"));
    assert_eq!(sig.parameters[1].type_annotation.as_deref(), Some("T"));

    Ok(())
}

// ============================================================================
// Regression tests for type metadata extraction
// These tests ensure struct fields, enum variants, and type parameters are captured.
// ============================================================================

#[test]
fn extracts_rust_struct_fields() -> Result<(), TreeHuggerError> {
    // Regression test: Struct fields should be captured with their types and doc comments
    let tree_file = TreeFile::new(fixture_path("sample.rs"))?;
    let symbols = tree_file.symbols()?;

    let greeter = symbols
        .iter()
        .find(|s| s.name == "Greeter" && s.kind == tree_hugger::SymbolKind::Type)
        .expect("should find Greeter struct");

    let meta = greeter
        .type_metadata
        .as_ref()
        .expect("should have type metadata");

    // Check fields
    assert_eq!(meta.fields.len(), 1, "Greeter should have 1 field");
    assert_eq!(meta.fields[0].name, "prefix");
    assert_eq!(
        meta.fields[0].type_annotation.as_deref(),
        Some("String"),
        "field type should be captured"
    );
    assert!(
        meta.fields[0].doc_comment.is_some(),
        "field doc comment should be captured"
    );

    Ok(())
}

#[test]
fn extracts_rust_enum_variants() -> Result<(), TreeHuggerError> {
    // Regression test: Enum variants should be captured with tuple fields and struct fields
    let tree_file = TreeFile::new(fixture_path("types.rs"))?;
    let symbols = tree_file.symbols()?;

    // Check simple enum (now correctly identified as Enum, not Type)
    let message = symbols
        .iter()
        .find(|s| s.name == "Message" && s.kind == tree_hugger::SymbolKind::Enum)
        .expect("should find Message enum");

    let meta = message
        .type_metadata
        .as_ref()
        .expect("should have type metadata");

    // Should have multiple variants
    assert!(
        meta.variants.len() >= 3,
        "Message should have at least 3 variants"
    );

    // Find specific variants
    let quit = meta.variants.iter().find(|v| v.name == "Quit");
    assert!(quit.is_some(), "should find Quit variant");
    assert!(
        quit.unwrap().tuple_fields.is_empty() && quit.unwrap().struct_fields.is_empty(),
        "Quit should be a unit variant"
    );

    let write = meta.variants.iter().find(|v| v.name == "Write");
    assert!(write.is_some(), "should find Write variant");
    assert!(
        !write.unwrap().tuple_fields.is_empty(),
        "Write should be a tuple variant"
    );

    let move_variant = meta.variants.iter().find(|v| v.name == "Move");
    assert!(move_variant.is_some(), "should find Move variant");
    assert!(
        !move_variant.unwrap().struct_fields.is_empty(),
        "Move should be a struct variant"
    );

    Ok(())
}

#[test]
fn extracts_rust_generic_type_parameters() -> Result<(), TreeHuggerError> {
    // Regression test: Generic type parameters should be captured
    let tree_file = TreeFile::new(fixture_path("types.rs"))?;
    let symbols = tree_file.symbols()?;

    let container = symbols
        .iter()
        .find(|s| s.name == "Container" && s.kind == tree_hugger::SymbolKind::Type)
        .expect("should find Container struct");

    let meta = container
        .type_metadata
        .as_ref()
        .expect("should have type metadata");

    assert!(
        !meta.type_parameters.is_empty(),
        "Container should have type parameters"
    );
    assert!(
        meta.type_parameters.contains(&"T".to_string()),
        "should capture T type parameter"
    );

    Ok(())
}

#[test]
fn extracts_rust_tuple_struct_fields() -> Result<(), TreeHuggerError> {
    // Regression test: Tuple struct fields should be captured with indexed names
    let tree_file = TreeFile::new(fixture_path("types.rs"))?;
    let symbols = tree_file.symbols()?;

    let point = symbols
        .iter()
        .find(|s| s.name == "Point" && s.kind == tree_hugger::SymbolKind::Type)
        .expect("should find Point tuple struct");

    let meta = point
        .type_metadata
        .as_ref()
        .expect("should have type metadata");

    assert_eq!(meta.fields.len(), 2, "Point should have 2 tuple fields");
    assert_eq!(
        meta.fields[0].name, "0",
        "first field should be indexed as 0"
    );
    assert_eq!(
        meta.fields[1].name, "1",
        "second field should be indexed as 1"
    );
    assert!(
        meta.fields[0].type_annotation.is_some(),
        "tuple field types should be captured"
    );

    Ok(())
}

// ============================================================================
// Regression tests for struct vs enum type distinction
// Bug: Both structs and enums were reported as "type" without distinguishing them.
// ============================================================================

#[test]
fn distinguishes_rust_struct_from_enum() -> Result<(), TreeHuggerError> {
    // Regression test: Structs should be SymbolKind::Type, enums should be SymbolKind::Enum
    let tree_file = TreeFile::new(fixture_path("types.rs"))?;
    let symbols = tree_file.symbols()?;

    // Check that Point struct is captured as Type
    let point = symbols
        .iter()
        .find(|s| s.name == "Point")
        .expect("should find Point");
    assert_eq!(
        point.kind,
        tree_hugger::SymbolKind::Type,
        "Point struct should be SymbolKind::Type"
    );

    // Check that Container struct is captured as Type
    let container = symbols
        .iter()
        .find(|s| s.name == "Container")
        .expect("should find Container");
    assert_eq!(
        container.kind,
        tree_hugger::SymbolKind::Type,
        "Container struct should be SymbolKind::Type"
    );

    // Check that Message enum is captured as Enum, not Type
    let message = symbols
        .iter()
        .find(|s| s.name == "Message")
        .expect("should find Message");
    assert_eq!(
        message.kind,
        tree_hugger::SymbolKind::Enum,
        "Message enum should be SymbolKind::Enum, not Type"
    );

    // Check that Result enum is captured as Enum
    let result = symbols
        .iter()
        .find(|s| s.name == "Result")
        .expect("should find Result");
    assert_eq!(
        result.kind,
        tree_hugger::SymbolKind::Enum,
        "Result enum should be SymbolKind::Enum, not Type"
    );

    Ok(())
}

#[test]
fn rust_enum_is_included_in_types_filter() -> Result<(), TreeHuggerError> {
    // Regression test: Enums should still be included when filtering for "types"
    // via SymbolKind::is_type(), even though they have a distinct kind.
    let tree_file = TreeFile::new(fixture_path("types.rs"))?;
    let symbols = tree_file.symbols()?;

    // Filter for type-like symbols (what the `hug types` command does)
    let type_symbols: Vec<_> = symbols.into_iter().filter(|s| s.kind.is_type()).collect();

    // Should find both structs and enums
    assert!(
        type_symbols.iter().any(|s| s.name == "Point"),
        "Point struct should be in types"
    );
    assert!(
        type_symbols.iter().any(|s| s.name == "Message"),
        "Message enum should be in types"
    );
    assert!(
        type_symbols.iter().any(|s| s.name == "Result"),
        "Result enum should be in types"
    );

    Ok(())
}

#[test]
fn distinguishes_typescript_interface_from_enum() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript enums should be SymbolKind::Enum, not Type
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let symbols = tree_file.symbols()?;

    // Check that GreetingService interface is captured as Interface
    let greeting_service = symbols
        .iter()
        .find(|s| s.name == "GreetingService")
        .expect("should find GreetingService");
    assert_eq!(
        greeting_service.kind,
        tree_hugger::SymbolKind::Interface,
        "GreetingService should be SymbolKind::Interface"
    );

    // Check that GreetFn type alias is captured as TypeAlias
    let greet_fn = symbols
        .iter()
        .find(|s| s.name == "GreetFn")
        .expect("should find GreetFn");
    assert_eq!(
        greet_fn.kind,
        tree_hugger::SymbolKind::TypeAlias,
        "GreetFn type alias should be SymbolKind::TypeAlias"
    );

    // Check that Status enum is captured as Enum, not Type
    let status = symbols
        .iter()
        .find(|s| s.name == "Status")
        .expect("should find Status");
    assert_eq!(
        status.kind,
        tree_hugger::SymbolKind::Enum,
        "Status enum should be SymbolKind::Enum, not Type"
    );

    Ok(())
}

#[test]
fn captures_typescript_class_symbol() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let symbols = tree_file.symbols()?;

    let greeter = symbols
        .iter()
        .find(|s| s.name == "Greeter")
        .expect("should find Greeter");
    assert_eq!(
        greeter.kind,
        tree_hugger::SymbolKind::Class,
        "Greeter should be captured as a class"
    );

    Ok(())
}

#[test]
fn does_not_report_typescript_class_declaration_as_undefined_symbol() -> Result<(), TreeHuggerError>
{
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let symbols = tree_file.symbols()?;
    let diagnostics = tree_file.lint_diagnostics();

    let greeter = symbols
        .iter()
        .find(|s| s.name == "Greeter" && s.kind == tree_hugger::SymbolKind::Class)
        .expect("should find Greeter class");

    let has_false_positive = diagnostics.iter().any(|diagnostic| {
        diagnostic.rule.as_deref() == Some("undefined-symbol")
            && diagnostic.range.start_byte == greeter.range.start_byte
            && diagnostic.range.end_byte == greeter.range.end_byte
    });

    assert!(
        !has_false_positive,
        "class declaration should not be reported as an undefined symbol"
    );

    Ok(())
}

#[test]
fn typescript_exports_exclude_class_members() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let exports = tree_file.exported_symbols()?;

    assert!(
        exports
            .iter()
            .any(|symbol| symbol.name == "Greeter" && symbol.kind == tree_hugger::SymbolKind::Class),
        "exported symbols should include the Greeter class"
    );
    assert!(
        exports.iter().any(
            |symbol| symbol.name == "greet" && symbol.kind == tree_hugger::SymbolKind::Function
        ),
        "exported symbols should include the top-level greet function"
    );
    assert!(
        !exports
            .iter()
            .any(|symbol| symbol.kind == tree_hugger::SymbolKind::Method),
        "class methods should not be treated as exported API symbols"
    );
    assert!(
        !exports.iter().any(|symbol| symbol.name == "constructor"),
        "constructors should not be exported as top-level symbols"
    );

    Ok(())
}

#[test]
fn symbol_index_relations_are_scoped_to_owning_symbol() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("sample.ts"))?;
    let index = tree_file.symbol_index_v2()?;

    let greet = index
        .symbols
        .iter()
        .find(|symbol| {
            symbol.identity.name == "greet" && symbol.kind == tree_hugger::SymbolKindV2::Function
        })
        .expect("should find greet function");
    let greet_many = index
        .symbols
        .iter()
        .find(|symbol| symbol.identity.name == "greetMany")
        .expect("should find greetMany function");

    assert!(
        greet
            .relations
            .dependencies
            .iter()
            .any(|dependency| dependency.name == "readFile"),
        "greet should depend on readFile"
    );
    assert!(
        greet_many.relations.dependencies.is_empty(),
        "greetMany should not inherit greet's file-level import dependency"
    );

    Ok(())
}

#[test]
fn stable_ids_ignore_leading_whitespace_changes() -> Result<(), TreeHuggerError> {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "stable.ts",
        "export function greet(): string { return \"hi\"; }\n",
    );

    let first = TreeFile::new(&path)?
        .symbol_records()?
        .into_iter()
        .find(|symbol| symbol.identity.name == "greet")
        .expect("should find greet symbol")
        .id;

    fs::write(
        &path,
        "\n\nexport function greet(): string { return \"hi\"; }\n",
    )
    .unwrap();

    let second = TreeFile::new(&path)?
        .symbol_records()?
        .into_iter()
        .find(|symbol| symbol.identity.name == "greet")
        .expect("should find greet symbol after rewrite")
        .id;

    assert_eq!(first, second, "stable ids should ignore leading whitespace");
    Ok(())
}

#[test]
fn detects_tsx_as_typescript() {
    assert_eq!(
        ProgrammingLanguage::from_extension("tsx"),
        Some(ProgrammingLanguage::TypeScript)
    );
    assert!(
        ProgrammingLanguage::tree_sitter_language_for_extension("tsx").is_some(),
        "tsx should resolve to a tree-sitter language"
    );
}

// ============================================================================
// Comprehensive type distinction tests for all typed languages
// ============================================================================

#[test]
fn distinguishes_java_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.java"))?;
    let symbols = tree_file.symbols()?;

    // Class should be Class, so class filtering is consistent across languages
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point class");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Class,
        "Java class should be SymbolKind::Class"
    );

    // Interface should be Interface
    let service = symbols.iter().find(|s| s.name == "GreetingService");
    assert!(service.is_some(), "should find GreetingService interface");
    assert_eq!(
        service.unwrap().kind,
        tree_hugger::SymbolKind::Interface,
        "Java interface should be SymbolKind::Interface"
    );

    // Enum should be Enum
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "Java enum should be SymbolKind::Enum"
    );

    // Record should be Type (Java records are a type mechanism)
    let person = symbols.iter().find(|s| s.name == "Person");
    assert!(person.is_some(), "should find Person record");
    assert_eq!(
        person.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "Java record should be SymbolKind::Type"
    );

    Ok(())
}

#[test]
fn distinguishes_c_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.c"))?;
    let symbols = tree_file.symbols()?;

    // Struct should be Type
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point struct");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "C struct should be SymbolKind::Type"
    );

    // Enum should be Enum
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "C enum should be SymbolKind::Enum"
    );

    // A typedef names another type: TypeAlias
    let alias = symbols.iter().find(|s| s.name == "PointAlias");
    assert!(alias.is_some(), "should find PointAlias typedef");
    assert_eq!(
        alias.unwrap().kind,
        tree_hugger::SymbolKind::TypeAlias,
        "C typedef should be SymbolKind::TypeAlias"
    );

    Ok(())
}

#[test]
fn distinguishes_cpp_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.cpp"))?;
    let symbols = tree_file.symbols()?;

    // Struct should be Type
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point struct");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "C++ struct should be SymbolKind::Type"
    );

    // Class should be Class, as in every language with a class keyword
    let greeter = symbols.iter().find(|s| s.name == "Greeter");
    assert!(greeter.is_some(), "should find Greeter class");
    assert_eq!(
        greeter.unwrap().kind,
        tree_hugger::SymbolKind::Class,
        "C++ class should be SymbolKind::Class"
    );

    // Enum should be Enum
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "C++ enum should be SymbolKind::Enum"
    );

    // Scoped enum (enum class) should also be Enum
    let color = symbols.iter().find(|s| s.name == "Color");
    assert!(color.is_some(), "should find Color enum class");
    assert_eq!(
        color.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "C++ enum class should be SymbolKind::Enum"
    );

    Ok(())
}

#[test]
fn distinguishes_csharp_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.cs"))?;
    let symbols = tree_file.symbols()?;

    // Struct should be Type
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point struct");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "C# struct should be SymbolKind::Type"
    );

    // Class should be Class
    let greeter = symbols.iter().find(|s| s.name == "Greeter");
    assert!(greeter.is_some(), "should find Greeter class");
    assert_eq!(
        greeter.unwrap().kind,
        tree_hugger::SymbolKind::Class,
        "C# class should be SymbolKind::Class"
    );

    // Interface should be Interface
    let service = symbols.iter().find(|s| s.name == "IGreetingService");
    assert!(service.is_some(), "should find IGreetingService interface");
    assert_eq!(
        service.unwrap().kind,
        tree_hugger::SymbolKind::Interface,
        "C# interface should be SymbolKind::Interface"
    );

    // Enum should be Enum
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "C# enum should be SymbolKind::Enum"
    );

    // Record should be Type
    let person = symbols.iter().find(|s| s.name == "Person");
    assert!(person.is_some(), "should find Person record");
    assert_eq!(
        person.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "C# record should be SymbolKind::Type"
    );

    Ok(())
}

#[test]
fn distinguishes_swift_types() -> Result<(), TreeHuggerError> {
    // Note: Swift's tree-sitter grammar uses a single `class_declaration` node for
    // struct, class, and enum, with a `declaration_kind` field to differentiate.
    // Fine-grained distinction would require Rust-level handling of this field.
    // For now, all are captured as Type, with protocols captured as Interface.
    let tree_file = TreeFile::new(fixture_path("types.swift"))?;
    let symbols = tree_file.symbols()?;

    // Struct should be Type (Swift grammar limitation - all class_declaration are Type)
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point struct");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "Swift struct should be SymbolKind::Type"
    );

    // Class should be Type (Swift grammar limitation)
    let greeter = symbols.iter().find(|s| s.name == "Greeter");
    assert!(greeter.is_some(), "should find Greeter class");
    assert_eq!(
        greeter.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "Swift class should be SymbolKind::Type (grammar limitation)"
    );

    // Enum should be Type (Swift grammar limitation)
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "Swift enum should be SymbolKind::Type (grammar limitation)"
    );

    // Protocol should be Interface (this works correctly)
    let service = symbols.iter().find(|s| s.name == "GreetingService");
    assert!(service.is_some(), "should find GreetingService protocol");
    assert_eq!(
        service.unwrap().kind,
        tree_hugger::SymbolKind::Interface,
        "Swift protocol should be SymbolKind::Interface"
    );

    Ok(())
}

#[test]
fn distinguishes_scala_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.scala"))?;
    let symbols = tree_file.symbols()?;

    // Class should be Class
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point class");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Class,
        "Scala class should be SymbolKind::Class"
    );

    // Trait should be Trait
    let greeter = symbols.iter().find(|s| s.name == "Greeter");
    assert!(greeter.is_some(), "should find Greeter trait");
    assert_eq!(
        greeter.unwrap().kind,
        tree_hugger::SymbolKind::Trait,
        "Scala trait should be SymbolKind::Trait"
    );

    // Object should be Module
    let default_greeter = symbols.iter().find(|s| s.name == "DefaultGreeter");
    assert!(
        default_greeter.is_some(),
        "should find DefaultGreeter object"
    );
    assert_eq!(
        default_greeter.unwrap().kind,
        tree_hugger::SymbolKind::Module,
        "Scala object should be SymbolKind::Module"
    );

    // Enum should be Enum (Scala 3)
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "Scala 3 enum should be SymbolKind::Enum"
    );

    Ok(())
}

#[test]
fn distinguishes_php_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.php"))?;
    let symbols = tree_file.symbols()?;

    // Class should be Class
    let greeter = symbols.iter().find(|s| s.name == "Greeter");
    assert!(greeter.is_some(), "should find Greeter class");
    assert_eq!(
        greeter.unwrap().kind,
        tree_hugger::SymbolKind::Class,
        "PHP class should be SymbolKind::Class"
    );

    // Interface should be Interface
    let service = symbols.iter().find(|s| s.name == "GreetingService");
    assert!(service.is_some(), "should find GreetingService interface");
    assert_eq!(
        service.unwrap().kind,
        tree_hugger::SymbolKind::Interface,
        "PHP interface should be SymbolKind::Interface"
    );

    // Trait should be Trait
    let greeting_trait = symbols.iter().find(|s| s.name == "GreetingTrait");
    assert!(greeting_trait.is_some(), "should find GreetingTrait trait");
    assert_eq!(
        greeting_trait.unwrap().kind,
        tree_hugger::SymbolKind::Trait,
        "PHP trait should be SymbolKind::Trait"
    );

    // Enum should be Enum (PHP 8.1+)
    let status = symbols.iter().find(|s| s.name == "Status");
    assert!(status.is_some(), "should find Status enum");
    assert_eq!(
        status.unwrap().kind,
        tree_hugger::SymbolKind::Enum,
        "PHP enum should be SymbolKind::Enum"
    );

    Ok(())
}

#[test]
fn distinguishes_go_types() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("types.go"))?;
    let symbols = tree_file.symbols()?;

    // Struct should be Type (Go uses type for all type definitions)
    let point = symbols.iter().find(|s| s.name == "Point");
    assert!(point.is_some(), "should find Point struct");
    assert_eq!(
        point.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "Go struct should be SymbolKind::Type"
    );

    // Interface should also be Type (Go doesn't distinguish at AST level)
    // This is expected behavior for Go - the type keyword is used for both
    let service = symbols.iter().find(|s| s.name == "GreetingService");
    assert!(service.is_some(), "should find GreetingService interface");
    assert_eq!(
        service.unwrap().kind,
        tree_hugger::SymbolKind::Type,
        "Go interface should be SymbolKind::Type (Go uses 'type' for all)"
    );

    Ok(())
}

// ============================================================================
// Type metadata extraction regression tests
// Bug: Types were showing without field/variant information (e.g., "type Point"
// instead of "type Point { x: int, y: int }").
// ============================================================================

#[test]
fn extracts_java_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: Java classes should have field metadata
    let tree_file = TreeFile::new(fixture_path("types.java"))?;
    let symbols = tree_file.symbols()?;

    // Class should have fields
    let point = symbols
        .iter()
        .find(|s| s.name == "Point")
        .expect("should find Point class");
    let meta = point
        .type_metadata
        .as_ref()
        .expect("Point should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Point should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "x"),
        "Point should have field x"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "y"),
        "Point should have field y"
    );

    // Enum should have variants
    let status = symbols
        .iter()
        .find(|s| s.name == "Status")
        .expect("should find Status enum");
    let meta = status
        .type_metadata
        .as_ref()
        .expect("Status should have type_metadata");
    assert!(
        meta.variants.len() >= 3,
        "Status should have at least 3 variants"
    );
    assert!(
        meta.variants.iter().any(|v| v.name == "SUCCESS"),
        "Status should have SUCCESS variant"
    );

    // Record should have fields (components)
    let person = symbols
        .iter()
        .find(|s| s.name == "Person")
        .expect("should find Person record");
    let meta = person
        .type_metadata
        .as_ref()
        .expect("Person should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Person should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "name"),
        "Person should have field name"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "age"),
        "Person should have field age"
    );

    Ok(())
}

#[test]
fn extracts_c_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: C structs should have field metadata
    let tree_file = TreeFile::new(fixture_path("types.c"))?;
    let symbols = tree_file.symbols()?;

    // Struct should have fields
    let point = symbols
        .iter()
        .find(|s| s.name == "Point" && s.kind == tree_hugger::SymbolKind::Type)
        .expect("should find Point struct");
    let meta = point
        .type_metadata
        .as_ref()
        .expect("Point should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Point should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "x"),
        "Point should have field x"
    );

    // Enum should have variants
    let status = symbols
        .iter()
        .find(|s| s.name == "Status")
        .expect("should find Status enum");
    let meta = status
        .type_metadata
        .as_ref()
        .expect("Status should have type_metadata");
    assert!(
        meta.variants.len() >= 3,
        "Status should have at least 3 variants"
    );
    assert!(
        meta.variants.iter().any(|v| v.name == "SUCCESS"),
        "Status should have SUCCESS variant"
    );

    Ok(())
}

#[test]
fn extracts_cpp_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: C++ classes/structs should have field metadata
    let tree_file = TreeFile::new(fixture_path("types.cpp"))?;
    let symbols = tree_file.symbols()?;

    // Struct should have fields
    let point = symbols
        .iter()
        .find(|s| s.name == "Point")
        .expect("should find Point struct");
    let meta = point
        .type_metadata
        .as_ref()
        .expect("Point should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Point should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "x"),
        "Point should have field x"
    );

    // Class should have fields
    let greeter = symbols
        .iter()
        .find(|s| s.name == "Greeter")
        .expect("should find Greeter class");
    let meta = greeter
        .type_metadata
        .as_ref()
        .expect("Greeter should have type_metadata");
    assert!(
        meta.fields.iter().any(|f| f.name == "prefix"),
        "Greeter should have field prefix"
    );

    // Enum should have variants
    let status = symbols
        .iter()
        .find(|s| s.name == "Status")
        .expect("should find Status enum");
    let meta = status
        .type_metadata
        .as_ref()
        .expect("Status should have type_metadata");
    assert!(
        meta.variants.len() >= 3,
        "Status should have at least 3 variants"
    );

    Ok(())
}

#[test]
fn extracts_csharp_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: C# types should have field/variant metadata
    let tree_file = TreeFile::new(fixture_path("types.cs"))?;
    let symbols = tree_file.symbols()?;

    // Struct should have fields
    let point = symbols
        .iter()
        .find(|s| s.name == "Point")
        .expect("should find Point struct");
    let meta = point
        .type_metadata
        .as_ref()
        .expect("Point should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Point should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "X"),
        "Point should have field X"
    );

    // Enum should have variants
    let status = symbols
        .iter()
        .find(|s| s.name == "Status")
        .expect("should find Status enum");
    let meta = status
        .type_metadata
        .as_ref()
        .expect("Status should have type_metadata");
    assert!(
        meta.variants.len() >= 3,
        "Status should have at least 3 variants"
    );
    assert!(
        meta.variants.iter().any(|v| v.name == "Success"),
        "Status should have Success variant"
    );

    // Type metadata lists only fields and properties.
    assert_method_is_a_member_not_a_field(&symbols, "IGreetingService", "Greet");

    // Record should have fields
    let person = symbols
        .iter()
        .find(|s| s.name == "Person")
        .expect("should find Person record");
    let meta = person
        .type_metadata
        .as_ref()
        .expect("Person should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Person should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "Name"),
        "Person should have field Name"
    );

    Ok(())
}

#[test]
fn extracts_swift_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: Swift types should have field metadata
    let tree_file = TreeFile::new(fixture_path("types.swift"))?;
    let symbols = tree_file.symbols()?;

    // Struct should have fields
    let point = symbols
        .iter()
        .find(|s| s.name == "Point")
        .expect("should find Point struct");
    let meta = point
        .type_metadata
        .as_ref()
        .expect("Point should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Point should have at least 2 fields"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "x"),
        "Point should have field x"
    );

    // Class should have fields
    let greeter = symbols
        .iter()
        .find(|s| s.name == "Greeter")
        .expect("should find Greeter class");
    let meta = greeter
        .type_metadata
        .as_ref()
        .expect("Greeter should have type_metadata");
    assert!(
        meta.fields.iter().any(|f| f.name == "prefix"),
        "Greeter should have field prefix"
    );

    // Type metadata lists only fields and properties.
    assert_method_is_a_member_not_a_field(&symbols, "GreetingService", "greet");

    Ok(())
}

#[test]
fn extracts_scala_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: Scala types should have field/method metadata
    let tree_file = TreeFile::new(fixture_path("types.scala"))?;
    let symbols = tree_file.symbols()?;

    // Class should have parameters as fields
    let point = symbols
        .iter()
        .find(|s| s.name == "Point")
        .expect("should find Point class");
    let meta = point
        .type_metadata
        .as_ref()
        .expect("Point should have type_metadata");
    assert!(
        meta.fields.len() >= 2,
        "Point should have at least 2 class parameters"
    );
    assert!(
        meta.fields.iter().any(|f| f.name == "x"),
        "Point should have parameter x"
    );

    // Type metadata lists only fields and properties.
    assert_method_is_a_member_not_a_field(&symbols, "Greeter", "greet");

    Ok(())
}

#[test]
fn extracts_php_type_metadata() -> Result<(), TreeHuggerError> {
    // Regression test: PHP types should have field/variant metadata
    let tree_file = TreeFile::new(fixture_path("types.php"))?;
    let symbols = tree_file.symbols()?;

    // Class should have fields
    let greeter = symbols
        .iter()
        .find(|s| s.name == "Greeter")
        .expect("should find Greeter class");
    let meta = greeter
        .type_metadata
        .as_ref()
        .expect("Greeter should have type_metadata");
    assert!(
        meta.fields.iter().any(|f| f.name == "prefix"),
        "Greeter should have field prefix"
    );

    // Type metadata lists only fields and properties.
    assert_method_is_a_member_not_a_field(&symbols, "GreetingService", "greet");

    // Enum should have variants
    let status = symbols
        .iter()
        .find(|s| s.name == "Status")
        .expect("should find Status enum");
    let meta = status
        .type_metadata
        .as_ref()
        .expect("Status should have type_metadata");
    assert!(
        meta.variants.len() >= 3,
        "Status should have at least 3 variants"
    );
    assert!(
        meta.variants.iter().any(|v| v.name == "Success"),
        "Status should have Success variant"
    );

    Ok(())
}

#[test]
fn c_enum_not_duplicated() -> Result<(), TreeHuggerError> {
    // Regression test: C enums should only appear once, not duplicated per enumerator
    let tree_file = TreeFile::new(fixture_path("types.c"))?;
    let symbols = tree_file.symbols()?;

    let status_count = symbols.iter().filter(|s| s.name == "Status").count();
    assert_eq!(
        status_count, 1,
        "C enum should only appear once, not duplicated (found {status_count})"
    );

    Ok(())
}

#[test]
fn cpp_enum_not_duplicated() -> Result<(), TreeHuggerError> {
    // Regression test: C++ enums should only appear once, not duplicated per enumerator
    let tree_file = TreeFile::new(fixture_path("types.cpp"))?;
    let symbols = tree_file.symbols()?;

    let status_count = symbols.iter().filter(|s| s.name == "Status").count();
    assert_eq!(
        status_count, 1,
        "C++ enum should only appear once, not duplicated (found {status_count})"
    );

    let color_count = symbols.iter().filter(|s| s.name == "Color").count();
    assert_eq!(
        color_count, 1,
        "C++ enum class should only appear once, not duplicated (found {color_count})"
    );

    Ok(())
}

// ============================================================================
// Regression tests for consistent function signature extraction across languages
// Bug: Function signatures were only extracted for Rust, TypeScript, Go, Python.
// Other languages (PHP, Java, C, C++, C#, Swift, Scala) showed only names.
// ============================================================================

#[test]
fn extracts_php_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: PHP functions should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.php"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("string"),
        "PHP function return type should be extracted"
    );

    // Check parameters
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("string"),
        "PHP parameter type should be extracted"
    );

    // Check default value
    assert!(sig.parameters.len() >= 2, "should have multiple parameters");
    assert_eq!(
        sig.parameters[1].default_value.as_deref(),
        Some("25"),
        "PHP default value should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_java_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: Java methods should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.java"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Method)
        .expect("should find greet method");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("String"),
        "Java method return type should be extracted"
    );

    // Check parameters
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("String"),
        "Java parameter type should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_c_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: C functions should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.c"))?;
    let symbols = tree_file.symbols()?;

    let add = symbols
        .iter()
        .find(|s| s.name == "add" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find add function");

    let sig = add.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("int"),
        "C function return type should be extracted"
    );

    // Check parameters
    assert_eq!(sig.parameters.len(), 2, "should have 2 parameters");
    assert_eq!(sig.parameters[0].name, "a");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("int"),
        "C parameter type should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_cpp_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: C++ functions should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.cpp"))?;
    let symbols = tree_file.symbols()?;

    let add = symbols
        .iter()
        .find(|s| s.name == "add" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find add function");

    let sig = add.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("int"),
        "C++ function return type should be extracted"
    );

    // Check parameters
    assert_eq!(sig.parameters.len(), 2, "should have 2 parameters");
    assert_eq!(sig.parameters[0].name, "a");
    assert_eq!(sig.parameters[1].name, "b");

    Ok(())
}

#[test]
fn extracts_csharp_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: C# methods should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.cs"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "Greet" && s.kind == tree_hugger::SymbolKind::Method)
        .expect("should find Greet method");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("string"),
        "C# method return type should be extracted"
    );

    // Check parameters
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("string"),
        "C# parameter type should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_swift_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: Swift functions should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.swift"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("String"),
        "Swift function return type should be extracted"
    );

    // Check parameters
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("String"),
        "Swift parameter type should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_scala_function_signature() -> Result<(), TreeHuggerError> {
    // Regression test: Scala functions should have parameters and return types extracted
    let tree_file = TreeFile::new(fixture_path("signatures.scala"))?;
    let symbols = tree_file.symbols()?;

    let greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find greet function");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("String"),
        "Scala function return type should be extracted"
    );

    // Check parameters
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(
        sig.parameters[0].type_annotation.as_deref(),
        Some("String"),
        "Scala parameter type should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_scala_default_parameters() -> Result<(), TreeHuggerError> {
    // Regression test: Scala default parameter values should be extracted
    let tree_file = TreeFile::new(fixture_path("signatures.scala"))?;
    let symbols = tree_file.symbols()?;

    let greet_with_prefix = symbols
        .iter()
        .find(|s| s.name == "greetWithPrefix")
        .expect("should find greetWithPrefix function");

    let sig = greet_with_prefix
        .signature
        .as_ref()
        .expect("should have signature");

    assert!(sig.parameters.len() >= 2, "should have 2 parameters");
    assert_eq!(
        sig.parameters[1].default_value.as_deref(),
        Some("\"Hello\""),
        "Scala default value should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_swift_multiple_parameters() -> Result<(), TreeHuggerError> {
    // Regression test: Swift functions with multiple parameters should extract all
    let tree_file = TreeFile::new(fixture_path("signatures.swift"))?;
    let symbols = tree_file.symbols()?;

    let greet_with_age = symbols
        .iter()
        .find(|s| s.name == "greetWithAge")
        .expect("should find greetWithAge function");

    let sig = greet_with_age
        .signature
        .as_ref()
        .expect("should have signature");

    assert_eq!(sig.parameters.len(), 2, "should have 2 parameters");
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(sig.parameters[0].type_annotation.as_deref(), Some("String"));
    assert_eq!(sig.parameters[1].name, "age");
    assert_eq!(sig.parameters[1].type_annotation.as_deref(), Some("Int"));

    Ok(())
}

// ============================================================================
// Visibility modifier extraction tests
// ============================================================================

#[test]
fn extracts_typescript_visibility_modifiers() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript methods should have visibility modifiers extracted
    let tree_file = TreeFile::new(fixture_path("arrows.ts"))?;
    let symbols = tree_file.symbols()?;

    // Find the public greet method
    let public_greet = symbols
        .iter()
        .find(|s| s.name == "greet" && s.kind == tree_hugger::SymbolKind::Method)
        .expect("should find public greet method");

    assert!(public_greet.signature.is_some(), "should have signature");
    assert_eq!(
        public_greet.visibility,
        Some(tree_hugger::Visibility::Public),
        "TypeScript public method should have Public visibility"
    );

    // Find the protected formatName method
    let protected_method = symbols
        .iter()
        .find(|s| s.name == "formatName")
        .expect("should find protected formatName method");

    assert!(protected_method.signature.is_some(), "should have signature");
    assert_eq!(
        protected_method.visibility,
        Some(tree_hugger::Visibility::Protected),
        "TypeScript protected method should have Protected visibility"
    );

    // Find the private log method
    let private_method = symbols
        .iter()
        .find(|s| s.name == "log")
        .expect("should find private log method");

    assert!(private_method.signature.is_some(), "should have signature");
    assert_eq!(
        private_method.visibility,
        Some(tree_hugger::Visibility::Private),
        "TypeScript private method should have Private visibility"
    );

    Ok(())
}

#[test]
fn infers_csharp_interface_method_visibility() -> Result<(), TreeHuggerError> {
    // C# interface members are implicitly public
    let tree_file = TreeFile::new(fixture_path("types.cs"))?;
    let symbols = tree_file.symbols()?;

    // Find the interface method (line 19)
    let interface_method = symbols
        .iter()
        .find(|s| {
            s.name == "Greet"
                && s.kind == tree_hugger::SymbolKind::Method
                && s.range.start_line == 19
        })
        .expect("should find Greet method in interface");

    assert!(interface_method.signature.is_some(), "interface method should have signature");
    assert_eq!(
        interface_method.visibility,
        Some(tree_hugger::Visibility::Public),
        "C# interface method should have inferred Public visibility"
    );

    Ok(())
}

#[test]
fn infers_java_interface_method_visibility() -> Result<(), TreeHuggerError> {
    // Java interface members are implicitly public
    let tree_file = TreeFile::new(fixture_path("types.java"))?;
    let symbols = tree_file.symbols()?;

    // Find the interface method (line 18)
    let interface_method = symbols
        .iter()
        .find(|s| {
            s.name == "greet"
                && s.kind == tree_hugger::SymbolKind::Method
                && s.range.start_line == 18
        })
        .expect("should find greet method in interface");

    assert!(interface_method.signature.is_some(), "interface method should have signature");
    assert_eq!(
        interface_method.visibility,
        Some(tree_hugger::Visibility::Public),
        "Java interface method should have inferred Public visibility"
    );

    Ok(())
}

// ============================================================================
// Arrow function extraction tests
// ============================================================================

#[test]
fn extracts_typescript_arrow_function_signatures() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript arrow functions should have signatures extracted
    let tree_file = TreeFile::new(fixture_path("arrows.ts"))?;
    let symbols = tree_file.symbols()?;

    // Find the greet arrow function (line 2)
    let greet = symbols
        .iter()
        .find(|s| {
            s.name == "greet"
                && s.kind == tree_hugger::SymbolKind::Function
                && s.range.start_line == 2
        })
        .expect("should find greet arrow function");

    let sig = greet
        .signature
        .as_ref()
        .expect("arrow function should have signature");
    assert_eq!(
        sig.return_type.as_deref(),
        Some("string"),
        "Arrow function return type should be extracted"
    );
    assert!(
        !sig.parameters.is_empty(),
        "Arrow function should have parameters"
    );
    assert_eq!(sig.parameters[0].name, "name");
    assert_eq!(sig.parameters[0].type_annotation.as_deref(), Some("string"));

    Ok(())
}

#[test]
fn extracts_typescript_arrow_function_with_multiple_params() -> Result<(), TreeHuggerError> {
    // Regression test: Arrow functions with multiple parameters
    let tree_file = TreeFile::new(fixture_path("arrows.ts"))?;
    let symbols = tree_file.symbols()?;

    let add = symbols
        .iter()
        .find(|s| s.name == "add" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find add arrow function");

    let sig = add.signature.as_ref().expect("should have signature");
    assert_eq!(sig.parameters.len(), 2, "should have 2 parameters");
    assert_eq!(sig.parameters[0].name, "a");
    assert_eq!(sig.parameters[0].type_annotation.as_deref(), Some("number"));
    assert_eq!(sig.parameters[1].name, "b");
    assert_eq!(sig.parameters[1].type_annotation.as_deref(), Some("number"));

    Ok(())
}

#[test]
fn extracts_typescript_arrow_function_with_rest_params() -> Result<(), TreeHuggerError> {
    // Regression test: Arrow functions with rest parameters
    let tree_file = TreeFile::new(fixture_path("arrows.ts"))?;
    let symbols = tree_file.symbols()?;

    let sum = symbols
        .iter()
        .find(|s| s.name == "sum" && s.kind == tree_hugger::SymbolKind::Function)
        .expect("should find sum arrow function");

    let sig = sum.signature.as_ref().expect("should have signature");
    assert!(!sig.parameters.is_empty(), "should have parameters");
    assert_eq!(sig.parameters[0].name, "numbers");
    assert!(
        sig.parameters[0].is_variadic,
        "rest parameter should be marked as variadic"
    );

    Ok(())
}

#[test]
fn extracts_javascript_arrow_function_signatures() -> Result<(), TreeHuggerError> {
    // Regression test: JavaScript arrow functions should have signatures extracted
    let tree_file = TreeFile::new(fixture_path("arrows.js"))?;
    let symbols = tree_file.symbols()?;

    // Find the greet arrow function
    let greet = symbols
        .iter()
        .find(|s| {
            s.name == "greet"
                && s.kind == tree_hugger::SymbolKind::Function
                && s.range.start_line == 2
        })
        .expect("should find greet arrow function");

    let sig = greet
        .signature
        .as_ref()
        .expect("arrow function should have signature");
    assert!(
        !sig.parameters.is_empty(),
        "Arrow function should have parameters"
    );
    assert_eq!(sig.parameters[0].name, "name");

    Ok(())
}

// ============================================================================
// Static method detection tests
// These tests ensure is_static is correctly detected for methods in various languages.
// ============================================================================

#[test]
fn detects_java_static_methods() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("signatures.java"))?;
    let symbols = tree_file.symbols()?;

    // Find the static method printGreeting
    let print_greeting = symbols
        .iter()
        .find(|s| s.name == "printGreeting")
        .expect("should find printGreeting method");

    let sig = print_greeting
        .signature
        .as_ref()
        .expect("should have signature");
    assert!(sig.is_static, "printGreeting should be marked as static");

    // Find the instance method greet
    let greet = symbols
        .iter()
        .find(|s| s.name == "greet")
        .expect("should find greet method");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert!(!sig.is_static, "greet should not be marked as static");

    Ok(())
}

#[test]
fn detects_csharp_static_methods() -> Result<(), TreeHuggerError> {
    let tree_file = TreeFile::new(fixture_path("signatures.cs"))?;
    let symbols = tree_file.symbols()?;

    // Find the static method PrintGreeting (inside Greeter class, line 32)
    let print_greeting = symbols
        .iter()
        .find(|s| s.name == "PrintGreeting" && s.range.start_line > 30)
        .expect("should find PrintGreeting method");

    let sig = print_greeting
        .signature
        .as_ref()
        .expect("should have signature");
    assert!(sig.is_static, "PrintGreeting should be marked as static");

    // Find the instance method Greet inside Greeter class (line 20, not the static one at line 4)
    let greet = symbols
        .iter()
        .find(|s| s.name == "Greet" && s.range.start_line > 15 && s.range.start_line < 25)
        .expect("should find Greet method");

    let sig = greet.signature.as_ref().expect("should have signature");
    assert!(
        !sig.is_static,
        "instance Greet should not be marked as static"
    );

    // Also check the top-level static function at line 4
    let top_level_greet = symbols
        .iter()
        .find(|s| s.name == "Greet" && s.range.start_line < 10)
        .expect("should find top-level Greet function");

    let sig = top_level_greet
        .signature
        .as_ref()
        .expect("should have signature");
    assert!(
        sig.is_static,
        "top-level Greet function should be marked as static"
    );

    Ok(())
}

// ============================================================================
// Regression tests for import metadata extraction
// Bug: Imports only showed symbol names without source module or alias info.
// Example: "- com [1:9]" instead of "- com from com.example [1:9]"
// ============================================================================

#[test]
fn extracts_typescript_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript imports should have source module extracted
    let tree_file = TreeFile::new(fixture_path("imports.ts"))?;
    let imports = tree_file.imported_symbols()?;

    // Find the simple import: `import { readFile } from "fs"`
    let read_file = imports
        .iter()
        .find(|i| i.name == "readFile" && i.range.start_line == 4)
        .expect("should find readFile import");

    assert_eq!(
        read_file.source.as_deref(),
        Some("fs"),
        "TypeScript import source should be extracted"
    );
    assert!(
        read_file.alias.is_none(),
        "Non-aliased import should not have alias"
    );

    Ok(())
}

#[test]
fn extracts_typescript_aliased_import() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript aliased imports should capture original name and alias
    // Tests: `import { readFile as read, writeFile as write } from "fs/promises"`
    let tree_file = TreeFile::new(fixture_path("imports.ts"))?;
    let imports = tree_file.imported_symbols()?;

    // Test first aliased import: readFile as read
    let read = imports
        .iter()
        .find(|i| i.name == "read")
        .expect("should find 'read' alias import");

    assert_eq!(
        read.source.as_deref(),
        Some("fs/promises"),
        "Aliased import should have source"
    );
    assert_eq!(
        read.original_name.as_deref(),
        Some("readFile"),
        "Aliased import should have original name"
    );
    assert_eq!(
        read.alias.as_deref(),
        Some("read"),
        "Aliased import should have alias"
    );

    // Test second aliased import: writeFile as write
    let write = imports
        .iter()
        .find(|i| i.name == "write")
        .expect("should find 'write' alias import");

    assert_eq!(
        write.source.as_deref(),
        Some("fs/promises"),
        "Second aliased import should have same source"
    );
    assert_eq!(
        write.original_name.as_deref(),
        Some("writeFile"),
        "Second aliased import should have original name"
    );
    assert_eq!(
        write.alias.as_deref(),
        Some("write"),
        "Second aliased import should have alias"
    );

    Ok(())
}

#[test]
fn extracts_multiple_imports_from_same_source() -> Result<(), TreeHuggerError> {
    // Regression test: Multiple symbols imported from the same source should all
    // have the correct source. Tests: `import { join, resolve } from "path"`
    let tree_file = TreeFile::new(fixture_path("imports.ts"))?;
    let imports = tree_file.imported_symbols()?;

    let join = imports
        .iter()
        .find(|i| i.name == "join")
        .expect("should find 'join' import");

    let resolve = imports
        .iter()
        .find(|i| i.name == "resolve")
        .expect("should find 'resolve' import");

    // Both should have the same source
    assert_eq!(
        join.source.as_deref(),
        Some("path"),
        "First import should have source"
    );
    assert_eq!(
        resolve.source.as_deref(),
        Some("path"),
        "Second import should have same source"
    );

    // Neither should have alias (they're not aliased)
    assert!(
        join.alias.is_none(),
        "Non-aliased import should not have alias"
    );
    assert!(
        resolve.alias.is_none(),
        "Non-aliased import should not have alias"
    );

    Ok(())
}

#[test]
fn extracts_typescript_namespace_import() -> Result<(), TreeHuggerError> {
    // Regression test: TypeScript namespace imports should be captured
    let tree_file = TreeFile::new(fixture_path("imports.ts"))?;
    let imports = tree_file.imported_symbols()?;

    // Find the namespace import: `import * as path from "path"`
    let path = imports
        .iter()
        .find(|i| i.name == "path" && i.original_name.as_deref() == Some("*"))
        .expect("should find namespace import");

    assert_eq!(
        path.source.as_deref(),
        Some("path"),
        "Namespace import should have source"
    );
    assert_eq!(
        path.original_name.as_deref(),
        Some("*"),
        "Namespace import should have '*' as original name"
    );
    assert_eq!(
        path.alias.as_deref(),
        Some("path"),
        "Namespace import should have alias"
    );

    Ok(())
}

#[test]
fn extracts_python_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: Python imports should have source module extracted
    let tree_file = TreeFile::new(fixture_path("imports.py"))?;
    let imports = tree_file.imported_symbols()?;

    // Find the simple import: `import os`
    let os = imports
        .iter()
        .find(|i| i.name == "os")
        .expect("should find os import");

    assert_eq!(
        os.source.as_deref(),
        Some("os"),
        "Python simple import should have source (same as name)"
    );

    Ok(())
}

#[test]
fn extracts_python_aliased_import() -> Result<(), TreeHuggerError> {
    // Regression test: Python aliased imports should capture original and alias
    // Tests: `import numpy as np` and `from collections import OrderedDict as OD`
    let tree_file = TreeFile::new(fixture_path("imports.py"))?;
    let imports = tree_file.imported_symbols()?;

    // Test `import numpy as np`
    let np = imports
        .iter()
        .find(|i| i.name == "np")
        .expect("should find np alias import");

    assert_eq!(
        np.source.as_deref(),
        Some("numpy"),
        "Aliased module import should have original module as source"
    );
    assert_eq!(
        np.original_name.as_deref(),
        Some("numpy"),
        "Aliased module import should have original name"
    );
    assert_eq!(
        np.alias.as_deref(),
        Some("np"),
        "Aliased module import should have alias"
    );

    // Test `from collections import OrderedDict as OD`
    let od = imports
        .iter()
        .find(|i| i.name == "OD")
        .expect("should find OD alias import");

    assert_eq!(
        od.source.as_deref(),
        Some("collections"),
        "Aliased from import should have module as source"
    );
    assert_eq!(
        od.original_name.as_deref(),
        Some("OrderedDict"),
        "Aliased from import should have original name"
    );
    assert_eq!(
        od.alias.as_deref(),
        Some("OD"),
        "Aliased from import should have alias"
    );

    Ok(())
}

#[test]
fn extracts_python_multiple_imports_from_same_source() -> Result<(), TreeHuggerError> {
    // Regression test: Multiple symbols from same source should all have correct source
    // Tests: `from typing import Optional, List`
    let tree_file = TreeFile::new(fixture_path("imports.py"))?;
    let imports = tree_file.imported_symbols()?;

    let optional = imports
        .iter()
        .find(|i| i.name == "Optional")
        .expect("should find Optional import");

    let list = imports
        .iter()
        .find(|i| i.name == "List")
        .expect("should find List import");

    assert_eq!(
        optional.source.as_deref(),
        Some("typing"),
        "First import should have source"
    );
    assert_eq!(
        list.source.as_deref(),
        Some("typing"),
        "Second import should have same source"
    );

    // Neither should have alias
    assert!(
        optional.alias.is_none(),
        "Non-aliased import should not have alias"
    );
    assert!(
        list.alias.is_none(),
        "Non-aliased import should not have alias"
    );

    Ok(())
}

#[test]
fn extracts_rust_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: Rust use statements should have source module extracted
    let tree_file = TreeFile::new(fixture_path("imports.rs"))?;
    let imports = tree_file.imported_symbols()?;

    // Find: `use std::collections::HashMap`
    let hash_map = imports
        .iter()
        .find(|i| i.name == "HashMap")
        .expect("should find HashMap import");

    assert_eq!(
        hash_map.source.as_deref(),
        Some("std::collections"),
        "Rust use should have module path as source"
    );

    // Find: `use std::process::{Child, Command, Stdio}`
    let child = imports
        .iter()
        .find(|i| i.name == "Child")
        .expect("should find Child import");

    assert_eq!(
        child.source.as_deref(),
        Some("std::process"),
        "Rust grouped use should have module path as source"
    );

    Ok(())
}

#[test]
fn extracts_rust_aliased_import() -> Result<(), TreeHuggerError> {
    // Regression test: Rust aliased imports should capture original name
    let tree_file = TreeFile::new(fixture_path("imports.rs"))?;
    let imports = tree_file.imported_symbols()?;

    // Find: `use std::io::Read as IoRead`
    let io_read = imports
        .iter()
        .find(|i| i.name == "IoRead")
        .expect("should find IoRead alias import");

    assert!(
        io_read.source.is_some(),
        "Aliased Rust import should have source"
    );
    assert!(
        io_read.original_name.is_some(),
        "Aliased Rust import should have original name"
    );
    assert_eq!(
        io_read.alias.as_deref(),
        Some("IoRead"),
        "Aliased Rust import should have alias"
    );

    Ok(())
}

#[test]
fn extracts_javascript_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: JavaScript imports should have source module extracted
    let tree_file = TreeFile::new(fixture_path("sample.js"))?;
    let imports = tree_file.imported_symbols()?;

    let read_file = imports
        .iter()
        .find(|i| i.name == "readFile")
        .expect("should find readFile import");

    assert_eq!(
        read_file.source.as_deref(),
        Some("fs"),
        "JavaScript import source should be extracted"
    );

    Ok(())
}

#[test]
fn extracts_go_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: Go imports should have source path extracted
    let tree_file = TreeFile::new(fixture_path("imports.go"))?;
    let imports = tree_file.imported_symbols()?;

    // Find simple import: `import "fmt"`
    let fmt = imports
        .iter()
        .find(|i| i.name == "fmt")
        .expect("should find fmt import");

    assert_eq!(
        fmt.source.as_deref(),
        Some("fmt"),
        "Go simple import should have source"
    );

    // Find import from grouped imports
    let os = imports
        .iter()
        .find(|i| i.name == "os")
        .expect("should find os import");

    assert_eq!(
        os.source.as_deref(),
        Some("os"),
        "Go grouped import should have source"
    );

    Ok(())
}

#[test]
fn extracts_go_aliased_import() -> Result<(), TreeHuggerError> {
    // Regression test: Go aliased imports should capture alias and original
    let tree_file = TreeFile::new(fixture_path("imports.go"))?;
    let imports = tree_file.imported_symbols()?;

    // Find aliased import: `import alias "path/filepath"`
    let alias = imports
        .iter()
        .find(|i| i.name == "alias")
        .expect("should find alias import");

    assert_eq!(
        alias.source.as_deref(),
        Some("path/filepath"),
        "Aliased Go import should have source"
    );
    assert_eq!(
        alias.original_name.as_deref(),
        Some("filepath"),
        "Aliased Go import should have original name"
    );
    assert_eq!(
        alias.alias.as_deref(),
        Some("alias"),
        "Aliased Go import should have alias"
    );

    Ok(())
}

#[test]
fn extracts_java_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: Java imports should have package path extracted
    let tree_file = TreeFile::new(fixture_path("imports.java"))?;
    let imports = tree_file.imported_symbols()?;

    // Find: `import java.util.List`
    let list = imports
        .iter()
        .find(|i| i.name == "List")
        .expect("should find List import");

    assert_eq!(
        list.source.as_deref(),
        Some("java.util"),
        "Java import should have package path as source"
    );

    // Verify package declarations are filtered out (no 'com', 'example', 'test')
    assert!(
        !imports
            .iter()
            .any(|i| i.name == "com" || i.name == "example" || i.name == "test"),
        "Java package declarations should not be captured as imports"
    );

    Ok(())
}

#[test]
fn extracts_java_wildcard_import() -> Result<(), TreeHuggerError> {
    // Regression test: Java wildcard imports should be marked as such
    let tree_file = TreeFile::new(fixture_path("imports.java"))?;
    let imports = tree_file.imported_symbols()?;

    // Find: `import java.io.*`
    let io_wildcard = imports
        .iter()
        .find(|i| i.source.as_deref() == Some("java.io") && i.original_name.as_deref() == Some("*"))
        .expect("should find wildcard import");

    assert_eq!(
        io_wildcard.original_name.as_deref(),
        Some("*"),
        "Java wildcard import should have '*' as original name"
    );

    Ok(())
}

#[test]
fn extracts_swift_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: Swift imports should have module name as source
    let tree_file = TreeFile::new(fixture_path("imports.swift"))?;
    let imports = tree_file.imported_symbols()?;

    let foundation = imports
        .iter()
        .find(|i| i.name == "Foundation")
        .expect("should find Foundation import");

    assert_eq!(
        foundation.source.as_deref(),
        Some("Foundation"),
        "Swift import should have module name as source"
    );

    Ok(())
}

#[test]
fn extracts_php_import_source() -> Result<(), TreeHuggerError> {
    // Regression test: PHP use statements should have namespace as source
    let tree_file = TreeFile::new(fixture_path("imports.php"))?;
    let imports = tree_file.imported_symbols()?;

    // Find: `use App\Models\User`
    let user = imports
        .iter()
        .find(|i| i.name == "User")
        .expect("should find User import");

    assert!(
        user.source.is_some(),
        "PHP use statement should have source"
    );

    Ok(())
}

// ============================================================================
// Dead code detection (public API)
// ============================================================================

#[test]
fn dead_code_returns_unreachable_blocks() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "dead.js",
        "function demo() {\n  return 1;\n  const neverReached = 2;\n}\n",
    );

    let tree_file = TreeFile::new(&path).unwrap();
    let dead = tree_file.dead_code();

    assert!(
        !dead.is_empty(),
        "expected an unreachable code block after the return"
    );
    let snippet = dead[0].snippet.as_deref().unwrap_or_default();
    assert!(
        snippet.contains("neverReached"),
        "snippet should capture the unreachable statement, got: {snippet:?}"
    );
}

#[test]
fn dead_code_is_empty_for_clean_file() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(&dir, "clean.rs", "fn demo() -> i32 {\n    1\n}\n");

    let tree_file = TreeFile::new(&path).unwrap();
    assert!(tree_file.dead_code().is_empty());
}

/// One [`TreeFile::dead_code`] case: the file name, which selects the
/// language; the source; and the one-based lines on which each reported block
/// starts. A line a reader can reach but the list names is a false positive,
/// and dead code the list leaves out is a false negative, so both fail.
type DeadCodeCase = (&'static str, &'static str, &'static [usize]);

const DEAD_CODE_CASES: &[DeadCodeCase] = &[
    // A `return` inside a case ends that case; the cases after it and the
    // code after the switch stay reachable.
    (
        "switch.js",
        "function pick(x) {\n  switch (x) {\n    case 1:\n      return \"one\";\n      console.log(\"dead in case\");\n    default:\n      return \"other\";\n  }\n  console.log(\"dead after switch\");\n}\n",
        &[5],
    ),
    (
        "toplevel.js",
        "throw new Error(\"boot\");\nconsole.log(\"dead at top level\");\n",
        &[2],
    ),
    (
        "switch.ts",
        "function pick(x: number): string {\n  switch (x) {\n    case 1:\n      return \"one\";\n      console.log(\"dead in case\");\n    default:\n      return \"other\";\n  }\n  console.log(\"dead after switch\");\n}\n",
        &[5],
    ),
    (
        "switch.c",
        "int pick(int x) {\n  switch (x) {\n    case 1:\n      return 1;\n      dead();\n    default:\n      return 0;\n  }\n}\n",
        &[5],
    ),
    (
        "switch.cpp",
        "int pick(int x) {\n  switch (x) {\n    case 1:\n      return 1;\n      dead();\n    default:\n      return 0;\n  }\n}\n",
        &[5],
    ),
    (
        "Switch.cs",
        "class C {\n  int Pick(int x) {\n    switch (x) {\n      case 1: return 1; Dead();\n      default: return 0;\n    }\n  }\n}\n",
        &[4],
    ),
    (
        "Switch.java",
        "class C {\n  int pick(int x) {\n    switch (x) {\n      case 1:\n        return 1;\n        dead();\n      default:\n        return 0;\n    }\n  }\n}\n",
        &[6],
    ),
    (
        "switch.go",
        "package p\n\nfunc pick(x int) string {\n\tswitch x {\n\tcase 1:\n\t\treturn \"one\"\n\t\tprintln(\"dead in case\")\n\t}\n\treturn \"other\"\n}\n\nfunc plain() {\n\treturn\n\tprintln(\"dead\")\n}\n",
        &[7, 14],
    ),
    (
        "match.py",
        "def pick(x):\n    match x:\n        case 1:\n            return 1\n            print(\"dead in case\")\n        case _:\n            return 0\n    return 2\n",
        &[5],
    ),
    // `true || panic!()` never panics, so the statement completes; a
    // `return` in parentheses still leaves the function.
    (
        "short_circuit.rs",
        "fn short_circuit() {\n    let _x = true || panic!(\"never\");\n    after();\n}\nfn always() {\n    let _y = (return);\n    after();\n}\n",
        &[7],
    ),
    // `$ok or exit(1)` runs conditionally; `die` is `exit` by another name.
    (
        "load.php",
        "<?php\nfunction load($ok) {\n  $ok or exit(1);\n  echo \"reachable\";\n  die(\"stop\");\n  echo \"dead after die\";\n  exit;\n  echo \"dead after exit\";\n}\n",
        &[6, 7, 8],
    ),
    (
        "transfers.swift",
        "func f() {\n  fatalError(\"stop\")\n  print(1)\n}\nfunc g() -> Int {\n  return 1\n  print(2)\n}\nfunc h(x: Int) -> Int {\n  switch x {\n  case 1:\n    return 1\n    print(3)\n  default:\n    return 0\n  }\n  print(4)\n}\n",
        &[3, 7, 13],
    ),
    (
        "C.scala",
        "class C {\n  def f(): Int = {\n    return 1\n    2\n  }\n  def g(): Int = {\n    throw new E()\n    2\n  }\n}\n",
        &[4, 8],
    ),
    // `or die` and a loop control with a modifier run conditionally; `die`
    // ends the block, `last` the iteration, and `exit` the file.
    (
        "pick.pl",
        "sub pick {\n    return;\n    print \"dead after return\";\n}\nsub load {\n    open my $fh, \"<\", $file or die \"cannot open\";\n    print \"reachable after or-die\";\n    die \"stop\";\n    print \"dead after die\";\n}\nwhile (1) {\n    last if $x;\n    print \"reachable after conditional last\";\n    next unless $y;\n    print \"reachable after conditional next\";\n    last;\n    print \"dead after last\";\n}\nexit 0;\nprint \"dead at file end\";\n",
        &[3, 9, 17, 20],
    ),
    // `cmd || exit 1` runs conditionally; a `case` arm and a `do` group are
    // blocks of their own, and the script itself is one.
    (
        "script.sh",
        "f() {\n  exit 1\n  echo \"dead after exit\"\n}\ncd /x || exit 1\necho \"reachable after or-exit\"\nwhile test -n \"$x\"; do\n  continue\n  echo \"dead after continue\"\ndone\ncase $x in\n  a) exit 1; echo \"dead in case\";;\n  b) ;;\nesac\necho \"reachable after case\"\nexit 0\necho \"dead at script end\"\n",
        &[3, 9, 12, 17],
    ),
    (
        "script.zsh",
        "f() {\n  exit 1\n  echo \"dead after exit\"\n}\ncd /x || exit 1\necho \"reachable after or-exit\"\nwhile test -n \"$x\"; do\n  continue\n  echo \"dead after continue\"\ndone\ncase $x in\n  a) exit 1; echo \"dead in case\";;\n  b) ;;\nesac\necho \"reachable after case\"\nexit 0\necho \"dead at script end\"\n",
        &[3, 9, 12, 17],
    ),
    // `return` must end a Lua block, so only `break` can have dead code
    // written after it.
    (
        "loop.lua",
        "while true do\n  break\n  local more = 2\nend\n",
        &[3],
    ),
];

fn assert_dead_code_starts_on_lines(case: &DeadCodeCase) {
    let (name, source, lines) = case;
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(&dir, name, source);
    let tree_file = TreeFile::new(&path).unwrap();

    let starts: Vec<usize> = tree_file
        .dead_code()
        .iter()
        .map(|block| block.range.start_line)
        .collect();
    assert_eq!(starts, *lines, "{name}:\n{source}");
}

macro_rules! dead_code_cases {
    ($($name:ident => $index:literal),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                assert_dead_code_starts_on_lines(&DEAD_CODE_CASES[$index]);
            }
        )*
    };
}

dead_code_cases! {
    javascript_switch_case_ends_at_its_return => 0,
    javascript_top_level_throw_reaches_the_end_of_the_file => 1,
    typescript_switch_case_ends_at_its_return => 2,
    c_switch_case_ends_at_its_return => 3,
    cpp_switch_case_ends_at_its_return => 4,
    csharp_switch_section_ends_at_its_return => 5,
    java_switch_group_ends_at_its_return => 6,
    go_cases_and_functions_report_their_own_dead_code => 7,
    python_match_arm_ends_at_its_return => 8,
    rust_short_circuit_operand_does_not_end_its_statement => 9,
    php_die_ends_the_block_but_or_exit_does_not => 10,
    swift_statements_end_at_control_transfers_and_fatal_error => 11,
    scala_block_ends_at_return_or_throw => 12,
    perl_block_ends_at_return_die_and_unconditional_loop_control => 13,
    bash_block_ends_at_a_standalone_exit_command => 14,
    zsh_block_ends_at_a_standalone_exit_command => 15,
    lua_block_ends_at_break => 16,
}

// ============================================================================
// Fallible diagnostics API
// ============================================================================

crate::language_cases::language_tests!(try_diagnostics_succeeds_for_all_languages => check_try_diagnostics_succeeds_for_all_languages);

fn check_try_diagnostics_succeeds_for_all_languages(language: ProgrammingLanguage) {
    // Every fixture's analyzer must run end-to-end; a failing query would now
    // surface as an error rather than a silently empty diagnostic list.
    for entry in fs::read_dir(fixture_path("")).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_file() {
            continue;
        }
        if ProgrammingLanguage::from_path(&path) != Some(language) {
            continue;
        }

        let tree_file = TreeFile::new(&path).unwrap();
        assert!(
            tree_file.try_diagnostics().is_ok(),
            "try_diagnostics should succeed for {}",
            path.display()
        );
        assert!(
            tree_file.try_lint_diagnostics().is_ok(),
            "try_lint_diagnostics should succeed for {}",
            path.display()
        );
    }
}

#[test]
fn semantic_analysis_runs_for_reference_query_languages() {
    // PHP, Perl, and Zsh references queries were broken and silently disabled
    // semantic analysis. They must now compile and run without error.
    for (name, content) in [
        (
            "refs.php",
            "<?php\nfunction foo() {\n    $x = Bar::BAZ;\n}\n",
        ),
        ("refs.pl", "my $x = foo();\nFoo::bar();\n"),
        ("refs.zsh", "foo=1\necho $foo\nmyfunc arg\n"),
    ] {
        let dir = TempDir::new().unwrap();
        let path = create_temp_file(&dir, name, content);
        let tree_file = TreeFile::new(&path).unwrap();
        assert!(
            tree_file.referenced_symbols().is_ok(),
            "referenced_symbols should succeed for {name}"
        );
        assert!(
            tree_file.try_lint_diagnostics().is_ok(),
            "try_lint_diagnostics should succeed for {name}"
        );
    }
}

// ============================================================================
// Forced-language grammar selection
// ============================================================================

#[test]
fn forced_typescript_preserves_tsx_grammar() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "component.tsx",
        "export function App() {\n  return <div className=\"x\">hi</div>;\n}\n",
    );

    // Forcing TypeScript on a .tsx file must still use the TSX grammar so the
    // JSX parses cleanly and the symbol is extracted.
    let tree_file = TreeFile::with_language(&path, Some(ProgrammingLanguage::TypeScript)).unwrap();
    let symbols = tree_file.symbols().unwrap();

    assert!(
        symbols.iter().any(|s| s.name == "App"),
        "expected to extract the App function from forced-TypeScript TSX"
    );
    assert!(
        tree_file.syntax_diagnostics().is_empty(),
        "TSX grammar should parse JSX without syntax errors"
    );
}

/// Type metadata lists only fields and properties: a method declared in an
/// interface, protocol or trait is a standalone method of that type, never a
/// field entry in its metadata.
fn assert_method_is_a_member_not_a_field(
    symbols: &[tree_hugger::SymbolInfo],
    type_name: &str,
    method_name: &str,
) {
    let owner = symbols
        .iter()
        .find(|s| s.name == type_name)
        .unwrap_or_else(|| panic!("should find {type_name}"));
    assert!(
        owner
            .type_metadata
            .as_ref()
            .is_none_or(|meta| meta.fields.iter().all(|f| f.name != method_name)),
        "{type_name} metadata should not list its {method_name} method as a field"
    );
    let method = symbols
        .iter()
        .find(|s| s.name == method_name && s.container_name.as_deref() == Some(type_name))
        .unwrap_or_else(|| panic!("should find {method_name} in {type_name}"));
    assert_eq!(method.kind, tree_hugger::SymbolKind::Method, "{type_name}::{method_name}");
}

/// `(file, source, the referenced (line, column) of `xs`, its declared (line, column))`.
type ReferencedRow = (&'static str, &'static str, &'static [(usize, usize)], &'static [(usize, usize)]);

/// `R6-F3.X1` (diagnostics consumer): the older reference filter behind
/// `referenced_symbols` (and so `unused-symbol`) reads a declaration's
/// `value` field and a TS/JS parameter default as references, while the
/// declared names stay excluded.
#[test]
fn initializer_and_default_values_are_referenced_symbols() {
    let rows: [ReferencedRow; 4] = [
        ("A.java", "class A {\n    int xs = 1; int ys = xs;\n    void g() { int k = xs; }\n}\n", &[(2, 26), (3, 24)], &[(2, 9)]),
        ("a.ts", "const xs = 1;\nexport const k = xs;\nexport function g(a: number = xs) { return a; }\n", &[(2, 18), (3, 31)], &[(1, 7)]),
        ("a.js", "const xs = 1;\nexport class C { f = xs; }\n", &[(2, 22)], &[(1, 7)]),
        ("a.rs", "const xs: i32 = 1;\npub static K: i32 = xs;\n", &[(2, 21)], &[(1, 7)]),
    ];
    for (name, content, reads, declared) in rows {
        let dir = TempDir::new().unwrap();
        let path = create_temp_file(&dir, name, content);
        let references = TreeFile::new(&path).unwrap().referenced_symbols().unwrap();
        let positions: Vec<(usize, usize)> = references
            .iter()
            .filter(|reference| reference.name == "xs")
            .map(|reference| (reference.range.start_line, reference.range.start_column))
            .collect();
        for read in reads {
            assert!(positions.contains(read), "{name}: `xs` at {read:?} missing from {positions:?}");
        }
        for declaration in declared {
            assert!(!positions.contains(declaration), "{name}: declared `xs` at {declaration:?} in {positions:?}");
        }
    }
}

/// `(file, source, the referenced (name, line, column) after line 1)`.
type JavaReferencedRow = (&'static str, &'static str, &'static [(&'static str, usize, usize)]);

/// `(name, original name, alias, source, line, column)` of an import.
type ImportEntry<'a> = (&'a str, Option<&'a str>, Option<&'a str>, Option<&'a str>, usize, usize);

/// `R7-F3` (diagnostics consumer): a qualified Java annotation or module
/// service is read by `referenced_symbols` exactly like its unqualified
/// control, and a file without an `import` imports nothing.
#[test]
fn java_qualified_annotations_and_services_are_referenced_symbols_not_imports() {
    let rows: [JavaReferencedRow; 2] = [
        (
            "G.java",
            "class A {}\n@p.q.A class G {}\n@A class H {}\n",
            &[("p", 2, 2), ("q", 2, 4), ("A", 2, 6), ("A", 3, 2)],
        ),
        (
            "module-info.java",
            "module m {\n    uses C;\n    uses a.b.C;\n    provides C with D;\n    provides a.b.C with d.e.D;\n}\n",
            &[
                ("C", 2, 10),
                ("a", 3, 10),
                ("b", 3, 12),
                ("C", 3, 14),
                ("C", 4, 14),
                ("D", 4, 21),
                ("a", 5, 14),
                ("b", 5, 16),
                ("C", 5, 18),
                ("d", 5, 25),
                ("e", 5, 27),
                ("D", 5, 29),
            ],
        ),
    ];
    for (name, content, expected) in rows {
        let dir = TempDir::new().unwrap();
        let path = create_temp_file(&dir, name, content);
        let tree_file = TreeFile::new(&path).unwrap();

        let imports = tree_file.imported_symbols().unwrap();
        assert!(imports.is_empty(), "{name}: phantom imports {imports:#?}");

        let references = tree_file.referenced_symbols().unwrap();
        let positions: Vec<(&str, usize, usize)> = references
            .iter()
            .filter(|reference| reference.range.start_line > 1)
            .map(|reference| (reference.name.as_str(), reference.range.start_line, reference.range.start_column))
            .collect();
        assert_eq!(positions, expected, "{name}: referenced symbols");
    }
}

/// Public diagnostics references retain every independently expected Java
/// qualified-name read, including all module directive operand roles.
#[test]
fn java_import_context_inventory_keeps_public_referenced_symbols() {
    for &(label, content, reads, expected_imports) in super::symbols_occurrences::JAVA_QUALIFIED_REFERENCE_MATRIX {
        let dir = TempDir::new().unwrap();
        let path = create_temp_file(&dir, "Matrix.java", content);
        let file = TreeFile::new(&path).unwrap();
        let imports = file.imported_symbols().unwrap();
        let imported: Vec<(&str, usize, usize)> = imports.iter().map(|import| {
            (import.name.as_str(), import.range.start_line, import.range.start_column)
        }).collect();
        let expected_imported: Vec<(&str, usize, usize)> = expected_imports.iter().map(|&(name, _, _, line, column)| {
            (name, line as usize, column as usize)
        }).collect();
        assert_eq!(imported, expected_imported, "{label}: imports");
        let references = file.referenced_symbols().unwrap();
        let actual: Vec<(&str, usize, usize)> = references.iter().filter(|reference| {
            reads.iter().any(|&(line, ..)| line as usize == reference.range.start_line)
        }).map(|reference| {
            (reference.name.as_str(), reference.range.start_line, reference.range.start_column)
        }).collect();
        let expected: Vec<(&str, usize, usize)> = reads.iter().map(|&(line, column, name, _, _)| {
            (name, line as usize, column as usize)
        }).collect();
        assert_eq!(actual, expected, "{label}: public referenced_symbols");
    }
}

/// `TreeFile::imported_symbols` reports each commented import of
/// `symbols_occurrences::COMMENTED_IMPORT_MATRIX` (review rows `R8-F1.nn`)
/// exactly: a comment is never the original target, never ends the
/// source path, and never decides whether a path segment is imported.
#[test]
fn commented_imports_report_their_bound_names() {
    super::symbols_occurrences::for_each_import_row(|row| {
        let dir = TempDir::new().unwrap();
        let path = create_temp_file(&dir, &format!("source.{}", row.extension), row.source);
        let file = TreeFile::new(&path).unwrap();
        let imports = file.imported_symbols().unwrap();
        let actual: Vec<super::symbols_occurrences::ExpectedImport<'_>> = imports
            .iter()
            .map(|import| {
                (
                    import.name.as_str(),
                    import.alias.as_deref(),
                    import.original_name.as_deref(),
                    import.source.as_deref(),
                    u32::try_from(import.range.start_line).expect("line"),
                    u32::try_from(import.range.start_column).expect("column"),
                )
            })
            .collect();
        let expected: Vec<super::symbols_occurrences::ExpectedImport<'_>> = row.imports.to_vec();
        assert_eq!(actual, expected, "{}: imported_symbols", row.label);
    });
}

/// `R7-F3.S1`: every C# `using` directive is an import, with its original
/// name only when an alias names a type by name.
#[test]
fn csharp_using_directives_report_every_directive() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "U.cs",
        "using System;\nusing A.B;\nusing static C.D;\nusing E = F.G;\nglobal using H.I;\nusing X = A.B<C>;\nusing unsafe P = int*;\nusing global::System.Text;\nnamespace N { using L = M.N.O; }\n",
    );
    let imports = TreeFile::new(&path).unwrap().imported_symbols().unwrap();
    let observed: Vec<ImportEntry<'_>> = imports
        .iter()
        .map(|import| {
            (
                import.name.as_str(),
                import.original_name.as_deref(),
                import.alias.as_deref(),
                import.source.as_deref(),
                import.range.start_line,
                import.range.start_column,
            )
        })
        .collect();
    assert_eq!(
        observed,
        [
            ("System", None, None, Some("System"), 1, 7),
            ("B", None, None, Some("A.B"), 2, 9),
            ("D", None, None, Some("C.D"), 3, 16),
            ("E", Some("G"), Some("E"), Some("F.G"), 4, 7),
            ("I", None, None, Some("H.I"), 5, 16),
            ("X", Some("B"), Some("X"), Some("A.B<C>"), 6, 7),
            ("P", None, Some("P"), Some("int*"), 7, 14),
            ("Text", None, None, Some("global::System.Text"), 8, 22),
            ("L", Some("O"), Some("L"), Some("M.N.O"), 9, 21),
        ]
    );
}

/// `R7-F3.S7`: a Swift selective import (`import struct Foo.Bar`, every
/// selector keyword) is named by the name it binds, `Bar`, at that token,
/// with its path as `source`; a whole-module import keeps its path as both.
#[test]
fn swift_selective_imports_report_their_bound_name() {
    let dir = TempDir::new().unwrap();
    let selectors = ["typealias", "struct", "class", "enum", "protocol", "let", "var", "func"];
    let mut source = String::from("import Foundation\nimport Foo.Sub\n");
    for selector in selectors {
        source.push_str(&format!("import {selector} Foo.Bar\n"));
    }
    let path = create_temp_file(&dir, "I.swift", &source);
    let imports = TreeFile::new(&path).unwrap().imported_symbols().unwrap();
    let observed: Vec<ImportEntry<'_>> = imports
        .iter()
        .map(|import| {
            (
                import.name.as_str(),
                import.original_name.as_deref(),
                import.alias.as_deref(),
                import.source.as_deref(),
                import.range.start_line,
                import.range.start_column,
            )
        })
        .collect();
    let mut expected: Vec<ImportEntry<'_>> =
        vec![("Foundation", None, None, Some("Foundation"), 1, 8), ("Foo.Sub", None, None, Some("Foo.Sub"), 2, 8)];
    for (line, selector) in (3..).zip(selectors) {
        expected.push(("Bar", None, None, Some("Foo.Bar"), line, 8 + selector.len() + 1 + 4));
    }
    assert_eq!(observed, expected);
}

/// `R7-F3.12`: a genuine Java import, ordinary or `static`, single or
/// on demand, reports exactly its final segment.
#[test]
fn java_imports_report_only_their_final_segment() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(
        &dir,
        "K.java",
        "package z.y;\nimport a.b.C;\nimport a.b.*;\nimport static a.b.C.m;\nimport static a.b.C.*;\nimport d.e.f.g.H;\nclass K {}\n",
    );
    let imports = TreeFile::new(&path).unwrap().imported_symbols().unwrap();
    let observed: Vec<ImportEntry<'_>> = imports
        .iter()
        .map(|import| {
            (
                import.name.as_str(),
                import.original_name.as_deref(),
                import.alias.as_deref(),
                import.source.as_deref(),
                import.range.start_line,
                import.range.start_column,
            )
        })
        .collect();
    assert_eq!(
        observed,
        [
            ("C", None, None, Some("a.b"), 2, 12),
            ("b", Some("*"), Some("b"), Some("a.b"), 3, 10),
            ("m", None, None, Some("a.b.C"), 4, 21),
            ("C", Some("*"), Some("C"), Some("a.b.C"), 5, 19),
            ("H", None, None, Some("d.e.f.g"), 6, 16),
        ]
    );
}

/// Asserts `file_name`'s exact import list.
fn assert_import_entries(file_name: &str, source: &str, expected: &[ImportEntry<'_>]) {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(&dir, file_name, source);
    let imports = TreeFile::new(&path).unwrap().imported_symbols().unwrap();
    let observed: Vec<ImportEntry<'_>> = imports
        .iter()
        .map(|import| {
            (
                import.name.as_str(),
                import.original_name.as_deref(),
                import.alias.as_deref(),
                import.source.as_deref(),
                import.range.start_line,
                import.range.start_column,
            )
        })
        .collect();
    assert_eq!(observed, expected, "{file_name}");
}

/// `R7-F3.S6`: a Scala import reports only the names it binds: a path's
/// last segment (never its qualifiers), each braced selector, a rename's
/// new name (`original_name` the selected one) and, for an on-demand
/// import (`*`, `_`, `given`), the last segment of the path it opens.
#[test]
fn scala_imports_report_only_their_bound_names() {
    assert_import_entries(
        "I.scala",
        "import a.b.C\nimport a.{D, E => F, G as H}\nimport a.b.*\nimport c.d._\nimport e.given\nimport f.{given T, x => _}\nimport g.h, i.j\nobject O\n",
        &[
            ("C", None, None, Some("a.b.C"), 1, 12),
            ("D", None, None, Some("a.D"), 2, 11),
            ("F", Some("E"), Some("F"), Some("a.E"), 2, 19),
            ("H", Some("G"), Some("H"), Some("a.G"), 2, 27),
            ("b", Some("*"), Some("b"), Some("a.b"), 3, 10),
            ("d", Some("*"), Some("d"), Some("c.d"), 4, 10),
            ("e", Some("given"), Some("e"), Some("e"), 5, 8),
            ("f", Some("given"), Some("f"), Some("f"), 6, 8),
            ("h", None, None, Some("g.h"), 7, 10),
            ("j", None, None, Some("i.j"), 7, 15),
        ],
    );
}

/// `R7-F3.S4`: `import a.b` binds only `a` (its `source` is the module
/// `a.b`), an `import … as` binds its alias with the module as original, a
/// `from` import binds each name or alias, `from __future__ import` is an
/// import, and `from m import *` is an on-demand import named by the
/// module's last segment (or the relative prefix).
#[test]
fn python_imports_report_only_their_bound_names() {
    assert_import_entries(
        "i.py",
        "import a.b\nimport c.d as e, f\nfrom g.h import i as j, k\nfrom l import *\nfrom __future__ import annotations, division as dv\nfrom . import *\nfrom .m.n import *\n",
        &[
            ("a", None, None, Some("a.b"), 1, 8),
            ("e", Some("c.d"), Some("e"), Some("c.d"), 2, 15),
            ("f", None, None, Some("f"), 2, 18),
            ("j", Some("i"), Some("j"), Some("g.h"), 3, 22),
            ("k", None, None, Some("g.h"), 3, 25),
            ("l", Some("*"), Some("l"), Some("l"), 4, 6),
            ("annotations", None, None, Some("__future__"), 5, 24),
            ("dv", Some("division"), Some("dv"), Some("__future__"), 5, 49),
            (".", Some("*"), Some("."), Some("."), 6, 6),
            ("n", Some("*"), Some("n"), Some(".m.n"), 7, 9),
        ],
    );
}

/// `R7-F3.S5`: a Rust import reports the name it binds, with the path it
/// comes from as `source`: `use a;`, a nested list entry (`g::h`), an alias
/// (`original_name` the aliased segment, also for `self as nn`), an
/// `extern crate` alias, and the list path a `self` entry binds; a glob is
/// an on-demand import named by its path's last segment.
#[test]
fn rust_imports_report_only_their_bound_names() {
    assert_import_entries(
        "i.rs",
        "use a;\nuse b::*;\nuse c::{g::h, d, e as f};\nextern crate y as z;\nextern crate w;\nuse k::{self, l};\nuse m::n::{self as nn};\nuse ::o::p;\nuse crate::q::{r::{s, t::*}};\nuse u::{*};\npub use v as vv;\n",
        &[
            ("a", None, None, None, 1, 5),
            ("b", Some("*"), Some("b"), Some("b"), 2, 5),
            ("h", None, None, Some("c::g"), 3, 12),
            ("d", None, None, Some("c"), 3, 15),
            ("f", Some("e"), Some("f"), Some("c"), 3, 23),
            ("z", Some("y"), Some("z"), None, 4, 19),
            ("w", None, None, None, 5, 14),
            ("k", None, None, None, 6, 5),
            ("l", None, None, Some("k"), 6, 15),
            ("nn", Some("n"), Some("nn"), Some("m"), 7, 20),
            ("p", None, None, Some("::o"), 8, 10),
            ("s", None, None, Some("crate::q::r"), 9, 20),
            ("t", Some("*"), Some("t"), Some("crate::q::r::t"), 9, 23),
            ("u", Some("*"), Some("u"), Some("u"), 10, 5),
            ("vv", Some("v"), Some("vv"), None, 11, 14),
        ],
    );
}

/// A glob whose path ends in a keyword is an on-demand import like any other,
/// with the whole module path as its source: the package resolver follows
/// `use super::super::*;` from it.
#[test]
fn rust_keyword_globs_keep_their_whole_module_path() {
    assert_import_entries(
        "g.rs",
        "use super::*;\nuse super::super::*;\nuse super::{*};\nuse self::super::*;\nuse crate::{*};\nuse super::super::{*};\n",
        &[
            ("super", Some("*"), Some("super"), Some("super"), 1, 5),
            ("super", Some("*"), Some("super"), Some("super::super"), 2, 12),
            ("super", Some("*"), Some("super"), Some("super"), 3, 5),
            ("super", Some("*"), Some("super"), Some("self::super"), 4, 11),
            ("crate", Some("*"), Some("crate"), Some("crate"), 5, 5),
            ("super", Some("*"), Some("super"), Some("super::super"), 6, 12),
        ],
    );
}

/// Re-exports are detected for Rust `pub use` only: `is_reexport` is set on
/// the name a `pub use` binds and on no plain `use`.
#[test]
fn rust_pub_use_alone_is_a_reexport() {
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(&dir, "r.rs", "pub use a::B;\nuse c::D;\n");
    let imports = TreeFile::new(&path).unwrap().imported_symbols().unwrap();
    let observed: Vec<(&str, bool)> = imports
        .iter()
        .map(|import| (import.name.as_str(), import.is_reexport))
        .collect();
    assert_eq!(observed, [("B", true), ("D", false)]);
}

/// `R7-F3.S3`: a PHP `use` clause reports the name it binds: its alias
/// (`original_name` the path's last segment) or else its last segment,
/// for a one-segment path, each clause of a group (`source` with the
/// group's prefix), and `use function`/`use const`.
#[test]
fn php_use_clauses_report_their_bound_names() {
    assert_import_entries(
        "i.php",
        "<?php\nuse A;\nuse B\\C as D;\nuse E\\{F, G as H};\nuse function I\\j;\nuse const K\\L as M;\nuse function N\\{o, p as q};\nuse \\R\\S;\n",
        &[
            ("A", None, None, Some("A"), 2, 5),
            ("D", Some("C"), Some("D"), Some("B\\C"), 3, 12),
            ("F", None, None, Some("E\\F"), 4, 8),
            ("H", Some("G"), Some("H"), Some("E\\G"), 4, 16),
            ("j", None, None, Some("I\\j"), 5, 16),
            ("M", Some("L"), Some("M"), Some("K\\L"), 6, 18),
            ("o", None, None, Some("N\\o"), 7, 17),
            ("q", Some("p"), Some("q"), Some("N\\p"), 7, 25),
            ("S", None, None, Some("\\R\\S"), 8, 8),
        ],
    );
}

/// TS/JS import sweep: a default import is an import, an aliased
/// specifier reports only its alias (never the unbound original), and
/// TypeScript's `import q = require("m")` and `import R = N.S` report the
/// name they bind.
#[test]
fn ecma_imports_report_only_their_bound_names() {
    let shared = "import d, { a as b, c } from \"m\";\nimport * as ns from \"m\";\nimport { default as y } from \"m\";\n";
    let expected: &[ImportEntry<'_>] = &[
        ("d", None, None, Some("m"), 1, 8),
        ("b", Some("a"), Some("b"), Some("m"), 1, 18),
        ("c", None, None, Some("m"), 1, 21),
        ("ns", Some("*"), Some("ns"), Some("m"), 2, 13),
        ("y", Some("default"), Some("y"), Some("m"), 3, 21),
    ];
    assert_import_entries("i.js", shared, expected);
    let typescript = format!("{shared}import q = require(\"m\");\nimport R = N.S;\n");
    let mut with_typescript = expected.to_vec();
    with_typescript.extend([("q", None, None, Some("m"), 4, 8), ("R", Some("N.S"), Some("R"), None, 5, 8)]);
    assert_import_entries("i.ts", &typescript, &with_typescript);
}

/// Go import sweep: a blank import is named `_` (it binds nothing, so the
/// `unused-import` rule never reports it) and a dot import, which binds no
/// package name, is on demand; ordinary and aliased imports are unchanged.
#[test]
fn go_blank_and_dot_imports_report_what_they_bind() {
    let source = "package p\nimport \"fmt\"\nimport f2 \"a/b/fmt\"\nimport _ \"c/d\"\nimport . \"e/f\"\nimport (\n\t\"g/h\"\n\t_ \"l/m\"\n)\nfunc m() { fmt.X(); f2.Y() }\n";
    assert_import_entries(
        "i.go",
        source,
        &[
            ("fmt", None, None, Some("fmt"), 2, 8),
            ("f2", Some("fmt"), Some("f2"), Some("a/b/fmt"), 3, 8),
            ("_", Some("d"), Some("_"), Some("c/d"), 4, 8),
            ("f", Some("*"), Some("f"), Some("e/f"), 5, 10),
            ("h", None, None, Some("g/h"), 7, 2),
            ("_", Some("m"), Some("_"), Some("l/m"), 8, 2),
        ],
    );
    let dir = TempDir::new().unwrap();
    let path = create_temp_file(&dir, "i.go", source);
    let unused: Vec<String> = TreeFile::new(&path)
        .unwrap()
        .lint_diagnostics()
        .into_iter()
        .filter(|diagnostic| diagnostic.rule.as_deref() == Some("unused-import"))
        .map(|diagnostic| diagnostic.message)
        .collect();
    assert_eq!(unused, ["Imported symbol 'h' is never used"]);
}

/// A Go import path written as a raw string (`` `c/d` ``) is the same
/// import as the interpreted `"c/d"`: named by its last segment, `source`
/// the path without quotes, in every alias form (`R7-F3.X3`).
#[test]
fn go_raw_string_import_paths_match_interpreted_ones() {
    assert_import_entries(
        "r.go",
        "package p\nimport `c/d`\nimport x `e/f`\nimport (\n\t`g/h`\n\t_ `i/j`\n\t. `k/l`\n\t\"m/n\"\n)\n",
        &[
            ("d", None, None, Some("c/d"), 2, 8),
            ("x", Some("f"), Some("x"), Some("e/f"), 3, 8),
            ("h", None, None, Some("g/h"), 5, 2),
            ("_", Some("j"), Some("_"), Some("i/j"), 6, 2),
            ("l", Some("*"), Some("l"), Some("k/l"), 7, 4),
            ("n", None, None, Some("m/n"), 8, 2),
        ],
    );
}


#[test]
fn unqualified_scala_renames_and_swift_operator_selectors_need_grammar_support() {
    for (extension, source) in [("scala", "import C as D\n"), ("swift", "import func Foo.+\n")] {
        let dir = TempDir::new().unwrap();
        let path = create_temp_file(&dir, &format!("source.{extension}"), source);
        let file = TreeFile::new(&path).unwrap();
        assert!(!file.syntax_diagnostics().is_empty(), "{extension}: pinned grammar rejects {source}");
    }
}
