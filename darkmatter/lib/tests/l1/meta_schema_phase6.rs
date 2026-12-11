//! Phase 6 public parser-product coverage for standalone schema authoring.

use std::path::Path;

use simplified_schema::{
    SchemaDeclaration, SchemaError, SchemaReferenceKind, SchemaSourcePath, SchemaSpanKind, SchemaRoot,
    StandaloneSchemaEnvelope, parse_schema_declaration, parse_standalone_schema_document,
};

#[test]
fn shipped_base_schema_exposes_structural_spans_across_anchors_and_aliases() {
    // The baseline's `style` type, a types-only partial of the global catalog.
    let path = biscuit_test_harness::manifest_dir!().join("../registration/partials/style.yaml");
    let source = std::fs::read_to_string(&path).expect("read shipped base schema");
    let document = parse_standalone_schema_document(&source, &path)
        .expect("classify shipped base schema")
        .expect("tagged standalone schema");
    assert_eq!(document.envelope, StandaloneSchemaEnvelope::Tagged);

    let page = SchemaSourcePath::root().property("style").property("page");
    let anchored_union = page.property("margin-left");
    let key = document
        .source_map
        .spans(&anchored_union, SchemaSpanKind::MappingKey)
        .first()
        .expect("anchored key span");
    assert_eq!(&source[key.clone()], "margin-left");
    let first_type = document
        .source_map
        .spans(&anchored_union.union_arm(0), SchemaSpanKind::TypeKeyword)
        .first()
        .expect("type within anchored union");
    assert_eq!(&source[first_type.clone()], "string");

    let alias = page.property("margin-right");
    let alias_definition = document
        .source_map
        .spans(&alias, SchemaSpanKind::Definition)
        .first()
        .expect("alias definition span");
    assert_eq!(&source[alias_definition.clone()], "*style-length");
    assert!(
        document
            .source_map
            .spans(&alias, SchemaSpanKind::TypeKeyword)
            .is_empty(),
        "an alias span must not invent type tokens authored at its anchor"
    );

    let anchored_scalar = page.property("margin-top");
    let type_keyword = document
        .source_map
        .spans(&anchored_scalar, SchemaSpanKind::TypeKeyword)
        .first()
        .expect("type within anchored scalar");
    assert_eq!(&source[type_keyword.clone()], "number");
}

#[test]
fn standalone_explicit_mapping_pairs_preserve_semantics_and_project_spans() {
    let cases = [
        (
            StandaloneSchemaEnvelope::Pure,
            "? $schema\n:\n  ? title\n  : string\n",
            "$schema:\n  title: string\n",
        ),
        (
            StandaloneSchemaEnvelope::Tagged,
            "? kind\n: schema\n? types\n:\n  ? title\n  : string\n",
            "kind: schema\ntypes:\n  title: string\n",
        ),
    ];

    for (envelope, explicit, implicit) in cases {
        let explicit_document =
            parse_standalone_schema_document(explicit, Path::new("/w/explicit.yaml"))
                .expect("explicit mapping pairs are valid schema authoring")
                .expect("explicit mapping envelope claims the document");
        let implicit_document =
            parse_standalone_schema_document(implicit, Path::new("/w/implicit.yaml"))
                .expect("implicit mapping pairs are valid schema authoring")
                .expect("implicit mapping envelope claims the document");

        assert_eq!(explicit_document.envelope, envelope);
        assert_eq!(explicit_document.declaration, implicit_document.declaration);

        let root = SchemaSourcePath::root();
        let title = root.property("title");
        let declaration = explicit_document
            .source_map
            .spans(&root, SchemaSpanKind::Declaration)
            .first()
            .expect("explicit payload declaration span");
        assert_eq!(&explicit[declaration.clone()], "title\n  : string");
        let key = explicit_document
            .source_map
            .spans(&title, SchemaSpanKind::MappingKey)
            .first()
            .expect("explicit mapping key span");
        assert_eq!(&explicit[key.clone()], "title");
        let definition = explicit_document
            .source_map
            .spans(&title, SchemaSpanKind::Definition)
            .first()
            .expect("explicit definition span");
        assert_eq!(&explicit[definition.clone()], "string");
        let type_keyword = explicit_document
            .source_map
            .spans(&title, SchemaSpanKind::TypeKeyword)
            .first()
            .expect("explicit type keyword span");
        assert_eq!(&explicit[type_keyword.clone()], "string");
    }
}

// ── Standalone declaration-parser parity ────────────────────────────────────
//
// A standalone pure payload must reach the same `parse_schema_declaration`
// authority an inline `$schema` value does. Before this parity existed the
// standalone path called `parse_yaml_schema`, which stores union arms as
// unchecked `SchemaArm::FileRef` — so an invalid or remote arm was silently
// accepted — while rejecting every scalar payload outright, so a valid
// whole-file reference was reported as a malformed document.

