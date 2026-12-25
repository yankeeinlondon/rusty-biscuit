//! The declaration-only type of a list's rows ([`rows_shape`]) and the
//! supplied facts that carry it to the passive call check
//! ([`DeclaredTypes::with_list_facts`], [`ComposeOptions::with_list_facts`]).
//!
//! The passive cases build a declaration from YAML text in memory, at a path
//! that does not exist, and type calls naming a file that does not exist:
//! typing never probes, opens, or evaluates anything. The composition cases
//! render a real list in a temp dir, so the supplied facts are the only
//! difference between a control and its edit.

use std::path::Path;
use std::sync::Arc;

use darkmatter::markdown::compose::expression::scope::Shape;
use darkmatter::markdown::compose::expression::{
    DeclaredTypes, TypeScope, expression_member_findings, expression_type, parse_spanned,
};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeReport};
use darkmatter::markdown::lists::{ListDeclaration, ListFacts, ListKind, RowKeyPolicy, rows_shape};
use darkmatter::markdown::Markdown;
use simplified_schema::member_envelope::ListRendering;
use tempfile::TempDir;

const MEMBER_CODE: &str = "dm.expression.undeclared_member";
const MISSING_LIST: &str = "/no/such/folder/roster.yaml";
const CALL: &str = "load_data('./missing-roster.yaml')";

/// A closed `$state` that declares the generated fields and `name`.
const CLOSED_STATE: &str = "$state:\n    $constraints: { closed: true }\n    name: string\n    id: string\n    index: number\n    count: number\n    is_first: boolean\n    is_last: boolean\n";

fn declaration_of(yaml: &str, kind: &ListKind) -> ListDeclaration {
    let root: serde_json::Map<String, serde_json::Value> = serde_yaml_ng::from_str(yaml).expect("YAML parses");
    ListDeclaration::from_document(&root, Path::new(MISSING_LIST), kind).expect("the declaration is valid")
}

/// Facts typing [`CALL`] by the built-in list `yaml` declares.
fn facts(yaml: &str) -> ListFacts {
    facts_for(yaml, &ListKind::Builtin)
}

fn facts_for(yaml: &str, kind: &ListKind) -> ListFacts {
    let mut facts = ListFacts::new();
    facts.insert(parse_spanned(CALL).unwrap().erase(), rows_shape(&declaration_of(yaml, kind)));
    facts
}

/// The undeclared members `text` reads under `facts`.
fn members(facts: &ListFacts, text: &str) -> Vec<String> {
    let declared = DeclaredTypes::new(None).with_list_facts(facts);
    let expr = parse_spanned(text).unwrap_or_else(|error| panic!("{text}: {error}"));
    expression_member_findings(&expr, text, &TypeScope::unguarded(&declared))
        .into_iter()
        .map(|finding| finding.member)
        .collect()
}

/// The callback reading `member` of each row of [`CALL`].
fn reading(member: &str) -> String {
    format!("map({CALL}, app => app.{member})")
}

/// `shape` as type text.
fn text(shape: &Shape) -> String {
    match shape {
        Shape::Unknown { .. } => "unknown".to_string(),
        Shape::Arms { arms, nullable } => {
            let mut parts: Vec<String> = arms.iter().map(simplified_schema::simplified::serialize_property_atom).collect();
            if *nullable {
                parts.push("null".to_string());
            }
            parts.join(" | ")
        }
    }
}

/// The type text of `text` under `facts`.
fn type_of(facts: &ListFacts, text_of: &str) -> String {
    let declared = DeclaredTypes::new(None).with_list_facts(facts);
    let expr = parse_spanned(text_of).unwrap();
    text(&expression_type(&expr, &TypeScope::unguarded(&declared)))
}

#[test]
fn without_facts_an_uncontracted_list_read_stays_open() {
    let none = ListFacts::new();
    assert!(members(&none, &reading("slugg")).is_empty());
    assert_eq!(type_of(&none, &format!("map({CALL}, app => app.index)")), "unknown[]");
}

