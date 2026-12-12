//! Darkmatter's built-in globals assembled from one `kind: namespace-schema`
//! file each ([`GlobalCatalog::from_namespace_sources`]): the shipped files are
//! the built-in catalog, each declaration keeps where it is authored, and
//! every malformed file is refused at its position.
//!
//! The reader under test takes texts, so the matrix edits one shipped file
//! per cell. An invalid cell's outcome is one [`CatalogError`]
//! naming the file; the listed exceptions load: `extend: false`, an absent
//! or empty `types`, and `$schema: {}` for `env`.
//!
//! Boundary: the library's public API in-process (F1).

use darkmatter::markdown::schemas::catalog::{
    BuiltinCategoryFault, CatalogError, CatalogErrorReason, DARKMATTER_CATALOG_IDENTITY, DARKMATTER_GLOBALS, GlobalCatalog, GlobalCatalogRecord,
};
use darkmatter::markdown::schemas::{darkmatter_base_json_schema, shipped_sources};
use serde_json::Value;
use simplified_schema::{SchemaRoot, SchemaShape, to_json_schema, to_json_schema_with_definitions};

/// The virtual folder of the namespace files, beside the `partials/` they
/// import from.
const FOLDER: &str = "darkmatter/registration";

/// Each global's file: its name, its text, and the type it extends.
const FILES: [(&str, &str, &str); 6] = [
    ("fm", include_str!("../../../registration/fm.yaml"), "fm@./partials/fm.yaml"),
    ("ctx", include_str!("../../../registration/ctx.yaml"), "context@./partials/context-variables.yaml"),
    ("current", include_str!("../../../registration/current.yaml"), "context@./partials/context-variables.yaml"),
    ("env", include_str!("../../../registration/env.yaml"), ""),
    ("err", include_str!("../../../registration/err.yaml"), "err@./partials/error.yaml"),
    ("timing", include_str!("../../../registration/timing.yaml"), "timing@./partials/timing.yaml"),
];

fn path(name: &str) -> String {
    format!("{FOLDER}/{name}.yaml")
}

fn text(name: &str) -> String {
    let (_, text, _) = FILES.iter().find(|(file, ..)| *file == name).expect("a built-in global");
    // A checkout may hold CRLF.
    text.replace("\r\n", "\n")
}

/// The valid files in catalog order.
fn files() -> Vec<(String, String)> {
    FILES.iter().map(|(name, ..)| (path(name), text(name))).collect()
}

fn load(files: &[(String, String)]) -> Result<GlobalCatalog, CatalogError> {
    let sources: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    GlobalCatalog::from_namespace_sources(&sources)
}

/// The set with `name`'s file reading `text`, that file first: its outcome
/// does not depend on the order the files are given in.
fn load_with(name: &str, text: impl Into<String>) -> Result<GlobalCatalog, CatalogError> {
    let mut files = files();
    files.retain(|(file, _)| *file != path(name));
    files.insert(0, (path(name), text.into()));
    load(&files)
}

/// `name`'s file with `from` replaced once.
fn edit(name: &str, from: &str, to: &str) -> String {
    let text = text(name);
    assert_eq!(text.matches(from).count(), 1, "`{from}` occurs once in:\n{text}");
    text.replacen(from, to, 1)
}

fn reason(error: &CatalogError) -> &'static str {
    match error.reason {
        CatalogErrorReason::Yaml(_) => "Yaml",
        CatalogErrorReason::Missing => "Missing",
        CatalogErrorReason::Null => "Null",
        CatalogErrorReason::WrongType { .. } => "WrongType",
        CatalogErrorReason::Empty => "Empty",
        CatalogErrorReason::WrongKind { .. } => "WrongKind",
        CatalogErrorReason::Unknown => "Unknown",
        CatalogErrorReason::Resolve(_) => "Resolve",
        CatalogErrorReason::Mismatch(_) => "Mismatch",
        CatalogErrorReason::Duplicate(_) => "Duplicate",
        CatalogErrorReason::Extension => "Extension",
        CatalogErrorReason::SlotsNotAllowed(_) => "SlotsNotAllowed",
        CatalogErrorReason::Category(_) => "Category",
    }
}

