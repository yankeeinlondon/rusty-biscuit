//! A `kind: namespace-schema` file's `categories:` list: its written shape,
//! its authored metadata, and the check of the `category(...)` annotations
//! its local `types` and effective `$schema` carry against it.
//!
//! Boundary: the crate's public parser, envelope admission, member
//! admission, and namespace preparation, in-process (F1). The disk entry
//! ([`prepare_namespace_document`]) is exercised on temporary files.
//!
//! Every invalid list shape is refused, located, and prepares nothing; the
//! exceptions are an omitted list and both spellings of `null`, which leave
//! category names unrestricted.

use simplified_schema::embedded::{EmbeddedDocument, ShippedSources};
use simplified_schema::envelope::admit_envelope_text;
use simplified_schema::member_envelope::admit_member_text;
use simplified_schema::resolve::{NamespaceDocumentError, PreparedNamespaceDocument, Sharing, prepare_embedded_namespace_document};
use simplified_schema::shipped::PreparationMode;
use simplified_schema::{
    CategorySite, Constraint, NamespaceCategoryError, NamespaceCategoryReason, SchemaError, ValidationProblemCode,
    parse_namespace_schema_document,
};

const PATH: &str = "host/registration/ctx.yaml";

/// The control: a trimmed name, a description, and a quoted numeric name.
const CONTROL: &str = "kind: namespace-schema\nnamespace: ctx\ncategories:\n    - Repository\n    - \"  Date and Time  ->  When it ran  \"\n    - \"5\"\n$schema:\n    branch: string(category(Repository))\n";

/// `CONTROL` with its `categories:` value replaced by `value` (a block
/// value starts with a newline).
fn with_categories(value: &str) -> String {
    let start = CONTROL.find("categories:").unwrap();
    let end = CONTROL.find("$schema:").unwrap();
    format!("{}categories:{value}\n{}", &CONTROL[..start], &CONTROL[end..])
}

fn parse(text: &str) -> Result<simplified_schema::NamespaceSchemaDocument, SchemaError> {
    parse_namespace_schema_document(text, PATH).map(|document| document.expect("claimed"))
}

fn category_error(error: &SchemaError) -> &NamespaceCategoryError {
    match error {
        SchemaError::NamespaceCategory(error) => error,
        other => panic!("expected a namespace category error, got {other:?}"),
    }
}

fn document_span(error: &SchemaError) -> std::ops::Range<usize> {
    match error {
        SchemaError::SchemaDocument { span: Some(span), .. } => span.clone(),
        other => panic!("expected a located schema-document error, got {other:?}"),
    }
}

/// The text of `site` in `text`.
fn site_text<'a>(text: &'a str, site: &CategorySite) -> &'a str {
    &text[site.position.as_ref().expect("the site is located").span.clone()]
}

// ── The written list ────────────────────────────────────────────────────────

#[test]
fn the_written_list_keeps_order_trimmed_metadata_and_positions() {
    let document = parse(CONTROL).expect("the control is admitted");
    let categories = document.categories.expect("a written list");
    let read: Vec<(&str, Option<&str>, usize, usize)> = categories
        .iter()
        .map(|category| (category.name.as_str(), category.description.as_deref(), category.line, category.column))
        .collect();
    assert_eq!(read, [("Repository", None, 4, 7), ("Date and Time", Some("When it ran"), 5, 7), ("5", None, 6, 7)]);
    let admission = admit_envelope_text(CONTROL, PATH).unwrap().expect("claimed");
    assert!(admission.is_admitted(), "{:?}", admission.problems);
    assert_eq!(admit_member_text(CONTROL).expect("a bundle member admits the list").kind, simplified_schema::member_envelope::MemberKind::Namespace);
}

#[test]
fn a_flow_list_is_read_as_the_block_list() {
    let document = parse(&with_categories(" [Repository, \"5\"]")).expect("a flow list is admitted");
    let names: Vec<String> = document.categories.unwrap().into_iter().map(|category| category.name).collect();
    assert_eq!(names, ["Repository", "5"]);
}