#[test]
fn a_closed_state_makes_a_misspelled_member_provable_and_offers_template_keys() {
    let closed = facts(&format!("kind: list\ntemplate:\n    slug: x\n{CLOSED_STATE}list: [a]\n"));
    assert!(members(&closed, &reading("slug")).is_empty(), "a template key is a member");
    assert!(members(&closed, &reading("name")).is_empty());
    assert_eq!(members(&closed, &reading("slugg")), ["slugg"]);
}

#[test]
fn an_open_or_absent_state_never_proves_a_member_undeclared() {
    let open = facts("kind: list\ntemplate:\n    slug: x\n$state:\n    name: string\nlist: [a]\n");
    assert!(members(&open, &reading("slugg")).is_empty());
    let absent = facts("kind: list\nlist: [a]\n");
    assert!(members(&absent, &reading("anything")).is_empty());
}

#[test]
fn generated_fields_and_name_have_fixed_types() {
    let open = facts("kind: list\nlist: [a]\n");
    for (member, ty) in [
        ("name", "string[]"),
        ("id", "string[]"),
        ("index", "number[]"),
        ("count", "number[]"),
        ("is_first", "boolean[]"),
        ("is_last", "boolean[]"),
    ] {
        assert_eq!(type_of(&open, &format!("map({CALL}, app => app.{member})")), ty, "{member}");
    }
}

#[test]
fn a_raw_coercible_or_defaulted_field_is_unknown_and_may_be_absent() {
    // `$state` validates a copy: a row may write `"3"` for a number, and a
    // default fills only the copy, so the returned field is neither typed
    // by its declaration nor present.
    let declared = facts(
        "kind: list\n$state:\n    $constraints: { closed: true }\n    name: string\n    rank: number\n    tier: string(default(free))\n    id: string\n    index: number\n    count: number\n    is_first: boolean\n    is_last: boolean\nlist: [a]\n",
    );
    assert_eq!(type_of(&declared, &format!("map({CALL}, app => app.rank)")), "unknown[]");
    assert_eq!(type_of(&declared, &format!("map({CALL}, app => app.tier)")), "unknown[]");
    // A template default may be overridden by any row: unknown too.
    let template = facts("kind: list\ntemplate:\n    slug: x\nlist: [a]\n");
    assert_eq!(type_of(&template, &format!("map({CALL}, app => app.slug)")), "unknown[]");
}

#[test]
fn a_root_union_state_keeps_its_alternatives() {
    let arm = |field: &str| {
        format!("  - $constraints: {{ closed: true }}\n    {field}: string\n    name: string\n    id: string\n    index: number\n    count: number\n    is_first: boolean\n    is_last: boolean\n")
    };
    let union = facts(&format!("kind: list\n$state:\n{}{}list: [a]\n", arm("url"), arm("path")));
    assert!(members(&union, &reading("url")).is_empty(), "a field one alternative declares is known");
    assert!(members(&union, &reading("path")).is_empty());
    assert_eq!(members(&union, &reading("urll")), ["urll"], "every alternative is closed and excludes it");
    // A referenced arm is unknown, so it may declare anything.
    let referenced = facts(&format!("kind: list\n$state:\n{}  - ./elsewhere.yaml\nlist: [a]\n", arm("url")));
    assert!(members(&referenced, &reading("urll")).is_empty());
}

#[test]
fn a_nonlocal_state_or_an_imported_member_is_never_resolved() {
    // A wholly external `$state` leaves the row open; nothing is read.
    let external = facts("kind: list\n$state: ./missing-state.yaml\nlist: [a]\n");
    assert!(members(&external, &reading("slugg")).is_empty());
    // An imported member stays a known key of unknown type; the inline
    // mapping's closure still holds.
    let imported = facts(&format!("kind: list\n{CLOSED_STATE}    owner: Owner@./missing-types.yaml\nlist: [a]\n"));
    assert!(members(&imported, &reading("owner")).is_empty());
    assert_eq!(type_of(&imported, &format!("map({CALL}, app => app.owner)")), "unknown[]");
    assert_eq!(members(&imported, &reading("ownerr")), ["ownerr"]);
    // A spread composes members the declaration cannot see: open.
    let spread = facts("kind: list\n$state:\n    $constraints: { closed: true }\n    $extends: Base@./missing-types.yaml\n    name: string\nlist: [a]\n");
    assert!(members(&spread, &reading("anything")).is_empty());
}

