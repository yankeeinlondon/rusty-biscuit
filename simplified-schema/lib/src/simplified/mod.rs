//! SimplifiedSchema parsing and AST.
//!
//! The two layers of the SimplifiedSchema parser live here:
//!
//! - [`types`] — AST nodes (`SchemaRoot`, `SchemaShape`, `SchemaArm`,
//!   `PropertyDef`, `PropertyAtom`, `SimplifiedType`, `Constraint`).
//! - [`grammar`] — string lexer/parser for the type-and-constraint mini DSL.
//!
//! This file glues them together with a YAML-shape layer that walks a
//! `serde_yaml_ng::Value` and produces a [`SchemaRoot`].

pub mod alphanumeric;
pub mod convert;
pub mod cursor;
pub mod definitions;
pub mod fault;
pub mod grammar;
pub mod lint;
pub mod narrowing;
pub mod query;
pub mod serialize;
pub mod signature;
pub mod source;
pub mod standalone;
pub mod subtype;
pub mod types;
pub mod yaml_scalar;

pub use fault::{GrammarConstruct, GrammarFault, GrammarRule};
use fault::{GrammarConstruct as C, GrammarRule as R};
pub use alphanumeric::{AlphanumericOption, AlphanumericOptions, AsciiCharSet};
pub use subtype::{
    is_definition_subtype, is_definition_subtype_with_definitions, is_string_like, is_subtype, is_subtype_with_definitions,
};
pub use convert::{DARKMATTER_DEFERRED_KEYWORD, DARKMATTER_ISOLATED_KEYWORD, DARKMATTER_OPERANDS_KEYWORD, DARKMATTER_UNCOUNTED_KEYWORD, DRAFT_2020_12, declaration_options_payload, to_json_schema, to_json_schema_with_definitions};
pub use definitions::{
    DefKey, DefNamespace, Definition, DefinitionOuter, DefinitionTable, DefinitionTableError, definition_pointer,
};
pub use cursor::{
    CompositionOperandPart, SchemaCursor, SchemaCursorRole, is_union_arm_path, locate_composition_operand_cursor,
    locate_composition_operand_cursor_in_scalar, locate_schema_declaration_cursor,
    locate_schema_declaration_cursor_in_scalar, locate_type_definition_cursor,
    locate_type_definition_cursor_in_scalar,
};
pub use lint::{SuggestionLintProblem, SuggestionLintReason, lint_suggestions};
pub use query::{
    Alternative, SuggestionItem, SuggestionQuery, flattened_alternatives, suggestions_for_def,
    suggestions_for_path,
};
pub use serialize::{serialize_property_atom, serialize_property_def};
pub use source::{
    LocatedDefinitionFailure, LocatedRelated, SchemaConstraintConflictKind, SchemaConstraintOrigin,
    SchemaConstraintParticipant, SchemaReferenceSite, SchemaSourceId,
    SchemaSourceMap, SchemaSourcePath, SchemaSourcePathSegment, SchemaSpanKind, SchemaUnionRejection,
    SchemaValueEntry, SchemaValueKind, SchemaValueNode, SourceAware, flow_collection_end, locate_schema_value,
    locate_carrier_definition_failure, locate_standalone_definition_failure,
    mapping_separator,
    parse_property_definition_with_source, parse_schema_declaration_with_source, parse_schema_table_with_source,
    parse_yaml_schema_with_source, project_suggestion_spans,
};
pub use source::locate_frontmatter_value;
pub(crate) use source::{LocatedSchemaValue, parse_keyed_declaration, project_keyed_declaration_spans};
pub use standalone::{
    NamespaceCategory, NamespaceSchemaDocument, SchemaCategory, StandaloneSchemaDocument, StandaloneSchemaEnvelope,
    parse_namespace_schema_document, parse_namespace_schema_document_with_mode, parse_selected_standalone_schema_document, parse_standalone_schema_document,
    parse_standalone_schema_document_with_mode, parse_standalone_schema_document_setting_aside,
};
pub use types::{
    CategoryAnnotation,
    CallExample, CompositionOperand, Constraint, DynamicElement, DynamicKind, DynamicList, ExampleOutcome, Extends, FunctionParameter,
    FunctionParameters, FunctionType, InlineSpread, KeyDeclarations, LOCAL_REFERENCE, ObjectComposition, NarrowsClause, NarrowsKind, OperandForm, PatternKey, PatternKeyDef, PropertyAtom, PropertyDef, RecordContract, Requiredness, SchemaArm, SchemaShape,
    SchemaRoot, SimplifiedType, Slot, SuggestionCandidate, TupleElement, TupleType, TypeExpr, TemplateConstraintKind, operands_verb,
};
#[cfg(feature = "work-counters")]
pub use yaml_scalar::alias_search_work;
pub use yaml_scalar::{
    DecodedScalar, decode_alias_definition, decode_partial_scalar_at, decode_scalar,
    decode_plain_scalar_node, decode_scalar_at, decode_scalar_node, decode_scalar_node_prefix,
};

use indexmap::IndexMap;
use serde_yaml_ng::Value as YamlValue;

use crate::{
    errors::{GrammarRelated, SchemaError},
    reference::{SchemaReference, classify_schema_reference},
};

/// The passive semantic product of one complete `$schema` declaration.
#[derive(Debug, Clone, PartialEq)]
pub enum SchemaDeclaration {
    /// An inline mapping or non-empty root union parsed as SimplifiedSchema.
    Schema(SchemaRoot),
    /// One syntax-checked local file reference.
    Reference(SchemaReference),
}

/// Parses and classifies one complete `$schema` declaration without resolving
/// references or reading external state.
///
/// ## Errors
///
/// Returns a structured [`SchemaError`] for unsupported declaration shapes,
/// malformed local references, remote references, or invalid inline schema
/// grammar.
pub fn parse_schema_declaration(value: &YamlValue) -> Result<SchemaDeclaration, SchemaError> {
    parse_schema_declaration_located(value).map_err(SchemaError::from)
}

/// Parses one complete declaration whose outer mapping is a table of named
/// declarations: a `types` table, or a `schema(mapping)` value.
///
/// Each entry is a named declaration, so `$extends` is an ordinary name,
/// while `$constraints` and pattern keys are refused: a table has no object
/// of its own for them to apply to. Every entry's mapping is read as a
/// schema object, exactly as [`parse_schema_declaration`] reads one.
///
/// ## Errors
///
/// As [`parse_schema_declaration`], plus a [`SchemaError::Grammar`] for a
/// `$constraints` or pattern key written directly in the table.
pub fn parse_schema_table(value: &YamlValue) -> Result<SchemaDeclaration, SchemaError> {
    parse_schema_declaration_located_as(value, MappingMode::Table).map_err(SchemaError::from)
}

/// A semantic failure from the shared schema parser together with the
/// structural path of the node it rejected.
///
/// `path` is relative to the root of the value handed to the parse call (a
/// declaration, or one property definition); a caller that parsed a value
/// nested in a larger document prefixes it with [`SchemaSourcePath::join`].
/// Where the parser has not attributed a failure to a deeper node, `path`
/// names the nearest containing value, never a sibling. Source-free entry
/// points discard `path`, so their errors are unchanged.
#[derive(Debug)]
pub(crate) struct DefinitionFailure {
    pub(crate) path: SchemaSourcePath,
    /// Boxed to keep `Result<_, DefinitionFailure>` within clippy's
    /// `result_large_err` budget.
    pub(crate) error: Box<SchemaError>,
}

impl DefinitionFailure {
    fn at(path: &SchemaSourcePath) -> impl FnOnce(SchemaError) -> Self + '_ {
        move |error| Self { path: path.clone(), error: Box::new(error) }
    }
}

impl From<DefinitionFailure> for SchemaError {
    fn from(failure: DefinitionFailure) -> Self {
        *failure.error
    }
}

/// [`parse_schema_declaration`], keeping the rejected node's path.
pub(crate) fn parse_schema_declaration_located(
    value: &YamlValue,
) -> Result<SchemaDeclaration, DefinitionFailure> {
    parse_schema_declaration_located_as(value, MappingMode::Object)
}

/// How the outer mapping of a declaration is read.
///
/// A schema object reserves `$extends` for composition. A standalone `types`
/// table is a table of named declarations, where `$extends` is an ordinary
/// key and the object-only `$constraints` and pattern keys are refused; only
/// that outer mapping is a table, and every entry value is read as a schema
/// object again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MappingMode {
    /// A schema object mapping.
    Object,
    /// A `types` table of named declarations.
    Table,
}

impl MappingMode {
    /// The mode of the standalone carrier `key`: `types` is a table, and
    /// every other carrier (`$schema`) a schema object.
    pub(crate) fn of_carrier(key: &str) -> Self {
        if key == "types" { Self::Table } else { Self::Object }
    }
}