#[test]
fn an_omitted_or_null_list_leaves_names_unrestricted() {
    let omitted = CONTROL.replace("categories:\n    - Repository\n    - \"  Date and Time  ->  When it ran  \"\n    - \"5\"\n", "");
    for (label, text) in [
        ("omitted", omitted),
        ("explicit null", with_categories(" null")),
        ("tilde", with_categories(" ~")),
        ("bare key", with_categories("")),
    ] {
        let text = text.replace("category(Repository)", "category(anything at all)");
        let document = parse(&text).unwrap_or_else(|error| panic!("{label}: {error}"));
        assert_eq!(document.categories, None, "{label}");
        prepare(&text).unwrap_or_else(|error| panic!("{label}: an unrestricted name prepares: {error}"));
    }
}

/// Each shape the written list may not take, with the authored text the
/// refusal points at. Bare `5` is a number, unlike the control's `"5"`.
#[test]
fn every_invalid_list_shape_is_refused_at_its_value() {
    for (label, value, located) in [
        ("scalar", " Repository", "Repository"),
        ("mapping", " {Repository: x}", "{Repository: x}"),
        ("empty", " []", "[]"),
        ("one bad entry beside a good one", "\n    - Repository\n    - 5", "5"),
        ("only a bare number", "\n    - 5", "5"),
        ("only bad entries", "\n    - 5\n    - ~", "5"),
        ("a null entry", "\n    - Repository\n    - ~", "~"),
        ("a mapping entry", "\n    - {a: b}", "{a: b}"),
    ] {
        let text = with_categories(value);
        let error = parse(&text).expect_err(label);
        assert!(error.to_string().contains("categories"), "{label}: {error}");
        assert_eq!(&text[document_span(&error)], located, "{label}: {error}");

        let admission = admit_envelope_text(&text, PATH).unwrap().expect("claimed");
        let problem = admission.problems.first().unwrap_or_else(|| panic!("{label}: refused by admission"));
        assert!(problem.path.starts_with("/categories"), "{label}: {problem:?}");
        let code = if label == "empty" { ValidationProblemCode::ConstraintViolation } else { ValidationProblemCode::TypeMismatch };
        assert_eq!(problem.code, code, "{label}");
        assert!(prepare(&text).is_err(), "{label}: nothing prepares");
    }
}

#[test]
fn a_bundle_member_refuses_a_bad_entry_at_its_index() {
    let refusal = admit_member_text(&with_categories("\n    - Repository\n    - 5")).expect_err("a number entry");
    assert_eq!(refusal.field.as_deref(), Some("categories"));
    assert_eq!(refusal.below, ["1"], "{}", refusal.message);
    for value in [" Repository", " []", " {a: b}"] {
        let refusal = admit_member_text(&with_categories(value)).expect_err(value);
        assert_eq!((refusal.field.as_deref(), refusal.below.is_empty()), (Some("categories"), true), "{value}: {}", refusal.message);
    }
    admit_member_text(&with_categories(" null")).expect("a null list admits");
}

#[test]
fn a_blank_name_or_description_is_refused_at_its_entry() {
    for (label, entry, reason) in [
        ("blank name", "\"   \"", NamespaceCategoryReason::BlankName),
        ("blank name before a description", "\" -> the time\"", NamespaceCategoryReason::BlankName),
        ("blank description", "\"Date ->   \"", NamespaceCategoryReason::BlankDescription),
    ] {
        let text = with_categories(&format!("\n    - Repository\n    - {entry}"));
        let error = parse(&text).expect_err(label);
        let category = category_error(&error);
        assert_eq!(category.reason, reason, "{label}");
        assert_eq!(category.site.path, "categories[1]", "{label}");
        assert_eq!(category.site.file, std::path::Path::new(PATH));
        assert_eq!(site_text(&text, &category.site), entry, "{label}");
        assert_eq!(category.site.position.as_ref().unwrap().line, 5, "{label}");
        assert!(category.related.is_empty(), "{label}");
        assert!(prepare(&text).is_err(), "{label}: nothing prepares");
    }
}

