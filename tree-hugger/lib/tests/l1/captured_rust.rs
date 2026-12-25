//! Captured Rust projections read text the caller holds under a logical
//! identity that need not exist.

use std::path::PathBuf;

use tempfile::TempDir;
use tree_hugger::{
    Capability, CapturedRustAnalysis, ProgrammingLanguage, RustPathAttribute, SourceFile, SymbolQuery,
    SymbolRecord, TreeHuggerError, WorkCounters, work_counters,
};

const SOURCE: &str = r#"//! Crate docs.

/// Adds one.
#[inline]
pub fn add_one(value: u32) -> u32 {
    helper(value) + 1
}

fn helper(value: u32) -> u32 {
    value
}

pub struct Point {
    pub x: i32,
}

impl Point {
    pub fn norm(&self) -> i32 {
        self.x.abs()
    }
}

mod inline {
    #[path = "elsewhere.rs"]
    mod moved;

    #[cfg(unix)]
    mod unix_only;
}

#[path = concat!("a", ".rs")]
mod computed;

mod plain;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds() {
        assert_eq!(add_one(1), 2);
    }
}
"#;

fn captured(identity: PathBuf, source: &str) -> CapturedRustAnalysis {
    SourceFile::from_identified_source(identity, ProgrammingLanguage::Rust, source.to_string())
        .parse()
        .expect("parse")
        .captured_rust_analysis()
        .expect("captured analysis")
}

/// The path-independent facts of one record, with the in-file name.
fn facts(record: &SymbolRecord, prefix: &str) -> String {
    let name = record.identity.qualified_name.strip_prefix(prefix).unwrap_or(&record.identity.qualified_name);
    let attributes: Vec<_> = record.attributes.iter().map(|a| (a.name.clone(), a.value.clone())).collect();
    format!(
        "{} {:?} {name} decl={:?} body={:?} doc={:?} test={} vis={:?} attrs={attributes:?} container={:?} docs={:?}",
        record.id.0,
        record.kind,
        record.source.declaration_span,
        record.source.body_span,
        record.source.doc_span,
        record.visibility.is_test,
        record.visibility.level,
        record.relations.container.as_ref().map(|c| &c.name),
        record.docs.parsed.as_ref().and_then(|d| d.summary.clone()),
    )
}

#[test]
fn captured_identity_matches_file_read_facts() {
    let dir = TempDir::new().expect("temp dir");
    let identity = dir.path().join("lib.rs");
    std::fs::write(&identity, SOURCE).expect("write fixture");
    let query = SymbolQuery::new().capabilities([
        Capability::Occurrences,
        Capability::Semantics,
        Capability::StructuredDocs,
        Capability::Reexports,
        Capability::Flags,
    ]);
    let read = SourceFile::read_identified(&identity, None).expect("read").query(&query).expect("query");
    std::fs::remove_file(&identity).expect("remove fixture");
    assert!(!identity.exists(), "the logical identity no longer exists");

    let analysis = captured(identity.clone(), SOURCE);

    assert_eq!(analysis.index.file, identity);
    assert_eq!(analysis.completed_capabilities, read.completed_capabilities);
    let expected: Vec<String> = read.index.symbols.iter().map(|r| facts(r, read.name_prefix())).collect();
    let actual: Vec<String> = analysis.index.symbols.iter().map(|r| facts(r, "")).collect();
    assert_eq!(actual, expected);
    assert_eq!(analysis.index.occurrences, read.index.occurrences);
    assert_eq!(analysis.index.reference_coverage, read.index.reference_coverage);
    assert_eq!(
        serde_json::to_value(&analysis.index.reexports).expect("serialize"),
        serde_json::to_value(&read.index.reexports).expect("serialize"),
    );
    assert!(analysis.syntax_errors.is_empty());
}

#[test]
fn captured_raw_identifier_attributes_preserve_written_names_and_roles() {
    let source = r#"
#[r#test]
fn r#check() {}
#[r#tokio /* path */ :: r#test]
async fn task() {}
#[r#cfg(/* gate */ r#test,)]
mod outer {
    mod outside;
    fn gated() {}
}
mod inner {
    #![r#cfg(r#test)]
    mod inside;
    fn nested() {}
}
#[r#cfg(any(r#test, unix))]
mod conditional;
#[r#cfg(r#test = "value")]
fn keyed() {}
#[r#testing]
fn plain() {}
"#;
    let actual = captured(PathBuf::from("captured.rs"), source);
    let flags = |name| {
        let record = actual.index.symbols.iter().find(|record| record.identity.name == name)
            .unwrap_or_else(|| panic!("missing declaration {name}"));
        (record.visibility.is_test, record.attributes.first().map(|attribute| attribute.name.as_str()))
    };
    assert_eq!(flags("r#check"), (true, Some("r#test")));
    assert_eq!(flags("task"), (true, Some("r#tokio::r#test")));
    assert_eq!(flags("gated"), (true, None));
    assert_eq!(flags("nested"), (true, None));
    assert_eq!(flags("keyed"), (false, Some("r#cfg")));
    assert_eq!(flags("plain"), (false, Some("r#testing")));
    let routes: Vec<_> = actual.module_declarations.iter()
        .map(|route| (route.name.as_str(), route.conditional, route.test_only))
        .collect();
    assert_eq!(routes, [("outside", true, true), ("inside", true, true), ("conditional", true, false)]);
}

