//! A list's caller requirements (`$schema`) must be one object schema
//! however they are written: an inline root union is refused by the shared
//! carrier check, and a reference is judged by the root it resolves to (a
//! SimplifiedSchema root union, a JSON Schema `anyOf`/`oneOf` root, or a
//! non-object JSON Schema type), before any caller value is checked.
//! `$state` keeps its root unions.
//!
//! Every fixture lives in its own temporary directory and is read through
//! `load_data` in an ordinary composition.

use std::path::PathBuf;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeFailure, ComposeOptions};
use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
use tempfile::TempDir;

const UNION: &str = "kind: schema\n$schema:\n    - topic: string(required)\n    - subject: string(required)\n";
const OBJECT: &str = "kind: schema\n$schema:\n    topic: string(required)\n";
const DRAFT: &str = "\"$schema\": \"https://json-schema.org/draft/2020-12/schema\"";

struct Fixture {
    _temp: TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        Self { _temp: temp, root }
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.root.join(name), text).expect("write fixture");
    }

    /// Composes a caller with `frontmatter` that renders `roster.yaml`.
    fn compose(&self, frontmatter: &str) -> Result<String, Box<ComposeFailure>> {
        self.write("doc.md", &format!("---\n{frontmatter}---\n{{{{ as_json(load_data('./roster.yaml')) }}}}\n"));
        let document = self.root.join("doc.md");
        let request = crate::request_support::request(ComposeOptions::new().with_source_file(&document));
        Markdown::try_from(document.as_path())
            .expect("document loads")
            .compose_with_warnings(&request)
            .map(|(composed, _)| composed.content().trim().to_string())
    }

    #[track_caller]
    fn refusal(&self, frontmatter: &str) -> (ListError, Box<ComposeFailure>) {
        let failure = self.compose(frontmatter).expect_err("the list is refused");
        let error = ListError::find_in(&failure.error).cloned().unwrap_or_else(|| panic!("no list failure: {}", failure.error));
        (error, failure)
    }
}

/// The repro: a referenced two-arm union is refused as the declaration,
/// whether the caller satisfies one arm or neither, and never reaches the
/// caller check; the record is at the list's reference.
#[test]
fn a_referenced_union_is_refused_before_any_caller_value() {
    let fixture = Fixture::new();
    fixture.write("union.yaml", UNION);
    let roster = "kind: list\n$schema: ./union.yaml\nlist: []\n";
    fixture.write("roster.yaml", roster);

    for frontmatter in ["topic: Rust\n", "title: none\n"] {
        let (error, failure) = fixture.refusal(frontmatter);
        assert_eq!(
            (error.code(), error.property(), error.reason(), error.key()),
            (ListErrorCode::InvalidDeclaration, "/$schema", Some(ListReason::WrongType), Some("$schema")),
            "{frontmatter}"
        );
        assert_eq!(error.source_file(), Some(fixture.root.join("roster.yaml").as_path()));
        assert!(error.message().contains("`./union.yaml` resolves to a root union of 2 arms"), "{}", error.message());

        let records = error_diagnostics(&failure.error);
        assert_eq!(records.len(), 1, "{records:#?}");
        assert_eq!(records[0].code, "dm.list.invalid_declaration");
        let location = records[0].data_location.as_ref().expect("a data location");
        assert_eq!(location.file, biscuit_file::to_forward_slash_string(&fixture.root.join("roster.yaml")));
        assert_eq!(location.pointer.as_deref(), Some("/$schema"));
        assert_eq!((location.line, location.column), (Some(2), Some(10)));
    }
}

/// Control: the same requirement as a single object file renders for a
/// caller that meets it and is a requirement failure for one that does not.
#[test]
fn a_referenced_object_schema_checks_the_caller() {
    let fixture = Fixture::new();
    fixture.write("object.yaml", OBJECT);
    fixture.write("roster.yaml", "kind: list\n$schema: ./object.yaml\nlist: []\n");

    assert_eq!(fixture.compose("topic: Rust\n").expect("the caller meets it"), "[]");
    let (error, _) = fixture.refusal("title: none\n");
    assert_eq!((error.code(), error.key()), (ListErrorCode::Requirement, Some("topic")));
}

