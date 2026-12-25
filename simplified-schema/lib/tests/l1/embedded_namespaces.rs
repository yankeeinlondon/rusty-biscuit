//! `kind: namespace-schema` files compiled into a binary
//! ([`prepare_embedded_namespace_document`]): the file's `$schema` composes
//! from embedded type libraries, its whole `types` table is checked, and
//! nothing outside the supplied texts is read.
//!
//! Boundary: the crate's public API in-process (F1).

use simplified_schema::embedded::{EmbeddedDocument, ShippedSources};
use simplified_schema::resolve::{
    NamespaceDocumentError, PreparedNamespaceDocument, Sharing, observed, prepare_embedded_namespace_document,
};
use simplified_schema::shipped::{FreshLower, PreparationMode, PreparedSourcesDescriptor};
use simplified_schema::{
    SchemaError, SchemaRoot, SchemaSourceId, TypeExpr, parse_namespace_schema_document,
    parse_namespace_schema_document_with_mode, to_json_schema_with_definitions,
};

const PATH: &str = "host/registration/loop.yaml";

const DOCUMENTS: &[EmbeddedDocument<'static>] = &[
    EmbeddedDocument {
        path: "host/registration/partials/state.yaml",
        text: "kind: schema\ntypes:\n    base:\n        id: string(required) -> the id\n    state:\n        $extends: base@this\n        count: number(integer)\n        entry: entry@./entry.yaml\n",
    },
    EmbeddedDocument {
        path: "host/registration/partials/entry.yaml",
        text: "kind: schema\ntypes:\n    entry:\n        name: string\n        when: string\n",
    },
];

const NAMESPACE: &str = "kind: namespace-schema\nnamespace: loop\ndescription: The loop.\n$schema:\n    $extends: state@./partials/state.yaml\n    own: boolean\n";

fn prepare_in(text: &str, sharing: Sharing, mode: PreparationMode<'_>) -> Result<PreparedNamespaceDocument, Box<NamespaceDocumentError>> {
    prepare_embedded_namespace_document(text, PATH, DOCUMENTS, sharing, ShippedSources::NONE, mode).map_err(Box::new)
}

fn prepare(text: &str) -> Result<PreparedNamespaceDocument, Box<NamespaceDocumentError>> {
    prepare_in(text, Sharing::Automatic, PreparationMode::Runtime)
}

fn with_types(types: &str) -> String {
    format!("{NAMESPACE}types:\n{types}")
}

#[test]
fn a_namespace_composes_from_an_embedded_library() {
    let prepared = prepare(NAMESPACE).expect("the namespace prepares");
    assert_eq!(prepared.document.namespace, "loop");
    assert_eq!(prepared.document.description.as_deref(), Some("The loop."));
    assert_eq!(prepared.shape.properties.keys().collect::<Vec<_>>(), ["id", "count", "entry", "own"]);
    let lowered = &prepared.resolved.json_schema;
    assert_eq!(lowered["required"], serde_json::json!(["id"]), "{lowered}");
    assert_eq!(
        lowered,
        &to_json_schema_with_definitions(&SchemaRoot::Single(prepared.shape.clone()), &prepared.resolved.definitions).unwrap()
    );
}

/// `Sharing` reaches the expansion: the structured `entry` is stored once,
/// or written out where it is used.
#[test]
fn sharing_decides_whether_a_structured_member_is_stored() {
    let entry = |sharing| {
        let prepared = prepare_in(NAMESPACE, sharing, PreparationMode::Runtime).expect("the namespace prepares");
        let simplified_schema::PropertyDef::Single(atom) = prepared.shape.properties["entry"].clone() else {
            panic!("`entry` is one definition")
        };
        atom.ty
    };
    assert!(matches!(entry(Sharing::Automatic), TypeExpr::Ref(_)));
    assert!(matches!(entry(Sharing::Off), TypeExpr::InlineObject(_)));
}

/// Each inherited member names the declaration that wrote it, through a
/// library type that itself extends another; a member written in the
/// namespace names none.
#[test]
fn an_inherited_member_names_its_declaration() {
    let shape = prepare(NAMESPACE).expect("the namespace prepares").shape;
    for (member, expected) in [("id", "base.id"), ("count", "state.count"), ("entry", "state.entry")] {
        let site = shape.composed_member_site(member).unwrap_or_else(|| panic!("`{member}` is inherited"));
        assert_eq!(site.source, SchemaSourceId::Embedded(DOCUMENTS[0].path.to_string()), "{member}");
        assert_eq!(site.path.to_string(), expected, "{member}");
    }
    assert_eq!(shape.composed_member_site("own"), None);
    assert_eq!(shape.composed_member_site("absent"), None);
}

#[test]
fn an_empty_schema_and_every_valid_types_table_prepare() {
    let empty = prepare("kind: namespace-schema\nnamespace: env\n$schema: {}\n").expect("an open object");
    assert!(empty.shape.properties.is_empty() && empty.shape.constraints.is_empty());
    for text in [
        format!("{NAMESPACE}types: {{}}\n"),
        with_types("    unused:\n        deep: entry@./partials/entry.yaml\n    alias: unused@this\n"),
        with_types("    tree:\n        children: tree[]\n"),
    ] {
        let prepared = prepare(&text).unwrap_or_else(|error| panic!("{text}: {error}"));
        assert_eq!(prepared.shape.properties.keys().collect::<Vec<_>>(), ["id", "count", "entry", "own"], "{text}");
    }
}