/// [`parse_schema_declaration_located`], reading the outer mapping in `mode`.
pub(crate) fn parse_schema_declaration_located_as(
    value: &YamlValue,
    mode: MappingMode,
) -> Result<SchemaDeclaration, DefinitionFailure> {
    let root = SchemaSourcePath::root();
    if let YamlValue::String(reference) = value {
        refuse_root_slot(reference, grammar::SlotPosition::Root, "<root>", &root)?;
        return classify_schema_reference(reference)
            .map(SchemaDeclaration::Reference)
            .map_err(DefinitionFailure::at(&root));
    }
    let schema = parse_yaml_schema_located_as(value, mode)?;
    if let SchemaRoot::Union(arms) = &schema {
        for (index, arm) in arms.iter().enumerate() {
            if let SchemaArm::FileRef(reference) = arm {
                classify_schema_reference(reference)
                    .map_err(DefinitionFailure::at(&root.union_arm(index)))?;
            }
        }
    }
    Ok(SchemaDeclaration::Schema(schema))
}

/// Parses a `$schema` value (already extracted from frontmatter) into a
/// [`SchemaRoot`].
///
/// The expected YAML shapes are:
///
/// - **Mapping** → a single [`SchemaShape`].
/// - **Sequence whose items are all mappings or strings** → a root-level
///   union ([`SchemaRoot::Union`]). String items become
///   [`SchemaArm::FileRef`] arms; mapping items become [`SchemaArm::Inline`].
///
/// Anything else (including a string at the root) is rejected with
/// [`SchemaError::Grammar`].
///
/// File references found at the root are returned as `SchemaArm::FileRef`
/// without validation — the resolution layer (Phase 3) is responsible for
/// loading them.
pub fn parse_yaml_schema(value: &YamlValue) -> Result<SchemaRoot, SchemaError> {
    parse_yaml_schema_located(value).map_err(SchemaError::from)
}

/// [`parse_yaml_schema`], keeping the rejected node's path.
pub(crate) fn parse_yaml_schema_located(
    value: &YamlValue,
) -> Result<SchemaRoot, DefinitionFailure> {
    parse_yaml_schema_located_as(value, MappingMode::Object)
}

/// [`parse_yaml_schema_located`], reading a root mapping in `mode`. Root-union
/// arms are always schema objects.
fn parse_yaml_schema_located_as(
    value: &YamlValue,
    mode: MappingMode,
) -> Result<SchemaRoot, DefinitionFailure> {
    let root = SchemaSourcePath::root();
    match value {
        YamlValue::Mapping(_) => Ok(SchemaRoot::Single(parse_schema_shape(
            "<root>", value, 0, &root, mode,
        )?.0)),
        YamlValue::Sequence(items) => {
            let mut arms = Vec::with_capacity(items.len());
            for (idx, item) in items.iter().enumerate() {
                let label = format!("<arm[{idx}]>");
                let arm_path = root.union_arm(idx);
                let arm = match item {
                    YamlValue::Mapping(_) => {
                        SchemaArm::Inline(parse_schema_shape(&label, item, 0, &arm_path, MappingMode::Object)?.0)
                    }
                    YamlValue::String(s) => {
                        refuse_root_slot(s, grammar::SlotPosition::RootUnionArm, &label, &arm_path)?;
                        SchemaArm::FileRef(s.clone())
                    }
                    other => {
                        return Err(DefinitionFailure::at(&arm_path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::RootUnion).expects(&["mapping", "string"]).actual(fault::yaml_kind(other)),
                            property: label,
                            message: format!(
                                "root union arms must be a mapping or a file-reference string, got {}",
                                describe_yaml(other)
                            ),
                            span: 0..0,
                            related: Vec::new(),
                        }));
                    }
                };
                arms.push(arm);
            }
            if arms.is_empty() {
                return Err(DefinitionFailure::at(&root)(SchemaError::Grammar {
            fault: R::Missing.at(C::RootUnion).expects(&["arm"]),
                    property: "<root>".into(),
                    message: "root union must have at least one arm".into(),
                    span: 0..0,
                    related: Vec::new(),
                }));
            }
            Ok(SchemaRoot::Union(arms))
        }
        other => Err(DefinitionFailure::at(&root)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::Root).expects(&["mapping", "sequence"]).actual(fault::yaml_kind(other)),
            property: "<root>".into(),
            message: format!(
                "$schema must be a mapping or a sequence, got {}",
                describe_yaml(other)
            ),
            span: 0..0,
            related: Vec::new(),
        })),
    }
}

/// Refuses a root `$schema` string (or root-union arm) written as a template
/// type: one leading `{{ … }}` slot followed by nothing, or by a type suffix
/// (`(`, `[`, `|`, `->`). A file reference that merely starts with slot text,
/// such as `{{ dir }}/schema.yaml`, keeps its own classification.
fn refuse_root_slot(
    text: &str,
    position: grammar::SlotPosition,
    label: &str,
    path: &SchemaSourcePath,
) -> Result<(), DefinitionFailure> {
    let Some(end) = grammar::leading_slot_end(text) else {
        return Ok(());
    };
    let rest = text[end..].trim_start();
    let template = rest.is_empty() || rest.starts_with(['(', '[', '|']) || rest.starts_with("->");
    if !template {
        return Ok(());
    }
    Err(DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: position.fault(),
        property: label.to_string(),
        message: position.refusal().expect("a root position refuses a template type"),
        span: (text.len() - text.trim_start().len())..end,
        related: Vec::new(),
    }))
}

/// Refuses a property name or pattern key of the object `context` that
/// starts with a balanced `{{ … }}` slot. A key that only contains brace text
/// stays literal.
fn refuse_key_slot(key: &str, context: &str, path: &SchemaSourcePath) -> Result<(), DefinitionFailure> {
    let (position, body) = if types::PatternKey::is_pattern_key(key) {
        let inner = &key[1..key.len() - 1];
        let body = ["starting::", "ending::", "pattern::"]
            .iter()
            .find_map(|prefix| inner.strip_prefix(prefix))
            .unwrap_or(inner);
        (grammar::SlotPosition::PatternKey, body)
    } else {
        (grammar::SlotPosition::PropertyKey, key)
    };
    if grammar::leading_slot_end(body).is_none() {
        return Ok(());
    }
    Err(DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: position.fault(),
        property: context.to_string(),
        message: position.refusal().expect("a key refuses a template type"),
        span: 0..0,
        related: Vec::new(),
    }))
}

/// Parses one property definition through the same YAML-shape and string
/// grammar used by [`parse_yaml_schema`].
///
/// This function is passive: it parses the supplied value without resolving
/// imports or file references and without reading external state.
///
/// ## Errors
///
/// Returns [`SchemaError::Grammar`] when `value` is not a valid scalar,
/// mapping, or non-empty union property definition.
pub fn parse_property_definition(
    property: &str,
    value: &YamlValue,
) -> Result<PropertyDef, SchemaError> {
    parse_property_definition_located(property, value).map_err(SchemaError::from)
}

/// Parses a `type-definition` value: [`parse_property_definition`], except
/// that a string holding a bracket list, such as `"[string, number]"`, means
/// what the same list means unquoted, the union of its items. A list is never
/// a tuple; that is `tuple([string, number])`.
///
/// Every reader of a definition supplied as a value (the `type-definition`
/// meta-type, a host's function argument, editor hover) parses through here,
/// so a quoted and an unquoted list cannot disagree. A schema declaration's
/// own string is not a value and keeps the plain grammar.
///
/// ## Errors
///
/// As [`parse_property_definition`]. Text that is neither grammar nor a list
/// of definitions keeps the grammar's error, so `"[string,"` fails as it
/// always did.
pub fn parse_type_definition_value(property: &str, value: &YamlValue) -> Result<PropertyDef, SchemaError> {
    let written = parse_property_definition(property, value);
    let YamlValue::String(text) = value else {
        return written;
    };
    if written.is_ok() {
        return written;
    }
    let trimmed = text.trim();
    if !(trimmed.starts_with('[') && trimmed.ends_with(']')) {
        return written;
    }
    match serde_yaml_ng::from_str::<YamlValue>(trimmed) {
        Ok(list @ YamlValue::Sequence(_)) => parse_property_definition(property, &list).or(written),
        _ => written,
    }
}

/// [`parse_property_definition`], keeping the rejected node's path.
pub(crate) fn parse_property_definition_located(
    property: &str,
    value: &YamlValue,
) -> Result<PropertyDef, DefinitionFailure> {
    parse_property_definition_at_depth(property, value, 0, &SchemaSourcePath::root())
}

/// The error of a schema object key that does not decode to a string. An
/// unquoted `key: {{ … }}` decodes to exactly this shape, so source-aware
/// callers re-read the text before trusting it ([`crate::slots::unquoted_slot_hint`]).
pub(crate) const NON_STRING_PROPERTY_NAME: &str = "property names must be strings";