#[test]
fn captured_module_declarations_carry_ancestry_and_paths() {
    let analysis = captured(PathBuf::from("captured.rs"), SOURCE);
    let modules: Vec<_> = analysis
        .module_declarations
        .iter()
        .map(|module| {
            (
                module.name.as_str(),
                module.inline_ancestry.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
                module.path.clone(),
                module.conditional,
            )
        })
        .collect();
    assert_eq!(
        modules,
        vec![
            ("moved", vec!["inline"], RustPathAttribute::Literal("elsewhere.rs".into()), false),
            ("unix_only", vec!["inline"], RustPathAttribute::Absent, true),
            ("computed", vec![], RustPathAttribute::Unsupported, false),
            ("plain", vec![], RustPathAttribute::Absent, false),
        ]
    );
}

#[test]
fn captured_rust_module_gates_include_inner_scopes_and_nested_path_overrides() {
    let source = r#"#![cfg(unix)]
mod outer {
    #![cfg(/* why */ test)]
    mod test_only;
}
#[cfg_attr(unix, cfg_attr(test, path = "alternative.rs"))]
mod dynamic;
#[r#cfg_attr(unix, r#cfg_attr(test, r#path = "alternative.rs"))]
mod raw_dynamic;
#[cfg_attr(any(), path::tool, cfg_attr(test, doc = "path"))]
#[r#path = "literal.rs"]
mod literal;
"#;
    let file = SourceFile::from_identified_source(PathBuf::from("captured.rs"), ProgrammingLanguage::Rust, source.into())
        .parse().expect("parse");
    let placement = file.captured_rust_module_declarations().expect("module syntax");
    let analysis = file.captured_rust_analysis().expect("captured analysis");
    assert_eq!(placement, analysis.module_declarations);
    let modules: Vec<_> = placement.iter()
        .map(|module| (module.name.as_str(), module.conditional, module.test_only, &module.path)).collect();
    assert_eq!(modules, [
        ("test_only", true, true, &RustPathAttribute::Absent),
        ("dynamic", true, false, &RustPathAttribute::Unsupported),
        ("raw_dynamic", true, false, &RustPathAttribute::Unsupported),
        ("literal", true, false, &RustPathAttribute::Literal("literal.rs".to_owned())),
    ]);
    let slice = |span: &tree_hugger::TextSpan| &source[span.start_byte as usize..span.end_byte as usize];
    let gates: Vec<_> = analysis.conditional_inner_attributes.iter()
        .map(|gate| (slice(&gate.attribute), slice(&gate.scope))).collect();
    assert_eq!(gates, [
        ("#![cfg(unix)]", source),
        ("#![cfg(/* why */ test)]", "{\n    #![cfg(/* why */ test)]\n    mod test_only;\n}"),
    ]);
}

#[test]
fn captured_rust_module_projection_keeps_recovered_items_outside_macro_tokens() {
    let source = "render! { mod hidden; }\nmod valid;\nfn broken( {\n";
    let file = SourceFile::from_identified_source(PathBuf::from("captured.rs"), ProgrammingLanguage::Rust, source.into())
        .parse().expect("parse");
    let before = work_counters();
    let modules = file.captured_rust_module_declarations().expect("module syntax");
    assert_eq!(work_counters().since(before), WorkCounters::default());
    let [module] = &modules[..] else { panic!("{modules:#?}") };
    assert_eq!(module.name, "valid");
    assert_eq!(&source[module.span.start_byte as usize..module.span.end_byte as usize], "mod valid;");
    assert!(module.inline_ancestry.is_empty());
    assert_eq!(module.path, RustPathAttribute::Absent);
    assert!(!module.conditional && !module.test_only);
    let detailed = file.captured_rust_analysis().expect("captured analysis");
    let work = work_counters().since(before);
    assert_eq!(work.parser_constructions, 0);
    assert_eq!(work.definition_captures, 1);
    assert_eq!(work.reference_captures, 1);
    assert_eq!(work.reexport_extractions, 1);
    assert!(!detailed.syntax_errors.is_empty());
    assert_eq!(detailed.module_declarations, modules);
}

