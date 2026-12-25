//! Which named types ordinary preparation stores, and which the editor's
//! compatibility projection (`resolve::presentation::with_legacy_sharing`)
//! keeps stored.
//!
//! Ordinary preparation stores every structured named type a value reaches,
//! however often it is used. The projection keeps only types with two or
//! more distinct authored use sites and inlines the rest; an explicit
//! `Sharing::Off` inlines everything in either mode.
#![cfg(feature = "file")]

use std::path::Path;

use biscuit_file::FileResolutionContext;
use serde_json::{Value, json};
use serde_yaml_ng::Value as YamlValue;
use simplified_schema::embedded::{EmbeddedDocument, ShippedSources};
use simplified_schema::resolve::presentation::with_legacy_sharing;
use simplified_schema::parse_yaml_schema;
use simplified_schema::resolve::{
    NamedTypeExpansion, ResolvedSchema, Sharing, expand_named_types, prepare_embedded_catalog_declaration, resolve_yaml_schema,
};

fn yaml(text: &str) -> YamlValue {
    serde_yaml_ng::from_str(text).expect("fixture YAML parses")
}

fn resolve(dir: &Path, schema: &str) -> ResolvedSchema {
    resolve_yaml_schema(&yaml(schema), dir, &FileResolutionContext::new(dir), ShippedSources::NONE)
        .unwrap_or_else(|error| panic!("schema resolves: {error}"))
}

/// The generated `$defs` keys, in order.
fn defs(resolved: &ResolvedSchema) -> Vec<String> {
    resolved.json_schema["$defs"].as_object().map(|defs| defs.keys().cloned().collect()).unwrap_or_default()
}

fn property<'a>(resolved: &'a ResolvedSchema, name: &str) -> &'a Value {
    &resolved.json_schema["properties"][name]["anyOf"][1]
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write fixture");
}

#[test]
fn a_single_use_object_is_stored_and_the_projection_inlines_it() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", "kind: schema\ntypes:\n  thing:\n    a: string\n");
    let schema = "x: thing@./types.yaml\n";

    let ordinary = resolve(dir.path(), schema);
    assert_eq!(defs(&ordinary), ["thing"]);
    assert_eq!(property(&ordinary, "x"), &json!({ "$ref": "#/$defs/thing" }));
    assert!(ordinary.definitions.iter().any(|(key, _)| key.name == "thing"));

    let projected = with_legacy_sharing(|| resolve(dir.path(), schema));
    assert!(defs(&projected).is_empty(), "{}", projected.json_schema);
    assert_eq!(property(&projected, "x")["properties"]["a"]["anyOf"][1], json!({ "type": "string" }));
    assert!(projected.definitions.is_empty());

    let after = resolve(dir.path(), schema);
    assert_eq!(after.json_schema, ordinary.json_schema, "the scope ended with its closure");
}

#[test]
fn the_projection_keeps_a_type_with_two_authored_sites() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", "kind: schema\ntypes:\n  thing:\n    a: string\n");
    let schema = "x: thing@./types.yaml\ny: thing@./types.yaml\n";

    let ordinary = resolve(dir.path(), schema);
    let projected = with_legacy_sharing(|| resolve(dir.path(), schema));
    assert_eq!(projected.json_schema, ordinary.json_schema);
    assert_eq!(defs(&projected), ["thing"]);
}

#[test]
fn a_reference_in_a_repeated_body_is_one_authored_site() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(
        dir.path(),
        "types.yaml",
        "kind: schema\ntypes:\n  item:\n    a: string\n  holder:\n    item: item\n",
    );
    let schema = "x: holder@./types.yaml\ny: holder@./types.yaml\n";

    let ordinary = resolve(dir.path(), schema);
    let mut stored = defs(&ordinary);
    stored.sort();
    assert_eq!(stored, ["holder", "item"]);

    let projected = with_legacy_sharing(|| resolve(dir.path(), schema));
    assert_eq!(defs(&projected), ["holder"], "`item` is written once, in `holder`'s body");
    assert_eq!(
        projected.json_schema["$defs"]["holder"]["properties"]["item"]["anyOf"][1]["properties"]["a"]["anyOf"][1],
        json!({ "type": "string" })
    );
}

#[test]
fn same_named_types_in_two_files_are_separate_authored_sites() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "a.yaml", "kind: schema\ntypes:\n  thing:\n    a: string\n");
    write(dir.path(), "b.yaml", "kind: schema\ntypes:\n  thing:\n    b: number\n");
    let schema = "x: thing@./a.yaml\ny: thing@./b.yaml\n";

    let ordinary = resolve(dir.path(), schema);
    assert_eq!(ordinary.definitions.len(), 2, "{}", ordinary.json_schema);
    assert_eq!(defs(&ordinary).len(), 2);

    let projected = with_legacy_sharing(|| resolve(dir.path(), schema));
    assert!(defs(&projected).is_empty(), "{}", projected.json_schema);
    assert_eq!(property(&projected, "x")["properties"]["a"]["anyOf"][1], json!({ "type": "string" }));
    assert_eq!(property(&projected, "y")["properties"]["b"]["anyOf"][1], json!({ "type": "number" }));
}

#[test]
fn a_type_reached_only_through_a_signature_is_never_stored() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(
        dir.path(),
        "types.yaml",
        "kind: schema\ntypes:\n  arg:\n    a: string\n  holder: \"{ run: function(parameters(x: arg); returns(arg)) }\"\n",
    );
    // A callable cannot type a document value, so the expansion is read
    // before lowering.
    let schema = parse_yaml_schema(&yaml("h: holder@./types.yaml\n")).expect("schema parses");
    let expand = || {
        expand_named_types(&schema, dir.path(), None, &[], &FileResolutionContext::new(dir.path()), ShippedSources::NONE)
            .expect("the schema expands")
    };
    let stored = |expansion: &NamedTypeExpansion| -> Vec<String> {
        expansion.definitions.iter().map(|(key, _)| key.name.clone()).collect()
    };

    assert_eq!(stored(&expand()), ["holder"], "`arg` is reached only through the signature");
    assert!(stored(&with_legacy_sharing(expand)).is_empty());
}

const CATALOG_DOCUMENTS: &[EmbeddedDocument<'static>] =
    &[EmbeddedDocument { path: "host/partials/types.yaml", text: "kind: schema\ntypes:\n  thing:\n    a: string\n" }];
const CATALOG_HOST: ShippedSources = ShippedSources::new("host:", "host/partials", CATALOG_DOCUMENTS);

#[test]
fn sharing_off_inlines_in_both_modes() {
    let value = yaml("x: thing@host:types\ny: thing@host:types\n");
    let prepare = |sharing| {
        prepare_embedded_catalog_declaration(&value, "host/partials/root.yaml", CATALOG_DOCUMENTS, sharing, CATALOG_HOST)
            .expect("the declaration prepares")
            .0
    };

    let automatic = prepare(Sharing::Automatic);
    assert_eq!(defs(&automatic), ["thing"]);

    for off in [prepare(Sharing::Off), with_legacy_sharing(|| prepare(Sharing::Off))] {
        assert!(defs(&off).is_empty(), "{}", off.json_schema);
        assert!(off.definitions.is_empty());
        assert_eq!(property(&off, "x")["properties"]["a"]["anyOf"][1], json!({ "type": "string" }));
    }
}