/// The inline union and a union reached through another schema file are
/// refused at the same place as the direct reference.
#[test]
fn an_inline_or_chained_union_is_refused_at_the_declaration() {
    let fixture = Fixture::new();
    fixture.write("union.yaml", UNION);
    fixture.write("chain.yaml", "kind: schema\n$schema: ./union.yaml\n");
    for declaration in ["$schema:\n    - topic: string(required)\n    - subject: string(required)\n", "$schema: ./chain.yaml\n"] {
        fixture.write("roster.yaml", &format!("kind: list\n{declaration}list: []\n"));
        let (error, _) = fixture.refusal("topic: Rust\n");
        assert_eq!(
            (error.code(), error.property(), error.reason()),
            (ListErrorCode::InvalidDeclaration, "/$schema", Some(ListReason::WrongType)),
            "{declaration}"
        );
    }
}

/// A JSON Schema target is judged by its own root: an `anyOf` or `oneOf`
/// root (with no `type`) and a non-object `type` are refused; an object
/// root checks the caller.
#[test]
fn a_json_schema_target_must_be_an_object_root() {
    let fixture = Fixture::new();
    fixture.write("roster.yaml", "kind: list\n$schema: ./requirements.json\nlist: []\n");
    let arms = "[{\"type\": \"object\", \"required\": [\"topic\"]}, {\"type\": \"object\", \"required\": [\"subject\"]}]";
    let refused = [
        (format!("{{{DRAFT}, \"anyOf\": {arms}}}"), "a root union (`anyOf`)"),
        (format!("{{{DRAFT}, \"oneOf\": {arms}}}"), "a root union (`oneOf`)"),
        (format!("{{{DRAFT}, \"type\": \"array\"}}"), "a schema of type \"array\""),
        (format!("{{{DRAFT}, \"type\": \"string\"}}"), "a schema of type \"string\""),
        (format!("{{{DRAFT}, \"$ref\": \"#/$defs/either\", \"$defs\": {{\"either\": {{\"anyOf\": {arms}}}}}}}"), "a root union (`anyOf`)"),
        (format!("{{{DRAFT}, \"allOf\": [{{\"oneOf\": {arms}}}]}}"), "a root union (`oneOf`)"),
        (format!("{{{DRAFT}, \"allOf\": [{{\"$ref\": \"#/$defs/list\"}}], \"$defs\": {{\"list\": {{\"type\": \"array\"}}}}}}"), "a schema of type \"array\""),
    ];
    for (schema, found) in refused {
        fixture.write("requirements.json", &schema);
        let (error, _) = fixture.refusal("topic: Rust\n");
        assert_eq!(
            (error.code(), error.property(), error.reason()),
            (ListErrorCode::InvalidDeclaration, "/$schema", Some(ListReason::WrongType)),
            "{schema}"
        );
        assert!(error.message().ends_with(found), "{}", error.message());
    }

    fixture.write("requirements.json", &format!("{{{DRAFT}, \"type\": \"object\", \"required\": [\"topic\"]}}"));
    assert_eq!(fixture.compose("topic: Rust\n").expect("an object root"), "[]");
    fixture.write(
        "requirements.json",
        &format!("{{{DRAFT}, \"$ref\": \"#/$defs/needs\", \"$defs\": {{\"needs\": {{\"type\": \"object\", \"required\": [\"topic\"]}}}}}}"),
    );
    assert_eq!(fixture.compose("topic: Rust\n").expect("a referenced object root"), "[]");
    let (error, _) = fixture.refusal("title: none\n");
    assert_eq!(error.code(), ListErrorCode::Requirement);
}

/// Control: `$state` keeps its root unions, inline or referenced.
#[test]
fn a_state_union_stays_legal() {
    let fixture = Fixture::new();
    fixture.write("union.yaml", UNION);
    for declaration in ["$state: ./union.yaml\n", "$state:\n    - topic: string(required)\n    - subject: string(required)\n"] {
        fixture.write("roster.yaml", &format!("kind: list\n{declaration}list:\n    - {{ name: a, subject: s }}\n"));
        let rows = fixture.compose("title: none\n").unwrap_or_else(|failure| panic!("{declaration}: {}", failure.error));
        let rows: serde_json::Value = serde_json::from_str(&rows).expect("rows are JSON");
        assert_eq!(rows[0]["subject"], "s", "{declaration}");
    }
}