#[test]
fn compact_explicit_mapping_pair_projects_root_union_spans() {
    let explicit = concat!(
        "$schema:\n",
        "  - ? title\n",
        "    : string\n",
        "  - ./other.yaml\n",
    );
    let implicit = "$schema:\n  - title: string\n  - ./other.yaml\n";
    let explicit_document =
        parse_standalone_schema_document(explicit, Path::new("/w/explicit.yaml"))
            .expect("compact explicit mapping pair is valid root-union authoring")
            .expect("pure envelope claims the document");
    let implicit_document =
        parse_standalone_schema_document(implicit, Path::new("/w/implicit.yaml"))
            .expect("implicit root union")
            .expect("pure envelope claims the document");

    assert_eq!(explicit_document.declaration, implicit_document.declaration);
    let arm = SchemaSourcePath::root().union_arm(0);
    let title = arm.property("title");
    let arm_span = explicit_document
        .source_map
        .spans(&arm, SchemaSpanKind::UnionArm)
        .first()
        .expect("root union arm span");
    assert_eq!(&explicit[arm_span.clone()], "title\n    : string");
    let key = explicit_document
        .source_map
        .spans(&title, SchemaSpanKind::MappingKey)
        .first()
        .expect("explicit key span");
    assert_eq!(&explicit[key.clone()], "title");
    let definition = explicit_document
        .source_map
        .spans(&title, SchemaSpanKind::Definition)
        .first()
        .expect("explicit value span");
    assert_eq!(&explicit[definition.clone()], "string");
    let reference = explicit_document
        .source_map
        .spans(
            &SchemaSourcePath::root().union_arm(1),
            SchemaSpanKind::FileReference,
        )
        .first()
        .expect("reference arm span");
    assert_eq!(&explicit[reference.clone()], "./other.yaml");
}

#[test]
fn compact_explicit_mapping_pair_projects_property_union_spans() {
    let explicit = concat!(
        "kind: schema\n",
        "types:\n",
        "  choice:\n",
        "    - ? nested\n",
        "      : string\n",
        "    - number\n",
    );
    let implicit = concat!(
        "kind: schema\n",
        "types:\n",
        "  choice:\n",
        "    - nested: string\n",
        "    - number\n",
    );
    let explicit_document =
        parse_standalone_schema_document(explicit, Path::new("/w/explicit.yaml"))
            .expect("compact explicit mapping pair is valid property-union authoring")
            .expect("tagged envelope claims the document");
    let implicit_document =
        parse_standalone_schema_document(implicit, Path::new("/w/implicit.yaml"))
            .expect("implicit property union")
            .expect("tagged envelope claims the document");

    assert_eq!(explicit_document.declaration, implicit_document.declaration);
    let arm = SchemaSourcePath::root().property("choice").union_arm(0);
    let nested = arm.property("nested");
    let arm_span = explicit_document
        .source_map
        .spans(&arm, SchemaSpanKind::UnionArm)
        .first()
        .expect("property union arm span");
    assert_eq!(&explicit[arm_span.clone()], "nested\n      : string");
    let key = explicit_document
        .source_map
        .spans(&nested, SchemaSpanKind::MappingKey)
        .first()
        .expect("nested key span");
    assert_eq!(&explicit[key.clone()], "nested");
    let definition = explicit_document
        .source_map
        .spans(&nested, SchemaSpanKind::Definition)
        .first()
        .expect("nested definition span");
    assert_eq!(&explicit[definition.clone()], "string");
    let type_keyword = explicit_document
        .source_map
        .spans(&nested, SchemaSpanKind::TypeKeyword)
        .first()
        .expect("nested type span");
    assert_eq!(&explicit[type_keyword.clone()], "string");
}

#[test]
fn source_aware_presentation_boundary_is_closed() {
    // Literal and folded block scalars are inside the source-aware grammar:
    // multi-line type expressions such as `function(...)` signatures are
    // written in them.
    let block = "$schema: |-\n  ./other.yaml\n";
    let document = parse_standalone_schema_document(block, Path::new("/w/schema.yaml"))
        .expect("a block scalar projects")
        .expect("the pure envelope claims the document");
    assert!(matches!(document.declaration, SchemaDeclaration::Reference(_)));

    let tagged = "$schema: !!str ./other.yaml\n";
    let tagged_document = parse_standalone_schema_document(tagged, Path::new("/w/schema.yaml"))
        .expect("a standard string tag projects")
        .expect("the pure envelope claims the document");
    assert_eq!(document.declaration, tagged_document.declaration);
    let [reference] = tagged_document
        .source_map
        .spans(&SchemaSourcePath::root(), SchemaSpanKind::FileReference)
    else {
        panic!("expected one reference range");
    };
    assert_eq!(&tagged[reference.clone()], "./other.yaml");

    let source = "kind: schema\n$schema:\n  ? &key field\n  : string\n";
    let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(source).expect("valid YAML fixture");
    let payload = yaml
        .as_mapping()
        .and_then(|mapping| mapping.get("$schema"))
        .expect("schema payload");
    assert!(
        parse_schema_declaration(payload).is_ok(),
        "the source-free semantic authority accepts the decorated mapping key"
    );

    let error = parse_standalone_schema_document(source, Path::new("/w/schema.yaml"))
        .expect_err("decorated mapping keys are outside the source-aware grammar");
    assert!(matches!(error, SchemaError::SchemaDocument { .. }), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("could not project SimplifiedSchema expression spans through YAML source"),
        "the unsupported presentation must fail at the documented projection boundary: {error}"
    );
}