/// Parses one schema object (or, in [`MappingMode::Table`], a `types`
/// table) whose structural path is `path`, with the object's
/// [`DESCRIPTION_KEY`] prose when it has one.
///
/// The description is returned beside the shape because it describes the
/// object as a value: a property or named type holding the object carries it
/// as its `-> description`. A root object has no such holder, so its callers
/// drop it; a document describes itself with its own `description:`.
fn parse_schema_shape(
    context: &str,
    value: &YamlValue,
    nested_object_depth: usize,
    path: &SchemaSourcePath,
    mode: MappingMode,
) -> Result<(SchemaShape, Option<String>), DefinitionFailure> {
    let map = value.as_mapping().ok_or_else(|| {
        DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::PropertyMap).expects(&["mapping"]).actual(fault::yaml_kind(value)),
            property: context.to_string(),
            message: "expected a mapping of property names to type expressions".into(),
            span: 0..0,
            related: Vec::new(),
        })
    })?;

    let mut properties: IndexMap<String, PropertyDef> = IndexMap::with_capacity(map.len());
    let mut pattern_keys: Vec<types::PatternKeyDef> = Vec::new();
    let mut constraints: Vec<Constraint> = Vec::new();
    let mut composition = None;
    let mut removed: IndexMap<String, String> = IndexMap::new();
    let mut advise_unknown_keys: Option<Vec<String>> = None;
    let mut advice_scope = None;
    let mut description = None;
    for (key, val) in map {
        let key_str = key.as_str().ok_or_else(|| {
            DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::PropertyName).expects(&["string"]).actual(fault::yaml_kind(key)),
                property: context.to_string(),
                message: NON_STRING_PROPERTY_NAME.into(),
                span: 0..0,
                related: Vec::new(),
            })
        })?;
        // `$constraints` is reserved schema metadata (object arity, O-C3): it is
        // stripped before shape assembly and never participates in property
        // matching. It is reserved only inside authored schema objects, so it
        // imposes no restriction on user frontmatter data.
        refuse_key_slot(key_str, context, path)?;
        // A table has no object of its own for these to apply to: in a
        // `types`-only document they would bind the payload root, and beside
        // a `$schema` nothing reads them.
        if mode == MappingMode::Table {
            let construct = if key_str == "$constraints" {
                Some("`$constraints`".to_string())
            } else if types::PatternKey::is_pattern_key(key_str) {
                Some(format!("pattern key `{key_str}`"))
            } else {
                None
            };
            if let Some(construct) = construct {
                return Err(DefinitionFailure::at(&path.property(key_str))(SchemaError::Grammar {
            fault: R::NotAllowed.at(C::TypesTable).inner(if key_str == "$constraints" { C::ConstraintsBlock } else { C::PatternKey }).name(key_str),
                    property: key_str.to_string(),
                    message: format!(
                        "a `types` table holds named declarations; {construct} belongs inside a declaration's object"
                    ),
                    span: 0..0,
                    related: Vec::new(),
                }));
            }
        }
        if key_str == ADVISE_UNKNOWN_KEYS && mode == MappingMode::Object {
            advise_unknown_keys = Some(parse_advise_unknown_keys(val, &path.property(key_str))?);
            continue;
        }
        if key_str == KEY_ADVICE_SCOPE && mode == MappingMode::Object {
            advice_scope = Some(parse_key_advice_scope(val, &path.property(key_str))?);
            continue;
        }
        // Like `$extends`, a name of its own in a `types` table.
        if key_str == DESCRIPTION_KEY && mode == MappingMode::Object {
            description = Some(parse_description(val, &path.property(key_str))?);
            continue;
        }
        if let Some(replacement) = removed_declaration(key_str, val, path, mode)? {
            removed.insert(key_str.to_string(), replacement);
            continue;
        }
        if key_str == "$constraints" {
            constraints.append(&mut parse_dollar_constraints(
                context,
                val,
                &path.property(key_str),
            )?);
            continue;
        }
        // `$extends` is reserved schema metadata too, in every schema object
        // (quoted or not); a `types` table keeps it as a type name.
        if key_str == "$extends" && mode == MappingMode::Object {
            composition = Some(Box::new(types::ObjectComposition::Extends(parse_extends(val, &path.property(key_str))?)));
            continue;
        }
        // Pattern / dictionary keys (`<string>`, `<starting::…>`, …) collect
        // separately from literal properties (Feature C).
        if types::PatternKey::is_pattern_key(key_str) {
            // A malformed key is attributed to the object holding it.
            let pattern = types::PatternKey::parse(key_str).map_err(|message| {
                DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::InvalidValue.at(C::PatternKey).found(key_str),
                    property: context.to_string(),
                    message,
                    span: 0..0,
                    related: Vec::new(),
                })
            })?;
            let def = parse_property_definition_at_depth(
                key_str,
                val,
                nested_object_depth,
                &path.property(key_str),
            )?;
            pattern_keys.push(types::PatternKeyDef { key: pattern, def });
            continue;
        }
        let def = parse_property_definition_at_depth(
            key_str,
            val,
            nested_object_depth,
            &path.property(key_str),
        )?;
        properties.insert(key_str.to_string(), def);
    }
    let shape = SchemaShape {
        properties,
        pattern_keys,
        constraints,
        composition,
        key_declarations: KeyDeclarations::with_scope(removed, advise_unknown_keys, advice_scope),
        ..Default::default()
    };
    Ok((shape, description))
}

/// The reserved object metadata key holding prose about the object, for a
/// block mapping that has no `-> description` of its own to write.
pub const DESCRIPTION_KEY: &str = "$description";

/// A [`DESCRIPTION_KEY`] value: nonempty text.
fn parse_description(value: &YamlValue, path: &SchemaSourcePath) -> Result<String, DefinitionFailure> {
    match value.as_str().map(str::trim) {
        Some(text) if !text.is_empty() => Ok(text.to_string()),
        _ => Err(DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::ObjectDescription).expects(&["text"]).actual(if value.is_string() { "empty_text" } else { fault::yaml_kind(value) }),
            property: DESCRIPTION_KEY.into(),
            message: format!(
                "`{DESCRIPTION_KEY}` must be nonempty text describing the object, got {}",
                if value.is_string() { "empty text" } else { describe_yaml(value) }
            ),
            span: 0..0,
            related: Vec::new(),
        })),
    }
}

/// The reserved object metadata key opting an open object into near-miss key
/// advice ([`SchemaShape::advise_unknown_keys`]).
pub const ADVISE_UNKNOWN_KEYS: &str = "$advise-unknown-keys";

/// The reserved object metadata key scoping its spelling advice.
pub const KEY_ADVICE_SCOPE: &str = "$key-advice-scope";

/// The keyword of a removed-property declaration, `removed(<replacement>)`.
pub const REMOVED_KEYWORD: &str = "removed";

/// The replacement of a `removed(<replacement>)` declaration written as
/// `key`'s whole value, `None` for any other value.
///
/// The declaration names an object property, so it is refused on a pattern
/// key, in a `types` table, and with an empty replacement. Its replacement is
/// free text up to the final `)`, so it may hold backticks, `;`, and
/// parentheses of its own.
fn removed_declaration(
    key: &str,
    value: &YamlValue,
    path: &SchemaSourcePath,
    mode: MappingMode,
) -> Result<Option<String>, DefinitionFailure> {
    let Some(replacement) = value.as_str().and_then(removed_replacement) else {
        return Ok(None);
    };
    let refuse = |fault: Box<GrammarFault>, message: String| {
        Err(DefinitionFailure::at(&path.property(key))(SchemaError::Grammar {
            fault,
            property: key.to_string(),
            message,
            span: 0..0,
            related: Vec::new(),
        }))
    };
    if mode == MappingMode::Table {
        return refuse(R::NotAllowed.at(C::TypesTable).inner(C::RemovedDeclaration).name(key), format!(
            "`{REMOVED_KEYWORD}(…)` declares a removed object property; a `types` table entry is a type, so declare it inside an object"
        ));
    }
    if types::PatternKey::is_pattern_key(key) || key.starts_with('$') {
        return refuse(R::NotAllowed.at(C::RemovedDeclaration).inner(C::PropertyName).name(key), format!(
            "`{REMOVED_KEYWORD}(…)` applies only to a named property, not to `{key}`"
        ));
    }
    let replacement = replacement.trim();
    if replacement.is_empty() {
        return refuse(R::MissingArguments.option(REMOVED_KEYWORD), format!(
            "`{REMOVED_KEYWORD}()` needs replacement advice, such as `{REMOVED_KEYWORD}(use `other_key`)`"
        ));
    }
    Ok(Some(replacement.to_string()))
}

/// The text between `removed(` and the final `)` of a whole value, or `None`
/// when `text` is not a removed declaration.
pub(crate) fn removed_replacement(text: &str) -> Option<&str> {
    text.trim()
        .strip_prefix(REMOVED_KEYWORD)?
        .trim_start()
        .strip_prefix('(')?
        .strip_suffix(')')
}