/// Loading `text` as `name`'s file is refused in that file, at `field` with
/// `why`, on `line` (`None` when the reader records no position).
#[track_caller]
fn assert_refused(name: &str, text: &str, field: &str, why: &str, line: Option<usize>) -> CatalogError {
    let error = load_with(name, text).err().unwrap_or_else(|| panic!("refused:\n{text}"));
    assert_eq!((error.field.as_str(), reason(&error)), (field, why), "{error}\n{text}");
    assert_eq!(error.catalog, path(name), "{error}\n{text}");
    assert_eq!(error.position.as_ref().map(|at| at.line), line, "{error}\n{text}");
    let place = line.map_or_else(|| path(name), |line| format!("{}:{line}:", path(name)));
    assert!(error.to_string().contains(&place), "{error}");
    error
}

// ── what the files declare ──────────────────────────────────────────────────

/// The files, in any order, are the built-in catalog that the shipped
/// artifact holds, down to where each member is authored.
#[test]
fn the_namespace_files_are_the_built_in_catalog() {
    let files = files();
    let loaded = load(&files).expect("the namespace files load");
    let reversed: Vec<_> = files.into_iter().rev().collect();
    assert_eq!(load(&reversed).expect("in any order"), loaded);

    assert_eq!(&loaded, GlobalCatalog::darkmatter());
    let names: Vec<_> = loaded.globals().map(|global| global.name()).collect();
    assert_eq!(names, ["fm", "ctx", "current", "env", "err", "timing"]);
    assert!(loaded.current_extension().is_none());
}

/// The document baseline is the `fm` namespace's, with the same shared
/// types stored in the same order.
#[test]
fn the_fm_namespace_is_the_document_baseline() {
    let loaded = load(&files()).expect("the namespace files load");
    let (schema, definitions) = loaded.baseline().expect("`fm` is declared");
    let lowered = to_json_schema_with_definitions(&schema, &definitions).expect("lowers");
    assert_eq!(lowered.to_string(), darkmatter_base_json_schema().to_string());
}

#[test]
fn an_empty_env_is_an_open_object_naming_no_member() {
    let loaded = load(&files()).expect("the namespace files load");
    let env = loaded.global("env").expect("env");
    assert_eq!(env.shape(), None);
    assert_eq!(env.member("HOME"), None);
    let mut shape = SchemaShape::default();
    shape.properties.insert("env".into(), env.definition().clone());
    let lowered = to_json_schema(&SchemaRoot::Single(shape)).expect("lowers");
    assert_eq!(lowered["properties"]["env"]["anyOf"][1], serde_json::json!({ "type": "object" }), "{lowered}");

    // Members may be named; keys may not be closed or constrained away.
    let named = load_with("env", edit("env", "$schema: {}", "$schema: { HOME: string }")).expect("a named member");
    assert!(named.global("env").is_some_and(|env| env.member("HOME").is_some()));
    for schema in ["{ $constraints: { closed: true } }", "{ $constraints: { min-keys: 1 } }"] {
        assert_refused("env", &edit("env", "$schema: {}", &format!("$schema: {schema}")), "$schema", "Empty", Some(4));
    }
}

#[test]
fn an_empty_root_other_than_env_is_refused() {
    for name in ["fm", "ctx", "current", "err", "timing"] {
        let (.., extends) = FILES.iter().find(|(file, ..)| *file == name).unwrap();
        let empty = edit(name, &format!("$schema:\n    $extends: {extends}"), "$schema: {}");
        let line = empty.lines().position(|line| line.starts_with("$schema:")).expect("a `$schema` line") + 1;
        assert_refused(name, &empty, "$schema", "Empty", Some(line));
    }
}

#[test]
fn a_current_that_differs_from_ctx_is_refused() {
    for (name, line) in [("current", 5), ("ctx", 5)] {
        // A categorized member, so `ctx` passes its own category check.
        let extended = format!("{}    extra: \"string(category(Agent))\"\n", text(name));
        let error = load_with(name, extended).expect_err("the shapes differ");
        // `current` is the global that must match, whichever file was edited.
        assert_eq!((error.catalog.as_str(), error.field.as_str()), (path("current").as_str(), "$schema"), "{error}");
        assert!(matches!(&error.reason, CatalogErrorReason::Mismatch(other) if other == "ctx"), "{error}");
        assert_eq!(error.position.map(|at| at.line), Some(line));
    }
}

// ── ctx categories ──────────────────────────────────────────────────────────

/// `ctx` and `current` with `members` added to each `$schema`, so the two
/// shapes stay equal and only `ctx`'s category rule decides.
fn load_ctx_with(members: &str) -> Result<GlobalCatalog, CatalogError> {
    let mut files = files();
    for (file, text) in &mut files {
        if *file == path("ctx") || *file == path("current") {
            text.push_str(members);
        }
    }
    load(&files)
}