#[test]
fn a_trimmed_duplicate_is_refused_with_a_link_to_the_first_entry() {
    let text = with_categories("\n    - Repository -> the repo\n    - Agent\n    - \"  Repository  \"");
    let error = parse(&text).expect_err("a duplicate");
    let category = category_error(&error);
    assert_eq!(category.reason, NamespaceCategoryReason::DuplicateName { name: "Repository".into() });
    assert_eq!(category.site.path, "categories[2]");
    assert_eq!(site_text(&text, &category.site), "\"  Repository  \"");
    let [first] = category.related.as_slice() else { panic!("{:?}", category.related) };
    assert_eq!(first.path, "categories[0]");
    assert_eq!(site_text(&text, first), "Repository -> the repo");
    assert!(error.to_string().contains("first declared at `categories[0]`"), "{error}");
}

/// The loader's own refusals hold for a namespace list as for any key.
#[test]
fn the_yaml_loader_refuses_a_duplicate_key_trailing_content_and_a_second_document() {
    let duplicate = CONTROL.replace("$schema:", "categories: [Agent]\n$schema:");
    let error = parse(&duplicate).expect_err("a duplicate `categories`");
    assert_eq!(document_span(&error).start, duplicate.find("categories: [Agent]").unwrap(), "{error}");
    let trailing = format!("{CONTROL}]garbage\n");
    assert!(parse(&trailing).is_err());
    let second = format!("{CONTROL}---\nkind: namespace-schema\n");
    let error = parse(&second).expect_err("a second document");
    assert_eq!(document_span(&error).start, second.find("---").unwrap(), "{error}");
    for text in [duplicate.as_str(), trailing.as_str(), second.as_str()] {
        assert!(admit_member_text(text).is_err(), "{text}");
    }
}

/// A namespace stays a catalog input: never a `$schema` target or an
/// import source, whatever its list.
#[test]
fn a_namespace_with_categories_is_still_not_a_schema_object() {
    let error = simplified_schema::SimplifiedSchema::try_from(CONTROL).expect_err("a catalog input");
    assert!(error.to_string().contains("namespace-schema"), "{error}");
}

#[test]
fn a_category_annotation_serializes_as_its_name() {
    let annotation = Constraint::Category("Repository".into());
    assert_eq!(serde_json::to_value(&annotation).unwrap(), serde_json::json!({"Category": "Repository"}));
    let read: Constraint = serde_json::from_value(serde_json::json!({"Category": "Repository"})).unwrap();
    assert_eq!(read, annotation);
}

// ── Effective members (embedded preparation) ────────────────────────────────

const LIBRARY_PATH: &str = "host/registration/partials/context.yaml";

/// A library whose `context` the namespace extends, beside an unrelated type
/// with a category no namespace lists, and a recursive type.
const LIBRARY: &str = "kind: schema\ntypes:\n    context:\n        cwd: string(category(Invocation))\n        branch: string(generated; category(Repository)) -> the branch\n    unrelated:\n        x: string(category(Nowhere))\n    node:\n        label: string(category(Repository))\n        child: node@this\n";