/// Parses `$advise-unknown-keys`: a list, possibly empty, of the exact key
/// names never advised on. A `null`, a non-list, or a non-string or empty
/// item is refused at its own path.
fn parse_advise_unknown_keys(value: &YamlValue, path: &SchemaSourcePath) -> Result<Vec<String>, DefinitionFailure> {
    let refuse_at = |at: &SchemaSourcePath, fault: Box<GrammarFault>, message: String| {
        DefinitionFailure::at(at)(SchemaError::Grammar {
            fault,
            property: ADVISE_UNKNOWN_KEYS.into(),
            message,
            span: 0..0,
            related: Vec::new(),
        })
    };
    let YamlValue::Sequence(items) = value else {
        return Err(refuse_at(
            path,
            R::WrongShape.at(C::AdviseUnknownKeys).expects(&["sequence"]).actual(fault::yaml_kind(value)),
            format!(
                "`{ADVISE_UNKNOWN_KEYS}` must be a list of the key names never advised on (`[]` for none), got {}",
                describe_yaml(value)
            ),
        ));
    };
    let mut names = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        match item.as_str() {
            Some(name) if !name.trim().is_empty() => names.push(name.to_string()),
            _ => {
                return Err(refuse_at(
                    &path.union_arm(index),
                    R::WrongShape.at(C::AdviseUnknownKeys).inner(C::Name).expects(&["string"]).actual(if item.is_string() { "empty_text" } else { fault::yaml_kind(item) }),
                    format!(
                        "`{ADVISE_UNKNOWN_KEYS}` item [{index}] must be a nonempty key name, got {}",
                        describe_yaml(item)
                    ),
                ));
            }
        }
    }
    Ok(names)
}

/// Parse placement metadata without coercion: a YAML null is different
/// from an explicitly empty option list or an omitted optional table.
fn parse_key_advice_scope(
    value: &YamlValue,
    path: &SchemaSourcePath,
) -> Result<crate::validation::KeyAdviceScope, DefinitionFailure> {
    use crate::validation::KeyAdviceScope;

    let invalid = |at: &SchemaSourcePath, message: &str| {
        DefinitionFailure::at(at)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::KeyAdviceScope),
            property: KEY_ADVICE_SCOPE.into(),
            message: message.into(),
            span: 0..0,
            related: Vec::new(),
        })
    };
    let Some(fields) = value.as_mapping() else {
        return Err(invalid(path, "expected an object with a `cases` table"));
    };
    for key in fields.keys() {
        match key.as_str() {
            Some("cases" | "inline-lists" | "list-defaults") => {}
            Some(key) => return Err(invalid(&path.property(key), "expected `cases`, `inline-lists`, or `list-defaults`")),
            None => return Err(invalid(path, "expected a string field name")),
        }
    }
    let table = |field: &str, value: &YamlValue| {
        let table_path = path.property(field);
        let Some(entries) = value.as_mapping() else {
            return Err(invalid(&table_path, "expected an object that maps selectors to option lists"));
        };
        entries.iter().map(|(selector, value)| {
            let Some(selector) = selector.as_str() else {
                return Err(invalid(&table_path, "expected a string selector name"));
            };
            let selector_path = table_path.property(selector);
            let Some(list) = value.as_sequence() else {
                return Err(invalid(&selector_path, "expected an option list"));
            };
            let options = list.iter().enumerate().map(|(index, option)| {
                option.as_str().map(str::to_string).ok_or_else(|| {
                    invalid(&selector_path.union_arm(index), "expected a string option name")
                })
            }).collect::<Result<Vec<_>, _>>()?;
            Ok((selector.to_string(), options))
        }).collect::<Result<IndexMap<_, _>, _>>()
    };
    let cases = fields.get("cases").ok_or_else(|| invalid(path, "expected a `cases` table"))?;
    let mut list_defaults = IndexMap::new();
    if let Some(value) = fields.get("list-defaults") {
        let table_path = path.property("list-defaults");
        let entries = value.as_mapping().ok_or_else(|| invalid(&table_path, "expected an object mapping list keys to defaults keys"))?;
        for (list, defaults) in entries {
            let list = list.as_str().ok_or_else(|| invalid(&table_path, "expected a nonempty string list key"))?;
            let defaults = defaults.as_str().filter(|key| !key.trim().is_empty()).ok_or_else(|| {
                invalid(&table_path.property(list), "expected a nonempty string defaults key")
            })?;
            if list.trim().is_empty() || defaults == list {
                return Err(invalid(&table_path.property(list), "expected a distinct, nonempty list key"));
            }
            list_defaults.insert(list.to_string(), defaults.to_string());
        }
    }
    let scope = KeyAdviceScope {
        cases: table("cases", cases)?,
        inline_lists: fields.get("inline-lists").map(|value| table("inline-lists", value)).transpose()?.unwrap_or_default(),
        list_defaults,
    };
    if !scope.well_formed() {
        return Err(invalid(path, "expected nonempty selector and option names, with inline-list cases naming declared selectors"));
    }
    Ok(scope)
}

/// The label a `$extends` operand's errors name.
const EXTENDS: &str = "$extends";

/// Parses the value of a `$extends` directive whose path is `path`: one
/// operand string, or a nonempty sequence of them. A rejected carrier is
/// attributed to `path`, a rejected item to its index under it.
fn parse_extends(value: &YamlValue, path: &SchemaSourcePath) -> Result<types::Extends, DefinitionFailure> {
    let carrier = |fault: Box<GrammarFault>, message: String| {
        DefinitionFailure::at(path)(SchemaError::Grammar {
            fault,
            property: EXTENDS.into(),
            message,
            span: 0..0,
            related: Vec::new(),
        })
    };
    match value {
        YamlValue::String(text) => grammar::parse_extends_operand(EXTENDS, text)
            .map(types::Extends::Scalar)
            .map_err(DefinitionFailure::at(path)),
        YamlValue::Sequence(items) if items.is_empty() => {
            Err(carrier(R::Missing.at(C::Extends).expects(&["type_name"]), "`$extends` needs at least one named object type; remove it or list a type".into()))
        }
        YamlValue::Sequence(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let item_path = path.union_arm(index);
                match item {
                    YamlValue::String(text) => {
                        grammar::parse_extends_operand(EXTENDS, text).map_err(DefinitionFailure::at(&item_path))
                    }
                    other => Err(DefinitionFailure::at(&item_path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::Extends).expects(&["string"]).actual(fault::yaml_kind(other)),
                        property: EXTENDS.into(),
                        message: format!(
                            "`$extends` item [{index}] must be a named object type string, got {}",
                            describe_yaml(other)
                        ),
                        span: 0..0,
                        related: Vec::new(),
                    })),
                }
            })
            .collect::<Result<Vec<_>, _>>()
            .map(types::Extends::Sequence),
        other => Err(carrier(R::WrongShape.at(C::Extends).expects(&["string", "sequence"]).actual(fault::yaml_kind(other)), format!(
            "`$extends` must be a named object type or a nonempty list of them, got {}",
            describe_yaml(other)
        ))),
    }
}

/// Parses a reserved `$constraints` metadata mapping (block-form object arity,
/// O-C3) into canonical [`Constraint`]s — the same variants the postfix
/// `(min-keys(1); …)` form produces. Numeric entries carry an integer argument;
/// flag entries are written `name: true`.
///
/// `path` is the `$constraints` value's own path; a failing entry is
/// attributed to `path.property(key)`.
fn parse_dollar_constraints(
    context: &str,
    value: &YamlValue,
    path: &SchemaSourcePath,
) -> Result<Vec<Constraint>, DefinitionFailure> {
    let map = value.as_mapping().ok_or_else(|| {
        DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::ConstraintsBlock).expects(&["mapping"]).actual(fault::yaml_kind(value)),
            property: context.to_string(),
            message: "`$constraints` must be a mapping of constraint keywords to values".into(),
            span: 0..0,
            related: Vec::new(),
        })
    })?;
    let mut out = Vec::with_capacity(map.len());
    for (k, v) in map {
        let key = k.as_str().ok_or_else(|| {
            DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::ConstraintsBlock).inner(C::PropertyName).expects(&["string"]),
                property: context.to_string(),
                message: "`$constraints` keys must be strings".into(),
                span: 0..0,
                related: Vec::new(),
            })
        })?;
        out.push(
            parse_dollar_constraint(context, key, v).map_err(DefinitionFailure::at(&path.property(key)))?,
        );
    }
    Ok(out)
}

/// One `$constraints` entry.
fn parse_dollar_constraint(context: &str, key: &str, v: &YamlValue) -> Result<Constraint, SchemaError> {
    let constraint = match key {
        "min-keys" => Constraint::MinKeys(constraints_usize(context, key, v)?),
        "max-keys" => Constraint::MaxKeys(constraints_usize(context, key, v)?),
        "uncounted-keys" => Constraint::UncountedKeys(constraints_keys(context, key, v)?),
        "min-items" => Constraint::MinItems(constraints_usize(context, key, v)?),
        "max-items" => Constraint::MaxItems(constraints_usize(context, key, v)?),
        "required" => {
            constraints_flag(context, key, v)?;
            Constraint::Required
        }
        "not-empty" => {
            constraints_flag(context, key, v)?;
            Constraint::NotEmpty
        }
        "unique" => {
            constraints_flag(context, key, v)?;
            Constraint::Unique
        }
        "generated" => {
            constraints_flag(context, key, v)?;
            Constraint::Generated
        }
        "isolated" => {
            constraints_flag(context, key, v)?;
            Constraint::Isolated
        }
        "integer" => {
            constraints_flag(context, key, v)?;
            Constraint::Integer
        }
        "non-null" => {
            return Err(SchemaError::Grammar {
            fault: R::Removed.option("non-null").expects(&["not-empty", "required"]),
                property: context.to_string(),
                message: grammar::NON_NULL_REMOVED.to_string(),
                span: 0..0,
                related: Vec::new(),
            });
        }
        "closed" => {
            constraints_flag(context, key, v)?;
            Constraint::Closed
        }
        "error-record" => Constraint::ErrorRecord(v.as_str().and_then(types::RecordContract::parse).ok_or_else(|| {
            let expected = types::RecordContract::ALL.map(types::RecordContract::as_keyword);
            SchemaError::Grammar {
                fault: R::InvalidArgument.option(key).at(C::ConstraintsBlock).expects(&expected),
                property: context.to_string(),
                message: format!("`$constraints.{key}` must be {}", expected.map(|name| format!("`{name}`")).join(" or ")),
                span: 0..0,
                related: Vec::new(),
            }
        })?),
        other => {
            return Err(SchemaError::Grammar {
            fault: R::UnknownOption.option(other).at(C::ConstraintsBlock),
                property: context.to_string(),
                message: format!("unknown `$constraints` key `{other}`"),
                span: 0..0,
                related: Vec::new(),
            });
        }
    };
    Ok(constraint)
}