#[test]
fn captured_analysis_marks_source_tests_without_file_rules() {
    // A file named like an integration test is a test file by the file-wide
    // rules, which the captured analysis never applies.
    let analysis = captured(PathBuf::from("tests/does_not_exist.rs"), "fn plain() {}\n#[test]\nfn marked() {}\n");
    let tests: Vec<_> = analysis
        .index
        .symbols
        .iter()
        .map(|record| (record.identity.name.as_str(), record.visibility.is_test))
        .collect();
    assert_eq!(tests, vec![("plain", false), ("marked", true)]);
}

#[test]
fn captured_analysis_reports_syntax_locations_attributes_and_macros() {
    let source = "/// Docs.\n// plain\n#[inline]\nfn a() { include!(\"gen.rs\"); vec![1]; }\nfn b( {\n";
    let analysis = captured(PathBuf::from("captured.rs"), source);
    assert!(!analysis.syntax_errors.is_empty());
    let starts = |spans: &[tree_hugger::TextSpan]| spans.iter().map(|span| span.start_byte).collect::<Vec<_>>();
    assert_eq!(starts(&analysis.doc_comment_spans), vec![0]);
    assert_eq!(starts(&analysis.attribute_spans), vec![19]);
    let macros: Vec<_> = analysis.macro_invocations.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(macros, vec!["include", "vec"]);
}

#[test]
fn captured_analysis_rejects_other_languages() {
    let identity = PathBuf::from("x.py");
    let file = SourceFile::from_identified_source(identity.clone(), ProgrammingLanguage::Python, "x = 1\n".into())
        .parse()
        .expect("parse");
    assert!(matches!(file.captured_rust_analysis(),
        Err(TreeHuggerError::UnsupportedLanguage { path }) if path == identity));
    assert!(matches!(file.captured_rust_module_declarations(),
        Err(TreeHuggerError::UnsupportedLanguage { path }) if path == identity));
}

#[test]
fn captured_declaration_spans_cover_whole_items() {
    let source = "pub const F: u8 = 1;\nmacro_rules! m { () => { 1 } }\npub struct S {\n    pub a:\n        u8,\n}\nunion U { b: u16 }\nenum E { A = 1, B(u8) }\nimpl S { pub const C: u8 = 2; }\ntrait T { const D: u8 = 3; fn g() {} }\nfn f(x: u8) { let y = x; }\n";
    let analysis = captured(PathBuf::from("captured.rs"), source);
    assert_eq!(analysis.declaration_spans.len(), analysis.index.symbols.len());
    let whole = |name: &str| {
        let record = analysis
            .index
            .symbols
            .iter()
            .find(|record| record.identity.qualified_name == name)
            .unwrap_or_else(|| panic!("{name}"));
        let span = &analysis.declaration_spans[&record.id];
        &source[span.start_byte as usize..span.end_byte as usize]
    };
    assert_eq!(whole("F"), "pub const F: u8 = 1;");
    assert_eq!(whole("m"), "macro_rules! m { () => { 1 } }");
    assert_eq!(whole("S::a"), "pub a:\n        u8");
    assert_eq!(whole("U::b"), "b: u16");
    assert_eq!(whole("E::A"), "A = 1");
    assert_eq!(whole("E::B"), "B(u8)");
    assert_eq!(whole("S::C"), "pub const C: u8 = 2;");
    assert_eq!(whole("T::D"), "const D: u8 = 3;");
    // Context-captured records keep their span; locals keep their name.
    assert_eq!(whole("T::g"), "fn g() {}");
    assert_eq!(whole("f"), "fn f(x: u8) { let y = x; }");
    assert_eq!(whole("f::y"), "y");
}

#[test]
fn captured_analysis_reports_comments_and_impl_headers() {
    let source = "// plain\n/// doc\n/* block */\nstruct S;\ntrait A {}\nimpl A for S { fn f() {} }\nunsafe impl<T> Send for W<T> where T: Copy {}\nimpl S {}\n";
    let analysis = captured(PathBuf::from("captured.rs"), source);
    let texts = |spans: &[tree_hugger::TextSpan]| {
        spans.iter().map(|span| source[span.start_byte as usize..span.end_byte as usize].to_string()).collect::<Vec<_>>()
    };
    assert_eq!(texts(&analysis.comment_spans), vec!["// plain".to_string(), "/* block */".to_string()]);
    assert_eq!(texts(&analysis.doc_comment_spans), vec!["/// doc\n".to_string()]);
    let headers: Vec<(String, bool)> = analysis
        .impl_blocks
        .iter()
        .map(|block| (source[block.header.start_byte as usize..block.header.end_byte as usize].to_string(), block.trait_impl))
        .collect();
    assert_eq!(
        headers,
        vec![
            ("impl A for S ".to_string(), true),
            ("unsafe impl<T> Send for W<T> where T: Copy ".to_string(), true),
            ("impl S ".to_string(), false),
        ]
    );
}