fn documents(library: &'static str) -> Vec<EmbeddedDocument<'static>> {
    vec![EmbeddedDocument { path: LIBRARY_PATH, text: library }]
}

fn namespace(categories: &str, schema: &str) -> String {
    format!("kind: namespace-schema\nnamespace: ctx\ncategories:\n{categories}$schema:\n{schema}")
}

fn prepare_with(text: &str, library: &'static str) -> Result<PreparedNamespaceDocument, Box<NamespaceDocumentError>> {
    prepare_embedded_namespace_document(text, PATH, &documents(library), Sharing::Automatic, ShippedSources::NONE, PreparationMode::Runtime)
        .map_err(Box::new)
}

fn prepare(text: &str) -> Result<PreparedNamespaceDocument, Box<NamespaceDocumentError>> {
    prepare_with(text, LIBRARY)
}

/// The category refusal of a preparation.
fn refused(result: Result<PreparedNamespaceDocument, Box<NamespaceDocumentError>>) -> NamespaceCategoryError {
    match *result.expect_err("the namespace is refused") {
        NamespaceDocumentError::Invalid(SchemaError::NamespaceCategory(error)) => *error,
        other => panic!("expected a category refusal, got {other:?}"),
    }
}

fn undeclared(error: &NamespaceCategoryError) -> (&str, &str, &std::path::Path) {
    match &error.reason {
        NamespaceCategoryReason::Undeclared { category, property, namespace_file } => (category, property, namespace_file),
        other => panic!("expected an undeclared category, got {other:?}"),
    }
}

const BOTH: &str = "    - Invocation\n    - Repository\n";

#[test]
fn an_inherited_annotation_is_checked_exactly() {
    let schema = "    $extends: context@./partials/context.yaml\n";
    let prepared = prepare(&namespace(BOTH, schema)).expect("the listed names prepare");
    assert_eq!(prepared.shape.properties.keys().collect::<Vec<_>>(), ["cwd", "branch"]);
    assert_eq!(prepared.document.categories.as_ref().map(Vec::len), Some(2));

    // Letter case matters: `repository` is not `Repository`.
    let text = namespace("    - Invocation\n    - repository\n", schema);
    let error = refused(prepare(&text));
    assert_eq!(undeclared(&error), ("Repository", "types.context.branch", std::path::Path::new(PATH)));
    assert_eq!(error.site.file, std::path::Path::new(LIBRARY_PATH), "located in the library that wrote it");
    assert_eq!(site_text(LIBRARY, &error.site), "category(Repository)");
    let position = error.site.position.as_ref().unwrap();
    assert_eq!((position.line, position.line_prefix.as_str()), (5, "        branch: string(generated; "));
    let [list] = error.related.as_slice() else { panic!("{:?}", error.related) };
    assert_eq!((list.file.as_path(), list.path.as_str()), (std::path::Path::new(PATH), "categories"));
    assert!(site_text(&text, list).starts_with("- Invocation"), "{:?}", site_text(&text, list));
}

/// The library's unrelated type names a category no list declares; the
/// namespace never reaches it.
#[test]
fn an_unreached_library_declaration_adds_no_requirement() {
    prepare(&namespace(BOTH, "    $extends: context@./partials/context.yaml\n")).expect("`unrelated` is not reached");
}

#[test]
fn a_local_override_replaces_the_inherited_annotation() {
    let schema = "    $extends: context@./partials/context.yaml\n    branch: string -> the local branch\n";
    prepare(&namespace("    - Invocation\n", schema)).expect("the local `branch` displaces the library's annotation");
    let error = refused(prepare(&namespace("    - Repository\n", schema)));
    assert_eq!(undeclared(&error).1, "types.context.cwd", "the inherited `cwd` still counts");
}

#[test]
fn a_direct_annotation_is_located_in_the_namespace() {
    let text = namespace(BOTH, "    tags: \"string[](min(1); category(Tags))\"\n");
    let error = refused(prepare(&text));
    assert_eq!(undeclared(&error), ("Tags", "$schema.tags", std::path::Path::new(PATH)));
    assert_eq!(error.site.file, std::path::Path::new(PATH));
    assert_eq!(site_text(&text, &error.site), "category(Tags)", "the array-level annotation, after `[]`");
    assert!(error.related.is_empty(), "a local annotation is not related to the list");

    let text = namespace(BOTH, "    tags: \"string(min(1); category(Tags))[]\"\n");
    assert_eq!(site_text(&text, &refused(prepare(&text)).site), "category(Tags)", "the item-level annotation, before `[]`");
}

#[test]
fn an_unused_local_type_is_checked_before_the_schema() {
    let text = format!(
        "{}types:\n    unused:\n        x: string(category(Spare))\n",
        namespace(BOTH, "    own: string(category(Also undeclared))\n")
    );
    let error = refused(prepare(&text));
    assert_eq!(undeclared(&error).1, "types.unused.x");
    assert_eq!(site_text(&text, &error.site), "category(Spare)");
}

#[test]
fn nested_members_patterns_lists_and_union_arms_are_checked() {
    for (label, member, written) in [
        ("inline object", "    box:\n        inner: string(category(Deep))\n", "category(Deep)"),
        ("pattern", "    extra:\n        \"<string>\": string(category(Deep))\n", "category(Deep)"),
        ("list element", "    rows: \"{ name: string(category(Deep)) }[]\"\n", "category(Deep)"),
        ("union arm", "    value: \"string | number(category(Deep))\"\n", "category(Deep)"),
        ("union in a list", "    values: \"(string | number(category(Deep)))[]\"\n", "category(Deep)"),
    ] {
        let text = namespace(BOTH, member);
        let error = refused(prepare(&text));
        assert_eq!(undeclared(&error).0, "Deep", "{label}");
        assert_eq!(error.site.file, std::path::Path::new(PATH), "{label}");
        assert_eq!(error.site.position.as_ref().map(|position| &text[position.span.clone()]), Some(written), "{label}: {error:?}");
        prepare(&text.replace("category(Deep)", "category(Repository)")).unwrap_or_else(|error| panic!("{label}: {error}"));
    }
}

/// A recursive type is visited once; its annotation counts.
#[test]
fn a_reachable_recursive_definition_is_checked_once() {
    let schema = "    tree: node@./partials/context.yaml\n";
    prepare(&namespace(BOTH, schema)).expect("the recursive type's category is listed");
    let error = refused(prepare(&namespace("    - Invocation\n", schema)));
    assert_eq!(undeclared(&error).1, "types.node.label");
    assert_eq!(error.site.file, std::path::Path::new(LIBRARY_PATH));
}

/// The texts are the supplied bytes: a byte-order mark, CRLF line ends, and
/// a non-ASCII prefix keep the span on the original text, a byte column, and
/// the line prefix an editor counts its own column from.
#[test]
fn an_inherited_annotation_is_located_in_the_supplied_bytes() {
    const MARKED: &str = "\u{feff}kind: schema\r\ntypes:\r\n    context:\r\n        ñame: \"string(category(Ünlisted))\"\r\n";
    let text = namespace(BOTH, "    $extends: context@./partials/context.yaml\n");
    let error = refused(prepare_with(&text, MARKED));
    assert_eq!(undeclared(&error), ("Ünlisted", "types.context.ñame", std::path::Path::new(PATH)));
    assert_eq!(site_text(MARKED, &error.site), "category(Ünlisted)");
    let position = error.site.position.as_ref().unwrap();
    assert_eq!(position.line, 4);
    assert_eq!(position.line_prefix, "        ñame: \"string(");
    assert_eq!(position.column, position.line_prefix.len() + 1);
}

/// A namespace without a list checks nothing, however its members are
/// annotated.
#[test]
fn a_namespace_without_a_list_is_not_checked() {
    let text = "kind: namespace-schema\nnamespace: ctx\n$schema:\n    $extends: context@./partials/context.yaml\n    own: string(category(Anything))\n";
    prepare(text).expect("no list, no restriction");
}

// ── The disk entry ──────────────────────────────────────────────────────────

#[cfg(feature = "file")]
mod files {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use biscuit_file::{FileResolutionContext, canonicalize_simplified};
    use simplified_schema::embedded::{EmbeddedDocument, ShippedSources};
    use simplified_schema::resolve::buffers::{self, SourceBuffers};
    use simplified_schema::resolve::{NamespaceDocumentError, Sharing, prepare_embedded_namespace_document, prepare_namespace_document};
    use simplified_schema::shipped::PreparationMode;
    use simplified_schema::{NamespaceCategoryError, SchemaError};

    use super::{BOTH, LIBRARY, namespace, site_text, undeclared};

    struct Fixture {
        _tmp: tempfile::TempDir,
        root: PathBuf,
    }

    impl Fixture {
        fn new() -> Self {
            let tmp = tempfile::tempdir().unwrap();
            let root = canonicalize_simplified(tmp.path()).unwrap();
            std::fs::create_dir_all(root.join("partials")).unwrap();
            std::fs::write(root.join("partials").join("context.yaml"), LIBRARY).unwrap();
            Self { _tmp: tmp, root }
        }

        fn library(&self) -> PathBuf {
            self.root.join("partials").join("context.yaml")
        }

        fn prepare(&self, text: &str) -> Result<(), Box<NamespaceCategoryError>> {
            self.prepare_over(text, ShippedSources::NONE)
        }

        fn context(&self) -> FileResolutionContext {
            FileResolutionContext::from_snapshot(self.root.clone(), None, HashMap::new())
        }

        fn prepare_over(&self, text: &str, shipped: ShippedSources) -> Result<(), Box<NamespaceCategoryError>> {
            let path = self.root.join("ctx.yaml");
            std::fs::write(&path, text).unwrap();
            match prepare_namespace_document(text, &path, &self.context(), shipped) {
                Ok(prepared) => {
                    prepared.expect("claimed");
                    Ok(())
                }
                Err(NamespaceDocumentError::Invalid(SchemaError::NamespaceCategory(error))) => Err(error),
                Err(other) => panic!("expected a category refusal, got {other:?}"),
            }
        }
    }

    const SCHEMA: &str = "    $extends: context@./partials/context.yaml\n";

    #[test]
    fn an_inherited_annotation_is_located_in_the_file_that_wrote_it() {
        let fixture = Fixture::new();
        fixture.prepare(&namespace(BOTH, SCHEMA)).expect("the control prepares");
        let error = fixture.prepare(&namespace("    - Invocation\n", SCHEMA)).expect_err("`Repository` is not listed");
        assert_eq!(undeclared(&error).1, "types.context.branch");
        assert_eq!(error.site.file, fixture.library());
        assert_eq!(site_text(LIBRARY, &error.site), "category(Repository)");
        assert_eq!(error.related[0].file, fixture.root.join("ctx.yaml"));
    }

    /// An unsaved edit of the library is what the verdict reads and locates.
    #[test]
    fn an_unsaved_library_buffer_is_judged_and_located() {
        let fixture = Fixture::new();
        let edited = LIBRARY.replace("category(Repository)", "category(Edited)");
        let mut open = SourceBuffers::default();
        open.insert(&fixture.library(), edited.as_str().into());
        let error = buffers::with(&open, || fixture.prepare(&namespace(BOTH, SCHEMA))).expect_err("the buffer's category is unlisted");
        assert_eq!(undeclared(&error).0, "Edited");
        assert_eq!(site_text(&edited, &error.site), "category(Edited)");
        fixture.prepare(&namespace(BOTH, SCHEMA)).expect("the saved file is unchanged");
    }

    /// A refusal is located from the text resolution read: it opens no
    /// source beyond what the accepted control opens.
    #[cfg(feature = "work-counters")]
    #[test]
    fn an_inherited_refusal_opens_no_further_source() {
        use simplified_schema::resolve::observed;
        let fixture = Fixture::new();
        let (accepted, control) = observed::collect(|| fixture.prepare(&namespace(BOTH, SCHEMA)));
        accepted.expect("the control prepares");
        let (refused, seen) = observed::collect(|| fixture.prepare(&namespace("    - Invocation\n", SCHEMA)));
        refused.expect_err("the refusal");
        assert_eq!(seen.opened, control.opened, "the refusal reads what the control reads");
        assert_eq!(seen.opened.iter().filter(|path| path.ends_with("context.yaml")).count(), 1, "{:?}", seen.opened);
    }

    // ── A shipped import (`Name@<namespace>:stem`) ─────────────────────────

    const SHIPPED_PATH: &str = "host/partials/state.yaml";
    const SHIPPED_TEXT: &str = "kind: schema\ntypes:\n    state:\n        count: number\n        mode: string(category(pass))\n";
    static SHIPPED_DOCUMENTS: &[EmbeddedDocument<'static>] = &[EmbeddedDocument { path: SHIPPED_PATH, text: SHIPPED_TEXT }];
    const SHIPPED: ShippedSources = ShippedSources::new("host:", "host/partials", SHIPPED_DOCUMENTS);

    fn shipped_namespace(categories: &str) -> String {
        format!("kind: namespace-schema\nnamespace: ctx\ncategories: {categories}\n$schema:\n    $extends: state@host:state\n")
    }

    /// The annotation site in the shipped text, computed from the fixture:
    /// byte span, one-based line, one-based byte column.
    fn expected_shipped_site() -> (std::ops::Range<usize>, usize, usize) {
        let start = SHIPPED_TEXT.find("category(pass)").unwrap();
        let before = &SHIPPED_TEXT[..start];
        let line = before.matches('\n').count() + 1;
        let column = start - before.rfind('\n').map_or(0, |newline| newline + 1) + 1;
        (start..start + "category(pass)".len(), line, column)
    }

    #[test]
    fn a_shipped_import_prepares_when_its_category_is_listed() {
        Fixture::new().prepare_over(&shipped_namespace("[pass]"), SHIPPED).expect("`pass` is listed");
    }

    /// The annotation a shipped document wrote is located in its supplied
    /// text, under its carrier, beside the namespace's list.
    #[test]
    fn a_shipped_import_refusal_is_located_in_the_shipped_text() {
        let fixture = Fixture::new();
        let text = shipped_namespace("[Pass]");
        let error = fixture.prepare_over(&text, SHIPPED).expect_err("`pass` is not `Pass`");
        assert_eq!(undeclared(&error).0, "pass");
        assert_eq!(error.site.file, PathBuf::from(SHIPPED_PATH));
        assert_eq!(error.site.path, "types.state.mode");
        let (span, line, column) = expected_shipped_site();
        assert_eq!((line, column), (5, 22), "the fixture's own arithmetic");
        let position = error.site.position.as_ref().expect("the shipped text is held");
        assert_eq!((position.span.clone(), position.line, position.column), (span, line, column));
        assert_eq!(position.line_prefix, "        mode: string(");
        let [list] = error.related.as_slice() else { panic!("{:?}", error.related) };
        assert_eq!((list.file.as_path(), list.path.as_str()), (fixture.root.join("ctx.yaml").as_path(), "categories"));
        assert_eq!(site_text(&text, list), "[Pass]");
    }

    /// Disk and embedded preparation report one annotation site.
    #[test]
    fn disk_and_embedded_preparation_locate_a_shipped_annotation_alike() {
        let fixture = Fixture::new();
        let text = shipped_namespace("[Pass]");
        let disk = fixture.prepare_over(&text, SHIPPED).expect_err("disk refusal");
        let embedded =
            match prepare_embedded_namespace_document(&text, "host/ctx.yaml", &[], Sharing::Automatic, SHIPPED, PreparationMode::Runtime) {
                Err(NamespaceDocumentError::Invalid(SchemaError::NamespaceCategory(error))) => error,
                other => panic!("expected a category refusal, got {other:?}"),
            };
        assert_eq!(disk.site, embedded.site);
        assert!(disk.site.position.is_some());
    }

    /// The kind check reports the refusal at this document's list and keeps
    /// the located shipped site in its evidence.
    #[test]
    fn the_kind_check_keeps_the_located_shipped_site() {
        use simplified_schema::yaml_documents::LoadedYamlDocument;
        use simplified_schema::{ValidationEvidence, ValidationProblemCode};
        let fixture = Fixture::new();
        let text = shipped_namespace("[Pass]");
        let path = fixture.root.join("ctx.yaml");
        std::fs::write(&path, &text).unwrap();
        let document = LoadedYamlDocument::load(&text, &path).expect("loads");
        let problems = document.kind_checks("namespace-schema", document.json(), &[], &fixture.context(), SHIPPED);
        let [problem] = problems.as_slice() else { panic!("{problems:?}") };
        assert_eq!(problem.code, ValidationProblemCode::KindCheck);
        assert_eq!(problem.line, Some(3), "at the namespace's `categories:` list");
        let Some(ValidationEvidence::NamespaceCategory(category)) = &problem.evidence else { panic!("{problem:?}") };
        let (span, _, _) = expected_shipped_site();
        assert_eq!(category.site.position.as_ref().map(|position| position.span.clone()), Some(span));
    }
}