fn constraints_usize(context: &str, key: &str, value: &YamlValue) -> Result<usize, SchemaError> {
    value
        .as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| SchemaError::Grammar {
            fault: R::InvalidArgument.option(key).at(C::ConstraintsBlock).expects(&["non_negative_integer"]),
            property: context.to_string(),
            message: format!("`$constraints.{key}` requires a non-negative integer"),
            span: 0..0,
            related: Vec::new(),
        })
}

fn constraints_keys(context: &str, key: &str, value: &YamlValue) -> Result<Vec<String>, SchemaError> {
    let grammar = |fault: Box<GrammarFault>, message: String| SchemaError::Grammar {
            fault,
        property: context.to_string(),
        message,
        span: 0..0,
        related: Vec::new(),
    };
    let keys = value
        .as_sequence()
        .ok_or_else(|| grammar(R::InvalidArgument.option(key).at(C::ConstraintsBlock).expects(&["sequence"]), format!("`$constraints.{key}` requires a list of key names")))?
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| grammar(R::InvalidArgument.option(key).at(C::ConstraintsBlock).expects(&["key_name"]), format!("`$constraints.{key}` lists key names, which are strings")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    types::check_uncounted_keys(&keys).map_err(|(fault, message)| grammar(fault.at(C::ConstraintsBlock), message))?;
    Ok(keys)
}

fn constraints_flag(context: &str, key: &str, value: &YamlValue) -> Result<(), SchemaError> {
    if value.as_bool() == Some(true) {
        Ok(())
    } else {
        Err(SchemaError::Grammar {
            fault: R::InvalidArgument.option(key).at(C::ConstraintsBlock).expects(&["true"]),
            property: context.to_string(),
            message: format!("`$constraints.{key}` is a flag constraint and must be `true`"),
            span: 0..0,
            related: Vec::new(),
        })
    }
}

/// Parses one property definition whose structural path is `path`.
///
/// A failure names the rejected node: a nested mapping's key, the YAML index
/// of a property-level union arm (each sequence item is exactly one arm), or
/// `path` itself for a scalar definition or a structural failure of the
/// whole value.
fn parse_property_definition_at_depth(
    name: &str,
    value: &YamlValue,
    nested_object_depth: usize,
    path: &SchemaSourcePath,
) -> Result<PropertyDef, DefinitionFailure> {
    match value {
        YamlValue::String(s) => grammar::parse_type_definition(name, s).map_err(DefinitionFailure::at(path)),
        // The YAML null scalar (`null`, `Null`, `NULL`, `~`, or an empty
        // value) at a type position is the `null` type, as is the string
        // `"null"`. A root `$schema` or root-union arm never reaches here.
        YamlValue::Null => Ok(PropertyDef::Single(PropertyAtom::bare(SimplifiedType::Null))),
        // A YAML mapping at a property position lowers to an inline object
        // shape: each entry's value is recursively parsed through the same
        // property-definition entry point, so nested mappings, sequence unions, and
        // string type expressions all work. A mapping without an explicit
        // `type:` key is an object shape, not a future long-form descriptor
        // (spec §"Nested Object Syntax Requirement" rule 6).
        YamlValue::Mapping(_) => Ok(PropertyDef::Single(parse_mapping_atom(
            name,
            value,
            nested_object_depth,
            path,
        )?)),
        YamlValue::Sequence(items) => {
            let mut arms = Vec::with_capacity(items.len());
            for (idx, item) in items.iter().enumerate() {
                let arm_path = path.union_arm(idx);
                match item {
                    // A list option is one type; `A | B` inside a list would
                    // be a second spelling of the same union.
                    YamlValue::String(s) => match grammar::parse_type_definition(name, s)
                        .map_err(DefinitionFailure::at(&arm_path))?
                    {
                        PropertyDef::Single(atom) => arms.push(atom),
                        PropertyDef::Union(_) => {
                            return Err(DefinitionFailure::at(&arm_path)(SchemaError::Grammar {
            fault: R::UnionNotAllowed.at(C::PropertyUnion),
                                property: name.to_string(),
                                message: format!(
                                    "property-level union arm[{idx}] is itself a `|` union; list each option separately"
                                ),
                                span: 0..s.len(),
                                related: Vec::new(),
                            }));
                        }
                    },
                    YamlValue::Null => arms.push(PropertyAtom::bare(SimplifiedType::Null)),
                    // A mapping arm lowers to an inline object shape, so a
                    // sequence union may mix type-expression strings with
                    // nested mapping object shapes (spec rule 4).
                    YamlValue::Mapping(_) => {
                        let label = format!("{name}[{idx}]");
                        arms.push(parse_mapping_atom(
                            &label,
                            item,
                            nested_object_depth,
                            &arm_path,
                        )?);
                    }
                    other => {
                        return Err(DefinitionFailure::at(&arm_path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::PropertyUnion).expects(&["string", "mapping", "null"]).actual(fault::yaml_kind(other)),
                            property: name.to_string(),
                            message: format!(
                                "property-level union arm[{idx}] must be a string type expression, a nested mapping object, or null, got {}",
                                describe_yaml(other)
                            ),
                            span: 0..0,
                            related: Vec::new(),
                        }));
                    }
                }
            }
            // `arms[i]` came from `items[i]`, so an index into `arms` is the
            // YAML index of the arm that introduced a cross-arm violation.
            if arms.is_empty() {
                return Err(DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::Missing.at(C::PropertyUnion).expects(&["arm"]),
                    property: name.to_string(),
                    message: "property-level union must have at least one arm".into(),
                    span: 0..0,
                    related: Vec::new(),
                }));
            }
            if let Some(problem) = grammar::union_invariant_problem(&arms) {
                return Err(list_union_failure(name, path, &items[..], problem));
            }
            Ok(PropertyDef::Union(arms))
        }
        other => Err(DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::WrongShape.at(C::PropertyValue).expects(&["string", "mapping", "null", "sequence"]).actual(fault::yaml_kind(other)),
            property: name.to_string(),
            message: format!(
                "property value must be a string type expression, a nested mapping object, null, or a sequence of expressions, got {}",
                describe_yaml(other)
            ),
            span: 0..0,
            related: Vec::new(),
        })),
    }
}

/// The located failure of a list-form union whose options `arms` (from
/// `items`, index for index) violate a union invariant. Each arm is its own
/// YAML scalar, so a span is in the arm it was located in, and an arm with
/// no recorded span is its whole scalar.
fn list_union_failure(
    name: &str,
    path: &SchemaSourcePath,
    items: &[YamlValue],
    problem: grammar::UnionInvariant,
) -> DefinitionFailure {
    let whole = |index: usize| match items.get(index) {
        Some(YamlValue::String(text)) => Some(0..text.len()),
        _ => None,
    };
    let (arm, fault, message, span, related) = match problem {
        grammar::UnionInvariant::SecondSuggestion(duplicate) => (
            duplicate.arm,
            R::Duplicate.at(C::Suggest),
            "a property definition may contain at most one `suggest` constraint".to_string(),
            duplicate.span,
            vec![GrammarRelated {
                message: grammar::FIRST_SUGGESTION.into(),
                span: duplicate.first_span,
                arm: (duplicate.first_arm != duplicate.arm).then_some(duplicate.first_arm),
            }],
        ),
        grammar::UnionInvariant::DuplicateOverload { first, arm, message } => (
            arm,
            R::Duplicate.at(C::Overload),
            message,
            whole(arm).unwrap_or(0..0),
            whole(first)
                .map(|span| GrammarRelated { message: grammar::FIRST_OVERLOAD.into(), span, arm: Some(first) })
                .into_iter()
                .collect(),
        ),
        grammar::UnionInvariant::Narrows(problem) => {
            let related = problem
                .related
                .and_then(|related| {
                    let span = related.span.or_else(|| whole(related.overload))?;
                    Some(GrammarRelated { message: related.message, span, arm: Some(related.overload) })
                })
                .into_iter()
                .collect();
            (problem.located, problem.fault, problem.message, problem.span, related)
        }
    };
    DefinitionFailure::at(&path.union_arm(arm))(SchemaError::Grammar { property: name.to_string(), message, span, related, fault })
}