/// `ctx`'s list is kept in authored order with its positions, and only
/// `ctx` lists categories.
#[test]
fn the_ctx_categories_are_kept_as_authored() {
    let loaded = load(&files()).expect("the namespace files load");
    let categories = loaded.global("ctx").and_then(|ctx| ctx.categories()).expect("ctx lists categories");
    let shown: Vec<_> = categories.iter().map(|c| (c.name.as_str(), c.description.as_deref(), c.line, c.column)).collect();
    let names = [
        "Invocation", "Document", "Date and Time", "Repository", "File Changes", "Languages", "Documents",
        "Operating System", "Hardware", "Network", "Agent",
    ];
    let expected: Vec<_> = names.iter().enumerate().map(|(index, name)| (*name, None, index + 5, 7)).collect();
    assert_eq!(shown, expected);
    for name in ["fm", "current", "env", "err", "timing"] {
        assert_eq!(loaded.global(name).and_then(|global| global.categories()), None, "{name}");
    }
    // A categorized member of `ctx`'s own joins the inherited ones.
    let extended = load_ctx_with("    extra: \"string(category(Agent))\"\n").expect("a categorized member loads");
    assert!(extended.global("ctx").and_then(|ctx| ctx.member("extra")).is_some());
}

/// `ctx` and the base `current` resolve the same members side by side,
/// categories included; only `ctx` lists them.
#[test]
fn ctx_and_current_resolve_the_same_categorized_members() {
    let loaded = load(&files()).expect("the namespace files load");
    let (ctx, current) = (loaded.global("ctx").expect("ctx"), loaded.global("current").expect("current"));
    let (ctx_shape, current_shape) = (ctx.shape().expect("ctx shape"), current.shape().expect("current shape"));
    assert_eq!(ctx_shape.properties.len(), 100);
    assert_eq!(ctx_shape.properties.keys().collect::<Vec<_>>(), current_shape.properties.keys().collect::<Vec<_>>());
    for (name, member) in &ctx_shape.properties {
        let other = &current_shape.properties[name];
        assert!(
            simplified_schema::resolve::same_resolved_value(member, ctx.definitions(), other, current.definitions()),
            "ctx.{name} and current.{name} resolve alike"
        );
        let category = |definition: &simplified_schema::PropertyDef| match definition {
            simplified_schema::PropertyDef::Single(atom) => atom
                .property_constraints()
                .find_map(|constraint| match constraint {
                    simplified_schema::Constraint::Category(category) => Some(category.as_str().to_string()),
                    _ => None,
                }),
            simplified_schema::PropertyDef::Union(_) => None,
        };
        assert!(category(member).is_some() && category(member) == category(other), "ctx.{name}");
    }
    assert!(ctx.categories().is_some() && current.categories().is_none());
}

/// The built-in `ctx` is refused without a list (omitted or null), at its
/// `namespace`.
#[test]
fn a_ctx_without_categories_is_refused_at_its_namespace() {
    let block = text("ctx");
    let start = block.find("categories:\n").expect("a list");
    let end = block.find("$schema:").expect("a payload");
    for list in ["", "categories:\n", "categories: null\n"] {
        let edited = format!("{}{list}{}", &block[..start], &block[end..]);
        let error = assert_refused("ctx", &edited, "", "Category", Some(2));
        assert!(matches!(&error.reason, CatalogErrorReason::Category(fault) if **fault == BuiltinCategoryFault::MissingList), "{error}");
        assert!(error.to_string().contains("categories:"), "{error}");
    }
}

/// Each direct `ctx` member needs exactly one category on its own atom,
/// reported at the member's key; an annotation repeated through a named
/// scalar and its use site counts twice, and one written only inside the
/// member's value or on a union alternative counts for nothing.
#[test]
fn a_ctx_member_without_exactly_one_category_is_refused_at_its_key() {
    let uncategorized = |member: &str| BuiltinCategoryFault::Uncategorized { member: member.to_string() };
    for (members, fault, line) in [
        ("    extra: string\n", uncategorized("extra"), 18),
        (
            "    extra: \"stamp(category(Agent))\"\ntypes:\n    stamp: \"string(category(Agent))\"\n",
            BuiltinCategoryFault::Repeated { member: "extra".into(), count: 2 },
            18,
        ),
        ("    nested: \"{ inner: string(category(Agent)) }\"\n", uncategorized("nested"), 18),
        ("    either: \"string(category(Agent)) | number(category(Agent))\"\n", uncategorized("either"), 18),
    ] {
        let error = load_ctx_with(members).expect_err("refused");
        assert!(matches!(&error.reason, CatalogErrorReason::Category(found) if **found == fault), "{members}: {error}");
        assert_eq!(error.catalog, path("ctx"), "{error}");
        assert_eq!(error.position.as_ref().map(|at| (at.line, at.column)), Some((line, 5)), "{members}: {error}");
        assert_eq!(error.position.as_ref().map(|at| at.line_prefix.as_str()), Some("    "), "{error}");
    }
}

