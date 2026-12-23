//! `$schema` resolution and baseline merging.
//!
//! This module turns a raw `$schema` frontmatter value into the fully-formed
//! Draft 2020-12 JSON Schema that the validator runs against. Three input
//! shapes are recognised:
//!
//! - **Inline mapping** — interpreted as a [`SchemaRoot`] directly.
//! - **Inline sequence** — interpreted as a root-level SimplifiedSchema union.
//!   String items are file references (resolved here); mapping items are
//!   inline arms.
//! - **String scalar** — interpreted as a `biscuit-file` reference to a YAML
//!   or JSON file. A YAML target must be a recognized standalone envelope
//!   with a top-level `$schema`; a JSON target must be an object declaring
//!   Draft 2020-12 (see `classify_yaml_schema_text` and
//!   `classify_json_schema_text`). [`inspect_schema_target`] applies the same
//!   classification to bytes an editor already read.
//!
//! After resolution, a baseline schema (if configured) is merged with the
//! document schema using property-keyed deep merge — the document side wins
//! on conflict.
//!
//! Remote (`http://` / `https://`) `$schema` values are rejected up front
//! with [`SchemaError::RemoteUnsupported`].
//!
//! Schema documents compiled into the library (the runtime baseline and the
//! Content Policy schema it imports) are prepared by `prepare_embedded_schema`
//! through the same parsing and import expansion. Only the namespace source
//! differs: an embedded document's imports resolve lexically against the
//! embedded table by repository-relative virtual path, never against the disk,
//! the network, or the request's context, and record no dependency edges.
//!
//! A reference in the reserved form `Name@darkmatter:<stem>` names a type of
//! the shipped partial `darkmatter/registration/partials/<stem>.yaml` from any
//! schema, on disk or embedded, and resolves only against the shipped table.

use std::{
    collections::{BTreeSet, HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
};
// Schema sources are read through `buffers::read`; the tests write fixtures.
#[cfg(all(test, feature = "file"))]
use std::fs;

use biscuit_file::FileResolutionContext;

use crate::shipped::PreparationMode;
use example_sites::ExampleSites;
use indexmap::IndexMap;
use serde_json::{Map, Value};
use serde_yaml_ng::Value as YamlValue;

use super::{
    SchemaAdvisory, SchemaArm,
    embedded::{self, EmbeddedDocument, ShippedSources}, KeyDeclarations, SchemaOrigin, SchemaOriginKind, SchemaShape, SchemaRoot, StandaloneSchemaDocument,
    StandaloneSchemaEnvelope,
    errors::{DRAFT_2020_12_DIALECT, NotSchemaReason, SchemaError},
    simplified::{
        AlphanumericOptions, DefKey, DefNamespace, DefinitionTable, SchemaConstraintConflictKind,
        SchemaConstraintOrigin, SchemaConstraintParticipant, SchemaDeclaration, SchemaReferenceSite, SchemaSourceId, SchemaSourceMap,
        SchemaSourcePath, SchemaUnionRejection, parse_standalone_schema_document, parse_standalone_schema_document_with_mode, parse_yaml_schema,
        to_json_schema, to_json_schema_with_definitions,
        grammar::{is_suggestion_list, suggestion_list_span},
        types::{
            Constraint, DynamicKind, TemplateConstraintKind, PatternKey, PatternKeyDef, PropertyAtom, PropertyDef, SimplifiedType,
            Slot, TypeExpr,
        },
    },
};

/// The schema file that declares each default a named type imported from
/// another file supplies, keyed by the path (from the schema's root) of the
/// property the default stands in for: a property name, [`DEFAULT_FILES_ITEM`]
/// for any item of a list, a tuple position's index, or `<pattern::RE>` for a key a pattern property
/// matches (`RE` its lowered `patternProperties` expression, which excludes
/// the object's literal keys). Look a value path up with
/// [`default_file_at`]. See [`ResolvedSchema::default_files`].
pub type DefaultFiles = std::collections::BTreeMap<Vec<String>, PathBuf>;

use default_origins::Found;
pub use default_origins::{ContestedDefaults, DefaultGuard, DefaultSite, contested_default_at};

/// An expanded schema, the files its imports read, and where its defaults are
/// declared.
type Expansion = (SchemaRoot, Vec<PathBuf>, (DefaultFiles, ContestedDefaults));

/// The [`DefaultFiles`] segment standing for any item of a list. A `<…>` key
/// is always a pattern key, so no literal property is spelled this way.
pub const DEFAULT_FILES_ITEM: &str = "<item>";

/// The [`DefaultFiles`] segment of a pattern property in an object whose
/// literal keys are `literal_names`: `<pattern::RE>`, or `<string::RE>` for
/// the catch-all, which only a key no other pattern matches reaches.
fn default_files_pattern_segment(key: &PatternKey, literal_names: &[&str]) -> String {
    match crate::simplified::convert::emitted_pattern_key(key, literal_names) {
        Some(pattern) => format!("<pattern::{pattern}>"),
        None => format!("<string::{}>", crate::simplified::convert::catch_all_key_pattern(literal_names)),
    }
}

/// The file that declares the default standing in for the value at `path`
/// (one segment per mapping key or list index, from the schema's root), if
/// a named type imported from another file supplies it. At each step a
/// literal key is preferred over a pattern key, and a pattern key over the
/// catch-all, as validation applies them.
#[must_use]
pub fn default_file_at<'f>(files: &'f DefaultFiles, path: &[String]) -> Option<&'f PathBuf> {
    if let Some(file) = files.get(path) {
        return Some(file);
    }
    files
        .iter()
        .filter_map(|(key, file)| default_segments_rank(key, path).map(|rank| (rank, file)))
        .min_by(|(left, _), (right, _)| left.cmp(right))
        .map(|(_, file)| file)
}

/// How closely the [`DefaultFiles`] key stands for the value path, segment
/// by segment (lower is closer), or `None` when it does not.
fn default_segments_rank(key: &[String], path: &[String]) -> Option<Vec<u8>> {
    if key.len() != path.len() {
        return None;
    }
    key.iter().zip(path).map(|(written, step)| default_segment_rank(written, step)).collect()
}

/// How closely the [`DefaultFiles`] segment `written` stands for the value
/// step `step` (lower is closer), or `None` when it does not.
fn default_segment_rank(written: &str, step: &str) -> Option<u8> {
    let matches = |pattern: &str| fancy_regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(step).unwrap_or(false));
    if written == step {
        Some(0)
    } else if written == DEFAULT_FILES_ITEM {
        (!step.is_empty() && step.bytes().all(|byte| byte.is_ascii_digit())).then_some(0)
    } else if let Some(pattern) = written.strip_prefix("<pattern::").and_then(|rest| rest.strip_suffix('>')) {
        matches(pattern).then_some(1)
    } else if let Some(pattern) = written.strip_prefix("<string::").and_then(|rest| rest.strip_suffix('>')) {
        matches(pattern).then_some(2)
    } else {
        None
    }
}

/// The product of resolving a document's `$schema`.
///
/// `simplified` is `None` when the effective schema came from a raw JSON
/// Schema file (or from a root union arm referencing one); `json_schema`
/// is always populated.
#[derive(Debug, Clone)]
pub struct ResolvedSchema {
    pub simplified: Option<SchemaRoot>,
    /// The stored named types `simplified` reaches through
    /// [`TypeExpr::Ref`] (cyclic ones, and acyclic structured ones a value
    /// reaches, however often they are used), lowered once under
    /// `json_schema`'s root `$defs`. Empty when nothing recurses or is
    /// stored.
    pub definitions: Arc<DefinitionTable>,
    pub json_schema: Value,
    /// Where the schema came from — an inline `$schema` mapping/sequence
    /// (`Document`) or a referenced schema file (`ReferencedFile`, carrying
    /// the resolved path). Preserved so diagnostics can point
    /// `relatedInformation` at the schema source (R-5 Priority 2).
    pub origin: SchemaOrigin,

    /// Resolved paths of files pulled in by `Name@file` named-type imports
    /// (Feature B), in sorted order. Empty for schemas that use no imports.
    /// These are dependency edges: a change to an imported file's content
    /// invalidates a cached effective schema or resolved trigger payload.
    pub imports: Vec<PathBuf>,

    /// Resolved paths of `example(...)` artifact files (Feature A), in sorted
    /// order. Empty for schemas with no `example()` constraints. Like
    /// [`ResolvedSchema::imports`], these are dependency edges for cache and
    /// DMLS invalidation.
    pub examples: Vec<PathBuf>,

    /// Resolved paths of the schema FILES this `$schema` references directly:
    /// the top-level referenced file (`$schema: ./schema.yaml`) and each
    /// root-union string arm's file. Sorted, deduplicated. Empty for inline
    /// `$schema` mappings. These are dependency edges: a change to the schema
    /// file's own content must invalidate a cached effective schema.
    pub referenced_files: Vec<PathBuf>,

    /// Every location probed while selecting a schema file, named-type import,
    /// or example file, up to and including the selected one: an implicit
    /// path's authoring-folder candidate before its repository-root fallback,
    /// and each schema root a bare name tried. Sorted, deduplicated, and
    /// lexical (absent locations have no canonical form), so it overlaps the
    /// canonical dependency lists above without sharing their spelling.
    ///
    /// Unlike [`ResolvedSchema::imports`], [`ResolvedSchema::examples`], and
    /// [`ResolvedSchema::referenced_files`], entries may not exist; a nearer
    /// candidate appearing here changes what resolution selects. A recursive
    /// (`%`) reference contributes nothing: its search roots are not probes.
    pub searched: Vec<PathBuf>,

    /// Non-fatal findings discovered while resolving referenced schema files,
    /// sorted and deduplicated by semantic kind and canonical path.
    pub advisories: Vec<SchemaAdvisory>,

    /// The schema file (canonical path) declaring each default that a
    /// `Name@file` import brought in from a file other than the one
    /// [`ResolvedSchema::origin`] names, by the property path the default
    /// stands in for. Expansion inlines a named type without a trace of its
    /// file, so this is how a problem with an inserted default names the
    /// file to repair; a list's items and a pattern key's values are keyed as
    /// [`DefaultFiles`] describes, so look a value path up with
    /// [`default_file_at`]. A default the schema itself declares is absent
    /// (its file is `origin`'s), as is one in a shipped or embedded
    /// namespace, which no file holds. Where union arms declare the same
    /// path, the first arm's file is kept, and
    /// [`ResolvedSchema::contested_defaults`] says which arm's applies.
    pub default_files: DefaultFiles,

    /// The paths union arms default from different files; consult
    /// [`contested_default_at`] with the completed value before
    /// [`ResolvedSchema::default_files`].
    pub contested_defaults: ContestedDefaults,
}

/// Resolves a frontmatter `$schema` value into a JSON Schema.
///
/// `base_dir` is the directory the document lives in — file references in
/// `$schema` resolve relative to it (as opposed to `file` *property* values,
/// which resolve from the CWD).
///
/// ## Errors
///
/// Returns:
/// - [`SchemaError::RemoteUnsupported`] for `http://` / `https://` values.
/// - [`SchemaError::Unresolved`] when a file reference is malformed or the
///   resolver rejects it.
/// - [`SchemaError::NoMatch`] when a file reference matches no file.
/// - [`SchemaError::Io`] when reading the referenced file fails.
/// - [`SchemaError::NotASchemaDocument`] when the referenced file is not a
///   schema definition: a YAML document without a top-level `$schema` (a
///   `types`-only document included), a non-mapping, or a JSON file that is
///   not an object declaring its dialect.
/// - [`SchemaError::UnsupportedJsonDialect`] when a referenced JSON file
///   declares a dialect other than Draft 2020-12, and
///   [`SchemaError::InvalidJsonSchema`] when it fails that dialect's
///   meta-schema.
/// - [`SchemaError::SchemaDocument`] when a referenced file is not valid YAML
///   or JSON, is a malformed envelope, or is an untagged YAML mapping with
///   `$schema` and a key outside `$schema`, `types`, and `description`.
/// - [`SchemaError::FrontmatterShape`] for unsupported `$schema` shapes.
/// - [`SchemaError::Grammar`] / [`SchemaError::Convert`] propagated from the
///   parser and converter.
pub fn resolve_schema(
    value: &Value,
    base_dir: &Path,
    context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolve_schema_with_roots(value, base_dir, &[], context, shipped)
}

/// Same as [`resolve_schema`] but threads schema-root resolution context for
/// bare-name references (Phase 3). A bare name (`$schema: claudine.yaml`)
/// resolves against `schema_roots` nearest-first; path-qualified references
/// are untouched.
///
/// File references resolve through `request_context` derived to `base_dir`, so
/// the document base changes without recapturing repository, package, home,
/// environment, or configured roots.
pub fn resolve_schema_with_roots(
    value: &Value,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let yaml = json_to_yaml(value);
    resolve_yaml_schema_with_roots(&yaml, base_dir, schema_roots, request_context, shipped)
}

/// Same as [`resolve_schema`] but takes a YAML value directly. Used by the
/// resolver itself (referenced YAML files) and by tests.
pub fn resolve_yaml_schema(
    value: &YamlValue,
    base_dir: &Path,
    context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolve_yaml_schema_with_roots(value, base_dir, &[], context, shipped)
}

/// Same as [`resolve_yaml_schema`] but threads schema-root resolution context
/// for bare-name references (Phase 3).
pub fn resolve_yaml_schema_with_roots(
    value: &YamlValue,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolve_yaml_schema_owned_by(value, InlineOwner::Document, base_dir, schema_roots, request_context, shipped)
}

/// Who authored an inline `$schema` mapping, which decides the
/// [`DefNamespace`] its named types (and its root-union arms' named types)
/// are stored under.
#[derive(Debug, Clone, Copy)]
pub enum InlineOwner<'a> {
    /// The document being prepared.
    Document,
    /// The schema-trigger file at this path.
    Trigger(&'a Path),
}

impl InlineOwner<'_> {
    fn root(self) -> DefNamespace {
        match self {
            Self::Document => DefNamespace::InlineRoot,
            Self::Trigger(path) => DefNamespace::TriggerPayload(canonical_path(path)),
        }
    }

    fn union_arm(self, index: usize) -> DefNamespace {
        match self {
            Self::Document => DefNamespace::RootUnionArm(index),
            Self::Trigger(path) => DefNamespace::TriggerPayloadUnionArm(canonical_path(path), index),
        }
    }
}

/// [`resolve_yaml_schema_with_roots`] for an inline value authored by
/// `owner`. A string reference resolves exactly as it does for a document;
/// only the namespaces of inline named types differ.
///
/// A template (a schema holding `{{ … }}` slots, here or in anything it
/// imports or references) fails with [`SchemaError::UnresolvedSlots`] whose
/// `pending` resolves it ([`crate::slots::PendingSchema::resolve`]); every
/// function delegating here does the same.
pub fn resolve_yaml_schema_owned_by(
    value: &YamlValue,
    owner: InlineOwner<'_>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolve_authored_yaml_schema(value, owner, None, base_dir, schema_roots, request_context, shipped)
}

/// Where an inline `$schema` value was written: the whole text of the file
/// holding it, as read, and the byte range of the YAML mapping whose
/// `$schema` key holds the value (a Markdown document's frontmatter block, a
/// schema-trigger or YAML document's whole text).
///
/// Given to [`resolve_authored_yaml_schema`], it lets every `{{ … }}` slot
/// written in the value carry its byte range in that file, whatever YAML
/// carrier (plain, single- or double-quoted, literal or folded block) holds
/// the type string, and a pending template keep this text
/// ([`crate::slots::PendingSchema::authored_source`]) so a failure of one
/// of those slots can be positioned without reading the file again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredSchemaValue {
    /// The file the value is written in; `None` for in-memory text. For a
    /// trigger payload's template this is the canonical path its slots'
    /// [`Slot::origin`](crate::simplified::Slot::origin) names.
    pub file: Option<PathBuf>,
    /// The file's whole text.
    pub text: Arc<str>,
    /// The YAML mapping holding the `$schema` key, as a byte range of `text`.
    pub mapping: std::ops::Range<usize>,
}

impl AuthoredSchemaValue {
    /// `value` located in this text and checked against it, when every
    /// inline schema it holds projects: the proof that the slot spans of a
    /// parse of `value` can be moved into the file. `None` for a value with
    /// no `{{` (nothing to position) or one the text does not prove.
    fn locate(&self, value: &YamlValue) -> Option<crate::simplified::LocatedSchemaValue> {
        if !mentions_slot(value) {
            return None;
        }
        let mapping = self.text.get(self.mapping.clone())?;
        let located = crate::simplified::LocatedSchemaValue::locate(mapping, "$schema", self.mapping.start, value)?;
        let projects = |item: &YamlValue, located: Option<crate::simplified::LocatedSchemaValue>| match parse_yaml_schema(item) {
            // A definition that does not parse fails resolution on its own.
            Err(_) => true,
            Ok(mut schema) => located.is_some_and(|located| located.project(&mut schema).is_ok()),
        };
        let proven = match value {
            YamlValue::Mapping(_) => projects(value, Some(located.clone())),
            YamlValue::Sequence(items) => items
                .iter()
                .enumerate()
                .all(|(index, item)| !item.is_mapping() || projects(item, located.arm(index))),
            _ => false,
        };
        proven.then_some(located)
    }
}

/// Whether any string in `value` contains `{{`.
fn mentions_slot(value: &YamlValue) -> bool {
    match value {
        YamlValue::String(text) => text.contains("{{"),
        YamlValue::Mapping(map) => map.values().any(mentions_slot),
        YamlValue::Sequence(items) => items.iter().any(mentions_slot),
        YamlValue::Tagged(tagged) => mentions_slot(&tagged.value),
        _ => false,
    }
}

/// [`resolve_yaml_schema_owned_by`] for a value written in `authored`: each
/// slot of the inline value (and of its inline root-union arms) carries
/// its byte range in that file, and a template met here keeps `authored`
/// for positioning a failure. Without `authored`, or when the text does
/// not prove where the value is, a slot's spans stay relative to its type
/// string and the template keeps no text, so no position is claimed.
#[allow(clippy::too_many_arguments)]
pub fn resolve_authored_yaml_schema(
    value: &YamlValue,
    owner: InlineOwner<'_>,
    authored: Option<&AuthoredSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolve_authored_with_types(value, owner, None, authored, base_dir, schema_roots, request_context, shipped)
}

/// [`resolve_authored_yaml_schema`] for a trigger file `trigger`'s
/// `$schema` value beside its `types` table, `types`: an inline payload
/// names those types as its own, and no other file can reach them.
///
/// ## Errors
///
/// As [`resolve_authored_yaml_schema`], plus the parser's error for a
/// `types` value that is not a table of named types.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_trigger_payload_value(
    value: &YamlValue,
    types: Option<&YamlValue>,
    trigger: &Path,
    authored: Option<&AuthoredSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let types = types.map(parse_trigger_types).transpose()?;
    resolve_authored_with_types(
        value,
        InlineOwner::Trigger(trigger),
        types.as_ref(),
        authored,
        base_dir,
        schema_roots,
        request_context,
        shipped,
    )
}

/// Resolves the `$schema` object of the `kind: namespace-schema` file at
/// `path`, whose text is `text`, beside the file's private `types`: the one
/// global the file declares, as a document schema whose properties are the
/// namespace's members. The file is the import base and the owner of its
/// inline named types, as a trigger file is of its payload's, so no other
/// file reaches them. An empty `$schema: {}` resolves to an object with no
/// members.
///
/// Envelope admission is the caller's
/// ([`crate::parse_namespace_schema_document`]); this reads only `$schema`
/// and `types`.
///
/// ## Errors
///
/// [`SchemaError::SchemaDocument`] when `text` is not one YAML mapping with a
/// mapping `$schema`; otherwise every resolver error of the payload and its
/// imports.
pub fn resolve_namespace_payload(
    text: &str,
    path: &Path,
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let refuse = |message: String| SchemaError::SchemaDocument { path: path.to_path_buf(), message, source: None, span: None, parser_message: None };
    let root: YamlValue = serde_yaml_ng::from_str(text).map_err(|error| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: error.to_string(),
        source: None,
        span: None,
        parser_message: Some(error.to_string()),
    })?;
    let Some(payload) = root.get("$schema").filter(|value| value.is_mapping()) else {
        return Err(refuse("a namespace's `$schema` must be one mapping".into()));
    };
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    resolve_trigger_payload_value(payload, root.get("types"), path, None, base_dir, &[], request_context, shipped)
}

/// A `kind: namespace-schema` file admitted and resolved by
/// [`prepare_namespace_document`].
#[derive(Debug, Clone)]
pub struct PreparedNamespaceDocument {
    #[allow(missing_docs)]
    pub document: crate::NamespaceSchemaDocument,
    /// The namespace's value: its `$schema` object, resolved.
    pub shape: SchemaShape,
    /// The whole resolution of `$schema`, whose `definitions` the shape's
    /// references name.
    pub resolved: ResolvedSchema,
}

/// Why [`prepare_namespace_document`] or
/// [`prepare_embedded_namespace_document`] refused a namespace file.
#[derive(Debug)]
pub enum NamespaceDocumentError {
    /// The envelope, a label, or the payload or `types` grammar is invalid
    /// ([`crate::parse_namespace_schema_document`]); located by its span. A
    /// `categories:` entry, or an annotation its effective schema or local
    /// `types` carry that the list does not name, is a
    /// [`SchemaError::NamespaceCategory`] located at its own sites.
    Invalid(SchemaError),
    /// `$schema` does not resolve.
    Unresolved(SchemaError),
    /// A private `types` declaration does not resolve, though `$schema`
    /// (which does) never uses it. [`resolve_namespace_document`] leaves
    /// this unchecked.
    UnresolvedTypes(SchemaError),
    /// `$schema` resolved to something other than one object.
    NotOneObject,
}

impl std::fmt::Display for NamespaceDocumentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(error) => write!(formatter, "the namespace schema is invalid: {error}"),
            Self::Unresolved(error) => write!(formatter, "the namespace's `$schema` does not resolve: {error}"),
            Self::UnresolvedTypes(error) => write!(formatter, "the namespace's `types` do not resolve: {error}"),
            Self::NotOneObject => formatter.write_str("the namespace's `$schema` must be one object"),
        }
    }
}

/// The whole check of the `kind: namespace-schema` file at `path` (text
/// `text`): [`resolve_namespace_document`], then [`check_declared_types`],
/// so a direct check of the file (`md schema validate`, the editor) refuses
/// what a host's registration does. Reserved-name checks on the namespace
/// are the host's. `Ok(None)` when `text` does not claim
/// `kind: namespace-schema`.
///
/// ## Errors
///
/// [`NamespaceDocumentError`].
pub fn prepare_namespace_document(
    text: &str,
    path: &Path,
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<Option<PreparedNamespaceDocument>, NamespaceDocumentError> {
    let prepared = resolve_namespace_document(text, path, request_context, shipped)?;
    if prepared.as_ref().is_some_and(|prepared| prepared.document.local_types.is_some()) {
        check_declared_types(text, path, request_context, shipped).map_err(NamespaceDocumentError::UnresolvedTypes)?;
    }
    Ok(prepared)
}

/// [`prepare_namespace_document`] without its check of unused `types`
/// declarations, for a host that runs [`check_declared_types`] on every
/// kind of member itself, at a time of its own choosing.
///
/// ## Errors
///
/// [`NamespaceDocumentError`], never
/// [`UnresolvedTypes`](NamespaceDocumentError::UnresolvedTypes).
pub fn resolve_namespace_document(
    text: &str,
    path: &Path,
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<Option<PreparedNamespaceDocument>, NamespaceDocumentError> {
    let Some(document) = crate::parse_namespace_schema_document(text, path).map_err(NamespaceDocumentError::Invalid)? else {
        return Ok(None);
    };
    let own = SchemaSourceId::File(path.to_path_buf());
    let resolve = || resolve_namespace_payload(text, path, request_context, shipped);
    // With a list, the annotations are stamped and the texts resolution
    // reads are kept, so a refusal is located without reading again.
    let (resolved, reads) = if document.categories.is_some() {
        buffers::recording(|| namespace_categories::stamping(own.clone(), resolve))
    } else {
        (resolve(), Vec::new())
    };
    let resolved = resolved.map_err(NamespaceDocumentError::Unresolved)?;
    let Some(SchemaRoot::Single(shape)) = resolved.simplified.clone() else {
        return Err(NamespaceDocumentError::NotOneObject);
    };
    let prepared = PreparedNamespaceDocument { document, shape, resolved };
    let shipped_documents = shipped.documents();
    let lookup = |source: &SchemaSourceId| match source {
        SchemaSourceId::File(file) => reads
            .iter()
            .find(|(read, _)| read == file || canonical_path(read) == *file)
            .map(|(_, text)| Arc::clone(text)),
        // A `Name@<namespace>:stem` import is never recorded as a read.
        SchemaSourceId::Embedded(virtual_path) => shipped_documents
            .iter()
            .find(|document| document.path == virtual_path)
            .map(|document| Arc::from(document.text)),
        SchemaSourceId::InlineDocument => None,
    };
    finish_namespace_categories(&prepared, &namespace_categories::PreparedTexts { own, own_file: path, own_text: text, lookup: &lookup })?;
    Ok(Some(prepared))
}

/// The one category verdict of a prepared namespace, on every preparation
/// path ([`namespace_categories`]).
fn finish_namespace_categories(
    prepared: &PreparedNamespaceDocument,
    texts: &namespace_categories::PreparedTexts<'_>,
) -> Result<(), NamespaceDocumentError> {
    namespace_categories::verdict(&prepared.document, &prepared.shape, &prepared.resolved.definitions, texts)
        .map_err(NamespaceDocumentError::Invalid)
}

/// [`prepare_namespace_document`] for a namespace compiled into a binary:
/// the file at virtual path `path` (text `text`) admitted and resolved in
/// `mode`, with its imports found among `documents` and expanded with
/// `sharing`. Nothing is read from the disk. `path` need not be one of
/// `documents`, so a host can keep its namespaces from being imported.
///
/// Every `types` declaration is resolved and lowered too, including one
/// `$schema` never uses.
///
/// ## Errors
///
/// [`NamespaceDocumentError`]; text that does not claim
/// `kind: namespace-schema` is [`NamespaceDocumentError::Invalid`].
pub fn prepare_embedded_namespace_document(
    text: &str,
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    sharing: Sharing,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<PreparedNamespaceDocument, NamespaceDocumentError> {
    let document = crate::simplified::parse_namespace_schema_document_with_mode(text, path, mode)
        .map_err(NamespaceDocumentError::Invalid)?
        .ok_or_else(|| {
            NamespaceDocumentError::Invalid(SchemaError::SchemaDocument {
                path: PathBuf::from(path),
                message: "not a namespace schema (`kind: namespace-schema`)".into(),
                source: None,
                span: None,
                parser_message: None,
            })
        })?;
    let local_types = document.local_types.as_ref();
    let payload = SchemaRoot::Single(document.schema.clone());
    let own = SchemaSourceId::Embedded(path.to_string());
    let lower = || lower_embedded_schema(payload, local_types, path, documents, "", sharing, shipped, mode);
    let lowered = if document.categories.is_some() { namespace_categories::stamping(own.clone(), lower) } else { lower() };
    let (resolved, _) = lowered.map_err(NamespaceDocumentError::Unresolved)?;
    if let Some(types) = local_types {
        let root = SchemaSourcePath::root().property("types");
        let declared = SchemaRoot::Single(types.clone());
        lower_embedded_at(declared, local_types, &root, path, documents, "", sharing, shipped, mode)
            .map_err(NamespaceDocumentError::UnresolvedTypes)?;
    }
    let Some(SchemaRoot::Single(shape)) = resolved.simplified.clone() else {
        return Err(NamespaceDocumentError::NotOneObject);
    };
    let prepared = PreparedNamespaceDocument { document, shape, resolved };
    let shipped_documents = shipped.documents();
    let lookup = |source: &SchemaSourceId| match source {
        SchemaSourceId::Embedded(virtual_path) => documents
            .iter()
            .find(|document| document.path == virtual_path)
            .map(|document| document.text)
            .or_else(|| shipped_documents.iter().find(|document| document.path == virtual_path).map(|document| document.text))
            .map(Arc::from),
        _ => None,
    };
    finish_namespace_categories(
        &prepared,
        &namespace_categories::PreparedTexts { own, own_file: Path::new(path), own_text: text, lookup: &lookup },
    )?;
    Ok(prepared)
}

/// A trigger's `types` table as the named types its payload resolves with.
pub(crate) fn parse_trigger_types(types: &YamlValue) -> Result<SchemaShape, SchemaError> {
    match crate::simplified::parse_schema_table(types)? {
        SchemaDeclaration::Schema(SchemaRoot::Single(shape)) => Ok(shape),
        _ => Err(SchemaError::FrontmatterShape { message: "a trigger's `types` must be a mapping of named types".into() }),
    }
}

#[allow(clippy::too_many_arguments)]
fn resolve_authored_with_types(
    value: &YamlValue,
    owner: InlineOwner<'_>,
    local_types: Option<&SchemaShape>,
    authored: Option<&AuthoredSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let located = authored.and_then(|authored| authored.locate(value));
    let kept = located.as_ref().and(authored).map(|authored| crate::slots::pending::AuthoredText {
        value: Arc::new(match owner {
            InlineOwner::Document => authored.clone(),
            InlineOwner::Trigger(path) => AuthoredSchemaValue { file: Some(canonical_path(path)), ..authored.clone() },
        }),
        document: matches!(owner, InlineOwner::Document),
    });
    resolving_entry(
        || resolve_owned_value(value, owner, local_types, located.as_ref(), base_dir, schema_roots, request_context, shipped),
        kept,
        || {
            let value = value.clone();
            let located = located.clone();
            let local_types = local_types.cloned();
            let trigger = match owner {
                InlineOwner::Document => None,
                InlineOwner::Trigger(path) => Some(path.to_path_buf()),
            };
            let base_dir = base_dir.to_path_buf();
            let schema_roots = schema_roots.to_vec();
            let context = request_context.clone();
            Arc::new(move || {
                let owner = trigger.as_deref().map_or(InlineOwner::Document, InlineOwner::Trigger);
                resolve_owned_value(&value, owner, local_types.as_ref(), located.as_ref(), &base_dir, &schema_roots, &context, shipped)
            })
        },
    )
}

/// [`resolve_schema_with_roots`] for a document `$schema` value written in
/// `authored` ([`resolve_authored_yaml_schema`]).
pub fn resolve_authored_schema_with_roots(
    value: &Value,
    authored: Option<&AuthoredSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let yaml = json_to_yaml(value);
    resolve_authored_yaml_schema(&yaml, InlineOwner::Document, authored, base_dir, schema_roots, request_context, shipped)
}

/// Whether `result` is a failure [`presentation::in_authored_order`] reports
/// in authored order: any but a template's, which is resolved, not reported.
fn is_preparation_failure<T>(result: &Result<T, SchemaError>) -> bool {
    result.as_ref().is_err_and(|error| !matches!(error, SchemaError::UnresolvedSlots(_)))
}

thread_local! {
    /// How many [`resolving_entry`] calls are running on this thread.
    static ENTRY_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Runs the public resolution `resolve`. When it meets a template, the
/// error gains the [`crate::slots::PendingSchema`] that resolves it: the
/// texts `resolve` read and the `replay` (built only then) of the same call.
/// Any other failure is reported in authored order
/// ([`presentation::in_authored_order`]), which may run `resolve` again.
/// A call nested in another entry point, or running inside a slot-value
/// scope (a replay), is left to the outer one.
fn resolving_entry(
    resolve: impl Fn() -> Result<ResolvedSchema, SchemaError>,
    authored: Option<crate::slots::pending::AuthoredText>,
    replay: impl FnOnce() -> crate::slots::Replay,
) -> Result<ResolvedSchema, SchemaError> {
    if ENTRY_DEPTH.get() > 0 || crate::slots::active_values().is_some() {
        return resolve();
    }
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            ENTRY_DEPTH.set(ENTRY_DEPTH.get() - 1);
        }
    }
    ENTRY_DEPTH.set(ENTRY_DEPTH.get() + 1);
    let _leave = Leave;
    let mut open = buffers::current();
    let (result, sources, selections) =
        buffers::recording_with_selections(|| presentation::in_authored_order(&resolve, is_preparation_failure));
    open.insert_selections(&selections);
    match result {
        Err(SchemaError::UnresolvedSlots(mut unresolved)) => {
            unresolved.pending = Some(crate::slots::PendingSchema::new(&unresolved, open, sources, authored, replay()));
            Err(SchemaError::UnresolvedSlots(unresolved))
        }
        other => other,
    }
}

/// [`resolve_yaml_schema_owned_by`] without the template handle;
/// `local_types` are the named types an inline mapping names as its own.
#[allow(clippy::too_many_arguments)]
fn resolve_owned_value(
    value: &YamlValue,
    owner: InlineOwner<'_>,
    local_types: Option<&SchemaShape>,
    located: Option<&crate::simplified::LocatedSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let mut stack = ReferenceStack::default();
    match value {
        YamlValue::String(reference) => {
            resolve_reference_in_context(
                reference,
                Some(SchemaReferenceSite { source: owner.root().source_id(), path: SchemaSourcePath::root() }),
                base_dir,
                schema_roots,
                request_context,
                &mut stack,
                shipped,
            )
        }
        YamlValue::Mapping(_) => resolve_inline_mapping(
            value,
            owner,
            local_types,
            located,
            base_dir,
            schema_roots,
            request_context,
            shipped,
        ),
        YamlValue::Sequence(items) => {
            resolve_root_union(items, owner, local_types, located, base_dir, schema_roots, request_context, &mut stack, shipped)
        }
        other => Err(SchemaError::FrontmatterShape {
            message: format!(
                "$schema must be a mapping, sequence, or string; got {}",
                describe_yaml(other)
            ),
        }),
    }
}

/// Resolves one global catalog declaration, `value` (a single-entry
/// mapping), from schema files in `base_dir`. Its stored definitions, cyclic
/// and shared, are returned with it, as for any inline `$schema` mapping.
pub fn resolve_catalog_declaration(
    value: &YamlValue,
    base_dir: &Path,
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolve_inline_mapping(value, InlineOwner::Document, None, None, base_dir, &[], request_context, shipped)
}

/// Resolves the inline `$schema` mapping `value` authored by `owner`, with
/// `local_types` as its named types when given.
#[allow(clippy::too_many_arguments)]
fn resolve_inline_mapping(
    value: &YamlValue,
    owner: InlineOwner<'_>,
    local_types: Option<&SchemaShape>,
    located: Option<&crate::simplified::LocatedSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let mut schema = parse_yaml_schema(value)?;
    if let Some(located) = located {
        // Proven by `AuthoredSchemaValue::locate` before resolution began.
        let projected = located.project(&mut schema);
        debug_assert!(projected.is_ok(), "{projected:?}");
    }
    // Inline the definitions of any `Name@file` named-type imports
    // (Feature B) before conversion — `to_json_schema` rejects a
    // surviving import. `@this` resolves against this mapping, whose
    // namespace is its owner's.
    let mut searched = BTreeSet::new();
    let mut definitions = DefinitionTable::default();
    let source = NamespaceSource::Files {
        schema_roots: schema_roots.to_vec(),
        context: Box::new(request_context.clone()),
    };
    let mut example_sites = ExampleSites::default();
    let (mut schema, imports, (default_files, contested_defaults)) = expand_imports(
        schema,
        local_types,
        base_dir,
        owner.root(),
        &SchemaSourcePath::root(),
        source,
        Sharing::Automatic,
        &mut searched,
        &mut definitions,
        &mut example_sites,
        shipped,
    )?;
    let site = crate::slots::ExpansionSite { base_dir, schema_roots, request_context, shipped };
    let late = crate::slots::apply_active(&mut schema, &mut definitions, &site)?;
    let mut json = to_json_schema_with_definitions(&schema, &definitions)?;
    // Inline `$schema` mappings have no on-disk path, so `this` example
    // references have no target here (the acceptance driver references
    // examples from a schema *file*, resolved in `parse_yaml_referenced_file`).
    let mut examples = resolve_document_examples(
        &mut json,
        base_dir,
        None,
        schema_roots,
        request_context,
        &mut searched,
        &example_sites,
    )?;
    let mut imports = imports;
    late.merge_into(&mut imports, &mut examples, &mut searched);
    Ok(ResolvedSchema {
        simplified: Some(schema),
        definitions: Arc::new(definitions),
        json_schema: json,
        origin: SchemaOrigin::document(),
        imports,
        examples,
        referenced_files: Vec::new(),
        searched: searched.into_iter().collect(),
        advisories: Vec::new(),
        default_files,
        contested_defaults,
    })
}

/// The canonical path of the file an explicit named-type reference
/// (`Name@reference`) selects, from a schema authored in `base_dir`.
///
/// This is the resolver's own target selection, exposed so an editor can find
/// the file that defines a referenced type without a second lookup rule.
/// `this` and a reserved `darkmatter:<stem>` reference (a shipped partial)
/// name no file and return `None`.
///
/// ## Errors
///
/// The same [`SchemaError`]s named-type expansion reports for the reference:
/// [`SchemaError::Unresolved`], [`SchemaError::NoMatch`],
/// [`SchemaError::BareNameSiblingExists`], or
/// [`SchemaError::RemoteUnsupported`].
pub fn named_type_reference_path(
    reference: &str,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<Option<PathBuf>, SchemaError> {
    if reference.trim() == "this" || shipped.reserved_stem(reference).is_some() {
        return Ok(None);
    }
    named_type_file_path(reference, base_dir, schema_roots, request_context, &mut BTreeSet::new())
        .map(|path| Some(canonical_path(&path)))
}

/// A schema whose named-type references were expanded, with what expansion
/// read and the stored definitions its [`TypeExpr::Ref`]s point into.
#[derive(Debug, Clone)]
pub struct NamedTypeExpansion {
    /// The expanded schema.
    pub schema: SchemaRoot,
    /// The files the references imported, sorted.
    pub imports: Vec<PathBuf>,
    /// The stored definitions the schema reaches; empty when nothing recurses
    /// or is shared.
    pub definitions: Arc<DefinitionTable>,
    /// The declaration that wrote each example reference the expanded
    /// schema holds, for the pass that loads them.
    pub(crate) example_sites: ExampleSites,
}

/// Expands the named-type references in `schema`, as resolving it would, and
/// returns the expanded schema with the files its references import.
///
/// `defining_file` is the schema file `schema` was authored in, or `None` for
/// an inline `$schema`; it decides what `this` names and the source of every
/// reported location. The schema supplies its own named types (an editor
/// passes its current buffer), so a local reference reads nothing; an
/// explicit reference reads its target through `request_context` from
/// `base_dir`. A root union expands each inline arm with that arm's
/// properties as `this`, as the resolver does; file-reference arms are left
/// as authored.
///
/// ## Errors
///
/// [`SchemaError::UnknownNamedType`], [`SchemaError::ConstraintConflict`],
/// [`SchemaError::UnionReference`], [`SchemaError::NonDescendingCycle`],
/// [`SchemaError::ImportCycle`], and any error reading or resolving an
/// imported file.
pub fn expand_named_types(
    schema: &SchemaRoot,
    base_dir: &Path,
    defining_file: Option<&Path>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<NamedTypeExpansion, SchemaError> {
    expand_named_types_with_locals(schema, None, base_dir, defining_file, schema_roots, request_context, shipped)
}

/// Expands a declaration using a separate local type table when supplied.
/// Local definitions remain outside the exported document properties.
///
/// # Errors
///
/// The same resolution errors as [`expand_named_types`].
pub fn expand_named_types_with_locals(
    schema: &SchemaRoot,
    local_types: Option<&SchemaShape>,
    base_dir: &Path,
    defining_file: Option<&Path>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<NamedTypeExpansion, SchemaError> {
    expand_named_types_searched(
        schema, local_types, base_dir, defining_file, schema_roots, request_context, shipped, &mut BTreeSet::new(),
    )
}

/// [`expand_named_types_with_locals`], adding every location an import probed
/// to `searched`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn expand_named_types_searched(
    schema: &SchemaRoot,
    local_types: Option<&SchemaShape>,
    base_dir: &Path,
    defining_file: Option<&Path>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<NamedTypeExpansion, SchemaError> {
    let mut definitions = DefinitionTable::default();
    match schema {
        SchemaRoot::Single(_) => {
            let key = match defining_file {
                Some(path) => DefNamespace::File(canonical_path(path)),
                None => DefNamespace::InlineRoot,
            };
            let mut example_sites = ExampleSites::default();
            let (schema, imports, _) = expand_document_imports(
                schema.clone(),
                local_types,
                base_dir,
                key,
                &SchemaSourcePath::root(),
                schema_roots,
                request_context,
                searched,
                &mut definitions,
                &mut example_sites,
                shipped,
            )?;
            Ok(NamedTypeExpansion {
                schema,
                imports,
                definitions: Arc::new(definitions),
                example_sites,
            })
        }
        SchemaRoot::Union(arms) => {
            let mut imports = BTreeSet::new();
            let mut expanded = Vec::with_capacity(arms.len());
            let mut example_sites = ExampleSites::default();
            for (index, arm) in arms.iter().enumerate() {
                let SchemaArm::Inline(shape) = arm else {
                    expanded.push(arm.clone());
                    continue;
                };
                let key = match defining_file {
                    Some(path) => DefNamespace::FileRootUnionArm(canonical_path(path), index),
                    None => DefNamespace::RootUnionArm(index),
                };
                let (schema, found, _) = expand_document_imports(
                    SchemaRoot::Single(shape.clone()),
                    local_types,
                    base_dir,
                    key,
                    &SchemaSourcePath::root().union_arm(index),
                    schema_roots,
                    request_context,
                    searched,
                    &mut definitions,
                    &mut example_sites,
                    shipped,
                )?;
                imports.extend(found);
                let SchemaRoot::Single(shape) = schema else {
                    unreachable!("single root-union arm remains single")
                };
                expanded.push(SchemaArm::Inline(shape));
            }
            Ok(NamedTypeExpansion {
                schema: SchemaRoot::Union(expanded),
                imports: imports.into_iter().collect(),
                definitions: Arc::new(definitions),
                example_sites,
            })
        }
    }
}

/// Checks a standalone schema's exported declaration and every local type,
/// including definitions the export does not reach. Returns imported files
/// for editor dependency tracking without lowering helpers to document properties.
///
/// ## Errors
///
/// The same named-type resolution errors as [`expand_named_types`], and
/// [`NotSchemaReason::CallableCatalog`] for a callable catalog, whose types
/// are checked by the host's catalog reader, never expanded here.
pub fn check_standalone_named_types(
    document: &StandaloneSchemaDocument,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<Vec<PathBuf>, SchemaError> {
    // A callable catalog's helpers are private and its callables are not
    // types: it is never expanded as an import library.
    if document.envelope.is_callable_catalog() {
        return Err(SchemaError::NotASchemaDocument {
            path: document.path.clone(),
            reason: NotSchemaReason::CallableCatalog,
            site: None,
        });
    }
    let base_dir = document.path.parent().unwrap_or_else(|| Path::new("."));
    let mut imports = BTreeSet::new();
    if let Some(schema) = document.schema() {
        imports.extend(expand_named_types_with_locals(
            schema, document.local_types.as_ref(), base_dir, Some(&document.path), schema_roots, request_context,
            shipped,
        )?.imports);
    }
    if let Some(types) = &document.local_types {
        let root = SchemaSourcePath::root().property("types");
        imports.extend(expand_local_types(types, &document.path, &root, schema_roots, request_context, shipped, &mut BTreeSet::new())?);
    }
    Ok(imports.into_iter().collect())
}

/// Every named type `types` (the `types` table of the file at `path`)
/// declares, expanded as one object so a declaration no export reaches is
/// resolved too: its imports, `Name@this` references, `$extends`, spreads,
/// and union arms. `root` is the table's path in the diagnostics a failure
/// reports. Returns the files imported.
fn expand_local_types(
    types: &SchemaShape,
    path: &Path,
    root: &SchemaSourcePath,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<Vec<PathBuf>, SchemaError> {
    let (_, read, _) = expand_imports(
        SchemaRoot::Single(types.clone()),
        Some(types),
        path.parent().unwrap_or_else(|| Path::new(".")),
        DefNamespace::File(canonical_path(path)),
        root,
        NamespaceSource::Files { schema_roots: schema_roots.to_vec(), context: Box::new(request_context.clone()) },
        Sharing::Automatic,
        searched,
        &mut DefinitionTable::default(),
        &mut ExampleSites::default(),
        shipped,
    )?;
    Ok(read)
}

/// Checks every declaration in the `types` table of the schema file `text`
/// (read from `path`: a type library, a trigger, a `yaml-schema`, or a
/// namespace), whether or not anything the file exports uses it: each
/// named-type import resolves (the [`check_standalone_named_types`]
/// traversal) and each file-backed `example(...)` reference selects its
/// file. Inside [`bundle::with`] that is the bundle's boundary, so an unused
/// declaration cannot carry an unlisted, escaping, or remote reference into
/// an admitted bundle. Passive: no template is evaluated, and an example
/// file is selected, not read. Returns the files imported; a file without
/// `types`, or with a null one, checks nothing.
///
/// Runs after the member envelope ([`crate::member_envelope::admit_member`])
/// admitted the file, and judges no shape of `types` that envelope owns: a
/// null table is the absent one, as every load path of a `yaml-schema` reads
/// it, and the kinds that refuse a null table refuse it there first.
///
/// ## Errors
///
/// [`SchemaError::SchemaDocument`] when `text` is not YAML; the `types`
/// grammar's errors; every resolution error of an import or example
/// reference, such as [`SchemaError::BundleBoundary`].
pub fn check_declared_types(
    text: &str,
    path: &Path,
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<Vec<PathBuf>, SchemaError> {
    let root: YamlValue = serde_yaml_ng::from_str(text).map_err(|error| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: error.to_string(),
        source: None,
        span: None,
        parser_message: Some(error.to_string()),
    })?;
    let Some(types) = root.get("types").filter(|types| !types.is_null()) else {
        return Ok(Vec::new());
    };
    let types = parse_trigger_types(types)?;
    let mut searched = BTreeSet::new();
    // A failure names the declaration's path inside `types`, as a payload's
    // names its path inside `$schema`, so a host locates both alike.
    let imports = expand_local_types(&types, path, &SchemaSourcePath::root(), &[], request_context, shipped, &mut searched)?;
    // A declaration's own examples stay as authored through expansion (only
    // a definition inlined elsewhere is rehomed), so each is selected here.
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let source = SchemaSourceId::File(canonical_path(path));
    let mut examples = ExampleRehome {
        base_dir,
        this_file: Some(path),
        schema_roots: &[],
        request_context,
        searched: &mut searched,
        gate: None,
        sites: None,
    };
    let mut declared = types;
    let declarations = declared
        .properties
        .iter_mut()
        .map(|(name, def)| (name.clone(), def))
        .chain(declared.pattern_keys.iter_mut().map(|pattern| (pattern_key_source_name(&pattern.key), &mut pattern.def)));
    for (name, def) in declarations {
        let at = SchemaSourcePath::root().property(name);
        match def {
            PropertyDef::Single(atom) => examples.rehome(atom, Some(&SchemaReferenceSite { source: source.clone(), path: at }))?,
            PropertyDef::Union(arms) => {
                for (index, atom) in arms.iter_mut().enumerate() {
                    examples.rehome(atom, Some(&SchemaReferenceSite { source: source.clone(), path: at.union_arm(index) }))?;
                }
            }
        }
    }
    Ok(imports)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_root_union(
    items: &[YamlValue],
    owner: InlineOwner<'_>,
    local_types: Option<&SchemaShape>,
    located: Option<&crate::simplified::LocatedSchemaValue>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    if items.is_empty() {
        return Err(SchemaError::FrontmatterShape {
            message: "$schema root union must have at least one arm".into(),
        });
    }
    let mut any_of: Vec<Value> = Vec::with_capacity(items.len());
    let mut all_simplified_arms: Option<Vec<SchemaArm>> = Some(Vec::with_capacity(items.len()));
    let mut imports: BTreeSet<PathBuf> = BTreeSet::new();
    let mut arm_defaults: Vec<default_origins::RootArm> = Vec::with_capacity(items.len());
    let mut examples: BTreeSet<PathBuf> = BTreeSet::new();
    let mut referenced_files: BTreeSet<PathBuf> = BTreeSet::new();
    let mut searched: BTreeSet<PathBuf> = BTreeSet::new();
    let mut advisories: BTreeSet<SchemaAdvisory> = BTreeSet::new();
    // One table for every inline arm: each arm is its own namespace, and
    // their definitions are emitted once at the union root.
    let mut definitions = DefinitionTable::default();
    let mut root_defs = Map::new();
    // Arms whose definitions join the root after every typed key is known.
    let mut deferred_arms: Vec<usize> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        match item {
            YamlValue::Mapping(_) => {
                let mut arm_schema = parse_yaml_schema(item)?;
                if let Some(arm) = located.and_then(|located| located.arm(index)) {
                    let projected = arm.project(&mut arm_schema);
                    debug_assert!(projected.is_ok(), "{projected:?}");
                }
                // Named-type imports are inlined per arm before conversion.
                let mut example_sites = ExampleSites::default();
                // A trigger's private `types` serve every inline arm, as
                // they serve an object payload (`resolve_inline_mapping`),
                // so the arm's paths stay relative to the payload.
                let source = NamespaceSource::Files {
                    schema_roots: schema_roots.to_vec(),
                    context: Box::new(request_context.clone()),
                };
                let (mut arm_schema, arm_imports, (arm_files, arm_contested)) = expand_imports(
                    arm_schema,
                    local_types,
                    base_dir,
                    owner.union_arm(index),
                    &SchemaSourcePath::root().union_arm(index),
                    source,
                    Sharing::Automatic,
                    &mut searched,
                    &mut definitions,
                    &mut example_sites,
                    shipped,
                )?;
                imports.extend(arm_imports);
                arm_defaults.push(default_origins::RootArm { own: None, files: arm_files, contested: arm_contested });
                let site = crate::slots::ExpansionSite { base_dir, schema_roots, request_context, shipped };
                match crate::slots::apply_active_to_arm(&mut arm_schema, &mut definitions, &site) {
                    Ok(late) => {
                        imports.extend(late.imports);
                        examples.extend(late.examples);
                        searched.extend(late.searched);
                    }
                    Err(error) => {
                        let later = document_union_arm_names(&items[index + 1..], base_dir, schema_roots, request_context, stack, shipped);
                        return Err(pending_union_arm(error, &any_of, later));
                    }
                }
                let mut arm_json = to_json_schema_with_definitions(&arm_schema, &definitions)?;
                examples.extend(resolve_document_examples(
                    &mut arm_json,
                    base_dir,
                    None,
                    schema_roots,
                    request_context,
                    &mut searched,
                    &example_sites,
                )?);
                hoist_definitions(&mut arm_json, &mut root_defs);
                if let SchemaRoot::Single(shape) = &arm_schema {
                    super::simplified::convert::attach_root_union_match(
                        &mut arm_json,
                        shape,
                        &definitions,
                        &mut root_defs,
                    )?;
                }
                if let SchemaRoot::Single(shape) = &arm_schema
                    && let Some(arms) = all_simplified_arms.as_mut()
                {
                    arms.push(SchemaArm::Inline(shape.clone()));
                } else {
                    all_simplified_arms = None;
                }
                any_of.push(strip_schema_uri(arm_json));
            }
            YamlValue::String(reference) => {
                let resolved = match resolve_reference_in_context(
                    reference,
                    Some(SchemaReferenceSite { source: owner.root().source_id(), path: SchemaSourcePath::root().union_arm(index) }),
                    base_dir,
                    schema_roots,
                    request_context,
                    stack,
                    shipped,
                ) {
                    Ok(resolved) => resolved,
                    Err(error @ SchemaError::UnresolvedSlots(_)) => {
                        let later = document_union_arm_names(&items[index + 1..], base_dir, schema_roots, request_context, stack, shipped);
                        return Err(pending_union_arm(error, &any_of, later));
                    }
                    Err(error) => return Err(error),
                };
                arm_defaults.push(default_origins::RootArm {
                    own: resolved.origin.file().map(Path::to_path_buf),
                    files: resolved.default_files.clone(),
                    contested: resolved.contested_defaults.clone(),
                });
                imports.extend(resolved.imports.iter().cloned());
                examples.extend(resolved.examples.iter().cloned());
                referenced_files.extend(resolved.referenced_files.iter().cloned());
                searched.extend(resolved.searched.iter().cloned());
                advisories.extend(resolved.advisories.iter().cloned());
                // If this arm itself came from a SimplifiedSchema file, preserve
                // it in the simplified projection only when it is a single
                // shape (root unions of unions are not modelled in v1).
                let mut arm_json = resolved.json_schema;
                if join_file_arm_definitions(
                    &resolved.definitions,
                    matches!(resolved.simplified, Some(SchemaRoot::Single(_))),
                    &mut arm_json,
                    reference,
                    &mut definitions,
                    &mut root_defs,
                )? {
                    deferred_arms.push(any_of.len());
                }
                if let Some(SchemaRoot::Single(shape)) = &resolved.simplified {
                    super::simplified::convert::attach_root_union_match(
                        &mut arm_json,
                        shape,
                        &definitions,
                        &mut root_defs,
                    )?;
                }
                match (&resolved.simplified, all_simplified_arms.as_mut()) {
                    (Some(SchemaRoot::Single(shape)), Some(arms)) => {
                        arms.push(SchemaArm::Inline(shape.clone()));
                    }
                    _ => {
                        all_simplified_arms = None;
                    }
                }
                any_of.push(strip_schema_uri(arm_json));
            }
            other => {
                return Err(SchemaError::FrontmatterShape {
                    message: format!(
                        "root union arms must be a mapping or a file reference, got {}",
                        describe_yaml(other)
                    ),
                });
            }
        }
    }
    for index in deferred_arms {
        super::scope::fold_definitions(&mut root_defs, &mut any_of[index]);
    }
    let (default_files, contested_defaults) = default_origins::join_root_union(arm_defaults, &any_of, &root_defs, None);
    let mut root = Map::new();
    root.insert(
        "$schema".into(),
        Value::String(super::simplified::DRAFT_2020_12.into()),
    );
    root.insert("anyOf".into(), Value::Array(any_of));
    if !root_defs.is_empty() {
        root.insert("$defs".into(), Value::Object(root_defs));
    }

    Ok(ResolvedSchema {
        simplified: all_simplified_arms.map(SchemaRoot::Union),
        definitions: Arc::new(definitions),
        json_schema: Value::Object(root),
        origin: SchemaOrigin::document(),
        imports: imports.into_iter().collect(),
        examples: examples.into_iter().collect(),
        referenced_files: referenced_files.into_iter().collect(),
        searched: searched.into_iter().collect(),
        advisories: advisories.into_iter().collect(),
        default_files,
        contested_defaults,
    })
}

/// Moves an inline root-union arm's lowered `$defs` to the union root, where
/// its `#/$defs/…` references resolve once the arm is nested under `anyOf`.
/// Every inline arm of one union lowers against one table, so a key already
/// present names the same definition.
fn hoist_definitions(arm_json: &mut Value, root_defs: &mut Map<String, Value>) {
    let Some(Value::Object(defs)) = arm_json.as_object_mut().and_then(|arm| arm.shift_remove("$defs")) else {
        return;
    };
    for (key, body) in defs {
        root_defs.entry(key).or_insert(body);
    }
}

/// Joins the definitions of a root-union arm that names a schema file to
/// the union root, where its `#/$defs/…` references resolve once the arm is
/// nested under `anyOf`. The file was resolved on its own, so its keys were
/// allocated in a separate table.
///
/// A SimplifiedSchema single-shape arm (`typed`) folds its table into the
/// union's `definitions`, which re-keys only definitions the union does not
/// already hold, and its JSON references are renamed to match: the union's
/// table stays the one its arms lower against. Any other arm (raw JSON
/// Schema, or a file that is itself a root union) has no projection in that
/// table; it returns `true`, and its `$defs` join the root by
/// [`super::scope::fold_definitions`] after every arm is known.
///
/// ## Errors
///
/// [`SchemaError::UnresolvedReference`] or
/// [`SchemaError::UnsupportedMergeReference`] when a reference in the arm
/// would bind to a different target under the union root.
fn join_file_arm_definitions(
    arm_definitions: &DefinitionTable,
    typed: bool,
    arm_json: &mut Value,
    reference: &str,
    definitions: &mut DefinitionTable,
    root_defs: &mut Map<String, Value>,
) -> Result<bool, SchemaError> {
    super::scope::check_joined_references(arm_json, &format!("the root-union arm `{}`", reference.trim()))?;
    if arm_json.get("$defs").is_none() {
        return Ok(false);
    }
    if !typed {
        return Ok(true);
    }
    let renamed = definitions.absorb(arm_definitions);
    let Some(Value::Object(defs)) = arm_json.as_object_mut().and_then(|arm| arm.shift_remove("$defs")) else {
        unreachable!("a lowered schema's `$defs` is an object");
    };
    if !renamed.is_empty() {
        super::scope::rename_references(arm_json, &renamed);
    }
    for (key, mut body) in defs {
        if !renamed.is_empty() {
            super::scope::rename_references(&mut body, &renamed);
        }
        root_defs.entry(renamed.get(&key).cloned().unwrap_or(key)).or_insert(body);
    }
    Ok(false)
}

// ── Schema-file selection ───────────────────────────────────────────────────
//
// `$schema` values, named-type imports, and `example(...)` constraints all
// select their file through [`select_schema_file`] (`resolve/select.rs`).

// ── `$schema` file-reference delegation guard ───────────────────────────────

/// Hard cap on `$schema` file-reference delegation depth. Mirrors
/// [`MAX_IMPORT_DEPTH`] so neither cross-file mechanism can bypass the other's
/// recursion guard.
const MAX_REFERENCE_DEPTH: usize = 32;

/// Canonical paths for the `$schema` files currently being resolved.
///
/// Whole-file delegation and root-union file arms both re-enter reference
/// resolution. Keeping only open frames permits repeated non-cyclic references
/// while turning direct and transitive loops into structured errors.
#[derive(Default)]
pub(crate) struct ReferenceStack {
    frames: Vec<PathBuf>,
}

impl ReferenceStack {
    fn enter(&mut self, canonical: &Path) -> Result<(), SchemaError> {
        if self.frames.iter().any(|frame| frame == canonical) {
            return Err(SchemaError::ReferenceCycle {
                chain: self.describe(canonical),
                site: None,
            });
        }
        if self.frames.len() >= MAX_REFERENCE_DEPTH {
            return Err(SchemaError::ReferenceDepthExceeded {
                limit: MAX_REFERENCE_DEPTH,
                chain: self.describe(canonical),
                site: None,
            });
        }
        self.frames.push(canonical.to_path_buf());
        Ok(())
    }

    fn leave(&mut self) {
        self.frames.pop();
    }

    fn describe(&self, rejected: &Path) -> String {
        let mut parts: Vec<String> = self
            .frames
            .iter()
            .map(|frame| frame.display().to_string())
            .collect();
        parts.push(rejected.display().to_string());
        parts.join(" -> ")
    }
}

/// Adds this delegation hop without discarding dependency edges collected by
/// the nested schema resolution.
fn accumulate_referenced_file(nested: Vec<PathBuf>, canonical: PathBuf) -> Vec<PathBuf> {
    let mut edges: BTreeSet<PathBuf> = nested.into_iter().collect();
    edges.insert(canonical);
    edges.into_iter().collect()
}

/// Adds the locations this delegation hop probed to those the nested schema
/// resolution recorded.
fn accumulate_searched(resolved: &mut ResolvedSchema, mut searched: BTreeSet<PathBuf>) {
    searched.extend(std::mem::take(&mut resolved.searched));
    resolved.searched = searched.into_iter().collect();
}

/// Attributes diagnostics to the file that actually authored the schema.
fn attribute_origin(resolved: &mut ResolvedSchema, path: &Path) {
    if resolved.origin.kind != SchemaOriginKind::ReferencedFile {
        resolved.origin = SchemaOrigin::referenced_file(path.to_path_buf());
    }
}

/// Resolves the `$schema` file reference `reference`, written by the
/// declaration `written` when one did: a failure to select its file, a
/// selected file refused as a document schema (not a schema document, an
/// unsupported or invalid JSON Schema), and a file that closes a reference
/// cycle carry it ([`SchemaError::reference_site`]); a failure inside the
/// file it names carries that file's own, and a parse failure its own
/// position.
pub(crate) fn resolve_reference_in_context(
    reference: &str,
    written: Option<SchemaReferenceSite>,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let selection = select_schema_file(reference, base_dir, schema_roots, request_context);
    let searched: BTreeSet<PathBuf> = selection.attempted.iter().cloned().collect();
    let path = selection.into_result().map_err(|error| match &written {
        Some(site) => error.written_at(|| site.clone()),
        None => error,
    })?;

    let mut resolved = load_guarded_in_context(
        &path,
        written.as_ref(),
        schema_roots,
        request_context,
        stack,
        shipped,
    )
    .map_err(|error| match &written {
        Some(site) => error.refused_at(&path, || site.clone()),
        None => error,
    })?;
    // The schema was loaded from a file — record the resolved path so
    // diagnostics can point `relatedInformation` at the referenced source.
    attribute_origin(&mut resolved, &path);
    // The referenced file's own content is a dependency edge: editing
    // `schema.yaml`'s type must invalidate a cached effective schema.
    resolved.referenced_files =
        accumulate_referenced_file(resolved.referenced_files, canonical_path(&path));
    accumulate_searched(&mut resolved, searched);
    Ok(resolved)
}

/// Loads one schema file with a cycle/depth frame open. The request context is
/// passed through unchanged, and the frame is closed on success or failure.
/// A frame refused because `path` closes a cycle or exceeds the depth cap
/// carries `written`, the declaration that named it.
fn load_guarded_in_context(
    path: &Path,
    written: Option<&SchemaReferenceSite>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let canonical = canonical_path(path);
    stack.enter(&canonical).map_err(|mut error| {
        if let SchemaError::ReferenceCycle { site, .. } | SchemaError::ReferenceDepthExceeded { site, .. } = &mut error {
            *site = written.cloned().map(Box::new);
        }
        error
    })?;
    let loaded = load_schema_from_path_in_context(
        path,
        schema_roots,
        request_context,
        stack,
        shipped,
    )
    .map_err(|source| match source {
        SchemaError::Grammar { .. }
        | SchemaError::Convert { .. }
        | SchemaError::UnknownNamedType { .. }
        | SchemaError::NonDescendingCycle { .. }
        | SchemaError::ConstraintConflict { .. }
        | SchemaError::UnionReference { .. }
        | SchemaError::InvalidCompositionTarget { .. }
        | SchemaError::CompositionReference { .. }
        | SchemaError::ComposedMember { .. }
        | SchemaError::BundleBoundary { .. }
        | SchemaError::Aggregate { .. } => SchemaError::ReferencedSchema {
            path: canonical.clone(),
            source: Box::new(source),
        },
        other => other,
    });
    stack.leave();
    loaded
}

/// An out-of-band record of what schema resolution observed, kept even when
/// the resolution fails.
///
/// A successful [`ResolvedSchema`] carries its `referenced_files` and
/// `searched` locations, but an error carries neither. Trigger discovery
/// needs them for a failed payload too, so a repair, or the creation of a
/// missing file, refreshes the skipped trigger. Probes and reads are recorded
/// into every collection running on the calling thread; with none running,
/// nothing is recorded.
pub mod observed {
    use std::cell::RefCell;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    thread_local! {
        static FRAMES: RefCell<Vec<Observed>> = const { RefCell::new(Vec::new()) };
    }

    /// What one [`collect`] call observed.
    #[derive(Debug, Default)]
    pub struct Observed {
        /// Files read successfully, normalized like `referenced_files`.
        pub read: BTreeSet<PathBuf>,
        /// Every location probed, present or absent.
        pub searched: BTreeSet<PathBuf>,
        /// Every folder a recursive (`%`) reference searched. Any file
        /// created below one may be selected the next time, though its
        /// location is not in [`Self::searched`].
        pub search_roots: BTreeSet<PathBuf>,
        /// One entry per schema source opened from the disk, in order and
        /// normalized like [`Self::read`]; a read served by an open buffer
        /// is not an open. Test instrumentation for read-once contracts.
        #[cfg(feature = "work-counters")]
        pub opened: Vec<PathBuf>,
    }

    /// Runs `resolve`, returning its result with everything it observed.
    pub fn collect<T>(resolve: impl FnOnce() -> T) -> (T, Observed) {
        struct Pop;
        impl Drop for Pop {
            fn drop(&mut self) {
                FRAMES.with_borrow_mut(Vec::pop);
            }
        }
        FRAMES.with_borrow_mut(|frames| frames.push(Observed::default()));
        let pop = Pop;
        let result = resolve();
        let observed = FRAMES.with_borrow_mut(|frames| frames.last_mut().map(std::mem::take)).unwrap_or_default();
        drop(pop);
        (result, observed)
    }

    /// Runs `resolve` with no collection running, restoring them after, even
    /// when it panics: for a replay of work whose observations were already
    /// recorded.
    pub(super) fn isolated<T>(resolve: impl FnOnce() -> T) -> T {
        struct Restore(Vec<Observed>);
        impl Drop for Restore {
            fn drop(&mut self) {
                let outer = std::mem::take(&mut self.0);
                FRAMES.with_borrow_mut(|frames| *frames = outer);
            }
        }
        let _restore = Restore(FRAMES.with_borrow_mut(std::mem::take));
        resolve()
    }

    /// Records locations a schema-file selection probed, and the folders it
    /// searched.
    pub(super) fn record_probes(probed: &[PathBuf], search_roots: &[PathBuf]) {
        FRAMES.with_borrow_mut(|frames| {
            for frame in frames.iter_mut() {
                frame.searched.extend(probed.iter().cloned());
            }
        });
        record_search_roots(search_roots.iter().cloned());
    }

    /// Records folders a recursive reference searched.
    pub(crate) fn record_search_roots(roots: impl Iterator<Item = PathBuf>) {
        FRAMES.with_borrow_mut(|frames| {
            if frames.is_empty() {
                return;
            }
            for root in roots {
                for frame in frames.iter_mut() {
                    frame.search_roots.insert(root.clone());
                }
            }
        });
    }

    /// Records a file read successfully.
    pub(super) fn read(path: &Path) {
        FRAMES.with_borrow_mut(|frames| {
            if frames.is_empty() {
                return;
            }
            let normalized = super::canonical_path(path);
            for frame in frames.iter_mut() {
                frame.read.insert(normalized.clone());
            }
        });
    }

    /// Records a schema source opened from the disk.
    #[cfg_attr(not(feature = "work-counters"), allow(unused_variables))]
    pub(super) fn opened(path: &Path) {
        #[cfg(feature = "work-counters")]
        FRAMES.with_borrow_mut(|frames| {
            if frames.is_empty() {
                return;
            }
            let normalized = super::canonical_path(path);
            for frame in frames.iter_mut() {
                frame.opened.push(normalized.clone());
            }
        });
    }
}

/// Reads a file a `$schema` (or a delegating payload or root-union arm)
/// selected and resolves it. A `.json` file (case-insensitive) goes through
/// [`classify_json_schema_text`]; any other extension through
/// [`classify_yaml_schema_text`]. Each hop of a delegation is classified
/// again.
///
/// ## Errors
///
/// [`SchemaError::Io`] when the file cannot be read, the classifiers' typed
/// errors, and the resolver's errors for an accepted document.
fn load_schema_from_path_in_context(
    path: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let bytes = buffers::read(path).map_err(|source| SchemaError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    observed::read(path);
    let text = std::str::from_utf8(&bytes).map_err(|error| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: format!("not UTF-8 text: {error}"),
        source: None,
        span: None,
        parser_message: None,
    })?;
    if is_json_schema_path(path) {
        return parse_referenced_json_schema(path, text);
    }
    let document = classify_yaml_schema_text(path, text)?;
    match document.declaration {
        SchemaDeclaration::Schema(schema) => {
            resolve_standalone_schema(schema, document.local_types.as_ref(), path, schema_roots, request_context, stack, shipped)
        }
        SchemaDeclaration::Reference(reference) => {
            let file_dir = path.parent().unwrap_or_else(|| Path::new("."));
            resolve_reference_in_context(
                reference.file_reference().raw(),
                Some(SchemaReferenceSite { source: SchemaSourceId::File(canonical_path(path)), path: SchemaSourcePath::root() }),
                file_dir,
                schema_roots,
                request_context,
                stack,
                shipped,
            )
        }
    }
}

/// Whether a referenced schema file is read as JSON: its extension is `json`
/// in any case. Every other extension is read as YAML.
pub(crate) fn is_json_schema_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
}

/// Classifies YAML text as a `$schema` target: a recognized standalone
/// envelope with a top-level `$schema` property. Performs no I/O.
///
/// ## Errors
///
/// - [`SchemaError::SchemaDocument`] for text that is not valid YAML (a
///   duplicate key, trailing content, and a second document included), a
///   malformed envelope, or an untagged mapping with `$schema` and a key
///   the informal envelope does not admit
///   ([`StandaloneSchemaEnvelope::admits_top_level_key`]) (with a migration note when
///   `$schema` is a `json-schema.org` URI, the raw JSON Schema form).
/// - [`SchemaError::NotASchemaDocument`] with
///   [`NotSchemaReason::TypesOnly`] for a `types`-only tagged document,
///   [`NotSchemaReason::TriggerEnvelope`] for a file claiming the
///   `kind: schema-trigger` envelope, [`NotSchemaReason::NotAMapping`] for a
///   non-mapping, and [`NotSchemaReason::NoSchemaProperty`] for any other
///   mapping. Its `site` is unset; the caller that named the file fills it.
pub(crate) fn classify_yaml_schema_text(path: &Path, text: &str) -> Result<StandaloneSchemaDocument, SchemaError> {
    let not_schema = |reason| SchemaError::NotASchemaDocument {
        path: path.to_path_buf(),
        reason,
        site: None,
    };
    if let Some(document) = parse_referenced_schema_document(text, path)? {
        return if document.exports_schema {
            Ok(document)
        } else {
            Err(not_schema(NotSchemaReason::TypesOnly))
        };
    }
    if claims_trigger_envelope(text) {
        return Err(not_schema(NotSchemaReason::TriggerEnvelope));
    }
    // The standalone parser already rejected text that is not YAML, so this
    // second load only explains why no envelope claimed the document.
    let Ok(YamlValue::Mapping(map)) = crate::numeric::load_admitted_yaml(text) else {
        return Err(not_schema(NotSchemaReason::NotAMapping));
    };
    let Some(schema) = map.get("$schema") else {
        return Err(not_schema(NotSchemaReason::NoSchemaProperty));
    };
    if map.get("kind").and_then(YamlValue::as_str) == Some("schema") {
        return Err(not_schema(NotSchemaReason::NoSchemaProperty));
    }
    let unsupported: Vec<String> = map
        .keys()
        .filter(|key| {
            !key.as_str()
                .is_some_and(|key| StandaloneSchemaEnvelope::Pure.admits_top_level_key(key))
        })
        .map(|key| key.as_str().map_or_else(|| format!("{key:?}"), str::to_string))
        .collect();
    let mut message = format!("unsupported top-level key(s): {}", unsupported.join(", "));
    if schema.as_str().is_some_and(is_json_schema_dialect_uri) {
        message.push_str(&format!(
            "; raw JSON Schema in YAML is not a `$schema` target; write it as a `.json` file declaring \
             `{DRAFT_2020_12_DIALECT}`"
        ));
    }
    Err(SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message,
        source: None,
        span: None,
        parser_message: None,
    })
}

/// [`parse_standalone_schema_document`] for a file named as a `$schema`
/// target or a `Name@file` import source, where a `kind: yaml-schema`
/// document is refused as selected by `kind`
/// ([`NotSchemaReason::SelectedByKind`]), a `kind: namespace-schema`
/// document as a catalog input ([`NotSchemaReason::NamespaceCatalog`]), and a
/// `kind: expression-schema` or `kind: mutation-schema` document as a
/// callable catalog ([`NotSchemaReason::CallableCatalog`]), whether or not
/// its envelope is well formed: naming it is the mistake to report. Every
/// disk, embedded, and bundle read of a referenced file goes through here. Hosts reading a
/// referenced file themselves (an editor's import catalog) use this too.
///
/// ## Errors
///
/// As [`parse_standalone_schema_document`], plus
/// [`SchemaError::NotASchemaDocument`] with
/// [`NotSchemaReason::SelectedByKind`], [`NotSchemaReason::NamespaceCatalog`],
/// or [`NotSchemaReason::CallableCatalog`].
pub fn parse_referenced_schema_document(
    text: &str,
    path: &Path,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    parse_referenced_schema_document_with_mode(text, path, PreparationMode::Runtime)
}

/// [`parse_referenced_schema_document`] admitted against the envelope
/// definitions `mode` prepares with.
///
/// ## Errors
///
/// As [`parse_referenced_schema_document`].
pub fn parse_referenced_schema_document_with_mode(
    text: &str,
    path: &Path,
    mode: PreparationMode<'_>,
) -> Result<Option<StandaloneSchemaDocument>, SchemaError> {
    let refused = |envelope| {
        let reason = match envelope {
            StandaloneSchemaEnvelope::YamlSchema => NotSchemaReason::SelectedByKind,
            StandaloneSchemaEnvelope::NamespaceSchema => NotSchemaReason::NamespaceCatalog,
            StandaloneSchemaEnvelope::ExpressionSchema | StandaloneSchemaEnvelope::MutationSchema => {
                NotSchemaReason::CallableCatalog
            }
            StandaloneSchemaEnvelope::Pure | StandaloneSchemaEnvelope::Tagged => return None,
        };
        Some(SchemaError::NotASchemaDocument { path: path.to_path_buf(), reason, site: None })
    };
    match crate::simplified::parse_standalone_schema_document_with_mode(text, path, mode) {
        Ok(Some(document)) => refused(document.envelope).map_or(Ok(Some(document)), Err),
        Err(error) => Err(crate::simplified::standalone::claimed_envelope(text).and_then(refused).unwrap_or(error)),
        other => other,
    }
}

/// Whether `text` names the trigger envelope in its top-level `kind`
/// ([`crate::triggers::claims_trigger_envelope`]): such a file is refused
/// for its kind ([`NotSchemaReason::TriggerEnvelope`]), whether or not its
/// envelope is well formed. A `kind` that is null or not a string claims
/// nothing here.
fn claims_trigger_envelope(text: &str) -> bool {
    crate::triggers::claims_trigger_envelope(text)
}

/// Whether `value` is a `json-schema.org` dialect URI.
fn is_json_schema_dialect_uri(value: &str) -> bool {
    let value = value.trim();
    ["https://json-schema.org/", "http://json-schema.org/"]
        .iter()
        .any(|prefix| value.starts_with(prefix))
}

/// A schema document whose text the JSON parser refused, quoting it.
fn json_syntax_error(path: &Path, parser: String) -> SchemaError {
    SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: format!("invalid JSON: {parser}"),
        source: None,
        span: None,
        parser_message: Some(parser),
    }
}

/// Classifies JSON text as a `$schema` target: one strict JSON object whose
/// `$schema` is exactly [`DRAFT_2020_12_DIALECT`] and which satisfies that
/// dialect's meta-schema (checked offline). Performs no I/O.
///
/// ## Errors
///
/// In order of the checks:
/// - [`SchemaError::SchemaDocument`], naming the line and column, when the
///   text is not one strict JSON value (invalid syntax, JSON5 comments or
///   trailing commas, trailing content, a duplicate key, a number that
///   cannot be admitted).
/// - [`SchemaError::NotASchemaDocument`] with [`NotSchemaReason::NotAMapping`]
///   for a non-object root, and [`NotSchemaReason::JsonMissingDialect`] when
///   `$schema` is absent or not a string.
/// - [`SchemaError::UnsupportedJsonDialect`] for any other string, the empty
///   string and a trailing `#` included.
/// - [`SchemaError::InvalidJsonSchema`] when the meta-schema rejects it.
pub(crate) fn classify_json_schema_text(path: &Path, text: &str) -> Result<Value, SchemaError> {
    let document_error = |message: String| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message,
        source: None,
        span: None,
        parser_message: None,
    };
    if let Some(parser) = crate::coercion::content_parser_message(crate::coercion::ContentFormat::Json, text) {
        return Err(json_syntax_error(path, parser));
    }
    let value: Value = serde_json::from_str(text).map_err(|error| json_syntax_error(path, error.to_string()))?;
    crate::numeric::admit_json_text_numbers(text).map_err(|error| document_error(error.to_string()))?;
    let not_schema = |reason| SchemaError::NotASchemaDocument {
        path: path.to_path_buf(),
        reason,
        site: None,
    };
    let Some(object) = value.as_object() else {
        return Err(not_schema(NotSchemaReason::NotAMapping));
    };
    let Some(Value::String(declared)) = object.get("$schema") else {
        return Err(not_schema(NotSchemaReason::JsonMissingDialect));
    };
    if declared != DRAFT_2020_12_DIALECT {
        return Err(SchemaError::UnsupportedJsonDialect {
            path: path.to_path_buf(),
            declared: declared.clone(),
            site: None,
        });
    }
    if let Err(error) = jsonschema::draft202012::meta::validate(&value) {
        return Err(SchemaError::invalid_json_schema(path, error.instance_path().to_string(), &error.to_string()));
    }
    Ok(value)
}

/// A referenced `.json` schema file accepted by
/// [`classify_json_schema_text`], as a resolved raw JSON Schema.
fn parse_referenced_json_schema(path: &Path, text: &str) -> Result<ResolvedSchema, SchemaError> {
    Ok(ResolvedSchema {
        simplified: None,
        definitions: Arc::default(),
        json_schema: classify_json_schema_text(path, text)?,
        origin: SchemaOrigin::document(),
        imports: Vec::new(),
        examples: Vec::new(),
        referenced_files: Vec::new(),
        searched: Vec::new(),
        advisories: Vec::new(),
        default_files: DefaultFiles::new(),
        contested_defaults: ContestedDefaults::new(),
    })
}

fn resolve_standalone_schema(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    path: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let file_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let key = DefNamespace::File(canonical_path(path));
    match schema {
        SchemaRoot::Single(_) => {
            let mut searched = BTreeSet::new();
            let mut definitions = DefinitionTable::default();
            let mut example_sites = ExampleSites::default();
            let (mut schema, imports, (default_files, contested_defaults)) = expand_document_imports(
                schema,
                local_types,
                file_dir,
                key,
                &SchemaSourcePath::root(),
                schema_roots,
                request_context,
                &mut searched,
                &mut definitions,
                &mut example_sites,
                shipped,
            )?;
            let site = crate::slots::ExpansionSite { base_dir: file_dir, schema_roots, request_context, shipped };
            let late = crate::slots::apply_active(&mut schema, &mut definitions, &site)?;
            let mut json_schema = to_json_schema_with_definitions(&schema, &definitions)?;
            let mut examples = resolve_document_examples(
                &mut json_schema,
                file_dir,
                Some(path),
                schema_roots,
                request_context,
                &mut searched,
                &example_sites,
            )?;
            let mut imports = imports;
            late.merge_into(&mut imports, &mut examples, &mut searched);
            Ok(ResolvedSchema {
                simplified: Some(schema),
                definitions: Arc::new(definitions),
                json_schema,
                origin: SchemaOrigin::document(),
                imports,
                examples,
                referenced_files: Vec::new(),
                searched: searched.into_iter().collect(),
                advisories: Vec::new(),
                default_files,
                contested_defaults,
            })
        }
        SchemaRoot::Union(arms) => {
            resolve_standalone_root_union(
                arms,
                local_types,
                file_dir,
                path,
                schema_roots,
                request_context,
                stack,
                shipped,
            )
        }
    }
}

/// Prepares the embedded schema document registered at `path`: parses it,
/// expands its imports against `documents` alone, and lowers it.
///
/// Embedded documents are immutable build inputs, so the result records no
/// dependency edges and nothing is read from the disk or the network.
///
/// ## Errors
///
/// The resolver's typed errors. Failures specific to an embedded source are
/// [`SchemaError::SchemaDocument`], naming the importing virtual document: an
/// unregistered `path` or import target, an import that is not a relative
/// virtual path inside the repository root, a whole-file reference, a root
/// union with an arm that names a schema file, or an `example(...)`
/// constraint (which would name a file on disk). A root union of inline arms
/// is prepared like any other schema.
pub fn prepare_embedded_schema(
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    prepare_embedded_schema_in(path, documents, "", shipped).map(|(resolved, _)| resolved)
}

/// [`prepare_embedded_schema`] with every import confined to `{bundle}/`
/// (no confinement when `bundle` is empty), alongside the virtual paths of
/// every document it read (`path` and its transitive imports).
pub fn prepare_embedded_schema_in(
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    shipped: ShippedSources,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    prepare_embedded_schema_with_mode(path, documents, bundle, shipped, PreparationMode::Runtime)
}

/// [`prepare_embedded_schema_in`] in `mode`.
/// The same preparation in `mode`: [`PreparationMode::Uncached`] admits
/// against a generation's freshly prepared envelope definitions and consults
/// no shipped artifact or named-type memo, for the shipped-artifact
/// generators.
pub fn prepare_embedded_schema_with_mode(
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    let unsupported = |message: &str| SchemaError::SchemaDocument {
        path: PathBuf::from(path),
        message: message.to_string(),
        source: None,
        span: None,
        parser_message: None,
    };
    let document = embedded::find(documents, path)
        .ok_or_else(|| unsupported("not a registered embedded schema document"))?;
    let Some(standalone) = parse_referenced_schema_document_with_mode(document.text, Path::new(path), mode)? else {
        return Err(SchemaError::NotASchemaDocument {
            path: PathBuf::from(path),
            reason: NotSchemaReason::NoSchemaProperty,
            site: None,
        });
    };
    let schema = match standalone.declaration {
        // A root union is lowered arm by arm; an arm naming a schema file
        // would need a file lookup, which an embedded source never does.
        SchemaDeclaration::Schema(SchemaRoot::Union(arms))
            if arms.iter().any(|arm| matches!(arm, SchemaArm::FileRef(_))) =>
        {
            return Err(unsupported("an embedded schema's root union cannot name a schema file"));
        }
        SchemaDeclaration::Schema(schema) => schema,
        SchemaDeclaration::Reference(_) => {
            return Err(unsupported("an embedded schema cannot be a whole-file reference"));
        }
    };
    lower_embedded_schema(schema, standalone.local_types.as_ref(), path, documents, bundle, Sharing::Automatic, shipped, mode)
}

/// Prepares the exported `$schema` of the embedded `kind: yaml-schema`
/// document `path`: the contract a document of its claimed kind must meet.
/// Its imports resolve among `documents`. This is how a host prepares a YAML
/// document kind's definition (a `yaml-schema` is never a `$schema` target,
/// so [`prepare_embedded_schema`] refuses it); the claimed kinds are then
/// read from the result with [`crate::claimed_values`].
///
/// ## Errors
///
/// [`SchemaError::NotASchemaDocument`] when `path` is not a `yaml-schema`
/// ([`NotSchemaReason::NoSchemaProperty`]); otherwise as
/// [`prepare_embedded_schema`], including the envelope's admission against
/// `yaml-schema.yaml`.
pub fn prepare_embedded_yaml_schema(
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    prepare_embedded_yaml_schema_with_mode(path, documents, shipped, PreparationMode::Runtime)
}

/// [`prepare_embedded_yaml_schema`] in `mode`.
/// The same preparation in `mode`: [`PreparationMode::Uncached`] admits
/// against a generation's freshly prepared envelope definitions and consults
/// no shipped artifact or named-type memo, for the shipped-artifact
/// generators.
pub fn prepare_embedded_yaml_schema_with_mode(
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<ResolvedSchema, SchemaError> {
    let refused = || SchemaError::NotASchemaDocument {
        path: PathBuf::from(path),
        reason: NotSchemaReason::NoSchemaProperty,
        site: None,
    };
    let document = embedded::find(documents, path).ok_or_else(|| SchemaError::SchemaDocument {
        path: PathBuf::from(path),
        message: "not a registered embedded schema document".into(),
        source: None,
        span: None,
        parser_message: None,
    })?;
    let standalone = parse_standalone_schema_document_with_mode(document.text, Path::new(path), mode)?
        .filter(|standalone| standalone.envelope == StandaloneSchemaEnvelope::YamlSchema)
        .ok_or_else(refused)?;
    let SchemaDeclaration::Schema(schema) = standalone.declaration else {
        return Err(SchemaError::SchemaDocument {
            path: PathBuf::from(path),
            message: "an embedded definition cannot be a whole-file reference".into(),
            source: None,
            span: None,
            parser_message: None,
        });
    };
    lower_embedded_schema(schema, standalone.local_types.as_ref(), path, documents, "", Sharing::Automatic, shipped, mode)
        .map(|(resolved, _)| resolved)
}

/// Prepares the exported `$schema` of the `kind: yaml-schema` document at
/// `path`, whose text is `text` (a host may supply unsaved editor text): the
/// contract a document of its claimed kind must meet. It is
/// [`prepare_embedded_yaml_schema`] for a definition on disk: `Name@file`
/// imports and file arms resolve from `path`'s folder in `request_context`,
/// and bare names against `schema_roots`. The claimed kinds are then read
/// from the result with [`crate::claimed_values`].
///
/// The result's `referenced_files` include `path` itself, so a host caching
/// the preparation invalidates it when the definition changes.
///
/// ## Errors
///
/// [`SchemaError::NotASchemaDocument`] when `text` is not a `yaml-schema`
/// ([`NotSchemaReason::NoSchemaProperty`]); the envelope's admission against
/// `yaml-schema.yaml`; and every resolver error of its export and imports.
pub fn prepare_yaml_schema_text(
    path: &Path,
    text: &str,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let standalone = parse_standalone_schema_document(text, path)?.ok_or_else(|| SchemaError::NotASchemaDocument {
        path: path.to_path_buf(),
        reason: NotSchemaReason::NoSchemaProperty,
        site: None,
    })?;
    prepare_standalone_yaml_schema(standalone, schema_roots, request_context, shipped)
}

/// [`prepare_yaml_schema_text`] for an already parsed `kind: yaml-schema`
/// document, resolved from its own [`path`](StandaloneSchemaDocument::path).
/// A host that judged the file against a definition it selected parses it
/// with [`crate::parse_selected_standalone_schema_document`] and prepares it
/// here, so the compiled `yaml-schema.yaml` never judges its shape again;
/// what it imports is still admitted against the compiled definitions.
///
/// ## Errors
///
/// [`SchemaError::NotASchemaDocument`] when `document` is not a
/// `yaml-schema` ([`NotSchemaReason::NoSchemaProperty`]); every resolver
/// error of its export and imports.
///
/// A template fails with [`SchemaError::UnresolvedSlots`] whose `pending`
/// resolves it, as for [`resolve_yaml_schema_owned_by`].
pub fn prepare_standalone_yaml_schema(
    document: StandaloneSchemaDocument,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    resolving_entry(
        || prepare_standalone_document(&document, schema_roots, request_context, shipped),
        None,
        || {
            let document = document.clone();
            let schema_roots = schema_roots.to_vec();
            let context = request_context.clone();
            Arc::new(move || prepare_standalone_document(&document, &schema_roots, &context, shipped))
        },
    )
}

/// [`prepare_standalone_yaml_schema`] without the template handle.
fn prepare_standalone_document(
    document: &StandaloneSchemaDocument,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let StandaloneSchemaDocument { path, envelope, declaration, local_types, .. } = document;
    let path = path.as_path();
    if *envelope != StandaloneSchemaEnvelope::YamlSchema {
        return Err(SchemaError::NotASchemaDocument { path: path.to_path_buf(), reason: NotSchemaReason::NoSchemaProperty, site: None });
    }
    let canonical = canonical_path(path);
    let mut stack = ReferenceStack::default();
    stack.enter(&canonical)?;
    let resolved = match declaration {
        SchemaDeclaration::Schema(schema) => resolve_standalone_schema(
            schema.clone(),
            local_types.as_ref(),
            path,
            schema_roots,
            request_context,
            &mut stack,
            shipped,
        ),
        SchemaDeclaration::Reference(reference) => resolve_reference_in_context(
            reference.file_reference().raw(),
            Some(SchemaReferenceSite { source: SchemaSourceId::File(canonical.clone()), path: SchemaSourcePath::root() }),
            path.parent().unwrap_or_else(|| Path::new(".")),
            schema_roots,
            request_context,
            &mut stack,
            shipped,
        ),
    };
    stack.leave();
    let mut resolved = resolved?;
    attribute_origin(&mut resolved, path);
    resolved.referenced_files = accumulate_referenced_file(resolved.referenced_files, canonical);
    Ok(resolved)
}

/// Lowers the parsed export of the embedded definition `path` (a schema or
/// `yaml-schema` document already parsed by the caller) with its imports
/// resolved among `documents`. The library's envelope definitions are
/// prepared this way, before admission exists.
pub(crate) fn lower_embedded_definition(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    lower_embedded_schema(schema, local_types, path, documents, "", Sharing::Automatic, shipped, PreparationMode::Runtime)
        .map(|(resolved, _)| resolved)
}

/// Prepares an inline `$schema` mapping authored in the embedded document
/// `importer`: its imports resolve against `documents` inside `{bundle}/`,
/// and `@this` names the mapping's own entries.
///
/// ## Errors
///
/// As [`prepare_embedded_schema_in`]; a mapping that is not a single object
/// schema is a [`SchemaError::SchemaDocument`] naming `importer`.
pub fn prepare_embedded_inline_schema(
    value: &YamlValue,
    importer: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    shipped: ShippedSources,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    prepare_embedded_inline_schema_with_mode(value, importer, documents, bundle, shipped, PreparationMode::Runtime)
}

/// [`prepare_embedded_inline_schema`] in `mode`.
/// The same preparation in `mode`: [`PreparationMode::Uncached`] admits
/// against a generation's freshly prepared envelope definitions and consults
/// no shipped artifact or named-type memo, for the shipped-artifact
/// generators.
pub fn prepare_embedded_inline_schema_with_mode(
    value: &YamlValue,
    importer: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    prepare_embedded_inline_with_types(value, None, importer, documents, bundle, shipped, mode)
}

/// [`prepare_embedded_inline_schema_with_mode`] with `local_types` as the
/// mapping's named types: an embedded trigger's `types` table.
pub(crate) fn prepare_embedded_inline_with_types(
    value: &YamlValue,
    local_types: Option<&SchemaShape>,
    importer: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    let schema = parse_yaml_schema(value)?;
    if matches!(schema, SchemaRoot::Union(_)) {
        return Err(SchemaError::SchemaDocument {
            path: PathBuf::from(importer),
            message: "an embedded inline schema cannot be a root union".into(),
            source: None,
            span: None,
            parser_message: None,
        });
    }
    lower_embedded_schema(schema, local_types, importer, documents, bundle, Sharing::Automatic, shipped, mode)
}

/// [`prepare_embedded_inline_schema`] for one global catalog declaration,
/// expanded with `sharing`: [`Sharing::Automatic`] for the catalog itself,
/// [`Sharing::Off`] for a definition-free projection of it.
pub fn prepare_embedded_catalog_declaration(
    value: &YamlValue,
    importer: &str,
    documents: &[EmbeddedDocument<'_>],
    sharing: Sharing,
    shipped: ShippedSources,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    prepare_embedded_catalog_declaration_with_mode(value, importer, documents, sharing, shipped, PreparationMode::Runtime)
}

/// [`prepare_embedded_catalog_declaration`] in `mode`.
/// The same preparation in `mode`: [`PreparationMode::Uncached`] admits
/// against a generation's freshly prepared envelope definitions and consults
/// no shipped artifact or named-type memo, for the shipped-artifact
/// generators.
pub fn prepare_embedded_catalog_declaration_with_mode(
    value: &YamlValue,
    importer: &str,
    documents: &[EmbeddedDocument<'_>],
    sharing: Sharing,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    let schema = parse_yaml_schema(value)?;
    if matches!(schema, SchemaRoot::Union(_)) {
        return Err(SchemaError::SchemaDocument {
            path: PathBuf::from(importer),
            message: "an embedded inline schema cannot be a root union".into(),
            source: None,
            span: None,
            parser_message: None,
        });
    }
    lower_embedded_schema(schema, None, importer, documents, "", sharing, shipped, mode)
}

/// Expands a single-object embedded schema authored at `path` and lowers it,
/// alongside the virtual paths of `path` and every document it imported. A
/// failure is reported in authored order ([`presentation::in_authored_order`]).
#[allow(clippy::too_many_arguments)]
fn lower_embedded_schema(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    sharing: Sharing,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    let root = if local_types.is_some() { SchemaSourcePath::root().property("$schema") } else { SchemaSourcePath::root() };
    lower_embedded_at(schema, local_types, &root, path, documents, bundle, sharing, shipped, mode)
}

/// [`lower_embedded_schema`] for a declaration authored at `root` in the
/// document at `path`.
#[allow(clippy::too_many_arguments)]
fn lower_embedded_at(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    root: &SchemaSourcePath,
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    sharing: Sharing,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    let lower = |schema| lower_embedded_schema_once(schema, local_types, root, path, documents, bundle, sharing, shipped, mode);
    // Without an import nothing is stored, so there is nothing to replay
    // and the schema is not copied for one.
    if !schema_has_imports(&schema) {
        return lower(schema);
    }
    presentation::in_authored_order(|| lower(schema.clone()), is_preparation_failure)
}

/// [`lower_embedded_at`] without the authored-order replay.
#[allow(clippy::too_many_arguments)]
fn lower_embedded_schema_once(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    root: &SchemaSourcePath,
    path: &str,
    documents: &[EmbeddedDocument<'_>],
    bundle: &str,
    sharing: Sharing,
    shipped: ShippedSources,
    mode: PreparationMode<'_>,
) -> Result<(ResolvedSchema, Vec<PathBuf>), SchemaError> {
    let mut definitions = DefinitionTable::default();
    let (schema, mut reads, _) = expand_imports(
        schema,
        local_types,
        Path::new(""),
        DefNamespace::Embedded(path.to_string()),
        root,
        NamespaceSource::Embedded { documents, bundle, mode },
        sharing,
        // Embedded imports resolve lexically in the table and probe no disk.
        &mut BTreeSet::new(),
        &mut definitions,
        &mut ExampleSites::default(),
        shipped,
    )?;
    // An embedded schema is a build input: nothing could resolve a slot in
    // it, as nothing could read an `example(...)` file.
    if crate::slots::has_dynamic(&schema, &definitions) {
        return Err(SchemaError::SchemaDocument {
            path: PathBuf::from(path),
            message: "an embedded schema cannot contain `{{ … }}` slots".into(),
            source: None,
            span: None,
            parser_message: None,
        });
    }
    let json_schema = to_json_schema_with_definitions(&schema, &definitions)?;
    if contains_example_annotation(&json_schema) {
        return Err(SchemaError::SchemaDocument {
            path: PathBuf::from(path),
            message: "an embedded schema cannot reference `example(...)` artifacts".into(),
            source: None,
            span: None,
            parser_message: None,
        });
    }
    reads.push(PathBuf::from(path));
    let resolved = ResolvedSchema {
        simplified: Some(schema),
        definitions: Arc::new(definitions),
        json_schema,
        origin: SchemaOrigin::document(),
        imports: Vec::new(),
        examples: Vec::new(),
        referenced_files: Vec::new(),
        searched: Vec::new(),
        advisories: Vec::new(),
        default_files: DefaultFiles::new(),
        contested_defaults: ContestedDefaults::new(),
    };
    Ok((resolved, reads))
}

/// Whether a lowered schema carries an unresolved `example(...)` reference.
fn contains_example_annotation(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.contains_key("x-darkmatter-example") || map.values().any(contains_example_annotation)
        }
        Value::Array(items) => items.iter().any(contains_example_annotation),
        _ => false,
    }
}

/// The template error one arm of a root union met, marked as that arm's,
/// with the top-level properties every arm of the union declares: the
/// arms already lowered (`lowered`), the pending arm itself, and the arms
/// after it (`later`). Exactly what the resolved union's arms declare, so a
/// host layering the pending union discards what the resolved one would.
fn pending_union_arm(error: SchemaError, lowered: &[Value], later: Vec<Vec<String>>) -> SchemaError {
    let SchemaError::UnresolvedSlots(mut unresolved) = error else {
        return error;
    };
    if let Some(template) = unresolved.template.as_mut() {
        let arms = lowered
            .iter()
            .map(json_property_names)
            .chain(std::iter::once(template.single_object_names()))
            .chain(later);
        template.mark_union_arm(every_arm_declares(arms));
    }
    SchemaError::UnresolvedSlots(unresolved)
}

/// The names every one of `arms` declares, in the first arm's order.
fn every_arm_declares(arms: impl IntoIterator<Item = Vec<String>>) -> Vec<String> {
    let mut arms = arms.into_iter();
    let first = arms.next().unwrap_or_default();
    arms.fold(first, |kept, arm| kept.into_iter().filter(|name| arm.contains(name)).collect())
}

/// The top-level `properties` a lowered arm declares (none for an arm that
/// is itself a union).
fn json_property_names(arm: &Value) -> Vec<String> {
    arm.get("properties").and_then(Value::as_object).map(|properties| properties.keys().cloned().collect()).unwrap_or_default()
}

/// The top-level properties a referenced root-union arm declares as it
/// resolves; a template's are read from it unevaluated. An arm that fails to
/// resolve declares nothing.
fn reference_arm_names(
    reference: &str,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Vec<String> {
    match resolve_reference_in_context(reference, None, base_dir, schema_roots, request_context, stack, shipped) {
        Ok(resolved) => json_property_names(&resolved.json_schema),
        Err(SchemaError::UnresolvedSlots(unresolved)) => {
            unresolved.template.as_ref().map(crate::slots::Template::single_object_names).unwrap_or_default()
        }
        Err(_) => Vec::new(),
    }
}

/// The top-level properties each of a document root union's `arms`
/// declares, an inline arm's as written (import expansion never adds a
/// top-level property).
fn document_union_arm_names(
    arms: &[YamlValue],
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Vec<Vec<String>> {
    arms.iter()
        .map(|arm| match arm {
            YamlValue::Mapping(_) => match parse_yaml_schema(arm) {
                Ok(SchemaRoot::Single(shape)) => shape.properties.keys().cloned().collect(),
                _ => Vec::new(),
            },
            YamlValue::String(reference) => {
                reference_arm_names(reference, base_dir, schema_roots, request_context, stack, shipped)
            }
            _ => Vec::new(),
        })
        .collect()
}

/// [`document_union_arm_names`] for a standalone schema's root-union arms.
fn standalone_union_arm_names(
    arms: &[SchemaArm],
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Vec<Vec<String>> {
    arms.iter()
        .map(|arm| match arm {
            SchemaArm::Inline(shape) => shape.properties.keys().cloned().collect(),
            SchemaArm::FileRef(reference) => {
                reference_arm_names(reference, base_dir, schema_roots, request_context, stack, shipped)
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_standalone_root_union(
    arms: Vec<SchemaArm>,
    local_types: Option<&SchemaShape>,
    base_dir: &Path,
    path: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    stack: &mut ReferenceStack,
    shipped: ShippedSources,
) -> Result<ResolvedSchema, SchemaError> {
    let mut any_of = Vec::with_capacity(arms.len());
    let mut simplified_arms = Vec::with_capacity(arms.len());
    let mut arm_defaults: Vec<default_origins::RootArm> = Vec::with_capacity(arms.len());
    let mut all_simplified = true;
    let mut imports = BTreeSet::new();
    let mut examples = BTreeSet::new();
    let mut referenced_files = BTreeSet::new();
    let mut searched = BTreeSet::new();
    let mut advisories = BTreeSet::new();
    let mut definitions = DefinitionTable::default();
    let mut root_defs = Map::new();
    // Arms whose definitions join the root after every typed key is known.
    let mut deferred_arms: Vec<usize> = Vec::new();

    for (index, arm) in arms.iter().enumerate() {
        match arm {
            SchemaArm::Inline(shape) => {
                let schema = SchemaRoot::Single(shape.clone());
                let mut example_sites = ExampleSites::default();
                let (mut schema, arm_imports, (arm_files, arm_contested)) = expand_document_imports(
                    schema,
                    local_types,
                    base_dir,
                    DefNamespace::FileRootUnionArm(canonical_path(path), index),
                    &SchemaSourcePath::root().union_arm(index),
                    schema_roots,
                    request_context,
                    &mut searched,
                    &mut definitions,
                    &mut example_sites,
                    shipped,
                )?;
                imports.extend(arm_imports);
                arm_defaults.push(default_origins::RootArm {
                    own: Some(canonical_path(path)),
                    files: arm_files,
                    contested: arm_contested,
                });
                let site = crate::slots::ExpansionSite { base_dir, schema_roots, request_context, shipped };
                match crate::slots::apply_active_to_arm(&mut schema, &mut definitions, &site) {
                    Ok(late) => {
                        imports.extend(late.imports);
                        examples.extend(late.examples);
                        searched.extend(late.searched);
                    }
                    Err(error) => {
                        let later = standalone_union_arm_names(&arms[index + 1..], base_dir, schema_roots, request_context, stack, shipped);
                        return Err(pending_union_arm(error, &any_of, later));
                    }
                }
                let SchemaRoot::Single(shape) = schema else {
                    unreachable!("single root-union arm remains single")
                };
                let mut arm_json =
                    to_json_schema_with_definitions(&SchemaRoot::Single(shape.clone()), &definitions)?;
                examples.extend(resolve_document_examples(
                    &mut arm_json,
                    base_dir,
                    Some(path),
                    schema_roots,
                    request_context,
                    &mut searched,
                    &example_sites,
                )?);
                hoist_definitions(&mut arm_json, &mut root_defs);
                super::simplified::convert::attach_root_union_match(
                    &mut arm_json,
                    &shape,
                    &definitions,
                    &mut root_defs,
                )?;
                simplified_arms.push(SchemaArm::Inline(shape));
                any_of.push(strip_schema_uri(arm_json));
            }
            SchemaArm::FileRef(reference) => {
                let resolved = match resolve_reference_in_context(
                    reference,
                    Some(SchemaReferenceSite {
                        source: SchemaSourceId::File(canonical_path(path)),
                        path: SchemaSourcePath::root().union_arm(index),
                    }),
                    base_dir,
                    schema_roots,
                    request_context,
                    stack,
                    shipped,
                ) {
                    Ok(resolved) => resolved,
                    Err(error @ SchemaError::UnresolvedSlots(_)) => {
                        let later = standalone_union_arm_names(&arms[index + 1..], base_dir, schema_roots, request_context, stack, shipped);
                        return Err(pending_union_arm(error, &any_of, later));
                    }
                    Err(error) => return Err(error),
                };
                arm_defaults.push(default_origins::RootArm {
                    own: resolved.origin.file().map(Path::to_path_buf),
                    files: resolved.default_files.clone(),
                    contested: resolved.contested_defaults.clone(),
                });
                imports.extend(resolved.imports.iter().cloned());
                examples.extend(resolved.examples.iter().cloned());
                referenced_files.extend(resolved.referenced_files.iter().cloned());
                searched.extend(resolved.searched.iter().cloned());
                advisories.extend(resolved.advisories.iter().cloned());
                let mut arm_json = resolved.json_schema;
                if join_file_arm_definitions(
                    &resolved.definitions,
                    matches!(resolved.simplified, Some(SchemaRoot::Single(_))),
                    &mut arm_json,
                    reference,
                    &mut definitions,
                    &mut root_defs,
                )? {
                    deferred_arms.push(any_of.len());
                }
                if let Some(SchemaRoot::Single(shape)) = resolved.simplified {
                    super::simplified::convert::attach_root_union_match(
                        &mut arm_json,
                        &shape,
                        &definitions,
                        &mut root_defs,
                    )?;
                    simplified_arms.push(SchemaArm::Inline(shape));
                } else {
                    all_simplified = false;
                }
                any_of.push(strip_schema_uri(arm_json));
            }
        }
    }

    for index in deferred_arms {
        super::scope::fold_definitions(&mut root_defs, &mut any_of[index]);
    }
    let (default_files, contested_defaults) = default_origins::join_root_union(arm_defaults, &any_of, &root_defs, Some(canonical_path(path).as_path()));
    let mut root = Map::new();
    root.insert(
        "$schema".into(),
        Value::String(super::simplified::DRAFT_2020_12.into()),
    );
    root.insert("anyOf".into(), Value::Array(any_of));
    if !root_defs.is_empty() {
        root.insert("$defs".into(), Value::Object(root_defs));
    }
    Ok(ResolvedSchema {
        simplified: all_simplified.then_some(SchemaRoot::Union(simplified_arms)),
        definitions: Arc::new(definitions),
        json_schema: Value::Object(root),
        origin: SchemaOrigin::document(),
        imports: imports.into_iter().collect(),
        examples: examples.into_iter().collect(),
        referenced_files: referenced_files.into_iter().collect(),
        searched: searched.into_iter().collect(),
        advisories: advisories.into_iter().collect(),
        default_files,
        contested_defaults,
    })
}

/// ## Errors
///
/// [`SchemaError::SchemaDocument`], naming the line and column, when the
/// bytes are not one strict JSON value: invalid syntax, trailing content, a
/// duplicate key, a number too large for `f64` (`1e400`), or a number whose
/// written value cannot be admitted (an inexact whole number or an
/// underflow, which also names its JSON Pointer).
/// [`SchemaError::NotASchemaDocument`] ([`NotSchemaReason::NotAMapping`])
/// when the value is not an object. No dialect is required: the
/// `SimplifiedSchema` file factories use this, while a referenced `$schema`
/// file goes through [`classify_json_schema_text`].
#[cfg(feature = "file")]
pub(crate) fn parse_raw_json_schema(path: &Path, bytes: &[u8]) -> Result<ResolvedSchema, SchemaError> {
    let document_error = |message: String| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message,
        source: None,
        span: None,
        parser_message: None,
    };
    let text = std::str::from_utf8(bytes).map_err(|error| document_error(format!("not UTF-8 text: {error}")))?;
    if let Some(parser) = crate::coercion::content_parser_message(crate::coercion::ContentFormat::Json, text) {
        return Err(json_syntax_error(path, parser));
    }
    let value: Value = serde_json::from_str(text).map_err(|error| json_syntax_error(path, error.to_string()))?;
    crate::numeric::admit_json_text_numbers(text).map_err(|error| document_error(error.to_string()))?;
    if !value.is_object() {
        return Err(SchemaError::NotASchemaDocument {
            path: path.to_path_buf(),
            reason: NotSchemaReason::NotAMapping,
            site: None,
        });
    }
    Ok(ResolvedSchema {
        simplified: None,
        definitions: Arc::default(),
        json_schema: value,
        origin: SchemaOrigin::document(),
        imports: Vec::new(),
        examples: Vec::new(),
        referenced_files: Vec::new(),
        searched: Vec::new(),
        advisories: Vec::new(),
        default_files: DefaultFiles::new(),
        contested_defaults: ContestedDefaults::new(),
    })
}

// ── Cross-file named-type imports (Feature B) ───────────────────────────────
//
// `Name@fileref`, or a bare local `Name` (which is `Name@this`), inlines the
// definition of a named type at the use site (structural substitution). A
// schema file's top-level mapping entries (under `$schema:`, or `types:` in a
// `kind: schema` document) are its named types; `@this` targets the schema
// that writes the reference. Every constraint of the definition survives the
// reference, including `required` and `generated`. Postfix composes outward:
// `Name[]@file` becomes an array of the inlined type, and
// `Name(constraints)@file` merges the use-site constraints into the inherited
// ones (`apply_import_postfix`). Members of a descending cycle, and acyclic
// structured definitions a value reaches (even through a single use), become
// references to definitions stored once; every other definition expands
// inline, as does any use of a shared one whose postfix a reference cannot
// represent. `to_json_schema` rejects any unresolved import that survives.
//
// Each namespace's unexpanded table is shared through an `Arc`: the engine
// cache, every later import of that file, and every `@this` hold the same
// immutable allocation. Use-site modifiers apply to independent definition
// copies. Engine caches end with the expansion; each file's latest parsed
// revision and the shipped tables can outlive it in the process memos below.

/// The atoms of a definition: itself, or a union's arms.
fn def_atoms(def: &PropertyDef) -> &[PropertyAtom] {
    match def {
        PropertyDef::Single(atom) => std::slice::from_ref(atom),
        PropertyDef::Union(arms) => arms,
    }
}

/// Hard cap on named-type import expansion depth. Mirrors the inline-object
/// depth cap so import chains cannot bypass the recursion guard indefinitely.
const MAX_IMPORT_DEPTH: usize = 32;

/// A named-type namespace: the top-level mapping entries (`$schema:`, or
/// `types:` under `kind: schema`) a file (or the inline document) exposes for
/// `Name@…` imports, plus the context needed to resolve relative imports and
/// `@this` inside it.
#[derive(Clone)]
struct Namespace {
    /// The identity of this namespace's table: definitions and cycle
    /// detection key on it.
    key: DefNamespace,
    /// Directory that relative imports authored inside this namespace resolve
    /// against (mirrors `$schema` file-ref resolution).
    base_dir: PathBuf,
    /// The unexpanded top-level named types, shared with the namespace cache
    /// and every other resolution of the same namespace. Never mutated.
    named_types: Arc<NamedTypes>,
}

/// The state of [`ImportEngine::default_files`]: the definitions being
/// walked (a cycle stops there) and each walked definition's defaults.
#[derive(Default)]
struct DefaultWalk {
    visiting: Vec<DefKey>,
    memo: HashMap<DefKey, Vec<Found>>,
}

/// Drives eager, bounded, cycle-checked expansion of `Name@file` imports over
/// a parsed [`SchemaRoot`].
struct ImportEngine<'a> {
    /// The acyclic definitions currently being expanded at a use, used to
    /// bound the depth of an import chain. A cyclic definition is never a
    /// frame: its uses are references and its body is expanded on its own.
    /// A shared definition's body is expanded at its first use, under that
    /// use's frames, exactly as an inlined one is, so storing it never
    /// shortens a chain.
    stack: Vec<DefKey>,
    /// Resolved import file paths, deduplicated — the dependency edges a warm
    /// cache / DMLS index consumes to invalidate on imported-file change.
    dependencies: BTreeSet<PathBuf>,
    /// The declaration that wrote each example reference a rehomed
    /// definition holds, under the path it was rehomed to.
    example_sites: ExampleSites,
    /// Locations probed while selecting import targets and rehoming their
    /// examples (see [`ResolvedSchema::searched`]). Every import site resolves
    /// its reference before `namespace_cache` is consulted, so a cached
    /// namespace still records the probes of each site that names it.
    searched: BTreeSet<PathBuf>,
    /// Where the namespaces that imports name are read from.
    source: NamespaceSource<'a>,
    /// The host's reserved namespace and its shipped documents.
    shipped: ShippedSources,
    /// Parsed named-type namespaces keyed by canonical file path.
    namespace_cache: HashMap<PathBuf, CachedNamespace>,
    /// The file each `(reference, base_dir)` selected, so a site repeating a
    /// reference replays its probes into `searched` without resolving it
    /// again. Only successful selections are kept, and the roots and context
    /// they depend on are fixed for the engine's lifetime.
    selected_files: HashMap<(String, PathBuf), SelectedFile>,
    /// Parsed embedded namespaces keyed by virtual path.
    embedded_cache: HashMap<String, Arc<NamedTypes>>,
    /// Parsed shipped partials keyed by virtual path, apart from
    /// `embedded_cache`: a host table may register its own document under a
    /// shipped path.
    shipped_cache: HashMap<String, Arc<NamedTypes>>,
    /// Each named type expanded so far, by `(namespace, name)`, before any
    /// use-site postfix. A definition's expansion depends only on its own
    /// namespace, so a type inlined at many sites (the baseline's lifecycle
    /// stacks) is expanded once. Only successful expansions are kept; a cycle
    /// through a type is found at its first expansion.
    expanded_cache: HashMap<DefKey, ExpandedDef>,
    /// The definitions that take part in a reference cycle, found before
    /// expansion starts. Empty for a schema that does not recurse.
    cyclic: HashSet<DefKey>,
    /// The acyclic definitions selected for storage (see `graph`). Kept apart
    /// from `cyclic`: selection never changes cycle admission.
    shared: HashSet<DefKey>,
    /// What each stored definition contributes to a use site. `None` during
    /// the first of the two passes a schema with stored definitions takes.
    summaries: Option<HashMap<DefKey, recursive::UseSummary>>,
    /// Each stored definition reached in this pass, in first-reached order,
    /// with its namespace and, once expanded, its body.
    reached: IndexMap<DefKey, recursive::ReachedDefinition>,
    /// Reached cyclic definitions whose bodies are not expanded yet.
    pending: VecDeque<DefKey>,
    /// Expansions of definitions whose top-level alias chain is inlined
    /// through to its end, for a use a reference to a shared target cannot
    /// represent (see `recursive`).
    forced_cache: HashMap<DefKey, ExpandedDef>,
    /// Set just before expanding an atom that is a union alternative, and
    /// taken by that atom's expansion.
    arm_use: bool,
    /// Set just before expanding a definition's top-level atom that must not
    /// become a reference to a shared definition; taken by that expansion.
    force_inline: bool,
    /// The template type whose returned definition this engine expands, with
    /// the host's read hooks: every probe and read is admitted before it
    /// happens. `None` for every other expansion, which reads as it always has.
    template_gate: Option<crate::slots::reads::ReadGate>,
    /// The composition and alias hops of the assembly running now, each
    /// definition with the reference that reached it (see `composition`).
    /// Empty whenever no assembly is running.
    composition_stack: Vec<(DefKey, crate::errors::CycleReference)>,
    /// Each composition target's assembled members, by definition and the
    /// depth it was assembled at (a shallower assembly has more depth left).
    assembled_cache: HashMap<(DefKey, usize), Arc<composition::Assembled>>,
    /// Whether each expanded atom's `category(...)` annotations are stamped
    /// with the file that wrote them: only while a namespace with a
    /// `categories:` list is prepared ([`namespace_categories`]).
    stamp_categories: bool,
}

/// Where an expansion reads the namespaces its imports name. This is all that
/// differs between a disk and an embedded expansion: parsing, expansion,
/// constraint merging, and cycle detection are shared.
enum NamespaceSource<'a> {
    /// Schema files, resolved through the request's captured context; bare
    /// file names try the schema roots first (Phase 3).
    Files {
        schema_roots: Vec<PathBuf>,
        context: Box<biscuit_file::FileResolutionContext>,
    },
    /// The embedded table, by virtual path. Nothing is read from the disk or
    /// the network, and every namespace is [`DefNamespace::Embedded`]. A
    /// non-empty `bundle` confines every import to `{bundle}/`.
    Embedded {
        documents: &'a [EmbeddedDocument<'a>],
        bundle: &'a str,
        /// Whether the shipped artifacts and process memos may serve what
        /// this expansion reads, or a generation prepares it freshly.
        mode: PreparationMode<'a>,
    },
}

impl<'a> ImportEngine<'a> {
    fn new(source: NamespaceSource<'a>, shipped: ShippedSources) -> Self {
        Self {
            stack: Vec::new(),
            dependencies: BTreeSet::new(),
            example_sites: ExampleSites::default(),
            searched: BTreeSet::new(),
            source,
            shipped,
            namespace_cache: HashMap::new(),
            selected_files: HashMap::new(),
            embedded_cache: HashMap::new(),
            shipped_cache: HashMap::new(),
            expanded_cache: HashMap::new(),
            cyclic: HashSet::new(),
            shared: HashSet::new(),
            summaries: None,
            reached: IndexMap::new(),
            pending: VecDeque::new(),
            forced_cache: HashMap::new(),
            arm_use: false,
            force_inline: false,
            template_gate: crate::slots::reads::current_gate(),
            composition_stack: Vec::new(),
            assembled_cache: HashMap::new(),
            stamp_categories: namespace_categories::stamped_namespace().is_some(),
        }
    }
}

/// The schema file one import reference selected.
struct SelectedFile {
    path: PathBuf,
    canonical: PathBuf,
    /// The locations the selection probed.
    probed: Vec<PathBuf>,
}

struct CachedNamespace {
    base_dir: PathBuf,
    named_types: Arc<NamedTypes>,
}

/// Where a named-type reference is used.
#[derive(Clone, Copy)]
struct Use {
    /// The reference is an alternative of a union, which flattens a union
    /// target into its own alternatives.
    as_arm: bool,
    /// The reference is the top level of a definition whose use must inline
    /// any shared definition it aliases.
    force_inline: bool,
}

/// One named-type reference as authored: the type, the namespace it names,
/// and the postfix the use site adds.
struct NamedReference {
    name: String,
    reference: String,
    is_array: bool,
    constraints: Vec<Constraint>,
    array_constraints: Vec<Constraint>,
    description: Option<String>,
}

/// A definition after expansion.
///
/// A single atom carries the origin of each top-level constraint, which a
/// use-site merge needs to report where contradictory values were declared.
/// A union carries none: a postfix over a union keeps the arms verbatim, and
/// an arm default it lifts takes its arm's position in the definition.
#[derive(Clone)]
enum ExpandedDef {
    Single(Box<PropertyAtom>, AtomProvenance),
    Union(Vec<PropertyAtom>),
}

impl ExpandedDef {
    fn into_def(self) -> PropertyDef {
        match self {
            Self::Single(atom, _) => PropertyDef::Single(*atom),
            Self::Union(arms) => PropertyDef::Union(arms),
        }
    }
}

/// A union's flattened arms and the property markers hoisted off the
/// postfixed union arms flattened into it.
struct FlatUnion {
    arms: Vec<PropertyAtom>,
    markers: Vec<Tagged>,
}

impl FlatUnion {
    /// The union as a definition. Without hoisted markers it stays a bare arm
    /// list, so a schema without postfixed union arms resolves as before;
    /// with them it is the non-array union atom a postfixed union alias
    /// resolves to, holding the markers.
    fn into_expanded(self) -> ExpandedDef {
        if self.markers.is_empty() {
            return ExpandedDef::Union(self.arms);
        }
        let (constraints, value) = self.markers.into_iter().unzip();
        ExpandedDef::Single(
            Box::new(PropertyAtom {
                ty: TypeExpr::Union(self.arms),
                is_array: false,
                constraints,
                array_constraints: Vec::new(),
                description: None,
            }),
            AtomProvenance {
                value,
                array: Vec::new(),
                shape: Vec::new(),
            },
        )
    }
}

/// Adds a property marker unless `markers` already holds it; markers are
/// flags, so the first origin is kept.
fn add_marker(markers: &mut Vec<Tagged>, marker: Tagged) {
    if !markers.iter().any(|(existing, _)| existing == &marker.0) {
        markers.push(marker);
    }
}

/// Origins of an atom's top-level constraints, index-aligned with its
/// `constraints`, its `array_constraints`, and (for an inline object) its
/// shape's `$constraints`.
///
/// An inherited constraint keeps the origin of the declaration that
/// introduced it, however many references it passed through.
#[derive(Debug, Clone, Default)]
struct AtomProvenance {
    value: Vec<SchemaConstraintOrigin>,
    array: Vec<SchemaConstraintOrigin>,
    shape: Vec<SchemaConstraintOrigin>,
}

impl AtomProvenance {
    /// Origins for an atom authored at `path` in `source`.
    fn authored(atom: &PropertyAtom, source: &SchemaSourceId, path: &SchemaSourcePath) -> Self {
        let (value, array) =
            authored_origins(&atom.constraints, &atom.array_constraints, source, path);
        let shape = match &atom.ty {
            TypeExpr::InlineObject(shape) => shape
                .constraints
                .iter()
                .map(|constraint| {
                    let key = dollar_constraints_key(constraint);
                    SchemaConstraintOrigin {
                        source: source.clone(),
                        path: path.property("$constraints").property(key),
                        keyword: key.to_string(),
                        occurrence: 0,
                        span: None,
                    }
                })
                .collect(),
            _ => Vec::new(),
        };
        Self {
            value,
            array,
            shape,
        }
    }
}

/// Origins for the constraint groups of one authored atom. `occurrence`
/// counts same-keyword constraints in source order: the value-level group
/// precedes the array-level group, as in `T(c)[](c)`.
fn authored_origins(
    value: &[Constraint],
    array: &[Constraint],
    source: &SchemaSourceId,
    path: &SchemaSourcePath,
) -> (Vec<SchemaConstraintOrigin>, Vec<SchemaConstraintOrigin>) {
    let mut occurrences: HashMap<&'static str, usize> = HashMap::new();
    let mut origin = |constraint: &Constraint| {
        let keyword = constraint.keyword();
        let occurrence = occurrences.entry(keyword).or_default();
        let origin = SchemaConstraintOrigin {
            source: source.clone(),
            path: path.clone(),
            keyword: keyword.to_string(),
            occurrence: *occurrence,
            span: None,
        };
        *occurrence += 1;
        origin
    };
    let value = value.iter().map(&mut origin).collect();
    let array = array.iter().map(&mut origin).collect();
    (value, array)
}

/// The `$constraints` key that authors `constraint` (inverse of
/// `simplified::parse_dollar_constraints`).
fn dollar_constraints_key(constraint: &Constraint) -> &'static str {
    match constraint {
        Constraint::MinKeys(_) => "min-keys",
        Constraint::MaxKeys(_) => "max-keys",
        Constraint::MinItems(_) => "min-items",
        Constraint::MaxItems(_) => "max-items",
        other => other.keyword(),
    }
}

/// The mapping key a pattern property is authored under, which is its
/// segment in a [`SchemaSourcePath`].
pub(crate) fn pattern_key_source_name(key: &PatternKey) -> String {
    match key {
        PatternKey::CatchAll => "<string>".to_string(),
        PatternKey::Starting(prefix) => format!("<starting::{prefix}>"),
        PatternKey::Ending(suffix) => format!("<ending::{suffix}>"),
        PatternKey::Pattern(pattern) => format!("<pattern::{pattern}>"),
    }
}

/// Expands every `Name@file` import in `schema`. `base_dir` and `key` describe
/// the document being resolved: `base_dir` anchors relative imports and `@this`
/// resolves against `key` and the document's own top-level named types.
/// `root` is the declaration's path in its source (a root-union arm of an
/// inline document is `[N]`), so reported paths match the source map.
/// `schema_roots` provides bare-name resolution context for import targets
/// that have no path component.
///
/// Returns the import-free schema plus the sorted dependency edges and its
/// [`DefaultFiles`], and adds
/// every location probed for an import target or a rehomed example to
/// `searched`. Schemas with no imports are returned untouched
/// (byte-equivalent to legacy output).
///
/// The stored definitions the schema reaches (cyclic and shared) are added to
/// `definitions`, which allocates their `$defs` keys; a root union passes one table to
/// every inline arm so their keys never collide.
#[allow(clippy::too_many_arguments)]
fn expand_document_imports(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    base_dir: &Path,
    key: DefNamespace,
    root: &SchemaSourcePath,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    searched: &mut BTreeSet<PathBuf>,
    definitions: &mut DefinitionTable,
    example_sites: &mut ExampleSites,
    shipped: ShippedSources,
) -> Result<Expansion, SchemaError> {
    let source = NamespaceSource::Files {
        schema_roots: schema_roots.to_vec(),
        context: Box::new(request_context.clone()),
    };
    let root = if local_types.is_some() { SchemaSourcePath::root().property("$schema").join(root) } else { root.clone() };
    expand_imports(schema, local_types, base_dir, key, &root, source, Sharing::Automatic, searched, definitions, example_sites, shipped)
}

/// The name a template type's returned definition takes in the namespace its
/// expansion builds. It is never written, stored, or reported: the namespace
/// holds nothing else, and a returned definition cannot name a local type.
pub(crate) const TEMPLATE_TYPE_NAME: &str = "{{ template type }}";

/// One expansion of a template type's returned definition.
pub(crate) struct TemplateExpansion {
    /// The definition, as the slot's position takes it: for an arm, the arms
    /// to splice (a `Union`, or a `Single` non-array union atom holding the
    /// property markers its postfix hoisted), else the property definition.
    pub(crate) def: PropertyDef,
    /// Files its imports read.
    pub(crate) imports: Vec<PathBuf>,
    /// Locations probed to select them.
    pub(crate) searched: BTreeSet<PathBuf>,
}

/// Expands `returned`, the definition the template type `use_site` (a
/// [`TypeExpr::Slot`] atom) returned, as a named type of the slot's defining
/// file (its namespace, never the data file's) used once at the slot's
/// position: with the written suffix merged by the named-type rules, or
/// `bare` without it. `as_arm` uses it as a union alternative, so a returned
/// union flattens into the surrounding one.
///
/// Runs inside [`crate::slots::reads::expanding`] for `slot`, so with a
/// host's read hooks installed every probe and read of its imports is
/// admitted first. Stored definitions it reaches are added to `definitions`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn expand_template_definition(
    returned: &PropertyDef,
    use_site: &PropertyAtom,
    bare: bool,
    as_arm: bool,
    slot: &Slot,
    site: &crate::slots::ExpansionSite<'_>,
    definitions: &mut DefinitionTable,
) -> Result<TemplateExpansion, SchemaError> {
    let (base_dir, key) = match slot.origin.as_deref() {
        Some(origin) => (
            origin.parent().unwrap_or(site.base_dir).to_path_buf(),
            DefNamespace::File(canonical_path(origin)),
        ),
        None => (site.base_dir.to_path_buf(), DefNamespace::InlineRoot),
    };
    let mut types = SchemaShape::default();
    types.properties.insert(TEMPLATE_TYPE_NAME.to_string(), returned.clone());
    let atom = if bare {
        PropertyAtom {
            ty: TypeExpr::local(TEMPLATE_TYPE_NAME),
            is_array: false,
            constraints: Vec::new(),
            array_constraints: Vec::new(),
            description: None,
        }
    } else {
        PropertyAtom { ty: TypeExpr::local(TEMPLATE_TYPE_NAME), ..use_site.clone() }
    };
    let def = if as_arm { PropertyDef::Union(vec![atom]) } else { PropertyDef::Single(atom) };
    let mut shape = SchemaShape::default();
    shape.properties.insert(TEMPLATE_TYPE_NAME.to_string(), def);
    let mut searched = BTreeSet::new();
    let source = NamespaceSource::Files {
        schema_roots: site.schema_roots.to_vec(),
        context: Box::new(site.request_context.clone()),
    };
    let (root, imports, _) = crate::slots::reads::expanding(slot, || {
        expand_imports(
            SchemaRoot::Single(shape),
            Some(&types),
            &base_dir,
            key,
            &SchemaSourcePath::root(),
            source,
            Sharing::Automatic,
            &mut searched,
            definitions,
            &mut ExampleSites::default(),
            site.shipped,
        )
    })?;
    let SchemaRoot::Single(mut shape) = root else {
        unreachable!("a single root stays single")
    };
    let def = shape.properties.swap_remove(TEMPLATE_TYPE_NAME).expect("the expansion keeps its one property");
    Ok(TemplateExpansion { def, imports, searched })
}

/// Pins the `example(...)` references of `returned`, a definition the
/// template type `slot` returned, when the slot has no defining file: its
/// expansion's namespace is then no file, so nothing else rehomes them, and
/// the read must still pass `slot`'s gate. A slot written in a file has them
/// rehomed by its expansion.
pub(crate) fn rehome_returned_examples(
    returned: &mut PropertyDef,
    slot: &Slot,
    site: &crate::slots::ExpansionSite<'_>,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<(), SchemaError> {
    if slot.origin.is_some() {
        return Ok(());
    }
    crate::slots::reads::expanding(slot, || {
        let gate = crate::slots::reads::current_gate();
        let atoms: &mut [PropertyAtom] = match returned {
            PropertyDef::Single(atom) => std::slice::from_mut(atom),
            PropertyDef::Union(arms) => arms,
        };
        let mut examples = ExampleRehome {
            base_dir: site.base_dir,
            this_file: None,
            schema_roots: site.schema_roots,
            request_context: site.request_context,
            searched,
            gate: gate.as_ref(),
            sites: None,
        };
        for atom in atoms {
            examples.rehome(atom, None)?;
        }
        Ok(())
    })
}

/// Whether an expansion stores the acyclic structured definitions a value
/// reaches, or inlines them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sharing {
    /// Store each definition discovery selects (see `graph`). Every
    /// resolution, global catalog declarations included, expands this way.
    Automatic,
    /// Store only cyclic definitions and inline every other use. Only the
    /// definition-free projection of the built-in baseline
    /// (a host's, such as Darkmatter's `darkmatter_base_schema`) expands this way: that public
    /// convenience form carries no definition table, and the inline form an
    /// acyclic use takes is the resolver's to decide, so the projection is
    /// resolved rather than rebuilt from the shared form.
    Off,
}

/// [`expand_document_imports`] over an explicit namespace source.
///
/// The named-type graph is discovered first. Without a cycle or a definition
/// selected for sharing, expansion inlines every reference exactly as it
/// always has. Otherwise every use of a cyclic definition, and every use of a
/// shared one a reference can represent, becomes a [`TypeExpr::Ref`] and
/// expansion runs twice: the first pass learns what each stored definition
/// contributes to a use site (its markers and outer shape, see
/// `recursive::UseSummary`), and the second builds every use site from that
/// summary with full provenance, inlining the uses it cannot represent.
#[allow(clippy::too_many_arguments)]
fn expand_imports(
    schema: SchemaRoot,
    local_types: Option<&SchemaShape>,
    base_dir: &Path,
    key: DefNamespace,
    root: &SchemaSourcePath,
    source: NamespaceSource<'_>,
    sharing: Sharing,
    searched: &mut BTreeSet<PathBuf>,
    definitions: &mut DefinitionTable,
    example_sites: &mut ExampleSites,
    shipped: ShippedSources,
) -> Result<Expansion, SchemaError> {
    let mut schema = schema;
    let types_root = SchemaSourcePath::root().property("types");
    // A namespace being prepared stamps its own annotations, even when
    // nothing is imported, under the carrier that wrote them.
    let stamped_types;
    let local_types = match namespace_categories::stamped_namespace() {
        Some(own) if matches!(key, DefNamespace::TriggerPayload(_)) || key.source_id() == own => {
            let payload_root = if root.segments().is_empty() { SchemaSourcePath::root().property("$schema") } else { root.clone() };
            if let SchemaRoot::Single(shape) = &mut schema {
                namespace_categories::stamp_shape(shape, &own, &payload_root);
            }
            stamped_types = local_types.cloned().map(|mut types| {
                namespace_categories::stamp_shape(&mut types, &own, &types_root);
                types
            });
            stamped_types.as_ref()
        }
        _ => local_types,
    };
    // The document's own declarations keep their examples as written; a
    // definition inlined from a file records its own when it is rehomed.
    if let Some(types) = local_types {
        example_sites.read_shape(types, &key.source_id(), &types_root);
    }
    match &schema {
        SchemaRoot::Single(shape) => example_sites.read_shape(shape, &key.source_id(), root),
        SchemaRoot::Union(arms) => {
            for (index, arm) in arms.iter().enumerate() {
                if let SchemaArm::Inline(shape) = arm {
                    example_sites.read_shape(shape, &key.source_id(), &root.union_arm(index));
                }
            }
        }
    }
    // A slot evaluates in the file it was written in: stamp the root's own
    // slots here and each lifted definition's in `rehome_definition`.
    if let Some(file) = key.file() {
        crate::slots::stamp_root_origin(&mut schema, file);
    }
    if !schema_has_imports(&schema) {
        return Ok((schema, Vec::new(), Default::default()));
    }
    // `@this` resolves against the document's own (unexpanded) named types.
    // `schema` is consumed by expansion below, so this is the one copy.
    let named_types = Arc::new(NamedTypes {
        root: if local_types.is_some() { types_root } else { SchemaSourcePath::root() },
        properties: match local_types {
            Some(shape) => shape.properties.clone(),
            None => match &schema {
                SchemaRoot::Single(shape) => shape.properties.clone(),
                SchemaRoot::Union(_) => IndexMap::new(),
            },
        },
    });
    let current = Namespace {
        key,
        base_dir: base_dir.to_path_buf(),
        named_types,
    };
    let mut engine = ImportEngine::new(source, shipped);
    let discovery = engine.discover(&schema, &current, root)?;
    // Expansion keeps no trace of the namespace a definition came from, so
    // the declaring file of each default is read from the authored schema.
    // An embedded schema's imports reach no file.
    let authored = matches!(engine.source, NamespaceSource::Files { .. }).then(|| schema.clone());
    engine.cyclic = discovery.cyclic;
    if sharing == Sharing::Automatic {
        engine.shared = discovery.shared;
    }
    if !engine.shared.is_empty() {
        presentation::note_acyclic_selection();
    }
    let expanded = if engine.cyclic.is_empty() && engine.shared.is_empty() {
        engine.expand_schema(schema, &current, root)?
    } else {
        engine.expand_schema(schema.clone(), &current, root)?;
        engine.expand_reached_definitions()?;
        let summaries = engine.summarize()?;
        engine.begin_final_pass(summaries);
        let expanded = engine.expand_schema(schema, &current, root)?;
        engine.expand_reached_definitions()?;
        engine.publish_definitions(&expanded, definitions);
        expanded
    };
    let default_files = authored.map(|authored| engine.default_files(&authored, &current)).unwrap_or_default();
    example_sites.extend(std::mem::take(&mut engine.example_sites));
    searched.extend(engine.searched);
    Ok((expanded, engine.dependencies.into_iter().collect(), default_files))
}

impl ImportEngine<'_> {
    fn expand_schema(
        &mut self,
        schema: SchemaRoot,
        current: &Namespace,
        root: &SchemaSourcePath,
    ) -> Result<SchemaRoot, SchemaError> {
        match schema {
            SchemaRoot::Single(shape) => Ok(SchemaRoot::Single(
                self.expand_shape(shape, current, root)?,
            )),
            SchemaRoot::Union(arms) => {
                let mut out = Vec::with_capacity(arms.len());
                for (index, arm) in arms.into_iter().enumerate() {
                    out.push(match arm {
                        SchemaArm::Inline(shape) => SchemaArm::Inline(self.expand_shape(
                            shape,
                            current,
                            &root.union_arm(index),
                        )?),
                        // File-ref arms are inlined by the root-union resolver,
                        // not here; leave them for `to_json_schema` to reject if
                        // one somehow survives.
                        SchemaArm::FileRef(s) => SchemaArm::FileRef(s),
                    });
                }
                Ok(SchemaRoot::Union(out))
            }
        }
    }

    fn expand_shape(
        &mut self,
        shape: SchemaShape,
        current: &Namespace,
        path: &SchemaSourcePath,
    ) -> Result<SchemaShape, SchemaError> {
        if let Some(assembled) = self.assemble(&shape, current, path)? {
            let advise_unknown_keys = shape.advise_unknown_keys().map(<[String]>::to_vec);
            return self.expand_assembled(assembled, shape.constraints, advise_unknown_keys, current);
        }
        let mut properties = IndexMap::with_capacity(shape.properties.len());
        for (name, def) in shape.properties {
            let property_path = path.property(name.as_str());
            let def = self.expand_property_def(def, current, &property_path)?;
            properties.insert(name, def);
        }
        let mut pattern_keys = Vec::with_capacity(shape.pattern_keys.len());
        for pk in shape.pattern_keys {
            let property_path = path.property(pattern_key_source_name(&pk.key));
            pattern_keys.push(PatternKeyDef {
                def: self.expand_property_def(pk.def, current, &property_path)?,
                key: pk.key,
            });
        }
        Ok(SchemaShape {
            properties,
            pattern_keys,
            constraints: shape.constraints,
            key_declarations: shape.key_declarations,
            ..SchemaShape::default()
        })
    }

    /// Expands a composed object's winning members, each in the namespace
    /// and at the path that declared it, under the receiver's own object
    /// constraints. A member copied from another namespace is rehomed there,
    /// as an imported definition is: its slots evaluate, and its relative
    /// examples resolve, in the file that wrote it.
    fn expand_assembled(
        &mut self,
        assembled: composition::Assembled,
        constraints: Vec<Constraint>,
        advise_unknown_keys: Option<Vec<String>>,
        current: &Namespace,
    ) -> Result<SchemaShape, SchemaError> {
        let composed_sites = assembled.sites();
        let removed = assembled.removed;
        let mut properties = IndexMap::with_capacity(assembled.literals.len());
        for (name, member) in assembled.literals {
            properties.insert(name, self.expand_member(member, current)?);
        }
        let mut pattern_keys = Vec::with_capacity(assembled.patterns.len());
        for (key, member) in assembled.patterns {
            pattern_keys.push(PatternKeyDef { key, def: self.expand_member(member, current)? });
        }
        Ok(SchemaShape { properties, pattern_keys, constraints, composition: None, composed_sites, key_declarations: KeyDeclarations::with_scope(removed, advise_unknown_keys, assembled.advice_scope) })
    }

    fn expand_member(&mut self, member: composition::Member, current: &Namespace) -> Result<PropertyDef, SchemaError> {
        let def = self.expand_property_def(member.def, &member.namespace, &member.path)?;
        if member.namespace.key == current.key {
            return Ok(def);
        }
        let expanded = match def {
            PropertyDef::Single(atom) => ExpandedDef::Single(Box::new(atom), AtomProvenance::default()),
            PropertyDef::Union(arms) => ExpandedDef::Union(arms),
        };
        Ok(self.rehome_definition(expanded, &member.namespace.key, &member.path)?.into_def())
    }

    fn expand_property_def(
        &mut self,
        def: PropertyDef,
        current: &Namespace,
        path: &SchemaSourcePath,
    ) -> Result<PropertyDef, SchemaError> {
        match def {
            PropertyDef::Single(atom) => Ok(self.expand_atom(atom, current, path)?.into_def()),
            PropertyDef::Union(arms) => Ok(self
                .expand_union_arms(arms, current, path)?
                .into_expanded()
                .into_def()),
        }
    }

    /// Expands the arms of a property-level union. A union-typed named type
    /// flattens into the enclosing union, which can bring in a second
    /// `suggest(...)` the authored union never showed, so the at-most-one
    /// rule is checked again over the flattened arms.
    ///
    /// A postfixed union arm (`[U(required), T]`, `[U -> text, T]`) flattens
    /// too, so every consumer of the lowered `anyOf` sees one list of
    /// alternatives. Its markers are property-level and are returned in
    /// [`FlatUnion::markers`] rather than copied onto its arms, where an
    /// `eager` would turn a `file` arm into `file(eager)`. Its description
    /// describes each of its arms that has none of its own.
    fn expand_union_arms(
        &mut self,
        arms: Vec<PropertyAtom>,
        current: &Namespace,
        path: &SchemaSourcePath,
    ) -> Result<FlatUnion, SchemaError> {
        let mut out = Vec::with_capacity(arms.len());
        let mut markers = Vec::new();
        for (index, atom) in arms.into_iter().enumerate() {
            self.arm_use = true;
            match self.expand_atom(atom, current, &path.union_arm(index))? {
                ExpandedDef::Single(atom, provenance) => match *atom {
                    PropertyAtom {
                        ty: TypeExpr::Union(nested),
                        is_array: false,
                        constraints,
                        array_constraints,
                        description,
                    } => {
                        for marker in constraints
                            .into_iter()
                            .zip(provenance.value)
                            .chain(array_constraints.into_iter().zip(provenance.array))
                        {
                            add_marker(&mut markers, marker);
                        }
                        out.extend(nested.into_iter().map(|mut arm| {
                            if arm.description.is_none() {
                                arm.description.clone_from(&description);
                            }
                            arm
                        }));
                    }
                    atom => out.push(atom),
                },
                ExpandedDef::Union(mut nested) => out.append(&mut nested),
            }
        }
        let suggestions = out
            .iter()
            .flat_map(PropertyAtom::property_constraints)
            .filter(|constraint| is_suggestion_list(constraint))
            .count();
        if suggestions > 1 {
            // An inherited candidate's span belongs to another source, so no
            // span is reported; the property path names the location.
            return Err(SchemaError::Grammar {
                property: path.to_string(),
                message: "a property definition may contain at most one `suggest` constraint"
                    .into(),
                span: 0..0,
                related: Vec::new(),
                fault: crate::GrammarRule::Duplicate.at(crate::GrammarConstruct::Suggest),
            });
        }
        Ok(FlatUnion { arms: out, markers })
    }

    fn expand_atom(
        &mut self,
        mut atom: PropertyAtom,
        current: &Namespace,
        path: &SchemaSourcePath,
    ) -> Result<ExpandedDef, SchemaError> {
        // Stamped before a use-site postfix merges into an imported
        // definition, so each annotation keeps the file that wrote it.
        if self.stamp_categories {
            namespace_categories::stamp_atom(&mut atom, &current.key.source_id(), path);
        }
        let PropertyAtom {
            ty,
            is_array,
            constraints,
            array_constraints,
            description,
        } = atom;
        let as_arm = std::mem::take(&mut self.arm_use);
        let force_inline = std::mem::take(&mut self.force_inline);
        let mut hoisted = Vec::new();
        let ty = match ty {
            TypeExpr::Imported { name, reference } => {
                // A list of a shared definition keeps the reference on its
                // items whatever the postfix, so forcing stops at `[]`.
                let force_inline = force_inline && !is_array;
                let expanded = self.expand_import(
                    NamedReference {
                        name,
                        reference,
                        is_array,
                        constraints,
                        array_constraints,
                        description,
                    },
                    current,
                    path,
                    Use { as_arm, force_inline },
                )?;
                return Ok(expanded);
            }
            TypeExpr::Primitive(p) => TypeExpr::Primitive(p),
            TypeExpr::InlineObject(shape) => {
                TypeExpr::InlineObject(self.expand_shape(shape, current, path)?)
            }
            TypeExpr::Union(arms) => {
                let flat = self.expand_union_arms(arms, current, path)?;
                hoisted = flat.markers;
                TypeExpr::Union(flat.arms)
            }
            TypeExpr::Tuple(tuple) => TypeExpr::Tuple(tuple.try_map_defs(|index, def| {
                self.expand_property_def(def, current, &path.union_arm(index))
            })?),
            TypeExpr::Function(function) => TypeExpr::Function(function),
            TypeExpr::Ref(key) => TypeExpr::Ref(key),
            // A template type stays pending through expansion, its written
            // suffix kept for resolution to merge with the returned type.
            TypeExpr::Slot(slot) => TypeExpr::Slot(slot),
        };
        let mut atom = PropertyAtom {
            ty,
            is_array,
            constraints,
            array_constraints,
            description,
        };
        let mut provenance = AtomProvenance::authored(&atom, &current.key.source_id(), path);
        // Markers hoisted off a flattened union arm belong to the property:
        // the container's list for an array of the union.
        let (list, origins) = if atom.is_array {
            (&mut atom.array_constraints, &mut provenance.array)
        } else {
            (&mut atom.constraints, &mut provenance.value)
        };
        let mut existing: Vec<Tagged> = std::mem::take(list).into_iter().zip(std::mem::take(origins)).collect();
        for marker in hoisted {
            add_marker(&mut existing, marker);
        }
        (*list, *origins) = existing.into_iter().unzip();
        Ok(ExpandedDef::Single(Box::new(atom), provenance))
    }

    /// The schema file declaring each default of `schema` (authored, not
    /// yet expanded, in `current`) that a named type imported from another
    /// file supplies, and the paths union arms default from different files;
    /// see [`ResolvedSchema::default_files`]. Runs after expansion, so every
    /// namespace it names is already loaded and selected.
    fn default_files(&mut self, schema: &SchemaRoot, current: &Namespace) -> (DefaultFiles, ContestedDefaults) {
        let shapes: Vec<&SchemaShape> = match schema {
            SchemaRoot::Single(shape) => vec![shape],
            SchemaRoot::Union(arms) => arms
                .iter()
                .filter_map(|arm| match arm {
                    SchemaArm::Inline(shape) => Some(shape),
                    SchemaArm::FileRef(_) => None,
                })
                .collect(),
        };
        let mut walk = DefaultWalk::default();
        let found = shapes.iter().flat_map(|shape| self.shape_default_files(shape, current, &mut walk)).collect();
        default_origins::tables(found, current.key.file())
    }

    /// The defaults declared below `shape`, in `current`, each keyed by its
    /// object-property path relative to `shape`.
    fn shape_default_files(&mut self, shape: &SchemaShape, current: &Namespace, walk: &mut DefaultWalk) -> Vec<Found> {
        if shape.composition.is_some() {
            // The winners, each in the file that declared it, under the
            // receiving names.
            let assembled = self.walk_members(shape, current, &SchemaSourcePath::root());
            let literal_names: Vec<&str> = assembled.literals.keys().map(String::as_str).collect();
            let members = assembled
                .literals
                .iter()
                .map(|(name, member)| (name.clone(), member))
                .chain(assembled.patterns.iter().map(|(key, member)| (default_files_pattern_segment(key, &literal_names), member)))
                .collect::<Vec<_>>();
            let mut out = Vec::new();
            for (name, member) in members {
                let found = self.union_default_files(def_atoms(&member.def), &member.namespace, walk);
                out.extend(found.into_iter().map(|found| found.under(&name)));
            }
            return out;
        }
        let literal_names: Vec<&str> = shape.properties.keys().map(String::as_str).collect();
        let members = shape
            .properties
            .iter()
            .map(|(name, def)| (name.clone(), def))
            .chain(shape.pattern_keys.iter().map(|pattern| (default_files_pattern_segment(&pattern.key, &literal_names), &pattern.def)));
        let mut out = Vec::new();
        for (name, def) in members.collect::<Vec<_>>() {
            let found = self.union_default_files(def_atoms(def), current, walk);
            out.extend(found.into_iter().map(|found| found.under(&name)));
        }
        out
    }

    /// The defaults of the alternatives `atoms` of one value. Where they
    /// declare a path from different files, each keeps its alternative's
    /// schema.
    fn union_default_files(&mut self, atoms: &[PropertyAtom], current: &Namespace, walk: &mut DefaultWalk) -> Vec<Found> {
        let mut arms: Vec<Vec<Found>> = atoms.iter().map(|atom| self.atom_default_files(atom, current, walk)).collect();
        let contested = default_origins::contested_paths(&arms);
        if !contested.is_empty() {
            for (atom, found) in atoms.iter().zip(&mut arms) {
                // An alternative that cannot be lowered alone stays
                // unguarded, which keeps arm order.
                if let Some(schema) = self.arm_guard(atom, current) {
                    default_origins::guard_arm(found, &contested, &schema, true);
                }
            }
        }
        arms.into_iter().flatten().collect()
    }

    /// `atom`, written in `current`, lowered on its own as the guard of its
    /// alternative.
    fn arm_guard(&self, atom: &PropertyAtom, current: &Namespace) -> Option<Arc<Value>> {
        let NamespaceSource::Files { schema_roots, context } = &self.source else {
            return None;
        };
        let source = NamespaceSource::Files { schema_roots: schema_roots.clone(), context: context.clone() };
        let types = SchemaShape { properties: current.named_types.properties.clone(), ..SchemaShape::default() };
        let mut shape = SchemaShape::default();
        shape.properties.insert(default_origins::GUARD_KEY.to_string(), PropertyDef::Single(atom.clone()));
        let mut definitions = DefinitionTable::default();
        let (schema, ..) = expand_imports(
            SchemaRoot::Single(shape),
            Some(&types),
            &current.base_dir,
            current.key.clone(),
            &SchemaSourcePath::root(),
            source,
            Sharing::Off,
            &mut BTreeSet::new(),
            &mut definitions,
            &mut ExampleSites::default(),
            self.shipped,
        )
        .ok()?;
        to_json_schema_with_definitions(&schema, &definitions).ok().map(Arc::new)
    }

    /// [`Self::shape_default_files`] for one atom: the empty path is the
    /// atom's own default. A definition's declarations come before the use
    /// site's, as merged constraints keep the inherited default's origin. A
    /// list's items are under [`DEFAULT_FILES_ITEM`] (an item's own default
    /// too; the list's is the empty path). A definition already being walked
    /// (a cycle) is skipped.
    fn atom_default_files(&mut self, atom: &PropertyAtom, current: &Namespace, walk: &mut DefaultWalk) -> Vec<Found> {
        let mut value = match &atom.ty {
            TypeExpr::InlineObject(shape) => self.shape_default_files(shape, current, walk),
            TypeExpr::Union(arms) => self.union_default_files(arms, current, walk),
            TypeExpr::Imported { name, reference } => match self.resolve_namespace(reference, current, &SchemaSourcePath::root()) {
                Ok(target) => self.definition_default_files(&target, name, walk),
                Err(_) => Vec::new(),
            },
            // A position's defaults are under its index.
            TypeExpr::Tuple(tuple) => {
                let mut value = Vec::new();
                for (index, element) in tuple.elements.iter().enumerate() {
                    let found = self.union_default_files(def_atoms(&element.def), current, walk);
                    value.extend(found.into_iter().map(|found| found.under(&index.to_string())));
                }
                value
            }
            _ => Vec::new(),
        };
        let declares = |constraints: &[Constraint]| constraints.iter().any(|constraint| matches!(constraint, Constraint::Default(_)));
        // One alternative declaring a path twice (inherited, then at the use
        // site) keeps the inherited declaration.
        let declare = |value: &mut Vec<Found>| {
            if !value.iter().any(|found| found.path.is_empty()) {
                value.push(Found::declared(current.key.file().map(Path::to_path_buf)));
            }
        };
        if declares(&atom.constraints) {
            declare(&mut value);
        }
        if !atom.is_array {
            return value;
        }
        let mut out: Vec<Found> = value.into_iter().map(|found| found.under(DEFAULT_FILES_ITEM)).collect();
        if declares(&atom.array_constraints) {
            out.push(Found::declared(current.key.file().map(Path::to_path_buf)));
        }
        out
    }

    /// The defaults the named type `name` of `target` declares, relative to
    /// its value, found once per definition.
    fn definition_default_files(&mut self, target: &Namespace, name: &str, walk: &mut DefaultWalk) -> Vec<Found> {
        let frame = DefKey::new(target.key.clone(), name);
        if let Some(found) = walk.memo.get(&frame) {
            return found.clone();
        }
        let Some(def) = target.named_types.get(name) else {
            return Vec::new();
        };
        if walk.visiting.contains(&frame) {
            return Vec::new();
        }
        let atoms: Vec<PropertyAtom> = def_atoms(def).to_vec();
        walk.visiting.push(frame.clone());
        let found = self.union_default_files(&atoms, target, walk);
        walk.visiting.pop();
        walk.memo.insert(frame, found.clone());
        found
    }

    /// Expands the reference written at `path` in `current`.
    ///
    /// The definition is expanded in its own namespace, so a bare name inside
    /// it resolves in the file that defines it, and its inherited constraints
    /// keep the origin of the declaration that introduced them.
    fn expand_import(
        &mut self,
        reference: NamedReference,
        current: &Namespace,
        path: &SchemaSourcePath,
        context: Use,
    ) -> Result<ExpandedDef, SchemaError> {
        if self.stack.len() >= MAX_IMPORT_DEPTH {
            return Err(SchemaError::ImportCycle {
                chain: format!(
                    "named-type import expansion exceeded {MAX_IMPORT_DEPTH} levels near \
                     `{}@{}`",
                    reference.name, reference.reference
                ),
            });
        }

        let target = self.resolve_namespace(&reference.reference, current, path)?;
        let site = SchemaReferenceSite {
            source: current.key.source_id(),
            path: path.clone(),
        };
        let Some(def) = target.named_types.get(&reference.name) else {
            // A missing named type is a resolution error, not a grammar error:
            // the reference parsed fine, its namespace simply does not define it.
            return Err(SchemaError::UnknownNamedType {
                name: reference.name,
                namespace: target.key.source_id(),
                site,
            });
        };

        let frame = DefKey::new(target.key.clone(), reference.name.clone());
        let definition_path = target.named_types.root.property(reference.name.as_str());
        let definition = SchemaReferenceSite {
            source: target.key.source_id(),
            path: definition_path.clone(),
        };
        if self.cyclic.contains(&frame) {
            self.reach(&frame, &target);
            return self.recursive_use(frame, reference, &site, &definition);
        }
        let mut base = self.inline_base(&frame, def, &target, &definition_path, &reference.name, context.force_inline)?;
        if !context.force_inline && self.shared.contains(&frame) && self.can_reference(&frame, &base, &reference, context.as_arm) {
            self.reach_shared(&frame, &target, &base);
            return self.recursive_use(frame, reference, &site, &definition);
        }
        if !context.force_inline && !self.alias_use_keeps_reference(&base, &reference, context.as_arm) {
            base = self.inline_base(&frame, def, &target, &definition_path, &reference.name, true)?;
        }
        self.apply_postfix(base, reference, &site, &definition)
    }

    /// The expansion of `def`, the definition `frame`, before any use-site
    /// postfix, from the cache when an earlier use expanded it. With
    /// `force_inline`, a top-level alias chain into shared definitions is
    /// inlined through to its end rather than ending in a reference.
    fn inline_base(
        &mut self,
        frame: &DefKey,
        def: &PropertyDef,
        target: &Namespace,
        definition_path: &SchemaSourcePath,
        name: &str,
        force_inline: bool,
    ) -> Result<ExpandedDef, SchemaError> {
        if let Some(expanded) = self.expanded_cache.get(frame)
            && !(force_inline && self.shared_alias_target(expanded).is_some())
        {
            return Ok(expanded.clone());
        }
        if force_inline && let Some(expanded) = self.forced_cache.get(frame) {
            return Ok(expanded.clone());
        }
        // Admission rejected every cycle that does not pass through a
        // cyclic definition, so this guards an invariant.
        if self.stack.contains(frame) {
            return Err(SchemaError::ImportCycle {
                chain: self.describe_cycle(name),
            });
        }
        self.stack.push(frame.clone());
        // Cloned only here: a cached expansion never reads the body.
        let base = match def.clone() {
            PropertyDef::Single(atom) => {
                self.force_inline = force_inline;
                self.expand_atom(atom, target, definition_path)?
            }
            PropertyDef::Union(arms) => self.expand_union_arms(arms, target, definition_path)?.into_expanded(),
        };
        self.stack.pop();

        let base = self.rehome_definition(base, &target.key, definition_path)?;
        let cache = if force_inline { &mut self.forced_cache } else { &mut self.expanded_cache };
        cache.insert(frame.clone(), base.clone());
        Ok(base)
    }

    /// Rehomes a definition expanded from `namespace` for use elsewhere:
    /// stamps its slots with the file it was written in (a slot evaluates in
    /// its defining file's context), and pins its examples when that file is
    /// a schema file (see [`Self::rehome_examples`]); other namespaces have
    /// none to pin.
    fn rehome_definition(
        &mut self,
        mut base: ExpandedDef,
        namespace: &DefNamespace,
        path: &SchemaSourcePath,
    ) -> Result<ExpandedDef, SchemaError> {
        if let Some(file) = namespace.file() {
            match &mut base {
                ExpandedDef::Single(atom, _) => crate::slots::stamp_atom_origin(atom, file),
                ExpandedDef::Union(arms) => arms.iter_mut().for_each(|atom| crate::slots::stamp_atom_origin(atom, file)),
            }
        }
        match namespace {
            DefNamespace::File(file) | DefNamespace::FileRootUnionArm(file, _) => {
                self.rehome_examples(base, &file.clone(), path).map_err(|error| self.written_in_import(namespace, error))
            }
            // An embedded definition's examples are rejected once the
            // embedded schema is lowered (`prepare_embedded_schema`).
            DefNamespace::InlineRoot
            | DefNamespace::RootUnionArm(_)
            | DefNamespace::TriggerPayload(_)
            | DefNamespace::TriggerPayloadUnionArm(..)
            | DefNamespace::Embedded(_)
            | DefNamespace::Shipped(_) => Ok(base),
        }
    }

    /// `error`, raised by a reference written in `namespace`, as a failure of
    /// that file when it is one this expansion imported: a host then reports
    /// the reference where it is written, in the imported file, instead of
    /// in the document being prepared. A reference the document itself
    /// wrote is returned unchanged.
    fn written_in_import(&self, namespace: &DefNamespace, error: SchemaError) -> SchemaError {
        match namespace {
            DefNamespace::File(file) | DefNamespace::FileRootUnionArm(file, _) if self.namespace_cache.contains_key(file) => {
                match error {
                    SchemaError::BundleBoundary { .. }
                    | SchemaError::NoMatch { .. }
                    | SchemaError::Unresolved { .. }
                    | SchemaError::RemoteUnsupported { .. }
                    | SchemaError::BareNameSiblingExists { .. }
                    | SchemaError::InvalidExample { .. }
                    | SchemaError::NotASchemaDocument { .. }
                    | SchemaError::UnsupportedJsonDialect { .. }
                    | SchemaError::InvalidJsonSchema { .. } => {
                        SchemaError::ReferencedSchema { path: file.clone(), source: Box::new(error) }
                    }
                    other => other,
                }
            }
            _ => error,
        }
    }

    /// Pins the `example(...)` references of a definition inlined from
    /// `file` to the paths they name from that file.
    ///
    /// Examples are resolved after conversion against the top-level schema's
    /// directory (`resolve_document_examples`), which is the wrong anchor for
    /// a definition authored elsewhere. Each reference is resolved here,
    /// through the same ladder, from `file`'s directory (`this` is `file`),
    /// and replaced by the resolved absolute path, which resolves to itself
    /// from any directory. A missing example fails here with the error the
    /// later pass would have raised.
    ///
    /// `path` is the definition's declaration in `file`: each reference is
    /// recorded as written there, at the declaration holding it, for the
    /// later pass and for a failure here ([`SchemaError::reference_site`]).
    fn rehome_examples(&mut self, base: ExpandedDef, file: &Path, path: &SchemaSourcePath) -> Result<ExpandedDef, SchemaError> {
        let NamespaceSource::Files { schema_roots, context } = &self.source else {
            unreachable!("a file namespace is only loaded from the file source")
        };
        let searched = &mut self.searched;
        let gate = self.template_gate.as_ref();
        let base_dir = file.parent().unwrap_or_else(|| Path::new("."));
        let source = SchemaSourceId::File(file.to_path_buf());
        let mut examples = ExampleRehome { base_dir, this_file: Some(file), schema_roots, request_context: context, searched, gate, sites: Some(&mut self.example_sites) };
        Ok(match base {
            ExpandedDef::Single(mut atom, provenance) => {
                examples.rehome(&mut atom, Some(&SchemaReferenceSite { source, path: path.clone() }))?;
                ExpandedDef::Single(atom, provenance)
            }
            ExpandedDef::Union(mut arms) => {
                for (index, atom) in arms.iter_mut().enumerate() {
                    examples.rehome(atom, Some(&SchemaReferenceSite { source: source.clone(), path: path.union_arm(index) }))?;
                }
                ExpandedDef::Union(arms)
            }
        })
    }

    /// Resolves the namespace named on the right of `@`. `this` targets the
    /// current namespace, and `<namespace><stem>` (Darkmatter's
    /// `darkmatter:<stem>`) a shipped partial of the host's reserved
    /// namespace ([`ShippedSources`]); a reference written inside a shipped
    /// partial resolves lexically among the shipped documents. Any other value
    /// is a `biscuit-file` reference resolved relative to `current.base_dir`
    /// (mirroring `$schema` file-ref resolution). Bare-name references (no
    /// path component) resolve against the schema-root context nearest-first
    /// when roots are configured (Phase 3).
    ///
    /// `at` is the path, in `current`, of the declaration that wrote the
    /// reference: a failure to select its file carries it as the
    /// reference's site ([`SchemaError::reference_site`]).
    fn resolve_namespace(
        &mut self,
        reference: &str,
        current: &Namespace,
        at: &SchemaSourcePath,
    ) -> Result<Namespace, SchemaError> {
        let written = || SchemaReferenceSite { source: current.key.source_id(), path: at.clone() };
        let trimmed = reference.trim();
        if trimmed == "this" {
            return Ok(Namespace {
                key: current.key.clone(),
                base_dir: current.base_dir.clone(),
                named_types: Arc::clone(&current.named_types),
            });
        }
        if let Some(stem) = self.shipped.reserved_stem(trimmed) {
            let document = self.shipped.partial(stem).ok_or_else(|| SchemaError::NoMatch {
                reference: trimmed.to_string(),
                bare_name: false,
                site: Some(Box::new(written())),
            })?;
            return self.shipped_namespace(document.path);
        }
        if let DefNamespace::Shipped(importer) = &current.key {
            let target = embedded::resolve_path(importer, reference).map_err(|reason| SchemaError::SchemaDocument {
                path: PathBuf::from(importer),
                message: format!("embedded import `{trimmed}`: {reason}"),
                source: None,
                span: None,
                parser_message: None,
            })?;
            let document = embedded::find(self.shipped.documents(), &target).ok_or_else(|| SchemaError::SchemaDocument {
                path: PathBuf::from(importer),
                message: format!("embedded import `{trimmed}`: `{target}` is not a shipped schema document"),
                source: None,
                span: None,
                parser_message: None,
            })?;
            return self.shipped_namespace(document.path);
        }
        let (path, canonical) = match &self.source {
            NamespaceSource::Files { schema_roots, context } => {
                let site = (reference.to_string(), current.base_dir.clone());
                if let Some(selected) = self.selected_files.get(&site) {
                    self.searched.extend(selected.probed.iter().cloned());
                    (selected.path.clone(), selected.canonical.clone())
                } else {
                    let mut probed = BTreeSet::new();
                    let selected = match &self.template_gate {
                        Some(gate) => gated_schema_file_path(gate, reference, &current.base_dir, schema_roots, context, &mut probed),
                        None => named_type_file_path(reference, &current.base_dir, schema_roots, context, &mut probed),
                    };
                    self.searched.extend(probed.iter().cloned());
                    let path = selected.map_err(|error| self.written_in_import(&current.key, error.written_at(written)))?;
                    let canonical = canonical_path(&path);
                    self.selected_files.insert(
                        site,
                        SelectedFile {
                            path: path.clone(),
                            canonical: canonical.clone(),
                            probed: probed.into_iter().collect(),
                        },
                    );
                    (path, canonical)
                }
            }
            NamespaceSource::Embedded { documents, bundle, mode } => {
                let (documents, bundle, mode) = (*documents, *bundle, *mode);
                let DefNamespace::Embedded(importer) = &current.key else {
                    unreachable!("an embedded expansion holds only embedded namespaces")
                };
                return self
                    .resolve_embedded_namespace(documents, bundle, importer, reference, mode, &written)
                    .map_err(|error| error.written_at(written));
            }
        };

        self.dependencies.insert(canonical.clone());
        // A returned definition's import is admitted before its text is used
        // from anywhere: this engine's cache, the process memo, a buffer, or
        // the disk. Its bytes are read, and reported, here.
        let gated_bytes = match &self.template_gate {
            Some(gate) if !self.namespace_cache.contains_key(&canonical) => Some(gate.read(&path)?),
            Some(gate) => {
                gate.admit(&path, crate::slots::SchemaReadKind::Content)?;
                None
            }
            None => None,
        };
        // Reuse an already-loaded namespace for this file: multiple import sites
        // targeting the same file (`A@types.yaml`, `B@types.yaml`, …) otherwise
        // re-read and re-parse it once each.
        if let Some(cached) = self.namespace_cache.get(&canonical) {
            return Ok(Namespace {
                key: DefNamespace::File(canonical),
                base_dir: cached.base_dir.clone(),
                named_types: Arc::clone(&cached.named_types),
            });
        }
        // A listed file that cannot serve as a types library is refused at
        // the import that named it, in the file that wrote the import.
        let named_types = match gated_bytes {
            Some(bytes) => load_named_types_from(&path, Ok(bytes)),
            None => load_named_types(&path),
        }
        .map_err(|error| self.written_in_import(&current.key, error.refused_at(&path, written)))?;
        let base_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        self.namespace_cache.insert(
            canonical.clone(),
            CachedNamespace {
                base_dir: base_dir.clone(),
                named_types: Arc::clone(&named_types),
            },
        );
        Ok(Namespace {
            key: DefNamespace::File(canonical),
            base_dir,
            named_types,
        })
    }

    /// Resolves `reference`, written in the embedded document `importer`,
    /// against the embedded table only. The target is recorded as a virtual
    /// path, the embedded expansion's read set; it is never a file
    /// dependency edge, since embedded documents are immutable build inputs.
    ///
    /// `written` is the declaration that wrote `reference`: a document that
    /// cannot serve as a types library is refused there.
    fn resolve_embedded_namespace(
        &mut self,
        documents: &[EmbeddedDocument<'_>],
        bundle: &str,
        importer: &str,
        reference: &str,
        mode: PreparationMode<'_>,
        written: &dyn Fn() -> SchemaReferenceSite,
    ) -> Result<Namespace, SchemaError> {
        let invalid = |reason: String| SchemaError::SchemaDocument {
            path: PathBuf::from(importer),
            message: format!("embedded import `{}`: {reason}", reference.trim()),
            source: None,
            span: None,
            parser_message: None,
        };
        let target = if bundle.is_empty() {
            embedded::resolve_path(importer, reference)
        } else {
            embedded::resolve_bundle_path(bundle, importer, reference)
        }
        .map_err(invalid)?;
        self.dependencies.insert(PathBuf::from(&target));
        let named_types = match self.embedded_cache.get(&target) {
            Some(cached) => Arc::clone(cached),
            None => {
                let document = embedded::find(documents, &target).ok_or_else(|| {
                    invalid(format!("`{target}` is not an embedded schema document"))
                })?;
                let named_types = Arc::new(
                    named_types_from_text_in(document.text, Path::new(document.path), mode)
                        .map_err(|error| error.refused_at(Path::new(document.path), written))?,
                );
                self.embedded_cache.insert(target.clone(), Arc::clone(&named_types));
                named_types
            }
        };
        Ok(Namespace {
            key: DefNamespace::Embedded(target),
            base_dir: PathBuf::new(),
            named_types,
        })
    }

    /// The shipped partial registered at `path` as a namespace. An embedded
    /// expansion records it in its read set; a disk expansion records no
    /// dependency edge, since a shipped document is an immutable build input
    /// and names no host file.
    fn shipped_namespace(&mut self, path: &str) -> Result<Namespace, SchemaError> {
        let mode = match self.source {
            NamespaceSource::Embedded { mode, .. } => {
                self.dependencies.insert(PathBuf::from(path));
                mode
            }
            NamespaceSource::Files { .. } => PreparationMode::Runtime,
        };
        let named_types = match self.shipped_cache.get(path) {
            Some(cached) => Arc::clone(cached),
            None => {
                let named_types = shipped_named_types(self.shipped, path, mode)?;
                self.shipped_cache.insert(path.to_string(), Arc::clone(&named_types));
                named_types
            }
        };
        Ok(Namespace {
            key: DefNamespace::Shipped(path.to_string()),
            base_dir: PathBuf::new(),
            named_types,
        })
    }

    /// Renders the current expansion stack as a `a -> b -> a` chain for the
    /// cycle-error message.
    fn describe_cycle(&self, repeat: &str) -> String {
        let mut parts: Vec<&str> = self.stack.iter().map(|frame| frame.name.as_str()).collect();
        parts.push(repeat);
        parts.join(" -> ")
    }
}

/// The parsed named types of each shipped partial, shared by every
/// expansion in the process: a shipped document is compiled in, so its parse
/// never changes. Keyed by path and text address, so two hosts' tables never
/// share an entry. Failures are not kept.
#[allow(clippy::type_complexity)]
static SHIPPED_NAMED_TYPES: std::sync::LazyLock<std::sync::Mutex<HashMap<(&'static str, usize), Arc<NamedTypes>>>> =
    std::sync::LazyLock::new(Default::default);

/// A schema document's top-level named types, unexpanded.
pub(crate) struct NamedTypes {
    pub(crate) properties: IndexMap<String, PropertyDef>,
    pub(crate) root: SchemaSourcePath,
}

impl std::ops::Deref for NamedTypes {
    type Target = IndexMap<String, PropertyDef>;

    fn deref(&self) -> &Self::Target {
        &self.properties
    }
}

/// Empties the process-wide named-type parse memos (see
/// [`crate::reset_process_caches_for_bench`]).
pub(crate) fn reset_process_caches() {
    SHIPPED_NAMED_TYPES.lock().expect("shipped partial memo poisoned").clear();
    FILE_NAMED_TYPES.lock().expect("named-type file memo poisoned").clear();
}

/// The named types of the shipped partial registered at `path`.
///
/// At run time an accepted shipped artifact serves the table when the host
/// attached one ([`ShippedSources::with_prepared`]) and the documents it
/// carries are the ones the artifact was prepared from; otherwise the
/// partial is parsed once per process. A generation
/// ([`PreparationMode::Uncached`]) parses it every time.
fn shipped_named_types(
    shipped: ShippedSources,
    path: &str,
    mode: PreparationMode<'_>,
) -> Result<Arc<NamedTypes>, SchemaError> {
    let document = embedded::find(shipped.documents(), path).expect("the caller found the shipped document");
    if let PreparationMode::Uncached(_) = mode {
        return named_types_from_text_in(document.text, Path::new(document.path), mode).map(Arc::new);
    }
    if let Some(table) = shipped
        .prepared()
        .and_then(|descriptor| (descriptor.provider)())
        .and_then(|prepared| prepared.table(shipped.documents(), path))
    {
        return Ok(table);
    }
    let key = (document.path, document.text.as_ptr() as usize);
    if let Some(cached) = SHIPPED_NAMED_TYPES.lock().expect("shipped partial memo poisoned").get(&key) {
        return Ok(Arc::clone(cached));
    }
    crate::note_work!(ShippedRuntimePreparation);
    let named_types = Arc::new(named_types_from_text(document.text, Path::new(document.path))?);
    SHIPPED_NAMED_TYPES
        .lock()
        .expect("shipped partial memo poisoned")
        .insert(key, Arc::clone(&named_types));
    Ok(named_types)
}

/// The file an explicit named-type reference (`Name@reference`) selects,
/// through [`select_schema_file`] from `base_dir` (the directory of the schema
/// that wrote the reference), adding every probed location to `searched`.
fn named_type_file_path(
    reference: &str,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<PathBuf, SchemaError> {
    let selection = select_schema_file(reference, base_dir, schema_roots, request_context);
    searched.extend(selection.attempted.iter().cloned());
    selection.into_result()
}

/// [`named_type_file_path`] for a template type's returned definition: `gate`
/// admits each location immediately before the ordered selection probes it,
/// so a location the first-match search never reaches is never asked about,
/// and each probe is reported to it afterward, found or not, also when a
/// later refusal stopped the search.
fn gated_schema_file_path(
    gate: &crate::slots::reads::ReadGate,
    reference: &str,
    base_dir: &Path,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<PathBuf, SchemaError> {
    let admit = |path: &Path| gate.admit(path, crate::slots::SchemaReadKind::Probe);
    let selection = match select::select_schema_file_checked(reference, base_dir, schema_roots, request_context, &admit) {
        Ok(selection) => selection,
        Err(refused) => {
            for probed in &refused.attempted {
                gate.observe(probed, crate::slots::SchemaReadKind::Probe, None, false);
            }
            searched.extend(refused.attempted);
            return Err(*refused.error);
        }
    };
    let found = match &selection.outcome {
        SelectionOutcome::Found(path) => Some(path.as_path()),
        SelectionOutcome::SiblingOnly { .. } | SelectionOutcome::Missing { .. } | SelectionOutcome::Failed(_) => None,
    };
    for probed in &selection.attempted {
        gate.observe(probed, crate::slots::SchemaReadKind::Probe, None, Some(probed.as_path()) == found);
    }
    // The sibling beside the referencing document is checked only after
    // every schema root missed a bare name.
    match &selection.outcome {
        SelectionOutcome::SiblingOnly { sibling, .. } => {
            gate.observe(sibling, crate::slots::SchemaReadKind::Probe, None, true);
        }
        SelectionOutcome::Missing { bare_name: true, .. } => {
            gate.observe(&base_dir.join(reference.trim()), crate::slots::SchemaReadKind::Probe, None, false);
        }
        _ => {}
    }
    searched.extend(selection.attempted.iter().cloned());
    selection.into_result()
}

/// One pass that rewrites `example(...)` references to the paths they
/// resolve to from `base_dir` (see [`ImportEngine::rehome_examples`]).
///
/// With a `gate` (a template type's returned definition), each location is
/// admitted immediately before the selection probes it and the selected file
/// before it is read and reported here; the read at lowering is the same
/// path.
pub(crate) struct ExampleRehome<'a> {
    pub(crate) base_dir: &'a Path,
    pub(crate) this_file: Option<&'a Path>,
    pub(crate) schema_roots: &'a [PathBuf],
    pub(crate) request_context: &'a FileResolutionContext,
    pub(crate) searched: &'a mut BTreeSet<PathBuf>,
    pub(crate) gate: Option<&'a crate::slots::reads::ReadGate>,
    /// Where each rewritten reference's writer is recorded, when a later
    /// pass loads the examples ([`ExampleSites`]).
    pub(crate) sites: Option<&'a mut ExampleSites>,
}

impl ExampleRehome<'_> {
    /// Rewrites every `example(...)` reference in `atom`, the declaration
    /// at `site`, including those of nested inline-object properties, union
    /// arms, tuple elements, and the tuple spread. A path that is not valid
    /// UTF-8 cannot be spelled as a reference and is left as authored. A
    /// reference that fails to select its file fails with the declaration
    /// holding it as its site; with no `site` (a template type's returned
    /// definition, written in no file), none is recorded.
    pub(crate) fn rehome(&mut self, atom: &mut PropertyAtom, site: Option<&SchemaReferenceSite>) -> Result<(), SchemaError> {
        for constraint in atom
            .constraints
            .iter_mut()
            .chain(atom.array_constraints.iter_mut())
        {
            if let Constraint::Example(references) = constraint {
                for reference in references.iter_mut() {
                    let path = self
                        .example_path(reference)
                        .map_err(|error| match site {
                            Some(site) => error.written_at(|| site.clone()),
                            None => error,
                        })?;
                    bundle::note_rehomed(&path);
                    if let Some(resolved) = path.to_str() {
                        if let (Some(sites), Some(site)) = (self.sites.as_deref_mut(), site) {
                            // An arm inlined from another file was already
                            // rehomed there, by the declaration that wrote it.
                            if resolved == reference.as_str() {
                                sites.carried(resolved, site);
                            } else {
                                sites.read(resolved, site);
                            }
                        }
                        *reference = resolved.to_string();
                    }
                }
            }
        }
        fn def_atoms(def: &mut PropertyDef, path: SchemaSourcePath) -> Vec<(&mut PropertyAtom, SchemaSourcePath)> {
            match def {
                PropertyDef::Single(inner) => vec![(inner, path)],
                PropertyDef::Union(arms) => arms.iter_mut().enumerate().map(|(index, arm)| (arm, path.union_arm(index))).collect(),
            }
        }
        let path = site.map(|site| site.path.clone()).unwrap_or_default();
        let at = |path: SchemaSourcePath| site.map(|site| SchemaReferenceSite { source: site.source.clone(), path });
        match &mut atom.ty {
            // An arm inlined from another file was already rehomed there; its
            // absolute paths resolve to themselves.
            TypeExpr::Union(arms) => {
                for (index, arm) in arms.iter_mut().enumerate() {
                    self.rehome(arm, at(path.union_arm(index)).as_ref())?;
                }
            }
            TypeExpr::InlineObject(shape) => {
                let mut nested: Vec<(&mut PropertyAtom, SchemaSourcePath)> = Vec::new();
                for (name, def) in shape.properties.iter_mut() {
                    nested.extend(def_atoms(def, path.property(name.as_str())));
                }
                for pattern in shape.pattern_keys.iter_mut() {
                    nested.extend(def_atoms(&mut pattern.def, path.property(pattern_key_source_name(&pattern.key))));
                }
                for (atom, path) in nested {
                    self.rehome(atom, at(path).as_ref())?;
                }
            }
            TypeExpr::Tuple(tuple) => {
                let count = tuple.elements.len();
                for (index, element) in tuple.elements.iter_mut().enumerate() {
                    for (atom, path) in def_atoms(&mut element.def, path.union_arm(index)) {
                        self.rehome(atom, at(path).as_ref())?;
                    }
                }
                if let Some(spread) = tuple.spread.as_deref_mut() {
                    self.rehome(spread, at(path.union_arm(count)).as_ref())?;
                }
            }
            // A signature never lowers, so its parameters' examples are never
            // loaded; a function's own `example(file)` is in `constraints` above.
            TypeExpr::Primitive(_)
            | TypeExpr::Imported { .. }
            | TypeExpr::Ref(_)
            | TypeExpr::Function(_)
            | TypeExpr::Slot(_) => {}
        }
        Ok(())
    }

    /// The file `reference` names, admitted by the gate when there is one.
    fn example_path(&mut self, reference: &str) -> Result<PathBuf, SchemaError> {
        match self.gate {
            Some(gate) if reference.trim() != "this" => {
                let path = gated_schema_file_path(gate, reference, self.base_dir, self.schema_roots, self.request_context, self.searched)?;
                gate.read(&path)?;
                Ok(path)
            }
            _ => resolve_example_path(reference, self.base_dir, self.this_file, self.schema_roots, self.request_context, self.searched),
        }
    }
}

/// Canonicalizes `path` for stable cycle-detection identity, falling back to
/// the given path when canonicalization fails (it should not, since the path
/// was just resolved on disk).
pub fn canonical_path(path: &Path) -> PathBuf {
    if let Some(identity) = bundle::identity(path) {
        return identity;
    }
    biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Loads a standalone schema file's mapping payload as named types.
///
/// ## Errors
///
/// Returns [`SchemaError::NotASchemaDocument`] when the file is not a
/// standalone SimplifiedSchema envelope (raw JSON Schema, for instance), and
/// [`SchemaError::SchemaDocument`] for a root union or text that is not
/// UTF-8 — imports are only defined among a file's named types, so a raw
/// JSON Schema has none to offer.
fn load_named_types(path: &Path) -> Result<Arc<NamedTypes>, SchemaError> {
    let bytes = buffers::read(path).map_err(|source| SchemaError::Io {
        path: path.to_path_buf(),
        source,
    });
    load_named_types_from(path, bytes)
}

/// [`load_named_types`] over `path`'s bytes, already read.
fn load_named_types_from(path: &Path, bytes: Result<Vec<u8>, SchemaError>) -> Result<Arc<NamedTypes>, SchemaError> {
    let loaded = bytes.and_then(|bytes| read_named_types(path, &bytes));
    if loaded.is_err() {
        // The path's latest revision failed: drop its entry so the memo only
        // ever holds a table the file parsed to when last read.
        FILE_NAMED_TYPES.lock().expect("named-type file memo poisoned").remove(path);
    }
    loaded
}

/// Reads and hashes `path`, reusing its memo entry when the hash matches and
/// otherwise parsing and replacing the entry.
fn read_named_types(path: &Path, bytes: &[u8]) -> Result<Arc<NamedTypes>, SchemaError> {
    observed::read(path);
    let text = std::str::from_utf8(bytes).map_err(|error| SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: format!("not UTF-8 text: {error}"),
        source: None,
        span: None,
        parser_message: None,
    })?;
    let hash = biscuit_hash::xx_hash_bytes(bytes);
    if let Some(entry) = FILE_NAMED_TYPES.lock().expect("named-type file memo poisoned").get(path)
        && entry.hash == hash
    {
        return Ok(Arc::clone(&entry.table));
    }
    crate::note_work!(NamedTypeTableParse);
    let table = Arc::new(named_types_from_text(text, path)?);
    FILE_NAMED_TYPES.lock().expect("named-type file memo poisoned").insert(
        path.to_path_buf(),
        FileTable {
            hash,
            table: Arc::clone(&table),
        },
    );
    Ok(table)
}

/// The latest successfully parsed revision of each schema file an import
/// read, keyed by the path it was read from, so every payload and document
/// importing an unchanged file parses it once. The file is still read and
/// hashed on every use: an edit replaces the entry, and a failed read or
/// parse removes it and is never served from here. Entries are never evicted,
/// so memory grows with the distinct paths a process imports; a request
/// holding a superseded table keeps it alive through its own `Arc`.
static FILE_NAMED_TYPES: std::sync::LazyLock<std::sync::Mutex<HashMap<PathBuf, FileTable>>> =
    std::sync::LazyLock::new(Default::default);

/// One path's latest successful parse and the hash of the bytes it parsed.
struct FileTable {
    hash: u64,
    table: Arc<NamedTypes>,
}

/// The explicit `types` table, or the mapping payload when no separate table
/// exists; `path` identifies the document in errors.
fn named_types_from_text(text: &str, path: &Path) -> Result<NamedTypes, SchemaError> {
    named_types_from_text_in(text, path, PreparationMode::Runtime)
}

/// [`named_types_from_text`], admitting the document in `mode`.
pub(crate) fn named_types_from_text_in(
    text: &str,
    path: &Path,
    mode: PreparationMode<'_>,
) -> Result<NamedTypes, SchemaError> {
    let refused = |reason| SchemaError::NotASchemaDocument { path: path.to_path_buf(), reason, site: None };
    let Some(document) = parse_referenced_schema_document_with_mode(text, path, mode)? else {
        return Err(refused(if claims_trigger_envelope(text) {
            NotSchemaReason::TriggerEnvelope
        } else {
            NotSchemaReason::NoSchemaProperty
        }));
    };
    if let Some(types) = document.local_types {
        return Ok(NamedTypes { properties: types.properties, root: SchemaSourcePath::root().property("types") });
    }
    match document.declaration {
        SchemaDeclaration::Schema(SchemaRoot::Single(shape)) => Ok(NamedTypes { properties: shape.properties, root: SchemaSourcePath::root() }),
        SchemaDeclaration::Schema(SchemaRoot::Union(_)) => Err(refused(NotSchemaReason::RootUnionImport)),
        // A whole-file reference declares no named types of its own; imports
        // are defined only among a file's own top-level entries.
        SchemaDeclaration::Reference(_) => Err(refused(NotSchemaReason::ReferenceImport)),
    }
}

// ── Use-site constraint merging ─────────────────────────────────────────────

/// A constraint paired with the declaration that authored it.
type Tagged = (Constraint, SchemaConstraintOrigin);

/// The reference a merge belongs to, for contradiction errors.
struct MergeSite<'a> {
    name: &'a str,
    site: &'a SchemaReferenceSite,
}

impl MergeSite<'_> {
    fn conflict(
        &self,
        kind: SchemaConstraintConflictKind,
        constraints: Vec<Tagged>,
    ) -> SchemaError {
        let mut constraints = constraints
            .into_iter()
            .map(|(constraint, origin)| SchemaConstraintParticipant { origin, constraint })
            .collect::<Vec<_>>();
        locate_origin_spans(constraints.iter_mut().map(|participant| &mut participant.origin));
        SchemaError::ConstraintConflict {
            name: self.name.to_string(),
            kind,
            site: self.site.clone(),
            constraints,
        }
    }
}

/// Fills the span of each origin authored in a schema file by re-reading and
/// re-projecting that file. Runs only on the error path. A file that can no
/// longer be read or projected leaves its spans `None`; the error being built
/// still names the file, path, and keyword.
fn locate_origin_spans<'a>(origins: impl Iterator<Item = &'a mut SchemaConstraintOrigin>) {
    let mut documents: HashMap<PathBuf, Option<(String, SchemaSourceMap)>> = HashMap::new();
    for origin in origins {
        let SchemaSourceId::File(path) = &origin.source else {
            continue;
        };
        if origin.span.is_some() {
            continue;
        }
        let document = documents.entry(path.clone()).or_insert_with(|| {
            let text = String::from_utf8(buffers::read(path).ok()?).ok()?;
            let model = parse_standalone_schema_document(&text, path).ok()??;
            let source_map = model.resolution_source_map();
            Some((text, source_map))
        });
        if let Some((text, source_map)) = document {
            origin.span =
                source_map.constraint_span(text, &origin.path, &origin.keyword, origin.occurrence);
        }
    }
}

/// Applies the use-site postfix (`[]`, `(constraints)`, `-> description`) of
/// `reference` to its expanded definition.
///
/// The definition is inherited verbatim when the use site adds no postfix.
/// A postfix over a [`UnionTarget`] (a union definition or a postfixed union
/// alias) is applied by [`apply_union_postfix`]. Over a single atom, use-site constraints are
/// interpreted against the resolved target and merged with the inherited
/// ones (Decided 4):
///
/// - A use-site `min`/`max` counts characters on a `string` target and items
///   on a target that is already an array, whose postfix addresses the
///   container; `suggest` candidates there still describe items.
/// - Repeated bounds of one kind keep the stricter value; a lower bound above
///   the upper bound is a [`SchemaError::ConstraintConflict`]. For an inline
///   object, `$constraints` key bounds and postfix key bounds are one scope.
/// - Flags are idempotent; every distinct `pattern`, every `match` group, and
///   every example is kept, inherited first.
/// - Repeated `scheme` lists intersect and repeated defaults must be equal.
/// - Item constraints and the constraints of a container added by `Name[]`
///   never merge with each other.
fn apply_import_postfix(
    base: ExpandedDef,
    reference: NamedReference,
    site: &SchemaReferenceSite,
    definition: &SchemaReferenceSite,
) -> Result<ExpandedDef, SchemaError> {
    if !reference.is_array
        && reference.constraints.is_empty()
        && reference.array_constraints.is_empty()
        && reference.description.is_none()
    {
        return Ok(base);
    }

    let (base_atom, base_provenance) = match UnionTarget::of(base) {
        Ok(target) => return apply_union_postfix(target, reference, site, definition),
        Err((atom, provenance)) => (*atom, provenance),
    };
    let NamedReference {
        name,
        reference,
        is_array,
        mut constraints,
        array_constraints,
        description,
    } = reference;

    // `alphanumeric` options belong to the target's identity, not to its
    // constraints: a use site may repeat them exactly but never change them.
    if constraints.iter().any(|constraint| matches!(constraint, Constraint::Options(_))) {
        let (use_value_origins, _) =
            authored_origins(&constraints, &array_constraints, &site.source, &site.path);
        let (options, rest): (Vec<_>, Vec<_>) = constraints
            .into_iter()
            .zip(use_value_origins)
            .partition(|(constraint, _)| matches!(constraint, Constraint::Options(_)));
        constraints = rest.into_iter().map(|(constraint, _)| constraint).collect();
        check_use_site_options(
            &base_atom,
            &base_provenance,
            options,
            &MergeSite { name: &name, site },
            definition,
            &reference,
        )?;
    }

    // Only a union target gives a list before `[]` a meaning (its property
    // markers); item constraints on a single named type are not supported.
    if is_array && let Some(first) = constraints.first() {
        return Err(SchemaError::Convert {
            property: site.path.to_string(),
            message: format!(
                "constraint `{}` before `[]` is not valid on the named type `{name}@{reference}`; \
                 only a named union accepts `required`, `generated`, `isolated`, or `eager` there, and \
                 constraints after `[]` apply to the list",
                first.keyword()
            ),
            cause: None,
        });
    }

    if is_array && array_constraints.iter().any(is_suggestion_list) {
        return Err(SchemaError::Grammar {
            property: name.to_string(),
            message: "`suggest` is not valid at the array level".into(),
            span: array_constraints.iter().find_map(suggestion_list_span).unwrap_or(0..0),
            related: Vec::new(),
            fault: crate::GrammarRule::OptionNotValid.option("suggest").list(true),
        });
    }

    if constraints.iter().any(is_suggestion_list) {
        let TypeExpr::Primitive(
            ty @ (SimplifiedType::String | SimplifiedType::Number | SimplifiedType::Alphanumeric),
        ) = &base_atom.ty
        else {
            return Err(SchemaError::Grammar {
                property: name.to_string(),
                message: format!(
                    "`suggest` on imported type `{name}@{reference}` requires an exact `string`, `number`, or `alphanumeric` target"
                ),
                span: constraints.iter().find_map(suggestion_list_span).unwrap_or(0..0),
                related: Vec::new(),
                fault: crate::GrammarRule::OptionNotValid.option("suggest").ty(format!("{name}@{reference}")),
            });
        };
        for constraint in &mut constraints {
            match constraint {
                Constraint::Suggest(candidates) => {
                    super::simplified::grammar::reinterpret_suggestion_candidates(candidates, *ty, &name)?;
                }
                Constraint::Dynamic(list) if list.kind == DynamicKind::Suggest => {
                    super::simplified::grammar::reinterpret_dynamic_suggestions(list, *ty);
                }
                _ => {}
            }
        }
    }

    let suggestion_count = base_atom
        .constraints
        .iter()
        .chain(constraints.iter())
        .filter(|constraint| is_suggestion_list(constraint))
        .count();
    if suggestion_count > 1 {
        let span = constraints.iter().find_map(suggestion_list_span).unwrap_or(0..0);
        return Err(SchemaError::Grammar {
            property: name.to_string(),
            message: "a property definition may contain at most one `suggest` constraint".into(),
            span,
            related: Vec::new(),
            fault: crate::GrammarRule::Duplicate.at(crate::GrammarConstruct::Suggest),
        });
    }

    let property = site.path.to_string();
    let merge_site = MergeSite { name: &name, site };
    let (use_value_origins, use_array_origins) =
        authored_origins(&constraints, &array_constraints, &site.source, &site.path);
    let use_site: Vec<Tagged> = constraints
        .into_iter()
        .zip(use_value_origins)
        .chain(array_constraints.into_iter().zip(use_array_origins))
        .collect();

    let PropertyAtom {
        mut ty,
        is_array: base_is_array,
        constraints: base_value,
        array_constraints: base_array,
        description: base_description,
    } = base_atom;
    let AtomProvenance {
        value: base_value_origins,
        array: base_array_origins,
        shape: mut shape_origins,
    } = base_provenance;
    let inherited_value: Vec<Tagged> = base_value.into_iter().zip(base_value_origins).collect();
    let inherited_array: Vec<Tagged> = base_array.into_iter().zip(base_array_origins).collect();

    let (value, array) = if is_array {
        if base_is_array {
            return Err(SchemaError::Convert {
                property: name.to_string(),
                message: format!(
                    "cannot apply `[]` to the already-array named type `{name}@{reference}`"
                ),
                cause: None,
            });
        }
        // `Name[](c)`: the constraint list follows `[]`, was parsed at the array
        // level, and applies to the new container (a list before `[]` was
        // rejected above). The inherited constraints stay on the items.
        (inherited_value, merge_constraints(Vec::new(), use_site, &merge_site)?)
    } else if base_is_array {
        let (items, container): (Vec<Tagged>, Vec<Tagged>) = use_site
            .into_iter()
            .partition(|(constraint, _)| is_suggestion_list(constraint));
        let container = reinterpret_bounds(container, CountedBound::Items, &property)?;
        (
            merge_constraints(inherited_value, items, &merge_site)?,
            merge_constraints(inherited_array, container, &merge_site)?,
        )
    } else {
        match &mut ty {
            TypeExpr::InlineObject(shape) => {
                // `$constraints` and postfix key bounds are one scope. The
                // winners go back to the shape so the converter, which applies
                // the shape's then the atom's key bounds, sees exactly one of
                // each.
                let shape_tagged: Vec<Tagged> = std::mem::take(&mut shape.constraints)
                    .into_iter()
                    .zip(std::mem::take(&mut shape_origins))
                    .collect();
                let (shape_keys, shape_other): (Vec<Tagged>, Vec<Tagged>) =
                    shape_tagged.into_iter().partition(|(c, _)| is_key_bound(c));
                let inherited = shape_keys.into_iter().chain(inherited_value).collect();
                let merged = merge_constraints(inherited, use_site, &merge_site)?;
                let (keys, value): (Vec<Tagged>, Vec<Tagged>) =
                    merged.into_iter().partition(|(c, _)| is_key_bound(c));
                (shape.constraints, shape_origins) = shape_other.into_iter().chain(keys).unzip();
                (value, inherited_array)
            }
            TypeExpr::Primitive(SimplifiedType::String | SimplifiedType::Alphanumeric) => {
                let use_site = reinterpret_bounds(use_site, CountedBound::Length, &property)?;
                (merge_constraints(inherited_value, use_site, &merge_site)?, inherited_array)
            }
            _ => (merge_constraints(inherited_value, use_site, &merge_site)?, inherited_array),
        }
    };
    let (value, array) = reconcile_property_defaults(value, array, &merge_site)?;

    let (constraints, value_origins) = value.into_iter().unzip();
    let (array_constraints, array_origins) = array.into_iter().unzip();
    Ok(ExpandedDef::Single(
        Box::new(PropertyAtom {
            ty,
            is_array: is_array || base_is_array,
            constraints,
            array_constraints,
            description: description.or(base_description),
        }),
        AtomProvenance {
            value: value_origins,
            array: array_origins,
            shape: shape_origins,
        },
    ))
}

/// A resolved definition whose value is one of a union's alternatives.
///
/// The target is a union however expansion represented it: the arms of a
/// union definition, or the non-array union atom an earlier postfixed alias
/// (`R: U(required)`, `D: U -> text`) produced. The alias's markers keep
/// their origins and, with its description, are inherited by every later
/// reference.
struct UnionTarget {
    arms: Vec<PropertyAtom>,
    value: Vec<Tagged>,
    array: Vec<Tagged>,
    description: Option<String>,
}

impl UnionTarget {
    /// Splits a union target from `base`, or returns the single atom (an
    /// array of a union included) for the ordinary single-type rules.
    fn of(base: ExpandedDef) -> Result<Self, (Box<PropertyAtom>, AtomProvenance)> {
        match base {
            ExpandedDef::Union(arms) => Ok(Self {
                arms,
                value: Vec::new(),
                array: Vec::new(),
                description: None,
            }),
            ExpandedDef::Single(atom, provenance) => match *atom {
                PropertyAtom {
                    ty: TypeExpr::Union(arms),
                    is_array: false,
                    constraints,
                    array_constraints,
                    description,
                } => Ok(Self {
                    arms,
                    value: constraints.into_iter().zip(provenance.value).collect(),
                    array: array_constraints.into_iter().zip(provenance.array).collect(),
                    description,
                }),
                atom => Err((Box::new(atom), provenance)),
            },
        }
    }
}

/// Applies a use-site postfix to a union target, producing one atom whose
/// type is the ordered, flattened [`TypeExpr::Union`].
///
/// - Without `[]` only `required`, `generated`, `isolated`, and `eager`
///   apply; they and the description belong to the property as a whole.
/// - Markers and a description inherited from a postfixed alias are kept;
///   with `[]` its markers move to the container, which is the property.
/// - With `[]` the list after `[]` was parsed at the array level and belongs
///   to the container; only constraints valid on an array container apply.
///   A list before `[]` may carry only the markers, which are property-level
///   and join the container exactly as they do after `[]`.
/// - `[]` is rejected when a flattened arm is already an array.
/// - With `[]`, an arm's default lifts to the container only when it is an
///   array, and merges with the other container defaults under the
///   equal-value rule; any other inherited default is rejected rather than
///   discarded or wrapped.
///
/// Arms otherwise keep their own constraints and descriptions, so an item
/// arm lowers exactly as the same arm does in a property-level union.
/// Presence and generation are read through the arms
/// ([`PropertyAtom::is_required`]), not copied onto the container.
fn apply_union_postfix(
    target: UnionTarget,
    reference: NamedReference,
    site: &SchemaReferenceSite,
    definition: &SchemaReferenceSite,
) -> Result<ExpandedDef, SchemaError> {
    let UnionTarget {
        mut arms,
        value: inherited_value,
        array: inherited_array,
        description: inherited_description,
    } = target;
    let NamedReference {
        name,
        is_array,
        constraints,
        array_constraints,
        description,
        ..
    } = reference;
    let description = description.or(inherited_description);
    let merge_site = MergeSite { name: &name, site };
    let reject = |rejection: SchemaUnionRejection| SchemaError::UnionReference {
        name: name.clone(),
        rejection: Box::new(rejection),
        site: site.clone(),
        definition: Box::new(definition.clone()),
    };

    if !is_array {
        if let Some(rejected) = constraints
            .iter()
            .chain(&array_constraints)
            .find(|constraint| !is_union_marker(constraint))
        {
            return Err(reject(SchemaUnionRejection::Constraint {
                keyword: rejected.keyword().to_string(),
                array_level: false,
            }));
        }
        let (use_value_origins, use_array_origins) =
            authored_origins(&constraints, &array_constraints, &site.source, &site.path);
        let value = merge_constraints(
            inherited_value,
            constraints.into_iter().zip(use_value_origins).collect(),
            &merge_site,
        )?;
        let array = merge_constraints(
            inherited_array,
            array_constraints.into_iter().zip(use_array_origins).collect(),
            &merge_site,
        )?;
        let (constraints, value_origins) = value.into_iter().unzip();
        let (array_constraints, array_origins) = array.into_iter().unzip();
        return Ok(ExpandedDef::Single(
            Box::new(PropertyAtom {
                ty: TypeExpr::Union(arms),
                is_array: false,
                constraints,
                array_constraints,
                description,
            }),
            AtomProvenance {
                value: value_origins,
                array: array_origins,
                shape: Vec::new(),
            },
        ));
    }

    if let Some(rejected) = constraints.iter().find(|constraint| !is_union_marker(constraint)) {
        return Err(reject(SchemaUnionRejection::Constraint {
            keyword: rejected.keyword().to_string(),
            array_level: false,
        }));
    }
    if let Some(rejected) = array_constraints
        .iter()
        .find(|constraint| !is_union_marker(constraint) && !is_array_container_constraint(constraint))
    {
        return Err(reject(SchemaUnionRejection::Constraint {
            keyword: rejected.keyword().to_string(),
            array_level: true,
        }));
    }
    let use_site: Vec<Constraint> = constraints.into_iter().chain(array_constraints).collect();
    // Postfixed union arms were flattened, so `is_array` is the arm's outer
    // shape; an array inside an object arm does not count.
    if let Some(arm) = arms.iter().position(|arm| arm.is_array) {
        return Err(reject(SchemaUnionRejection::ArrayArm { arm }));
    }

    // An arm's default is a property-level value. On an array of the union it
    // can only be the array's default, so it lifts when it is one. An alias's
    // inherited markers are property-level too, and join the container's.
    let mut lifted: Vec<Tagged> = inherited_value.into_iter().chain(inherited_array).collect();
    for (index, arm) in arms.iter_mut().enumerate() {
        for default in take_arm_defaults(arm) {
            if !default.is_array() {
                return Err(reject(SchemaUnionRejection::ScalarDefault {
                    arm: index,
                    value: default,
                }));
            }
            lifted.push((
                Constraint::Default(default),
                SchemaConstraintOrigin {
                    source: definition.source.clone(),
                    path: definition.path.union_arm(index),
                    keyword: "default".to_string(),
                    occurrence: 0,
                    span: None,
                },
            ));
        }
    }

    let (_, use_origins) = authored_origins(&[], &use_site, &site.source, &site.path);
    let merged = merge_constraints(lifted, use_site.into_iter().zip(use_origins).collect(), &merge_site)?;
    let (array_constraints, array_origins) = merged.into_iter().unzip();
    Ok(ExpandedDef::Single(
        Box::new(PropertyAtom {
            ty: TypeExpr::Union(arms),
            is_array: true,
            constraints: Vec::new(),
            array_constraints,
            description,
        }),
        AtomProvenance {
            value: Vec::new(),
            array: array_origins,
            shape: Vec::new(),
        },
    ))
}

/// A property marker a union reference accepts without `[]`.
fn is_union_marker(constraint: &Constraint) -> bool {
    matches!(
        constraint,
        Constraint::Required | Constraint::Generated | Constraint::Isolated | Constraint::Eager
    )
}

/// A constraint the converter accepts on an array container besides the
/// property markers (mirrors `convert::apply_array_constraints`).
fn is_array_container_constraint(constraint: &Constraint) -> bool {
    matches!(
        constraint,
        Constraint::MinItems(_)
            | Constraint::MaxItems(_)
            | Constraint::NotEmpty
            | Constraint::Unique
            | Constraint::Default(_)
            | Constraint::Example(_)
            | Constraint::TemplateConstraint {
                kind: TemplateConstraintKind::Min | TemplateConstraintKind::Max | TemplateConstraintKind::Default,
                ..
            }
    )
}

/// Removes every default `arm` supplies to its containing property and
/// returns them.
fn take_arm_defaults(arm: &mut PropertyAtom) -> Vec<Value> {
    let mut defaults = Vec::new();
    for list in [&mut arm.constraints, &mut arm.array_constraints] {
        list.retain(|constraint| match constraint {
            Constraint::Default(value) => {
                defaults.push(value.clone());
                false
            }
            _ => true,
        });
    }
    defaults
}

/// What a use-site `min`/`max` counts once the target is known.
#[derive(Clone, Copy)]
enum CountedBound {
    /// Characters of a `string` value.
    Length,
    /// Items of an array container.
    Items,
}

/// Reinterprets use-site `min`/`max`, which a reference parses as numeric
/// bounds before its target is known, as counts of `counted`.
///
/// A `{{ … }}` bound is kept as a slot: merging it with an inherited bound,
/// as [`merge_constraints`] does for concrete ones, waits for its value.
fn reinterpret_bounds(
    constraints: Vec<Tagged>,
    counted: CountedBound,
    property: &str,
) -> Result<Vec<Tagged>, SchemaError> {
    constraints
        .into_iter()
        .map(|(constraint, origin)| {
            let constraint = match (constraint, counted) {
                (Constraint::Min(n), CountedBound::Length) => {
                    Constraint::MinLen(bound_count(n, "min", property)?)
                }
                (Constraint::Max(n), CountedBound::Length) => {
                    Constraint::MaxLen(bound_count(n, "max", property)?)
                }
                (Constraint::Min(n), CountedBound::Items) => {
                    Constraint::MinItems(bound_count(n, "min", property)?)
                }
                (Constraint::Max(n), CountedBound::Items) => {
                    Constraint::MaxItems(bound_count(n, "max", property)?)
                }
                // A slot bound is retargeted, not converted: its count is
                // judged once resolution supplies it. An items bound needs no
                // retarget, since it sits in the container's list.
                (
                    Constraint::TemplateConstraint { kind: kind @ (TemplateConstraintKind::Min | TemplateConstraintKind::Max), slot, .. },
                    CountedBound::Length,
                ) => Constraint::TemplateConstraint { kind, target: SimplifiedType::String, slot },
                (other, _) => other,
            };
            Ok((constraint, origin))
        })
        .collect()
}

/// A count bound must be a non-negative integer (the wording mirrors the
/// grammar's check for a directly typed `string(min(n))`).
fn bound_count(n: f64, keyword: &str, property: &str) -> Result<usize, SchemaError> {
    if !n.is_finite() || n < 0.0 || n.fract() != 0.0 {
        return Err(SchemaError::Convert {
            property: property.to_string(),
            message: format!("`{keyword}` requires a non-negative integer, got `{n}`"),
            cause: None,
        });
    }
    Ok(n as usize)
}

fn is_key_bound(constraint: &Constraint) -> bool {
    matches!(constraint, Constraint::MinKeys(_) | Constraint::MaxKeys(_) | Constraint::UncountedKeys(_))
}

/// The kind a bound limits; bounds merge only within one kind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BoundKind {
    Number,
    Length,
    Items,
    Keys,
}

#[derive(Clone, Copy)]
struct Bound {
    kind: BoundKind,
    lower: bool,
    value: f64,
}

impl Bound {
    fn of(constraint: &Constraint) -> Option<Self> {
        let (kind, lower, value) = match constraint {
            Constraint::Min(n) => (BoundKind::Number, true, *n),
            Constraint::Max(n) => (BoundKind::Number, false, *n),
            Constraint::MinLen(n) => (BoundKind::Length, true, *n as f64),
            Constraint::MaxLen(n) => (BoundKind::Length, false, *n as f64),
            Constraint::MinItems(n) => (BoundKind::Items, true, *n as f64),
            Constraint::MaxItems(n) => (BoundKind::Items, false, *n as f64),
            Constraint::MinKeys(n) => (BoundKind::Keys, true, *n as f64),
            Constraint::MaxKeys(n) => (BoundKind::Keys, false, *n as f64),
            _ => return None,
        };
        Some(Self { kind, lower, value })
    }

    fn stricter_than(&self, other: &Self) -> bool {
        if self.lower {
            self.value > other.value
        } else {
            self.value < other.value
        }
    }
}

fn is_flag(constraint: &Constraint) -> bool {
    matches!(
        constraint,
        Constraint::NotEmpty
            | Constraint::NoCoerce
            | Constraint::Integer
            | Constraint::Unique
            | Constraint::Eager
            | Constraint::Required
            | Constraint::Generated
            | Constraint::Isolated
    )
}

/// Checks the `alphanumeric` options a use site wrote against the named
/// type's. Equal canonical sets are a repetition; any difference is a
/// [`SchemaConstraintConflictKind::Options`] conflict, and options on a
/// target that is not `alphanumeric` are not valid.
fn check_use_site_options(
    base: &PropertyAtom,
    base_provenance: &AtomProvenance,
    options: Vec<Tagged>,
    merge_site: &MergeSite<'_>,
    definition: &SchemaReferenceSite,
    reference: &str,
) -> Result<(), SchemaError> {
    let name = merge_site.name;
    let written = options
        .iter()
        .filter_map(|(constraint, _)| match constraint {
            Constraint::Options(options) => Some(options.iter().copied()),
            _ => None,
        })
        .flatten()
        .collect::<AlphanumericOptions>();
    let Some(target) = base.alphanumeric_options() else {
        return Err(SchemaError::Convert {
            property: merge_site.site.path.to_string(),
            message: format!(
                "`alphanumeric` options ({}) are not valid on the named type \
                 `{name}@{reference}`, which is not `alphanumeric`",
                written.keywords().collect::<Vec<_>>().join(", ")
            ),
            cause: None,
        });
    };
    if written.canonical() == target {
        return Ok(());
    }
    let use_origin = options
        .into_iter()
        .map(|(_, origin)| origin)
        .next()
        .expect("caller passes at least one option list");
    let canonical_set =
        |set: AlphanumericOptions| Constraint::Options(set.canonical().options().collect());
    let base_origin = base
        .constraints
        .iter()
        .zip(&base_provenance.value)
        .find_map(|(constraint, origin)| {
            matches!(constraint, Constraint::Options(_)).then(|| origin.clone())
        })
        // The base type writes no options; point at its declaration.
        .unwrap_or_else(|| SchemaConstraintOrigin {
            source: definition.source.clone(),
            path: definition.path.clone(),
            keyword: SimplifiedType::Alphanumeric.as_keyword().to_string(),
            occurrence: 0,
            span: None,
        });
    Err(merge_site.conflict(
        SchemaConstraintConflictKind::Options,
        vec![(canonical_set(target), base_origin), (canonical_set(written), use_origin)],
    ))
}

/// Merges `inherited` and then `use_site` constraints of one level (value or
/// array container) under the rules on [`apply_import_postfix`]. The result
/// keeps first-seen order; a stricter bound replaces the looser one in place
/// and takes its origin.
fn merge_constraints(
    inherited: Vec<Tagged>,
    use_site: Vec<Tagged>,
    merge_site: &MergeSite<'_>,
) -> Result<Vec<Tagged>, SchemaError> {
    // The third field is the position in the inherited-then-use-site stream,
    // which orders a conflict's origins inherited first.
    let mut merged: Vec<(Constraint, SchemaConstraintOrigin, usize)> = Vec::new();
    for (sequence, (constraint, origin)) in inherited.into_iter().chain(use_site).enumerate() {
        if let Some(bound) = Bound::of(&constraint) {
            let same_slot = merged.iter().enumerate().find_map(|(index, (existing, ..))| {
                Bound::of(existing)
                    .filter(|other| other.kind == bound.kind && other.lower == bound.lower)
                    .map(|other| (index, other))
            });
            match same_slot {
                Some((index, existing)) if bound.stricter_than(&existing) => {
                    merged[index] = (constraint, origin, sequence);
                }
                Some(_) => {}
                None => merged.push((constraint, origin, sequence)),
            }
            continue;
        }
        match &constraint {
            Constraint::Scheme(schemes) => {
                if let Some((Constraint::Scheme(existing), existing_origin, _)) = merged
                    .iter_mut()
                    .find(|(c, ..)| matches!(c, Constraint::Scheme(_)))
                {
                    // The inherited participant is the effective list before
                    // this intersection, not the empty list it narrows to.
                    let effective = existing.clone();
                    existing.retain(|scheme| schemes.contains(scheme));
                    if existing.is_empty() {
                        return Err(merge_site.conflict(
                            SchemaConstraintConflictKind::Scheme,
                            vec![
                                (Constraint::Scheme(effective), existing_origin.clone()),
                                (constraint, origin),
                            ],
                        ));
                    }
                    continue;
                }
            }
            Constraint::Default(value) => {
                if let Some((Constraint::Default(existing), existing_origin, _)) = merged
                    .iter()
                    .find(|(c, ..)| matches!(c, Constraint::Default(_)))
                {
                    if defaults_equal(existing, value) {
                        continue;
                    }
                    return Err(merge_site.conflict(
                        SchemaConstraintConflictKind::Default,
                        vec![
                            (Constraint::Default(existing.clone()), existing_origin.clone()),
                            (constraint, origin),
                        ],
                    ));
                }
            }
            flag_or_pattern
                if (is_flag(flag_or_pattern) || matches!(flag_or_pattern, Constraint::Pattern(_)))
                    && merged.iter().any(|(existing, ..)| existing == flag_or_pattern) =>
            {
                continue;
            }
            _ => {}
        }
        merged.push((constraint, origin, sequence));
    }

    for kind in [BoundKind::Number, BoundKind::Length, BoundKind::Items, BoundKind::Keys] {
        let find = |lower: bool| {
            merged.iter().find_map(|(constraint, origin, sequence)| {
                Bound::of(constraint)
                    .filter(|bound| bound.kind == kind && bound.lower == lower)
                    .map(|bound| (bound.value, constraint, origin, *sequence))
            })
        };
        if let (Some(lower), Some(upper)) = (find(true), find(false))
            && lower.0 > upper.0
        {
            let mut ordered = [lower, upper];
            ordered.sort_by_key(|(.., sequence)| *sequence);
            return Err(merge_site.conflict(
                SchemaConstraintConflictKind::Bounds,
                ordered
                    .iter()
                    .map(|(_, constraint, origin, _)| ((*constraint).clone(), (*origin).clone()))
                    .collect(),
            ));
        }
    }
    Ok(merged
        .into_iter()
        .map(|(constraint, origin, _)| (constraint, origin))
        .collect())
}

/// A default is a property-level value wherever it is written, so one on the
/// items and one on the container must agree. An equal duplicate on the
/// container is dropped.
fn reconcile_property_defaults(
    value: Vec<Tagged>,
    mut array: Vec<Tagged>,
    merge_site: &MergeSite<'_>,
) -> Result<(Vec<Tagged>, Vec<Tagged>), SchemaError> {
    let item_default = value.iter().find_map(|(constraint, origin)| match constraint {
        Constraint::Default(default) => Some((default, origin)),
        _ => None,
    });
    if let Some((item_default, item_origin)) = item_default {
        if let Some(container) = array.iter().find(|(constraint, _)| {
            matches!(constraint, Constraint::Default(default) if !defaults_equal(default, item_default))
        }) {
            return Err(merge_site.conflict(
                SchemaConstraintConflictKind::Default,
                vec![
                    (Constraint::Default(item_default.clone()), item_origin.clone()),
                    container.clone(),
                ],
            ));
        }
        array.retain(|(constraint, _)| !matches!(constraint, Constraint::Default(_)));
    }
    Ok((value, array))
}

/// Whether two defaults lower to the same JSON value. Sharing the converter's
/// normalization keeps integer boundaries and nested values identical.
fn defaults_equal(left: &Value, right: &Value) -> bool {
    use super::simplified::convert::normalize_json_number;

    normalize_json_number(left.clone()) == normalize_json_number(right.clone())
}

// ── Import-tree traversal helpers (fast-path detection) ─────────────────────

fn schema_has_imports(schema: &SchemaRoot) -> bool {
    match schema {
        SchemaRoot::Single(shape) => shape_has_imports(shape),
        SchemaRoot::Union(arms) => arms.iter().any(|arm| match arm {
            SchemaArm::Inline(shape) => shape_has_imports(shape),
            SchemaArm::FileRef(_) => false,
        }),
    }
}

fn shape_has_imports(shape: &SchemaShape) -> bool {
    shape.composition.is_some()
        || shape.properties.values().any(def_has_imports)
        || shape.pattern_keys.iter().any(|pk| def_has_imports(&pk.def))
}

fn def_has_imports(def: &PropertyDef) -> bool {
    match def {
        PropertyDef::Single(atom) => atom_has_imports(atom),
        PropertyDef::Union(arms) => arms.iter().any(atom_has_imports),
    }
}

fn atom_has_imports(atom: &PropertyAtom) -> bool {
    match &atom.ty {
        TypeExpr::Imported { .. } => true,
        TypeExpr::InlineObject(shape) => shape_has_imports(shape),
        TypeExpr::Union(arms) => arms.iter().any(atom_has_imports),
        TypeExpr::Tuple(tuple) => tuple.any_atom(atom_has_imports),
        // A template type's imports are unknown until it resolves.
        TypeExpr::Primitive(_) | TypeExpr::Function(_) | TypeExpr::Ref(_) | TypeExpr::Slot(_) => false,
    }
}

// ── `example(...)` artifact resolution (Feature A) ──────────────────────────
//
// The converter emits `example(...)` constraints as an `x-darkmatter-example`
// array of raw reference strings. This pass walks the compiled JSON Schema,
// resolves each reference (relative to the schema's directory; `this` targets
// the schema file), validates the referenced artifact at load time (fail-loud,
// O-A2), and replaces the reference-string array with the resolved example
// objects so downstream consumers read them without re-reading disk. Each
// resolved file is recorded as a dependency edge.

/// Resolves every `x-darkmatter-example` reference-string array in `json` into
/// validated example objects. Returns the sorted, deduplicated set of resolved
/// example file paths (dependency edges), and adds every location probed for
/// an example file to `searched`.
///
/// Fast path: a schema with no `x-darkmatter-example` annotation returns an
/// empty `Vec` and leaves `json` byte-equivalent.
///
/// A failure carries the declaration `sites` records for its reference's
/// spelling ([`SchemaError::reference_site`]); the lowered JSON keeps the
/// spelling only.
pub(crate) fn resolve_document_examples(
    json: &mut Value,
    base_dir: &Path,
    this_file: Option<&Path>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    searched: &mut BTreeSet<PathBuf>,
    sites: &ExampleSites,
) -> Result<Vec<PathBuf>, SchemaError> {
    let mut deps: BTreeSet<PathBuf> = BTreeSet::new();
    let mut reads: HashMap<PathBuf, Vec<u8>> = HashMap::new();
    // A target is compiled alone, so it takes the root's definitions (read
    // before any annotation inside them is resolved in place).
    let definitions = json.get("$defs").cloned();
    resolve_examples_in_json(
        json,
        definitions.as_ref(),
        base_dir,
        this_file,
        schema_roots,
        request_context,
        &mut deps,
        &mut reads,
        searched,
        sites,
    )?;
    Ok(deps.into_iter().collect())
}

#[allow(clippy::too_many_arguments)]
fn resolve_examples_in_json(
    value: &mut Value,
    definitions: Option<&Value>,
    base_dir: &Path,
    this_file: Option<&Path>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    deps: &mut BTreeSet<PathBuf>,
    reads: &mut HashMap<PathBuf, Vec<u8>>,
    searched: &mut BTreeSet<PathBuf>,
    sites: &ExampleSites,
) -> Result<(), SchemaError> {
    match value {
        Value::Object(map) => {
            // Resolve the annotation in place when it is still an array of
            // reference strings (a resolved array holds objects, not strings).
            if let Some(Value::Array(items)) = map.get("x-darkmatter-example")
                && items.iter().all(Value::is_string)
            {
                // The annotated target is this property's own compiled schema
                // with the example annotation stripped — its sibling keys carry
                // the property's value type, which each example's `returns` must
                // match. Cloned before the annotation is overwritten below.
                let mut target = map.clone();
                target.shift_remove("x-darkmatter-example");
                if let Some(definitions) = definitions {
                    target.insert("$defs".into(), definitions.clone());
                }
                let target = Value::Object(target);
                let mut resolved = Vec::with_capacity(items.len());
                for item in items {
                    let reference = item.as_str().expect("all-string checked above");
                    let example = resolve_one_example(
                        reference,
                        base_dir,
                        this_file,
                        Some(&target),
                        schema_roots,
                        request_context,
                        deps,
                        reads,
                        searched,
                    );
                    resolved.push(example.map_err(|error| match sites.of(reference) {
                        Some(site) => error.written_at(|| site.clone()),
                        None => error,
                    })?);
                }
                map.insert("x-darkmatter-example".into(), Value::Array(resolved));
            }
            // Recurse into the rest of the schema. The just-resolved annotation
            // is skipped so resolved example *data* (which may itself carry a
            // key literally named `x-darkmatter-example`) is never re-resolved.
            for (key, child) in map.iter_mut() {
                if key == "x-darkmatter-example" {
                    continue;
                }
                resolve_examples_in_json(
                    child,
                    definitions,
                    base_dir,
                    this_file,
                    schema_roots,
                    request_context,
                    deps,
                    reads,
                    searched,
                    sites,
                )?;
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                resolve_examples_in_json(
                    item,
                    definitions,
                    base_dir,
                    this_file,
                    schema_roots,
                    request_context,
                    deps,
                    reads,
                    searched,
                    sites,
                )?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// The file an `example(...)` reference names: `this` is `this_file`; any
/// other value is a `biscuit-file` reference resolved from `base_dir`, with a
/// bare name tried against the schema roots first.
fn resolve_example_path(
    reference: &str,
    base_dir: &Path,
    this_file: Option<&Path>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<PathBuf, SchemaError> {
    if reference.trim() == "this" {
        return this_file.map(Path::to_path_buf).ok_or_else(|| SchemaError::InvalidExample {
            reference: reference.to_string(),
            message: "`this` example reference has no target (the schema is inline, not a file)".into(),
            site: None,
        });
    }
    let selection = select_schema_file(reference, base_dir, schema_roots, request_context);
    searched.extend(selection.attempted.iter().cloned());
    selection.into_result()
}

/// Resolves one `example(...)` reference to a validated example object.
///
/// `this` targets the current schema file (`this_file`); every other value is a
/// `biscuit-file` reference resolved relative to `base_dir` — the same
/// resolution `$schema` file references use. The referenced file is validated
/// against the example-artifact envelope with content-hash caching, then — when
/// `target` is `Some` — its `returns` value is validated against the annotated
/// property's target schema as a separate, un-cached gate.
#[allow(clippy::too_many_arguments)]
fn resolve_one_example(
    reference: &str,
    base_dir: &Path,
    this_file: Option<&Path>,
    target: Option<&Value>,
    schema_roots: &[PathBuf],
    request_context: &biscuit_file::FileResolutionContext,
    deps: &mut BTreeSet<PathBuf>,
    reads: &mut HashMap<PathBuf, Vec<u8>>,
    searched: &mut BTreeSet<PathBuf>,
) -> Result<Value, SchemaError> {
    let path =
        resolve_example_path(reference, base_dir, this_file, schema_roots, request_context, searched)?;
    let canonical = canonical_path(&path);
    observed::read(&canonical);
    // Reuse the bytes when another `example(...)` site already read this file
    // during the same resolution run.
    let bytes = match reads.get(&canonical) {
        Some(cached) => cached.clone(),
        None => {
            let read = buffers::read(&path).map_err(|source| SchemaError::Io {
                path: path.clone(),
                source,
            })?;
            reads.insert(canonical.clone(), read.clone());
            read
        }
    };
    bundle::check_example(reference, &path, &bytes)?;
    let object = super::example::validate_example_bytes(reference, &bytes)?;
    // Layer 3: the example's `returns` must match the property it annotates.
    // Applied here (not inside the byte cache) so the same file validated
    // against different targets never shares a target verdict.
    if let Some(target) = target {
        super::example::validate_returns_against_target(reference, &object, target)?;
    }
    deps.insert(canonical);
    Ok(object)
}

/// The revision of [`merge_baseline`]'s algorithm. A
/// [`LayeredIdentity`](crate::validate::LayeredIdentity) folds it in, since
/// the same ordered layers merged by another algorithm are another schema:
/// increment it with any change to what a merge produces.
pub const MERGE_ALGORITHM_REVISION: u32 = 1;

/// Merges a baseline JSON Schema into a document JSON Schema using the
/// property-keyed deep merge documented in the spec.
///
/// - When both schemas declare the same property, the **document** side wins
///   entirely (its type + constraints replace the baseline's).
/// - `required` arrays are unioned, then de-duplicated, but only document
///   properties retain their baseline-required status if they appear in the
///   baseline's `required` array (since the document's own `required` may
///   restate them).
/// - Properties present only in one side are preserved verbatim.
/// - The baseline's root `$defs` move to the document's root, where its
///   `#/$defs/…` references resolve once its properties are copied in (into
///   every arm of a root union). Only the definitions a copied property
///   reaches move; those reached only from properties the document declares
///   are dropped. The document's keys and references never change; a
///   baseline key that collides with a different document body is re-keyed
///   (`item-2`) along with the baseline's references to it.
///
/// ## Errors
///
/// Returns [`SchemaError::Baseline`] when the baseline is not a simple
/// object schema (rooted at `"type": "object"` with only `properties` /
/// `required` / `$defs`), [`SchemaError::UnresolvedReference`] or
/// [`SchemaError::UnsupportedMergeReference`] when its references would not
/// keep their meaning under the document's root, and
/// [`SchemaError::UnsupportedMergeReference`] when its definitions would move
/// into a root-union arm that declares its own `$id`.
pub fn merge_baseline(baseline: &Value, document: Value) -> Result<Value, SchemaError> {
    validate_baseline_schema(baseline)?;
    let mut document = document;
    let baseline = move_baseline_definitions(baseline, &mut document)?;
    merge_layer(&baseline, document)
}

/// The baseline with the root `$defs` its copied properties reach moved into
/// `document`'s root and its references renamed to match; borrowed unchanged
/// when it has none.
fn move_baseline_definitions<'b>(
    baseline: &'b Value,
    document: &mut Value,
) -> Result<std::borrow::Cow<'b, Value>, SchemaError> {
    if baseline.get("$defs").is_none() {
        return Ok(std::borrow::Cow::Borrowed(baseline));
    }
    let Some(document_obj) = document.as_object_mut() else {
        // `merge_layer` reports the non-object document.
        return Ok(std::borrow::Cow::Borrowed(baseline));
    };
    // `#/$defs` inside an arm with its own `$id` resolves in that arm, not in
    // the root the definitions move to.
    if let Some(arms) = document_obj.get("anyOf").and_then(Value::as_array)
        && let Some(index) = arms.iter().position(|arm| arm.get("$id").is_some())
    {
        return Err(SchemaError::UnsupportedMergeReference {
            schema: "the baseline".into(),
            location: format!("/anyOf/{index}"),
            reason: "the document arm's `$id` would change the scope the baseline's definitions resolve in"
                .into(),
        });
    }
    // Only the properties some document arm leaves undeclared are copied in.
    let arms: Vec<&Map<String, Value>> = match document_obj.get("anyOf").and_then(Value::as_array) {
        Some(arms) => arms.iter().filter_map(Value::as_object).collect(),
        None => vec![&*document_obj],
    };
    let copied: BTreeSet<String> = baseline
        .get("properties")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Map::keys)
        .filter(|name| {
            arms.iter().any(|arm| {
                !arm.get("properties").and_then(Value::as_object).is_some_and(|properties| properties.contains_key(*name))
            })
        })
        .cloned()
        .collect();
    let mut baseline = baseline.clone();
    super::scope::retain_reached_definitions(&mut baseline, |name| copied.contains(name));
    if baseline.get("$defs").and_then(Value::as_object).is_some_and(Map::is_empty) {
        baseline.as_object_mut().expect("validated baseline must be an object").shift_remove("$defs");
        return Ok(std::borrow::Cow::Owned(baseline));
    }
    let mut document_defs = match document_obj.shift_remove("$defs") {
        Some(Value::Object(defs)) => defs,
        Some(other) => {
            document_obj.insert("$defs".into(), other);
            return Err(SchemaError::Baseline {
                message: "the document's root `$defs` is not an object, so the baseline's definitions \
                          cannot join it"
                    .into(),
                source: None,
            });
        }
        None => Map::new(),
    };
    super::scope::fold_definitions(&mut document_defs, &mut baseline);
    document_obj.insert("$defs".into(), Value::Object(document_defs));
    Ok(std::borrow::Cow::Owned(baseline))
}

/// The property-keyed merge of an already admitted `baseline` (no root
/// `$defs` of its own) into `document`, arm by arm for a root union.
pub(super) fn merge_layer(baseline: &Value, document: Value) -> Result<Value, SchemaError> {
    let baseline_obj = baseline
        .as_object()
        .expect("validated baseline must be an object");

    // Root unions: merge into each arm independently.
    if let Some(arms) = document.get("anyOf").and_then(Value::as_array) {
        let mut new_arms = Vec::with_capacity(arms.len());
        for arm in arms {
            new_arms.push(merge_layer(baseline, arm.clone())?);
        }
        let mut merged = document.as_object().cloned().unwrap_or_else(Map::new);
        merged.insert("anyOf".into(), Value::Array(new_arms));
        return Ok(Value::Object(merged));
    }

    let mut document_obj = match document {
        Value::Object(m) => m,
        _ => {
            return Err(SchemaError::Baseline {
                message: "document schema must be an object".into(),
                source: None,
            });
        }
    };

    let baseline_props = baseline_obj.get("properties").and_then(Value::as_object);
    let baseline_required: std::collections::HashSet<&str> = baseline_obj
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect()
        })
        .unwrap_or_default();

    let mut doc_props = document_obj
        .shift_remove("properties")
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();
    let mut doc_required: Vec<String> = document_obj
        .shift_remove("required")
        .and_then(|v| match v {
            Value::Array(a) => Some(a),
            _ => None,
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();

    // A removed key's advice is the owning object's annotation, so it moves
    // with the `false` property the document does not itself declare.
    let removed_key = crate::validation::REMOVED_KEYS_ANNOTATION;
    let baseline_removed = baseline_obj.get(removed_key).and_then(Value::as_object);
    if let Some(baseline_props) = baseline_props {
        for (key, baseline_schema) in baseline_props {
            if !doc_props.contains_key(key) {
                if let Some(advice) = baseline_removed.and_then(|removed| removed.get(key)) {
                    let entry = document_obj.entry(removed_key).or_insert_with(|| Value::Object(Map::new()));
                    if let Value::Object(removed) = entry {
                        removed.insert(key.clone(), advice.clone());
                    }
                }
                doc_props.insert(key.clone(), baseline_schema.clone());
                if baseline_required.contains(key.as_str()) && !doc_required.contains(key) {
                    doc_required.push(key.clone());
                }
            }
        }
    }

    let scope_key = crate::validation::KEY_ADVICE_SCOPE_ANNOTATION;
    if let Some(scope) = baseline_obj.get(scope_key) {
        document_obj.entry(scope_key).or_insert_with(|| scope.clone());
    }

    document_obj.insert("properties".into(), Value::Object(doc_props));
    if !doc_required.is_empty() {
        // Stable order: keep the existing document order, then append any
        // baseline-only required props.
        let mut seen = std::collections::HashSet::new();
        let mut ordered: Vec<Value> = Vec::with_capacity(doc_required.len());
        for name in doc_required {
            if seen.insert(name.clone()) {
                ordered.push(Value::String(name));
            }
        }
        document_obj.insert("required".into(), Value::Array(ordered));
    } else {
        document_obj.shift_remove("required");
    }

    // Ensure required fields like "$schema" and "type" survive — copy from
    // baseline where the document didn't supply them.
    if !document_obj.contains_key("type") && baseline_obj.get("type").is_some() {
        document_obj.insert("type".into(), baseline_obj["type"].clone());
    }
    if !document_obj.contains_key("$schema") && baseline_obj.get("$schema").is_some() {
        document_obj.insert("$schema".into(), baseline_obj["$schema"].clone());
    }
    // Closure (`additionalProperties: false`) belongs to the layer that
    // declares it; copying it would close a document that never asked to be.
    if !document_obj.contains_key("additionalProperties")
        && let Some(additional) = baseline_obj.get("additionalProperties")
        && additional != &Value::Bool(false)
    {
        document_obj.insert("additionalProperties".into(), additional.clone());
    }

    Ok(Value::Object(document_obj))
}

pub fn validate_baseline_schema(baseline: &Value) -> Result<(), SchemaError> {
    validate_simple_object_schema(baseline, "the baseline")
}

/// Validates that a JSON Schema is a simple object schema: rooted at
/// `"type": "object"` with only `properties` / `required` (plus the cosmetic
/// `$schema` / boolean `additionalProperties` / `description` / `title`, and a
/// root `$defs` table its properties refer to).
///
/// This is the merge-compatibility contract: both caller baselines and trigger
/// payloads must satisfy it so the property-keyed merge has a sound "later
/// wins" meaning. `label` names the schema in errors.
///
/// A root `$defs` moves to the root the schema merges under, so a schema that
/// carries one must be a valid Draft 2020-12 schema and its references must
/// stay in its own table ([`super::scope::check_joined_references`]). Every
/// schema's `#/$defs/…` references must resolve in its own table; the other
/// reference forms of a schema without `$defs` are not inspected, as before.
pub fn validate_simple_object_schema(schema: &Value, label: &str) -> Result<(), SchemaError> {
    let object = schema.as_object().ok_or_else(|| SchemaError::Baseline {
        message: format!("{label} must be an object schema"),
        source: None,
    })?;
    validate_simple_object_root(object)?;
    if object.contains_key("$defs")
        && let Err(error) = jsonschema::draft202012::meta::validate(schema)
    {
        return Err(SchemaError::Baseline {
            message: format!(
                "{label} declares `$defs` but is not a valid Draft 2020-12 schema at `{}`: {error}",
                error.instance_path()
            ),
            source: None,
        });
    }
    super::scope::check_joined_references(schema, label)
}

/// The root-key half of [`validate_simple_object_schema`].
pub(super) fn validate_simple_object_root(schema: &Map<String, Value>) -> Result<(), SchemaError> {
    // `additionalProperties: true` is permitted (SimplifiedSchema-generated
    // baselines emit it), and so is `false` (a `closed` root), which the merge
    // never copies onto the document; schema-shaped values are not.
    const ALLOWED_KEYS: &[&str] = &[
        "$schema",
        "type",
        "properties",
        "required",
        "additionalProperties",
        "description",
        "title",
        "$defs",
        crate::validation::REMOVED_KEYS_ANNOTATION,
        crate::validation::ADVISE_UNKNOWN_KEYS_ANNOTATION,
        crate::validation::KEY_ADVICE_SCOPE_ANNOTATION,
    ];

    if let Some(ty) = schema.get("type") {
        if ty != "object" {
            return Err(SchemaError::Baseline {
                message: format!("baseline root must be type=object, got {ty}"),
                source: None,
            });
        }
    } else {
        return Err(SchemaError::Baseline {
            message: "baseline root must declare type=object".into(),
            source: None,
        });
    }

    for key in schema.keys() {
        if !ALLOWED_KEYS.contains(&key.as_str()) {
            return Err(SchemaError::Baseline {
                message: format!(
                    "baseline uses unsupported JSON Schema construct `{key}`; only \
                     simple object schemas (properties + required) are allowed"
                ),
                source: None,
            });
        }
    }

    if let Some(ap) = schema.get("additionalProperties") {
        match ap {
            Value::Bool(_) => {}
            _ => {
                return Err(SchemaError::Baseline {
                    message: "baseline uses unsupported JSON Schema construct \
                              schema-valued `additionalProperties`; only simple object \
                              schemas (properties + required) are allowed"
                        .into(),
                    source: None,
                });
            }
        }
    }

    Ok(())
}

// ── Helpers ───────────────────────────────────────────────────────────────

pub fn describe_yaml(value: &YamlValue) -> &'static str {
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

/// Converts a `serde_json::Value` (the type frontmatter uses internally)
/// into a `serde_yaml_ng::Value` so the YAML-shape parser can consume it
/// without a second deserialisation round-trip.
fn json_to_yaml(value: &Value) -> YamlValue {
    match value {
        Value::Null => YamlValue::Null,
        Value::Bool(b) => YamlValue::Bool(*b),
        Value::Number(n) => {
            // serde_yaml_ng accepts the same numeric forms as serde_json.
            if let Some(i) = n.as_i64() {
                YamlValue::Number(serde_yaml_ng::Number::from(i))
            } else if let Some(u) = n.as_u64() {
                YamlValue::Number(serde_yaml_ng::Number::from(u))
            } else if let Some(f) = n.as_f64() {
                YamlValue::Number(serde_yaml_ng::Number::from(f))
            } else {
                YamlValue::Null
            }
        }
        Value::String(s) => YamlValue::String(s.clone()),
        Value::Array(items) => YamlValue::Sequence(items.iter().map(json_to_yaml).collect()),
        Value::Object(map) => {
            let mut out = serde_yaml_ng::Mapping::new();
            for (k, v) in map {
                out.insert(YamlValue::String(k.clone()), json_to_yaml(v));
            }
            YamlValue::Mapping(out)
        }
    }
}

fn strip_schema_uri(value: Value) -> Value {
    if let Value::Object(mut map) = value {
        map.shift_remove("$schema");
        Value::Object(map)
    } else {
        value
    }
}

/// Resolves a SimplifiedSchema (typed) under the same disambiguation rules
/// used for `$schema` references. Useful when callers already have a
/// SimplifiedSchema in hand (e.g. the library-level `with_baseline`) and
/// only need to convert + merge.
pub fn shape_to_schema(shape: &SchemaShape) -> Result<Value, SchemaError> {
    to_json_schema(&SchemaRoot::Single(shape.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn yaml_value(input: &str) -> YamlValue {
        serde_yaml_ng::from_str(input).expect("yaml parse")
    }

    #[cfg(feature = "file")]
    #[test]
    fn exported_schema_uses_local_and_imported_types_without_exporting_helpers() {
        let dir = tempfile::tempdir().unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        fs::write(dir.path().join("shared.yaml"), "kind: schema\ntypes:\n  identifier: string(pattern(^[a-z]+$))\n").unwrap();
        let body = "$schema:\n  rows: row[](required)\ntypes:\n  row:\n    id: identifier(required)@./shared.yaml\n";
        for prefix in ["", "kind: schema\n"] {
            fs::write(dir.path().join("contract.yaml"), format!("{prefix}{body}")).unwrap();
            let resolved = resolve_yaml_schema(&yaml_value("./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap();
            let validator = jsonschema::validator_for(&resolved.json_schema).unwrap();
            assert!(validator.is_valid(&json!({"rows": [{"id": "abc"}]})));
            assert!(!validator.is_valid(&json!({"rows": [{"id": "INVALID"}]})));
            assert!(!validator.is_valid(&json!({"rows": [{}]})));
            assert!(!validator.is_valid(&json!({})));
            assert!(resolved.json_schema["properties"].get("row").is_none());
            let imported = resolve_yaml_schema(&yaml_value("item: row@./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap();
            assert!(jsonschema::validator_for(&imported.json_schema).unwrap().is_valid(&json!({"item": {"id": "abc"}})));
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn recursive_local_types_resolve_from_disk_and_embedded_documents() {
        let documents = [EmbeddedDocument {
            path: "bundle/contract.yaml",
            text: "$schema:\n  root: node(required)\ntypes:\n  node:\n    name: string(required)\n    children: node[]\n",
        }];
        let (embedded, _) = prepare_embedded_schema_in("bundle/contract.yaml", &documents, "bundle", ShippedSources::NONE).unwrap();
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("contract.yaml"), documents[0].text).unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        let disk = resolve_yaml_schema(&yaml_value("./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap();
        for resolved in [embedded, disk] {
            let validator = jsonschema::validator_for(&resolved.json_schema).unwrap();
            assert!(validator.is_valid(&json!({"root": {"name": "a", "children": [{"name": "b"}]}})));
            assert!(!validator.is_valid(&json!({"root": {"name": "a", "children": [{}]}})));
            assert!(resolved.json_schema["properties"].get("node").is_none());
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn combined_local_names_preserve_errors_and_builtin_precedence() {
        let dir = tempfile::tempdir().unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        for (source, cycle) in [
            ("$schema:\n  value: missing\ntypes:\n  known: number\n", false),
            ("$schema:\n  value: first\ntypes:\n  first: second\n  second: first\n", true),
        ] {
            fs::write(dir.path().join("contract.yaml"), source).unwrap();
            let error = resolve_yaml_schema(&yaml_value("./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap_err();
            let SchemaError::ReferencedSchema { source: error, .. } = error else { panic!("{error:?}") };
            if cycle {
                assert!(matches!(*error, SchemaError::NonDescendingCycle { .. }), "{error:?}");
            } else {
                let SchemaError::UnknownNamedType { name, site, .. } = *error else { panic!("{error:?}") };
                assert_eq!(name, "missing");
                assert_eq!(site.path.to_string(), "$schema.value");
            }
        }
        fs::write(dir.path().join("contract.yaml"), "$schema:\n  builtin: string(required)\n  local: string@this\ntypes:\n  string: number(required)\n").unwrap();
        let resolved = resolve_yaml_schema(&yaml_value("./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap();
        let validator = jsonschema::validator_for(&resolved.json_schema).unwrap();
        assert!(validator.is_valid(&json!({"builtin": "abc", "local": 2})));
        assert!(!validator.is_valid(&json!({"builtin": 2, "local": "abc"})));
        assert!(!validator.is_valid(&json!({"builtin": "abc"})));
    }

    #[cfg(feature = "file")]
    #[test]
    fn exported_root_union_uses_its_local_types() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("contract.yaml"), "$schema:\n  - left: token(required)\n  - right: token(required)\ntypes:\n  token: string(pattern(^x$))\n").unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        let resolved = resolve_yaml_schema(&yaml_value("./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap();
        let validator = jsonschema::validator_for(&resolved.json_schema).unwrap();
        assert!(validator.is_valid(&json!({"left": "x"})));
        assert!(validator.is_valid(&json!({"right": "x"})));
        assert!(!validator.is_valid(&json!({"left": "wrong"})));
    }

    #[test]
    fn malformed_local_types_are_schema_errors_with_authored_locations() {
        let source = "$schema:\n  item: entry\ntypes:\n  entry: invalid(\n";
        assert!(parse_standalone_schema_document(source, "contract.yaml").is_err());
        let failure = super::super::locate_standalone_definition_failure(source).unwrap();
        assert_eq!(failure.path.to_string(), "types.entry");
        let span = failure.authored_span.or(failure.value_span).expect("located failure");
        assert!(source[span].contains("invalid("));
        for types in ["[]", "string", "{}"] {
            assert!(parse_standalone_schema_document(&format!("$schema: {{}}\ntypes: {types}\n"), "contract.yaml").is_err());
        }
        // A null optional `types` table is absent.
        assert!(parse_standalone_schema_document("$schema: {}\ntypes: null\n", "contract.yaml").is_ok());
    }

    #[cfg(feature = "file")]
    #[test]
    fn same_name_export_and_type_keep_distinct_constraint_locations() {
        let dir = tempfile::tempdir().unwrap();
        let source = "$schema:\n  size: size(min(5))\ntypes:\n  size: number(max(2))\n";
        fs::write(dir.path().join("contract.yaml"), source).unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        let error = resolve_yaml_schema(&yaml_value("./contract.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap_err();
        let SchemaError::ReferencedSchema { source: error, .. } = error else { panic!("{error:?}") };
        let SchemaError::ConstraintConflict { constraints, .. } = *error else { panic!("{error:?}") };
        let authored: Vec<_> = constraints.iter().map(|participant| {
            &source[participant.origin.span.clone().expect("authored constraint")]
        }).collect();
        assert!(authored.contains(&"min(5)"), "{authored:?}");
        assert!(authored.contains(&"max(2)"), "{authored:?}");
    }

    #[test]
    fn resolves_inline_mapping() {
        let v = yaml_value("title: 'string(required)'");
        let resolved = resolve_yaml_schema(&v, Path::new("."), &biscuit_file::FileResolutionContext::new(Path::new(".")), ShippedSources::NONE).unwrap();
        assert!(resolved.simplified.is_some());
        assert_eq!(resolved.json_schema["type"], "object");
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert_eq!(required[0], "title");
    }

    #[test]
    fn resolves_inline_root_union() {
        let v = yaml_value("- title: 'string(required)'\n- name: string");
        let resolved = resolve_yaml_schema(&v, Path::new("."), &biscuit_file::FileResolutionContext::new(Path::new(".")), ShippedSources::NONE).unwrap();
        assert!(resolved.json_schema["anyOf"].is_array());
    }

    #[test]
    fn remote_https_is_rejected() {
        let v = yaml_value("'https://example.com/schema.json'");
        let err = resolve_yaml_schema(&v, Path::new("."), &biscuit_file::FileResolutionContext::new(Path::new(".")), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::RemoteUnsupported { .. }));
    }

    #[test]
    fn remote_http_is_rejected() {
        let v = yaml_value("'http://example.com/schema.json'");
        let err = resolve_yaml_schema(&v, Path::new("."), &biscuit_file::FileResolutionContext::new(Path::new(".")), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::RemoteUnsupported { .. }));
    }

    #[test]
    fn unsupported_shape_is_rejected() {
        let v = yaml_value("42");
        let err = resolve_yaml_schema(&v, Path::new("."), &biscuit_file::FileResolutionContext::new(Path::new(".")), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::FrontmatterShape { .. }));
    }

    #[cfg(feature = "file")]
    fn write_schema_file(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, body).unwrap();
        path
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolves_simplified_yaml_file_reference() {
        let dir = tempfile::tempdir().unwrap();
        write_schema_file(
            dir.path(),
            "schema.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );
        let v = yaml_value("./schema.yaml");
        let resolved = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap();
        assert!(resolved.simplified.is_some());
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert_eq!(required[0], "title");
    }

    #[cfg(feature = "file")]
    #[test]
    fn referenced_file_is_recorded_as_dependency_edge() {
        // Editing `schema.yaml`'s own type must be able to invalidate a cached
        // effective schema, so the referenced file itself is a dependency edge.
        let dir = tempfile::tempdir().unwrap();
        let path = write_schema_file(
            dir.path(),
            "schema.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );
        let v = yaml_value("./schema.yaml");
        let resolved = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap();
        assert_eq!(resolved.referenced_files, vec![canonical_path(&path)]);
    }

    #[test]
    fn inline_mapping_records_no_referenced_files() {
        let v = yaml_value("title: 'string(required)'");
        let resolved = resolve_yaml_schema(&v, Path::new("."), &biscuit_file::FileResolutionContext::new(Path::new(".")), ShippedSources::NONE).unwrap();
        assert!(resolved.referenced_files.is_empty());
    }

    #[cfg(feature = "file")]
    #[test]
    fn root_union_string_arm_records_referenced_file() {
        // A root-union string arm's file is a dependency edge like a top-level
        // referenced file; an inline arm contributes none.
        let dir = tempfile::tempdir().unwrap();
        let arm = write_schema_file(
            dir.path(),
            "arm.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );
        let v = yaml_value("- ./arm.yaml\n- name: string\n");
        let resolved = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap();
        assert_eq!(resolved.referenced_files, vec![canonical_path(&arm)]);
    }

    #[cfg(feature = "file")]
    #[test]
    fn resolves_raw_json_schema_file_reference() {
        let dir = tempfile::tempdir().unwrap();
        write_schema_file(
            dir.path(),
            "schema.json",
            r#"{"$schema":"https://json-schema.org/draft/2020-12/schema","type":"object","properties":{"x":{"type":"number"}}}"#,
        );
        let v = yaml_value("./schema.json");
        let resolved = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap();
        assert!(resolved.simplified.is_none());
        assert_eq!(resolved.json_schema["properties"]["x"]["type"], "number");
    }

    #[cfg(feature = "file")]
    #[test]
    fn yaml_without_schema_key_is_not_a_schema_document() {
        let dir = tempfile::tempdir().unwrap();
        write_schema_file(
            dir.path(),
            "no-schema.yaml",
            "title: hello\nproperties:\n  x:\n    type: number\n",
        );
        let v = yaml_value("./no-schema.yaml");
        let err = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::NotASchemaDocument { reason: NotSchemaReason::NoSchemaProperty, .. }), "{err:?}");
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_simplified_map_is_not_a_schema_document() {
        let dir = tempfile::tempdir().unwrap();
        let path = write_schema_file(
            dir.path(),
            "schema.yaml",
            "source_marker: string(required)\nspec: 'file(eager; required)'\ncaller_spec: 'file(eager; required)'\n",
        );
        let err = resolve_yaml_schema(&yaml_value("./schema.yaml"), dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap_err();
        match err {
            SchemaError::NotASchemaDocument { path: rejected, reason: NotSchemaReason::NoSchemaProperty, .. } => {
                assert_eq!(rejected, path);
            }
            other => panic!("expected NotASchemaDocument, got {other:?}"),
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn raw_yaml_maps_are_rejected_and_envelopes_report_no_advisory() {
        let raw = [
            ("object-properties.yaml", "type: object\nproperties:\n  name:\n    type: string\n"),
            ("format.yaml", "format: string\n"),
            ("title.yaml", "title: string(required)\n"),
            ("comment.yaml", "$comment: string\n"),
            ("custom-dollar.yaml", "$custom: string\n"),
            ("custom-extension.yaml", "x-custom: string\n"),
            ("mixed.yaml", "name: string(required)\ncount: 1\n"),
            ("invalid.yaml", "name: string(min(nope))\n"),
        ];
        let dir = tempfile::tempdir().unwrap();
        for (name, body) in raw {
            write_schema_file(dir.path(), name, body);
            let err = resolve_yaml_schema(&yaml_value(&format!("./{name}")), dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE)
                .expect_err(name);
            assert!(
                matches!(err, SchemaError::NotASchemaDocument { reason: NotSchemaReason::NoSchemaProperty, .. }),
                "{name}: {err:?}"
            );
        }

        write_schema_file(dir.path(), "kinded.yaml", "kind: schema\ntypes:\n  name: string(required)\n");
        let err = resolve_yaml_schema(&yaml_value("./kinded.yaml"), dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::NotASchemaDocument { reason: NotSchemaReason::TypesOnly, .. }), "{err:?}");

        write_schema_file(dir.path(), "target.yaml", "$schema:\n  name: string(required)\n");
        write_schema_file(dir.path(), "scalar.yaml", "$schema: ./target.yaml\n");
        for name in ["target.yaml", "scalar.yaml"] {
            let resolved = resolve_yaml_schema(&yaml_value(&format!("./{name}")), dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap();
            assert!(resolved.advisories.is_empty(), "{name}");
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn root_union_arm_naming_a_raw_map_fails_with_that_file() {
        let dir = tempfile::tempdir().unwrap();
        let z_path = write_schema_file(dir.path(), "z.yaml", "zeta: string(required)\n");
        write_schema_file(dir.path(), "a.yaml", "$schema:\n  alpha: number(default(1))\n");
        for value in ["- ./a.yaml\n- ./z.yaml\n", "./root.yaml"] {
            write_schema_file(dir.path(), "root.yaml", "$schema:\n  - ./a.yaml\n  - ./z.yaml\n");
            let err = resolve_yaml_schema(
                &yaml_value(value),
                dir.path(),
                &biscuit_file::FileResolutionContext::new(dir.path()),
                ShippedSources::NONE,
            )
            .unwrap_err();
            let mut cause: &dyn std::error::Error = &err;
            let rejected = loop {
                if let Some(SchemaError::NotASchemaDocument { path, reason, .. }) = cause.downcast_ref::<SchemaError>() {
                    break Some((path.clone(), *reason));
                }
                match cause.source() {
                    Some(next) => cause = next,
                    None => break None,
                }
            };
            assert_eq!(rejected, Some((z_path.clone(), NotSchemaReason::NoSchemaProperty)), "{value}: {err:?}");
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn non_object_yaml_is_not_a_schema_document() {
        let dir = tempfile::tempdir().unwrap();
        write_schema_file(dir.path(), "bad.yaml", "- one\n- two\n");
        let v = yaml_value("./bad.yaml");
        let err = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::NotASchemaDocument { reason: NotSchemaReason::NotAMapping, .. }), "{err:?}");
    }

    #[cfg(feature = "file")]
    #[test]
    fn missing_file_errors_with_no_match() {
        let dir = tempfile::tempdir().unwrap();
        let v = yaml_value("./nope.yaml");
        let err = resolve_yaml_schema(&v, dir.path(), &biscuit_file::FileResolutionContext::new(dir.path()), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::NoMatch { bare_name: false, .. }), "{err:?}");
        assert!(!err.to_string().contains("::file-links"), "a plain miss has no glob hint: {err}");
    }

    /// A `$schema` reference that looks like a glob names one file; its miss
    /// is a `NoMatch` carrying the literal-glob hint. A malformed reference is
    /// `Unresolved` with its syntax error and carries no hint, whatever its
    /// text.
    #[cfg(feature = "file")]
    #[test]
    fn literal_glob_miss_hints_and_invalid_syntax_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());

        let glob = resolve_yaml_schema(&yaml_value("./schemas/*.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap_err();
        assert!(matches!(glob, SchemaError::NoMatch { .. }), "{glob:?}");
        assert!(glob.to_string().contains("::file-links"), "{glob}");

        let malformed = resolve_yaml_schema(&yaml_value("~user/*.yaml"), dir.path(), &context, ShippedSources::NONE).unwrap_err();
        assert!(matches!(malformed, SchemaError::Unresolved { .. }), "{malformed:?}");
        assert!(!malformed.to_string().contains("::file-links"), "{malformed}");
    }

    #[test]
    fn baseline_merge_adds_baseline_only_props() {
        let baseline = json!({
            "type": "object",
            "properties": {
                "owner": { "type": "string" }
            },
            "required": ["owner"]
        });
        let doc = json!({
            "type": "object",
            "properties": {
                "title": { "type": "string" }
            },
            "required": ["title"]
        });
        let merged = merge_baseline(&baseline, doc).unwrap();
        let props = merged["properties"].as_object().unwrap();
        assert!(props.contains_key("owner"));
        assert!(props.contains_key("title"));
        let required = merged["required"].as_array().unwrap();
        let names: Vec<&str> = required.iter().map(|v| v.as_str().unwrap()).collect();
        assert!(names.contains(&"owner"));
        assert!(names.contains(&"title"));
    }

    #[test]
    fn baseline_merge_document_wins_on_conflict() {
        let baseline = json!({
            "type": "object",
            "properties": {
                "title": { "type": "number" }
            }
        });
        let doc = json!({
            "type": "object",
            "properties": {
                "title": { "type": "string" }
            }
        });
        let merged = merge_baseline(&baseline, doc).unwrap();
        assert_eq!(merged["properties"]["title"]["type"], "string");
    }

    #[test]
    fn baseline_must_be_simple_object_schema() {
        let baseline = json!({
            "type": "object",
            "patternProperties": { "^x": {} }
        });
        let doc = json!({"type":"object","properties":{}});
        let err = merge_baseline(&baseline, doc).unwrap_err();
        assert!(matches!(err, SchemaError::Baseline { .. }));
    }

    #[test]
    fn closed_baseline_is_admitted_without_closing_the_document() {
        let baseline = json!({
            "type": "object",
            "properties": { "owner": { "type": "string" } },
            "additionalProperties": false,
        });
        let doc = json!({"type":"object","properties":{}});
        let merged = merge_baseline(&baseline, doc).unwrap();
        assert_eq!(merged["properties"]["owner"]["type"], "string");
        assert!(merged.get("additionalProperties").is_none(), "{merged}");
    }

    #[test]
    fn baseline_rejects_additional_properties_schema() {
        let baseline = json!({
            "type": "object",
            "properties": { "owner": { "type": "string" } },
            "additionalProperties": { "type": "string" },
        });
        let doc = json!({"type":"object","properties":{}});
        let err = merge_baseline(&baseline, doc).unwrap_err();
        assert!(matches!(err, SchemaError::Baseline { .. }));
    }

    #[test]
    fn baseline_permits_additional_properties_true() {
        // SimplifiedSchema-generated baselines emit `additionalProperties:
        // true`; permitting that keeps the generated path working.
        let baseline = json!({
            "type": "object",
            "properties": { "owner": { "type": "string" } },
            "additionalProperties": true,
        });
        let doc = json!({"type":"object","properties":{}});
        merge_baseline(&baseline, doc).unwrap();
    }

    #[test]
    fn baseline_merge_into_root_union_applies_per_arm() {
        let baseline = json!({
            "type": "object",
            "properties": {
                "owner": { "type": "string" }
            }
        });
        let doc = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "anyOf": [
                {"type":"object","properties":{"title":{"type":"string"}}},
                {"type":"object","properties":{"name":{"type":"string"}}}
            ]
        });
        let merged = merge_baseline(&baseline, doc).unwrap();
        let arms = merged["anyOf"].as_array().unwrap();
        for arm in arms {
            assert!(arm["properties"].get("owner").is_some());
        }
    }

    // ── `generated` baseline merge audit (Phase 2) ──────────────────────────

    /// A baseline `generated; required` property must NOT get force-added to
    /// the merged `required` list. The convert layer suppresses the
    /// `required` entry for generated properties, so by the time the baseline
    /// reaches `merge_baseline` its `required` array already excludes the
    /// generated property — the merge has nothing to copy over. This test
    /// proves that contract end-to-end (SimplifiedSchema → JSON Schema →
    /// merge_baseline) and guards against a future regression that re-introduces
    /// generated properties into the baseline `required` list.
    #[test]
    fn baseline_generated_required_property_is_not_force_added_to_required() {
        // Build the baseline via the real convert path so the audit reflects
        // the actual baseline shape a library caller hands to merge_baseline.
        let baseline_yaml = "ctx_today: 'string(generated; required)'";
        let baseline_value: YamlValue = serde_yaml_ng::from_str(baseline_yaml).unwrap();
        let baseline_schema = parse_yaml_schema(&baseline_value).unwrap();
        let baseline_json = to_json_schema(&baseline_schema).unwrap();

        // Sanity: the generated property is absent from the baseline's own
        // `required` array (this is the convert-level suppression).
        assert!(
            baseline_json.get("required").is_none(),
            "baseline must not carry a static `required` entry for a generated property: {baseline_json:?}"
        );

        // A document schema that does not declare `ctx_today`.
        let doc = json!({
            "type": "object",
            "properties": {
                "title": { "type": "string" }
            }
        });
        let merged = merge_baseline(&baseline_json, doc).unwrap();

        // The generated property is copied across (it is baseline-only), but
        // the merged `required` list must NOT contain it.
        assert!(
            merged["properties"].get("ctx_today").is_some(),
            "generated baseline property should be merged into properties: {merged:?}"
        );
        let required = merged.get("required").and_then(|r| r.as_array());
        match required {
            None => { /* no required array at all — also fine */ }
            Some(arr) => {
                let names: Vec<&str> = arr.iter().filter_map(|v| v.as_str()).collect();
                assert!(
                    !names.contains(&"ctx_today"),
                    "generated baseline property must not be force-added to required: {merged:?}"
                );
            }
        }
    }

    /// End-to-end: a baseline that models `ctx` as a nested object with a
    /// `generated; required` inner `today` property merges cleanly, and an
    /// authored document omitting `ctx` entirely validates. This mirrors the
    /// motivating shape: Darkmatter's `ctx` context variables.
    #[test]
    fn baseline_nested_ctx_generated_validates_when_ctx_absent() {
        use crate::validate::build_structural_validator;
        let baseline_yaml = "ctx:\n  today: \"date(generated; required)\"";
        let baseline_value: YamlValue = serde_yaml_ng::from_str(baseline_yaml).unwrap();
        let baseline_schema = parse_yaml_schema(&baseline_value).unwrap();
        let baseline_json = to_json_schema(&baseline_schema).unwrap();

        let doc = json!({"type": "object", "properties": {}});
        let merged = merge_baseline(&baseline_json, doc).unwrap();
        let validator = build_structural_validator(&merged).unwrap();

        // Authored document omits `ctx` entirely — validates.
        assert!(
            validator.is_valid(&json!({ "title": "Hello" })),
            "authored doc omitting generated ctx must validate: merged={merged:?}"
        );
        // Host supplies a wrongly-typed `ctx.today` — fails type validation.
        assert!(
            !validator.is_valid(&json!({ "ctx": { "today": 42 } })),
            "wrongly-typed ctx.today must fail: merged={merged:?}"
        );
        // Host supplies a correctly-typed `ctx.today` — validates.
        assert!(
            validator.is_valid(&json!({ "ctx": { "today": "2026-07-04" } })),
            "correctly-typed ctx.today must validate: merged={merged:?}"
        );
    }
}

/// Tests for the schema-plus composition primitives
/// (`darkmatter/features/2026-07-08-schema-plus/`): cross-file named-type
/// imports (Feature B), `example(...)` resolution (Feature A), and end-to-end
/// fixture validation of the acceptance corpus through the public resolve path.
#[cfg(test)]
mod schema_plus_phase1 {
    use super::*;
    use std::path::PathBuf;

    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    /// Resolves the `$schema` block of a written schema file from its own dir.
    fn resolve_file(dir: &Path, name: &str) -> Result<ResolvedSchema, SchemaError> {
        let raw = std::fs::read_to_string(dir.join(name)).unwrap();
        let fm: YamlValue = serde_yaml_ng::from_str(&raw).unwrap();
        let schema_value = fm
            .get("$schema")
            .expect("schema file must have a `$schema` key");
        resolve_yaml_schema(schema_value, dir, &biscuit_file::FileResolutionContext::new(dir), ShippedSources::NONE)
    }

    // ── Feature B — `@` cross-file named-type import ─────────────────────

    #[cfg(feature = "file")]
    #[test]
    fn expands_named_type_import() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "types.yaml",
            "$schema:\n  type: 'enum(string, number; required)'\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  value: type@./types.yaml\n",
        );
        let resolved = resolve_file(dir.path(), "main.yaml").expect("import must resolve");
        // `value` inherits the definition's `required`, so it is not
        // null-wrapped: the inlined enum sits at the property root.
        let value = &resolved.json_schema["properties"]["value"];
        assert!(
            value["enum"].is_array(),
            "`value` must inline the target's `type` enum: {value}"
        );
        assert_eq!(resolved.json_schema["required"], serde_json::json!(["value"]));
    }

    #[test]
    fn resolves_this_self_import() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "self.yaml",
            "$schema:\n  type: 'enum(a, b; required)'\n  value: type@this\n",
        );
        let resolved = resolve_file(dir.path(), "self.yaml").expect("`@this` must resolve");
        let value = &resolved.json_schema["properties"]["value"];
        assert!(
            value["enum"].is_array(),
            "`value` must inline the same-file `type` enum and its `required`: {value}"
        );
        assert_eq!(
            resolved.json_schema["required"],
            serde_json::json!(["type", "value"])
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn expands_array_named_type_import() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "types.yaml",
            "$schema:\n  parameter:\n    \"<string>\": any\n    $constraints:\n      min-keys: 1\n      max-keys: 1\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  parameters: parameter[]@./types.yaml\n",
        );
        let resolved = resolve_file(dir.path(), "main.yaml").expect("array import must resolve");
        let arm = &resolved.json_schema["properties"]["parameters"]["anyOf"][1];
        assert_eq!(
            arm["type"], "array",
            "`parameter[]@file` must inline an array: {arm}"
        );
    }

    #[test]
    fn import_from_missing_file_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  value: type@./nope.yaml\n",
        );
        let err = resolve_file(dir.path(), "main.yaml").expect_err("missing import file must error");
        assert!(
            !matches!(err, SchemaError::Grammar { .. }),
            "a missing import target must be a resolution error, not a grammar error: {err:?}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn import_of_missing_type_name_errors() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "types.yaml", "$schema:\n  type: 'enum(a, b)'\n");
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  value: missing@./types.yaml\n",
        );
        let err =
            resolve_file(dir.path(), "main.yaml").expect_err("undefined named type must error");
        let SchemaError::UnknownNamedType { name, namespace, site } = err else {
            panic!("an undefined named type must be UnknownNamedType: {err:?}");
        };
        assert_eq!(name, "missing");
        assert_eq!(
            namespace,
            SchemaSourceId::File(canonical_path(&dir.path().join("types.yaml")))
        );
        assert_eq!(site.source, SchemaSourceId::InlineDocument);
        assert_eq!(site.path, SchemaSourcePath::root().property("value"));
    }

    #[cfg(feature = "file")]
    #[test]
    fn import_cycle_is_detected() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "a.yaml",
            "$schema:\n  type: type@./b.yaml\n",
        );
        write(
            dir.path(),
            "b.yaml",
            "$schema:\n  type: type@./a.yaml\n",
        );
        let err = resolve_file(dir.path(), "a.yaml").expect_err("import cycle must error");
        // An alias cycle never descends into a child value, so it is the
        // typed cycle error rather than a grammar error.
        let SchemaError::NonDescendingCycle { cycles } = &err else {
            panic!("an alias cycle must be a NonDescendingCycle: {err:?}");
        };
        assert_eq!(cycles.len(), 1, "{err:?}");
        assert_eq!(cycles[0].len(), 2, "both references form the cycle: {err:?}");
    }

    #[test]
    fn constrained_import_applies_use_site_constraint() {
        // `Name(constraints)@file` applies the import-site constraint to the
        // inlined value type. Here the named `type` has no presence of its
        // own, so `type(required)@this` alone makes `value` required.
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "self.yaml",
            "$schema:\n  type: 'enum(a, b)'\n  value: type(required)@this\n",
        );
        let resolved = resolve_file(dir.path(), "self.yaml").expect("constrained import resolves");
        // `value` is required, so it is not null-wrapped: the enum lives at the
        // property root, not under an `anyOf` null wrapper.
        let value = &resolved.json_schema["properties"]["value"];
        assert!(
            value["enum"].is_array(),
            "constrained import must inline the enum at the property root: {value}"
        );
        let required = resolved.json_schema["required"]
            .as_array()
            .expect("required array");
        assert!(
            required.iter().any(|v| v == "value"),
            "`type(required)@this` must mark `value` required: {required:?}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn import_from_non_simplified_file_errors() {
        // A raw JSON Schema file exposes no named types, so importing from it is
        // an ambiguous-reference error, not a grammar error.
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "raw.json",
            r#"{"type":"object","properties":{"x":{"type":"number"}}}"#,
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  value: type@./raw.json\n",
        );
        let err = resolve_file(dir.path(), "main.yaml")
            .expect_err("import from a raw JSON Schema must error");
        assert!(
            matches!(err, SchemaError::NotASchemaDocument { reason: NotSchemaReason::NoSchemaProperty, .. }),
            "importing from a non-SimplifiedSchema file must be an ambiguous-reference error: {err:?}"
        );
    }

    #[test]
    fn unresolved_import_reaching_conversion_is_a_convert_error() {
        // The resolver is the only inliner: a `SchemaRoot` still carrying
        // a `TypeExpr::Imported` at conversion time is a hard `Convert` error
        // (parity with an unresolved root-union `FileRef`).
        let atom = crate::simplified::grammar::parse_type_expr(
            "value",
            "type@./types.yaml",
        )
        .expect("import expression parses");
        let mut shape = SchemaShape::new();
        shape
            .properties
            .insert("value".into(), PropertyDef::Single(atom));
        let err = to_json_schema(&SchemaRoot::Single(shape))
            .expect_err("an unresolved import must not convert");
        assert!(
            matches!(err, SchemaError::Convert { .. }),
            "an unresolved import reaching conversion must be a Convert error: {err:?}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn import_records_dependency_edge() {
        // The resolved product records the imported file as a dependency edge so
        // a warm cache / DMLS index can invalidate on imported-file change.
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "types.yaml",
            "$schema:\n  type: 'enum(a, b)'\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  value: type@./types.yaml\n",
        );
        let resolved = resolve_file(dir.path(), "main.yaml").expect("import resolves");
        let expected = canonical_path(&dir.path().join("types.yaml"));
        assert!(
            resolved.imports.contains(&expected),
            "resolved schema must record the imported file as a dependency edge: {:?}",
            resolved.imports
        );
    }

    // ── Feature A — `example(...)` resolution ────────────────────────────

    /// A minimal valid example artifact (envelope-conformant).
    const VALID_EXAMPLE: &str =
        "kind: example\ninvocation: \"{{ ctx.today }}\"\nreturns: \"2024-12-25\"\ndescription: d\n";

    #[cfg(feature = "file")]
    #[test]
    fn example_resolves_and_emits_resolved_object() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "today-example.yaml", VALID_EXAMPLE);
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  today: \"date(example(./today-example.yaml))\"\n",
        );
        let resolved = resolve_file(dir.path(), "main.yaml").expect("example must resolve");
        // `today` is optional, so `x-darkmatter-example` rides on the outer
        // (nullable) property wrapper, not the typed date arm.
        let examples = &resolved.json_schema["properties"]["today"]["x-darkmatter-example"];
        assert!(examples.is_array(), "expected resolved example array: {examples}");
        assert_eq!(
            examples[0]["kind"], "example",
            "reference string must be replaced by the resolved example object: {examples}"
        );
        // And the resolved file is recorded as a dependency edge.
        let expected = canonical_path(&dir.path().join("today-example.yaml"));
        assert!(
            resolved.examples.contains(&expected),
            "resolved example file must be a dependency edge: {:?}",
            resolved.examples
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn multiple_examples_resolve_to_multiple_objects() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "a.yaml", VALID_EXAMPLE);
        write(dir.path(), "b.yaml", VALID_EXAMPLE);
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  today: \"date(example(./a.yaml, ./b.yaml))\"\n",
        );
        let resolved = resolve_file(dir.path(), "main.yaml").expect("examples must resolve");
        let examples = resolved.json_schema["properties"]["today"]["x-darkmatter-example"]
            .as_array()
            .expect("resolved example array");
        assert_eq!(examples.len(), 2, "both examples must resolve: {examples:?}");
    }

    #[cfg(feature = "file")]
    #[test]
    fn example_resolves_relative_subdirectory_path() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("ctx")).unwrap();
        write(dir.path(), "ctx/today-example.yaml", VALID_EXAMPLE);
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  today: \"date(example(./ctx/today-example.yaml))\"\n",
        );
        let resolved = resolve_file(dir.path(), "main.yaml").expect("subdir example resolves");
        assert!(
            resolved.json_schema["properties"]["today"]["x-darkmatter-example"][0]["kind"]
                == "example"
        );
    }

    #[test]
    fn missing_example_file_is_a_schema_load_error() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  today: \"date(example(./nope.yaml))\"\n",
        );
        let err = resolve_file(dir.path(), "main.yaml").expect_err("missing example must error");
        assert!(
            !matches!(err, SchemaError::Grammar { .. }),
            "a missing example file must be a schema-load error, not a grammar error: {err:?}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn malformed_example_envelope_is_a_schema_load_error() {
        let dir = tempfile::tempdir().unwrap();
        // `kind` is required and must be the `example` enum; `sample` fails.
        write(
            dir.path(),
            "bad-example.yaml",
            "kind: sample\ninvocation: \"x\"\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  today: \"date(example(./bad-example.yaml))\"\n",
        );
        let err =
            resolve_file(dir.path(), "main.yaml").expect_err("malformed example must error");
        assert!(
            matches!(err, SchemaError::InvalidExample { .. }),
            "a malformed example artifact must be an InvalidExample error: {err:?}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn invalid_inherited_parameters_is_a_schema_load_error() {
        let dir = tempfile::tempdir().unwrap();
        // A two-key parameter map violates the exact one-key arity (O-A4).
        write(
            dir.path(),
            "bad-params.yaml",
            "kind: example\nparameters:\n  - a: 1\n    b: 2\ninvocation: \"f(a, b)\"\nreturns: x\ndescription: d\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  today: \"date(example(./bad-params.yaml))\"\n",
        );
        let err = resolve_file(dir.path(), "main.yaml")
            .expect_err("invalid parameters must error");
        match err {
            SchemaError::InvalidExample { message, .. } => {
                assert!(
                    message.contains("parameters"),
                    "error must name the parameters failure: {message}"
                );
            }
            other => panic!("expected InvalidExample, got {other:?}"),
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn example_returns_matching_target_type_resolves() {
        // Positive guard: a required, concretely-typed property whose example
        // `returns` matches the annotated target type resolves cleanly.
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "count-example.yaml",
            "kind: example\ninvocation: \"count()\"\nreturns: 3\ndescription: d\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  count: \"number(required; example(./count-example.yaml))\"\n",
        );
        let resolved =
            resolve_file(dir.path(), "main.yaml").expect("matching-type example must resolve");
        let examples = &resolved.json_schema["properties"]["count"]["x-darkmatter-example"];
        assert_eq!(
            examples[0]["kind"], "example",
            "example must resolve when its `returns` matches the number target: {examples}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn example_returns_wrong_target_type_is_a_schema_load_error() {
        // The core gap this fix closes: a well-formed envelope whose `returns`
        // is the wrong type for the annotated property (string `returns` on a
        // `number` property) must fail at load with `InvalidExample`, not slip
        // through because only the envelope was checked.
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "bad-returns.yaml",
            "kind: example\ninvocation: \"count()\"\nreturns: \"not-a-number\"\ndescription: d\n",
        );
        write(
            dir.path(),
            "main.yaml",
            "$schema:\n  count: \"number(required; example(./bad-returns.yaml))\"\n",
        );
        let err = resolve_file(dir.path(), "main.yaml")
            .expect_err("wrong-typed example `returns` must error");
        match err {
            SchemaError::InvalidExample { message, .. } => assert!(
                message.contains("annotated target type"),
                "error must name the target-type mismatch: {message}"
            ),
            other => panic!("expected InvalidExample, got {other:?}"),
        }
    }

    #[test]
    fn example_this_targets_the_current_file() {
        // `example(this)` targets the schema file itself. Here that file is a
        // valid example artifact, so `this` resolution loads and validates it.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("self-example.yaml");
        std::fs::write(&path, VALID_EXAMPLE).unwrap();

        let mut json = serde_json::json!({
            "type": "object",
            "properties": {
                "demo": { "type": "string", "x-darkmatter-example": ["this"] }
            }
        });
        let deps = resolve_document_examples(
            &mut json,
            dir.path(),
            Some(&path),
            &[],
            &FileResolutionContext::new(dir.path()),
            &mut BTreeSet::new(),
            &ExampleSites::default(),
        )
            .expect("`this` example must resolve");
        assert_eq!(
            json["properties"]["demo"]["x-darkmatter-example"][0]["kind"],
            "example"
        );
        assert!(deps.contains(&canonical_path(&path)));
    }

    #[test]
    fn schema_without_examples_leaves_json_unchanged() {
        // Fast path: a schema with no `example(...)` records no example edges
        // and its compiled JSON is untouched.
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "main.yaml", "$schema:\n  today: date\n");
        let resolved = resolve_file(dir.path(), "main.yaml").expect("resolves");
        assert!(resolved.examples.is_empty());
        assert!(
            resolved.json_schema["properties"]["today"]
                .get("x-darkmatter-example")
                .is_none()
        );
    }

    // ── Fixture validation (acceptance corpus) ───────────────────────────

    fn feature_dir() -> PathBuf {
        biscuit_test_harness::manifest_dir!()
            .join("..")
            .join("..")
            .join("darkmatter")
            .join("features")
            .join("_completed")
            .join("2026-07-08-schema-plus")
    }

    fn fixture_json(name: &str) -> serde_json::Value {
        let raw = std::fs::read_to_string(feature_dir().join(name)).expect("read fixture");
        let y: YamlValue = serde_yaml_ng::from_str(&raw).expect("parse fixture yaml");
        serde_json::to_value(&y).expect("fixture yaml -> json")
    }

    /// Validates a corpus fixture through the same example-artifact path a
    /// schema load uses (envelope + `parameters` shape, with native-value
    /// coercion for the `{ frontmatter: yaml }` arm).
    fn assert_fixture_valid(name: &str) {
        assert!(
            feature_dir().join(name).exists(),
            "fixture `{name}` must exist (path check to isolate harness issues from feature gaps)"
        );
        let doc = fixture_json(name);
        super::super::example::validate_example_object(name, &doc)
            .unwrap_or_else(|err| panic!("example envelope must validate fixture `{name}`: {err}"));
    }

    /// Drift guard: the on-disk `example.yaml` envelope fixture compiles to the
    /// same JSON Schema as the built-in [`super::super::example::EXAMPLE_ENVELOPE_YAML`],
    /// so the acceptance corpus and the runtime validator stay in lockstep.
    #[test]
    fn example_envelope_matches_fixture() {
        let dir = feature_dir();
        let raw = std::fs::read_to_string(dir.join("example.yaml")).expect("read example.yaml");
        let fm: YamlValue = serde_yaml_ng::from_str(&raw).expect("parse example.yaml");
        let schema_value = fm.get("$schema").expect("example.yaml has a `$schema` key");
        let fixture_json =
            resolve_yaml_schema(schema_value, &dir, &biscuit_file::FileResolutionContext::new(&dir), ShippedSources::NONE).expect("example.yaml envelope must resolve");

        let builtin: YamlValue = serde_yaml_ng::from_str(
            super::super::example::EXAMPLE_ENVELOPE_YAML,
        )
        .expect("built-in envelope parses");
        let builtin_json =
            to_json_schema(&parse_yaml_schema(&builtin).expect("built-in envelope parses"))
                .expect("built-in envelope converts");

        assert_eq!(
            fixture_json.json_schema, builtin_json,
            "on-disk example.yaml must match the built-in example envelope"
        );
    }

    #[test]
    fn example_validates_today_fixture() {
        assert_fixture_valid("today-example.yaml");
    }

    #[test]
    fn example_validates_as_unordered_list_fixture() {
        assert_fixture_valid("as_unordered_list-example.yaml");
    }

    #[test]
    fn example_validates_as_unordered_list_2_fixture() {
        assert_fixture_valid("as_unordered_list-example-2.yaml");
    }

    #[test]
    fn example_validates_as_unordered_list_fm_fixture() {
        assert_fixture_valid("as_unordered_list-example-fm.yaml");
    }
}

/// Phase 3 — bare-name schema-root resolution tests.
///
/// Bare names (`$schema: claudine.yaml`, `Name@claudine.yaml`,
/// `example(claudine.yaml)`) resolve against the schema-root list, nearest
/// first. Path-qualified references are untouched. A bare name not found in any
/// root but with a document-sibling file produces a `./name` suggestion.
#[cfg(test)]
mod bare_name_phase3 {
    use super::*;
    use super::select::is_bare_name;
    use biscuit_file::FileReference;
    use std::path::PathBuf;

    #[cfg(feature = "file")]
    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    #[cfg(feature = "file")]
    fn yaml_value(input: &str) -> YamlValue {
        serde_yaml_ng::from_str(input).expect("yaml parse")
    }

    fn parses_as_bare_name(raw: &str) -> bool {
        FileReference::new(raw).is_ok_and(|file_ref| is_bare_name(&file_ref))
    }

    // ── Parsed bare-name classification ─────────────────────────────────

    #[test]
    fn bare_name_plain_filename() {
        assert!(parses_as_bare_name("claudine.yaml"));
        assert!(parses_as_bare_name("schema.yml"));
    }

    #[test]
    fn bare_name_rejects_path_separator() {
        assert!(!parses_as_bare_name("./claudine.yaml"));
        assert!(!parses_as_bare_name("docs/claudine.yaml"));
        assert!(!parses_as_bare_name("../types.yaml"));
        assert!(!parses_as_bare_name("/abs/schema.yaml"));
        assert!(!parses_as_bare_name(r"docs\schema.yaml"));
    }

    #[test]
    fn bare_name_rejects_special_and_recursive_classes() {
        for raw in [
            "@schema.yaml",
            "^schema.yaml",
            "%schema.yaml",
            "vault:schema.yaml",
            "vault::schema.yaml",
            "~/schema.yaml",
            "https://example.com/schema.yaml",
        ] {
            let file_ref = FileReference::new(raw).unwrap();
            assert!(!is_bare_name(&file_ref), "{raw} must not be a bare name");
        }
        assert!(matches!(
            FileReference::new("!schema.yaml"),
            Err(biscuit_file::FileReferenceError::InvalidSyntax(_))
        ));
    }

    #[test]
    fn invalid_reference_fails_before_bare_name_classification() {
        assert!(matches!(
            FileReference::new(""),
            Err(biscuit_file::FileReferenceError::InvalidSyntax(_))
        ));
        assert!(matches!(
            FileReference::new("%"),
            Err(biscuit_file::FileReferenceError::InvalidSyntax(_))
        ));
    }

    // ── $schema bare-name resolution ────────────────────────────────────

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_resolves_nearest_root_first() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        // Two schema roots: pkg/schemas (near) and schemas (far).
        fs::create_dir_all(root.join("pkg/schemas")).unwrap();
        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("pkg/docs")).unwrap();

        // Same filename in both roots — near wins.
        write(
            &root.join("pkg/schemas"),
            "claudine.yaml",
            "$schema:\n  prompt: 'string(required)'\n",
        );
        write(
            &root.join("schemas"),
            "claudine.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );

        let roots = vec![
            root.join("pkg/schemas"),
            root.join("schemas"),
        ];
        let v = yaml_value("claudine.yaml");
        let resolved =
            resolve_yaml_schema_with_roots(&v, &root.join("pkg/docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("pkg/docs")), ShippedSources::NONE).expect("resolves");

        // Near root wins → `prompt` is required.
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(
            required.iter().any(|v| v == "prompt"),
            "nearest root must win: {required:?}"
        );
        assert!(
            resolved.referenced_files.len() == 1,
            "one referenced file recorded"
        );
        assert!(
            resolved.referenced_files[0].ends_with(
                Path::new("pkg")
                    .join("schemas")
                    .join("claudine.yaml")
            ),
            "referenced file must be from the near root"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    #[serial_test::serial(schema_root_snapshot)]
    fn bare_name_root_probe_uses_captured_environment() {
        const NAME_VAR: &str = "DARKMATTER_SCHEMA_ROOT_NAME";
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let schemas = root.join("schemas");
        let docs = root.join("docs");
        fs::create_dir_all(&schemas).unwrap();
        fs::create_dir_all(&docs).unwrap();
        write(
            &schemas,
            "captured.yaml",
            "$schema:\n  captured: 'string(required)'\n",
        );

        let request_context = FileResolutionContext::from_snapshot(
            &docs,
            Some(root.join("captured-home")),
            std::collections::HashMap::from([(
                NAME_VAR.to_string(),
                "captured.yaml".to_string(),
            )]),
        );
        let prior_name = std::env::var_os(NAME_VAR);
        let prior_home = std::env::var_os("HOME");
        // SAFETY: this test is serialized while process-global state is changed.
        unsafe {
            std::env::set_var(NAME_VAR, "ambient.yaml");
            std::env::set_var("HOME", root.join("ambient-home"));
        }

        let value = yaml_value("'{{DARKMATTER_SCHEMA_ROOT_NAME}}'");
        let result = resolve_yaml_schema_with_roots(
            &value,
            &docs,
            std::slice::from_ref(&schemas),
            &request_context,
            ShippedSources::NONE,
        );

        match prior_name {
            Some(value) => unsafe { std::env::set_var(NAME_VAR, value) },
            None => unsafe { std::env::remove_var(NAME_VAR) },
        }
        match prior_home {
            Some(value) => unsafe { std::env::set_var("HOME", value) },
            None => unsafe { std::env::remove_var("HOME") },
        }

        let resolved = result.expect("captured schema name resolves");
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(required.iter().any(|value| value == "captured"));
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_resolves_from_far_root_when_near_lacks_it() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("pkg/schemas")).unwrap();
        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("pkg/docs")).unwrap();

        // Only far root has the file.
        write(
            &root.join("schemas"),
            "claudine.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );

        let roots = vec![
            root.join("pkg/schemas"),
            root.join("schemas"),
        ];
        let v = yaml_value("claudine.yaml");
        let resolved =
            resolve_yaml_schema_with_roots(&v, &root.join("pkg/docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("pkg/docs")), ShippedSources::NONE).expect("resolves");
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(required.iter().any(|v| v == "title"));
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_pins_to_schema_root_not_repository_root() {
        // The precedence flip made implicit resolution document-first. A
        // schema-root probe must stay pinned to its root: with a collision
        // between the repository root and a nearer configured schema root, the
        // schema root wins (feature review-1 Finding 4). An unpinned
        // (implicit) probe would let `<repo>/schema.yaml` shadow
        // `<repo>/schemas/schema.yaml` and silently validate the wrong schema.
        let tmp = tempfile::tempdir().unwrap();
        // Canonicalize so macOS `/var` -> `/private/var` matches the workdir
        // `gix` reports for repository discovery.
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        // A real git repo makes the repository-root collision representative of
        // the request context used by composition hosts.
        gix::init(&root).unwrap();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        // Collision: same bare name at the repository root and the configured
        // schema root, each with a distinguishing required field.
        write(
            &root,
            "schema.yaml",
            "$schema:\n  repo_wins: 'string(required)'\n",
        );
        write(
            &root.join("schemas"),
            "schema.yaml",
            "$schema:\n  schema_root_wins: 'string(required)'\n",
        );

        let roots = vec![root.join("schemas")];
        let v = yaml_value("schema.yaml");
        let resolved =
            resolve_yaml_schema_with_roots(&v, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).expect("resolves");

        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(
            required.iter().any(|v| v == "schema_root_wins"),
            "configured schema root must win over the repository root: {required:?}"
        );
        assert!(
            !required.iter().any(|v| v == "repo_wins"),
            "repository-root file must not be selected: {required:?}"
        );
        assert_eq!(resolved.referenced_files.len(), 1);
        assert!(
            resolved.referenced_files[0]
                .to_string_lossy()
                .contains("schemas"),
            "referenced file must come from the configured schema root: {:?}",
            resolved.referenced_files[0]
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_ordering_survives_repository_root_collision() {
        // Nearest-first ordering across multiple configured roots must hold even
        // when the repository root also carries the colliding name. The near
        // root wins; neither the far root nor the repository root shadows it.
        let tmp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        gix::init(&root).unwrap();

        fs::create_dir_all(root.join("near")).unwrap();
        fs::create_dir_all(root.join("far")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        write(
            &root,
            "schema.yaml",
            "$schema:\n  repo_wins: 'string(required)'\n",
        );
        write(
            &root.join("near"),
            "schema.yaml",
            "$schema:\n  near_wins: 'string(required)'\n",
        );
        write(
            &root.join("far"),
            "schema.yaml",
            "$schema:\n  far_wins: 'string(required)'\n",
        );

        let roots = vec![root.join("near"), root.join("far")];
        let v = yaml_value("schema.yaml");
        let resolved =
            resolve_yaml_schema_with_roots(&v, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).expect("resolves");

        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(
            required.iter().any(|v| v == "near_wins"),
            "nearest configured root must win: {required:?}"
        );
        assert!(
            !required.iter().any(|v| v == "far_wins" || v == "repo_wins"),
            "neither the far root nor the repository root may shadow the near root: {required:?}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn path_qualified_ref_unchanged_with_roots() {
        // A `./`-prefixed reference must NOT use schema roots.
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        // Schema file in docs (sibling), not in schemas root.
        write(
            &root.join("docs"),
            "local.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );
        // Different content in schemas root.
        write(
            &root.join("schemas"),
            "local.yaml",
            "$schema:\n  body: 'string(required)'\n",
        );

        let roots = vec![root.join("schemas")];
        let v = yaml_value("./local.yaml");
        let resolved =
            resolve_yaml_schema_with_roots(&v, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).expect("resolves");

        // `./local.yaml` resolves to the sibling, not the root.
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(
            required.iter().any(|v| v == "title"),
            "path-qualified ref must use document dir, not schema roots"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn sibling_only_bare_name_produces_suggestion() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join("schemas")).unwrap();

        // Sibling file exists but schema root does NOT have it.
        write(
            &root.join("docs"),
            "local.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );

        let roots = vec![root.join("schemas")];
        let v = yaml_value("local.yaml");
        let err = resolve_yaml_schema_with_roots(&v, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).unwrap_err();

        match err {
            SchemaError::BareNameSiblingExists {
                reference,
                suggestion,
                ..
            } => {
                assert_eq!(reference, "local.yaml");
                assert_eq!(suggestion, "./local.yaml");
            }
            other => panic!("expected BareNameSiblingExists, got {other:?}"),
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_not_found_no_sibling_is_no_match() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("docs")).unwrap();
        fs::create_dir_all(root.join("schemas")).unwrap();

        let roots = vec![root.join("schemas")];
        let v = yaml_value("nonexistent.yaml");
        let err = resolve_yaml_schema_with_roots(&v, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).unwrap_err();
        assert!(matches!(err, SchemaError::NoMatch { bare_name: true, .. }), "{err:?}");
    }

    #[cfg(feature = "file")]
    #[test]
    fn no_roots_preserves_legacy_behavior() {
        // Without schema_roots, a bare name resolves relative to base_dir
        // (backward compatibility).
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        write(
            root,
            "sibling.yaml",
            "$schema:\n  title: 'string(required)'\n",
        );

        let v = yaml_value("sibling.yaml");
        let resolved = resolve_yaml_schema(&v, root, &biscuit_file::FileResolutionContext::new(root), ShippedSources::NONE).expect("resolves via legacy path");
        let required = resolved.json_schema["required"].as_array().unwrap();
        assert!(required.iter().any(|v| v == "title"));
    }

    // ── Name@file import bare-name resolution ──────────────────────────

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_import_resolves_via_schema_roots() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        // types.yaml lives in the schema root.
        write(
            &root.join("schemas"),
            "types.yaml",
            "$schema:\n  base: 'enum(a, b)'\n",
        );
        // main schema references it with a bare name.
        write(
            &root.join("docs"),
            "main.yaml",
            "$schema:\n  value: base@types.yaml\n",
        );

        let roots = vec![root.join("schemas")];
        let main_raw = std::fs::read_to_string(root.join("docs/main.yaml")).unwrap();
        let main_yaml: YamlValue = serde_yaml_ng::from_str(&main_raw).unwrap();
        let schema_value = main_yaml.get("$schema").unwrap();

        let resolved = resolve_yaml_schema_with_roots(schema_value, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE)
            .expect("import resolves via roots");

        // `value` should have the inlined enum from types.yaml.
        let value = &resolved.json_schema["properties"]["value"];
        let arm = &value["anyOf"][1];
        assert!(
            arm["enum"].is_array(),
            "bare-name import must resolve via schema roots: {value}"
        );
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_import_sibling_suggestion() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        // types.yaml is a sibling, not in any schema root.
        write(
            &root.join("docs"),
            "types.yaml",
            "$schema:\n  base: 'enum(a, b)'\n",
        );
        write(
            &root.join("docs"),
            "main.yaml",
            "$schema:\n  value: base@types.yaml\n",
        );

        let roots = vec![root.join("schemas")];
        let main_raw = std::fs::read_to_string(root.join("docs/main.yaml")).unwrap();
        let main_yaml: YamlValue = serde_yaml_ng::from_str(&main_raw).unwrap();
        let schema_value = main_yaml.get("$schema").unwrap();

        let err = resolve_yaml_schema_with_roots(schema_value, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE)
            .unwrap_err();
        assert!(
            matches!(err, SchemaError::BareNameSiblingExists { .. }),
            "sibling import must produce BareNameSiblingExists: {err:?}"
        );
    }

    // ── example(...) bare-name resolution ──────────────────────────────

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_example_resolves_via_schema_roots() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        const VALID_EXAMPLE: &str =
            "kind: example\ninvocation: \"x\"\nreturns: \"val\"\ndescription: d\n";

        // Example lives in the schema root.
        write(&root.join("schemas"), "demo-example.yaml", VALID_EXAMPLE);
        // Main schema references it with a bare name.
        write(
            &root.join("docs"),
            "main.yaml",
            "$schema:\n  demo: \"string(example(demo-example.yaml))\"\n",
        );

        let roots = vec![root.join("schemas")];
        let main_raw = std::fs::read_to_string(root.join("docs/main.yaml")).unwrap();
        let main_yaml: YamlValue = serde_yaml_ng::from_str(&main_raw).unwrap();
        let schema_value = main_yaml.get("$schema").unwrap();

        let resolved = resolve_yaml_schema_with_roots(schema_value, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE)
            .expect("example resolves via roots");

        let examples = &resolved.json_schema["properties"]["demo"]["x-darkmatter-example"];
        assert!(
            examples.is_array(),
            "bare-name example must resolve via schema roots: {examples}"
        );
        assert_eq!(examples[0]["kind"], "example");
    }

    #[cfg(feature = "file")]
    #[test]
    fn bare_name_example_sibling_suggestion() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        const VALID_EXAMPLE: &str =
            "kind: example\ninvocation: \"x\"\nreturns: \"val\"\ndescription: d\n";

        // Example is a sibling, not in schema root.
        write(&root.join("docs"), "demo-example.yaml", VALID_EXAMPLE);
        write(
            &root.join("docs"),
            "main.yaml",
            "$schema:\n  demo: \"string(example(demo-example.yaml))\"\n",
        );

        let roots = vec![root.join("schemas")];
        let main_raw = std::fs::read_to_string(root.join("docs/main.yaml")).unwrap();
        let main_yaml: YamlValue = serde_yaml_ng::from_str(&main_raw).unwrap();
        let schema_value = main_yaml.get("$schema").unwrap();

        let err = resolve_yaml_schema_with_roots(schema_value, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE)
            .unwrap_err();
        assert!(
            matches!(err, SchemaError::BareNameSiblingExists { .. }),
            "sibling example must produce BareNameSiblingExists: {err:?}"
        );
    }

    // ── Error display ──────────────────────────────────────────────────

    #[test]
    fn bare_name_sibling_display_includes_suggestion() {
        let err = SchemaError::BareNameSiblingExists {
            reference: "types.yaml".into(),
            suggestion: "./types.yaml".into(),
            site: None,
        };
        let msg = err.to_string();
        assert!(msg.contains("types.yaml"));
        assert!(msg.contains("./types.yaml"));
    }

    /// Proves the three reference kinds (`$schema`, `Name@file`, `example(...)`)
    /// share a single resolution ladder — all three go through the same
    /// bare-name path when schema roots are configured.
    #[cfg(feature = "file")]
    #[test]
    fn shared_ladder_proves_no_duplicate_resolver() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();

        fs::create_dir_all(root.join("schemas")).unwrap();
        fs::create_dir_all(root.join("docs")).unwrap();

        // A single file in the schema root serves all three reference kinds.
        write(
            &root.join("schemas"),
            "shared.yaml",
            "$schema:\n  base: 'enum(a, b)'\n",
        );

        let roots = vec![root.join("schemas")];

        // 1. `$schema` bare-name reference.
        let v = yaml_value("shared.yaml");
        let r1 = resolve_yaml_schema_with_roots(&v, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).unwrap();
        assert!(r1.referenced_files.len() == 1);

        // 2. `Name@file` bare-name import target.
        write(
            &root.join("docs"),
            "importer.yaml",
            "$schema:\n  value: base@shared.yaml\n",
        );
        let importer_raw = std::fs::read_to_string(root.join("docs/importer.yaml")).unwrap();
        let importer_yaml: YamlValue = serde_yaml_ng::from_str(&importer_raw).unwrap();
        let schema_value = importer_yaml.get("$schema").unwrap();
        let r2 = resolve_yaml_schema_with_roots(schema_value, &root.join("docs"), &roots, &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).unwrap();
        let expected = canonical_path(&root.join("schemas/shared.yaml"));
        assert!(
            r2.imports.contains(&expected),
            "import must resolve through the shared ladder: {:?}",
            r2.imports
        );

        // 3. The shared file resolved from a `$schema` reference has the same
        // canonical path as the import target.
        let r1_canonical = &r1.referenced_files[0];
        assert_eq!(
            r1_canonical, &expected,
            "$schema and Name@file must resolve to the same file through the shared ladder"
        );
    }

    /// Multiple `Name@file` imports targeting the same file all inline
    /// correctly and record the target as a single dependency edge — the
    /// per-run namespace cache (F27) must not change resolution semantics.
    #[cfg(feature = "file")]
    #[test]
    fn multiple_imports_from_same_file_resolve_and_dedup() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("docs")).unwrap();

        write(
            &root.join("docs"),
            "types.yaml",
            "$schema:\n  A: 'string(required)'\n  B: 'number'\n  C: 'enum(x, y)'\n",
        );
        write(
            &root.join("docs"),
            "importer.yaml",
            "$schema:\n  first: A@types.yaml\n  second: B@types.yaml\n  third: C@types.yaml\n",
        );

        let raw = std::fs::read_to_string(root.join("docs/importer.yaml")).unwrap();
        let importer: YamlValue = serde_yaml_ng::from_str(&raw).unwrap();
        let schema_value = importer.get("$schema").unwrap();
        let resolved =
            resolve_yaml_schema_with_roots(schema_value, &root.join("docs"), &[], &biscuit_file::FileResolutionContext::new(root.join("docs")), ShippedSources::NONE).unwrap();

        // All three named types inlined to their declared shapes. `A` carries
        // `required`, which `first` inherits, so `first` is not null-wrapped;
        // the optional `second` and `third` lower to a nullable `anyOf`.
        let props = resolved.json_schema["properties"].as_object().unwrap();
        assert_eq!(props["first"], serde_json::json!({"type": "string"}));
        assert_eq!(resolved.json_schema["required"], serde_json::json!(["first"]));
        let arm_type = |key: &str| -> String {
            props[key]["anyOf"]
                .as_array()
                .unwrap()
                .iter()
                .find_map(|arm| arm.get("type").filter(|t| *t != "null"))
                .map(|t| t.as_str().unwrap().to_string())
                .unwrap_or_default()
        };
        assert_eq!(arm_type("second"), "number");
        let third_enum = props["third"]["anyOf"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|arm| arm.get("enum"))
            .unwrap();
        assert_eq!(third_enum.as_array().unwrap().len(), 2);

        // The shared target file is recorded exactly once as a dependency edge.
        let expected = canonical_path(&root.join("docs/types.yaml"));
        assert_eq!(
            resolved.imports.iter().filter(|p| *p == &expected).count(),
            1,
            "the shared import target must appear once, not once per import site"
        );
    }

    /// Suppress unused import warning for PathBuf when tests compile.
    #[test]
    fn _pathbuf_used() {
        let _ = PathBuf::new();
    }
}

/// Shared named-type tables: allocation identity through the real resolver,
/// and use-site independence through public resolution, for both standalone
/// mapping envelopes as the import target.
#[cfg(test)]
mod shared_type_tables {
    use super::*;
    use serde_json::json;

    #[cfg(feature = "file")]
    /// Writes `types.yaml` holding `body` (a two-space-indented mapping) as
    /// either a pure `$schema:` or a tagged `kind: schema` / `types:` envelope.
    fn write_types(dir: &Path, tagged: bool, body: &str) -> PathBuf {
        let header = if tagged { "kind: schema\ntypes:\n" } else { "$schema:\n" };
        let path = dir.join("types.yaml");
        std::fs::write(&path, format!("{header}{body}")).unwrap();
        path
    }

    fn engine(dir: &Path) -> ImportEngine<'static> {
        ImportEngine::new(
            NamespaceSource::Files {
                schema_roots: Vec::new(),
                context: Box::new(FileResolutionContext::new(dir)),
            },
            ShippedSources::NONE,
        )
    }

    fn root_namespace(dir: &Path, named_types: IndexMap<String, PropertyDef>) -> Namespace {
        Namespace {
            key: DefNamespace::InlineRoot,
            base_dir: dir.to_path_buf(),
            named_types: Arc::new(NamedTypes { properties: named_types, root: SchemaSourcePath::root() }),
        }
    }

    fn resolve_root(dir: &Path, schema: &str) -> ResolvedSchema {
        let value: YamlValue = serde_yaml_ng::from_str(schema).unwrap();
        resolve_yaml_schema(&value, dir, &FileResolutionContext::new(dir), ShippedSources::NONE)
            .expect("schema must resolve")
    }

    // ── Allocation identity ──────────────────────────────────────────────

    #[cfg(feature = "file")]
    #[test]
    fn first_load_cache_and_later_imports_share_one_table() {
        for tagged in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let types = write_types(dir.path(), tagged, "  A: 'string(required)'\n  B: number\n");
            let mut engine = engine(dir.path());
            let root = root_namespace(dir.path(), IndexMap::new());

            let first = engine.resolve_namespace("./types.yaml", &root, &SchemaSourcePath::root()).unwrap();
            let canonical = canonical_path(&types);
            assert_eq!(first.key, DefNamespace::File(canonical.clone()));
            let cached = &engine.namespace_cache[&canonical];
            assert!(
                Arc::ptr_eq(&first.named_types, &cached.named_types),
                "tagged={tagged}: first load and cache entry must share one allocation"
            );

            // Two later imports, selecting distinct names and spelling the
            // reference differently, reach the same canonical cache entry.
            engine.dependencies.clear();
            let for_a = engine.resolve_namespace("./types.yaml", &root, &SchemaSourcePath::root()).unwrap();
            assert!(engine.dependencies.contains(&canonical), "a cache hit records its dependency");
            engine.dependencies.clear();
            let for_b = engine.resolve_namespace("types.yaml", &root, &SchemaSourcePath::root()).unwrap();
            assert!(engine.dependencies.contains(&canonical), "an alternate spelling records its dependency");
            assert!(for_a.named_types.contains_key("A"), "tagged={tagged}");
            assert!(for_b.named_types.contains_key("B"), "tagged={tagged}");
            for later in [&for_a, &for_b] {
                assert!(
                    Arc::ptr_eq(&later.named_types, &first.named_types),
                    "tagged={tagged}: later imports must reuse the first-loaded table"
                );
            }

            // Full expansion of both imports keeps that one cached table.
            let importer: YamlValue =
                serde_yaml_ng::from_str("x: A@./types.yaml\ny: B@types.yaml\n").unwrap();
            let schema = parse_yaml_schema(&importer).unwrap();
            engine.expand_schema(schema, &root, &SchemaSourcePath::root()).unwrap();
            assert!(
                Arc::ptr_eq(&engine.namespace_cache[&canonical].named_types, &first.named_types),
                "tagged={tagged}: expansion must not replace the cached table"
            );
            assert_eq!(engine.dependencies.iter().collect::<Vec<_>>(), vec![&canonical]);
        }
    }

    #[test]
    fn this_from_inline_root_shares_the_root_table() {
        let dir = tempfile::tempdir().unwrap();
        let schema: YamlValue = serde_yaml_ng::from_str("name: string\n").unwrap();
        let SchemaRoot::Single(shape) = parse_yaml_schema(&schema).unwrap() else {
            panic!("mapping schema must parse as a single shape");
        };
        let root = root_namespace(dir.path(), shape.properties);
        let mut engine = engine(dir.path());

        for _ in 0..2 {
            let this = engine.resolve_namespace("this", &root, &SchemaSourcePath::root()).unwrap();
            assert_eq!(this.key, DefNamespace::InlineRoot);
            assert!(
                Arc::ptr_eq(&this.named_types, &root.named_types),
                "`@this` must share the root's table"
            );
        }
        assert!(engine.namespace_cache.is_empty(), "`@this` loads no file");
        assert!(engine.dependencies.is_empty(), "`@this` records no dependency");
    }

    #[cfg(feature = "file")]
    #[test]
    fn this_from_loaded_file_shares_that_files_table() {
        for tagged in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let types = write_types(dir.path(), tagged, "  name: string\n");
            let mut engine = engine(dir.path());
            let root = root_namespace(dir.path(), IndexMap::new());
            let file = engine.resolve_namespace("./types.yaml", &root, &SchemaSourcePath::root()).unwrap();

            for _ in 0..2 {
                let this = engine.resolve_namespace("this", &file, &SchemaSourcePath::root()).unwrap();
                assert_eq!(this.key, DefNamespace::File(canonical_path(&types)));
                assert!(
                    Arc::ptr_eq(&this.named_types, &file.named_types),
                    "tagged={tagged}: `@this` in a file must share that file's table"
                );
                assert!(
                    !Arc::ptr_eq(&this.named_types, &root.named_types),
                    "tagged={tagged}: a file's table must be distinct from the root's"
                );
            }
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn a_whole_file_reference_cannot_supply_a_cached_named_namespace() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("types.yaml"), "$schema: ./actual.yaml\n").unwrap();
        std::fs::write(dir.path().join("actual.yaml"), "$schema:\n  name: string\n").unwrap();
        let mut engine = engine(dir.path());
        let root = root_namespace(dir.path(), IndexMap::new());

        let error = engine.resolve_namespace("./types.yaml", &root, &SchemaSourcePath::root().property("x")).err().expect("a reference is no namespace");
        assert!(error.to_string().contains("cannot supply named imports"), "{error}");
        let SchemaError::NotASchemaDocument { path, reason: NotSchemaReason::ReferenceImport, site: Some(site) } = error else {
            panic!("expected a refused import source, got {error:?}");
        };
        assert_eq!(path, dir.path().join("types.yaml"));
        assert_eq!(site.path, SchemaSourcePath::root().property("x"), "refused at the import that named it");
        assert!(engine.namespace_cache.is_empty(), "a rejected namespace must not enter the cache");
    }

    // ── Use-site independence ────────────────────────────────────────────

    #[cfg(feature = "file")]
    #[test]
    fn cross_file_type_imported_twice_keeps_each_use_independent() {
        for tagged in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let types = write_types(dir.path(), tagged, "  name: 'string(required)'\n");
            let resolved = resolve_root(
                dir.path(),
                "primary: 'name(required; not-empty)@./types.yaml -> primary name'\n\
                 backup: name@./types.yaml\n",
            );
            assert_eq!(
                resolved.json_schema["properties"],
                json!({
                    "primary": {"type": "string", "pattern": "\\S", "description": "primary name"},
                    "backup": {"type": "string"},
                }),
                "tagged={tagged}: only `primary` carries its use-site modifiers"
            );
            // Both uses inherit the definition's `required`; the second use
            // is not affected by the first use's postfix.
            assert_eq!(
                resolved.json_schema["required"],
                json!(["primary", "backup"]),
                "tagged={tagged}"
            );
            assert_eq!(resolved.imports, vec![canonical_path(&types)], "tagged={tagged}");
        }
    }

    #[test]
    fn root_this_type_imported_twice_keeps_each_use_independent() {
        let dir = tempfile::tempdir().unwrap();
        let resolved = resolve_root(
            dir.path(),
            "name: 'number(required)'\n\
             primary: 'name(required; min(1))@this -> primary count'\n\
             backup: name@this\n",
        );
        assert_eq!(
            resolved.json_schema["properties"],
            json!({
                "name": {"type": "number"},
                "primary": {"type": "number", "minimum": 1, "description": "primary count"},
                "backup": {"type": "number"},
            })
        );
        assert_eq!(resolved.json_schema["required"], json!(["name", "primary", "backup"]));
        assert!(resolved.imports.is_empty());
    }

    #[cfg(feature = "file")]
    #[test]
    fn array_modifiers_do_not_change_another_use_of_the_shared_type() {
        for tagged in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            write_types(dir.path(), tagged, "  name: 'string(required)'\n");
            for reference in ["./types.yaml", "this"] {
                let resolved = resolve_root(
                    dir.path(),
                    &format!(
                        "name: 'string(required)'\n\
                         many: 'name[](min(2))@{reference} -> names'\n\
                         one: name@{reference}\n"
                    ),
                );
                let properties = &resolved.json_schema["properties"];
                assert_eq!(
                    properties["many"],
                    json!({
                        "type": "array",
                        "items": {"type": "string"},
                        "minItems": 2,
                        "description": "names",
                    }),
                    "tagged={tagged}, reference={reference}: array modifiers stay at their use site"
                );
                assert_eq!(properties["one"], json!({"type": "string"}));
                assert_eq!(properties["name"], json!({"type": "string"}));
                assert_eq!(resolved.json_schema["required"], json!(["name", "many", "one"]));
            }
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn this_inside_imported_file_selects_that_files_type() {
        for tagged in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let types = write_types(
                dir.path(),
                tagged,
                "  name: 'string(required)'\n  wrapper:\n    \
                 first: 'name(required; not-empty)@this -> first'\n    second: name@this\n",
            );
            // The root defines its own, different `name`, so the output shows
            // which namespace each `@this` selected.
            let resolved = resolve_root(
                dir.path(),
                "name: number\nlocal: 'name(required)@this'\nw: wrapper@./types.yaml\n",
            );
            let properties = &resolved.json_schema["properties"];
            assert_eq!(properties["local"], json!({"type": "number"}), "tagged={tagged}");
            // A structured type is stored even when it is used once.
            assert_eq!(properties["w"], json!({"anyOf": [{"type": "null"}, {"$ref": "#/$defs/wrapper"}]}), "tagged={tagged}");
            assert_eq!(
                resolved.json_schema["$defs"]["wrapper"],
                json!({
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "first": {"type": "string", "pattern": "\\S", "description": "first"},
                        "second": {"type": "string"},
                    },
                    "required": ["first", "second"],
                }),
                "tagged={tagged}: `@this` inside types.yaml must select its string `name`"
            );
            assert_eq!(resolved.json_schema["required"], json!(["local"]), "tagged={tagged}");
            assert_eq!(resolved.imports, vec![canonical_path(&types)], "tagged={tagged}");
        }
    }

    #[cfg(feature = "file")]
    #[test]
    fn expand_named_types_reads_this_from_the_supplied_schema_not_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        std::fs::write(dir.path().join("types.yaml"), "kind: schema\ntypes:\n  shared: number\n").unwrap();
        // The defining file on disk is stale: it defines no `base`.
        let schema_file = dir.path().join("schema.yaml");
        std::fs::write(&schema_file, "kind: schema\ntypes:\n  other: string\n").unwrap();
        let buffer = parse_yaml_schema(
            &serde_yaml_ng::from_str("title: base\ncount: 'shared@./types.yaml'\nbase: string(required)\n")
                .unwrap(),
        )
        .unwrap();

        let NamedTypeExpansion { schema: expanded, imports, .. } =
            expand_named_types(&buffer, dir.path(), Some(&schema_file), &[], &context, ShippedSources::NONE).unwrap();
        let SchemaRoot::Single(shape) = expanded else { panic!("single schema") };
        assert!(shape.properties["title"].is_required(), "`base` came from the buffer");
        assert_eq!(imports, vec![canonical_path(&dir.path().join("types.yaml"))]);

        let missing = parse_yaml_schema(&serde_yaml_ng::from_str("title: nope\n").unwrap()).unwrap();
        let error = expand_named_types(&missing, dir.path(), Some(&schema_file), &[], &context, ShippedSources::NONE)
            .unwrap_err();
        let SchemaError::UnknownNamedType { name, namespace, site } = error else {
            panic!("unknown named type: {error:?}")
        };
        assert_eq!(name, "nope");
        assert_eq!(namespace, SchemaSourceId::File(canonical_path(&schema_file)));
        assert_eq!(site.path, SchemaSourcePath::root().property("title"));

        let inline = expand_named_types(&missing, dir.path(), None, &[], &context, ShippedSources::NONE).unwrap_err();
        assert!(matches!(
            inline,
            SchemaError::UnknownNamedType { namespace: SchemaSourceId::InlineDocument, .. }
        ));
    }

    #[cfg(feature = "file")]
    #[test]
    fn named_type_reference_path_selects_the_resolver_target() {
        let dir = tempfile::tempdir().unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path());
        let types = dir.path().join("types.yaml");
        std::fs::write(&types, "kind: schema\ntypes:\n  shared: number\n").unwrap();
        assert_eq!(named_type_reference_path("this", dir.path(), &[], &context, ShippedSources::NONE).unwrap(), None);
        assert_eq!(
            named_type_reference_path("./types.yaml", dir.path(), &[], &context, ShippedSources::NONE).unwrap(),
            Some(canonical_path(&types))
        );
        assert!(matches!(
            named_type_reference_path("./missing.yaml", dir.path(), &[], &context, ShippedSources::NONE),
            Err(SchemaError::NoMatch { .. })
        ));
    }
}

#[cfg(test)]
mod reserved_namespace {
    //! A host's reserved namespace resolves among the documents it supplies;
    //! without one, the same spelling is an ordinary file reference.

    use super::*;

    const PARTIAL: &str = "kind: schema\ntypes:\n  greeting: \"{ say: string }\"\n  pair: \"{ left: greeting@./partials/other.yaml }\"\n";
    const OTHER: &str = "kind: schema\ntypes:\n  greeting: \"{ wave: boolean }\"\n";
    const DOCUMENTS: &[EmbeddedDocument<'static>] = &[
        EmbeddedDocument { path: "host/partials/talk.yaml", text: PARTIAL },
        EmbeddedDocument { path: "host/partials/partials/other.yaml", text: OTHER },
    ];
    const HOST: ShippedSources = ShippedSources::new("host:", "host/partials", DOCUMENTS);

    fn yaml(input: &str) -> YamlValue {
        serde_yaml_ng::from_str(input).expect("yaml parse")
    }

    #[test]
    fn a_supplied_namespace_resolves_among_its_documents_and_records_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let context = FileResolutionContext::new(dir.path());
        let resolved = resolve_yaml_schema(&yaml("x: greeting@host:talk\ny: pair@host:talk\n"), dir.path(), &context, HOST)
            .expect("the supplied partial resolves");
        // Optional properties lower to `anyOf: [null, object]`, and each
        // structured type is stored and referenced.
        let defs = &resolved.json_schema["$defs"];
        let object = |json: &Value| {
            let arm = &json["anyOf"][1];
            let name = arm["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")).expect("a stored reference");
            defs[name]["properties"].clone()
        };
        let properties = &resolved.json_schema["properties"];
        assert!(object(&properties["x"])["say"].is_object(), "{properties}");
        assert!(object(&object(&properties["y"])["left"])["wave"].is_object(), "{properties}");
        assert!(resolved.imports.is_empty(), "{:?}", resolved.imports);
        assert_eq!(named_type_reference_path("host:talk", dir.path(), &[], &context, HOST).unwrap(), None);
    }

    #[test]
    fn without_a_supplied_namespace_the_spelling_is_a_file_reference() {
        let dir = tempfile::tempdir().unwrap();
        let context = FileResolutionContext::new(dir.path());
        let error = resolve_yaml_schema(&yaml("x: greeting@host:talk\n"), dir.path(), &context, ShippedSources::NONE)
            .expect_err("no host namespace is supplied");
        assert!(!matches!(error, SchemaError::UnknownNamedType { .. }), "{error:?}");
        let unknown = resolve_yaml_schema(&yaml("x: greeting@host:bogus\n"), dir.path(), &context, HOST)
            .expect_err("an unknown stem fails");
        assert!(matches!(&unknown, SchemaError::NoMatch { reference, .. } if reference == "host:bogus"), "{unknown:?}");
    }
}

// The cases probe files on disk, which needs the `file` feature.
#[cfg(all(test, feature = "file"))]
mod searched_tests;

pub mod buffers;
pub mod bundle;
mod composition;
mod default_origins;
mod example_sites;
mod graph;
mod inspect;
mod namespace_categories;
pub mod presentation;
mod select;
mod recursive;

pub use inspect::{SchemaTargetFormat, SchemaTargetInspection, inspect_schema_target};
pub use select::{SchemaFileSelection, SelectionFailure, SelectionOutcome, is_bare_name, select_schema_file};
pub use recursive::{same_resolved_value, substitute_acyclic_definitions};
pub use namespace_categories::visit_category_annotations;

#[cfg(test)]
mod embedded_recursion {
    //! Recursive named types inside embedded documents resolve against the
    //! embedded table alone, with no filesystem read.

    use super::*;

    const ITEM: &str = "kind: schema\ntypes:\n  item: \"{ children: item[] }\"\n";
    const PAIR: &str = "kind: schema\ntypes:\n  a: \"{ b: b@./pair.yaml }\"\n  b: \"{ a: a[]@./pair.yaml }\"\n";

    #[test]
    fn self_and_mutual_recursion_resolve_from_embedded_documents() {
        let documents = [
            EmbeddedDocument { path: "bundle/item.yaml", text: ITEM },
            EmbeddedDocument { path: "bundle/pair.yaml", text: PAIR },
            EmbeddedDocument {
                path: "bundle/root.yaml",
                text: "kind: schema\ntypes:\n  tree: item@./item.yaml\n  pair: a@./pair.yaml\n",
            },
        ];
        let (resolved, reads) = prepare_embedded_schema_in("bundle/root.yaml", &documents, "bundle", ShippedSources::NONE)
            .expect("embedded recursion resolves");
        assert!(resolved.imports.is_empty(), "embedded documents record no file edge");
        assert_eq!(reads.len(), 3, "{reads:?}");
        let namespaces: Vec<&DefNamespace> = resolved.definitions.iter().map(|(key, _)| &key.namespace).collect();
        assert_eq!(
            namespaces,
            [
                &DefNamespace::Embedded("bundle/item.yaml".into()),
                &DefNamespace::Embedded("bundle/pair.yaml".into()),
                &DefNamespace::Embedded("bundle/pair.yaml".into()),
            ]
        );
        let defs = resolved.json_schema["$defs"].as_object().expect("$defs");
        assert_eq!(defs.keys().collect::<Vec<_>>(), ["item", "a", "b"]);
        assert_eq!(resolved.json_schema["properties"]["tree"]["anyOf"][1], serde_json::json!({"$ref": "#/$defs/item"}));
    }

    #[test]
    fn an_inline_root_union_prepares_and_a_file_arm_is_refused() {
        let documents = [
            EmbeddedDocument {
                path: "bundle/union.yaml",
                text: "kind: schema\n$schema:\n  - a: string(required)\n  - b: number(required)\n",
            },
            EmbeddedDocument { path: "bundle/file-arm.yaml", text: "kind: schema\n$schema:\n  - a: string\n  - ./union.yaml\n" },
        ];
        let (resolved, _) = prepare_embedded_schema_in("bundle/union.yaml", &documents, "bundle", ShippedSources::NONE)
            .expect("an inline root union prepares");
        assert!(matches!(resolved.simplified, Some(SchemaRoot::Union(ref arms)) if arms.len() == 2));
        let arms = resolved.json_schema["anyOf"].as_array().or_else(|| resolved.json_schema["oneOf"].as_array());
        assert_eq!(arms.map(Vec::len), Some(2), "{}", resolved.json_schema);

        let error = prepare_embedded_schema_in("bundle/file-arm.yaml", &documents, "bundle", ShippedSources::NONE)
            .expect_err("a file arm needs a file lookup");
        assert!(error.to_string().contains("root union cannot name a schema file"), "{error}");
    }
}
#[cfg(test)]
mod named_type_file_memo {
    use super::*;

    fn memo_holds(path: &Path) -> bool {
        FILE_NAMED_TYPES.lock().expect("named-type file memo poisoned").contains_key(path)
    }

    fn named_type(table: &NamedTypes) -> SimplifiedType {
        match &table["name"] {
            PropertyDef::Single(atom) => match &atom.ty {
                TypeExpr::Primitive(primitive) => *primitive,
                other => panic!("expected a primitive, got {other:?}"),
            },
            other => panic!("expected a single definition, got {other:?}"),
        }
    }

    /// A table a request already holds survives the edit that replaces its
    /// memo entry; an unchanged reread shares the latest table.
    #[test]
    fn a_held_table_keeps_its_revision_after_the_entry_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("types.yaml");
        std::fs::write(&path, "kind: schema\ntypes:\n  name: string\n").unwrap();
        let held = load_named_types(&path).unwrap();

        std::fs::write(&path, "kind: schema\ntypes:\n  name: number\n").unwrap();
        let latest = load_named_types(&path).unwrap();

        assert_eq!(named_type(&held), SimplifiedType::String);
        assert_eq!(named_type(&latest), SimplifiedType::Number);
        assert!(Arc::ptr_eq(&latest, &load_named_types(&path).unwrap()));
        assert!(!Arc::ptr_eq(&held, &latest));
    }

    /// A failed read or parse drops the path's entry, so nothing can serve
    /// the earlier revision.
    #[test]
    fn a_failed_read_or_parse_drops_the_entry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("types.yaml");
        std::fs::write(&path, "kind: schema\ntypes:\n  name: string\n").unwrap();
        load_named_types(&path).unwrap();
        assert!(memo_holds(&path));

        std::fs::write(&path, "kind: schema\ntypes: [\n").unwrap();
        assert!(matches!(load_named_types(&path), Err(SchemaError::SchemaDocument { .. })));
        assert!(!memo_holds(&path));

        std::fs::write(&path, "kind: schema\ntypes:\n  name: string\n").unwrap();
        load_named_types(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(load_named_types(&path), Err(SchemaError::Io { .. })));
        assert!(!memo_holds(&path));
    }

    /// A template type's import that the host refuses is never parsed into
    /// the memo, nor served from it: the gate is asked before the memo is
    /// consulted. The same import, admitted, reaches the memo.
    #[cfg(feature = "file")]
    #[test]
    fn a_refused_template_type_import_never_reaches_the_memo() {
        use crate::slots::{SchemaRead, SchemaReadOutcome, SlotAdmissionError, TemplateReads};

        struct Gate(bool);
        impl TemplateReads for Gate {
            fn admit(&self, _: &Slot, _: &SchemaRead<'_>) -> Result<(), SlotAdmissionError> {
                if self.0 { Ok(()) } else { Err(SlotAdmissionError { code: Some("test.denied"), message: "denied".into(), span: None }) }
            }
            fn observe(&self, _: &Slot, _: &SchemaReadOutcome<'_>) {}
        }

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("types.yaml");
        // The memo keys on the path as selected; either spelling counts.
        let held = || memo_holds(&path) || memo_holds(&canonical_path(&path));
        std::fs::write(&path, "kind: schema\ntypes:\n  name: string\n").unwrap();
        let context = FileResolutionContext::new(dir.path());
        let site = crate::slots::ExpansionSite {
            base_dir: dir.path(),
            schema_roots: &[],
            request_context: &context,
            shipped: ShippedSources::NONE,
        };
        let slot = Slot { expression: "t".into(), span: 0..7, expression_span: 3..4, origin: None };
        let returned = crate::simplified::parse_property_definition(
            "status",
            &YamlValue::String("name@./types.yaml".into()),
        )
        .unwrap();
        let use_site = PropertyAtom {
            ty: TypeExpr::Slot(slot.clone()),
            is_array: false,
            constraints: Vec::new(),
            array_constraints: Vec::new(),
            description: None,
        };
        let expand = |allow: bool| {
            crate::slots::with_template_reads(std::rc::Rc::new(Gate(allow)), || {
                expand_template_definition(&returned, &use_site, true, false, &slot, &site, &mut DefinitionTable::default())
                    .map(|expansion| expansion.def)
            })
        };

        let (refused, refusal) = expand(false);
        assert!(matches!(refused, Err(SchemaError::SlotReadRefused { .. })), "{refused:?}");
        assert_eq!(refusal.map(|(_, refusal)| refusal.code), Some(Some("test.denied")));
        assert!(!held(), "a refused import is never parsed into the memo");

        let (admitted, refusal) = expand(true);
        assert!(admitted.is_ok() && refusal.is_none(), "{admitted:?}");
        assert!(held(), "the admitted import is parsed as any import is");

        let (refused_again, _) = expand(false);
        assert!(
            matches!(refused_again, Err(SchemaError::SlotReadRefused { .. })),
            "a memo entry never authorizes a refused read: {refused_again:?}"
        );
    }
}