/// Parses a mapping at a property or union-arm position, whose structural
/// path is `path`, as an inline object atom.
///
/// A mapping nested deeper than [`grammar::MAX_INLINE_OBJECT_DEPTH`] is
/// rejected at `path`.
fn parse_mapping_atom(
    context: &str,
    value: &YamlValue,
    nested_object_depth: usize,
    path: &SchemaSourcePath,
) -> Result<PropertyAtom, DefinitionFailure> {
    if nested_object_depth >= grammar::MAX_INLINE_OBJECT_DEPTH {
        return Err(DefinitionFailure::at(path)(SchemaError::Grammar {
            fault: R::NestingLimit.at(C::SchemaObject).limit(grammar::MAX_INLINE_OBJECT_DEPTH),
            property: context.to_string(),
            message: format!(
                "schema objects may not nest more than {} levels deep",
                grammar::MAX_INLINE_OBJECT_DEPTH,
            ),
            span: 0..0,
            related: Vec::new(),
        }));
    }
    let (mut shape, description) =
        parse_schema_shape(context, value, nested_object_depth + 1, path, MappingMode::Object)?;
    // A block `required` / `generated` / `isolated` on a property's object
    // means the same as the postfix on that property, so it moves onto the
    // atom where every property-level consumer (`is_required`, phase
    // projection, lowering) reads it.
    let (presence, block): (Vec<_>, Vec<_>) = shape
        .constraints
        .into_iter()
        .partition(|c| matches!(c, Constraint::Required | Constraint::Generated | Constraint::Isolated));
    shape.constraints = block;
    let mut atom = PropertyAtom::bare_inline_object(shape);
    atom.constraints = presence;
    atom.description = description;
    Ok(atom)
}