/// An annotation the list does not name is the shared namespace
/// preparation's refusal, before the built-in rule is consulted.
#[test]
fn an_undeclared_ctx_category_is_the_shared_refusal() {
    let error = load_ctx_with("    extra: \"string(category(agent))\"\n").expect_err("refused");
    let CatalogErrorReason::Resolve(cause) = &error.reason else { panic!("{error}") };
    assert!(matches!(**cause, simplified_schema::SchemaError::NamespaceCategory(_)), "{error}");
    assert_eq!(error.catalog, path("ctx"), "{error}");
}

// ── provenance ──────────────────────────────────────────────────────────────

/// The line `line` of the shipped or namespace file `source`.
fn source_line(files: &[(String, String)], source: &str, line: usize) -> String {
    let text = files
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .chain(shipped_sources().documents().iter().map(|document| (document.path, document.text)))
        .find_map(|(path, text)| (path == source).then_some(text))
        .unwrap_or_else(|| panic!("`{source}` is a built-in source"));
    text.lines().nth(line - 1).unwrap_or_else(|| panic!("`{source}` has line {line}")).to_string()
}

/// Each global is located at its `namespace`, and every one of its members
/// at that member's key in the file that wrote it.
#[test]
fn every_global_and_member_is_located_where_it_is_authored() {
    let files = files();
    let loaded = load(&files).expect("the namespace files load");
    for (name, _, extends) in FILES {
        let global = loaded.global(name).expect(name);
        let provenance = global.provenance().unwrap_or_else(|| panic!("`{name}` is located"));
        assert_eq!((provenance.source.as_str(), provenance.line, provenance.column), (path(name).as_str(), 2, 12), "{name}");

        let members: Vec<&String> = global.shape().map(|shape| shape.properties.keys().collect()).unwrap_or_default();
        assert_eq!(provenance.members.len(), members.len(), "{name}");
        let library = extends.split_once("@./").map(|(_, file)| format!("{FOLDER}/{file}"));
        for member in members {
            let origin = provenance.members.get(member).unwrap_or_else(|| panic!("`{name}.{member}` is located"));
            assert_eq!(Some(&origin.source), library.as_ref(), "{name}.{member}");
            let line = source_line(&files, &origin.source, origin.line);
            let key = &line[origin.column - 1..];
            assert!(
                key.starts_with(&format!("{member}:")) || key.starts_with(&format!("\"{member}\":")),
                "{name}.{member} is at `{line}`"
            );
        }
    }
}

/// A member written in the namespace is located there, beside inherited
/// ones; one the namespace redeclares moves to it.
#[test]
fn a_member_written_in_the_namespace_is_located_in_it() {
    let own = format!("{}    title: string\n    own: string\n", text("fm"));
    let loaded = load_with("fm", own).expect("own members join inherited ones");
    let members = &loaded.global("fm").and_then(|fm| fm.provenance()).expect("located").members;
    for (member, line) in [("title", 6), ("own", 7)] {
        let origin = &members[member];
        assert_eq!((origin.source.as_str(), origin.line, origin.column), (path("fm").as_str(), line, 5), "{member}");
    }
    assert_eq!(members["tags"].source, format!("{FOLDER}/partials/fm.yaml"));
}