#[test]
fn host_execution_keys_are_members_of_a_registered_list() {
    let rendering = ListRendering {
        rows_property: "sequence".to_string(),
        execution_keys: vec!["prompt".to_string()],
        reserved_keys: Vec::new(),
        execution_only_keys: Vec::new(),
        reserved_template_keys: Vec::new(),
    };
    let kind = ListKind::Registered(Arc::new(RowKeyPolicy::from_rendering(&rendering)));
    // A closed state view: execution keys are outside it but still rows'.
    let registered = facts_for(&format!("kind: sequence\n{CLOSED_STATE}sequence: [a]\n"), &kind);
    assert!(members(&registered, &reading("prompt")).is_empty());
    assert_eq!(members(&registered, &reading("promptt")), ["promptt"]);
}

#[test]
fn an_explicit_contract_types_its_call_ahead_of_the_facts() {
    let closed = facts(&format!("kind: list\ntemplate:\n    slug: x\n{CLOSED_STATE}list: [a]\n"));
    let contracted = "map(load_data('./missing-roster.yaml', '{ slugg: string }[]'), app => app.slugg)";
    // The facts key the uncontracted call; this one is typed by its `as`.
    let mut both = closed.clone();
    both.insert(
        parse_spanned("load_data('./missing-roster.yaml', '{ slugg: string }[]')").unwrap().erase(),
        rows_shape(&declaration_of(&format!("kind: list\n{CLOSED_STATE}list: [a]\n"), &ListKind::Builtin)),
    );
    assert!(members(&both, contracted).is_empty(), "the contract declares `slugg`");
    assert_eq!(
        members(&both, "map(load_data('./missing-roster.yaml', '{ slugg: string }[]'), app => app.slug)"),
        ["slug"]
    );
    // A literal `null` contract is no contract.
    assert_eq!(members(&closed, "map(load_data('./missing-roster.yaml', null), app => app.slugg)"), Vec::<String>::new());
}

/// Composes `doc.md` in `dir` with `facts` supplied when `Some`.
fn compose(dir: &Path, facts: Option<ListFacts>) -> ComposeReport {
    let path = dir.join("doc.md");
    let mut options =
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")).with_source_file(path.clone());
    if let Some(facts) = facts {
        options = options.with_list_facts(Arc::new(facts));
    }
    let (_, report) = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with_warnings(&crate::request_support::request_at(dir, options))
        .unwrap_or_else(|failure| panic!("composes: {}", failure.error));
    report
}

#[test]
fn composition_reports_a_misspelled_member_only_with_supplied_facts() {
    let dir = TempDir::new().unwrap();
    let list = format!("kind: list\ntemplate:\n    slug: '{{{{ name }}}}-x'\n{CLOSED_STATE}    slug: string\nlist: [wezterm, conemu]\n");
    std::fs::write(dir.path().join("roster.yaml"), &list).unwrap();
    std::fs::write(
        dir.path().join("doc.md"),
        "---\nslugs: \"{{ map(load_data('./roster.yaml'), app => app.slugg) }}\"\n---\nbody\n",
    )
    .unwrap();
    let count = |report: &ComposeReport| report.warnings.iter().filter(|warning| warning.code.as_deref() == Some(MEMBER_CODE)).count();
    assert_eq!(count(&compose(dir.path(), None)), 0, "an uncontracted read is open without facts");
    let root: serde_json::Map<String, serde_json::Value> = serde_yaml_ng::from_str(&list).unwrap();
    let declaration = ListDeclaration::from_document(&root, &dir.path().join("roster.yaml"), &ListKind::Builtin).unwrap();
    let mut supplied = ListFacts::new();
    supplied.insert(parse_spanned("load_data('./roster.yaml')").unwrap().erase(), rows_shape(&declaration));
    assert_eq!(count(&compose(dir.path(), Some(supplied.clone()))), 1);
    // The control spelling reports nothing with the same facts.
    std::fs::write(
        dir.path().join("doc.md"),
        "---\nslugs: \"{{ map(load_data('./roster.yaml'), app => app.slug) }}\"\n---\nbody\n",
    )
    .unwrap();
    assert_eq!(count(&compose(dir.path(), Some(supplied))), 0);
}