/// A scalar payload is a whole-file reference: a valid, active standalone
/// schema document that carries no inline schema.
#[test]
fn standalone_scalar_payload_is_an_active_whole_file_reference() {
    // The target deliberately does not exist: classification is passive, so a
    // valid declaration must not depend on the referenced file being readable.
    let source = "$schema: ./other.yaml\n";
    let document = parse_standalone_schema_document(source, Path::new("/w/schema.yaml"))
        .expect("a scalar reference is a valid declaration, not a malformed document")
        .expect("the pure envelope claims the document");

    assert_eq!(document.envelope, StandaloneSchemaEnvelope::Pure);
    assert!(
        document.schema().is_none(),
        "a whole-file reference declares no inline schema"
    );
    let SchemaDeclaration::Reference(reference) = &document.declaration else {
        panic!("expected a reference declaration, got {:?}", document.declaration);
    };
    assert_eq!(reference.file_reference().raw(), "./other.yaml");
    assert_eq!(reference.kind(), SchemaReferenceKind::PathQualified);

    let root = SchemaSourcePath::root();
    let file_reference = document
        .source_map
        .spans(&root, SchemaSpanKind::FileReference)
        .first()
        .expect("the reference must be structurally located, not text-searched")
        .clone();
    assert_eq!(&source[file_reference.clone()], "./other.yaml");
    assert_eq!(file_reference, 9..21);

    let declaration = document
        .source_map
        .spans(&root, SchemaSpanKind::Declaration)
        .first()
        .expect("declaration span")
        .clone();
    assert_eq!(&source[declaration], "./other.yaml");
}

/// Every rejected pure payload the declaration parser refuses, with the
/// authored substring the diagnostic must be able to range.
#[test]
fn standalone_pure_payloads_are_rejected_by_the_declaration_parser() {
    // (label, source, the smallest offending authored substring)
    let cases: [(&str, &str, &str); 5] = [
        ("whitespace-only scalar", "$schema: \"   \"\n", "\"   \""),
        ("whitespace-only arm", "$schema: [\"   \"]\n", "\"   \""),
        (
            "remote arm",
            "$schema: [https://example.com/schema.yaml]\n",
            "https://example.com/schema.yaml",
        ),
        (
            "remote scalar",
            "$schema: https://example.com/schema.yaml\n",
            "https://example.com/schema.yaml",
        ),
        (
            // The valid first arm must not launder the invalid second one.
            "mixed valid/invalid union",
            "$schema:\n  - ./valid.yaml\n  - https://example.com/schema.yaml\n",
            "https://example.com/schema.yaml",
        ),
    ];

    for (label, source, offending) in cases {
        let error = parse_standalone_schema_document(source, Path::new("/w/schema.yaml"))
            .expect_err(&format!("{label}: must be rejected, not silently accepted"));
        assert!(
            matches!(error, SchemaError::SchemaDocument { .. }),
            "{label}: a recognized envelope reports a schema-document error, got {error:?}"
        );
        assert!(
            source.contains(offending),
            "{label}: fixture must contain the offending substring"
        );
    }
}

/// The inverse of the scalar-payload rule: a *tagged* envelope's `types` is a
/// named-type mapping, never a whole-file reference.
#[test]
fn tagged_types_payload_stays_mapping_only() {
    for source in ["kind: schema\ntypes: ./other.yaml\n", "kind: schema\ntypes: []\n"] {
        let error = parse_standalone_schema_document(source, Path::new("/w/schema.yaml"))
            .expect_err("a tagged `types` payload must be a mapping");
        assert!(matches!(error, SchemaError::SchemaDocument { .. }), "{error:?}");
    }
}

/// A valid root union of references stays valid and carries no inline schema
/// arms it did not author.
#[test]
fn standalone_root_union_of_valid_references_is_accepted() {
    let source = "$schema:\n  - ./a.yaml\n  - ./b.yaml\n";
    let document = parse_standalone_schema_document(source, Path::new("/w/schema.yaml"))
        .expect("valid local reference arms")
        .expect("the pure envelope claims the document");
    let schema = document.schema().expect("a root union is an inline schema");
    let SchemaDeclaration::Schema(_) = &document.declaration else {
        panic!("a sequence payload is a schema declaration");
    };
    assert!(matches!(schema, SchemaRoot::Union(arms) if arms.len() == 2));
}