/// Positions survive a record's write and read, and an aggregate catalog
/// has none.
#[test]
fn provenance_round_trips_through_a_record() {
    let loaded = load(&files()).expect("the namespace files load");
    let record = GlobalCatalogRecord::of(DARKMATTER_CATALOG_IDENTITY, &loaded);
    let written = serde_json::to_string(&record).expect("encodes");
    let read: GlobalCatalogRecord = serde_json::from_str(&written).expect("decodes");
    let again = GlobalCatalog::from_record(read, DARKMATTER_GLOBALS).expect("accepted");
    assert_eq!(again, loaded);
    assert!(again.globals().all(|global| global.provenance().is_some()));
    assert_eq!(again.global("ctx").and_then(|ctx| ctx.categories()), loaded.global("ctx").and_then(|ctx| ctx.categories()));
    assert!(again.global("ctx").and_then(|ctx| ctx.categories()).is_some_and(|categories| categories.len() == 11));
    let rewritten = serde_json::to_string(&GlobalCatalogRecord::of(DARKMATTER_CATALOG_IDENTITY, &again)).expect("encodes");
    assert_eq!(rewritten, written);

    let aggregate: Value =
        serde_json::to_value(GlobalCatalogRecord::of("host/globals.yaml", &custom_catalog())).expect("encodes");
    assert_eq!(aggregate["globals"][0]["provenance"], Value::Null, "{aggregate}");
    assert_eq!(aggregate["globals"][0]["categories"], Value::Null, "{aggregate}");
    for member in ["provenance", "categories"] {
        let mut without = aggregate.clone();
        without["globals"][0].as_object_mut().expect("a global").remove(member);
        let error = serde_json::from_value::<GlobalCatalogRecord>(without).expect_err("the member is always written");
        assert!(error.to_string().contains(member), "{error}");
    }
}

/// A caller's own aggregate catalog.
fn custom_catalog() -> GlobalCatalog {
    use darkmatter::markdown::schemas::catalog::GlobalRequirement;
    let text = "kind: schema\n$schema:\n    run: \"{ id: string }\"\n";
    GlobalCatalog::from_documents("host/globals.yaml", &[("host/globals.yaml", text)], &[GlobalRequirement::shape("run")])
        .expect("the catalog loads")
}

// ── input robustness: the files ─────────────────────────────────────────────

#[test]
fn a_missing_or_unexpected_file_is_refused() {
    for (name, ..) in FILES {
        let mut files = files();
        files.retain(|(file, _)| *file != path(name));
        let error = load(&files).expect_err("a global is missing");
        assert_eq!((error.catalog.as_str(), error.field.as_str(), reason(&error)), (DARKMATTER_CATALOG_IDENTITY, name, "Missing"));
        assert!(error.to_string().contains(name), "{error}");
    }
    assert_eq!(reason(&load(&[]).expect_err("no file")), "Missing");

    assert_refused("timing", &edit("timing", "namespace: timing", "namespace: fmx"), "namespace", "Unknown", Some(2));

    let mut files = files();
    files.push((format!("{FOLDER}/more.yaml"), text("env")));
    let error = load(&files).expect_err("a second `env`");
    assert_eq!((error.catalog.as_str(), error.field.as_str()), ("darkmatter/registration/more.yaml", "namespace"), "{error}");
    assert!(matches!(&error.reason, CatalogErrorReason::Duplicate(first) if *first == path("env")), "{error}");
    assert_eq!(error.position.map(|at| at.line), Some(2));
}

#[test]
fn a_file_that_is_not_one_yaml_mapping_is_refused() {
    assert_refused("env", "", "", "Null", None);
    assert_refused("env", "just text\n", "", "WrongType", None);
    assert_refused("env", "- a\n", "", "WrongType", None);
    let control = text("env");
    for (bad, line) in [
        (format!("{control}bad: [\n"), 6),
        (format!("{control}]garbage\n"), 5),
        (format!("{control}---\nkind: namespace-schema\n"), 5),
        (edit("env", "namespace: env\n", "namespace: env\nnamespace: env\n"), 3),
    ] {
        assert_refused("env", &bad, "", "Yaml", Some(line));
    }
}

#[test]
fn a_kind_other_than_namespace_schema_is_refused() {
    let cell = |line: &str| edit("env", "kind: namespace-schema\n", line);
    assert_refused("env", &cell(""), "kind", "Missing", None);
    assert_refused("env", &cell("kind: null\n"), "kind", "Null", Some(1));
    assert_refused("env", &cell("kind: 5\n"), "kind", "WrongType", Some(1));
    assert_refused("env", &cell("kind: ''\n"), "kind", "Empty", Some(1));
    let error = assert_refused("env", &cell("kind: schema\n"), "kind", "WrongKind", Some(1));
    assert!(error.to_string().contains("`namespace-schema`"), "{error}");
}