fn describe_yaml(value: &YamlValue) -> &'static str {
    match value {
        YamlValue::Null => "null",
        YamlValue::Bool(_) => "boolean",
        YamlValue::Number(_) => "number",
        YamlValue::String(_) => "string",
        YamlValue::Sequence(_) => "sequence",
        YamlValue::Mapping(_) => "mapping",
        YamlValue::Tagged(_) => "tagged-value",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn yaml(input: &str) -> YamlValue {
        serde_yaml_ng::from_str(input).expect("yaml parse failed")
    }

    #[test]
    fn parses_single_shape() {
        let v = yaml("name: string\nage: number");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        assert_eq!(shape.properties.len(), 2);
        assert!(shape.properties.contains_key("name"));
        assert!(shape.properties.contains_key("age"));
    }

    #[test]
    fn preserves_property_order() {
        let v = yaml("zeta: string\nalpha: number\nmiddle: boolean");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let keys: Vec<&str> = shape.properties.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["zeta", "alpha", "middle"]);
    }

    #[test]
    fn parses_property_level_union() {
        let v = yaml("foo:\n  - string\n  - number");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let foo = shape.properties.get("foo").unwrap();
        match foo {
            PropertyDef::Union(arms) => {
                assert_eq!(arms.len(), 2);
                assert_eq!(arms[0].ty, TypeExpr::Primitive(SimplifiedType::String));
                assert_eq!(arms[1].ty, TypeExpr::Primitive(SimplifiedType::Number));
            }
            _ => panic!("expected Union"),
        }
    }

    #[test]
    fn accepts_property_level_union_with_mapping_arm() {
        // A mapping arm in a property-level union lowers to an inline object
        // shape (spec §"Nested Object Syntax Requirement" rule 4).
        let v = yaml("foo:\n  - string\n  - bar: number");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let foo = shape.properties.get("foo").unwrap();
        match foo {
            PropertyDef::Union(arms) => {
                assert_eq!(arms.len(), 2);
                assert_eq!(arms[0].ty, TypeExpr::Primitive(SimplifiedType::String));
                match &arms[1].ty {
                    TypeExpr::InlineObject(inner) => {
                        assert!(inner.properties.contains_key("bar"));
                    }
                    other => panic!("expected InlineObject for mapping arm, got {other:?}"),
                }
            }
            _ => panic!("expected Union"),
        }
    }

    #[test]
    fn parses_root_union_inline() {
        let v = yaml("- title: string\n  body: string\n- name: string");
        let schema = parse_yaml_schema(&v).unwrap();
        match schema {
            SchemaRoot::Union(arms) => {
                assert_eq!(arms.len(), 2);
                assert!(matches!(arms[0], SchemaArm::Inline(_)));
                assert!(matches!(arms[1], SchemaArm::Inline(_)));
            }
            _ => panic!("expected Union"),
        }
    }

    #[test]
    fn parses_root_union_file_refs() {
        let v = yaml("- ./schemas/post.yaml\n- ./schemas/page.yaml");
        let schema = parse_yaml_schema(&v).unwrap();
        match schema {
            SchemaRoot::Union(arms) => {
                assert_eq!(arms.len(), 2);
                match &arms[0] {
                    SchemaArm::FileRef(p) => assert_eq!(p, "./schemas/post.yaml"),
                    _ => panic!("expected FileRef"),
                }
            }
            _ => panic!("expected Union"),
        }
    }

    #[test]
    fn parses_mixed_root_union() {
        let v = yaml("- ./schemas/post.yaml\n- title: string");
        let schema = parse_yaml_schema(&v).unwrap();
        match schema {
            SchemaRoot::Union(arms) => {
                assert_eq!(arms.len(), 2);
                assert!(matches!(arms[0], SchemaArm::FileRef(_)));
                assert!(matches!(arms[1], SchemaArm::Inline(_)));
            }
            _ => panic!("expected Union"),
        }
    }

    #[test]
    fn rejects_root_string_scalar() {
        let v = yaml("\"./schemas/post.yaml\"");
        let err = parse_yaml_schema(&v).unwrap_err();
        let SchemaError::Grammar { message, .. } = err else {
            panic!("expected Grammar error, got {err:?}")
        };
        assert!(message.contains("mapping or a sequence"));
    }

    #[test]
    fn accepts_property_value_mapping_as_nested_object() {
        // A mapping at a property position lowers to an inline object shape
        // (spec §"Nested Object Syntax Requirement" rule 1). The leaf values
        // go through the same type-expression grammar, so `baz` here is the
        // primitive `string` type.
        let v = yaml("foo:\n  bar: string");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let foo = shape.properties.get("foo").unwrap();
        let atom = match foo {
            PropertyDef::Single(a) => a,
            other => panic!("expected Single atom, got {other:?}"),
        };
        let inner = match &atom.ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject, got {other:?}"),
        };
        let bar = match inner.properties.get("bar") {
            Some(PropertyDef::Single(a)) => a,
            other => panic!("expected Single `bar`, got {other:?}"),
        };
        assert_eq!(bar.ty, TypeExpr::Primitive(SimplifiedType::String));
    }

    #[test]
    fn rejects_empty_root_union() {
        let v: YamlValue = serde_yaml_ng::from_str("[]").unwrap();
        let err = parse_yaml_schema(&v).unwrap_err();
        let SchemaError::Grammar { message, .. } = err else {
            panic!("expected Grammar error, got {err:?}")
        };
        assert!(message.contains("at least one arm"));
    }

    #[test]
    fn property_grammar_errors_propagate_with_property_name() {
        let v = yaml("title: string(min(nope))");
        let err = parse_yaml_schema(&v).unwrap_err();
        let SchemaError::Grammar { property, .. } = err else {
            panic!("expected Grammar error, got {err:?}")
        };
        assert_eq!(property, "title");
    }

    // ── Phase 1 grammar-extension coverage ───────────────────────────────

    /// Spec test 8 (Phase 1): a nested mapping at a property position must
    /// lower to the same `SchemaShape` as the equivalent quoted inline
    /// object literal `{ foo: string, bar: number }`.
    #[test]
    fn nested_mapping_lowers_to_same_shape_as_inline_literal() {
        let nested = yaml("obj:\n  foo: string\n  bar: number");
        let inline = yaml(r#"obj: "{ foo: string, bar: number }""#);
        let nested_schema = parse_yaml_schema(&nested).unwrap();
        let inline_schema = parse_yaml_schema(&inline).unwrap();
        let nested_shape = match &nested_schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single for nested form"),
        };
        let inline_shape = match &inline_schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single for inline form"),
        };
        // Both top-level shapes must declare exactly `obj`, and the two
        // `obj` definitions must be equal atom-for-atom (including the
        // nested SchemaShape).
        assert_eq!(nested_shape, inline_shape);
    }

    /// Spec rule 3: nesting is recursive. A mapping inside a mapping inside
    /// a mapping must lower all the way down to typed leaf atoms.
    #[test]
    fn nested_mapping_recurses() {
        let v = yaml("outer:\n  mid:\n    leaf: number");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let outer = shape.properties.get("outer").unwrap();
        let outer_atom = match outer {
            PropertyDef::Single(a) => a,
            other => panic!("expected Single atom, got {other:?}"),
        };
        let mid_shape = match &outer_atom.ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject, got {other:?}"),
        };
        let mid = mid_shape.properties.get("mid").unwrap();
        let mid_atom = match mid {
            PropertyDef::Single(a) => a,
            other => panic!("expected Single atom, got {other:?}"),
        };
        let leaf_shape = match &mid_atom.ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject, got {other:?}"),
        };
        let leaf = match leaf_shape.properties.get("leaf") {
            Some(PropertyDef::Single(a)) => a,
            other => panic!("expected Single `leaf`, got {other:?}"),
        };
        assert_eq!(leaf.ty, TypeExpr::Primitive(SimplifiedType::Number));
    }

    /// Spec rule 4: a sequence union arm may be a nested mapping object.
    /// Combined with leaf descriptions and constraints, this covers the
    /// motivating `hash` example from the spec.
    #[test]
    fn sequence_union_with_mapping_arm_supports_constraints_and_descriptions() {
        let v = yaml(
            "hash:\n  - \"string -> shorthand hash\"\n  - kind: \"enum(simple, structured, detailed; default(simple))\"\n    value: any\n    ignored: \"string[]\"",
        );
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let hash = shape.properties.get("hash").unwrap();
        let arms = match hash {
            PropertyDef::Union(arms) => arms,
            other => panic!("expected Union, got {other:?}"),
        };
        assert_eq!(arms.len(), 2);
        // First arm: a string type with a description.
        assert_eq!(
            arms[0].ty,
            TypeExpr::Primitive(SimplifiedType::String)
        );
        assert_eq!(arms[0].description.as_deref(), Some("shorthand hash"));
        // Second arm: an inline object with three properties.
        let obj_shape = match &arms[1].ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject for mapping arm, got {other:?}"),
        };
        assert_eq!(obj_shape.properties.len(), 3);
        let kind = match obj_shape.properties.get("kind") {
            Some(PropertyDef::Single(a)) => a,
            other => panic!("expected Single `kind`, got {other:?}"),
        };
        assert_eq!(kind.ty, TypeExpr::Primitive(SimplifiedType::Enum));
    }

    /// Spec rule 2: leaf values inside a nested mapping use the full
    /// type-expression grammar, including `-> description` and
    /// `default(...)`.
    #[test]
    fn nested_mapping_leaf_uses_full_type_expression_grammar() {
        let v = yaml(
            "obj:\n  described: \"string -> leaf description\"\n  defaulted: \"boolean(default(false))\"",
        );
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let obj = shape.properties.get("obj").unwrap();
        let atom = match obj {
            PropertyDef::Single(a) => a,
            other => panic!("expected Single atom, got {other:?}"),
        };
        let inner = match &atom.ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject, got {other:?}"),
        };
        let described = match inner.properties.get("described") {
            Some(PropertyDef::Single(a)) => a,
            other => panic!("expected Single `described`, got {other:?}"),
        };
        assert_eq!(described.description.as_deref(), Some("leaf description"));
        let defaulted = match inner.properties.get("defaulted") {
            Some(PropertyDef::Single(a)) => a,
            other => panic!("expected Single `defaulted`, got {other:?}"),
        };
        assert_eq!(
            defaulted.constraints,
            vec![Constraint::Default(serde_json::Value::Bool(false))]
        );
    }

    /// Spec rule 6 (parity with future long-form): a mapping without an
    /// explicit `type:` key is treated as an object shape. A mapping that
    /// happens to use `type` as a property name is still treated as an
    /// object shape, not a long-form descriptor.
    #[test]
    fn nested_mapping_with_type_key_is_object_shape_not_descriptor() {
        let v = yaml("obj:\n  type: string\n  value: any");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let obj = shape.properties.get("obj").unwrap();
        let atom = match obj {
            PropertyDef::Single(a) => a,
            other => panic!("expected Single atom, got {other:?}"),
        };
        let inner = match &atom.ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject, got {other:?}"),
        };
        // `type` is a regular property inside the object shape, not a
        // long-form descriptor switch.
        assert!(inner.properties.contains_key("type"));
        assert!(inner.properties.contains_key("value"));
    }

    /// The motivating example: a nested mapping that uses `generated` on
    /// its leaf values. This is the form Darkmatter's `ctx.*` variables take.
    #[test]
    fn nested_mapping_supports_generated_constraint() {
        let v = yaml("ctx:\n  today: \"date(generated; required) -> today's date\"");
        let schema = parse_yaml_schema(&v).unwrap();
        let shape = match schema {
            SchemaRoot::Single(s) => s,
            _ => panic!("expected Single"),
        };
        let ctx = shape.properties.get("ctx").unwrap();
        let atom = match ctx {
            PropertyDef::Single(a) => a,
            other => panic!("expected Single atom, got {other:?}"),
        };
        let inner = match &atom.ty {
            TypeExpr::InlineObject(s) => s,
            other => panic!("expected InlineObject, got {other:?}"),
        };
        let today = match inner.properties.get("today") {
            Some(PropertyDef::Single(a)) => a,
            other => panic!("expected Single `today`, got {other:?}"),
        };
        assert_eq!(today.ty, TypeExpr::Primitive(SimplifiedType::Date));
        assert_eq!(
            today.constraints,
            vec![Constraint::Generated, Constraint::Required]
        );
        assert_eq!(today.description.as_deref(), Some("today's date"));
    }

    /// The located parse returns the source-free parser's error unchanged,
    /// plus the structural path of the value it rejected.
    fn declaration_failure(input: &str) -> DefinitionFailure {
        let value = yaml(input);
        let failure = parse_schema_declaration_located(&value).expect_err("declaration must fail");
        let plain = parse_schema_declaration(&value).expect_err("declaration must fail");
        assert_eq!(format!("{:?}", failure.error), format!("{plain:?}"), "source-free error drifted");
        failure
    }

    /// [`declaration_failure`] for one property definition.
    fn property_failure(input: &str) -> DefinitionFailure {
        let value = yaml(input);
        let failure = parse_property_definition_located("colour", &value).expect_err("must fail");
        let plain = parse_property_definition("colour", &value).expect_err("must fail");
        assert_eq!(format!("{:?}", failure.error), format!("{plain:?}"), "source-free error drifted");
        failure
    }

    fn root() -> SchemaSourcePath {
        SchemaSourcePath::root()
    }

    fn single(value: &YamlValue) -> SchemaShape {
        match parse_yaml_schema(value).expect("parses") {
            SchemaRoot::Single(shape) => shape,
            other => panic!("expected Single, got {other:?}"),
        }
    }

    fn atom_of<'a>(shape: &'a SchemaShape, name: &str) -> &'a PropertyAtom {
        match &shape.properties[name] {
            PropertyDef::Single(atom) => atom,
            other => panic!("expected one atom, got {other:?}"),
        }
    }

    #[test]
    fn dollar_description_describes_the_property_holding_a_block_object() {
        let shape = single(&yaml("job:\n  $description: |-\n    Where the person works.\n  employer: string(required)\n"));
        let job = atom_of(&shape, "job");
        assert_eq!(job.description.as_deref(), Some("Where the person works."));
        let TypeExpr::InlineObject(inner) = &job.ty else { panic!("expected an object, got {:?}", job.ty) };
        let members: Vec<&str> = inner.properties.keys().map(String::as_str).collect();
        assert_eq!(members, ["employer"], "$description is not a member");
    }

    #[test]
    fn dollar_description_in_a_types_table_entry_describes_that_named_type() {
        let table = yaml("place:\n  $description: A place in a file.\n  file: string(required)\n");
        let SchemaDeclaration::Schema(SchemaRoot::Single(types)) = parse_schema_table(&table).expect("parses") else {
            panic!("expected a table");
        };
        let place = atom_of(&types, "place");
        assert_eq!(place.description.as_deref(), Some("A place in a file."));
    }

    #[test]
    fn dollar_description_is_an_ordinary_type_name_directly_in_a_types_table() {
        let table = yaml("$description: string\n");
        let SchemaDeclaration::Schema(SchemaRoot::Single(types)) = parse_schema_table(&table).expect("parses") else {
            panic!("expected a table");
        };
        assert!(types.properties.contains_key("$description"));
    }

    #[test]
    fn dollar_description_must_be_nonempty_text() {
        for (input, got) in [("o:\n  $description: 7\n  a: string\n", "got number"), ("o:\n  $description: \"  \"\n  a: string\n", "got empty text")] {
            let failure = declaration_failure(input);
            assert_eq!(failure.path, root().property("o").property("$description"), "{input}");
            let message = failure.error.to_string();
            assert!(message.contains(got), "{input}: {message}");
        }
    }

    #[test]
    fn definition_failure_names_a_literal_key_as_one_segment() {
        let failure = declaration_failure("ok: string\n\"a.b[0]/ü\": string(min(\n");
        assert_eq!(failure.path, SchemaSourcePath::root().property("a.b[0]/ü"));
        assert!(matches!(*failure.error, SchemaError::Grammar { .. }), "{:?}", failure.error);
    }

    #[test]
    fn definition_failure_indexes_root_union_arms() {
        let failure = declaration_failure("- name: string\n- 7\n");
        assert_eq!(failure.path, SchemaSourcePath::root().union_arm(1));
        let failure = declaration_failure("- name: string\n- title: nope(\n");
        assert_eq!(failure.path, SchemaSourcePath::root().union_arm(1).property("title"));
    }

    #[test]
    fn definition_failure_addresses_dollar_constraints_and_structural_roots() {
        let failure = declaration_failure("name: string\n$constraints:\n  min-keys: -1\n");
        assert_eq!(failure.path, root().property("$constraints").property("min-keys"));
        let failure = declaration_failure("name: string\n$constraints: [1]\n");
        assert_eq!(failure.path, root().property("$constraints"));
        let failure = declaration_failure("tags:\n  a: string\n  $constraints:\n    nope: true\n");
        assert_eq!(failure.path, root().property("tags").property("$constraints").property("nope"));
        // A structural failure without a scalar token names the value itself.
        assert_eq!(declaration_failure("[]").path, SchemaSourcePath::root());
        assert_eq!(declaration_failure("7").path, SchemaSourcePath::root());
    }

    #[test]
    fn property_definition_failure_starts_at_the_definition() {
        assert_eq!(property_failure("string(min(").path, root());
        assert_eq!(property_failure("7").path, root());
        assert_eq!(property_failure("[string, \"number(max(\"]").path, root().union_arm(1));
        assert_eq!(property_failure("[{a: \"x(\"}]").path, root().union_arm(0).property("a"));
    }

    #[test]
    fn definition_failure_names_nested_literal_keys() {
        let failure = declaration_failure("outer:\n  \"a.b\":\n    \"c[0]/ü\": \"string(min(\"\n");
        assert_eq!(failure.path, root().property("outer").property("a.b").property("c[0]/ü"));
        let failure = declaration_failure("outer:\n  \"x/y\": [string, {\"[z]\": 7}]\n");
        assert_eq!(
            failure.path,
            root().property("outer").property("x/y").union_arm(1).property("[z]")
        );
    }

    #[test]
    fn definition_failure_indexes_property_union_members() {
        let failure = declaration_failure("tags: [string, {x: \"bogus(\"}]\n");
        assert_eq!(failure.path, root().property("tags").union_arm(1).property("x"));
        // The second member shares the first member's prefix; only its index
        // tells them apart.
        let failure = declaration_failure("tags: [string, \"string(min(\"]\n");
        assert_eq!(failure.path, root().property("tags").union_arm(1));
        let failure = declaration_failure("tags: [string, 7]\n");
        assert_eq!(failure.path, root().property("tags").union_arm(1));
        let failure = declaration_failure("tags: [string, \"number | boolean\"]\n");
        assert_eq!(failure.path, root().property("tags").union_arm(1));
        // An empty union has no member to name.
        assert_eq!(declaration_failure("tags: []\n").path, root().property("tags"));
    }

    #[test]
    fn definition_failure_names_the_second_suggestion_arm() {
        let source = "string(suggest(blue))";
        let value = yaml(&format!("colour: [string(suggest(red)), \"{source}\"]\n"));
        let failure = parse_schema_declaration_located(&value).expect_err("must fail");
        let plain = parse_schema_declaration(&value).expect_err("must fail");
        assert_eq!(format!("{:?}", failure.error), format!("{plain:?}"));
        assert_eq!(failure.path, root().property("colour").union_arm(1));
        let SchemaError::Grammar { span, .. } = *failure.error else {
            panic!("expected a grammar error, got {:?}", failure.error);
        };
        assert_eq!(&source[span], "blue", "span is relative to arm 1's own scalar");
    }

    #[test]
    fn definition_failure_names_the_later_duplicate_overload() {
        let failure = declaration_failure(
            "call:\n  - \"function(parameters(a: string); returns(string))\"\n  - \"function(parameters(a: number); returns(string))\"\n  - \"function(parameters(b: string); returns(number))\"\n",
        );
        assert_eq!(failure.path, root().property("call").union_arm(2));
        assert!(failure.error.to_string().contains("overloads 1 and 3"), "{}", failure.error);
    }

    #[test]
    fn definition_failure_names_nested_root_union_arm_keys() {
        let failure = declaration_failure("- {a: {b: \"x(\"}}\n");
        assert_eq!(failure.path, root().union_arm(0).property("a").property("b"));
    }

    #[test]
    fn definition_failure_names_the_mapping_past_the_depth_limit() {
        let levels = grammar::MAX_INLINE_OBJECT_DEPTH + 1;
        let input = format!("{}x: string{}", "k: {".repeat(levels), "}".repeat(levels));
        let failure = declaration_failure(&input);
        let expected = (0..levels).fold(root(), |path, _| path.property("k"));
        assert_eq!(failure.path, expected);
        assert!(failure.error.to_string().contains("levels deep"), "{}", failure.error);
    }

    #[test]
    fn failure_paths_join_under_an_envelope_prefix() {
        let failure = declaration_failure("inner.key: string(min(\n");
        let envelope = SchemaSourcePath::root().property("types").property("slug");
        assert_eq!(
            envelope.join(&failure.path),
            SchemaSourcePath::root().property("types").property("slug").property("inner.key")
        );
        assert_eq!(envelope.join(&SchemaSourcePath::root()), envelope);
    }
}