#[test]
fn an_unused_type_that_does_not_resolve_is_refused() {
    // An unknown name parses as a local reference and fails to resolve.
    let error = prepare(&with_types("    unused: Missing\n")).expect_err("an unknown type");
    let NamespaceDocumentError::UnresolvedTypes(SchemaError::UnknownNamedType { name, .. }) = &*error else { panic!("{error:?}") };
    assert_eq!(name, "Missing");

    let error = prepare(&with_types("    unused: entry@./partials/absent.yaml\n")).expect_err("an unknown file");
    let NamespaceDocumentError::UnresolvedTypes(cause) = &*error else { panic!("{error:?}") };
    assert!(cause.to_string().contains("absent.yaml"), "{error}");
    assert!(error.to_string().contains("`types`"), "{error}");

    let error = prepare(&with_types("    unused: nope@./partials/entry.yaml\n")).expect_err("a name the library lacks");
    let NamespaceDocumentError::UnresolvedTypes(SchemaError::UnknownNamedType { name, site, .. }) = &*error else {
        panic!("{error:?}")
    };
    assert_eq!((name.as_str(), site.path.to_string()), ("nope", "types.unused".to_string()));

    // Lowering is checked too: a callable cannot type a value.
    let error = prepare(&with_types("    unused: \"() -> string\"\n"));
    assert!(error.is_err(), "{error:?}");
}

#[test]
fn a_payload_that_does_not_resolve_is_refused() {
    let absent = NAMESPACE.replace("./partials/state.yaml", "./partials/absent.yaml");
    let error = prepare(&absent).expect_err("an unknown library");
    assert!(matches!(*error, NamespaceDocumentError::Unresolved(_)), "{error:?}");
    let error = prepare(&NAMESPACE.replace("$extends: state@", "$extends: nope@")).expect_err("an unknown type");
    assert!(matches!(*error, NamespaceDocumentError::Unresolved(_)), "{error:?}");
    for text in ["", "title: plain\n", "kind: schema\n$schema:\n    a: string\n", "kind: [\n"] {
        let error = prepare(text).expect_err(text);
        assert!(matches!(*error, NamespaceDocumentError::Invalid(_)), "{text}: {error:?}");
    }
}

/// A library the checkout holds at the import's path, but the host did not
/// supply, is not found.
#[test]
fn nothing_outside_the_supplied_documents_is_read() {
    // Relative to the package directory, where its tests run.
    let on_disk = "Cargo.toml";
    assert!(std::path::Path::new(on_disk).is_file(), "`{on_disk}` is in the package");
    let text = format!("kind: namespace-schema\nnamespace: loop\n$schema:\n    $extends: any@./{on_disk}\n");
    let (result, seen) = observed::collect(|| {
        prepare_embedded_namespace_document(&text, "loop.yaml", DOCUMENTS, Sharing::Automatic, ShippedSources::NONE, PreparationMode::Runtime)
            .map_err(Box::new)
    });
    let error = result.expect_err("the file is not supplied");
    assert!(error.to_string().contains("not an embedded schema document"), "{error}");
    assert!(seen.read.is_empty() && seen.searched.is_empty() && seen.search_roots.is_empty(), "{seen:?}");

    let (result, seen) = observed::collect(|| prepare(NAMESPACE));
    result.expect("the namespace prepares");
    assert!(seen.read.is_empty() && seen.searched.is_empty() && seen.search_roots.is_empty(), "{seen:?}");
}

/// Generation admits against the lower data it is given and consults no
/// prepared table, accepted artifact, or process memo.
#[test]
fn uncached_preparation_reads_no_shipped_artifact() {
    static SHIPPED: &[EmbeddedDocument<'static>] = &[EmbeddedDocument {
        path: "host/partials/state.yaml",
        text: "kind: schema\ntypes:\n    state:\n        count: number\n",
    }];
    static PREPARED: PreparedSourcesDescriptor =
        PreparedSourcesDescriptor { owner: "test", provider: || panic!("generation asked for a prepared table") };
    let sources = ShippedSources::new("host:", "host/partials", SHIPPED).with_prepared(&PREPARED);
    let text = "kind: namespace-schema\nnamespace: loop\n$schema:\n    $extends: state@host:state\n";

    let fresh = FreshLower::prepare().expect("the envelope definitions generate");
    #[cfg(feature = "work-counters")]
    let before = simplified_schema::work_counters::snapshot();
    let prepared =
        prepare_embedded_namespace_document(text, PATH, SHIPPED, Sharing::Automatic, sources, PreparationMode::Uncached(&fresh))
            .expect("the namespace prepares");
    assert_eq!(prepared.shape.properties.keys().collect::<Vec<_>>(), ["count"]);
    let parsed = parse_namespace_schema_document_with_mode(text, PATH, PreparationMode::Uncached(&fresh)).unwrap();
    #[cfg(feature = "work-counters")]
    {
        use simplified_schema::work_counters::{Work, snapshot};
        let work = snapshot().since(&before);
        for counter in [Work::ArtifactDecode, Work::ArtifactAccept, Work::ShippedRuntimePreparation] {
            assert_eq!(work.get(counter), 0, "{counter:?}");
        }
    }
    assert_eq!(parsed, parse_namespace_schema_document(text, PATH).unwrap(), "the mode changes no reading");
}