#[test]
fn a_malformed_namespace_name_is_refused() {
    let cell = |line: &str| edit("env", "namespace: env\n", line);
    assert_refused("env", &cell(""), "namespace", "Missing", None);
    assert_refused("env", &cell("namespace: null\n"), "namespace", "Null", Some(2));
    let bare = load_with("env", cell("namespace:\n")).expect_err("no value");
    assert_eq!((bare.field.as_str(), reason(&bare)), ("namespace", "Null"), "{bare}");
    assert_refused("env", &cell("namespace: 5\n"), "namespace", "WrongType", Some(2));
    assert_refused("env", &cell("namespace: [env]\n"), "namespace", "WrongType", Some(2));
    assert_refused("env", &cell("namespace: ''\n"), "namespace", "Empty", Some(2));
}

#[test]
fn an_extension_is_refused_and_an_ordinary_declaration_loads() {
    let cell = |value: &str| edit("current", "namespace: current\n", &format!("namespace: current\nextend: {value}\n"));
    load_with("current", cell("false")).expect("`extend: false` is an ordinary declaration");
    assert_refused("current", &cell("true"), "extend", "Extension", Some(3));
    for value in ["null", "\"true\"", "1", "[]"] {
        let error = assert_refused("current", &cell(value), "", "Resolve", Some(3));
        assert!(error.to_string().contains("extend"), "{error}");
    }
}

/// The shared namespace parser decides `description`, so a built-in file
/// and a host's get one verdict.
#[test]
fn a_description_gets_the_shared_parsers_verdict() {
    let described = |value: &str| edit("timing", "description: observed durations", &format!("description: {value}"));
    for (value, loads) in [("5", true), ("''", true), ("null", false), ("[a]", false)] {
        let text = described(value);
        let shared = simplified_schema::parse_namespace_schema_document(&text, "timing.yaml");
        assert_eq!(shared.is_ok(), loads, "{value}: {shared:?}");
        match load_with("timing", text.as_str()) {
            Ok(loaded) => {
                let parsed = shared.expect("the shared parser agrees").expect("claimed").description;
                assert_eq!(loaded.global("timing").and_then(|timing| timing.description()), parsed.as_deref(), "{value}");
            }
            Err(_) => drop(assert_refused("timing", &text, "", "Resolve", Some(3))),
        }
    }
}

#[test]
fn a_schema_that_is_not_one_mapping_is_refused() {
    let cell = |schema: &str| edit("env", "$schema: {}\n", schema);
    assert_refused("env", &cell(""), "$schema", "Missing", None);
    assert_refused("env", &cell("$schema: null\n"), "$schema", "Null", Some(4));
    assert_refused("env", &cell("$schema: object\n"), "$schema", "WrongType", Some(4));
    assert_refused("env", &cell("$schema: 5\n"), "$schema", "WrongType", Some(4));
    assert_refused("env", &cell("$schema: [object]\n"), "$schema", "WrongType", Some(4));
    // A member of the wrong shape, and one that does not resolve.
    assert_refused("env", &cell("$schema:\n    HOME: 5\n"), "", "Resolve", Some(5));
    assert_refused("env", &cell("$schema:\n    HOME: nope@./partials/fm.yaml\n"), "$schema", "Resolve", Some(5));
    // A namespace file is not an import source.
    assert_refused("env", &cell("$schema:\n    $extends: fm@./fm.yaml\n"), "$schema", "Resolve", Some(5));
}

#[test]
fn an_unknown_key_is_refused() {
    let error = assert_refused("env", &format!("{}tracking: true\n", text("env")), "", "Resolve", Some(5));
    assert!(error.to_string().contains("tracking"), "{error}");
}

/// Every private type is checked, including one nothing uses.
#[test]
fn an_invalid_private_type_is_refused_and_a_valid_table_loads() {
    let cell = |types: &str| format!("{}types: {types}", text("env"));
    for valid in ["{}\n", "\n    unused: timing@./partials/timing.yaml\n    tree:\n        children: tree[]\n"] {
        load_with("env", cell(valid)).unwrap_or_else(|error| panic!("{valid}: {error}"));
    }
    for (types, field, line, named) in [
        ("null\n", "", 5, "types"),
        ("5\n", "", 5, "types"),
        ("\n    unused: 5\n", "", 6, "unused"),
        ("\n    unused: strng\n", "types", 6, "strng"),
        ("\n    fine: string\n    unused: \"{ deep: nope@./partials/timing.yaml }\"\n", "types", 7, "nope"),
        ("\n    unused: timing@./partials/absent.yaml\n", "types", 6, "absent.yaml"),
    ] {
        let error = assert_refused("env", &cell(types), field, "Resolve", Some(line));
        assert!(error.to_string().contains(named), "{types}: {error}");
    }
}