/// Phase 1 (TDD scaffolding) for the schema-plus composition primitives
/// (`darkmatter/features/2026-07-08-schema-plus/`). These exercise the
/// YAML-shape layer: pattern keys and the reserved `$constraints` metadata key
/// authored as block-form mapping keys (the form the fixtures use). Each is
/// `#[ignore]`-gated until its phase lands. Run with
/// `cargo nextest run -p darkmatter --run-ignored ignored-only schema_plus`.
#[cfg(test)]
mod schema_plus_phase1 {
    use super::*;

    fn yaml(input: &str) -> YamlValue {
        serde_yaml_ng::from_str(input).expect("yaml parse failed")
    }

    fn single_shape(input: &str) -> SchemaShape {
        match parse_yaml_schema(&yaml(input)).expect("schema must parse") {
            SchemaRoot::Single(s) => s,
            other => panic!("expected Single, got {other:?}"),
        }
    }

    /// Reaches the inline-object shape rooted at `key` inside `shape`.
    fn inner_inline<'a>(shape: &'a SchemaShape, key: &str) -> &'a SchemaShape {
        match shape.properties.get(key) {
            Some(PropertyDef::Single(a)) => match &a.ty {
                TypeExpr::InlineObject(s) => s,
                other => panic!("expected inline object at `{key}`, got {other:?}"),
            },
            other => panic!("expected single property `{key}`, got {other:?}"),
        }
    }

    #[test]
    fn catch_all_key_is_not_a_literal_property() {
        let shape = single_shape("parameter:\n  \"<string>\": any");
        let param = inner_inline(&shape, "parameter");
        assert!(
            !param.properties.contains_key("<string>"),
            "`<string>` must be recognized as a catch-all pattern key, not a literal property"
        );
        assert_eq!(param.pattern_keys.len(), 1);
        assert_eq!(param.pattern_keys[0].key, PatternKey::CatchAll);
    }

    #[test]
    fn starting_key_is_not_a_literal_property() {
        let shape = single_shape("headers:\n  \"<starting::x-509>\": string");
        let headers = inner_inline(&shape, "headers");
        assert!(
            !headers.properties.contains_key("<starting::x-509>"),
            "`<starting::…>` must be recognized as a pattern key"
        );
        assert_eq!(
            headers.pattern_keys[0].key,
            PatternKey::Starting("x-509".into())
        );
    }

    #[test]
    fn ending_key_is_not_a_literal_property() {
        let shape = single_shape("assets:\n  \"<ending::.md>\": string");
        let assets = inner_inline(&shape, "assets");
        assert!(
            !assets.properties.contains_key("<ending::.md>"),
            "`<ending::…>` must be recognized as a pattern key"
        );
        assert_eq!(assets.pattern_keys[0].key, PatternKey::Ending(".md".into()));
    }

    #[test]
    fn regex_pattern_key_is_not_a_literal_property() {
        let shape = single_shape("codes:\n  \"<pattern::[0-9_]$>\": number");
        let codes = inner_inline(&shape, "codes");
        assert!(
            !codes.properties.contains_key("<pattern::[0-9_]$>"),
            "`<pattern::…>` must be recognized as a pattern key"
        );
        assert_eq!(
            codes.pattern_keys[0].key,
            PatternKey::Pattern("[0-9_]$".into())
        );
    }

    #[test]
    fn dollar_constraints_block_is_parsed_and_stripped() {
        // Matches the `types.yaml` fixture: a pattern-keyed dictionary with a
        // reserved `$constraints` metadata mapping carrying object-arity
        // constraints. `$constraints` must parse (its values are numbers, not
        // type-expression strings) and must not survive as a literal property.
        let res = parse_yaml_schema(&yaml(
            "parameter:\n  \"<string>\": any\n  $constraints:\n    min-keys: 1\n    max-keys: 1",
        ));
        assert!(
            res.is_ok(),
            "`$constraints` block form should parse, got {res:?}"
        );
        let shape = match res.unwrap() {
            SchemaRoot::Single(s) => s,
            other => panic!("expected Single, got {other:?}"),
        };
        let param = inner_inline(&shape, "parameter");
        assert!(
            !param.properties.contains_key("$constraints"),
            "`$constraints` is schema metadata and must not be a literal property"
        );
    }
}
